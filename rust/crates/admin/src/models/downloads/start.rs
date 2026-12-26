//! How a job starts. The /hf page's `start` takes the files as asked; a download the controller places and signs itself (an agent's,
//! issue #291) is a `claim`: its files are claimed under the jobs' one lock, a file another running job fetches is that job's, and a
//! second fetch into the same partial never starts. A job that names the hub's rows of its files (`verifyFiles`) is checked by the /hf
//! page's own check of content (`ModelVerify`) once its bytes are all in.

use super::*;
use crate::models::hf::HubBrowser;
use crate::models::verify::ModelVerify;

/// What a claim found and what it made.
pub struct Claim {
    /// Each file a running job already fetches: its place under the models folder and that job's ID.
    pub held: Vec<(String, String)>,
    /// The job made for the rest; none where nothing was left to fetch.
    pub started: Option<String>,
}

impl Downloads<'_> {
    /// Starts a job; a running job for the same files is that job.
    pub fn start(&self, repo: &str, files: Landing, models_dir: &str, token: &str) -> String {
        self.start_with(repo, files, models_dir, token, |_, _| {})
    }

    /// Accept and sign the job before any worker can finish it. A repeated request keeps the existing job.
    pub(crate) fn start_with(
        &self,
        repo: &str,
        files: Landing,
        models_dir: &str,
        token: &str,
        accepted: impl FnOnce(&str, &mut Value),
    ) -> String {
        let mut job = self.record(repo, files.files(), Map::new());
        let mut jobs = self.jobs();
        let same = jobs.iter_mut().find(|(_, other)| {
            !Coerce::truthy(other.get("done"))
                && other.get("repo") == job.get("repo")
                && other.get("filePaths") == job.get("filePaths")
        });
        if let Some((id, running)) = same {
            accepted(id, running);
            return id.clone();
        }
        let id = self.new_id();
        accepted(&id, &mut job);
        jobs.insert(id.clone(), job);
        drop(jobs);
        self.launch(&id, repo, files.into_files(), models_dir, token);
        id
    }

    fn new_id(&self) -> String {
        // absent-ok: a system with no random bytes still names a job by its moment; nothing rests on the word being secret.
        Randomness::bytes(8).map_or_else(
            || format!("{:x}", self.app.now_whole()),
            |bytes| bytes.iter().map(|byte| format!("{byte:02x}")).collect(),
        )
    }

    /// A new job's record, with the fields its starter signs it with.
    fn record(&self, repo: &str, files: &[DownloadFile], signed: Map<String, Value>) -> Value {
        let mut names: Vec<String> = files.iter().map(|file| file.name.clone()).collect();
        names.sort();
        let mut paths: Vec<String> = files.iter().map(DownloadFile::dest_path).collect();
        paths.sort();
        let total: i64 = files.iter().map(|file| file.size).sum();
        let mut record = json!({"status": "running", "done": false, "error": null, "repo": repo, "title": repo, "created_at": self.app.now(), "finished_at": null, "total_files": files.len(), "fileNames": names, "filePaths": paths, "total_bytes": total, "total_bytes_done": 0, "current_idx": 0, "current_file": "", "current_path": "", "file_bytes_done": 0, "file_bytes_total": 0});
        if files.iter().any(|file| file.sum.is_some()) {
            // A job held to its source's sums says each file's verdict as it comes; one with none says no such field.
            Coerce::put(&mut record, "sums", json!({}));
        }
        if let Value::Object(fields) = &mut record {
            fields.extend(signed);
        }
        record
    }

    /// The job's fetch, on a thread of its own.
    fn launch(&self, id: &str, repo: &str, files: Vec<DownloadFile>, models_dir: &str, token: &str) {
        let Some(app) = self.app.shared() else {
            self.launch_failed(id, "download worker unavailable");
            return;
        };
        let (job, repo, models_dir, token) = (id.to_string(), repo.to_string(), models_dir.to_string(), token.to_string());
        let started = std::thread::Builder::new()
            .name("hf-download".to_string())
            .spawn(move || Downloads::of(&app).run(&job, &repo, &files, &models_dir, &token));
        if let Err(error) = started {
            self.launch_failed(id, &error.to_string());
        }
    }

    fn launch_failed(&self, id: &str, message: &str) {
        self.update(id, json!({"done": true, "status": "error", "error": message, "finished_at": self.app.now()}));
        self.journal_ended(id, Some(json!("downloadLaunchFailed")));
    }

    /// Claims `files` for one new job, its record carrying `signed` (who started it, for which store, what to check it by). A file a running
    /// job of any author fetches stays that job's and is named in `held`; the rest go to the new job. The look and the new record are one
    /// step under the jobs' lock, so two claims at once cannot both start the same file.
    pub fn claim(&self, repo: &str, files: Landing, models_dir: &str, token: &str, signed: Map<String, Value>) -> Claim {
        let mut held = Vec::new();
        let (id, rest) = {
            let mut jobs = self.jobs();
            let mut rest = Vec::new();
            for file in files.into_files() {
                let place = file.dest_path();
                match Self::holding(&jobs, &place) {
                    Some((job, _)) => held.push((place, job.clone())),
                    None => rest.push(file),
                }
            }
            if rest.is_empty() {
                return Claim { held, started: None };
            }
            let id = self.new_id();
            jobs.insert(id.clone(), self.record(repo, &rest, signed));
            (id, rest)
        };
        self.launch(&id, repo, rest, models_dir, token);
        Claim { held, started: Some(id) }
    }

    /// The running job among `jobs` that has the file at `place` (under the models folder), with its record; none where no running job
    /// has it. One look for a claim and for every page that says what lies at a place.
    pub fn holding<'jobs>(jobs: &'jobs Map<String, Value>, place: &str) -> Option<(&'jobs String, &'jobs Value)> {
        jobs.iter().find(|(_, job)| {
            !Coerce::truthy(job.get("done"))
                && job
                    .get("filePaths")
                    .and_then(Value::as_array)
                    .is_some_and(|paths| paths.iter().any(|path| path.as_str() == Some(place)))
        })
    }

    /// The bytes the running jobs still have to write. Every job writes under the controller's models folder, so all of them count
    /// against its disk.
    pub fn pending_bytes(&self) -> i64 {
        self.jobs()
            .values()
            .filter(|job| !Coerce::truthy(job.get("done")))
            // absent-ok: a job's figures are all set when it is made.
            .map(|job| (Coerce::i64_or_zero(job.get("total_bytes")) - Coerce::i64_or_zero(job.get("total_bytes_done"))).max(0))
            .sum()
    }

    /// Starts the check a job asked for, of its files where they landed, and keeps its ID — or why it did not start — on the job.
    pub(super) fn check_after(&self, job_id: &str, repo: &str) {
        let job = self.job(job_id).unwrap_or_default(); // absent-ok: a job gone asked for no check
        let listed = |key: &str| job.get(key).and_then(Value::as_array).cloned().unwrap_or_default(); // absent-ok: a job of the /hf page names no rows
        let (files, places) = (listed("verifyFiles"), listed("filePaths"));
        if files.is_empty() {
            return;
        }
        let local = HubBrowser::of(self.app).local_check(repo);
        let none = json!({});
        // absent-ok: a folder with no weight file in it holds none to check; the check then says so.
        let found = local.get("localFiles").unwrap_or(&none);
        let places: Vec<String> = places.iter().filter_map(Value::as_str).map(str::to_string).collect();
        let fields = match ModelVerify::of(self.app).start_landed(repo, &files, found, &places) {
            Ok(check) => json!({"verifyJobId": check}),
            Err(error) => json!({"verifyError": error.message}),
        };
        self.update(job_id, fields);
    }
}
