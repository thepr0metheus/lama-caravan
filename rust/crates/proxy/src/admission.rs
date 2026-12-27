//! A request waiting for a place on its model: the loop of `wait_for_proxy_slot`, for a
//! request with no graph queue over it.

use crate::client::ClientSide;
use crate::proxy::Proxy;
use crate::queue::Slot;
use crate::record::RequestRecord;
use crate::stop::Ending;
use rules::{EntryRefusal, LeaveTo, MachineOutput, OnDemandMark, OnDemandState, OwnRefusal, Policy, QueueLeave};
use serde_json::{Value, json};
use std::time::Duration;

/// The wait of one request.
pub struct Admission<'a> {
    proxy: &'a Proxy,
    record: &'a RequestRecord,
    output: &'a MachineOutput,
    leave: QueueLeave,
    /// How many requests it takes at once while its server says no number.
    unsaid: u32,
    client_timeout: i64,
}

/// What a request's model says at one turn of its wait.
struct Turn {
    /// Its mark: it is an assembly of a group, or moves to another engine.
    mark: Option<OnDemandMark>,
    /// Nobody is let in to it now: another has the card, it loads, or its output is gone.
    held: bool,
    /// And that cannot change: the file its mark comes by does not read, so there is nothing to wait for (issue #769).
    stuck: bool,
    /// The settings read well and do not name it.
    gone: bool,
    /// It moves to another engine: its requests wait with no limit, and it may come back by another name (#767).
    moving: bool,
}

impl Turn {
    fn moves(mark: Option<&OnDemandMark>) -> bool {
        mark.is_some_and(|mark| mark.group == OnDemandMark::MOVE)
    }
}

/// When the settings last named the model a request waits for (#772).
struct Named {
    at: f64,
    /// Whether it moved then.
    moving: bool,
}

impl Named {
    /// How many seconds in a row they do not name it before its requests leave it. For less they may have been read between two writes.
    const GONE_FOR: f64 = 10.0;

    /// Takes in what a turn found: the refusal of a request whose model has been gone for too long.
    fn refusal(&mut self, turn: &Turn, now: f64) -> Option<(&'static str, &'static str)> {
        if !turn.gone {
            *self = Self { at: now, moving: turn.moving };
        }
        let is_lost = turn.gone && !self.moving && now - self.at >= Self::GONE_FOR;
        is_lost.then_some(("the model left the board while the request waited for it", OwnRefusal::GONE))
    }
}

impl<'a> Admission<'a> {
    /// How long the queue sleeps before it looks again, if nothing wakes it.
    const TURN: Duration = Duration::from_millis(250);

    /// The wait of `record`'s request for `output` under `policy`, until `leave` says it goes. The places are the scout's word, or the
    /// policy's number when it says none.
    pub fn new(
        proxy: &'a Proxy,
        record: &'a RequestRecord,
        output: &'a MachineOutput,
        policy: &Policy,
        leave: QueueLeave,
    ) -> Self {
        Self {
            proxy,
            record,
            output,
            leave,
            unsaid: Self::places_of(None, policy),
            client_timeout: policy.queue.client_timeout(record.route.client_timeout_seconds).max(10),
        }
    }

    /// How many requests the model takes at once, by what was said of its places.
    fn places_of(said: Option<u32>, policy: &Policy) -> u32 {
        // absent-ok: a figure past `u32` is no place count: one is what a model has at least.
        u32::try_from(said.map_or(policy.max_slots, i64::from)).unwrap_or(1).max(1)
    }

    /// Whether a place of the model is free now: `output_has_capacity`. An assembly of an on-demand group that is not on the card has
    /// none: a request waits for its turn (issue #302).
    pub fn has_room(proxy: &Proxy, output: &MachineOutput, policy: &Policy) -> bool {
        Self::open(output) && proxy.queue.taken(&output.group()) < Self::places_of(proxy.places.of(output), policy)
    }

    /// The same by the last number said of its places: a look at the pools asks no machine (issue #754).
    pub fn had_room(proxy: &Proxy, output: &MachineOutput, policy: &Policy) -> bool {
        Self::open(output) && proxy.queue.taken(&output.group()) < Self::places_of(proxy.places.last(output), policy)
    }

    /// Whether nothing stands before the model's places: it is of no on-demand group, or on a card of its group.
    pub fn open(output: &MachineOutput) -> bool {
        output.on_demand.as_ref().is_none_or(|mark| mark.state == OnDemandState::Open)
    }

    /// Whether a request to the model is turned away at once and goes on: by its group, which failed to start it or is switched off, or by
    /// its machine's entry, no copy of it running (issue #754). One that stands in a group is waited for.
    pub fn turns_away(output: &MachineOutput) -> bool {
        output.on_demand.as_ref().map_or(output.no_copy, |mark| mark.refusal().is_some())
    }

    /// A vanished output cannot admit a request to its previous port. It also cannot renew an engine move's
    /// unlimited hold: the ordinary queue limit and the next pool row apply. Without a move it is waited for `Named::GONE_FOR` seconds.
    fn on_demand_now(proxy: &Proxy, output: &MachineOutput) -> Turn {
        let settings = proxy.settings.current();
        let found = settings.models.output(&output.id).and_then(|output| output.machine.as_ref());
        let mark = found.and_then(|machine| machine.on_demand.clone());
        let held = found.is_none() || mark.as_ref().is_some_and(|mark| mark.state == OnDemandState::Held);
        let gone = found.is_none() && !settings.stale;
        Turn { held, stuck: held && settings.stale, gone, moving: Turn::moves(mark.as_ref()), mark }
    }

    /// The request's line in the journal and on the board.
    fn entry(&self, started: f64) -> Value {
        json!({
            "id": self.record.id,
            "route": self.record.route.label,
            "routeId": self.record.route.id,
            "group": self.output.group(),
            "priority": self.record.route.priority,
            "queuedAt": started as i64,
            "preemptTried": false,
            "cloudTried": false,
            "queueNodeId": Value::Null,
            "thresholds": {"priorityAt": Value::Null, "cloudAt": Value::Null, "clientTimeoutSeconds": self.client_timeout},
        })
    }

    /// How many requests the model takes at once, as it is known now: read anew at each look, as the model may have been loading when the request
    /// came. By the word of that moment, four requests to a model of four places went one by one (#772).
    fn places(&self) -> u32 {
        self.proxy.places.awaited(self.output).map_or(self.unsaid, |said| said.max(1))
    }

    /// Waits until a place is taken: the place, and how long it took in milliseconds; or how the request ended meanwhile. `way_on` says
    /// whether the pool still has a row ready now, when the patience is over.
    pub fn wait(&self, client: &mut ClientSide, way_on: &dyn Fn() -> bool) -> Result<(Slot<'a>, i64), Ending> {
        let queue = &self.proxy.queue;
        let group = self.output.group();
        // Asked as the request comes: the last number said may be of the run before.
        self.proxy.places.of(self.output);
        let (started, entry) = {
            let started = self.proxy.clock.epoch();
            (started, self.entry(started))
        };
        let seat = queue.enter(&self.record.id, &group);
        self.proxy.board.add_pending(entry.clone());
        self.note("queued", Some(&entry), json!({}));
        let ended = self.take_turns(&seat, client, started, &entry, way_on);
        self.proxy.board.remove_pending(&self.record.id);
        ended
    }

    fn take_turns(
        &self,
        seat: &crate::queue::Seat<'a>,
        client: &mut ClientSide,
        started: f64,
        entry: &Value,
        way_on: &dyn Fn() -> bool,
    ) -> Result<(Slot<'a>, i64), Ending> {
        let mut last_keepalive = started;
        let mut leave = self.leave;
        let mut named = Named { at: started, moving: Turn::moves(self.output.on_demand.as_ref()) };
        loop {
            let now = self.proxy.clock.epoch();
            let elapsed = now - started;
            let elapsed_ms = (elapsed * 1000.0).round() as i64;
            if client.has_left() {
                self.note("client_disconnected_queued", None, json!({"elapsedSec": Self::tenths(elapsed)}));
                return Err(Ending::ClientGone);
            }
            if client.head_sent() && now - last_keepalive >= Policy::KEEPALIVE_SEC {
                last_keepalive = now;
                self.keep_alive(client, elapsed)?;
            }
            self.tell_board(&leave, seat.position(), started, elapsed_ms);
            let turn = Self::on_demand_now(self.proxy, self.output);
            if let Some((why, kind)) = turn.mark.as_ref().and_then(OnDemandMark::refusal).or(named.refusal(&turn, now)) {
                self.note(kind, Some(entry), json!({"queuedMs": elapsed_ms, "error": why}));
                let left = turn.mark.as_ref().and_then(|mark| mark.after.retry_at).map(|at| (at as f64 - now).ceil());
                let wait = left.filter(|left| *left > 0.0).map(|left| left as u64);
                return Err(Ending::Blocked { status: 503, words: why.to_string(), kind, wait });
            }
            // A held request asks for no place at all: a place taken and given back would wake every other waiter, and they the next.
            let slot = if turn.held { None } else { seat.try_take(self.places()) };
            if let Some(slot) = slot {
                self.proxy.board.update_active(&self.record.route.id, &self.record.id, json!({"slotAt": Self::thousandths(now)}));
                self.note("admitted", Some(entry), json!({"queuedMs": elapsed_ms}));
                return Ok((slot, elapsed_ms));
            }
            if turn.stuck || (!turn.moving && leave.due(elapsed)) {
                if leave.to == LeaveTo::Next && way_on() {
                    self.note("queue_yield", Some(entry), json!({"queuedMs": elapsed_ms}));
                    return Err(Ending::Yielded(elapsed_ms));
                }
                if leave.to == LeaveTo::Next {
                    // Its pool has nowhere to go any more: the limit holds, from the start of the wait.
                    leave = leave.without_way();
                    continue;
                }
                if turn.stuck {
                    return Err(Ending::Refused(EntryRefusal::settings_unreadable()));
                }
                self.note("queue_limit", Some(entry), json!({"queuedMs": elapsed_ms}));
                return Err(Self::limit_reached(&leave));
            }
            seat.wait(Self::TURN);
        }
    }

    fn keep_alive(&self, client: &mut ClientSide, elapsed: f64) -> Result<(), Ending> {
        if let Err(ending) = client.keepalive(self.record.model_said()) {
            self.note("client_disconnected_queued", None, json!({"elapsedSec": Self::tenths(elapsed)}));
            return Err(ending);
        }
        self.note("queue_keepalive", None, json!({"elapsedSec": Self::tenths(elapsed)}));
        Ok(())
    }

    fn tell_board(&self, leave: &QueueLeave, position: usize, started: f64, elapsed_ms: i64) {
        let (leave_at, leave_to) = leave.said(started);
        let queue = json!({
            "queuedMs": elapsed_ms,
            "position": position,
            "priority": self.record.route.priority,
            "since": Self::thousandths(started),
            "leaveAt": leave_at.map(Self::thousandths),
            "leaveTo": leave_to,
        });
        self.proxy.board.update_active(&self.record.route.id, &self.record.id, json!({"phase": "queued", "queue": queue}));
    }

    fn limit_reached(leave: &QueueLeave) -> Ending {
        // absent-ok: `due` said it has a time, or this is not reached.
        let limit = leave.after.unwrap_or_default() as i64;
        let words = format!("the model's queue waited its limit of {limit} s");
        Ending::Blocked { status: 503, words, kind: "queue_timeout", wait: None }
    }

    fn note(&self, event: &str, item: Option<&Value>, fields: Value) {
        self.proxy.recorder.event(event, &self.record.route.label, &self.record.id, item, fields);
    }

    fn tenths(value: f64) -> f64 {
        (value * 10.0).round() / 10.0
    }

    fn thousandths(value: f64) -> f64 {
        (value * 1000.0).round() / 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::tests::HandClock;
    use crate::clock::{Clock, SystemClock};
    use crate::config::ProxyConfig;
    use rules::LeaveTo;

    /// A proxy over a data folder of the test's own, whose proxies' file holds one machine's model with `mark`.
    fn proxy(name: &str, mark: &Value) -> (Proxy, std::path::PathBuf) {
        proxy_at(name, mark, std::sync::Arc::new(SystemClock::new()))
    }

    /// The same on a clock of the test's.
    fn proxy_at(name: &str, mark: &Value, clock: std::sync::Arc<dyn Clock>) -> (Proxy, std::path::PathBuf) {
        let folder = std::env::temp_dir().join(format!("caravan-admission-{name}-{}", std::process::id()));
        let config = ProxyConfig::from_lookup(|said| match said {
            "CARAVAN_DATA_DIR" => Some(folder.to_string_lossy().into_owned()),
            "CARAVAN_RUST_ENTRY_PORT" => Some("1".to_string()),
            _ => None,
        })
        .unwrap();
        let proxy = Proxy::with_clock(config, clock);
        let file = proxy.config.proxies_file.clone();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        (proxy, write(&file, mark))
    }

    fn write(file: &std::path::Path, mark: &Value) -> std::path::PathBuf {
        let output = json!({"id": "mm:a", "upstreamType": "machine", "upstreamModel": "a", "upstreamHost": "h", "upstreamPort": 8092,
            "hostId": "box", "stopped": true, "onDemand": mark});
        std::fs::write(file, json!({"routes": [], "routers": [{"id": "r", "outputs": [output]}]}).to_string()).unwrap();
        file.to_path_buf()
    }

    fn output(proxy: &Proxy) -> MachineOutput {
        proxy.settings.current().models.output("mm:a").and_then(|output| output.machine.clone()).unwrap()
    }

    #[test]
    fn a_held_assembly_has_no_place_and_a_turn_reads_its_mark_anew() {
        let (proxy, file) = proxy("held", &json!({"group": "g1", "state": "held"}));
        let held = output(&proxy);
        let mut queued = held.clone();
        queued.on_demand = None;
        assert_eq!(Admission::on_demand_now(&proxy, &queued).mark.map(|mark| mark.state), Some(OnDemandState::Held));
        assert!(!Admission::has_room(&proxy, &held, &Policy::read(None)), "negative: no place while another has the card");
        let now = |proxy: &Proxy| Admission::on_demand_now(proxy, &held).mark.map(|mark| mark.state);
        assert_eq!(now(&proxy), Some(OnDemandState::Held));
        std::thread::sleep(Duration::from_millis(20));
        write(&file, &json!({"group": "g1", "state": "open"}));
        assert_eq!(now(&proxy), Some(OnDemandState::Open), "the request read at its coming sees the card come");
        assert!(Admission::has_room(&proxy, &output(&proxy), &Policy::read(None)), "open, it takes its places");
        std::thread::sleep(Duration::from_millis(20));
        write(&file, &json!({"group": "g1", "state": "failed", "why": "no room on GPU 0"}));
        assert_eq!(now(&proxy), Some(OnDemandState::Failed("no room on GPU 0".to_string())));
        drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
    }

    /// The old output can vanish when the new process takes its saved name. Reopen it after the deadline so a broken wait
    /// fails the assertion instead of hanging the test binary.
    #[test]
    fn a_vanished_move_output_obeys_the_pool_and_queue_deadlines() {
        for (phase, stopped, next) in [("draining", false, true), ("starting", true, false)] {
            let held = json!({"group": OnDemandMark::MOVE, "state":"held"});
            let (proxy, file) = proxy(phase, &held);
            let mut machine = output(&proxy);
            machine.no_copy = stopped;
            let (record, mut client, _near) = waiting(&proxy);
            let leave = QueueLeave { after: Some(0.45), to: LeaveTo::Next, limit: Some(0.65) };
            let admission = Admission::new(&proxy, &record, &machine, &Policy::read(None), leave);
            let result = std::thread::scope(|scope| {
                scope.spawn(|| {
                    std::thread::sleep(Duration::from_millis(250));
                    std::fs::write(&file, r#"{"routes":[],"routers":[]}"#).unwrap();
                    std::thread::sleep(Duration::from_millis(1000));
                    write(&file, &Value::Null);
                });
                admission.wait(&mut client, &|| next)
            });
            drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
            if next {
                assert!(matches!(result, Err(Ending::Yielded(_))), "{phase}");
            } else {
                assert!(matches!(result, Err(Ending::Blocked { kind: "queue_timeout", .. })), "{phase}");
            }
        }
    }

    /// What the settings say of the model a request waits for.
    #[derive(Clone, Copy)]
    enum Say {
        /// Its output, as it was.
        Named,
        /// They read well, and there is no such output.
        Gone,
        /// Nothing: their file does not read.
        Unread,
    }

    impl Say {
        /// Puts the file that says so in the place of `file`, whole, as the controller does.
        fn put(self, file: &std::path::Path, mark: &Value) {
            let next = file.with_extension("next");
            match self {
                Self::Named => drop(write(&next, mark)),
                Self::Gone => std::fs::write(&next, r#"{"routes": [], "routers": []}"#).unwrap(),
                Self::Unread => std::fs::write(&next, r#"{"routes": [],}"#).unwrap(),
            }
            std::fs::rename(&next, file).unwrap();
        }
    }

    /// How a request to `mark`ed `a`, whose one place is taken, fares: it comes to the queue when the settings say `at_first`. After each step — the seconds
    /// that pass, and what the settings say meanwhile — whether it still waits; and the kind it ends with, at the latest when its limit of 3000 s is over.
    fn fares(name: &str, mark: &Value, at_first: Say, steps: &[(f64, Say)]) -> (Vec<bool>, &'static str) {
        let clock = HandClock::at(1_000_000.0);
        let (proxy, file) = proxy_at(name, mark, clock.clone());
        let output = output(&proxy);
        at_first.put(&file, mark);
        let (record, mut client, _near) = waiting(&proxy);
        proxy.board.add_active("Charlie", &record.route.id, record.active_json());
        let limit = Some(3_000.0);
        let leave = QueueLeave { after: limit, to: LeaveTo::Refuse, limit };
        let admission = Admission::new(&proxy, &record, &output, &Policy::read(None), leave);
        let place = proxy.queue.enter("r0", &output.group()).try_take(1);
        let told = std::thread::scope(|scope| {
            let request = scope.spawn(|| admission.wait(&mut client, &|| false).map(|_| ()));
            // As its last turn said it: a record is made with 0 ms before the first one, and only a turn says since when it waits.
            let waited = || {
                let item = proxy.board.active_item(&record.route.id, &record.id)?;
                item["queue"]["since"].as_f64().and(item["queue"]["queuedMs"].as_i64())
            };
            // Until a turn has begun that finds it waiting for so long, or it has ended: what stood in the settings by then was read.
            let until = |passed: i64| {
                while !request.is_finished() && waited().is_none_or(|waited| waited < passed) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            };
            // Its wait is counted from its first turn, so no second passes before that one.
            until(0);
            let pass = |seconds: f64| {
                clock.step(seconds);
                until(((clock.epoch() - 1_000_000.0) * 1000.0).round() as i64);
            };
            let waits = steps.iter().map(|&(seconds, say)| {
                say.put(&file, mark);
                pass(seconds.max(0.001));
                pass(0.001);
                !request.is_finished()
            });
            let waits = waits.collect();
            clock.step(3_000.0);
            (waits, request.join().unwrap())
        });
        drop(place);
        drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
        match told {
            (waits, Err(Ending::Blocked { status: 503, kind, .. })) => (waits, kind),
            (_, other) => panic!("{name}: {other:?}"),
        }
    }

    /// Issue #772 (Р03): a machine was taken off the board, and a request that waited for its model waited on to the limit of its queue, tens of minutes.
    /// Ten seconds in a row with no such output are enough. A shorter time is a reading of the settings in between, and a model that moves to another
    /// engine may come back by another name: its request keeps the limit of the queue (#767).
    #[test]
    fn a_request_whose_output_left_the_board_waits_for_it_ten_seconds() {
        use Say::{Gone, Named};
        let of_a_group = json!({"group": "g1", "state": "held"});
        for (name, mark) in [("gone-from-a-group", &of_a_group), ("gone-from-a-machine", &Value::Null)] {
            let told = fares(name, mark, Named, &[(0.0, Gone), (9.9, Gone), (0.2, Gone)]);
            assert_eq!(told, (vec![true, true, false], "model_gone"), "{name}");
        }
        let came_back = fares("came-back", &of_a_group, Named, &[(9.9, Gone), (0.1, Named), (9.9, Gone), (0.2, Gone)]);
        assert_eq!(came_back, (vec![true, true, true, false], "model_gone"), "negative: the ten seconds are counted anew");
        let moving = json!({"group": OnDemandMark::MOVE, "state": "held"});
        assert_eq!(fares("gone-as-it-moved", &moving, Named, &[(0.0, Gone), (30.0, Gone)]), (vec![true, true], "queue_timeout"));
        // The settings changed between the choice of the model and the queue: no turn of this request has found it named.
        let too_late = fares("gone-before-it-came", &Value::Null, Gone, &[(9.9, Gone), (0.2, Gone)]);
        assert_eq!(too_late, (vec![true, false], "model_gone"), "the ten seconds go from its coming");
    }

    /// A file that does not read takes no model off the board, however long it does not: a request that waits for a place waits on (#772), past the ten
    /// seconds a model that is gone is waited for.
    #[test]
    fn a_request_waits_on_past_ten_seconds_of_a_file_that_does_not_read() {
        use Say::{Gone, Named, Unread};
        let on_the_card = json!({"group": "g1", "state": "open"});
        for (name, mark) in [("unread-of-a-machine", &Value::Null), ("unread-of-a-group", &on_the_card)] {
            let told = fares(name, mark, Named, &[(0.0, Unread), (30.0, Unread)]);
            assert_eq!(told, (vec![true, true], "queue_timeout"), "{name}");
        }
        let (proxy, file) = proxy("unread-after-it-left", &Value::Null);
        let output = output(&proxy);
        let gone_by = |say: Say| {
            say.put(&file, &Value::Null);
            Admission::on_demand_now(&proxy, &output).gone
        };
        assert_eq!([Gone, Unread, Gone, Named].map(gone_by), [true, false, true, false], "what stands in it now nobody knows");
        drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
    }

    /// A request of the test's own, and its client's end of the socket.
    fn waiting(proxy: &Proxy) -> (RequestRecord, ClientSide, std::net::TcpStream) {
        let route = rules::Route::normalize(&json!({"label": "Charlie", "id": "client-charlie"})).unwrap();
        let record = RequestRecord {
            id: "r1".to_string(),
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            client: "10.0.0.2".to_string(),
            started: proxy.clock.epoch(),
            route,
            pool_id: "live:mm:a".to_string(),
            pool_name: "a".to_string(),
            summary: json!({"model": "a"}),
            client_deadline: proxy.clock.epoch() + 600.0,
            reader_for: None,
        };
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let near = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (far, _) = listener.accept().unwrap();
        (record, ClientSide::new(far, std::sync::Arc::clone(&proxy.clock)), near)
    }

    /// The wait of a request to `mark`ed `a`, with a limit of `limit` seconds; `then` is written `after` the wait began, when said.
    fn wait(name: &str, mark: &Value, then: Option<(Duration, Value)>, limit: f64) -> (Result<u32, Ending>, u32) {
        let (proxy, file) = proxy(name, mark);
        let output = output(&proxy);
        let (record, mut client, _near) = waiting(&proxy);
        let leave = QueueLeave { after: Some(limit), to: LeaveTo::Refuse, limit: Some(limit) };
        let admission = Admission::new(&proxy, &record, &output, &Policy::read(None), leave);
        let ended = std::thread::scope(|scope| {
            if let Some((after, said)) = then {
                let file = file.clone();
                scope.spawn(move || {
                    std::thread::sleep(after);
                    write(&file, &said);
                });
            }
            admission.wait(&mut client, &|| false).map(|(_slot, _)| proxy.queue.taken(&output.group()))
        });
        let taken = proxy.queue.taken(&output.group());
        drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
        (ended, taken)
    }

    /// How the wait of a request to `mark`ed `a` ends when the file its mark comes by stops reading `after` it began; its pool has a row ready when `row`.
    fn wait_as_the_file_breaks(name: &str, mark: &Value, after: Duration, row: bool) -> Result<(), Ending> {
        let (proxy, file) = proxy(name, mark);
        let output = output(&proxy);
        let (record, mut client, _near) = waiting(&proxy);
        let (limit, to) = (Some(20.0), if row { LeaveTo::Next } else { LeaveTo::Refuse });
        let admission = Admission::new(&proxy, &record, &output, &Policy::read(None), QueueLeave { after: limit, to, limit });
        let began = std::time::Instant::now();
        let ended = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(after);
                std::fs::write(&file, "{\"routes\": [],}").unwrap();
            });
            // The first turn of a request that comes after the break is after it.
            std::thread::sleep(if after.is_zero() { Duration::from_millis(100) } else { Duration::ZERO });
            admission.wait(&mut client, &|| row).map(|_| ())
        });
        assert!(began.elapsed() < Duration::from_secs(10), "{name}: long before its limit of 20 s");
        drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
        ended
    }

    /// Until the file is repaired no mark in it changes: a request that waits for one hears so at once (issue #769), or goes on to the next row of its
    /// pool. One to the assembly on the card goes in as before.
    #[test]
    fn a_request_held_by_a_file_that_does_not_read_is_not_kept_waiting() {
        let (held, open) = (json!({"group": "g1", "state": "held"}), json!({"group": "g1", "state": "open"}));
        for (name, after) in [("came-after-the-break", Duration::ZERO), ("waited-before-it", Duration::from_millis(400))] {
            let Err(Ending::Refused(refusal)) = wait_as_the_file_breaks(name, &held, after, false) else {
                panic!("{name}: it was let in, or told of another thing");
            };
            let words = (refusal.error.status, refusal.error.message.as_str());
            assert_eq!(words, (503, "The caravan cannot read its settings now. Try again later."), "{name}");
        }
        assert!(matches!(wait_as_the_file_breaks("row-ready", &held, Duration::ZERO, true), Err(Ending::Yielded(_))));
        assert!(wait_as_the_file_breaks("on-the-card", &open, Duration::ZERO, false).is_ok(), "its mark says what is so");
        let moving = json!({"group": OnDemandMark::MOVE, "state": "held"});
        let ended = wait_as_the_file_breaks("moving", &moving, Duration::ZERO, false);
        assert!(matches!(ended, Err(Ending::Refused(_))), "a move's hold has no limit, and is as stuck");
    }

    /// A model at work whose one place is taken: the file that does not read changes nothing about it, and the place is given once it is free.
    #[test]
    fn a_request_that_waits_for_a_place_waits_on_while_the_file_does_not_read() {
        for (name, mark) in [("place", Value::Null), ("place-of-a-group", json!({"group": "g1", "state": "open"}))] {
            let (proxy, file) = proxy(name, &mark);
            let output = output(&proxy);
            let (record, mut client, _near) = waiting(&proxy);
            let leave = QueueLeave { after: Some(20.0), to: LeaveTo::Refuse, limit: Some(20.0) };
            let admission = Admission::new(&proxy, &record, &output, &Policy::read(None), leave);
            let taken = proxy.queue.enter("r0", &output.group()).try_take(1).unwrap();
            std::fs::write(&file, "{\"routes\": [],}").unwrap();
            let ended = std::thread::scope(|scope| {
                scope.spawn(|| {
                    std::thread::sleep(Duration::from_millis(600));
                    drop(taken);
                });
                admission.wait(&mut client, &|| false).map(|(_slot, waited)| waited)
            });
            drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
            let waited = ended.unwrap_or_else(|_| panic!("{name}: it was refused"));
            assert!((500..10_000).contains(&waited), "{name}: {waited} ms");
        }
    }

    #[test]
    fn a_request_to_a_held_assembly_waits_its_turn_and_takes_no_place_meanwhile() {
        let held = json!({"group": "g1", "state": "held"});
        let (ended, taken) = wait("held-all", &held, None, 1.0);
        assert!(
            matches!(ended, Err(Ending::Blocked { kind: "queue_timeout", .. })),
            "held for the whole wait, it waited its limit; negative: it was let in: {:?}",
            ended.as_ref().map_err(|_| "ended")
        );
        assert_eq!(taken, 0, "no place was taken for it");
        let open = json!({"group": "g1", "state": "open"});
        let (ended, _) = wait("held-then-open", &held, Some((Duration::from_millis(400), open)), 10.0);
        assert_eq!(ended.ok(), Some(1), "the card came: it took its place within the wait");
        let failed = json!({"group": "g1", "state": "failed", "why": "c0a1b2c3e: the model file is not there"});
        let (ended, _) = wait("held-then-failed", &held, Some((Duration::from_millis(400), failed)), 10.0);
        match ended {
            Err(Ending::Blocked { status, words, kind, wait }) => {
                assert_eq!((status, words.as_str(), kind), (503, "c0a1b2c3e: the model file is not there", "on_demand_failed"));
                assert_eq!(wait, None, "negative: nobody said when it is tried again");
            }
            other => panic!("a start that failed is said to its waiting request: {:?}", other.map_err(|_| "another ending")),
        }
        let off = json!({"group": "g1", "state": "off", "why": "the on-demand group g1 is off"});
        let (ended, taken) = wait("off", &off, None, 10.0);
        match ended {
            Err(Ending::Blocked { status, words, kind, .. }) => {
                assert_eq!((status, words.as_str(), kind), (503, "the on-demand group g1 is off", "on_demand_off"));
            }
            other => panic!("a group switched off says so at once: {:?}", other.map_err(|_| "another ending")),
        }
        assert_eq!(taken, 0, "negative: no place was taken for it");
    }

    /// Issue #761: a request waited for its turn on a machine that no longer answered for as long as its queue let it — fifty minutes — and the next
    /// row of its pool was free. It hears at once that the machine is silent, one that waits already too; and once the machine is back, nobody
    /// does anything for the next one to go.
    #[test]
    fn a_request_to_a_model_of_a_silent_machine_waits_for_nothing() {
        let (held, open) = (json!({"group": "g1", "state": "held"}), json!({"group": "g1", "state": "open"}));
        let silent = json!({"group": "g1", "state": "silent", "why": "the machine hotel has not reported"});
        let fell_silent = Some((Duration::from_millis(400), silent.clone()));
        for (name, mark, then) in [("silent", &silent, None), ("held-then-silent", &held, fell_silent)] {
            let (ended, taken) = wait(name, mark, then, 10.0);
            let Err(Ending::Blocked { status, words, kind, wait: left }) = ended else {
                panic!("{name}: it was let in, or waited its limit")
            };
            assert_eq!((status, words.as_str(), kind), (503, "the machine hotel has not reported", "on_demand_silent"), "{name}");
            assert_eq!((left, taken), (None, 0), "{name}: nobody knows when it is back, and no place was taken");
        }
        assert_eq!(wait("back", &open, None, 10.0).0.ok(), Some(1), "negative: the machine is back");
        let (proxy, file) = proxy("silent-row", &silent);
        assert!(Admission::turns_away(&output(&proxy)), "a pool names the row after it");
        drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
    }

    /// Issue #755: a person stopped the model as it loaded, and a program branches on a kind of its own; one that falls every time is refused for
    /// minutes, and the program hears for how long.
    #[test]
    fn a_refusal_says_what_befell_the_start_and_how_long_it_stands() {
        let stopped =
            json!({"group": "g1", "state": "failed", "why": "c0a1b2c3e was stopped while it was loading", "stopped": true});
        let Err(Ending::Blocked { kind, wait: left, .. }) = wait("stopped", &stopped, None, 10.0).0 else {
            panic!("it was let in")
        };
        assert_eq!((kind, left), ("on_demand_stopped", None));
        let until = SystemClock::new().epoch() as i64 + 500;
        let fell = json!({"group": "g1", "state": "failed", "why": "CUDA error: out of memory", "retryAt": until});
        let Err(Ending::Blocked { kind, wait: left, .. }) = wait("fell", &fell, None, 10.0).0 else { panic!("it was let in") };
        assert_eq!(kind, "on_demand_failed");
        assert!(left.is_some_and(|left| (490..=500).contains(&left)), "{left:?}");
        let over = json!({"group": "g1", "state": "failed", "why": "CUDA error: out of memory", "retryAt": 1_000});
        let Err(Ending::Blocked { wait: left, .. }) = wait("over", &over, None, 10.0).0 else { panic!("it was let in") };
        assert_eq!(left, None, "negative: that moment is over, and the group is about to say so");
    }

    /// Issue #772 (Н013): requests that came while the model loaded waited on by the one place the policy gives a model of no number, though it said
    /// four by then.
    #[test]
    fn a_request_that_waits_takes_a_place_its_model_says_later() {
        let (proxy, file) = proxy("places-later", &Value::Null);
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let mut machine = output(&proxy);
        machine.upstream_host = "127.0.0.1".to_string();
        machine.upstream_port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let (policy, group) = (Policy::read(None), machine.group());
        let first = proxy.queue.enter("r0", &group).try_take(1).unwrap();
        let (record, mut client, _near) = waiting(&proxy);
        let leave = QueueLeave { after: Some(20.0), to: LeaveTo::Refuse, limit: Some(20.0) };
        let admission = Admission::new(&proxy, &record, &machine, &policy, leave);
        std::thread::scope(|scope| {
            let (done, waiting) = std::sync::mpsc::channel::<()>();
            let answers = scope.spawn(move || {
                let mut said = 0;
                while waiting.recv_timeout(Duration::from_millis(5)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                    let (mut stream, _) = match listener.accept() {
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => continue,
                        other => other.unwrap(),
                    };
                    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                    std::io::BufRead::read_line(&mut std::io::BufReader::new(&stream), &mut String::new()).unwrap();
                    let slots = if said == 0 { "null" } else { "4" };
                    let body = format!(r#"{{"caravan": {{"slots": {slots}}}}}"#);
                    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    std::io::Write::write_all(&mut stream, format!("{head}{body}").as_bytes()).unwrap();
                    said += 1;
                }
                said
            });
            let place = admission.wait(&mut client, &|| false).ok();
            drop(done);
            assert_eq!(answers.join().unwrap(), 2, "it waited while no number was said and asked again");
            assert!(place.is_some(), "the second request got a place");
            assert_eq!(proxy.queue.taken(&group), 2, "it stands beside the first, which is still answered");
        });
        drop(first);
        drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
    }

    /// A client may close its own half once it has said all, and wait for its answer: to the socket that is what a client's leaving is too (issue #772).
    #[test]
    fn a_client_that_closed_its_own_half_waits_its_turn_and_one_that_left_does_not() {
        let held = json!({"group": "g1", "state": "held"});
        for (name, leaves) in [("half", false), ("left", true)] {
            let (proxy, file) = proxy(name, &held);
            let output = output(&proxy);
            let (record, mut client, near) = waiting(&proxy);
            near.shutdown(std::net::Shutdown::Write).unwrap();
            let near = (!leaves).then_some(near);
            let leave = QueueLeave { after: Some(20.0), to: LeaveTo::Refuse, limit: Some(20.0) };
            let admission = Admission::new(&proxy, &record, &output, &Policy::read(None), leave);
            let ended = std::thread::scope(|scope| {
                scope.spawn(|| {
                    std::thread::sleep(Duration::from_secs(4));
                    write(&file, &json!({"group": "g1", "state": "open"}));
                });
                admission.wait(&mut client, &|| false).map(|(_, waited)| waited)
            });
            if leaves {
                assert!(matches!(ended, Err(Ending::ClientGone)), "nobody waits: {ended:?}");
            } else {
                assert!(ended.is_ok_and(|waited| waited >= 3_000), "it waits for the card");
            }
            drop(near);
            drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
        }
    }

    #[test]
    fn an_output_of_no_group_is_none_of_this() {
        let (proxy, file) = proxy("plain", &Value::Null);
        let turn = Admission::on_demand_now(&proxy, &output(&proxy));
        assert_eq!((turn.mark, turn.held, turn.stuck), (None, false, false), "negative: no mark, no hold");
        drop(std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()));
    }
}
