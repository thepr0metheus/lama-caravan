//! The stop of an assembly of no group on the cards of a group switched on (issue #355), the owner's exception to the rule of #333 of
//! 2026-12-01: «разрешено останавливать чужую сборку только если она находится на видеокарте включённой группы; никогда не
//! останавливать её на другой карте или для выключенной группы». Such an assembly came onto the cards past the group's rule — a machine
//! that did not hear its controller, or a scout older than the rule, started what it kept —, and it takes no requests
//! (`CardHolder::barred`). Which one the controller stops is `CardHolder::stopping`, read with the rest of what holds the cards
//! (`holders.rs`): only one every fact puts on the cards of a group switched on alone. Every other holder is the operator's to stop.
//!
//! It is stopped as the board's Stop stops it, the way an assembly of the group gives its card up: once the proxy has said the answers it
//! let in before the mark, and none of them runs — an answer that runs is never cut. Its stop is asked by its machine's word heard
//! lately, once for each report that still names it there after the last stop, and not again within `PAUSE` of the last: a second stop
//! of a run its machine has stopped already is not nothing — the scout then looks for what holds the run's port (`Cells::reclaim`). The
//! journal says each stop, and why.

use super::demand::Demand;
use super::departure::Departure;
use super::stopping::StopAsked;
use super::switch::{GroupSwap, OnDemandSwitch};
use super::view::GroupView;
use crate::fleet::scout::ScoutCall;
use plumbing::log::Log;

/// What the switch keeps of an assembly of no group it stops on the group's cards, between its passes.
#[derive(Debug, Clone)]
pub struct Eviction {
    /// When the switch first saw it to stop: its mark went to the proxy at that pass.
    pub seen: f64,
    /// An explicit removal also stops a build on an inactive group or outside the group's current cards.
    pub(super) removal: Option<Departure>,
    /// When its stop was last asked, or ended where it did; none before the first.
    pub asked: Option<f64>,
    /// The stop its machine has not answered yet, and who it is in the words of the journal.
    pub(super) stop: Option<(StopAsked, String)>,
}

impl Eviction {
    /// One first seen at `now`.
    pub(super) fn seen(now: f64) -> Self {
        Self { seen: now, asked: None, stop: None, removal: None }
    }
}

impl OnDemandSwitch<'_> {
    /// The assemblies of no group the controller stops on the group's cards (`CardHolder::stopping`), each once its answers end.
    pub(super) fn evict(&self, view: &GroupView, demand: &Demand, swap: &mut GroupSwap, now: f64) {
        let stopping = |cell: &str| view.held_by.iter().any(|holder| holder.stopping && holder.cell == cell);
        // A report may take it off the card before its stop is answered: how that ended is said all the same.
        swap.evicting.retain(|cell, eviction| {
            if eviction.stop.is_some() {
                return true;
            }
            if eviction.removal.as_ref().is_some_and(|run| run.belongs(self.app, view, cell)) {
                return true;
            }
            eviction.removal = None;
            stopping(cell)
        });
        let heard = view.reported_at.filter(|_| GroupView::current_report(self.app, view.reported_at, now));
        for holder in view.held_by.iter().filter(|holder| holder.stopping) {
            let eviction = swap.evicting.entry(holder.cell.clone()).or_insert_with(|| Eviction::seen(now));
            if eviction.removal.is_some() {
                continue;
            }
            let anew = |at: f64| eviction.asked.is_none_or(|asked| at > asked && now >= asked + Self::PAUSE);
            let answers = demand.of_output(&holder.output).running + demand.of_page(&holder.cell).running;
            let waits = eviction.stop.is_some() || !self.app.outputs.heard(eviction.seen, demand.at) || answers > 0;
            if waits || !heard.is_some_and(anew) {
                continue;
            }
            eviction.asked = Some(now);
            eviction.stop = Some((self.hands.stop(&view.group.host, &holder.cell), holder.words()));
        }
        for (cell, eviction) in &mut swap.evicting {
            if let Some(run) = &eviction.removal
                && eviction.stop.is_none()
                && heard.is_some()
                && self.app.outputs.heard(eviction.seen, demand.at)
                && run.finished(demand, cell)
            {
                eviction.stop = Some((self.hands.stop(&view.group.host, cell), cell.clone()));
            }
            self.evicted(view, eviction);
        }
    }

    /// The stop of `eviction`, where its machine answered it, said in the journal. The rest before the next one counts from its end.
    fn evicted(&self, view: &GroupView, eviction: &mut Eviction) {
        let Some(((said, at), who)) = eviction.stop.as_ref().and_then(|(stop, who)| Some((stop.end(self.app.now())?, who)))
        else {
            return;
        };
        let group = &view.group.id;
        match (eviction.removal.take(), said) {
            (Some(_), Ok(())) => Log::line(&format!("[on-demand] {group}: {who} stopped after removal")),
            (None, Ok(())) => Log::line(&format!(
                "[on-demand] {group}: {who} stopped — an assembly outside the group on the group's cards alone, which came there past its rule"
            )),
            (_, Err(why)) if ScoutCall::wrong_machine(&why) => {}
            (Some(_), Err(words)) => Log::line(&format!("[on-demand] {group}: {who} did not stop after removal: {words}")),
            (None, Err(words)) => Log::line(&format!(
                "[on-demand] {group}: {who} did not stop: {words} — asked again once its machine reports it there anew"
            )),
        }
        eviction.asked = Some(at);
        eviction.stop = None;
    }
}
