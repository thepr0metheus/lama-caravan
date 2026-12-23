//! The latest start refusal per assembly. Its words and its retry delay share one record.

use super::placement::Choice;
use super::switch::{GroupSwap, OnDemandMemory};
use super::view::{CellView, GroupView};
use rules::on_demand::ShareFacts;

/// A failed start or placement. The words stay visible after requests can queue again.
#[derive(Debug, Clone)]
pub struct StartFailure {
    pub(super) words: String,
    retry_at: f64,
    /// The settings, whose need of a card is unknown, that did not start on one given to them alone (#751).
    unfit: Option<String>,
}

impl GroupSwap {
    /// For 30 seconds the proxy tells waiting requests why the assembly could not start.
    const RETRY_DELAY: f64 = 30.0;

    pub(super) fn record_failure(&mut self, cell: &str, words: String, now: f64) {
        let unfit = self.failed.remove(cell).and_then(|before| before.unfit);
        self.failed.insert(cell.to_string(), StartFailure { words, retry_at: now + Self::RETRY_DELAY, unfit });
    }

    /// The start of `cell` just failed. Where what it takes of the card is unknown, and `own` says the failure befell the assembly itself, its
    /// settings are remembered: everybody left the card for them, and would leave it for nothing again (#751, point 15).
    pub(super) fn bar(&mut self, view: &GroupView, cell: &str, own: impl FnOnce() -> bool) {
        let unknown = view.cell(cell).filter(|cell| cell.mover.pair.is_none() && cell.start_need().card.is_none());
        if let (Some(cell), Some(failure)) = (unknown, self.failed.get_mut(cell))
            && own()
        {
            failure.unfit = Some(cell.settings.clone());
        }
    }

    /// Whether nobody leaves a card for `cell`: with these very settings it did not start on one given to it alone, and on each card that
    /// takes it somebody would have to leave. On a free one it is tried as any.
    pub(super) fn barred(&self, view: &GroupView, cell: &CellView) -> bool {
        let unfit = self.failed.get(&cell.cell).and_then(|failure| failure.unfit.as_ref());
        unfit == Some(&cell.settings)
            && match cell.mover.choose(&view.rooms, view.group.cards(), &self.free_for(view, Some(&cell.cell))) {
                Choice::Busy(cards) => !cards.into_iter().any(|card| self.held_by_nobody(view, card)),
                Choice::On(_) | Choice::Refused(_) => false,
            }
    }

    /// Whether those on the occupied card `card` hold nothing of it: one of unknown size goes there beside them.
    fn held_by_nobody(&self, view: &GroupView, card: u32) -> bool {
        let holds = |(cell, _): &(String, f64)| view.cell(cell).is_none_or(|on| ShareFacts::in_the_way(on.holds(card).card));
        self.sharing(view, card).is_some_and(|lane| !lane.holders.iter().any(holds))
    }

    /// What its requests hear of its last start; none once they wait in its queue again. One nobody leaves a card for says what a person can
    /// do too, for nothing else brings it there.
    pub(super) fn refusal(&self, view: &GroupView, cell: &CellView, now: f64) -> Option<String> {
        let failure = self.failed.get(&cell.cell)?;
        if self.barred(view, cell) {
            let words = &failure.words;
            return Some(format!(
                "{words} — no other assembly leaves the card for it again with these settings: change them, or switch the group off and on"
            ));
        }
        (now < failure.retry_at).then(|| failure.words.clone())
    }

    /// While waiting requests hear the refusal, the scheduler leaves the assembly alone.
    pub(super) fn blocks_retry(&self, view: &GroupView, cell: &CellView, now: f64) -> bool {
        self.refusal(view, cell, now).is_some()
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
