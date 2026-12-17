//! Boot questions and the versions of entries a heartbeat can still affect (#680).

use std::collections::BTreeMap;

/// One boot has at most one question and one retry per cell. A report may finish during the first question.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Attempt {
    Queued,
    Asking,
    Confirmed,
    Waiting,
    Retrying,
}

/// A report cannot outlive its process, so the revision need not be written to disk.
/// Two changes within one second can have the same savedAt and even identical settings.
#[derive(Default)]
pub(super) struct Attempts {
    pub(super) pending: BTreeMap<String, Attempt>,
    pub(super) revision: u64,
    changed: BTreeMap<String, u64>,
}

impl Attempts {
    /// A replacement cancels any question about the old entry. Removing the entry releases its revision too.
    pub(super) fn replace(&mut self, id: &str, enabled: bool) {
        self.pending.remove(id);
        if enabled {
            self.revision += 1;
            self.changed.insert(id.to_string(), self.revision);
        } else {
            self.changed.remove(id);
        }
    }

    /// Entries loaded at startup predate all reports sent by this process.
    pub(super) fn current(&self, id: &str, sent: u64) -> bool {
        self.changed.get(id).is_none_or(|revision| *revision <= sent)
    }
}
