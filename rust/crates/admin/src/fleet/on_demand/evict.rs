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
use super::holders::CardHolder;
use super::switch::{GroupSwap, OnDemandSwitch};
use super::view::GroupView;
use crate::fleet::scout::ScoutCall;
use plumbing::log::Log;

/// What the switch keeps of an assembly of no group it stops on the group's cards, between its passes.
#[derive(Debug, Clone, PartialEq)]
pub struct Eviction {
    /// When the switch first saw it to stop: its mark went to the proxy at that pass.
    pub seen: f64,
    /// When its stop was last asked; none before the first.
    pub asked: Option<f64>,
}

impl OnDemandSwitch<'_> {
    /// The assemblies of no group the controller stops on the group's cards (`CardHolder::stopping`), each once its answers end.
    pub(super) fn evict(&self, view: &GroupView, demand: &Demand, swap: &mut GroupSwap, now: f64) {
        let stopping = |cell: &str| view.held_by.iter().any(|holder| holder.stopping && holder.cell == cell);
        swap.evicting.retain(|cell, _| stopping(cell));
        let heard = view.reported_at.filter(|_| GroupView::current_report(self.app, view.reported_at, now));
        for holder in view.held_by.iter().filter(|holder| holder.stopping) {
            let eviction = swap.evicting.entry(holder.cell.clone()).or_insert(Eviction { seen: now, asked: None });
            let anew = |at: f64| eviction.asked.is_none_or(|asked| at > asked && now >= asked + Self::PAUSE);
            let answers = demand.of_output(&holder.output).running;
            if !heard.is_some_and(anew) || !self.app.outputs.heard(eviction.seen, demand.at) || answers > 0 {
                continue;
            }
            eviction.asked = Some(now);
            self.stop_holder(view, holder);
        }
    }

    /// The stop of `holder` asked of its machine, and said in the journal.
    fn stop_holder(&self, view: &GroupView, holder: &CardHolder) {
        match self.hands.stop(&holder.cell) {
            Ok(()) => Log::line(&format!(
                "[on-demand] {}: {} stopped — an assembly outside the group on the group's cards alone, which came there past its rule",
                view.group.id,
                holder.words()
            )),
            Err(why) if ScoutCall::wrong_machine(&why) => {}
            Err(words) => Log::line(&format!(
                "[on-demand] {}: {} did not stop: {words} — asked again once its machine reports it there anew",
                view.group.id,
                holder.words()
            )),
        }
    }
}
