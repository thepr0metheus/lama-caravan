//! A pass over the steady cards of a group switched on. The oldest waiting request goes first. Its assembly can start on a free card
//! that takes it (`Mover::choose`) or beside residents when there is room (`CardShare`, issue #468). When the card or the machine is
//! short of memory, the rule can make room by draining an idle resident of the group. Where no card takes the assembly, its requests
//! hear why. The group starts its assemblies without requests in joining order when there is room, including beside residents
//! (issue #470). An unweighed first start can still take an empty card (issue #333).
//!
//! One start at a time on a machine, and only by a report of the machine newer than this controller's last change and heard steadily: the
//! memory of the machine is one for every card, and a start is weighed against it by figures that include the start before it — the
//! starts of the machine's other groups too (issue #454, `beside.rs`). A card an assembly outside the group holds is given nobody, and the
//! group's card is kept for an assembly of the group on its way onto it from another card (`GroupSwap::moving_in`).

use super::beside::MachineStarts;
use super::demand::{Demand, OutputDemand};
use super::placement::Choice;
use super::switch::{GroupSwap, OnDemandSwitch, SwapPhase};
use super::view::{CellView, GroupView};
use plumbing::log::Log;
use rules::YieldWhy;
use rules::on_demand::{CardShare, ShareFacts, ShareStep};
use std::collections::BTreeSet;

/// Why the switch starts an assembly on its group's card: the words of the journal, whether nobody waits for it, and when its
/// start is first asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StartWhy {
    /// A request of it waits.
    Request,
    /// The group is switched on, and nobody waits (issue #333).
    Idle,
    /// It stopped on this card, outside the group, to go on with its work on the group's (issue #454).
    Moved(u32),
}

impl StartWhy {
    fn words(self) -> String {
        match self {
            Self::Request => "its request waits".to_string(),
            Self::Idle => "switched on, no request waits".to_string(),
            Self::Moved(card) => format!("it goes on with its work there, stopped on GPU {card} outside the group"),
        }
    }

    /// Whether the start is made with no request waiting for it: one that fails is not tried again for nobody (`GroupSwap::idle_refused`).
    /// A move waits for none — the requests it had wait in its queue, and still start it by the rule.
    fn unasked(self) -> bool {
        !matches!(self, Self::Request)
    }

    /// When the start is first asked: right after a stop, the machine's memory is its own to give back first (`AFTER_STOP`).
    fn first_try(self, now: f64) -> f64 {
        match self {
            Self::Moved(_) => now + OnDemandSwitch::AFTER_STOP,
            Self::Request | Self::Idle => now,
        }
    }
}

impl OnDemandSwitch<'_> {
    /// The steady cards of the group, decided; `beside` the starts under way on the other groups of its machine.
    pub(super) fn plan(&self, view: &GroupView, demand: &Demand, swap: &mut GroupSwap, beside: &MachineStarts, now: f64) {
        // A request puts the assembly back in the ordinary queue even while the machine's report is pending.
        swap.yielded.retain(|cell, (_, stopped_at)| {
            !view.reported_at.is_some_and(|at| at > *stopped_at)
                && view.cell(cell).is_some_and(|cell| demand.of_output(&cell.output).waiting == 0)
        });
        if now < swap.pause_until {
            return;
        }
        let held = view.held_cards();
        let fresh = view.reported_at.is_some_and(|at| at > swap.settled_at);
        let quiet = !swap.starting() && !beside.any() && !swap.moving_in(view);
        let mut gate = fresh && GroupView::current_report(self.app, view.reported_at, now) && quiet;
        // An assembly its machine names up or on its way up stands on its card, whoever started it (`GroupSwap::stands`); the free cards
        // are the ones the group's list reads too (`GroupSwap::free_for`).
        let on_card = |swap: &GroupSwap, cell: &CellView| swap.lane_of(&cell.cell).is_some() || swap.stands(view, cell);
        let mut free: BTreeSet<u32> = swap.free_for(view, None);
        let mut waiting: Vec<(&CellView, f64)> = view
            .cells
            .iter()
            .filter(|cell| !on_card(swap, cell) && !swap.blocks_retry(&cell.cell, now))
            .filter_map(|cell| Some((cell, demand.of_output(&cell.output).waiting_since?)))
            .collect();
        waiting.sort_by(|left, right| left.1.total_cmp(&right.1));
        let mut queued: Vec<(&CellView, Vec<u32>)> = Vec::new();
        for (cell, _) in &waiting {
            match cell.mover.choose(&view.rooms, view.group.cards(), &free) {
                Choice::Refused(words) => self.refuse(view, swap, &cell.cell, words, now),
                Choice::On(card) => {
                    free.remove(&card);
                    if cell.mover.pair.is_some() {
                        free.clear();
                    }
                    if gate {
                        gate = false;
                        self.start_on(view, swap, card, &cell.cell, StartWhy::Request, now);
                    }
                }
                Choice::Busy(cards) => queued.push((cell, cards.into_iter().filter(|card| !held.contains(card)).collect())),
            }
        }
        if gate
            && let Some((next, _)) = queued.first()
            && self.release_for_pair(view, demand, swap, next, now)
        {
            return;
        }
        queued.retain(|(c, _)| c.mover.pair.is_none());
        if gate && !self.shares(view, demand, swap, beside, &queued, now) {
            self.take_idle(view, demand, swap, &free, beside, now);
        }
    }

    /// Make at most one decision for an occupied card. The caller supplies fresh proxy demand and opens the same gate as a free start.
    fn shares(
        &self,
        view: &GroupView,
        demand: &Demand,
        swap: &mut GroupSwap,
        beside: &MachineStarts,
        queued: &[(&CellView, Vec<u32>)],
        now: f64,
    ) -> bool {
        let slice = view.group.slice_minutes as f64 * 60.0;
        for &card in view.group.cards() {
            let Some(lane) = swap.sharing(view, card) else {
                continue;
            };
            let waiting: Vec<ShareFacts> = queued
                .iter()
                .filter(|(_, cards)| cards.contains(&card))
                .map(|(cell, _)| Self::share_facts(cell, &demand.of_output(&cell.output)))
                .collect();
            if waiting.is_empty() {
                continue;
            }
            let residents: Vec<(ShareFacts, f64)> = lane
                .holders
                .iter()
                .filter_map(|(cell, since)| {
                    let cell = view.cell(cell)?;
                    let said = demand.of_output(&cell.output);
                    Self::resident_facts(cell, &said, card).map(|facts| (facts, *since))
                })
                .collect();
            let standing: Vec<_> = residents.iter().map(|(facts, since)| (facts, *since)).collect();
            let waiting: Vec<_> = waiting.iter().collect();
            let room = swap.room_of(view, card, &[], beside);
            match CardShare::step(&standing, &waiting, room, slice, now) {
                ShareStep::Keep => continue,
                ShareStep::Join(cell) => self.start_on(view, swap, card, &cell, StartWhy::Request, now),
                ShareStep::MakeRoom { from, to } => {
                    Log::line(&format!(
                        "[on-demand] {}: {from} gives GPU {card} to {to} for no room once its answers end",
                        view.group.id
                    ));
                    let lane = swap.lanes.entry(card).or_default();
                    lane.began = Some(now);
                    lane.phase = SwapPhase::Draining { from, to, why: YieldWhy::NoRoom, since: now };
                }
            }
            return true;
        }
        false
    }

    fn resident_facts(cell: &CellView, said: &OutputDemand, card: u32) -> Option<ShareFacts> {
        // A queued request with no timestamp still protects its resident.
        let queue_unsaid = said.waiting > 0 && said.waiting_since.is_none();
        if queue_unsaid {
            return None;
        }
        let mut facts = Self::share_facts(cell, said);
        // Only change the credit for an already measured resident. The waiting copy still needs its startup cost.
        if facts.card_mib.is_some()
            && let Some(&held) = cell.resident_mib.as_ref().and_then(|cards| cards.get(&card))
        {
            facts.card_mib = Some(held);
        }
        Some(facts)
    }

    fn share_facts(cell: &CellView, said: &OutputDemand) -> ShareFacts {
        let need = cell.start_need();
        ShareFacts {
            cell: cell.cell.clone(),
            running: said.running,
            waiting_since: said.waiting_since,
            last_done: said.last_done,
            card_mib: need.card,
            ram_mib: need.ram,
        }
    }

    /// Start one assembly without requests, in joining order, where the card and the machine have room (issue #470).
    fn take_idle(
        &self,
        view: &GroupView,
        demand: &Demand,
        swap: &mut GroupSwap,
        free: &BTreeSet<u32>,
        beside: &MachineStarts,
        now: f64,
    ) {
        let held = view.held_cards();
        let rooms: Vec<_> = view
            .group
            .cards()
            .iter()
            .copied()
            .filter_map(|card| {
                let empty = free.contains(&card);
                let shared = !held.contains(&card) && swap.sharing(view, card).is_some();
                (empty || shared).then(|| (card, empty, swap.room_of(view, card, &[], beside)))
            })
            .collect();
        let ready = |cell: &&CellView| {
            let said = demand.of_output(&cell.output);
            swap.lane_of(&cell.cell).is_none()
                && !cell.unconfirmed
                && !cell.up
                && !cell.coming
                && !swap.blocks_retry(&cell.cell, now)
                && !swap.idle_refused.contains(&cell.cell)
                && said.waiting == 0
                && said.running == 0
        };
        let first = view.cells.iter().filter(ready).find_map(|cell| {
            if cell.mover.pair.is_some() && free.len() != 2 {
                return None;
            }
            let need = cell.start_need();
            let yielded_on = swap.yielded.get(&cell.cell).map(|(card, _)| *card);
            let available = rooms
                .iter()
                .filter_map(|&(card, empty, room)| {
                    let fits = match room.takes(need.card, need.ram) {
                        Some(fits) => fits,
                        // An empty card can try its first unweighed start through the scout's checks (issue #333).
                        None => empty,
                    };
                    (yielded_on != Some(card) && fits).then_some(card)
                })
                .collect();
            match cell.mover.choose(&view.rooms, view.group.cards(), &available) {
                Choice::On(card) => Some((cell, card)),
                Choice::Busy(_) | Choice::Refused(_) => None,
            }
        });
        if let Some((cell, card)) = first {
            self.start_on(view, swap, card, &cell.cell, StartWhy::Idle, now);
        }
    }

    /// The assembly `cell`, stopped on `left`, a card outside its group — it ran there when it joined it, or the group's card changed —,
    /// goes on with its work on the group's card at once where that card is free and takes it (issue #454). Its queued requests can also bring it
    /// onto an occupied card by the same rule as other assemblies.
    pub(super) fn move_on(&self, view: &GroupView, swap: &mut GroupSwap, cell: &str, left: u32, now: f64) {
        let Some(mover) = view.cell(cell).map(|cell| &cell.mover) else {
            return;
        };
        let free = swap.free_for(view, Some(cell));
        if let Choice::On(card) = mover.choose(&view.rooms, view.group.cards(), &free) {
            self.start_on(view, swap, card, cell, StartWhy::Moved(left), now);
        }
    }

    /// Plan the start of `cell` on `card`, for `why`.
    fn start_on(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, cell: &str, why: StartWhy, now: f64) {
        Log::line(&format!("[on-demand] {}: {cell} goes on GPU {card}, {}", view.group.id, why.words()));
        let lane = swap.lanes.entry(card).or_default();
        lane.began = Some(now);
        lane.idle = why.unasked().then(|| cell.to_string());
        let next_try = why.first_try(now);
        lane.phase = SwapPhase::Starting {
            to: cell.to_string(),
            from: None,
            since: now,
            tries: 0,
            waiting_vram: false,
            next_try,
            asked: false,
        };
    }

    /// No card of the group takes `cell`: the requests that wait for it hear why, a while, and it is weighed again after.
    fn refuse(&self, view: &GroupView, swap: &mut GroupSwap, cell: &str, words: String, now: f64) {
        Log::line(&format!("[on-demand] {}: {words}", view.group.id));
        swap.record_failure(cell, words, now);
    }
}
