//! One copy, one progress record, every waiting cell. A copy goes on for whoever needs the file, whoever began it: the start that writes it may
//! be stopped while another start or an on-demand group waits, and one that nobody needs ends (issue #763).

use crate::errors::AppError;
use crate::models::fetch::{Fetch, Whole};
use crate::models::fetcher::{ModelFetcher, Progress};
use crate::models::files::Resolved;
use crate::models::wanted::{Caller, Grace, Wanted};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// A file's (or checkpoint folder's) turn and its observers.
pub(super) struct SharedCopy {
    state: Mutex<CopyState>,
    /// A turn ended: whoever waits for it looks again.
    ended: Condvar,
    report: Progress,
}

#[derive(Default)]
struct CopyState {
    snapshot: Option<Map<String, Value>>,
    /// Who hears of it, by the order they joined: two starts bearing the same cell name leave independently.
    followers: BTreeMap<u64, Follower>,
    /// How many ever joined.
    joined: u64,
    /// Somebody has the turn: the file is theirs to write.
    writing: bool,
    /// How many copies of it came whole.
    finished: u64,
}

struct Follower {
    caller: Caller,
    /// This file's place in the whole copy of its start: the bar says the whole volume, not this file (issue #262).
    whole: Option<Whole>,
}

impl SharedCopy {
    pub(super) fn new(report: Progress) -> Self {
        Self { state: Mutex::default(), ended: Condvar::new(), report }
    }

    fn inner(&self) -> MutexGuard<'_, CopyState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many copies of it came whole since this scout began.
    pub(super) fn finished(&self) -> u64 {
        self.inner().finished
    }

    /// Subscribe BEFORE waiting for the writer: a caller waiting on a busy file must see its current bytes, size, file and speed immediately.
    /// A start stopped while it waits leaves, and the copy goes on for the others.
    pub(super) fn join(&self, fetch: &Fetch) -> Result<CopyTurn<'_>, AppError> {
        let mut state = self.inner();
        state.joined += 1;
        let key = state.joined;
        let mut turn = CopyTurn { copy: self, key, writes: false, before: state.finished };
        if fetch.report {
            let caller = Caller::new(&fetch.cell, fetch.wanted.clone());
            if let Some(snapshot) = &state.snapshot {
                (self.report)(&caller.cell, Self::whole_words(snapshot.clone(), fetch.whole));
            }
            state.followers.insert(key, Follower { caller, whole: fetch.whole });
        }
        while state.writing {
            state = self.ended.wait_timeout(state, Wanted::LOOK).unwrap_or_else(PoisonError::into_inner).0;
            if !fetch.wanted.still() {
                // Let go of before the turn is: leaving, it takes its name off the same record.
                drop(state);
                return Err(Wanted::stopped());
            }
        }
        state.writing = true;
        turn.writes = true;
        Ok(turn)
    }

    /// Store a full record even if the writer's own cell did not ask for reports: a later caller may need it. Delivery under this lock keeps a replay from overtaking a fresh update.
    /// The callback only updates the cells' in-memory records; it must not re-enter this copy. A start that was stopped hears nothing more: its name may be another start's by now.
    pub(super) fn progress(&self, fields: Value) {
        let Value::Object(fields) = fields else { return };
        let mut state = self.inner();
        state.snapshot.get_or_insert_with(Map::new).extend(fields);
        let Some(snapshot) = &state.snapshot else { return };
        let mut told = BTreeSet::new();
        // The last that came under a name speaks for it.
        for Follower { caller, whole } in state.followers.values().rev() {
            if caller.wanted.still() && told.insert(&caller.cell) {
                (self.report)(&caller.cell, Self::whole_words(snapshot.clone(), *whole));
            }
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
    key: u64,
    writes: bool,
    /// How many copies of the file had come whole when this start joined.
    before: u64,
}

impl<'a> CopyTurn<'a> {
    /// Whether a copy of the file came whole while this start waited for its turn: it is as new as one this start would make.
    pub(super) fn one_came(&self) -> bool {
        self.copy.finished() != self.before
    }

    /// The copy this turn made is whole, and has its name.
    pub(super) fn came_whole(&self) {
        self.copy.inner().finished += 1;
    }

    /// The writer of `local`, for as long as `wanted` or anybody else needs it.
    pub(super) fn writer(&self, models: &'a ModelFetcher, local: &Path, wanted: &Wanted) -> Writer<'a> {
        Writer { models, copy: self.copy, of: Resolved::of(local), wanted: wanted.clone(), grace: Grace::default() }
    }
}

impl Drop for CopyTurn<'_> {
    fn drop(&mut self) {
        let mut state = self.copy.inner();
        state.followers.remove(&self.key);
        if self.writes {
            state.snapshot = None;
            state.writing = false;
            drop(state);
            self.copy.ended.notify_all();
        }
    }
}

/// Who writes a file, and for whom it goes on.
pub(super) struct Writer<'a> {
    models: &'a ModelFetcher,
    copy: &'a SharedCopy,
    /// The file, or the folder it is of, by the name the starts that need it know it by.
    of: PathBuf,
    wanted: Wanted,
    grace: Grace,
}

impl Writer<'_> {
    pub(super) fn progress(&self, fields: Value) {
        self.copy.progress(fields);
    }

    /// Whether its own start stands, or another start or an on-demand group needs the file.
    pub(super) fn is_needed(&self) -> bool {
        self.wanted.still() || self.models.needed(&self.of)
    }

    /// Whether the copy goes on: at once while somebody needs it. One that nobody needs stands still for the seconds in which somebody may come
    /// for it (`Grace`), and then ends for good.
    pub(super) fn goes_on(&self) -> bool {
        self.grace.goes_on(self.models.clock.as_ref(), || self.is_needed())
    }

    /// The rest between two tries; false when the copy does not go on after it.
    pub(super) fn rests(&self, long: Duration) -> bool {
        let until = self.models.clock.monotonic() + long.as_secs_f64();
        while self.goes_on() {
            if self.models.clock.monotonic() >= until {
                return true;
            }
            self.models.clock.sleep(Wanted::LOOK);
        }
        false
    }
}
