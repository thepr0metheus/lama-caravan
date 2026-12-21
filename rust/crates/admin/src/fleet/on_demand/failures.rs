//! The latest start refusal per assembly. Its words and its retry delay share one record.

use super::switch::{GroupSwap, OnDemandMemory};
use super::view::{CellView, GroupView};

/// A failed start or placement. The words stay visible after requests can queue again.
#[derive(Debug, Clone)]
pub struct StartFailure {
    pub(super) words: String,
    retry_at: f64,
}

impl GroupSwap {
    /// For 30 seconds the proxy tells waiting requests why the assembly could not start.
    const RETRY_DELAY: f64 = 30.0;

    pub(super) fn record_failure(&mut self, cell: &str, words: String, now: f64) {
        self.failed.insert(cell.to_string(), StartFailure { words, retry_at: now + Self::RETRY_DELAY });
    }

    /// While waiting requests still hear the refusal, the scheduler leaves the assembly alone.
    pub(super) fn blocks_retry(&self, cell: &str, now: f64) -> bool {
        self.blocking_failure(cell, now).is_some()
    }

    pub(super) fn blocking_failure(&self, cell: &str, now: f64) -> Option<&StartFailure> {
        self.failed.get(cell).filter(|failure| now < failure.retry_at)
    }

    pub(super) fn reported_up(&self, view: &GroupView, cell: &CellView) -> bool {
        cell.up && view.reported_at.is_some_and(|at| at > self.settled_at)
    }

    pub(super) fn reported_ready(&self, view: &GroupView, cell: &CellView) -> bool {
        cell.ready && self.reported_up(view, cell)
    }

    pub(super) fn started(&mut self, cell: &str, now: i64) {
        self.failed.remove(cell);
        self.idle_refused.remove(cell);
        self.cell_failure_reset_at.insert(cell.to_string(), now);
    }

    /// Prefer the switch's refusal. A repeated scout report does not make an older failed run new.
    pub(super) fn failure_words<'a>(&'a self, cell: &'a CellView) -> Option<&'a str> {
        if let Some(failure) = self.failed.get(&cell.cell) {
            return Some(&failure.words);
        }
        let (words, at) = cell.error.as_ref()?;
        let reset = self.failures_reset_at.max(self.cell_failure_reset_at.get(&cell.cell).copied());
        reset.is_none_or(|reset| at.is_some_and(|at| at > reset)).then_some(words)
    }

    pub(super) fn keep_failures(&mut self, view: &GroupView) {
        if !view.group.on {
            self.failed.clear();
        }
        let fresh = view.reported_at.is_some_and(|at| at > self.settled_at);
        let still_failed = |id: &str| view.cell(id).is_some_and(|cell| !(fresh && cell.ready));
        self.failed.retain(|id, _| still_failed(id));
        self.idle_refused.retain(|id| still_failed(id));
        self.cell_failure_reset_at.retain(|id, _| view.cell(id).is_some());
    }
}

impl OnDemandMemory {
    /// Changing the switch or the card gives all assemblies a fresh start.
    pub(super) fn reset_failures(&self, id: &str, now: i64) {
        let mut swaps = self.swaps();
        let swap = swaps.entry(id.to_string()).or_default();
        swap.failed.clear();
        swap.idle_refused.clear();
        swap.cell_failure_reset_at.clear();
        swap.failures_reset_at = Some(now);
    }

    pub(super) fn joined(&self, id: &str, cell: &str, now: i64) {
        self.swaps().entry(id.to_string()).or_default().cell_failure_reset_at.insert(cell.to_string(), now);
    }

    pub(super) fn left(&self, id: &str, cell: &str) {
        self.stops.forget(cell);
        if let Some(swap) = self.swaps().get_mut(id) {
            swap.failed.remove(cell);
            swap.idle_refused.remove(cell);
            swap.cell_failure_reset_at.remove(cell);
        }
    }
}
