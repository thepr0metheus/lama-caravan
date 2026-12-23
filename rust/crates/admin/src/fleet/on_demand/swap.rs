//! The steps of a swap on one card of a group (issues #302, #317): the drain of the assembly on the card, its stop, the start of the next
//! one on that card — tried again while its machine still sees the card taken (#300: a start a second after a stop was refused, «only 0.3
//! GiB VRAM is free on GPU 1», and went 10 s later) —, its health waited for, and the card opened to it. A start that cannot be made is a
//! failure its requests hear in words, and each swap is said in the journal: which card, which assembly gave it, which came, how long
//! each part of it took.
//!
//! The machine's memory is one for every card (the owner, 2026-11-30, issue #317): a start is refused in words where what the assembly's
//! last run held of it does not fit what the machine has free less the reserve of issue #316 (`rules::ScopeBound::RESERVE_MIB`) — an
//! assembly started on the RTX 3090 must not push out the Basalt on the RTX 5090 beside it, whichever group of the machine either is
//! (issue #454, `beside.rs`).
//!
//! An assembly of the group that stopped on a card outside it — it ran there when it joined, or the group's card changed — goes on with
//! its work on the group's card at once (issue #454, `OnDemandSwitch::move_on`).

use super::beside::MachineStarts;
use super::hands::Readiness;
use super::switch::{GroupSwap, OnDemandSwitch, SwapPhase};
use super::view::{CellView, GroupView};
use crate::fleet::reports::FleetReads;
use plumbing::log::Log;
use rules::on_demand::{Room, RoomShortage};
use rules::{Coerce, ScopeBound, YieldWhy};
use serde_json::{Value, json};

/// Only a shortage on the card just vacated can be the driver's delay in returning its memory.
enum StartBlock {
    Card(String),
    Refused(String),
}

impl OnDemandSwitch<'_> {
    /// The first start after a stop waits this long: the card's memory is the driver's to give back.
    pub(super) const AFTER_STOP: f64 = 3.0;
    /// A start refused for the card's memory is asked again this often…
    const RETRY_EVERY: f64 = 3.0;
    /// …this many times: a minute.
    const TRIES: u32 = 20;
    /// A start that has not answered its health in this long has failed: a first start may copy its model to the shelf first.
    const START_LIMIT: f64 = 45.0 * 60.0;
    /// After a stop that failed no swap is decided for this long.
    pub(super) const PAUSE: f64 = 30.0;
    /// The swaps the journal of a group keeps in memory for the board.
    const HISTORY: usize = 20;

    /// The assembly on card `card` is held: once the proxy has said its answers after the hold, and none runs, it is stopped.
    pub(super) fn draining(
        &self,
        view: &GroupView,
        demand: &super::demand::Demand,
        swap: &mut GroupSwap,
        card: u32,
        (from, to, why, since): (&str, &str, YieldWhy, f64),
        now: f64,
    ) {
        let pair = [from, to].iter().any(|name| view.cell(name).is_some_and(|c| c.mover.pair.is_some()));
        if pair && view.cell(to).is_none_or(|c| demand.of_cell(c).waiting == 0) {
            let lane = swap.lanes.entry(card).or_default();
            (lane.phase, lane.began) = (SwapPhase::Steady, None);
            return;
        }
        let running = view.cell(from).map(|cell| demand.of_cell(cell).running);
        if demand.at < since + Self::HOLD_SEEN || running.is_some_and(|running| running > 0) {
            return;
        }
        match self.hands.stop(from) {
            Ok(()) => {
                let stopped_at = self.app.now();
                swap.note(card, json!({"stopAskedAt": now, "stoppedAt": stopped_at}));
                swap.settled_at = stopped_at;
                if why == YieldWhy::NoRoom {
                    swap.yielded.insert(from.to_string(), (card, stopped_at));
                }
                let lane = swap.lanes.entry(card).or_default();
                lane.drop(from);
                if pair {
                    (lane.phase, lane.began, lane.idle) = (SwapPhase::Steady, None, None);
                    return;
                }
                lane.phase = SwapPhase::Starting {
                    to: to.to_string(),
                    from: Some(from.to_string()),
                    since: stopped_at,
                    tries: 0,
                    waiting_vram: false,
                    next_try: stopped_at + Self::AFTER_STOP,
                    asked: false,
                };
                Log::line(&format!("[on-demand] {}: {from} stopped on GPU {card} for {to} ({why:?})", view.group.id));
            }
            Err(words) => {
                Log::line(&format!(
                    "[on-demand] {}: {from} did not stop for {to}: {words} — GPU {card} stays its",
                    view.group.id
                ));
                let lane = swap.lanes.entry(card).or_default();
                lane.phase = SwapPhase::Steady;
                lane.began = None;
                swap.pause_until = now + Self::PAUSE;
            }
        }
    }

    /// Card `card` is outside the group, or the group is switched off (issue #333): once the proxy has said the answers of the assembly on it
    /// after the hold, and none runs, it stops, and the card is free. A stop that fails is asked again after a pause. One that stopped on
    /// a card outside its group switched on goes on with its work on the group's card (issue #454, `move_on`).
    pub(super) fn leaving(
        &self,
        view: &GroupView,
        demand: &super::demand::Demand,
        swap: &mut GroupSwap,
        card: u32,
        (from, since): (&str, f64),
        now: f64,
    ) {
        let running = view.cell(from).map(|cell| demand.of_cell(cell).running);
        if demand.at < since + Self::HOLD_SEEN || running.is_some_and(|running| running > 0) || now < swap.pause_until {
            return;
        }
        let departing = view.cell(from).filter(|c| c.card == Some(card));
        if departing.is_some_and(|cell| cell.unconfirmed) {
            return;
        }
        let transfer = departing.and_then(|c| c.transfer_running);
        if let Some(up) = transfer
            && !self.may_finish_stop(view, swap, card, up, since, now)
        {
            return;
        }
        if transfer != Some(false) {
            if let Err(words) = self.hands.stop(from) {
                Log::line(&format!("[on-demand] {}: {from} did not stop on GPU {card}: {words}", view.group.id));
                if transfer.is_some() {
                    swap.note(card, json!({"from":from,"stopAskedAt":now,"error":words}));
                }
                swap.pause_until = now + Self::PAUSE;
                return;
            }
            if transfer == Some(true)
                && let Some(pid) = departing.and_then(|cell| cell.pid)
            {
                self.app.on_demand.stops.remember(&view.group.host, from, pid, self.app.now());
            }
            swap.note(card, json!({"stopAskedAt": now}));
        }
        swap.note(card, json!({"from": from, "to": null, "off": true, "stoppedAt": self.app.now()}));
        if transfer.is_some()
            && let Some(note) = swap.lanes.get_mut(&card).and_then(|lane| lane.note.as_mut())
        {
            Coerce::take(note, "error");
        }
        swap.close(card);
        swap.settled_at = self.app.now();
        let lane = swap.lanes.entry(card).or_default();
        lane.drop(from);
        (lane.phase, lane.began, lane.idle) = (SwapPhase::Steady, None, None);
        Log::line(&format!("[on-demand] {}: {from} stopped on GPU {card}", view.group.id));
        if view.group.on && !view.group.cards().contains(&card) {
            self.move_on(view, swap, from, card, now);
        }
    }

    /// A failed stop may have lost its reply. Retry or accept absence only on a report after the attempt.
    fn may_finish_stop(&self, view: &GroupView, swap: &GroupSwap, card: u32, up: bool, since: f64, now: f64) -> bool {
        let asked = swap
            .lanes
            .get(&card)
            .and_then(|lane| lane.note.as_ref())
            .and_then(|note| note.get("stopAskedAt"))
            .and_then(Value::as_f64);
        (asked.is_none() && up)
            || (GroupView::current_report(self.app, view.reported_at, now)
                && view.reported_at.is_some_and(|at| at > asked.unwrap_or(since) && at <= now))
    }

    /// The next assembly's start on card `card`: its card kept on it, asked, again while the card is still taken, then its health
    /// waited for; `beside` the starts under way on the machine's other groups, which its memory is weighed with.
    pub(super) fn starting(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, beside: &MachineStarts, now: f64) {
        let Some(SwapPhase::Starting { to, from, since, tries, waiting_vram, next_try, asked }) =
            swap.lanes.get(&card).map(|lane| lane.phase.clone())
        else {
            return;
        };
        if asked {
            match self.hands.readiness(&view.group.host, &to) {
                Readiness::Ready => self.opened(view, swap, card, &to, from.as_deref(), now),
                Readiness::Failed(words) => self.failed(view, swap, card, &to, words, now),
                Readiness::NotYet if now - since > Self::START_LIMIT => {
                    let words = format!("{to} did not answer its health in {} min", (Self::START_LIMIT / 60.0) as i64);
                    self.failed(view, swap, card, &to, words, now);
                }
                Readiness::NotYet => {}
            }
            return;
        }
        if now < next_try {
            return;
        }
        // The report may have expired after selection, including while waiting to retry VRAM.
        // After a transfer, place would erase the only evidence of the old GPU when computeApps is missing.
        let before_place = tries == 0 || waiting_vram;
        let old_run = before_place && view.cell(&to).is_some_and(|c| c.transfer_running == Some(true));
        if old_run
            || (view.cell(&to).is_some_and(|c| c.mover.pair.is_some())
                && !GroupView::current_report(self.app, view.reported_at, self.app.now()))
        {
            let lane = swap.lanes.entry(card).or_default();
            (lane.phase, lane.began, lane.idle) = (SwapPhase::Steady, None, None);
            return;
        }
        if before_place || view.cell(&to).is_some_and(|c| c.mover.pair.is_some()) {
            if let Some(block) = self.short_of_ram(view, swap, card, beside) {
                match block {
                    StartBlock::Card(_) if from.is_some() && Self::retry_vram(swap, card, now, true) => return,
                    StartBlock::Card(words) | StartBlock::Refused(words) => {
                        return self.failed(view, swap, card, &to, words, now);
                    }
                }
            }
            if let Err(words) = super::OnDemandGroups::of(self.app).place(&to, card) {
                return self.failed(view, swap, card, &to, words, now);
            }
        }
        let phase = match self.hands.start(&to) {
            Ok(()) => SwapPhase::Starting { to, from, since, tries, waiting_vram: false, next_try, asked: true },
            Err(words) if words.contains("VRAM") && Self::retry_vram(swap, card, now, false) => return,
            Err(words) => return self.failed(view, swap, card, &to, words, now),
        };
        swap.lanes.entry(card).or_default().phase = phase;
    }

    /// One budget for the controller before placement and the scout after placement.
    fn retry_vram(swap: &mut GroupSwap, card: u32, now: f64, before_place: bool) -> bool {
        let Some(SwapPhase::Starting { tries, waiting_vram, next_try, .. }) =
            swap.lanes.get_mut(&card).map(|lane| &mut lane.phase)
        else {
            return false;
        };
        if *tries + 1 >= Self::TRIES {
            return false;
        }
        *tries += 1;
        *waiting_vram = before_place;
        *next_try = now + Self::RETRY_EVERY;
        true
    }

    /// The refusal when the last run's VRAM or RAM does not fit. The RAM available excludes the machine's reserve.
    /// The scout applies its normal start checks, including for assemblies without a measurement.
    fn short_of_ram(&self, view: &GroupView, swap: &GroupSwap, card: u32, beside: &MachineStarts) -> Option<StartBlock> {
        let SwapPhase::Starting { to, from, waiting_vram, since, .. } = &swap.lanes.get(&card)?.phase else { return None };
        let next = view.cell(to)?;
        if let Some(words) = next.short_pair(view) {
            return Some(StartBlock::Refused(words));
        }
        let moved = next.up.then_some(to.as_str());
        let back: Vec<&str> = from.as_deref().into_iter().chain(moved).collect();
        // Once the controller has seen a shortage, count only measured free space. Never credit the stop twice.
        let room = swap.room_of(view, card, if *waiting_vram { &[] } else { &back }, beside);
        let need = next.start_need();
        if *waiting_vram
            && (room.card.is_none()
                || need.card.is_none()
                || view.reported_at.is_none_or(|at| at <= *since)
                || !GroupView::current_report(self.app, view.reported_at, self.app.now()))
        {
            return Some(StartBlock::Card(format!("{to} needs a fresh reading of free VRAM on GPU {card} after the stop")));
        }
        match room.shortage(need)? {
            RoomShortage::Ram { need, left } => Some(StartBlock::Refused(format!(
                "{to} needs {:.1} GiB of RAM as its last start took, and {} has {:.1} GiB free once {:.1} GiB is kept for the machine",
                need / 1024.0,
                view.group.host,
                left.max(0.0) / 1024.0,
                ScopeBound::RESERVE_MIB / 1024.0
            ))),
            RoomShortage::Card { need, left } => Some(StartBlock::Card(format!(
                "{to} needs {:.1} GiB of VRAM as its last start took, and GPU {card} has {:.1} GiB free",
                need / 1024.0,
                left.max(0.0) / 1024.0
            ))),
        }
    }

    /// Card `card` opened to `to`: its turn begins, and the swap is said.
    fn opened(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, to: &str, from: Option<&str>, now: f64) {
        let lane = swap.lanes.entry(card).or_default();
        let began = lane.began.unwrap_or(now); // absent-ok: a swap of no beginning took no time that was counted.
        lane.keep(to, now);
        (lane.phase, lane.began, lane.idle) = (SwapPhase::Steady, None, None);
        swap.note(card, json!({"from": from, "to": to, "readyAt": now, "seconds": Coerce::rounded(now - began, 1)}));
        swap.close(card);
        swap.started(to, self.app.now_whole());
        let gave = from.map_or_else(|| "the free".to_string(), |from| format!("{from}'s"));
        Log::line(&format!("[on-demand] {}: {to} took {gave} GPU {card} in {:.1} s", view.group.id, now - began));
        // Its machine's last report is of before the start, and a message of a page goes to a cell its machine reports running (issue #746).
        FleetReads::of(self.app).pull_after(&view.group.host, "the start");
        // That report may still say the card as it stood before the load, for the scout reads the cards every 10 s at most: no card is given by
        // it, but by one made after it.
        swap.settled_at = self.app.now();
    }

    /// The start of `to` on card `card` failed: the requests that wait for it hear why, and the card is the group's to give again.
    fn failed(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, to: &str, words: String, now: f64) {
        Log::line(&format!("[on-demand] {}: {to} did not start on GPU {card}: {words}", view.group.id));
        swap.note(card, json!({"to": to, "failedAt": now, "error": words}));
        swap.close(card);
        swap.record_failure(to, words, now);
        swap.settled_at = now;
        let lane = swap.lanes.entry(card).or_default();
        (lane.phase, lane.began) = (SwapPhase::Steady, None);
        lane.drop(to);
        if lane.idle.take().is_some_and(|idle| idle == to) {
            swap.idle_refused.insert(to.to_string());
        }
    }
}

impl CellView {
    /// What the last run of this configuration took, independently for the card and the machine.
    pub(super) fn start_need(&self) -> Room {
        let measured = self.last_run.get("state").and_then(Value::as_str) == Some("measured");
        let card = self.mover.card_mib.filter(|_| measured);
        Room { card, ram: self.ram_mib() }
    }
}

impl GroupSwap {
    /// What one more start can take of the card and the machine, by the last report. A report older than the last stop still counts
    /// `back` as running. A stop returns RAM to the machine and VRAM only to the card it ran on. Starts on the machine's other cards
    /// may not be in the report yet, so their RAM counts already (issues #316 and #454).
    pub(super) fn room_of(&self, view: &GroupView, card: u32, back: &[&str], beside: &MachineStarts) -> Room {
        let older = view.reported_at.is_none_or(|at| at < self.settled_at);
        let stopped = back.iter().filter(|_| older).filter_map(|cell| view.cell(cell));
        let card_back: f64 =
            stopped.clone().filter(|cell| cell.card == Some(card)).filter_map(|cell| cell.start_need().card).sum();
        let ram_back: f64 = stopped.filter_map(CellView::ram_mib).sum();
        let own: f64 = self
            .lanes
            .iter()
            .filter(|(other, _)| **other != card)
            .filter_map(|(_, lane)| match &lane.phase {
                SwapPhase::Starting { to, .. } => view.cell(to)?.ram_mib(),
                _ => None,
            })
            .sum();
        let free = view.rooms.iter().find(|room| room.card == card).and_then(|room| room.free_mib);
        Room {
            card: free.map(|free| free + card_back),
            ram: view.free_ram_mib.map(|free| free + ram_back - own - beside.ram_mib - ScopeBound::RESERVE_MIB),
        }
    }

    /// Fields said of the swap under way on card `card`, kept until it closes.
    pub(super) fn note(&mut self, card: u32, fields: Value) {
        let lane = self.lanes.entry(card).or_default();
        let began = lane.began;
        let note = lane.note.get_or_insert_with(|| json!({"card": card, "began": began}));
        if let (Value::Object(note), Value::Object(fields)) = (note, fields) {
            note.extend(fields);
        }
    }

    /// The swap under way on card `card` said whole: the journal keeps the last ones.
    pub(super) fn close(&mut self, card: u32) {
        if let Some(note) = self.lanes.entry(card).or_default().note.take() {
            self.history.push_back(note);
        }
        while self.history.len() > OnDemandSwitch::HISTORY {
            self.history.pop_front();
        }
    }
}
