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
use super::switch::{GroupSwap, OnDemandSwitch, SwapPhase};
use super::view::{CellView, GroupView};
use plumbing::log::Log;
use rules::on_demand::{Room, ShareFacts};
use rules::{Coerce, ScopeBound, YieldWhy};
use serde_json::{Value, json};

impl OnDemandSwitch<'_> {
    /// The first start after a stop waits this long: the card's memory is the driver's to give back.
    pub(super) const AFTER_STOP: f64 = 3.0;
    /// A start refused for the card's memory is asked again this often…
    pub(super) const RETRY_EVERY: f64 = 3.0;
    /// …this many times: a minute.
    pub(super) const TRIES: u32 = 20;
    /// A start that has not answered its health in this long has failed: a first start may copy its model to the shelf first.
    pub(super) const START_LIMIT: f64 = 45.0 * 60.0;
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
        now: f64,
    ) {
        let Some(SwapPhase::Draining { mut from, to, why, since }) = swap.lanes.get(&card).map(|lane| lane.phase.clone()) else {
            return;
        };
        let leaving: Vec<&CellView> = from.iter().filter_map(|cell| view.cell(cell)).collect();
        // A person started one of them again meanwhile, and it leaves by the rule once it is loaded; or the next one, on another card (#755); or
        // nobody waits for the card any more.
        let again = leaving.iter().any(|cell| cell.arriving());
        let waits = |next: &&CellView| !next.elsewhere(card) && demand.of_cell(next).waiting > 0;
        let Some(next) = view.cell(&to).filter(waits).filter(|_| !again) else {
            swap.lanes.entry(card).or_default().settle();
            return;
        };
        if demand.at < since + Self::HOLD_SEEN || leaving.iter().any(|cell| demand.of_cell(cell).running > 0) {
            return;
        }
        let pair = leaving.iter().chain([&next]).any(|cell| cell.mover.pair.is_some());
        if !pair && !swap.has_room(view, card, next, &from, beside) {
            Log::line(&format!(
                "[on-demand] {}: {} stays on GPU {card}: {to} would not have room there any more",
                view.group.id,
                from.join(", ")
            ));
            swap.lanes.entry(card).or_default().settle();
            return;
        }
        // One that did not stop before is asked first: while it stays, the others need not go.
        from.sort_by_key(|cell| !swap.unstopped.contains_key(cell));
        let mut gone: Vec<String> = Vec::new();
        for cell in &from {
            if let Err(words) = self.hands.stop(cell) {
                return self.unstopped(view, swap, card, (&gone, cell, &to), &words, now);
            }
            let stopped_at = self.app.now();
            swap.note(card, json!({"stopAskedAt": now, "stoppedAt": stopped_at}));
            swap.settled_at = stopped_at;
            if why == YieldWhy::NoRoom {
                swap.yielded.insert(cell.clone(), (card, stopped_at));
            }
            swap.lanes.entry(card).or_default().leave(cell, stopped_at);
            gone.push(cell.clone());
        }
        Log::line(&format!("[on-demand] {}: {} stopped on GPU {card} for {to} ({why:?})", view.group.id, from.join(", ")));
        let stopped_at = swap.settled_at;
        let lane = swap.lanes.entry(card).or_default();
        if pair {
            return lane.settle();
        }
        let next_try = stopped_at + Self::AFTER_STOP;
        lane.phase = SwapPhase::Starting { to, from, since: stopped_at, tries: 0, waiting_vram: false, next_try, asked: false };
    }

    /// `cell` did not stop for `to`: nobody else is stopped, and the card stays with those on it. Those of `gone` stopped before it: they come
    /// back by the ordinary rules, and the journal says what they left for.
    fn unstopped(
        &self,
        view: &GroupView,
        swap: &mut GroupSwap,
        card: u32,
        (gone, cell, to): (&[String], &str, &str),
        words: &str,
        now: f64,
    ) {
        Log::line(&format!("[on-demand] {}: {cell} did not stop for {to}: {words} — GPU {card} stays its", view.group.id));
        swap.unstopped.insert(cell.to_string(), view.cell(cell).and_then(|cell| cell.pid));
        if !gone.is_empty() {
            let error = format!("{cell} did not stop: {words}");
            swap.note(card, Self::from_words(gone));
            swap.note(card, json!({"to": to, "failedAt": self.app.now(), "error": error}));
            swap.close(card);
        }
        swap.lanes.entry(card).or_default().settle();
        swap.pause_until = now + Self::PAUSE;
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
        let settled_at = swap.settled_at;
        let lane = swap.lanes.entry(card).or_default();
        lane.leave(from, settled_at);
        lane.settle();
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
        let own: f64 =
            view.cells.iter().filter(|cell| coming_onto(cell).is_some_and(|on| on != card)).filter_map(CellView::ram_mib).sum();
        let free = view.rooms.iter().find(|room| room.card == card).and_then(|room| room.free_mib);
        Room {
            card: free.map(|free| free + card_back),
            ram: view.free_ram_mib.map(|free| free + ram_back - own - beside.ram_mib - ScopeBound::RESERVE_MIB),
        }
    }

    /// Whether `cell` has the room it needs on card `card` once those of `gone` left it, as the rule gives it (`CardShare`). One whose need of
    /// the card is not known has it where nobody else holds anything of the card.
    pub(super) fn has_room(&self, view: &GroupView, card: u32, cell: &CellView, gone: &[String], beside: &MachineStarts) -> bool {
        let need = cell.start_need();
        let back: Vec<&str> = gone.iter().map(String::as_str).collect();
        !(need.card.is_none() && self.in_use(view, card, gone))
            && self.room_of(view, card, &back, beside).shortage(need).is_none()
    }

    /// Whether somebody on card `card`, apart from those of `gone`, holds something of it, or may.
    pub(super) fn in_use(&self, view: &GroupView, card: u32, gone: &[String]) -> bool {
        let holds = |cell: &str| view.cell(cell).is_none_or(|on| ShareFacts::in_the_way(on.holds(card).card));
        let mut stay = self.lanes.get(&card).into_iter().flat_map(|lane| &lane.holders).filter(|(cell, _)| !gone.contains(cell));
        stay.any(|(cell, _)| holds(cell))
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
