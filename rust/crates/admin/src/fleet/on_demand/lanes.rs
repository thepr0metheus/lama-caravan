//! The lanes of an on-demand group's swap kept to the group and to its machine's word, at the start of each pass of the switch (issues
//! #302, #317, #454): a lane for the group's card, the assembly of the group its machine names up on a card, and a card outside the
//! group let go of — the assembly on it held to stop there, and to go on with its work on the group's card once it stopped (`leaving`,
//! `move_on`). One reason to change: what the switch takes the cards to be before it decides anything on them.

use super::switch::{GroupSwap, Lane, OnDemandSwitch, SwapPhase};
use super::view::GroupView;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::reports::HostReport;
use plumbing::log::Log;

impl Lane {
    /// Takes just `cell` off the card, which it left at `now`.
    pub fn leave(&mut self, cell: &str, now: f64) {
        self.holders.retain(|(on, _)| on != cell);
        self.left_at = Some(now);
    }

    /// Lets go of the swap under way with nothing said of it: the rule gives the card anew. But for one whose stop is under way: its machine stops it
    /// all the same, and it stays held until then.
    pub(super) fn settle(&mut self) {
        (self.idle, self.gone_since, self.for_check) = (None, None, false);
        self.stopped.clear();
        (self.phase, self.began) = match &self.stopping {
            Some(stop) => (SwapPhase::Leaving { from: stop.cell.clone(), since: stop.asked_at }, self.began),
            None => (SwapPhase::Steady, None),
        };
    }

    /// Whether a run left the card within the minute before `since`: a start is asked again that long (`OnDemandSwitch::TRIES`).
    pub(super) fn left_lately(&self, since: f64) -> bool {
        self.left_at.is_some_and(|left| since - left <= OnDemandSwitch::RETRY_EVERY * f64::from(OnDemandSwitch::TRIES))
    }

    /// Keeps the residents `stays` names: the others left by `now`.
    fn keep_only(&mut self, stays: impl Fn(&str) -> bool, now: f64) {
        let before = self.holders.len();
        self.holders.retain(|(on, _)| stays(on));
        if self.holders.len() < before {
            self.left_at = Some(now);
        }
    }
}

impl GroupSwap {
    /// The lanes kept to the group's cards and its machine's word: a lane for each card of the group, with the assemblies
    /// its machine names up there by a report newer than this controller's last change; a lane that names an assembly
    /// the group no longer keeps — taken out, its slot deleted — let go of it (the desk stopped it: `OnDemandGroups::remove`); a card
    /// outside the group let go of once nothing is on it, and the assembly on it held to stop — a card that left the group, or one an
    /// assembly ran on when it joined (issue #454): it moves onto the group's card once it stopped (`leaving`). Unless the group `may` start it there: until
    /// then it works on where it is (#793).
    pub(super) fn keep_to(&mut self, view: &GroupView, now: f64, may: bool) {
        for card in view.group.cards() {
            self.lanes.entry(*card).or_default();
        }
        if view.reported_at.is_some_and(|at| at > self.settled_at) {
            self.reported_holders(view, now);
        }
        let held = view.held_cards();
        for (card, lane) in &mut self.lanes {
            let gone = |cell: &str| view.cell(cell).is_none();
            lane.keep_only(|cell| !gone(cell), now);
            if held.contains(card) {
                lane.left_at = Some(now);
            }
            // The stop of one that is gone is no longer the group's to wait for.
            lane.stopping = lane.stopping.take().filter(|stop| !gone(&stop.cell));
            if lane.moving().iter().any(|cell| gone(cell)) {
                lane.settle();
            }
        }
        self.lanes.retain(|card, lane| {
            view.group.cards().contains(card) || lane.phase != SwapPhase::Steady || !lane.holders.is_empty()
        });
        for (card, lane) in &mut self.lanes {
            if view.group.cards().contains(card) {
                continue;
            }
            // One held to stop here is let back. One told to stop already goes, and one that a person's switch lets go stops as ever.
            if view.group.on && !may && matches!(lane.phase, SwapPhase::Leaving { .. }) && !lane.stops() {
                lane.settle();
            }
            if (view.group.on && !may) || lane.phase != SwapPhase::Steady {
                continue;
            }
            if let Some((from, _)) = lane.holders.first().cloned() {
                let then = if view.group.on {
                    format!(", and goes on with its work on {}", OnDemandGroup::words_of(view.group.cards()))
                } else {
                    String::new()
                };
                Log::line(&format!(
                    "[on-demand] {}: {from} is on GPU {card}, outside the group — it stops there once its answers end{then}",
                    view.group.id
                ));
                lane.began = Some(now);
                lane.phase = SwapPhase::Leaving { from, since: now };
            }
        }
    }

    /// Keep the runs the machine names on each card in a report newer than the last swap.
    fn reported_holders(&mut self, view: &GroupView, now: f64) {
        for cell in view.cells.iter().filter(|cell| cell.up) {
            let Some(card) = cell.card else {
                continue;
            };
            let lane = self.lanes.entry(card).or_default();
            if !lane.moving().contains(&cell.cell.as_str()) {
                // A run that began after its place was kept is another one, started again past the switch: its turn begins anew.
                let again = |since: f64| cell.started_at.is_some_and(|at| at as f64 > since + HostReport::STEADY_SECONDS as f64);
                if lane.held(&cell.cell).is_some_and(again) {
                    lane.leave(&cell.cell, now);
                }
                lane.keep(&cell.cell, now);
            }
        }
        let up = |card: u32, cell: &str| view.cells.iter().any(|view| view.up && view.card == Some(card) && view.cell == cell);
        for (card, lane) in &mut self.lanes {
            lane.keep_only(|on| up(*card, on), now);
        }
    }

    /// Whether an assembly of the group is on its way off a card outside it, onto the group's card (issue #454): the group's card is kept
    /// for it, and no other start is decided meanwhile (`plan.rs`).
    pub fn moving_in(&self, view: &GroupView) -> bool {
        let outside = |card: &u32| !view.group.cards().contains(card);
        self.lanes.iter().any(|(card, lane)| {
            outside(card) && matches!(&lane.phase, SwapPhase::Leaving { from, .. } if view.cell(from).is_some())
        })
    }
}
