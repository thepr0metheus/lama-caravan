//! The watchdog beside a start of somebody else's, and an attempt of its own that came to no process (issue #755), on the machine of the
//! starts' tests (`TurnRig`): a cell that falls until a file of the test's stands beside it.

#![allow(clippy::panic, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::cells::records::CellRecords;
use crate::starts::turn::tests::{CELL, MODEL, TurnRig};
use crate::tests::StandIn;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// A cell that was started and fell once: its watchdog owes it the second start.
struct Fallen {
    rig: TurnRig,
    watchdog: Watchdog,
    cell: Arc<Cell>,
}

impl Fallen {
    fn new(name: &str, answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        Self::that_says(name, &Value::Null, answer)
    }

    /// The same for a cell whose start names where it says that it is ready: `health`, null for none.
    fn that_says(name: &str, health: &Value, answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        let rig = TurnRig::with_controller(name, answer);
        let watchdog = watchdog_of(&rig.rig);
        let mut asked = rig.command();
        asked["healthPath"] = health.clone();
        asked["shellLine"] =
            json!(format!("if [ -e '{}' ]; then {}; fi; echo 'CUDA out of memory'; exit 1", rig.file("up"), rig.line()));
        assert_eq!(rig.start(&asked).unwrap()["ok"], true);
        let cell = rig.cells().table.at(CELL);
        let made = Self { rig, watchdog, cell };
        made.falls(1);
        assert_eq!(made.owed(), json!(2), "it fell, and its second start is owed: {:?}", made.note());
        std::fs::write(made.rig.file("up"), "").unwrap();
        made
    }

    fn note(&self) -> Option<Value> {
        self.cell.facts().crash.as_ref().and_then(CrashNote::public)
    }

    /// The watchdog looks until it has seen so many falls.
    fn falls(&self, count: i64) {
        for _ in 0..500 {
            self.watchdog.tick();
            if self.note().is_some_and(|note| note["count"] == count) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no fall {count}: {:?}", self.note());
    }

    /// The start its watchdog owes it, by number; null when none.
    fn owed(&self) -> Value {
        self.note().and_then(|note| note.get("retryTry").cloned()).unwrap_or_default()
    }

    /// Ten seconds later the watchdog makes the start it owes, and the start goes to its end.
    fn attempt(&self) {
        self.rig.clock.pass(10);
        self.watchdog.tick();
        self.rig.settled();
    }

    /// The start it owes is made. That run opens its port, answers its health where it `answers`, and falls `stood` seconds after its launch. The start that is
    /// owed then, and the falls in a row.
    fn stands(&self, stood: u64, answers: bool) -> (Value, Value) {
        let falls = self.note().unwrap()["count"].as_i64().unwrap();
        self.attempt();
        let (pid, _) = self.cell.process.own_run().unwrap();
        Watchdog::watch(&self.cell, Some(&BTreeSet::from([self.cell.port().unwrap()])));
        if answers {
            let figures = rules::RunReady { at: 1, health_seconds: 1.0, vram_mib: None, ram_mib: None };
            self.cell.facts().ready = Some(crate::cells::ready::ReadyNote { pid, figures });
        }
        self.rig.clock.pass(stood);
        Signals::kill(pid).unwrap();
        self.falls(falls + 1);
        (self.owed(), self.note().unwrap()["failedInRow"].clone())
    }

    /// What its card says of it.
    fn card(&self) -> String {
        self.rig.cells().view(&self.cell)["lastError"].as_str().unwrap().to_string()
    }
}

/// A controller that knows nothing of the cell's start: its process is launched again as it ran.
fn no_word(_: &str) -> Vec<u8> {
    StandIn::answer("200 OK", br#"{"ok": false, "error": "no such address here"}"#)
}

fn is_question(head: &str) -> bool {
    head.contains("/api/fleet/cell-start?")
}

/// The first change can arrive while the heartbeat still sends a previous report.
#[test]
fn the_heartbeat_wakes_for_a_crash_and_again_for_its_restart() {
    let fallen = Fallen::new("wake-on-fall", |_| StandIn::answer("200 OK", br#"{"ok": false, "error": "no such address here"}"#));
    let changed = || fallen.watchdog.wait_for_change(Duration::ZERO);
    assert!(changed(), "the first report must not wait a minute after the crash");
    fallen.watchdog.tick();
    assert!(!changed(), "no extra report while the restart is not due");
    fallen.attempt();
    assert!(fallen.cell.process.own_run().is_some());
    assert!(changed(), "the restart also cuts the heartbeat's rest short");
    assert!(!changed(), "a single event does not keep the heartbeat awake");
}

/// A person starts the fallen cell while the watchdog asks the controller for the same start: one run is made, the person's. The watchdog
/// owes the cell nothing more, whether it would have repeated the run of before or made a start of the settings saved since.
#[test]
fn the_watchdog_brings_no_second_run_beside_a_start_under_way() {
    for silent in [true, false] {
        let (asked, question): (Sender<()>, Receiver<()>) = channel();
        let (resume, answer) = channel::<Value>();
        let (serve, served) = channel::<()>();
        let fallen = Fallen::new(&format!("beside-{silent}"), move |head| {
            if is_question(head) {
                asked.send(()).unwrap();
                let said = answer.recv_timeout(Duration::from_secs(5)).unwrap();
                return if said.is_null() { Vec::new() } else { StandIn::answer("200 OK", said.to_string().as_bytes()) };
            }
            served.recv_timeout(Duration::from_secs(5)).unwrap();
            TurnRig::model(head)
        });
        let mut by_hand = fallen.rig.command();
        by_hand["modelFiles"] = json!([MODEL]);
        let said = if silent { Value::Null } else { json!({"ok": true, "request": fallen.rig.command()}) };
        fallen.rig.clock.pass(10);
        std::thread::scope(|scope| {
            let watch = scope.spawn(|| fallen.watchdog.tick());
            question.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(fallen.rig.start(&by_hand).unwrap()["ok"], true, "a start by hand goes before the watchdog's");
            resume.send(said).unwrap();
            watch.join().unwrap();
        });
        assert_eq!(fallen.note(), None, "silent {silent}: nothing is owed, nothing said of the fall before");
        for _ in 0..4 {
            serve.send(()).unwrap();
        }
        assert_eq!(fallen.rig.settled()["phase"], "running", "silent {silent}: the person's start goes on");
        assert_eq!(fallen.rig.runs(1), 1, "silent {silent}: one process");
        assert!(fallen.cell.port().is_some(), "silent {silent}: and its port is its own");
        fallen.rig.clock.pass(20);
        fallen.watchdog.tick();
        assert_eq!((fallen.note(), fallen.rig.runs(1)), (None, 1), "silent {silent}: nor is one brought later");
    }
}

/// An attempt that came to no process — its file did not come — is one of the watchdog's like any other (the reader's Minor 8 on !1234): the
/// next is owed, by its own number, and after the last of them the cell stays down. Why the attempt failed is said beside what the cell died
/// of, and never in its place (#772).
#[test]
fn an_attempt_that_came_to_no_process_is_one_of_the_attempts() {
    let (request, answer) = channel::<Value>();
    let fallen = Fallen::new("no-process", move |head| {
        if is_question(head) {
            let said = answer.recv_timeout(Duration::from_secs(5)).unwrap();
            return StandIn::answer("200 OK", json!({"ok": true, "request": said}).to_string().as_bytes());
        }
        StandIn::answer("404 Not Found", b"nothing here")
    });
    let mut asked = fallen.rig.command();
    asked["modelFiles"] = json!(["m/gone.gguf"]);
    for next in [json!(3), json!(4), Value::Null] {
        request.send(asked.clone()).unwrap();
        fallen.attempt();
        fallen.watchdog.tick();
        let note = fallen.note().unwrap();
        assert_eq!(fallen.owed(), next, "the next start is owed, or none any more: {note}");
        assert!(note["startFailed"].as_str().unwrap().contains("gone.gguf"), "why this one failed: {note}");
        assert!(note["reason"].as_str().unwrap().contains("CUDA out of memory"), "what it died of: {note}");
        assert_eq!(note["count"], 1, "it fell once: a start of no process is no fall: {note}");
    }
    assert_eq!(fallen.note().unwrap()["gaveUp"], true, "it stays down");
    let view = fallen.rig.cells().view(&fallen.cell);
    let said = view["lastError"].as_str().unwrap();
    assert!(said.contains("CUDA out of memory") && said.contains("gone.gguf"), "both on its card: {said}");
    fallen.rig.clock.pass(60);
    fallen.watchdog.tick();
    assert_eq!(fallen.owed(), Value::Null, "negative: and is not tried again");
}

/// An attempt whose files still come has not ended: it is no attempt that did not take, and no other is owed.
#[test]
fn an_attempt_whose_files_still_come_is_not_over() {
    let (request, answer) = channel::<Value>();
    let (serve, served) = channel::<()>();
    let fallen = Fallen::new("files-still-come", move |head| {
        if is_question(head) {
            let said = answer.recv_timeout(Duration::from_secs(5)).unwrap();
            return StandIn::answer("200 OK", json!({"ok": true, "request": said}).to_string().as_bytes());
        }
        served.recv_timeout(Duration::from_secs(5)).unwrap();
        StandIn::answer("404 Not Found", b"nothing here")
    });
    let mut asked = fallen.rig.command();
    asked["modelFiles"] = json!(["m/gone.gguf"]);
    request.send(asked).unwrap();
    fallen.rig.clock.pass(10);
    for look in 1..=3 {
        fallen.watchdog.tick();
        assert_eq!((fallen.owed(), fallen.note().unwrap()["failedInRow"].clone()), (json!(2), json!(1)), "the look {look}");
    }
    for _ in 0..4 {
        serve.send(()).unwrap();
    }
    fallen.rig.settled();
    fallen.watchdog.tick();
    assert_eq!(
        (fallen.owed(), fallen.note().unwrap()["failedInRow"].clone()),
        (json!(3), json!(2)),
        "negative: it came to nothing"
    );
}

/// An attempt its own machine refuses, for memory it has no more, is one of the attempts too: the next is owed, and the row grows by one.
#[test]
fn an_attempt_its_machine_has_no_memory_for_is_one_of_the_attempts() {
    let (request, answer) = channel::<Value>();
    let fallen = Fallen::new("no-memory", move |head| {
        if is_question(head) {
            let said = answer.recv_timeout(Duration::from_secs(5)).unwrap();
            return StandIn::answer("200 OK", json!({"ok": true, "request": said}).to_string().as_bytes());
        }
        StandIn::answer("404 Not Found", b"nothing here")
    });
    let mut asked = fallen.rig.command();
    asked["ram"] = json!({"reserveMiB": 30720, "who": "llama.cpp", "why": "", "lower": "N_GPU_LAYERS"});
    request.send(asked).unwrap();
    fallen.rig.short_of_memory();
    fallen.attempt();
    let note = fallen.note().unwrap();
    assert_eq!((&note["retryTry"], &note["failedInRow"], &note["count"]), (&json!(3), &json!(2), &json!(1)), "{note}");
    assert!(note["reason"].as_str().unwrap().contains("CUDA out of memory"), "what it died of: {note}");
    let why = note["startFailed"].as_str().unwrap();
    let view = fallen.rig.cells().view(&fallen.cell);
    let said = view["lastError"].as_str().unwrap();
    assert!(said.contains("CUDA out of memory") && said.contains(why), "both on its card while a start is owed: {said}");
    request.send(fallen.rig.command()).unwrap();
    std::fs::remove_file(fallen.rig.path("meminfo")).unwrap();
    fallen.attempt();
    assert_eq!(fallen.note().unwrap().get("startFailed"), None, "negative: the next one made its process");
}

/// Issue #772 (Н006): the process of a fallen cell launched again as it ran is another process, and the record went on naming the one that fell: a
/// scout restarted in that load took the run for one that was up.
#[test]
fn a_run_launched_again_is_the_one_its_record_says() {
    let fallen = Fallen::new("record", |_| StandIn::answer("200 OK", br#"{"ok": false, "error": "no such address here"}"#));
    let record = || fallen.rig.cells().records.get(CELL);
    let fell = record()["pid"].clone();
    fallen.rig.clock.pass(100);
    fallen.attempt();
    let (pid, launched) = fallen.cell.process.own_run().unwrap();
    assert_ne!(fell, json!(pid));
    let said = record();
    assert_eq!((&said["pid"], &said["startedAt"]), (&json!(pid), &json!(launched as i64)), "{said:?}");
    assert_eq!(CellRecords::unanswered(&said, pid), None, "negative: nobody can ask a command of no health address");
}

/// The controller refuses the watchdog's start: the cell says what it died of and why nobody starts it by itself, and not that it fell too often. It is
/// told that the cell fell: at a boot it would not refuse it.
#[test]
fn a_refused_attempt_says_what_the_cell_died_of_and_why_it_stays_down() {
    let words = "GPU 1 of the group g1 is another assembly's now";
    let key = json!({"key": "onDemand.fell.taken", "params": {"group": "g1"}});
    let fallen = Fallen::new("refused-words", move |head| {
        if !(is_question(head) && head.contains("&fell=1 ")) {
            return StandIn::answer("404 Not Found", b"nothing here");
        }
        let said = json!({"ok": false, "refused": true, "error": words, "key": key["key"], "params": key["params"]});
        StandIn::answer("200 OK", said.to_string().as_bytes())
    });
    fallen.attempt();
    let view = Value::Object(fallen.rig.cells().view(&fallen.cell));
    let crash = &view["crash"];
    assert_eq!((&crash["count"], &crash["gaveUp"], &crash["retryTry"]), (&json!(1), &json!(true), &Value::Null), "{crash}");
    assert_eq!(
        crash["refused"],
        json!({"error": words, "key": "onDemand.fell.taken", "params": {"group": "g1"}}),
        "why, by its key too: the page says it in the reader's language"
    );
    assert!(crash["reason"].as_str().unwrap().contains("CUDA out of memory"), "what it died of: {crash}");
    let said = view["lastError"].as_str().unwrap();
    assert!(said.contains("CUDA out of memory") && said.contains(words), "both: {said}");
    assert!(!said.contains("times in"), "negative: it fell once, and no count keeps it down: {said}");
}

/// How many starts in a row did not take is said of its own (`failedInRow`): an on-demand group waits for the start after the first of
/// them and refuses after the second. `count` is of every fall since a start by hand, and the days of good work between two of them are not
/// in it: one that was ready and falls begins its row anew.
#[test]
fn the_note_says_how_many_starts_in_a_row_did_not_take() {
    let fallen = Fallen::new("row", |_| StandIn::answer("200 OK", br#"{"ok": false, "error": "no such address here"}"#));
    let row = || fallen.note().map(|note| (note["count"].clone(), note["failedInRow"].clone())).unwrap();
    assert_eq!(row(), (json!(1), json!(1)), "its first start fell");
    std::fs::remove_file(fallen.rig.file("up")).unwrap();
    fallen.attempt();
    fallen.falls(2);
    assert_eq!(row(), (json!(2), json!(2)), "the second did too");
    std::fs::write(fallen.rig.file("up"), "").unwrap();
    fallen.attempt();
    assert_eq!(row(), (json!(2), json!(2)), "the third loads: nothing is known of it yet");
    let figures = rules::RunReady { at: 1, health_seconds: 1.0, vram_mib: None, ram_mib: None };
    let (pid, _) = fallen.cell.process.own_run().unwrap();
    fallen.cell.facts().ready = Some(crate::cells::ready::ReadyNote { pid, figures });
    Signals::kill(pid).unwrap();
    fallen.falls(3);
    assert_eq!(row(), (json!(3), json!(1)), "it had been ready: its row begins anew, and the falls go on being counted");
}

/// A run whose port was heard owes its cell no start more (#162), and llama.cpp's port is heard while its model still loads. When such a run falls
/// too, the watchdog counts it at its next look, in two seconds. Until then the note is of the fall before: no start is owed, and nobody gave
/// up. The controller reads it so (`ScoutHands::of_run`, issue #755): it took «no start owed» for the end of the tries.
#[test]
fn until_a_fall_is_counted_no_start_is_owed_and_nobody_gave_up() {
    let fallen = Fallen::new("uncounted", |_| StandIn::answer("200 OK", br#"{"ok": false, "error": "no such address here"}"#));
    fallen.attempt();
    let (pid, _) = fallen.cell.process.own_run().unwrap();
    Watchdog::watch(&fallen.cell, Some(&BTreeSet::from([fallen.cell.port().unwrap()])));
    Signals::kill(pid).unwrap();
    for _ in 0..500 {
        if fallen.cell.process.running_pid().is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let view = fallen.rig.cells().view(&fallen.cell);
    assert_eq!((&view["running"], &view["crashed"], &view["phase"]), (&json!(false), &json!(true), &json!("error")), "{view:?}");
    let said = |key: &str| view["crash"].get(key).cloned();
    assert_eq!((said("failedInRow"), said("retryTry"), said("gaveUp")), (Some(json!(1)), None, None), "{view:?}");
    fallen.falls(2);
    assert_eq!((fallen.owed(), fallen.note().unwrap()["failedInRow"].clone()), (json!(3), json!(2)), "counted");
}

/// Issue #787: llama.cpp opens its port before it reads its model. A load that fell more than three minutes after that began the count of its starts anew
/// each time, and its machine loaded it again for ever. For as long as a start may take: the server was asked, and never said it was ready.
#[test]
fn a_load_that_opened_its_port_and_fell_is_a_start_that_did_not_take() {
    for stood in [240, 2_700] {
        let fallen = Fallen::that_says(&format!("opens-and-falls-{stood}"), &json!("/health"), no_word);
        assert_eq!(fallen.stands(stood, false), (json!(3), json!(2)), "{stood} s");
        assert_eq!(fallen.stands(stood, false), (json!(4), json!(3)), "{stood} s");
        assert_eq!(fallen.stands(stood, false), (Value::Null, json!(4)), "{stood} s: the fourth in a row, and no other is owed");
        let note = fallen.note().unwrap();
        assert_eq!((&note["gaveUp"], &note["neverReady"], &note["count"]), (&json!(true), &json!(true), &json!(4)), "{note}");
        assert!(fallen.card().starts_with("never ready in 4 starts — not restarting it: "), "{}", fallen.card());
        fallen.rig.clock.pass(3_600);
        fallen.watchdog.tick();
        assert_eq!(fallen.owed(), Value::Null, "{stood} s: nor later");
    }
}

/// A model that said it was ready and fell comes back as ever, after hours of work or sooner, whatever its falls before, and its next falls are counted anew.
/// Its card counts the starts that did not take, and not the runs that worked.
#[test]
fn a_run_that_was_ready_ends_the_row_of_falls() {
    let fallen = Fallen::that_says("was-ready", &json!("/health"), no_word);
    assert_eq!(fallen.stands(700, false), (json!(3), json!(2)));
    assert_eq!(fallen.stands(700, false), (json!(4), json!(3)));
    assert_eq!(fallen.stands(700, true), (json!(5), json!(1)), "it had said it was ready, and stood no longer than those");
    assert_eq!(fallen.stands(7_200, true), (json!(6), json!(1)), "and it had worked for hours");
    let after = [(); 4].map(|()| fallen.stands(700, false));
    assert_eq!(after.map(|(owed, _)| owed), [json!(7), json!(8), json!(9), Value::Null]);
    assert!(fallen.card().starts_with("never ready in 4 starts — "), "{}", fallen.card());
}

/// A run that never said it was ready had come up all the same if it stood long enough. Where nobody can ask — a command whose start named no address of its
/// health —, for longer than the falls are counted in. Where its server was asked, for longer than a start may take: it works, and its health is not where its
/// start said.
#[test]
fn a_run_that_never_answered_had_come_up_if_it_stood_long_enough() {
    for (name, health, enough) in [("nobody-asks", Value::Null, 600), ("never-answers", json!("/health"), 2_700)] {
        let fallen = Fallen::that_says(name, &health, no_word);
        for (stood, row) in [(enough, 2), (enough + 1, 1), (240, 2), (enough - 1, 3), (90_000, 1)] {
            let (owed, said) = fallen.stands(stood, false);
            assert_eq!((said, owed.is_null()), (json!(row), false), "{name}: it stood for {stood} s");
        }
        let last = [(); 4].map(|()| fallen.stands(enough, false).0);
        assert_eq!(
            last.map(|owed| owed.is_null()),
            [false, false, false, true],
            "{name}, negative: four that did not are the last"
        );
    }
}

/// A run taken over from the scout before is judged by its record: one that says no load had answered that scout, and one that loads yet had not.
#[test]
fn a_run_taken_over_had_come_up_where_its_record_says_no_load() {
    const GONE: i64 = 2_000_000_000;
    let loads = json!({"pid": GONE, "at": 100.0});
    let rows = [
        ("up", json!({"healthPath": "/health", "startedAt": 990}), 1),
        ("loads", json!({"healthPath": "/health", "startedAt": 100, "unanswered": loads}), 2),
        ("nobody asks, and it stood long", json!({"healthPath": "/health", "healthUnsaid": true, "startedAt": 399}), 1),
        ("nobody asks, and it did not", json!({"healthPath": "/health", "healthUnsaid": true, "startedAt": 400}), 2),
    ];
    for (at, (name, mut record, row)) in rows.into_iter().enumerate() {
        // The clock of the rig stands at 1000.
        let rig = TurnRig::new(&format!("taken-over-{at}"));
        Coerce::put(&mut record, "pid", json!(GONE));
        Coerce::put(&mut record, "port", json!(8050));
        rig.rig.state.change(|doc| doc.insert("cells".to_string(), json!({CELL: record})));
        let cells = rig.cells();
        cells.take_over(CELL, GONE, &cells.records.get(CELL));
        let cell = cells.table.at(CELL);
        cell.facts().crash = Some(CrashNote { count: 1, failed_in_row: 1, unready: 1, ..CrashNote::default() });
        watchdog_of(&rig.rig).tick();
        let note = cell.facts().crash.as_ref().and_then(CrashNote::public).unwrap();
        assert_eq!((&note["count"], &note["failedInRow"]), (&json!(2), &json!(row)), "{name}: {note}");
    }
}
