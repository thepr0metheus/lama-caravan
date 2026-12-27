//! A pass over the steady cards of a group switched on. The oldest waiting request goes first. Its assembly can start on a free card
//! that takes it (`Mover::choose`) or beside residents when there is room (`CardShare`, issue #468), and room for all of them at work too
//! (issue #761, `at_work.rs`). When the card or the machine is short of memory, the rule can make room by draining idle residents of the
//! group, as few as free enough (issue #751, `place.rs`). Where no card takes the assembly, its requests hear why. The group starts its
//! assemblies without requests in joining order when there is room, including beside residents (issue #470), on no card a request waits for
//! (issue #751). An unweighed first start can still take an empty card (issue #333).
//!
//! One start at a time on a machine, and only by a report of the machine newer than this controller's last change and heard steadily: the
//! memory of the machine is one for every card, and a start is weighed against it by figures that include the start before it — the
//! starts of the machine's other groups too (issue #454, `beside.rs`). A card an assembly outside the group holds is given nobody, and the
//! group's card is kept for an assembly of the group on its way onto it from another card (`GroupSwap::moving_in`).

use super::beside::MachineStarts;
use super::demand::Demand;
use super::failures::Ended;
use super::hands::FilesSay;
use super::place::{Place, SharedCard};
use super::placement::Choice;
use super::switch::{GroupSwap, OnDemandSwitch, SwapPhase};
use super::view::{CellView, GroupView};
use rules::on_demand::ShareStep;
use rules::{AppError, YieldWhy};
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
    /// A check of the nominations asks for it, and nobody else (#778).
    Check,
}

impl StartWhy {
    /// Why one that waits is started.
    fn of(cell: &CellView) -> Self {
        if cell.for_check() { Self::Check } else { Self::Request }
    }

    fn words(self) -> String {
        match self {
            Self::Request => "its request waits".to_string(),
            Self::Idle => "switched on, no request waits".to_string(),
            Self::Moved(card) => format!("it goes on with its work there, stopped on GPU {card} outside the group"),
            Self::Check => "a check asks for it".to_string(),
        }
    }

    /// Whether the start is made with no request waiting for it: one that fails is not tried again for nobody (`GroupSwap::idle_refused`).
    /// A move waits for none — the requests it had wait in its queue, and still start it by the rule.
    fn unasked(self) -> bool {
        matches!(self, Self::Idle | Self::Moved(_))
    }

    /// When the start is first asked: right after a stop, the machine's memory is its own to give back first (`AFTER_STOP`).
    fn first_try(self, now: f64) -> f64 {
        match self {
            Self::Moved(_) => now + OnDemandSwitch::AFTER_STOP,
            Self::Request | Self::Idle | Self::Check => now,
        }
    }
}

impl GroupSwap {
    /// The assemblies of the group a request waits for that have no card of it, the oldest request first. One its machine names up or on its way up
    /// stands on its card, whoever started it (`GroupSwap::stands`).
    pub(super) fn in_line<'view>(&self, view: &'view GroupView, demand: &Demand, now: f64) -> Vec<&'view CellView> {
        let on_card = |cell: &CellView| self.lane_of(&cell.cell).is_some() || self.stands(view, cell);
        let mut line: Vec<(&CellView, f64)> = view
            .cells
            .iter()
            .filter(|cell| !on_card(cell) && (cell.next_by().is_some() || !self.blocks_retry(view, cell, now)))
            .filter_map(|cell| Some((cell, demand.of_cell(cell).waiting_since?)))
            .collect();
        line.sort_by(|left, right| left.1.total_cmp(&right.1));
        line.into_iter().map(|(cell, _)| cell).collect()
    }

    /// Drop the record of each past stop once demand or a new report supersedes it.
    fn refresh_stops(&mut self, view: &GroupView, demand: &Demand, fresh: bool) {
        // A request puts the assembly back in the ordinary queue even while the machine's report is pending.
        self.yielded.retain(|cell, (_, stopped_at)| {
            !view.reported_at.is_some_and(|at| at > *stopped_at)
                && view.cell(cell).is_some_and(|cell| demand.of_cell(cell).waiting == 0)
        });
        // One that did not stop is asked as any once it is gone, or runs as another process.
        self.unstopped.retain(|cell, pid| view.cell(cell).is_some_and(|cell| !fresh || (cell.up && cell.pid == *pid)));
    }

    /// A different resident can still take an empty card after an idle start failed.
    pub(super) fn idle_candidate(&self, view: &GroupView, demand: &Demand, cell: &CellView, now: f64) -> bool {
        let said = demand.of_cell(cell);
        self.lane_of(&cell.cell).is_none()
            && !cell.unconfirmed
            && !cell.up
            && !cell.coming
            && !cell.restarting
            && !self.blocks_retry(view, cell, now)
            && !self.idle_refused.contains(&cell.cell)
            && said.waiting == 0
            && said.running == 0
    }
}

impl OnDemandSwitch<'_> {
    /// The steady cards of the group, decided; `beside` the starts under way on the other groups of its machine.
    pub(super) fn plan(&self, view: &GroupView, demand: &Demand, swap: &mut GroupSwap, beside: &MachineStarts, now: f64) {
        let fresh = view.reported_at.is_some_and(|at| at > swap.settled_at);
        swap.refresh_stops(view, demand, fresh);
        if now < swap.pause_until {
            return;
        }
        let held = view.held_cards();
        let quiet = !swap.starting() && !beside.any() && !swap.moving_in(view);
        let mut gate = fresh && GroupView::current_report(self.app, view.reported_at, now) && quiet;
        // The free cards are the ones the group's list reads too (`GroupSwap::free_for`).
        let mut free: BTreeSet<u32> = swap.free_for(view, None);
        let mut queued: Vec<(&CellView, Vec<u32>)> = Vec::new();
        for cell in swap.in_line(view, demand, now) {
            match cell.mover.choose(&view.rooms, view.group.cards(), &free) {
                // Confirmed absences refuse directly in the output mark. A new reading must clear them without a retry delay. A check reads no mark.
                Choice::Unreported(_) if view.lost(cell).is_some() => {
                    self.check_heard(view, &cell.cell);
                }
                Choice::Unreported(_) => {}
                Choice::Refused(words) => self.refuse(view, swap, &cell.cell, AppError::with_status(words, 503), now),
                Choice::On(card) => {
                    free.remove(&card);
                    if cell.mover.pair.is_some() {
                        free.clear();
                    }
                    if gate && swap.weighs(view, card) {
                        gate = false;
                        self.start_on(view, swap, card, &cell.cell, StartWhy::of(cell), now);
                    }
                }
                Choice::Busy(_) if cell.mover.pair.is_some() => {
                    // Claim both cards for this pass only, even between the two stops. A cancelled request leaves no claim.
                    if gate && queued.is_empty() && swap.can_clear_pair(view, cell, beside) {
                        self.release_for_pair(view, demand, swap, cell, now);
                        return;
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
        if gate {
            self.share_out(view, demand, swap, beside, (&queued, &free), now);
        }
    }

    /// At most one decision on the occupied cards: for the first in line that can have a card, whether residents leave for it now or it
    /// joins them; else a start for nobody where no such one waits; else for one that somebody did not stop for. The caller supplies fresh
    /// proxy demand and opens the same gate as a free start.
    fn share_out(
        &self,
        view: &GroupView,
        demand: &Demand,
        swap: &mut GroupSwap,
        beside: &MachineStarts,
        (queued, free): (&[(&CellView, Vec<u32>)], &BTreeSet<u32>),
        now: f64,
    ) {
        let cards = view.group.cards().iter().filter(|card| swap.weighs(view, **card));
        let shared: Vec<SharedCard> = cards.filter_map(|card| SharedCard::of(view, demand, swap, *card, beside, now)).collect();
        // The first in line for each card of those the card does this for. One that cannot have it holds up nobody (issue #751).
        let first = |does: fn(&Place) -> bool| -> Vec<(&SharedCard, &CellView)> {
            let next = |card: &SharedCard| {
                let line = queued.iter().filter(|(_, cards)| cards.contains(&card.card)).map(|(cell, _)| *cell);
                line.into_iter().find(|cell| {
                    // A watchdog restart on another card also takes RAM, even though the switch made no start of its own.
                    (swap.unfit(cell, now).is_none() || swap.has_room(view, card.card, cell, &[], beside))
                        && does(&card.place(cell))
                })
            };
            shared.iter().filter_map(|card| Some((card, next(card)?))).collect()
        };
        let (able, stuck) = (first(Place::keeps), first(|place| matches!(place, Place::Stuck(_))));
        let kept: BTreeSet<u32> = able.iter().map(|(card, _)| card.card).collect();
        let decide = |swap: &mut GroupSwap, line: &[(&SharedCard, &CellView)]| {
            line.iter().any(|(card, next)| self.share(view, swap, card, next, now))
        };
        if !decide(swap, &able) && !self.take_idle(view, demand, swap, (free, &kept), beside, now) {
            decide(swap, &stuck);
        }
    }

    /// What `card` does now for `next`; whether that is anything.
    fn share(&self, view: &GroupView, swap: &mut GroupSwap, card: &SharedCard, next: &CellView, now: f64) -> bool {
        match card.step(next) {
            ShareStep::Keep => return false,
            ShareStep::Join(cell) => self.start_on(view, swap, card.card, &cell, StartWhy::of(next), now),
            ShareStep::MakeRoom { ref to, .. } if self.may_come(view, swap, (to, Some(card.card)), now) != Some(true) => {
                return false;
            }
            ShareStep::MakeRoom { from, to, why } => {
                let names = from.join(", ");
                let for_what = match why {
                    YieldWhy::NoRoom => "for no room",
                    YieldWhy::AtWork => "for no room at work",
                };
                self.says(&format!(
                    "[on-demand] {}: {names} gives GPU {} to {to} {for_what} once its answers end",
                    view.group.id, card.card
                ));
                let lane = swap.lanes.entry(card.card).or_default();
                lane.began = Some(now);
                lane.for_check = next.for_check();
                lane.phase = SwapPhase::Draining { from, to, why, since: now };
            }
        }
        true
    }

    /// Start one assembly without requests, in joining order, where the card and the machine have room (issue #470): on no card of `kept`,
    /// which a request waits for. Whether one starts.
    fn take_idle(
        &self,
        view: &GroupView,
        demand: &Demand,
        swap: &mut GroupSwap,
        (free, kept): (&BTreeSet<u32>, &BTreeSet<u32>),
        beside: &MachineStarts,
        now: f64,
    ) -> bool {
        // Between two checks or during recovery, an empty card may still be owed to its former resident.
        if crate::nominations::checks::Checks::holds(self.app, &view.group.id) {
            return false;
        }
        let held = view.held_cards();
        let room = |&card: &u32| {
            let empty = free.contains(&card);
            let shared = !held.contains(&card) && !kept.contains(&card) && swap.sharing(view, card).is_some();
            let weighed = (empty || shared) && swap.weighs(view, card);
            weighed.then(|| (card, empty, swap.room_of(view, card, &[], beside)))
        };
        let rooms: Vec<_> = view.group.cards().iter().filter_map(room).collect();
        let ready = |cell: &&CellView| swap.idle_candidate(view, demand, cell, now);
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
                        Some(_) => swap.has_room(view, card, cell, &[], beside),
                        // An empty card can try its first unweighed start through the scout's checks (issue #333).
                        None => empty,
                    };
                    (yielded_on != Some(card) && fits).then_some(card)
                })
                .collect();
            match cell.mover.choose(&view.rooms, view.group.cards(), &available) {
                Choice::On(card) => Some((cell, card)),
                Choice::Unreported(_) | Choice::Busy(_) | Choice::Refused(_) => None,
            }
        });
        if let Some((cell, card)) = first {
            self.start_on(view, swap, card, &cell.cell, StartWhy::Idle, now);
        }
        first.is_some()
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
        self.says(&format!("[on-demand] {}: {cell} goes on GPU {card}, {}", view.group.id, why.words()));
        let lane = swap.lanes.entry(card).or_default();
        lane.began = Some(now);
        lane.idle = why.unasked().then(|| cell.to_string());
        lane.for_check = why == StartWhy::Check;
        let next_try = why.first_try(now);
        lane.phase = SwapPhase::Starting {
            to: cell.to_string(),
            from: Vec::new(),
            since: now,
            tries: 0,
            waiting_vram: false,
            next_try,
            asked: false,
        };
    }

    /// Whether others may leave their card for `cell`: nobody does for a start that would be refused on the card it goes `on` (#787). None: the last report
    /// gives it no card, and the start says so. A second look of a swap may find what the first did not: what a start needs can go while the answers of
    /// those that leave end. None while the disk with its files has yet to answer (#793).
    pub(super) fn may_come(
        &self,
        view: &GroupView,
        swap: &mut GroupSwap,
        (cell, on): (&str, Option<u32>),
        now: f64,
    ) -> Option<bool> {
        let looked = match on.map(|card| self.hands.can_start(cell, card)) {
            None => Ok(()),
            Some(FilesSay::NotYet) => return None,
            Some(FilesSay::Seen(said)) => said,
            Some(FilesSay::Silent(why)) => Err(why),
        };
        Some(looked.map_err(|why| self.refuse(view, swap, cell, why, now)).is_ok())
    }

    /// Nothing starts `cell` as it stands: the requests that wait for it hear why, a while, and it is weighed again after.
    fn refuse(&self, view: &GroupView, swap: &mut GroupSwap, cell: &str, why: AppError, now: f64) {
        self.says(&format!("[on-demand] {}: {why}", view.group.id));
        if !self.check_heard(view, cell) {
            swap.fail(view, cell, Ended::Failed, why, now);
        }
    }
}
