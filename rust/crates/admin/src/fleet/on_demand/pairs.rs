//! A pair has a single lifecycle, on its primary lane. Its second board is busy by the very same fact.
//! A queued request has no lane. Neither retries nor the other lane can book half a pair.
use super::beside::MachineStarts;
use super::demand::Demand;
use super::placement::Choice;
use super::switch::{GroupSwap, Lane, OnDemandSwitch, SwapPhase};
use super::view::{CellView, GroupView};
use rules::YieldWhy;

impl CellView {
    /// The card it goes on where a pair comes or leaves: both cards of the group are free then, and it is given one of them anew (`draining`), a pair its first.
    /// None where the last report gives it neither.
    pub(super) fn on_either(&self, view: &GroupView) -> Option<u32> {
        let cards = view.group.cards();
        match self.mover.choose(&view.rooms, cards, &cards.iter().copied().collect()) {
            Choice::On(card) => Some(card),
            Choice::Busy(_) | Choice::Unreported(_) | Choice::Refused(_) => None,
        }
    }

    pub(super) fn short_pair(&self, free: impl Fn(u32) -> Option<f64>) -> Option<String> {
        let pair = self.mover.pair?;
        if self.last_run.get("state")?.as_str()? != "measured" {
            return None;
        }
        self.last_run.get("vramMiB")?.as_array()?.iter().find_map(|row| {
            let card = u32::try_from(row.get("card")?.as_u64()?).ok()?;
            let need = row.get("mib")?.as_f64()?;
            let left = free(card).filter(|_| pair.contains(&card))?;
            (need > left).then(|| {
                format!("{} needs {:.1} GiB of VRAM on GPU {card}, {:.1} GiB free", self.cell, need / 1024., left / 1024.)
            })
        })
    }
}
impl GroupSwap {
    /// A pair can hold up younger requests only if both cards can be cleared for it.
    /// Count the memory of residents it would displace, including those on the other board.
    pub(super) fn can_clear_pair(&self, view: &GroupView, cell: &CellView, beside: &MachineStarts) -> bool {
        let Some([primary, _]) = cell.mover.pair else { return false };
        if !view.held_cards().is_empty() || view.cells.iter().any(|one| one.restarting) {
            return false;
        }
        let gone: Vec<_> = self.lanes.values().flat_map(|lane| lane.holders.iter().map(|(id, _)| id.as_str())).collect();
        let room = |card| self.room_of(view, card, &gone, beside);
        let free = |card| room(card).card.or_else(|| view.rooms.iter().find(|r| r.card == card)?.total_mib);
        room(primary).takes(None, cell.ram_mib()) != Some(false) && cell.short_pair(free).is_none()
    }

    pub(super) fn booked(&self, cell: &str) -> Option<u32> {
        let (card, lane) = self.lane_of(cell)?;
        match &lane.phase {
            SwapPhase::Starting { to, .. } if to == cell => Some(card),
            SwapPhase::Steady if self.holds(cell).is_some() => Some(card),
            _ => None,
        }
    }
    pub(super) fn pair_lane<'a>(&'a self, view: &GroupView, card: u32) -> Option<&'a Lane> {
        let paired = |name: &str| view.cell(name).and_then(|c| c.mover.pair).is_some_and(|p| p.contains(&card));
        self.lanes.values().find(|lane| {
            lane.holders.iter().any(|(id, _)| paired(id))
                || match &lane.phase {
                    SwapPhase::Starting { to, .. } => paired(to),
                    SwapPhase::Draining { from, .. } => from.iter().any(|one| paired(one)),
                    SwapPhase::Leaving { from, .. } => paired(from),
                    SwapPhase::Steady => false,
                }
        })
    }

    pub(super) fn busy_pair(&self, view: &GroupView, card: u32) -> bool {
        // Reserve both GPUs for the pair without reporting it as their current resident.
        let reserved = self.lanes.values().any(|lane| {
            let SwapPhase::Draining { to, .. } = &lane.phase else { return false };
            view.cell(to).and_then(|cell| cell.mover.pair).is_some_and(|pair| pair.contains(&card))
        });
        reserved
            || self.pair_lane(view, card).is_some()
            || view.cells.iter().any(|c| c.mover.pair.is_some_and(|p| p.contains(&card)) && self.stands(view, c))
    }

    /// A new report, an edit or a stopped demand can invalidate a reservation before the next attempt.
    pub(super) fn revoked(&self, view: &GroupView, card: u32, to: &str, demand: &Demand) -> bool {
        let Some(cell) = view.cell(to) else { return true };
        // A start the group did not ask is not the group's to take back (#755).
        if self.lanes.get(&card).is_some_and(Lane::adopted) {
            return false;
        }
        let Some(pair) = cell.mover.pair else {
            // A request can go away while the driver is returning the previous resident's memory.
            return self
                .lanes
                .get(&card)
                .is_some_and(|lane| matches!(lane.phase, SwapPhase::Starting { waiting_vram: true, .. }))
                && demand.of_cell(cell).waiting == 0;
        };
        let requested = self.lanes.get(&card).is_some_and(|lane| lane.idle.is_none());
        let output = demand.of_cell(cell);
        let cancelled = requested && output.waiting == 0 && output.running == 0;
        let other = view.cells.iter().any(|c| c.cell != to && (self.stands(view, c) || self.lane_of(&c.cell).is_some()));
        cancelled
            || pair.first() != Some(&card)
            || other
            || !view.held_cards().is_empty()
            || cell.mover.fit(&view.rooms, view.group.cards()).refusal().is_some()
    }
}

impl OnDemandSwitch<'_> {
    /// A pair waits for both cards. Hold one resident at a time. The proxy confirms the end of its answers before the stop.
    pub(super) fn release_for_pair(
        &self,
        view: &GroupView,
        demand: &Demand,
        swap: &mut GroupSwap,
        waiting: &CellView,
        now: f64,
    ) -> bool {
        let pair = waiting.mover.pair.is_some();
        if !pair && !view.cells.iter().any(|c| c.mover.pair.is_some() && swap.holds(&c.cell).is_some()) {
            return false;
        }
        if view.cells.iter().any(|cell| cell.restarting)
            || !view.held_cards().is_empty()
            || swap.lanes.values().any(|l| l.phase != SwapPhase::Steady)
        {
            return true;
        }
        let (stay, asked) = (view.stay_for(demand), demand.of_cell(waiting).waiting_since);
        let leaves = |holder: &str, since: f64| {
            let since = if swap.brought.contains_key(holder) { 0.0 } else { since };
            let Some(resident) = view.cell(holder) else { return false };
            if resident.loading || (!pair && resident.mover.pair.is_none()) {
                return false;
            }
            let said = demand.of_cell(resident);
            // An idle resident's agent has its pause too (issue #744); one with a queue keeps its place for its slice.
            let busy = said.waiting > 0 || said.running > 0;
            // A request of its own queue older than the pair's is the first in line: stopped for the pair, it would load again for that one.
            let first = pair && said.waiting_since.zip(asked).is_some_and(|(own, asked)| own < asked);
            let keeps = if busy {
                // A check gives way to everybody who works with the models, however long the one that answers has had the card.
                first || waiting.for_check() || now - since < stay.slice
            } else {
                stay.quiet_at(said.last_done, since) > now
            };
            !keeps && (pair || said.running == 0)
        };
        let next = swap.lanes.iter().find_map(|(card, lane)| {
            let leaver = lane.holders.iter().find(|(holder, since)| leaves(holder, *since));
            leaver.map(|(holder, _)| (*card, holder.clone()))
        });
        if let Some((card, holder)) = next
            && self.may_come(view, swap, (&waiting.cell, waiting.on_either(view)), now) == Some(true)
        {
            let lane = swap.lanes.entry(card).or_default();
            lane.phase = SwapPhase::Draining { from: vec![holder], to: waiting.cell.clone(), why: YieldWhy::NoRoom, since: now };
            lane.began = Some(now);
        }
        true
    }
}
