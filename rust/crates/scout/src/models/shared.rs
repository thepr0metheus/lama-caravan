//! One copy, one progress record, every waiting cell: a stopped caller may finish copying while its replacement waits for that file.

use crate::models::fetcher::{Fetch, Progress, Whole};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A file's (or checkpoint folder's) turn and its observers. The turn protects the writes; the short state lock protects replay and delivery order.
pub(super) struct SharedCopy {
    turn: Mutex<()>,
    state: Mutex<CopyState>,
    report: Progress,
}

#[derive(Default)]
struct CopyState {
    snapshot: Option<Map<String, Value>>,
    /// Counts allow two starts bearing the same cell name to leave independently.
    followers: BTreeMap<String, usize>,
    /// This file's place in the whole copy of the start that holds the turn now: the bar says the whole volume, not this file (issue #262).
    whole: Option<Whole>,
}

impl SharedCopy {
    pub(super) fn new(report: Progress) -> Self {
        Self { turn: Mutex::new(()), state: Mutex::default(), report }
    }

    /// Subscribe BEFORE waiting for the writer: a caller waiting on a busy file must see its current bytes, size, file and speed immediately.
    pub(super) fn join(&self, fetch: &Fetch) -> CopyTurn<'_> {
        let cell = fetch.report.then(|| fetch.cell.clone());
        if let Some(cell) = &cell {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.whole = fetch.whole;
            *state.followers.entry(cell.clone()).or_default() += 1;
            if let Some(snapshot) = &state.snapshot {
                (self.report)(cell, Self::whole_words(snapshot.clone(), state.whole));
            }
        }
        let held = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        CopyTurn { copy: self, cell, _held: held }
    }

    /// Store a full record even if the writer's own cell did not ask for reports: a later caller may need it. Delivery under this lock keeps a replay from overtaking a fresh update.
    /// The callback only updates the cells' in-memory records; it must not re-enter this copy.
    pub(super) fn progress(&self, fields: Value) {
        let Value::Object(fields) = fields else { return };
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let snapshot = state.snapshot.get_or_insert_with(Map::new);
        snapshot.extend(fields);
        let snapshot = Self::whole_words(snapshot.clone(), state.whole);
        for cell in state.followers.keys() {
            (self.report)(cell, snapshot.clone());
        }
    }

    /// The copy's figures said for the WHOLE volume of the start (issue #262): the bytes of the plan's files before this one, plus what this one has,
    /// over the whole plan. A copy with no whole (one file outside a start) says its own figures unchanged. The file's name and its pace stay as they are.
    fn whole_words(mut snapshot: Map<String, Value>, whole: Option<Whole>) -> Map<String, Value> {
        let Some((before, total)) = whole else { return snapshot };
        if let Some(done) = snapshot.get("downloadedBytes").and_then(Value::as_u64) {
            snapshot.insert("downloadedBytes".to_string(), json!(before + done));
        }
        snapshot.insert("totalBytes".to_string(), json!(total));
        snapshot
    }
}

/// Releases the subscriber and stale progress BEFORE the next writer acquires the turn, on success, failure and early cache hits alike.
pub(super) struct CopyTurn<'a> {
    copy: &'a SharedCopy,
    cell: Option<String>,
    _held: MutexGuard<'a, ()>,
}

impl Drop for CopyTurn<'_> {
    fn drop(&mut self) {
        let mut state = self.copy.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.snapshot = None;
        if let Some(cell) = &self.cell
            && let Some(count) = state.followers.get_mut(cell)
        {
            *count -= 1;
            if *count == 0 {
                state.followers.remove(cell);
            }
        }
    }
}
