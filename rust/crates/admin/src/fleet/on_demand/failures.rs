//! The latest start refusal per assembly: its words, how the start ended, and when its requests may ask for another share one record.

use super::beside::MachineStarts;
use super::hands::ScoutHands;
use super::placement::Choice;
use super::switch::{GroupSwap, OnDemandMemory};
use super::view::{CellView, GroupView};
use rules::{AfterFailure, AppError};
use std::collections::BTreeMap;

/// How a start came to nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ended {
    /// The machine refused it, no card takes it, or its run ended and is not made again.
    Failed,
    /// It loads past its limit: its run is still there.
    Late,
    /// Its run fell for the second time in a row (`ScoutHands::FALLS`).
    FellAgain,
    /// A person stopped it as it loaded.
    Stopped,
}

/// A failed start or placement. The words stay visible after requests can queue again.
#[derive(Debug, Clone)]
pub struct StartFailure {
    error: AppError,
    /// The second it came to nothing: what was before a build was put on another version says nothing of that one (#760).
    at: i64,
    ended: Ended,
    /// The second its requests are refused till: whole, for a page and a program count to it.
    retry_at: i64,
    /// The settings it fell with again and again: other ones may do (#755). None of a failure of another kind.
    fell_with: Option<String>,
    /// None of one that came to nothing on no card given to it alone.
    unfit: Option<Unfit>,
}

/// Settings, whose need of a card is unknown, that did not start on one given to them alone (#751).
#[derive(Debug, Clone)]
pub(super) struct Unfit {
    settings: String,
    /// The second nobody leaves a card for them till; none for good, where a process of theirs ran there: it would fall again. A start refused before
    /// one passes with what refused it (#787).
    till: Option<i64>,
}

impl Unfit {
    pub(super) fn for_good(&self) -> bool {
        self.till.is_none()
    }
}

impl StartFailure {
    /// A message and the group queue use the same key and names when the controller supplied them.
    pub(super) fn keyed(&self) -> Option<serde_json::Value> {
        self.error.said.as_ref().map(|_| self.error.answer())
    }

    /// Whether a person stopped it as it loaded.
    pub(super) fn stopped(&self) -> bool {
        self.ended == Ended::Stopped
    }
}

/// What the requests of an assembly hear now of its last start.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Refusal {
    pub(super) words: String,
    /// The second it ends at; none for one that does not end by itself (`Unfit::for_good`).
    pub(super) retry_at: Option<i64>,
    /// What a program hears beside the words: that second too, where it is no matter of a moment.
    pub(super) after: AfterFailure,
}

impl GroupSwap {
    /// For 30 seconds the proxy tells waiting requests why the assembly could not start.
    const RETRY_DELAY: f64 = 30.0;
    /// One that fell twice in a row is refused for so long: each try of it takes somebody off the card, and loads for minutes. As long as its
    /// machine counts the falls of a run (the scout's `Watchdog::WINDOW_SEC`). No longer: what felled it may pass — somebody took the memory.
    const FELL_DELAY: f64 = 600.0;

    /// A start that failed before a test begins.
    #[cfg(test)]
    pub(crate) fn record_failure(&mut self, cell: &str, words: String, now: f64) {
        self.keep_failure(cell, (Ended::Failed, AppError::with_status(words, 503)), None, now);
    }

    /// The stop and readiness crossed. The requests that had just been let through need the same mark as a stop during loading.
    pub(super) fn stopped_at_ready(&mut self, cell: &str, now: f64) {
        let error = AppError::with_status(format!("{cell} was stopped as it became ready"), 503);
        self.keep_failure(cell, (Ended::Stopped, error), None, now);
    }

    /// The start of `cell` ended so, in these words.
    pub(super) fn fail(&mut self, view: &GroupView, cell: &str, ended: Ended, error: AppError, now: f64) {
        let settings = view.cell(cell).map(|cell| cell.settings.clone()).filter(|_| ended == Ended::FellAgain);
        self.keep_failure(cell, (ended, error), settings, now);
    }

    fn keep_failure(&mut self, cell: &str, (ended, error): (Ended, AppError), fell_with: Option<String>, now: f64) {
        let unfit = self.failed.remove(cell).and_then(|before| before.unfit);
        let delay = if fell_with.is_some() { Self::FELL_DELAY } else { Self::RETRY_DELAY };
        self.failed.insert(
            cell.to_string(),
            StartFailure { error, at: now as i64, ended, retry_at: (now + delay) as i64, fell_with, unfit },
        );
    }

    /// The start of `cell` just failed. Where what it takes of the card is unknown, and the failure befell the assembly itself, its settings are
    /// remembered: everybody left the card for them, and would leave it for nothing again (#751, point 15) — for good where a process of it `ran`,
    /// for `FELL_DELAY` where none did (#787). None of `ran`: the failure says nothing of the assembly.
    pub(super) fn bar(&mut self, view: &GroupView, cell: &str, ran: Option<bool>, now: f64) {
        let unknown = view.cell(cell).filter(|cell| {
            cell.mover.pair.is_none() && cell.start_need().card.is_none() && !cell.not_its_own() // the start of a check bars no build (#778)
        });
        let (Some(ran), Some(cell), Some(failure)) = (ran, unknown, self.failed.get_mut(cell)) else {
            return;
        };
        let for_good = ran || failure.unfit.as_ref().is_some_and(|unfit| unfit.for_good() && unfit.settings == cell.settings);
        let till = (!for_good).then_some((now + Self::FELL_DELAY) as i64);
        failure.unfit = Some(Unfit { settings: cell.settings.clone(), till });
    }

    /// What nobody leaves a card for `cell` by: with these very settings it did not start on one given to it alone, and on each card that
    /// takes it somebody would have to leave. On a free one it is tried as any.
    pub(super) fn barred(&self, view: &GroupView, cell: &CellView, now: f64) -> Option<&Unfit> {
        self.unfit(cell, now).filter(|_| {
            match cell.mover.choose(&view.rooms, view.group.cards(), &self.free_for(view, Some(&cell.cell))) {
                Choice::Busy(cards) => !cards.into_iter().any(|card| self.goes_beside(view, card, cell)),
                Choice::Unreported(_) | Choice::On(_) | Choice::Refused(_) => false,
            }
        })
    }

    /// This build already failed with the whole card to itself. A retry must cost no resident its place.
    pub(super) fn unfit(&self, cell: &CellView, now: f64) -> Option<&Unfit> {
        let unfit = self.failed.get(&cell.cell)?.unfit.as_ref()?;
        (unfit.settings == cell.settings && unfit.till.is_none_or(|till| now < till as f64)).then_some(unfit)
    }

    /// Whether `cell` goes on the occupied card `card` with nobody gone, by that report alone: the pass decides no start while another group of
    /// the machine makes one.
    fn goes_beside(&self, view: &GroupView, card: u32, cell: &CellView) -> bool {
        self.sharing(view, card).is_some() && self.has_room(view, card, cell, &[], &MachineStarts::default())
    }

    /// What its requests hear of its last start; none once they wait in its queue again. One nobody leaves a card for any more says what a person
    /// can do too, for nothing else brings it there.
    pub(super) fn refusal(&self, view: &GroupView, cell: &CellView, now: f64) -> Option<Refusal> {
        let failure = self.failed.get(&cell.cell)?;
        let barred = self.barred(view, cell, now);
        if barred.is_none() && now >= failure.retry_at as f64 {
            return None;
        }
        let words = if barred.is_some_and(Unfit::for_good) {
            format!(
                "{} — no other assembly leaves the card for it again with these settings: change them, or switch the group off and on",
                failure.error.message
            )
        } else {
            failure.error.message.clone()
        };
        let retry_at = barred.map_or(Some(failure.retry_at), |unfit| Some(unfit.till?.max(failure.retry_at)));
        let said = retry_at.filter(|_| failure.ended == Ended::FellAgain || barred.is_some());
        Some(Refusal { words, retry_at, after: AfterFailure { stopped: failure.stopped(), retry_at: said } })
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
            return Some(&failure.error.message);
        }
        let (words, at) = cell.error.as_ref()?;
        let reset = self.failures_reset_at.max(self.cell_failure_reset_at.get(&cell.cell).copied());
        reset.is_none_or(|reset| at.is_some_and(|at| at > reset)).then_some(words)
    }

    /// The failures kept that still say something: none of an assembly that got ready since, none of settings that are no more, and none of a run
    /// that is over once its machine makes another start of it — somebody asked for it, and its requests wait for that one (#755). Its machine's
    /// own next attempt after a second fall is no such start, nor is the run that loads past its limit.
    pub(super) fn keep_failures(&mut self, view: &GroupView) {
        if !view.group.on {
            self.failed.clear();
        }
        let fresh = view.reported_at.is_some_and(|at| at > self.settled_at);
        let ready = |cell: &CellView| fresh && cell.ready;
        self.failed.retain(|id, failure| {
            view.cell(id).is_some_and(|cell| {
                let started = fresh && cell.on_its_way && cell.falls < ScoutHands::FALLS && failure.ended != Ended::Late;
                let changed = failure.fell_with.as_ref().is_some_and(|settings| *settings != cell.settings);
                !(ready(cell) || started || changed)
            })
        });
        self.idle_refused.retain(|id| view.cell(id).is_some_and(|cell| !ready(cell)));
        self.cell_failure_reset_at.retain(|id, _| view.cell(id).is_some());
    }
}

impl OnDemandMemory {
    /// The failures the groups keep, by assembly: the second each came to nothing, and its words. A stop a person asked for as it loaded is none.
    pub(crate) fn failures(&self) -> BTreeMap<String, (i64, String)> {
        let kept = self.swaps();
        let failed = kept.values().flat_map(|swap| &swap.failed).filter(|(_, failure)| !failure.stopped());
        failed.map(|(cell, failure)| (cell.clone(), (failure.at, failure.error.message.clone()))).collect()
    }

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
        self.wishes.over(cell, "left");
        self.stops.forget(cell);
        if let Some(swap) = self.swaps().get_mut(id) {
            swap.failed.remove(cell);
            swap.idle_refused.remove(cell);
            swap.cell_failure_reset_at.remove(cell);
        }
    }
}
