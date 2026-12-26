//! A download job as an agent reads it: who started it, how far it is, and what the /hf page's check of content found in each file.

use super::super::hf::Namesakes;
use super::super::stores::StoreRegistry;
use super::super::verify::ModelVerify;
use super::copy::CopyLook;
use crate::app::App;
use rules::Coerce;
use serde_json::{Map, Value, json};

/// The jobs, read for one agent account.
pub struct DownloadView<'app> {
    app: &'app App,
    agent: &'app str,
}

impl<'app> DownloadView<'app> {
    /// The view for the account `agent`.
    pub fn of(app: &'app App, agent: &'app str) -> Self {
        Self { app, agent }
    }

    /// The store a job writes to. A job of the /hf page names none: every job writes under the controller's models folder.
    pub fn store_of(job: &Value) -> String {
        job.get("storeId").and_then(Value::as_str).map_or_else(|| StoreRegistry::LOCAL_ID.to_string(), str::to_string)
    }

    /// Who started the job; `unknown` where the job does not say.
    fn author(job: &Value) -> Value {
        job.get("author").filter(|author| author.is_object()).cloned().unwrap_or_else(|| json!({"kind": "unknown"})) // absent-ok: said as unknown
    }

    /// Whether this account started the job. A job with no author is no agent's.
    pub fn mine(&self, job: &Value) -> bool {
        let author = Self::author(job);
        author.get("kind").and_then(Value::as_str) == Some("agent")
            && author.get("agentId").and_then(Value::as_str) == Some(self.agent)
    }

    /// The author in words, for a refusal: `an operator`, `another agent account`, or `an author the controller did not record`.
    pub fn author_words(job: &Value) -> &'static str {
        match Self::author(job).get("kind").and_then(Value::as_str) {
            Some("operator") => "an operator on the /hf page",
            Some("agent") => "another agent account",
            _ => "an author the controller did not record",
        }
    }

    /// The check of content the job asked for, as it stands: its state, and the rows it found by file name.
    fn check(&self, job: &Value) -> (&'static str, Option<String>, Value) {
        let done = Coerce::truthy(job.get("done"));
        let asked = job.get("verifyFiles").and_then(Value::as_array).is_some_and(|files| !files.is_empty());
        if !asked {
            return ("not_asked", None, json!({}));
        }
        if !done {
            return ("pending", None, json!({}));
        }
        if let Some(error) = job.get("verifyError").and_then(Value::as_str) {
            return ("not_checked", Some(error.to_string()), json!({}));
        }
        let id = Coerce::text(job.get("verifyJobId"));
        let check = ModelVerify::of(self.app).status(&id, "");
        let Some(found) = check.get("job").filter(|found| found.is_object()) else {
            return ("not_checked", Some("the check's record is no longer kept".to_string()), json!({}));
        };
        let state = if Coerce::truthy(found.get("done")) { "checked" } else { "checking" };
        (state, None, found.get("files").cloned().unwrap_or_else(|| json!({}))) // absent-ok: a check made no row yet
    }

    /// One file of the job, by its place: what the check found in it, and the ID a draft takes it by once it is a model in the library.
    fn file(job: &Value, place: &str, check: &str, rows: &Value) -> Value {
        let name = place.rsplit('/').next().unwrap_or(place); // absent-ok: a split yields at least one part
        let repo = Coerce::text(job.get("repo"));
        // Of files that share a name, the one that lands here (issue #772).
        let lands = |row: &Value| !Namesakes::shares(row) || format!("{}/{name}", CopyLook::folder(&repo, row)) == place;
        let mut asked = job.get("verifyFiles").and_then(Value::as_array).into_iter().flatten();
        let row = asked.find(|row| row["name"] == name && lands(row));
        let called = row.map_or_else(|| name.to_string(), Namesakes::key);
        let integrity = match check {
            "pending" | "not_asked" => json!(check),
            "checking" | "checked" => rows.get(&called).and_then(|found| found.get("state")).cloned().unwrap_or_else(|| {
                // absent-ok: a file the check has not reached yet, or that it does not read (not a weight file of the repository).
                json!(if check == "checking" { "checking" } else { "not_checked" })
            }),
            _ => json!("not_checked"),
        };
        let model = Coerce::truthy(job.get("done")) && job["status"] == "done" && row.is_some_and(|row| row["kind"] == "model");
        json!({"dest": place, "integrity": integrity, "modelId": if model { json!(place) } else { Value::Null }})
    }

    fn places(job: &Value) -> impl Iterator<Item = &str> {
        job.get("filePaths").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
    }

    /// The files of a job held to its source's sums (#352) and the state of that check: each file's `integrity` is the sum's verdict on
    /// it, `pending` until the job reaches it, `not_checked` where the job ended before it did.
    fn by_sums(job: &Value, sums: &Map<String, Value>) -> (Vec<Value>, Value) {
        let done = Coerce::truthy(job.get("done"));
        let files = Self::places(job)
            .map(|place| {
                let verdict = sums.get(place).and_then(|verdict| verdict.get("state")).cloned();
                // absent-ok: a file the job has not reached has no verdict yet, said as such.
                let integrity = verdict.unwrap_or_else(|| json!(if done { "not_checked" } else { "pending" }));
                json!({"dest": place, "integrity": integrity, "modelId": null})
            })
            .collect();
        (files, json!({"state": if done { "checked" } else { "checking" }, "error": null, "by": "source sums"}))
    }

    /// The files of a job the /hf page's check of content reads, and the state of that check.
    fn by_check(&self, job: &Value) -> (Vec<Value>, Value) {
        let (check, error, rows) = self.check(job);
        let files = Self::places(job).map(|place| Self::file(job, place, check, &rows)).collect();
        (files, json!({"state": check, "error": error}))
    }

    /// A job as the agent reads it. `ready`: every byte came, and the check ended with every file read to what proves it — the hub's sha256
    /// by the /hf page's check, or its source's size and checksum for a job held to sums; a copy counts only so. The last file's row alone is
    /// no `ready`: until the check ends, a file asked for joins it and is read by nothing (#654).
    pub fn row(&self, id: &str, job: &Value) -> Value {
        let (files, integrity) = match job.get("sums").and_then(Value::as_object) {
            Some(sums) => Self::by_sums(job, sums),
            None => self.by_check(job),
        };
        let done = Coerce::truthy(job.get("done"));
        let proven = !files.is_empty() && files.iter().all(|file| file["integrity"] == "same");
        let checked = integrity.get("state").and_then(Value::as_str) == Some("checked");
        let ready = done && job["status"] == "done" && checked && proven;
        let mine = self.mine(job);
        let mut row = json!({
            "jobId": id, "repo": job["repo"], "storeId": Self::store_of(job), "state": job["status"], "error": job["error"],
            "author": Self::author(job), "mine": mine, "cancellable": mine && !done,
            "bytesDone": job["total_bytes_done"], "bytesTotal": job["total_bytes"], "currentFile": job["current_path"],
            "files": files, "integrity": integrity, "ready": ready,
        });
        if let Some(set) = job.get("set") {
            Coerce::put(&mut row, "set", set.clone());
        }
        row
    }
}
