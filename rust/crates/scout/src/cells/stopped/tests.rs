//! What a machine says of its stops (issue #755), on the machine of the starts' tests (`TurnRig`).

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::StoppedCells;
use crate::cells::table::Cell;
use crate::starts::turn::tests::{CELL, TurnRig};
use crate::state::ScoutState;
use crate::tests::{Soon, TestFolder};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

/// No cell.
const NONE: [&str; 0] = [];

/// A stop is said from the moment it is answered until the next start of the cell is taken, a restart of the scout between them too: it is what
/// tells a cell somebody stopped from one whose start was lost with its scout.
#[test]
fn a_stop_is_said_until_the_next_start_is_taken() {
    let rig = TurnRig::new("stop-said");
    let asked = rig.command();
    let said = || rig.cells().stopped.names();
    assert_eq!(rig.start(&asked).unwrap()["ok"], true);
    assert_eq!(rig.settled()["phase"], "running");
    assert_eq!(said(), NONE, "negative: a cell that runs is not stopped");
    rig.cells().stop(Some(CELL));
    assert_eq!(said(), [CELL]);
    let again = StoppedCells::new(Arc::new(ScoutState::load(&rig.path("state.json"), 0)));
    assert_eq!(again.names(), [CELL], "a scout that starts again says it too");
    rig.short_of_memory();
    let mut refused = asked.clone();
    refused["ram"] = json!({"reserveMiB": 30720, "who": "llama.cpp", "why": "", "lower": "N_GPU_LAYERS"});
    assert_eq!(rig.start(&refused).unwrap()["ok"], false);
    assert_eq!(said(), [CELL], "a start refused leaves it stopped");
    assert_eq!(rig.start(&asked).unwrap()["ok"], true);
    assert_eq!(said(), NONE, "one taken does not, from its answer on");
}

/// A stop while its files come finds no process to stop, and is a stop all the same: the start gives up, and the cell is said stopped.
#[test]
fn a_stop_while_its_files_come_is_a_stop() {
    let (serve, served) = channel::<()>();
    let rig = TurnRig::with_controller("stop-files", move |head| {
        served.recv_timeout(Duration::from_secs(5)).unwrap();
        TurnRig::model(head)
    });
    assert_eq!(rig.start(&rig.llama()).unwrap()["ok"], true);
    let cell = rig.cells().table.at(CELL);
    assert_eq!(rig.cells().stop(Some(CELL))["detail"], "not running");
    assert_eq!(rig.cells().stopped.names(), [CELL]);
    for _ in 0..4 {
        serve.send(()).unwrap();
    }
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(cell.process.running_pid(), None, "nothing came up of the start");
    assert_eq!(rig.cells().stopped.names(), [CELL]);
}

/// A stop and a start in one second leave one answer: the start in its turn goes first and the stop ends it. One that waits its turn behind the
/// stop is refused: its cell is gone.
#[test]
fn a_stop_beside_a_start_ends_it() {
    let rig = TurnRig::new("stop-beside");
    let cell = rig.cells().table.at(CELL);
    std::thread::scope(|scope| {
        let turn = rig.cells().turn(&cell).unwrap();
        let stopping = scope.spawn(|| rig.cells().stop(Some(CELL)));
        std::thread::sleep(Duration::from_millis(200));
        assert!(rig.cells().table.holds(CELL, &cell), "the start in its turn goes first");
        turn.begins("m");
        stopping.join().unwrap();
    });
    assert!(!rig.cells().table.holds(CELL, &cell));
    assert_eq!(rig.cells().stopped.names(), [CELL], "the stop is the last word");
    let late = rig.cells().turn(&cell).err().unwrap();
    assert_eq!((&late["ok"], late.get("underWay")), (&json!(false), None), "{late}");
    assert!(late["error"].as_str().unwrap().contains("was stopped before"), "{late}");
}

/// A stop of all names each. The latest are kept, by the order of their stops: a deleted cell never starts again to be let go of.
#[test]
fn the_latest_stops_are_kept() {
    let rig = TurnRig::new("stop-all");
    let ids = ["c1", "c2", "c3"];
    for id in ids {
        rig.cells().table.at(id);
    }
    rig.cells().stop(None);
    assert_eq!(rig.cells().stopped.names(), ids);
    rig.cells().stop(Some("c1"));
    assert_eq!(rig.cells().stopped.names(), ["c2", "c3", "c1"], "one stopped twice is named once, by its last stop");

    let folder = TestFolder::new("stop-many");
    let stopped = StoppedCells::new(Arc::new(ScoutState::load(&folder.path.join("state.json"), 0)));
    let names: Vec<String> = (0..=StoppedCells::KEPT).map(|at| format!("c{at}")).collect();
    for name in &names {
        stopped.add(name);
    }
    assert_eq!(stopped.names(), names[1..], "the oldest goes");
}

/// A run stopped as it loads loads until its process is gone, and one that had answered its health does not. The stop takes up to ten seconds, and a run said
/// neither to load nor to be ready reads as one that was up before this scout came: a request would go to it.
#[test]
fn a_run_stopped_as_it_loads_is_said_to_load_until_it_is_gone() {
    for answered in [false, true] {
        let rig = TurnRig::new(&format!("stopped-as-it-loads-{answered}"));
        let mut slow = rig.command();
        slow["shellLine"] = json!(rig.slow_to_leave());
        slow["healthPath"] = json!("/health");
        assert_eq!(rig.start(&slow).unwrap()["ok"], true);
        assert_eq!(rig.settled()["phase"], "running");
        rig.comes("hears");
        let cell = rig.cells().table.at(CELL);
        let (pid, _) = cell.process.own_run().unwrap();
        if answered {
            let figures = rules::RunReady { at: 1, health_seconds: 1.0, vram_mib: None, ram_mib: None };
            cell.facts().ready = Some(crate::cells::ready::ReadyNote { pid, figures });
        }
        let up = (json!(true), (!answered).then(|| json!(true)), answered);
        assert_eq!(said(&rig, &cell), up, "answered: {answered}");
        std::thread::scope(|scope| {
            let stopping = scope.spawn(|| rig.cells().stop(Some(CELL)));
            rig.comes("heard");
            let taken_down = said(&rig, &cell);
            rig.let_go();
            assert_eq!(taken_down, up, "answered: {answered}: a stop takes it down");
            assert_eq!(stopping.join().unwrap()["ok"], true);
        });
        assert_eq!(said(&rig, &cell), (json!(false), None, false), "answered: {answered}: it is gone");
    }
}

/// One held again after a restart of the scout may have answered for days: it is said to load neither before its stop nor in it. One taken over while it
/// loads (#772) is said to load in both.
#[test]
fn a_run_held_again_is_said_to_load_as_it_is_stopped_only_if_it_does() {
    for launched in [None, Some(900.0)] {
        let rig = TurnRig::new(&format!("stopped-held-again-{}", launched.is_some()));
        let mut run = std::process::Command::new("sh").arg("-c").arg(rig.slow_to_leave()).spawn().unwrap();
        let cell = rig.cells().table.at(CELL);
        cell.process.adopt(i64::from(run.id()), serde_json::Map::new(), None, 900, None, launched);
        rig.comes("hears");
        let up = (json!(true), launched.map(|_| json!(true)), false);
        let before = said(&rig, &cell);
        std::thread::scope(|scope| {
            let stopping = scope.spawn(|| rig.cells().stop(Some(CELL)));
            rig.comes("heard");
            let taken_down = said(&rig, &cell);
            rig.let_go();
            // Its parent is this test: until it is waited for, the stop sees a process still.
            run.wait().unwrap();
            assert_eq!((before, taken_down), (up.clone(), up), "launched: {launched:?}");
            assert_eq!(stopping.join().unwrap()["ok"], true);
        });
        assert_eq!(said(&rig, &cell), (json!(false), None, false), "launched: {launched:?}: it is gone");
    }
}

/// What the machine says of the run of `cell`: whether it runs, whether it loads, and whether it says when it got ready.
fn said(rig: &TurnRig, cell: &Arc<Cell>) -> (Value, Option<Value>, bool) {
    let view = rig.cells().view(cell);
    (view["running"].clone(), view.get("loading").cloned(), view.contains_key("ready"))
}

/// Two stops of a cell, and a start between the end of the first and the end of the second: the start is another cell, and the late stop neither lets go of it
/// nor says it is stopped.
#[test]
fn a_stop_that_ends_late_leaves_the_start_after_it_alone() {
    let rig = TurnRig::new("late-stop");
    let mut slow = rig.command();
    slow["shellLine"] = json!(rig.slow_to_leave());
    assert_eq!(rig.start(&slow).unwrap()["ok"], true);
    assert_eq!(rig.settled()["phase"], "running");
    rig.comes("hears");
    let old = rig.cells().table.at(CELL);
    std::thread::scope(|scope| {
        let late = scope.spawn(|| rig.cells().stop(Some(CELL)));
        // Stop needs the turn to announce itself. Delay only its last step, after the process heard the signal.
        rig.comes("heard");
        let turn = old.one_start();
        rig.let_go();
        Soon::until("the old run ended", || rig.settled()["phase"] == "idle");
        rig.cells().table.drop_cell(CELL);
        assert_eq!(rig.start(&rig.command()).unwrap()["ok"], true);
        drop(turn);
        assert_eq!(late.join().unwrap()["ok"], true);
    });
    assert_eq!(rig.settled()["phase"], "running", "the start goes on");
    assert!(!rig.cells().table.holds(CELL, &old) && rig.cells().table.at(CELL).process.running_pid().is_some());
    assert_eq!(rig.cells().stopped.names(), NONE, "and is not said stopped");
}
