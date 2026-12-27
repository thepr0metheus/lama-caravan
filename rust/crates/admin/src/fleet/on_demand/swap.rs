//! The steps of a swap on one card of a group (issues #302, #317): the drain of the assembly on the card, its stop, and the start of the
//! next one on that card (`starting.rs`) — tried again while its machine still sees the card taken (#300: a start a second after a stop
//! was refused, «only 0.3 GiB VRAM is free on GPU 1», and went 10 s later). Each swap is said in the journal: which card, which assembly
//! gave it, which came, how long each part of it took.
//!
//! The machine's memory is one for every card (the owner, 2026-11-30, issue #317): a start is refused in words where what the assembly's
//! last run held of it does not fit what the machine has free less the reserve of issue #316 (`rules::ScopeBound::RESERVE_MIB`) — an
//! assembly started on the RTX 3090 must not push out the Basalt on the RTX 5090 beside it, whichever group of the machine either is
//! (issue #454, `beside.rs`).
//!
//! An assembly of the group that stopped on a card outside it — it ran there when it joined, or the group's card changed — goes on with
//! its work on the group's card at once (issue #454, `OnDemandSwitch::move_on`).

use super::beside::MachineStarts;
use super::place::SharedCard;
use super::stopping::Stopped;
use super::switch::{GroupSwap, OnDemandSwitch, SwapPhase};
use super::view::{CellView, GroupView};
use crate::fleet::scout::ScoutCall;
use plumbing::log::Log;
use rules::on_demand::Room;
use rules::{AppError, Coerce, RunReady, ScopeBound};
use serde_json::{Value, json};

impl OnDemandSwitch<'_> {
    /// The first start after a stop waits this long: the card's memory is the driver's to give back.
    pub(crate) const AFTER_STOP: f64 = 3.0;
    /// A start refused for the card's memory is asked again this often…
    pub(crate) const RETRY_EVERY: f64 = 3.0;
    /// …this many times: a minute.
    pub(crate) const TRIES: u32 = 20;
    /// A start that has not answered its health in this long has failed.
    pub(crate) const START_LIMIT: f64 = RunReady::START_LIMIT_SEC as f64;
    /// After a stop that failed no swap is decided for this long.
    pub(super) const PAUSE: f64 = 30.0;
    /// The swaps the journal of a group keeps in memory for the board.
    const HISTORY: usize = 20;

    /// Those that leave card `card` are held: once the proxy has said their answers after the hold, and none of them runs, they stop, and
    /// the next one starts. All of them or nobody: while one still answers none is stopped (issue #751), nor where the next one would have no
    /// room any more (#755). `beside` the starts under way on the machine's other groups.
    pub(super) fn draining(
        &self,
        view: &GroupView,
        demand: &super::demand::Demand,
        swap: &mut GroupSwap,
        card: u32,
        beside: &MachineStarts,
    ) {
        if !swap.stops_on(card) && !self.may_all_stop(view, demand, swap, card, beside) {
            return;
        }
        let Some(SwapPhase::Draining { from, to, why, .. }) = swap.lanes.get(&card).map(|lane| lane.phase.clone()) else {
            return;
        };
        for cell in &from {
            if swap.lanes.get(&card).is_some_and(|lane| lane.stopped.contains(cell)) {
                continue;
            }
            // Its machine has not answered yet: the next pass goes on from here.
            let Some(stop) = self.stopped(view, swap, card, cell) else {
                return;
            };
            if let Err(words) = &stop.said {
                return self.unstopped(view, swap, card, (&stop, words), &to);
            }
            swap.note(card, json!({"stopAskedAt": stop.asked.asked_at, "stoppedAt": stop.at}));
            swap.settled_at = stop.at;
            swap.yielded.insert(cell.clone(), (card, stop.at));
            let lane = swap.lanes.entry(card).or_default();
            lane.leave(cell, stop.at);
            lane.stopped.push(cell.clone());
        }
        Log::line(&format!("[on-demand] {}: {} stopped on GPU {card} for {to} ({why:?})", view.group.id, from.join(", ")));
        let stopped_at = swap.settled_at;
        let pair = from.iter().chain([&to]).filter_map(|cell| view.cell(cell)).any(|cell| cell.mover.pair.is_some());
        let lane = swap.lanes.entry(card).or_default();
        lane.stopped.clear();
        if pair {
            return lane.settle();
        }
        let next_try = stopped_at + Self::AFTER_STOP;
        lane.phase = SwapPhase::Starting { to, from, since: stopped_at, tries: 0, waiting_vram: false, next_try, asked: false };
    }

    /// Whether those that leave card `card` may be asked to stop now, in the order they are asked. The hold is let go of where nobody has to leave any
    /// more.
    fn may_all_stop(
        &self,
        view: &GroupView,
        demand: &super::demand::Demand,
        swap: &mut GroupSwap,
        card: u32,
        beside: &MachineStarts,
    ) -> bool {
        let Some(lane) = swap.lanes.get(&card) else { return false };
        let SwapPhase::Draining { mut from, to, why, since } = lane.phase.clone() else { return false };
        let leaving: Vec<&CellView> = from.iter().filter_map(|cell| view.cell(cell)).collect();
        // A person started one of them again meanwhile, and it leaves by the rule once it is loaded; or the next one, on another card (#755); or
        // nobody waits for the card any more.
        let again = leaving.iter().any(|cell| cell.arriving());
        let waits = |next: &&CellView| !next.elsewhere(card) && demand.of_cell(next).waiting > 0;
        let Some(next) = view.cell(&to).filter(waits).filter(|_| !again) else {
            return swap.nobody_leaves(card);
        };
        if next.mover.pair.is_some()
            && (swap.blocks_retry(view, next, self.app.now())
                || next.mover.fit(&view.rooms, view.group.cards()).refusal().is_some()
                || !swap.can_clear_pair(view, next, beside))
        {
            return swap.nobody_leaves(card);
        }
        if !self.app.outputs.heard(since, demand.at) || leaving.iter().any(|cell| demand.of_cell(cell).running > 0) {
            return false;
        }
        let pair = leaving.iter().chain([&next]).any(|cell| cell.mover.pair.is_some());
        // The first stop commits this drain. Before it, restored settings can spare a resident.
        if !pair
            && from.len() > 1
            && SharedCard::occupied(view, demand, swap, (card, lane), beside, self.app.now()).spares(next, from.len())
        {
            return swap.nobody_leaves(card);
        }
        if !pair && !swap.has_room(view, card, next, &from, beside) {
            Log::line(&format!(
                "[on-demand] {}: {} stays on GPU {card}: {to} would not have room there any more",
                view.group.id,
                from.join(", ")
            ));
            return swap.nobody_leaves(card);
        }
        let on = if pair { next.on_either(view) } else { Some(card) };
        match self.may_come(view, swap, (&to, on), self.app.now()) {
            Some(true) => {}
            Some(false) => return swap.nobody_leaves(card),
            // The disk has yet to say: those that leave are held a moment longer.
            None => return false,
        }
        // One that did not stop before is asked first: while it stays, the others need not go.
        from.sort_by_key(|cell| !swap.unstopped.contains_key(cell));
        swap.lanes.entry(card).or_default().phase = SwapPhase::Draining { from, to, why, since };
        true
    }

    /// One did not stop for `to`, in these `words`: nobody else is stopped, and the card stays with those on it. Those that stopped before it come back
    /// by the ordinary rules, and the journal says what they left for. The rest of 30 s counts from the end of the stop: a machine may take longer than
    /// that to say no.
    fn unstopped(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, (stop, words): (&Stopped, &AppError), to: &str) {
        let cell = &stop.asked.cell;
        if !ScoutCall::wrong_machine(words) {
            Log::line(&format!("[on-demand] {}: {cell} did not stop for {to}: {words} — GPU {card} stays its", view.group.id));
        }
        swap.unstopped.insert(cell.clone(), stop.asked.pid);
        let gone = std::mem::take(&mut swap.lanes.entry(card).or_default().stopped);
        if !gone.is_empty() {
            let error = format!("{cell} did not stop: {words}");
            swap.note(card, Self::from_words(&gone));
            swap.note(card, json!({"to": to, "failedAt": stop.at, "error": error}));
            swap.close(card);
        }
        swap.lanes.entry(card).or_default().settle();
        swap.pause_until = stop.at + Self::PAUSE;
    }

    /// Who left, as the journal says it: `from` the first of them, as ever, and `fromAll` where they were several (issue #751).
    pub(super) fn from_words(left: &[String]) -> Value {
        let mut said = json!({"from": left.first()});
        if left.len() > 1 {
            Coerce::put(&mut said, "fromAll", json!(left));
        }
        said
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
        let departing = view.cell(from).filter(|c| c.card == Some(card));
        let transfer = departing.and_then(|c| c.transfer_running);
        // One asked to stop is asked nothing more until its machine answered.
        let under_way = swap.stops_on(card);
        if !under_way {
            let running = view.cell(from).map(|cell| demand.of_cell(cell).running);
            if !self.closed(view.cell(from), since, demand.at)
                || running.is_some_and(|running| running > 0)
                || now < swap.pause_until
            {
                return;
            }
            if departing.is_some_and(|cell| cell.unconfirmed) {
                return;
            }
            if let Some(up) = transfer
                && !self.may_finish_stop(view, swap, card, up, since, now)
            {
                return;
            }
        }
        if under_way || transfer != Some(false) {
            let Some(stop) = self.stopped(view, swap, card, from) else {
                return;
            };
            if let Err(words) = &stop.said {
                if !ScoutCall::wrong_machine(words) {
                    Log::line(&format!("[on-demand] {}: {from} did not stop on GPU {card}: {words}", view.group.id));
                }
                if transfer.is_some() {
                    swap.note(card, json!({"from":from,"stopAskedAt":stop.asked.asked_at,"error":words.message}));
                }
                // From the end of the stop: a machine may take longer than the rest to say no.
                swap.pause_until = stop.at + Self::PAUSE;
                return;
            }
            if transfer.is_some()
                && let Some(pid) = stop.asked.pid
            {
                self.app.on_demand.stops.remember(&view.group.host, from, pid, stop.at);
            }
            swap.note(card, json!({"stopAskedAt": stop.asked.asked_at}));
        }
        self.left(view, swap, card, from, transfer.is_some(), now);
    }

    /// Finish the departure once the run is gone. When the group moved to another card its work goes on there.
    fn left(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, from: &str, transfer: bool, now: f64) {
        let why = if swap.lanes.get(&card).is_some_and(|lane| lane.for_check) { "check" } else { "off" };
        swap.note(card, json!({"from": from, "to": null, (why): true, "stoppedAt": self.app.now()}));
        if transfer && let Some(note) = swap.lanes.get_mut(&card).and_then(|lane| lane.note.as_mut()) {
            Coerce::take(note, "error");
        }
        swap.close(card);
        swap.settled_at = self.app.now();
        let settled_at = swap.settled_at;
        let lane = swap.lanes.entry(card).or_default();
        lane.leave(from, settled_at);
        lane.settle();
        Log::line(&format!("[on-demand] {}: {from} stopped on GPU {card}", view.group.id));
        if view.group.on && !view.group.cards().contains(&card) {
            self.move_on(view, swap, from, card, now);
        }
    }

    /// Whether no new request reaches `cell`, held at `since`, by the proxy's word of `said`. One that runs with a check's passes had them held since
    /// before it started (#778): the proxy has no word to say of its answers.
    fn closed(&self, cell: Option<&CellView>, since: f64, said: f64) -> bool {
        cell.is_some_and(|cell| cell.other_run.is_some()) || self.app.outputs.heard(since, said)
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
}

impl CellView {
    /// Both figures of the last measured start also bound a check. Sharing the card is a separate decision.
    pub(super) fn start_need(&self) -> Room {
        let measured = self.last_run.get("state").and_then(Value::as_str) == Some("measured");
        let card = self.mover.card_mib.filter(|_| measured);
        Room { card, ram: self.ram_mib() }
    }
}

impl GroupSwap {
    /// Those held to leave card `card` go on with their work.
    fn nobody_leaves(&mut self, card: u32) -> bool {
        self.lanes.entry(card).or_default().settle();
        false
    }

    /// What one more start can take of the card and the machine, by the last report. A report older than the last stop still counts
    /// `back` as running, and so does one made before it and heard after: it names them up (#751). A stop returns RAM to the machine and
    /// VRAM only to the card it ran on, as much as its run held (`CellView::holds`). Starts on the group's other cards, whoever asked
    /// them, may not be in the report yet, so their RAM counts already (issues #316 and #454).
    pub(super) fn room_of(&self, view: &GroupView, card: u32, back: &[&str], beside: &MachineStarts) -> Room {
        let older = view.reported_at.is_none_or(|at| at < self.settled_at);
        let stopped = back.iter().filter_map(|cell| view.cell(cell)).filter(|cell| older || cell.up);
        let card_back: f64 =
            stopped.clone().filter(|cell| cell.card == Some(card)).filter_map(|cell| cell.holds(card).card).sum();
        let ram_back: f64 = stopped.filter_map(|cell| cell.holds(card).ram).sum();
        let started_on = |cell: &CellView| {
            self.lanes.iter().find_map(|(on, lane)| match &lane.phase {
                SwapPhase::Starting { to, .. } if *to == cell.cell => Some(*on),
                _ => None,
            })
        };
        let coming_onto = |cell: &CellView| started_on(cell).or(cell.card.filter(|_| cell.arriving()));
        let own: f64 = view
            .cells
            .iter()
            .filter(|cell| coming_onto(cell).is_some_and(|on| on != card))
            .filter_map(CellView::reserved_ram)
            .sum();
        let free = view.rooms.iter().find(|room| room.card == card).and_then(|room| room.free_mib);
        Room {
            card: free.map(|free| free + card_back),
            ram: view.free_ram_mib.map(|free| free + ram_back - own - beside.ram_mib - ScopeBound::RESERVE_MIB),
        }
    }

    /// Whether `cell` has the room it needs on card `card` once those of `gone` left it: the very rule those who leave are chosen by (`CardShare`).
    pub(super) fn has_room(&self, view: &GroupView, card: u32, cell: &CellView, gone: &[String], beside: &MachineStarts) -> bool {
        self.shared_room(view, card, gone, beside).takes(&cell.waiting())
    }

    /// Those on card `card` who are in the way of another there (`ShareFacts::in_the_way`).
    pub(super) fn in_the_way<'v>(&self, view: &'v GroupView, card: u32) -> Vec<&'v str> {
        let on = self.lanes.get(&card).into_iter().flat_map(|lane| &lane.holders).filter_map(|(cell, _)| view.cell(cell));
        on.filter(|on| on.standing_on(card).in_the_way()).map(|on| on.cell.as_str()).collect()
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
