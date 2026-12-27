//! Where a request would take a group's assembly (issues #302, #317, #375), using the same free cards as a pass in `plan.rs`.
//! `goes` names the destination. `waits` (`marks.rs`) also accounts for queues and memory on an occupied card (issue #468).

use super::placement::Choice;
use super::switch::{GroupSwap, Lane, SwapPhase};
use super::view::{CellView, GroupView};
use serde_json::{Value, json};
use std::collections::BTreeSet;

impl GroupSwap {
    /// Whether its machine's word stands `cell` on its card, whoever started it: on its way up, or up by a report newer than this
    /// controller's last change of the group's cards.
    pub fn stands(&self, view: &GroupView, cell: &CellView) -> bool {
        cell.restarting || cell.unconfirmed || cell.coming || self.reported_up(view, cell)
    }

    /// The cards of the group a pass may start an assembly on now: steady with nobody on them — a card no pass went over yet is —,
    /// held by no assembly of no group, and no card another assembly of the group stands on by its machine's word. `cell` is the
    /// assembly asked about: the card it stands on itself is no other's. One rule for the pass and for the list.
    pub fn free_for(&self, view: &GroupView, cell: Option<&str>) -> BTreeSet<u32> {
        let held = view.held_cards();
        let steady =
            |card: &u32| self.lanes.get(card).is_none_or(|lane| lane.phase == SwapPhase::Steady && lane.holders.is_empty());
        let others = view.cells.iter().filter(|other| Some(other.cell.as_str()) != cell);
        let stood: BTreeSet<u32> = others.filter(|other| self.stands(view, other)).filter_map(|other| other.card).collect();
        view.group
            .cards()
            .iter()
            .copied()
            .filter(|card| !held.contains(card) && !self.busy_pair(view, *card) && steady(card) && !stood.contains(card))
            .collect()
    }

    /// The assembly of the group on its way onto `card`: the one a swap brings, else one its machine's word stands there.
    fn coming_onto(&self, view: &GroupView, card: u32) -> Option<String> {
        let swapped = self
            .pair_lane(view, card)
            .or_else(|| self.lanes.get(&card))
            .and_then(|lane| lane.moving().last().map(|cell| (*cell).to_string()));
        let stood = || {
            view.cells
                .iter()
                .filter(|cell| {
                    (cell.card == Some(card) || cell.mover.pair.is_some_and(|p| p.contains(&card))) && self.stands(view, cell)
                })
                .min_by_key(|cell| !cell.arriving())
                .map(|cell| cell.cell.clone())
        };
        swapped.or_else(stood)
    }

    /// An occupied card ready to consider the next request. An assembly already coming onto it has that place first, and one that runs with a check's
    /// passes has the card to itself: nobody measured what it takes (#778).
    pub(super) fn sharing(&self, view: &GroupView, card: u32) -> Option<&Lane> {
        let checked = view.cells.iter().any(|cell| cell.card == Some(card) && cell.other_run.is_some());
        if checked || self.busy_pair(view, card) {
            return None;
        }
        let lane = self.lanes.get(&card)?;
        let arriving = view.cells.iter().any(|cell| cell.card == Some(card) && cell.arriving());
        (lane.phase == SwapPhase::Steady && !lane.holders.is_empty() && !arriving).then_some(lane)
    }
}

/// Where a request takes an assembly off every card now.
#[derive(Debug, Clone, PartialEq)]
pub enum Course {
    /// No placement decision until the next reading.
    Unreported(u32),
    /// No card of the group takes it: the refusal in words (`CardFit::refusal`).
    Refused(String),
    /// A free card takes it: the next pass starts it there.
    Free(u32),
    /// Only cards an assembly of no group holds take it (`heldBy`): the group waits for the operator.
    Held,
    /// A card with residents can start another assembly if there is enough memory.
    Sharing(u32),
    /// Every card that takes it is in a swap, or another assembly of the group is on its way onto it: the first of them, and that one.
    Behind {
        /// The card.
        card: u32,
        /// The assembly coming onto it, where one is known.
        first: Option<String>,
    },
}

impl Course {
    /// The course of `cell` of `view`, by `swap` as it stands.
    pub fn of(view: &GroupView, swap: &GroupSwap, cell: &CellView) -> Self {
        let held = view.held_cards();
        let free = swap.free_for(view, Some(&cell.cell));
        let taken = match cell.mover.choose(&view.rooms, view.group.cards(), &free) {
            Choice::Unreported(card) => return view.lost(cell).map_or(Self::Unreported(card), Self::Refused),
            Choice::Refused(words) => return Self::Refused(words),
            Choice::On(card) => return Self::Free(card),
            Choice::Busy(taken) => taken,
        };
        if cell.mover.pair.is_some() && !held.is_empty() {
            return Self::Held;
        }
        let Some(card) = taken.into_iter().filter(|n| !free.contains(n)).find(|card| !held.contains(card)) else {
            return Self::Held;
        };
        if cell.mover.pair.is_none() && swap.sharing(view, card).is_some() {
            return Self::Sharing(card);
        }
        Self::Behind { card, first: swap.coming_onto(view, card) }
    }
}

/// Where a request that came now finds an assembly of a group (issue #375): the `goes` of its row in the group's list, said whether a
/// request waits or not. Never nothing: a card none is for has its reason.
#[derive(Debug, Clone, PartialEq)]
pub enum Goes {
    /// A missing card reading.
    Unreported(u32),
    /// Its group is switched off: nothing comes onto its cards.
    Off,
    /// Its machine is silent (issue #761): a request hears that, and goes nowhere.
    Silent,
    /// Its start failed, and its requests hear why a while (`GroupSwap::failed`).
    Failed,
    /// No card of the group takes it (`cardFit.words`).
    Nowhere,
    /// On this card, or on its way onto it: by the switch's lane, or by its machine's word.
    On(u32),
    /// This card is free and takes it: the next pass starts it there.
    Free(u32),
    /// Other assemblies of the group are on this card or coming onto it.
    Busy(u32),
    /// Only cards an assembly of no group holds take it (`heldBy`).
    Held,
}

impl Goes {
    /// Where a request would take `cell` of `view` now, by `swap` as it stands: off first, as a request to it hears, then its machine's
    /// silence; then a start that failed — but for the refusal of one no card takes, which is no failure of a moment —; then the card it
    /// is on, which is free for it while a check has it run there (#778): that run stops at the request; then its course.
    pub fn of(view: &GroupView, swap: &GroupSwap, cell: &CellView, now: f64) -> Self {
        if !view.group.on {
            return Self::Off;
        }
        if view.silence.is_some() {
            return Self::Silent;
        }
        if !swap.reported_ready(view, cell) && swap.blocks_retry(view, cell, now) {
            let refused = cell.mover.fit(&view.rooms, view.group.cards()).refusal().is_some();
            return if refused { Self::Nowhere } else { Self::Failed };
        }
        let stood = cell.card.filter(|_| swap.stands(view, cell));
        if let Some(card) = swap.lane_of(&cell.cell).map(|(card, _)| card).or(stood) {
            return if cell.other_run.is_some() { Self::Free(card) } else { Self::On(card) };
        }
        match Course::of(view, swap, cell) {
            Course::Unreported(card) => Self::Unreported(card),
            Course::Refused(_) => Self::Nowhere,
            Course::Free(card) => Self::Free(card),
            Course::Held => Self::Held,
            Course::Sharing(card) | Course::Behind { card, .. } => Self::Busy(card),
        }
    }

    /// `{card, reason}`: `card` null where it goes on none, and `reason` why — `off`, `silent`, `failed`, `none`, `on`, `free`, `busy`, `held`.
    pub fn json(&self) -> Value {
        let (card, reason) = match self {
            Self::Unreported(card) => (Some(*card), "unreported"),
            Self::Off => (None, "off"),
            Self::Silent => (None, "silent"),
            Self::Failed => (None, "failed"),
            Self::Nowhere => (None, "none"),
            Self::On(card) => (Some(*card), "on"),
            Self::Free(card) => (Some(*card), "free"),
            Self::Busy(card) => (Some(*card), "busy"),
            Self::Held => (None, "held"),
        };
        json!({"card": card, "reason": reason})
    }
}
