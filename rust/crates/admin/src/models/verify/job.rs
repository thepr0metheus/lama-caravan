//! A check: the files it was given to read, and what the sum of each says. A start of a repository that is being checked gives its files to the
//! check that runs (issue #772): the files of a download that ended meanwhile were read by nobody, and the check said it was done.

use super::super::hub::HubHash;
use super::copy::CheckpointFile;
use super::proofs::FileStamp;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::path::Path;

/// What a verify job knows of one copy, as its rows come in.
#[derive(Debug, Clone)]
pub(super) struct CheckpointResult {
    pub(super) folder: String,
    pub(super) planned: usize,
    pub(super) rows: Map<String, Value>,
}

impl CheckpointResult {
    pub(super) fn snapshot(&self) -> Value {
        let mut summary = Map::new();
        summary.insert("files".to_string(), json!(self.planned));
        summary.insert("pending".to_string(), json!(self.planned - self.rows.len()));
        for state in CheckpointFile::STATES {
            let count = self.rows.values().filter(|row| row.get("state").and_then(Value::as_str) == Some(state)).count();
            summary.insert(state.to_string(), json!(count));
        }
        json!({"folder": self.folder, "files": self.rows, "summary": summary})
    }
}

/// What a file is read for.
#[derive(Debug, Clone)]
pub(super) enum Asked {
    /// A weight file of the repository: the files it may be, each by what the check calls it (`Namesakes::key`) with the hub's hash of it.
    /// One file, but for a copy several files of one name contend for; `sure` is false where they do.
    File { may: Vec<(String, HubHash)>, sure: bool },
    /// A file of a checkpoint whose size is right and whose hash the hub gave.
    Checkpoint { result: usize, file: CheckpointFile },
}

/// One file to read.
#[derive(Debug, Clone)]
pub(super) struct Work {
    pub(super) path: String,
    pub(super) size: i64,
    pub(super) asked: Asked,
}

impl Work {
    fn label(&self) -> &str {
        match &self.asked {
            Asked::File { may, .. } => may.first().map_or("", |(name, _)| name), // absent-ok: a copy that may be no file is not read
            Asked::Checkpoint { file, .. } => &file.repo_path,
        }
    }

    pub(super) fn is_git(&self) -> bool {
        matches!(&self.asked, Asked::Checkpoint { file, .. } if matches!(file.hub_hash, HubHash::GitSha1(_)))
    }

    /// Whether this is another's question of the same file.
    fn repeats(&self, other: &Self) -> bool {
        self.path == other.path && matches!(self.asked, Asked::File { .. }) == matches!(other.asked, Asked::File { .. })
    }
}

/// A job.
#[derive(Default)]
pub(super) struct VerifyJob {
    pub(super) doc: Map<String, Value>,
    results: Vec<CheckpointResult>,
    /// The files still to read, in their order.
    works: VecDeque<Work>,
    /// Every file taken to read, as it was then.
    taken: Vec<(Work, Option<FileStamp>)>,
}

impl VerifyJob {
    /// A job that has read nothing.
    pub(super) fn new(id: &str, repo: &str, now: f64) -> Self {
        let doc = json!({"id": id, "repo": repo, "done": false, "error": null, "files": {}, "checkpoints": [], "totalFiles": 0, "totalBytes": 0, "bytesDone": 0, "currentFile": "", "currentIdx": 0, "startedAt": now, "finishedAt": null});
        Self { doc: Coerce::fields(&doc), ..Self::default() }
    }

    /// Takes what a start found, into a job that may be reading already. A file taken before is not read twice; one written since is.
    pub(super) fn take(&mut self, works: Vec<Work>, results: Vec<CheckpointResult>) {
        let places: Vec<usize> = results.into_iter().map(|result| self.place(result)).collect();
        for mut work in works {
            let stamp = FileStamp::of(Path::new(&work.path));
            if self.taken.iter().any(|(before, seen)| before.repeats(&work) && *seen == stamp) {
                continue;
            }
            if let Asked::Checkpoint { result, file } = &mut work.asked {
                *result = places.get(*result).copied().unwrap_or(*result); // absent-ok: a file's folder is one of the start's own
                if let Some(folder) = self.results.get_mut(*result) {
                    folder.rows.shift_remove(&file.repo_path);
                }
            }
            self.taken.push((work.clone(), stamp));
            self.works.push_back(work);
        }
        let total: i64 = self.taken.iter().map(|(work, _)| work.size).sum();
        self.doc.insert("totalFiles".to_string(), json!(self.taken.len()));
        self.doc.insert("totalBytes".to_string(), json!(total));
    }

    /// Where the job keeps a checkpoint's folder: one it has already takes what the new look settled.
    fn place(&mut self, result: CheckpointResult) -> usize {
        let Some(at) = self.results.iter().position(|known| known.folder == result.folder) else {
            self.results.push(result);
            return self.results.len() - 1;
        };
        if let Some(known) = self.results.get_mut(at) {
            known.planned = result.planned;
            known.rows.extend(result.rows);
        }
        at
    }

    /// The next file to read; none ends the job.
    pub(super) fn next(&mut self, now: f64) -> Option<Work> {
        let work = self.works.pop_front();
        if let Some(work) = &work {
            self.doc.insert("currentFile".to_string(), json!(work.label()));
            self.doc.insert("currentIdx".to_string(), json!(self.taken.len() - self.works.len() - 1));
        } else {
            self.doc.insert("done".to_string(), json!(true));
            self.doc.insert("finishedAt".to_string(), json!(now));
        }
        work
    }

    /// So many bytes more are read.
    pub(super) fn advance(&mut self, count: i64) {
        // absent-ok: the figure is set when a job is made.
        let done = Coerce::i64_or_zero(self.doc.get("bytesDone"));
        self.doc.insert("bytesDone".to_string(), json!(done + count));
    }

    /// What a file's sum says of one file of the repository it may be. `sure`: it is that file, so another sum is another build of it.
    fn judged(hash: &HubHash, digest: &Result<&str, String>, sure: bool) -> Value {
        let actual = match digest {
            Ok(actual) => *actual,
            Err(error) => return json!({"state": "unreadable", "error": error, "hash": hash.kind()}),
        };
        let expected = if let HubHash::Sha256(value) = hash { value.as_str() } else { "" };
        let state = match (expected.is_empty(), actual == expected) {
            (false, true) => "same",
            (false, false) if sure => "differs",
            _ => "unknown",
        };
        json!({"state": state, "sha256": actual, "expected": expected, "hash": hash.kind()})
    }

    /// Writes down what the sum of a file says of it.
    pub(super) fn store(&mut self, work: &Work, digest: Result<&str, String>) {
        match &work.asked {
            Asked::File { may, sure } => {
                let rows: Vec<(&String, Value)> =
                    may.iter().map(|(name, hash)| (name, Self::judged(hash, &digest, *sure))).collect();
                // A copy that has the sum of one of its namesakes is that file, and none of the others.
                let told = rows.iter().any(|(_, row)| row["state"] == "same");
                let said = rows.into_iter().filter(|(_, row)| *sure || !told || row["state"] == "same");
                if let Some(files) = self.doc.get_mut("files").and_then(Value::as_object_mut) {
                    files.extend(said.map(|(name, row)| (name.clone(), row)));
                }
            }
            Asked::Checkpoint { result, file } => {
                let row = match digest {
                    Ok(actual) => file.judged(actual),
                    Err(error) => file.unreadable(&error),
                };
                if let Some(result) = self.results.get_mut(*result) {
                    result.rows.insert(file.repo_path.clone(), row);
                }
            }
        }
    }

    /// The job as its page reads it.
    pub(super) fn said(&self) -> Value {
        let mut doc = self.doc.clone();
        doc.insert("checkpoints".to_string(), Value::Array(self.results.iter().map(CheckpointResult::snapshot).collect()));
        Value::Object(doc)
    }
}
