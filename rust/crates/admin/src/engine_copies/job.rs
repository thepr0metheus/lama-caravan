//! The one copy job of the controller (#225): a copy saved or a copy checked, its lines as it goes and how it ended. One at a time: two
//! jobs at once would race over the same pieces, and a removal waits for none — it is refused while one runs (`EngineCopies::delete`).
//! Its status reads as a scout's install job does (`since`, `next`, `dropped`), so the page follows both with one reader.

use rules::AppError;
use serde_json::{Value, json};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The record of the job that runs or ran last.
#[derive(Debug, Default)]
struct CopyRecord {
    running: bool,
    /// `save` or `check`.
    kind: &'static str,
    /// `engine@version`.
    tag: String,
    started_at: i64,
    finished_at: Option<i64>,
    lines: Vec<String>,
    /// How many lines this job said, the ones let go too.
    count: u64,
    done: bool,
    /// How it ended: none while it runs, else its words of a failure or none.
    error: Option<String>,
}

/// The job, held by the controller (`App::engine_copies`).
#[derive(Debug, Default)]
pub struct CopyJobMemory {
    record: Mutex<CopyRecord>,
}

impl CopyJobMemory {
    /// Past this many lines the oldest go: a copy says a few dozen, a progress line to 64 MiB of a download.
    pub(super) const KEEP_LINES: usize = 400;

    fn record(&self) -> MutexGuard<'_, CopyRecord> {
        self.record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A job of `kind` on `tag` begun at `now`; refused while another runs.
    pub fn begin(&self, kind: &'static str, tag: &str, now: i64) -> Result<(), AppError> {
        let mut record = self.record();
        if record.running {
            return Err(AppError::with_status(format!("a copy job runs: the {} of {}", record.kind, record.tag), 409));
        }
        *record = CopyRecord { running: true, kind, tag: tag.to_string(), started_at: now, ..CopyRecord::default() };
        Ok(())
    }

    /// A line of the job.
    pub fn say(&self, line: &str) {
        let mut record = self.record();
        record.lines.push(line.to_string());
        record.count += 1;
        if record.lines.len() > Self::KEEP_LINES {
            record.lines.remove(0);
        }
    }

    /// The job ended at `now`: done, or failed in `words`, which are its last line too.
    pub fn end(&self, ended: Result<(), String>, now: i64) {
        if let Err(words) = &ended {
            self.say(words);
        }
        let mut record = self.record();
        record.running = false;
        record.done = true;
        record.finished_at = Some(now);
        record.error = ended.err();
    }

    /// The tag of the job that runs now; none while none runs.
    pub fn running(&self) -> Option<String> {
        let record = self.record();
        record.running.then(|| record.tag.clone())
    }

    /// The status with the lines after the first `since`, where the next read starts (`next`) and how many between the two were let go
    /// (`dropped`). No job since the controller started is said so: `kind` is null, not a job that did nothing.
    pub fn status_since(&self, since: u64) -> Value {
        let record = self.record();
        let first = record.count.saturating_sub(record.lines.len() as u64);
        let skip = usize::try_from(since.saturating_sub(first)).unwrap_or(usize::MAX);
        let after: Vec<&String> = record.lines.iter().skip(skip).collect();
        let kind = if record.kind.is_empty() { Value::Null } else { json!(record.kind) };
        json!({
            "running": record.running, "kind": kind, "tag": record.tag, "startedAt": record.started_at,
            "finishedAt": record.finished_at, "done": record.done, "ok": record.done && record.error.is_none(),
            "error": record.error, "lines": after, "next": record.count, "dropped": first.saturating_sub(since),
        })
    }
}
