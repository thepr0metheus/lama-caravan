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
use super::placement::Choice;
use super::stopping::StopAsked;
use super::switch::{GroupSwap, OnDemandMemory, OnDemandSwitch};
use super::view::GroupView;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::scout::ScoutCall;
use plumbing::log::Log;
use rules::AppError;
use std::collections::BTreeSet;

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

impl GroupSwap {
    /// Whether the machine of `cell` was told to stop it as it left a group, or as it stood on the group's cards outside it, and has yet to answer.
    pub(super) fn being_stopped(&self, cell: &str) -> bool {
        self.evicting.get(cell).is_some_and(|eviction| eviction.stop.is_some())
    }

    /// Whether `cell` was taken out of the group, leaves its machine, and another assembly there answers to its name (`Departure`).
    pub(super) fn leaves_a_shared_name(&self, cell: &str) -> bool {
        self.evicting.get(cell).and_then(|eviction| eviction.removal.as_ref()).is_some_and(Departure::shares_its_name)
    }

    /// Those taken out of the group whose card somebody of it waits for now, by the rule that gives the cards out (`in_line`).
    fn waited_for(&self, view: &GroupView, demand: &Demand, now: f64) -> BTreeSet<String> {
        let free = self.free_for(view, None);
        let wanted: BTreeSet<u32> = self
            .in_line(view, demand, now)
            .into_iter()
            .filter_map(|next| match next.mover.choose(&view.rooms, view.group.cards(), &free) {
                Choice::Busy(cards) => Some(cards),
                Choice::On(_) | Choice::Unreported(_) | Choice::Refused(_) => None,
            })
            .flatten()
            .collect();
        let leaving = view.held_by.iter().filter(|holder| self.evicting.contains_key(&holder.cell));
        let stands = |cards: &[u32]| cards.iter().any(|card| wanted.contains(card));
        // One whose cards nobody can name stands on each of the group's.
        leaving
            .filter(|holder| stands(holder.cards.as_deref().unwrap_or_else(|| view.group.cards())))
            .map(|holder| holder.cell.clone())
            .collect()
    }
}

impl OnDemandMemory {
    /// `group` was just written: a stop under way goes with its assembly into it, and its end is this group's to wait for (#793).
    pub(super) fn stops_follow(&self, group: &OnDemandGroup) {
        let mut swaps = self.swaps();
        for cell in &group.cells {
            let elsewhere = swaps.iter_mut().filter(|(id, _)| **id != group.id).find_map(|(_, swap)| swap.evicting.remove(cell));
            if let Some(eviction) = elsewhere.filter(|eviction| eviction.stop.is_some()) {
                swaps.entry(group.id.clone()).or_default().evicting.insert(cell.clone(), eviction);
            }
        }
    }
}

impl OnDemandSwitch<'_> {
    /// Whether a stop of one of the group's own assemblies is under way: it was asked before the group had the assembly, and the machine stops it all the
    /// same (#793). The group decides nothing until the machine has answered. One that stopped left its card then, whatever a report of before says;
    /// one that did not stop serves on.
    pub(super) fn waits_for_stop(&self, view: &GroupView, swap: &mut GroupSwap) -> bool {
        let own: Vec<&str> = view.cells.iter().map(|cell| cell.cell.as_str()).filter(|cell| swap.being_stopped(cell)).collect();
        for cell in &own {
            let Some(end) = swap.evicting.get_mut(*cell).and_then(|eviction| self.evicted(view, eviction)) else {
                continue;
            };
            swap.evicting.remove(*cell);
            if let Ok(at) = end {
                swap.settled_at = at;
                swap.lanes.values_mut().filter(|lane| lane.held(cell).is_some()).for_each(|lane| lane.leave(cell, at));
            }
        }
        own.iter().any(|cell| swap.being_stopped(cell))
    }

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
        let waited = swap.waited_for(view, demand, now);
        for (cell, eviction) in &mut swap.evicting {
            if eviction.stop.is_none()
                && let Some(run) = &mut eviction.removal
            {
                let quiet = heard.is_some() && run.finished(demand, cell);
                if run.turns_its_name(self.app, cell, heard.is_some(), quiet, waited.contains(cell)) {
                    eviction.seen = now;
                } else if quiet && run.mark().is_some() && self.app.outputs.heard(eviction.seen, demand.at) {
                    eviction.stop = Some((self.hands.stop(&view.group.host, cell), cell.clone()));
                }
            }
            // The journal says how it ended: nobody of the group waits for it.
            drop(self.evicted(view, eviction));
        }
    }

    /// The stop of `eviction`, where its machine answered it, said in the journal: when it stopped, or that it did not. The rest before the next one
    /// counts from its end.
    fn evicted(&self, view: &GroupView, eviction: &mut Eviction) -> Option<Result<f64, AppError>> {
        let (stop, who) = eviction.stop.as_ref()?;
        let (said, at) = stop.end(self.app.now())?;
        let end = said.clone().map(|()| at);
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
        Some(end)
    }
}
