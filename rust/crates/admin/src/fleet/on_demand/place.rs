//! Who leaves an occupied card of a group for whom, and when (issue #751). The pass decides by it (`plan.rs`) and the group's list says it
//! (`marks.rs`): the page shows what the controller will do, and works out nothing of its own.

use super::beside::MachineStarts;
use super::demand::{Demand, OutputDemand};
use super::switch::{GroupSwap, Lane};
use super::view::{CellView, GroupView};
use rules::Coerce;
use rules::on_demand::{CardShare, Leaver, NoPlace, Room, ShareFacts, ShareStep, Stay};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::BTreeSet;

/// What an occupied card does for an assembly that needs it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Place {
    /// It gets the card once these left: nobody where there is room beside the residents.
    After(Vec<Leaver>),
    /// The same, but one of these did not stop when it was last asked.
    Stuck(Vec<Leaver>),
    /// It cannot have the card, whoever may leave.
    Never(NoPlace),
    /// Its last start failed on a card given to it alone, and nobody leaves for it again (`GroupSwap::barred`).
    Failed,
}

impl Place {
    /// Whether the card is kept for it meanwhile: not for one that cannot have it, nor for one somebody did not stop for.
    pub(super) fn keeps(&self) -> bool {
        matches!(self, Self::After(_))
    }

    /// `{card, leaves, at, why, alone}`: who leaves and the first moment each may, the moment the last of them may, or why nobody does: with
    /// `no-room` the memory that stays short (`Shortfall::json`), with `unmeasured` whose is not known (`cells`). `alone`: what it needs of the
    /// card is unknown, so all that hold something of it leave first, whatever is free. Not where it goes beside those there.
    pub(super) fn json(&self, card: u32, alone: bool) -> Value {
        let alone = alone && *self != Self::After(Vec::new());
        let (leavers, why): (&[Leaver], _) = match self {
            Self::After(leavers) | Self::Stuck(leavers) => (leavers, None),
            Self::Never(NoPlace::NoRoom(_)) => (&[], Some("no-room")),
            Self::Never(NoPlace::Unmeasured(_)) => (&[], Some("unmeasured")),
            Self::Failed => (&[], Some("failed")),
        };
        let leaves: Vec<Value> = leavers.iter().map(|one| json!({"cellId": one.cell, "at": one.at})).collect();
        let mut said = json!({"card": card, "leaves": leaves, "at": self.at(), "why": why, "alone": alone});
        match self {
            Self::Never(NoPlace::NoRoom(short)) => Coerce::extend(&mut said, &short.json()),
            Self::Never(NoPlace::Unmeasured(cells)) => Coerce::put(&mut said, "cells", json!(cells)),
            Self::After(_) | Self::Stuck(_) | Self::Failed => {}
        }
        said
    }

    /// Which of two cards an assembly gets first: beside the residents, then by when they left it; one it cannot have comes last.
    pub(super) fn sooner(&self, other: &Self) -> Ordering {
        let rank = |place: &Self| match place {
            Self::After(_) => 0,
            Self::Stuck(_) => 1,
            Self::Never(_) | Self::Failed => 2,
        };
        rank(self).cmp(&rank(other)).then_with(|| self.at().partial_cmp(&other.at()).unwrap_or(Ordering::Equal))
    }

    /// The first moment all that must leave may; none where nobody must, or nobody does.
    pub(super) fn at(&self) -> Option<f64> {
        match self {
            Self::After(leavers) | Self::Stuck(leavers) => leavers.iter().map(|one| one.at).max_by(f64::total_cmp),
            Self::Never(_) | Self::Failed => None,
        }
    }
}

/// An occupied card of a group at one moment: its residents as the rule weighs them, and the room beside them.
pub(super) struct SharedCard {
    /// The card.
    pub(super) card: u32,
    standing: Vec<(ShareFacts, f64)>,
    /// Those of them that did not stop when they were last asked.
    unstopped: BTreeSet<String>,
    room: Room,
    stay: Stay,
    now: f64,
}

impl SharedCard {
    /// Card `card` as `demand` and the machine's last word have it at `now`; none for a card free or in a swap (`GroupSwap::sharing`). In
    /// the pause after a stop that failed it is weighed as of the pause's end: nobody leaves sooner.
    pub(super) fn of(
        view: &GroupView,
        demand: &Demand,
        swap: &GroupSwap,
        card: u32,
        beside: &MachineStarts,
        now: f64,
    ) -> Option<Self> {
        let lane = swap.sharing(view, card)?;
        Some(Self::occupied(view, demand, swap, (card, lane), beside, now))
    }

    /// Weigh the residents again while a drain is in progress. The waiting build's settings may have changed since it began.
    pub(super) fn occupied(
        view: &GroupView,
        demand: &Demand,
        swap: &GroupSwap,
        (card, lane): (u32, &Lane),
        beside: &MachineStarts,
        now: f64,
    ) -> Self {
        let now = now.max(swap.pause_until);
        let holders = &lane.holders;
        let standing: Vec<(ShareFacts, f64)> = holders
            .iter()
            .filter_map(|(cell, since)| {
                let cell = view.cell(cell)?;
                Some((Self::resident(cell, &demand.of_cell(cell), card, now), swap.place_since(&cell.cell, *since)))
            })
            .collect();
        let unstopped = holders.iter().map(|(cell, _)| cell.clone()).filter(|cell| swap.unstopped.contains_key(cell)).collect();
        let room = swap.room_of(view, card, &[], beside);
        Self { card, standing, unstopped, room, stay: view.stay_for(demand), now }
    }

    /// Publish a smaller drain before stopping anyone if the build now fits beside more residents.
    pub(super) fn spares(&self, next: &CellView, count: usize) -> bool {
        matches!(self.place(next), Place::After(leavers) | Place::Stuck(leavers) if leavers.len() < count)
    }

    /// What the card does for `next`, were it the next in line.
    pub(super) fn place(&self, next: &CellView) -> Place {
        match CardShare::place(&self.on(), &next.waiting(), self.room, self.stay, self.now) {
            Err(why) => Place::Never(why),
            Ok(leavers) if leavers.iter().any(|one| self.unstopped.contains(&one.cell)) => Place::Stuck(leavers),
            Ok(leavers) => Place::After(leavers),
        }
    }

    /// What the card does now for `next`, the next in line.
    pub(super) fn step(&self, next: &CellView) -> ShareStep {
        CardShare::step(&self.on(), &[&next.waiting()], self.room, self.stay, self.now)
    }

    fn on(&self) -> Vec<(&ShareFacts, f64)> {
        self.standing.iter().map(|(facts, since)| (facts, *since)).collect()
    }

    /// One on the card, with what it does now by the word of the proxy.
    fn resident(cell: &CellView, said: &OutputDemand, card: u32, now: f64) -> ShareFacts {
        ShareFacts {
            running: said.running,
            // A queued request the proxy gives no moment of still keeps its resident.
            waiting_since: said.waiting_since.or((said.waiting > 0).then_some(now)),
            last_done: said.last_done,
            ..cell.standing_on(card)
        }
    }
}
