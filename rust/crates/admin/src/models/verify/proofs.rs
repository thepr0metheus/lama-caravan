//! What the check of content read in a file of the models folder, kept in the controller's document (`copyProofs`), so it outlives a
//! restart. A record names the file's sha256 with the size and the change time it had when it was read: a file written since no longer
//! matches its record, and a record proves nothing of it (issue #291). A copy of a model counts as one only by such a record; a file
//! of the right size alone may be a download cut short, written over, or put there by hand.

use crate::app::App;
use crate::models::walk::Walker;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// A file's size and change time, as the system says them now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    size: u64,
    changed: i128,
}

impl FileStamp {
    /// The file's stamp; none where it is not a file that reads.
    pub fn of(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file)?;
        Some(Self { size: meta.size(), changed: i128::from(meta.mtime()) * 1_000_000_000 + i128::from(meta.mtime_nsec()) })
    }

    fn said(self) -> Value {
        json!({"size": self.size, "changedNs": self.changed.to_string()})
    }

    fn matches(self, record: &Value) -> bool {
        record["size"].as_u64() == Some(self.size) && record["changedNs"].as_str() == Some(self.changed.to_string().as_str())
    }
}

/// The records.
pub struct CopyProofs<'app> {
    app: &'app App,
}

impl<'app> CopyProofs<'app> {
    const SECTION: &'static str = "copyProofs";
    /// The most records kept; the oldest read goes first.
    const KEEP: usize = 4096;

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Keeps what a check read in `path`: its sha256, under the stamp it had before the read. A file outside the models folder, or one
    /// written during the read, keeps nothing.
    pub fn keep(&self, path: &Path, sha256: &str, before: FileStamp) {
        let Some(rel) = Walker::relative(path, &self.app.models_dir()) else { return };
        if FileStamp::of(path) != Some(before) {
            return;
        }
        let mut record = before.said();
        Coerce::put(&mut record, "sha256", json!(sha256));
        Coerce::put(&mut record, "at", json!(self.app.now_whole()));
        self.app.admin.saving(|doc| {
            let mut kept: Map<String, Value> = doc.get(Self::SECTION).and_then(Value::as_object).cloned().unwrap_or_default(); // absent-ok: none kept yet
            kept.insert(rel, record);
            while kept.len() > Self::KEEP {
                // absent-ok: a record with no moment is the oldest.
                let oldest = kept.iter().min_by_key(|(_, row)| row["at"].as_i64().unwrap_or(0)).map(|(rel, _)| rel.clone());
                let Some(oldest) = oldest else { break };
                kept.remove(&oldest);
            }
            doc.insert(Self::SECTION.to_string(), Value::Object(kept));
        });
    }

    /// The sha256 a check read in the file at `rel` (under the models folder) while it was as it is now; none where no record matches it.
    pub fn read(&self, rel: &str) -> Option<String> {
        let stamp = FileStamp::of(&self.app.models_dir().join(rel))?;
        self.app.admin.read(|doc| {
            let record = doc.get(Self::SECTION)?.get(rel)?;
            stamp.matches(record).then(|| Coerce::text(record.get("sha256"))).filter(|sha| !sha.is_empty())
        })
    }
}
