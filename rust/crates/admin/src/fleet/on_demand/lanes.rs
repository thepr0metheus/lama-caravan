//! The lanes of an on-demand group's swap kept to the group and to its machine's word, at the start of each pass of the switch (issues
//! #302, #317, #454): a lane for the group's card, the assembly of the group its machine names up on a card, and a card outside the
//! group let go of — the assembly on it held to stop there, and to go on with its work on the group's card once it stopped (`leaving`,
//! `move_on`). One reason to change: what the switch takes the cards to be before it decides anything on them.

use super::switch::{GroupSwap, SwapPhase};
use super::view::GroupView;
use crate::domain::on_demand::OnDemandGroup;
use plumbing::log::Log;

impl GroupSwap {
    /// The lanes kept to the group's cards and its machine's word: a lane for each card of the group, with the assemblies
    /// its machine names up there by a report newer than this controller's last change; a lane that names an assembly
    /// the group no longer keeps — taken out, its slot deleted — let go of it (the desk stopped it: `OnDemandGroups::remove`); a card
    /// outside the group let go of once nothing is on it, and the assembly on it held to stop — a card that left the group, or one an
    /// assembly ran on when it joined (issue #454): it moves onto the group's card once it stopped (`leaving`).
    pub(super) fn keep_to(&mut self, view: &GroupView, now: f64) {
        for card in view.group.cards() {
            self.lanes.entry(*card).or_default();
        }
        let fresh = view.reported_at.is_some_and(|at| at > self.settled_at);
        if fresh {
            for cell in view.cells.iter().filter(|cell| cell.up) {
                let Some(card) = cell.card else {
                    continue;
                };
                let lane = self.lanes.entry(card).or_default();
                if !lane.moving().contains(&cell.cell.as_str()) {
                    lane.keep(&cell.cell, now);
                }
            }
            let up =
                |card: u32, cell: &str| view.cells.iter().any(|view| view.up && view.card == Some(card) && view.cell == cell);
            for (card, lane) in &mut self.lanes {
                lane.holders.retain(|(on, _)| up(*card, on));
            }
        }
        for lane in self.lanes.values_mut() {
            let gone = |cell: &str| view.cell(cell).is_none();
            lane.holders.retain(|(cell, _)| !gone(cell));
            if lane.moving().iter().any(|cell| gone(cell)) {
                lane.phase = SwapPhase::Steady;
                (lane.began, lane.idle) = (None, None);
            }
        }
        self.lanes.retain(|card, lane| {
            view.group.cards().contains(card) || lane.phase != SwapPhase::Steady || !lane.holders.is_empty()
        });
        for (card, lane) in &mut self.lanes {
            if view.group.cards().contains(card) || lane.phase != SwapPhase::Steady {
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

    /// Whether an assembly of the group is on its way off a card outside it, onto the group's card (issue #454): the group's card is kept
    /// for it, and no other start is decided meanwhile (`plan.rs`).
    pub fn moving_in(&self, view: &GroupView) -> bool {
        let outside = |card: &u32| !view.group.cards().contains(card);
        self.lanes.iter().any(|(card, lane)| {
            outside(card) && matches!(&lane.phase, SwapPhase::Leaving { from, .. } if view.cell(from).is_some())
        })
    }
}
