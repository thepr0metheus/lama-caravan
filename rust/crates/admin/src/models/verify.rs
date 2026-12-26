//! Comparing the local copy to Hugging Face by content, not by guesswork.

use super::hf::{CopyTraits, Namesakes};
use super::hub::HubHash;
use crate::app::App;
use crate::common::artifacts::ModelArtifacts;
use net::{Sha1Stream, Sha256};
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

mod copy;
mod job;
mod proofs;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
pub use copy::CheckpointCopy;
pub use copy::CheckpointFile;
pub use copy::CheckpointLayout;
use job::{Asked, CheckpointResult, VerifyJob, Work};
pub use proofs::{CopyProofs, FileStamp};

/// The jobs and the digests worked out so far.
#[derive(Default)]
pub struct VerifyMemory {
    jobs: Mutex<Vec<(String, VerifyJob)>>,
    digests: Mutex<HashMap<(bool, String, i64, i128), String>>,
}

/// The view.
pub struct ModelVerify<'app> {
    app: &'app App,
}

impl<'app> ModelVerify<'app> {
    const CHUNK: usize = 4 * 1024 * 1024;
    const KEEP_JOBS: usize = 8;

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn jobs(&self) -> MutexGuard<'_, Vec<(String, VerifyJob)>> {
        self.app.verify_memory.jobs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn with_job(&self, id: &str, work: impl FnOnce(&mut VerifyJob)) {
        if let Some((_, job)) = self.jobs().iter_mut().find(|(said, _)| said == id) {
            work(job);
        }
    }

    /// A file's digest of the kind the hub gave for it, kept by (kind, path, size, mtime): sixty gigabytes are read once. `on_progress` hears each chunk, or the whole size at once for a digest already known.
    pub fn file_digest(&self, path: &str, git: bool, mut on_progress: impl FnMut(i64)) -> std::io::Result<String> {
        let meta = std::fs::metadata(path)?;
        let size = meta.size() as i64;
        let key = (git, path.to_string(), size, i128::from(meta.mtime()) * 1_000_000_000 + i128::from(meta.mtime_nsec()));
        let known = self.app.verify_memory.digests.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
        if let Some(known) = known {
            on_progress(size);
            return Ok(known);
        }
        let mut file = std::fs::File::open(path)?;
        let mut chunk = vec![0u8; Self::CHUNK];
        let value = if git {
            let mut digest = Sha1Stream::git_blob(meta.size());
            Self::feed(&mut file, &mut chunk, &mut on_progress, |bytes| digest.update(bytes))?;
            digest.hex()
        } else {
            let mut digest = Sha256::new();
            Self::feed(&mut file, &mut chunk, &mut on_progress, |bytes| digest.update(bytes))?;
            digest.hex()
        };
        self.app.verify_memory.digests.lock().unwrap_or_else(PoisonError::into_inner).insert(key, value.clone());
        Ok(value)
    }

    fn feed(
        file: &mut std::fs::File,
        chunk: &mut [u8],
        on_progress: &mut impl FnMut(i64),
        mut take: impl FnMut(&[u8]),
    ) -> std::io::Result<()> {
        loop {
            let read = file.read(chunk)?;
            let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
                return Ok(());
            };
            take(bytes);
            on_progress(read as i64);
        }
    }

    /// What is left to read, and what a checkpoint's copy already settled without a byte.
    fn work_of(&self, files: &[Value], local_files: &Value, copies: Vec<CheckpointCopy>) -> (Vec<Work>, Vec<CheckpointResult>) {
        let (mut works, mut results) = (Vec::new(), Vec::new());
        for file in files.iter().filter(|file| !Namesakes::shares(file)) {
            let name = Coerce::text(file.get("name"));
            let local = local_files.get(&name);
            let path = Coerce::text(local.and_then(|local| local.get("path")));
            if !name.is_empty() && !path.is_empty() {
                // absent-ok: `int(local.get("size") or 0)`: what is not sized adds nothing to the bar.
                let size = Coerce::int_or_zero(local.and_then(|local| local.get("size"))).unwrap_or(0);
                let asked = Asked::File { may: vec![(name, HubHash::from_entry(file))], sure: true };
                works.push(Work { path, size, asked });
            }
        }
        works.extend(self.work_of_namesakes(files, local_files));
        for copy in copies {
            let mut result = CheckpointResult { folder: copy.folder, planned: copy.files.len(), rows: Map::new() };
            for file in copy.files {
                if let Some(row) = file.settled() {
                    result.rows.insert(file.repo_path.clone(), row);
                } else {
                    let local = file.local.as_ref();
                    // absent-ok: a file past `settled` has its size: this figure is only the bar's.
                    let size = local.and_then(|local| local.get("size")).and_then(Value::as_i64).unwrap_or(0);
                    let path = Coerce::text(local.and_then(|local| local.get("path")));
                    works.push(Work { path, size, asked: Asked::Checkpoint { result: results.len(), file } });
                }
            }
            results.push(result);
        }
        (works, results)
    }

    /// Every copy of a name several files of the repository have (issue #772), each read for the file it is, or for the ones it may be.
    fn work_of_namesakes(&self, files: &[Value], local_files: &Value) -> Vec<Work> {
        let models_dir = self.app.models_dir();
        let mut works = Vec::new();
        for (name, several) in Namesakes::of(files.iter().filter(|file| Namesakes::shares(file))).iter() {
            let copies = local_files.get(name).and_then(|local| local.get("copies")).and_then(Value::as_array);
            for copy in copies.into_iter().flatten() {
                let (rel, size) = (Coerce::text(copy.get("path")), Coerce::whole(copy.get("size")));
                let origin = Namesakes::origin(several, &CopyTraits::at(&rel, size, CopyProofs::of(self.app).read(&rel)));
                let may = origin.files.iter().map(|file| (Namesakes::key(file), HubHash::from_entry(file))).collect();
                let path = models_dir.join(&rel).to_string_lossy().into_owned();
                works.push(Work { path, size, asked: Asked::File { may, sure: origin.sure } });
            }
        }
        works
    }

    /// Starts the check of a download's files where they landed (`places`, under the models folder): of a name several files of the repository
    /// have, a copy elsewhere is not what the download brought.
    pub fn start_landed(&self, repo: &str, files: &[Value], local_files: &Value, places: &[String]) -> Result<String, AppError> {
        let mut landed = local_files.clone();
        for local in landed.as_object_mut().into_iter().flat_map(Map::values_mut) {
            if let Some(copies) = local.get_mut("copies").and_then(Value::as_array_mut) {
                copies.retain(|copy| places.contains(&Coerce::text(copy.get("path"))));
            }
        }
        self.start(repo, files, &landed, Vec::new())
    }

    /// Starts verifying a repository; a running job of it is that job, and takes what this start found to read. `files` and `local_files` are
    /// the GGUFs; `copies` the checkpoint's folders.
    pub fn start(
        &self,
        repo: &str,
        files: &[Value],
        local_files: &Value,
        copies: Vec<CheckpointCopy>,
    ) -> Result<String, AppError> {
        let repo = Coerce::strip(repo);
        if repo.is_empty() {
            return Err(AppError::new("missing repo"));
        }
        let (works, results) = self.work_of(files, local_files, copies);
        if works.is_empty() && results.is_empty() {
            return Err(AppError::new("nothing of this repo is on disk"));
        }
        let mut jobs = self.jobs();
        if let Some((id, job)) = jobs
            .iter_mut()
            .find(|(_, job)| !Coerce::truthy(job.doc.get("done")) && job.doc.get("repo").and_then(Value::as_str) == Some(repo))
        {
            job.take(works, results);
            return Ok(id.clone());
        }
        let id = format!("{}-{}", self.app.now_whole(), jobs.len());
        let mut job = VerifyJob::new(&id, repo, self.app.now());
        job.take(works, results);
        jobs.push((id.clone(), job));
        drop(jobs);
        let Some(app) = self.app.shared() else {
            return Ok(id);
        };
        let job_id = id.clone();
        let started = std::thread::Builder::new().name("hf-verify".to_string()).spawn(move || ModelVerify::of(&app).run(&job_id));
        if let Err(error) = started {
            self.with_job(&id, |job| {
                job.doc.insert("error".to_string(), json!(error.to_string()));
                job.doc.insert("done".to_string(), json!(true));
            });
        }
        Ok(id)
    }

    /// The next file of a job; none ends the job. The look and the end are one step under the jobs' lock: a start between them would give its
    /// files to a job that reads no more.
    fn next(&self, job_id: &str) -> Option<Work> {
        let now = self.app.now();
        self.jobs().iter_mut().find(|(said, _)| said == job_id).and_then(|(_, job)| job.next(now))
    }

    fn run(&self, job_id: &str) {
        while let Some(work) = self.next(job_id) {
            let before = FileStamp::of(Path::new(&work.path));
            let digest = self.file_digest(&work.path, work.is_git(), |count| self.with_job(job_id, |job| job.advance(count)));
            if let (Ok(sha256), Some(before), false) = (&digest, before, work.is_git()) {
                CopyProofs::of(self.app).keep(Path::new(&work.path), sha256, before);
            }
            self.with_job(job_id, |job| job.store(&work, digest.as_deref().map_err(ToString::to_string)));
        }
        self.trim();
    }

    fn trim(&self) {
        let mut jobs = self.jobs();
        // absent-ok: a done job's moment is set when it ends; one with none goes first.
        let when = |job: &VerifyJob| job.doc.get("finishedAt").and_then(Value::as_f64).unwrap_or(0.0);
        let mut done: Vec<(f64, String)> =
            jobs.iter().filter(|(_, job)| Coerce::truthy(job.doc.get("done"))).map(|(id, job)| (when(job), id.clone())).collect();
        done.sort_by(|left, right| left.0.total_cmp(&right.0));
        let doomed = done.len().saturating_sub(Self::KEEP_JOBS);
        let doomed: Vec<String> = done.into_iter().take(doomed).map(|(_, id)| id).collect();
        jobs.retain(|(id, _)| !doomed.contains(id));
    }

    /// A job's status: by id, or by repository, for the page.
    pub fn status(&self, job_id: &str, repo: &str) -> Value {
        let jobs = self.jobs();
        // absent-ok: a job's moment is set when it is made.
        let started = |job: &VerifyJob| job.doc.get("startedAt").and_then(Value::as_f64).unwrap_or(0.0);
        let job = if job_id.is_empty() {
            jobs.iter()
                .filter(|(_, job)| job.doc.get("repo").and_then(Value::as_str) == Some(repo))
                .max_by(|left, right| started(&left.1).total_cmp(&started(&right.1)))
        } else {
            jobs.iter().find(|(id, _)| id == job_id)
        };
        let Some((_, job)) = job else {
            return json!({"ok": true, "job": null});
        };
        json!({"ok": true, "job": job.said()})
    }
}
