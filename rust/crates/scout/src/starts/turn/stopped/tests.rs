//! A cell stopped while its files come (issue #763), whole: a start of llama.cpp and a start by a line of one's own end alike, and leave nothing.

use super::{CELL, Kind, MODEL, PORT};
use crate::cells::Cells;
use crate::cells::table::Cell;
use crate::commands::{Commands, NoAnswer, Ran};
use crate::process::HostProcesses;
use crate::tests::{HandClock, HeldController, NoTools, Soon, TestCells, TestFolder};
use os::clock::Clock;
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

/// Another model of the same cell.
const OTHER: &str = "m/b/Q4/other.gguf";

/// A machine whose cell's one file stands half way, until a test lets it come.
struct StopRig {
    folder: TestFolder,
    controller: HeldController,
    rig: TestCells,
    clock: Arc<HandClock>,
}

/// No tool answers, and the one that lists the listening ports stands from the test's word to its next one. A stop asks it once it has found
/// no process of its cell, and lets the cell leave the table after it.
#[derive(Default)]
struct SlowTool {
    asked: Mutex<Asked>,
    moved: Condvar,
}

#[derive(Default, PartialEq)]
enum Asked {
    #[default]
    Answers,
    Stands,
    Waited,
}

impl SlowTool {
    fn is(&self, now: Asked) {
        *self.asked.lock().unwrap() = now;
        self.moved.notify_all();
    }

    fn is_waited_for(&self) {
        let waited =
            self.moved.wait_timeout_while(self.asked.lock().unwrap(), Duration::from_secs(60), |now| *now != Asked::Waited);
        assert!(!waited.unwrap().1.timed_out(), "nobody asked which ports are listened on");
    }
}

impl Commands for SlowTool {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        let mut now = self.asked.lock().unwrap();
        if argv.first() == Some(&"ss") && *now == Asked::Stands {
            *now = Asked::Waited;
            self.moved.notify_all();
            drop(self.moved.wait_while(now, |now| *now == Asked::Waited).unwrap());
        }
        Err(NoAnswer::NotFound)
    }
}

/// The cell's port is listened on by the process with this number, once there is one. It is no server of the scout's.
#[derive(Default)]
struct Taken(AtomicU32);

impl Commands for Taken {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        let said = match (argv.first(), self.0.load(Ordering::SeqCst)) {
            (_, 0) => return Err(NoAnswer::NotFound),
            (Some(&"ss"), pid) => format!("LISTEN 0 128 127.0.0.1:{PORT} *:* users:((\"other\",pid={pid},fd=3))\n"),
            (Some(&"ps"), pid) if argv.get(2) == Some(&pid.to_string().as_str()) => "other-server --listen\n".to_string(),
            _ => return Err(NoAnswer::NotFound),
        };
        Ok(Ran { code: Some(0), stdout: said, stderr: String::new() })
    }
}

impl StopRig {
    fn new(name: &str, kind: Kind) -> Self {
        Self::with_tools(name, kind, Arc::new(NoTools))
    }

    fn with_tools(name: &str, kind: Kind, tools: Arc<dyn Commands>) -> Self {
        let folder = TestFolder::new(&format!("stopped-{name}-{kind:?}"));
        let controller = HeldController::of(&[(MODEL, &[b'x'; 5000]), (OTHER, &[b'y'; 5000])]);
        controller.holds(MODEL, 1000);
        controller.holds(OTHER, 1000);
        let clock = HandClock::at(1000);
        let clocks: Arc<dyn Clock> = clock.clone();
        let rig = TestCells::with(&folder, controller.address(), tools, clocks);
        let server = folder.path.join("bin").join("llama-server");
        std::fs::create_dir_all(server.parent().unwrap()).unwrap();
        std::fs::write(&server, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&server, std::fs::Permissions::from_mode(0o755)).unwrap();
        Self { folder, controller, rig, clock }
    }

    fn cells(&self) -> &Arc<Cells> {
        &self.rig.cells
    }

    fn temporary(&self, model: &str) -> PathBuf {
        self.folder.path.join("cache").join(model).with_extension("tmp")
    }

    /// The cell's start with `model`, `keeps` its files after it or not, taken and its file half way.
    fn starts(&self, kind: Kind, model: &str, keeps: bool) {
        let mut asked = json!({"cellId": CELL, "ports": {"base": PORT, "upper": PORT}, "cacheModels": keeps, "config": {"MODEL_FILE": model}});
        let own = match kind {
            Kind::Own => {
                json!({"cellKind": "command", "command": "exec sleep 30", "shellLine": "exec sleep 30", "modelFiles": [model]})
            }
            Kind::Llama => json!({"modelPath": model, "args": ["--model", "{{MODEL_PATH}}"]}),
        };
        asked.as_object_mut().unwrap().extend(own.as_object().unwrap().clone());
        let taken = Cells::start(self.cells(), asked.as_object().unwrap().clone()).unwrap();
        assert_eq!(taken["ok"], true, "{kind:?}: {taken}");
        Soon::until("the file half way", || std::fs::metadata(self.temporary(model)).is_ok_and(|meta| meta.len() == 1000));
        Soon::until("the copy on the cell's card", || self.phase() == Some(json!("downloading")));
    }

    /// The cell as its start holds it.
    fn start_under_way(&self) -> Weak<Cell> {
        Arc::downgrade(&self.cells().table.find(CELL).unwrap())
    }

    /// Whether that start comes to its end, as the seconds pass: it lets go of its cell last.
    fn ends(&self, start: &Weak<Cell>) -> bool {
        Soon::comes(|| {
            self.clock.pass(1);
            start.strong_count() == 0
        })
    }

    /// What the cell says of its start, while there is a cell.
    fn phase(&self) -> Option<Value> {
        self.cells().table.find(CELL).and_then(|cell| cell.facts().startup.get("phase").cloned())
    }
}

impl Drop for StopRig {
    /// Its runs end with the test.
    fn drop(&mut self) {
        self.controller.lets_all_go();
        self.cells().stop(None);
    }
}

#[test]
fn a_cell_stopped_while_its_files_come_leaves_nothing_however_it_starts() {
    for kind in [Kind::Own, Kind::Llama] {
        let rig = StopRig::new("for-good", kind);
        rig.starts(kind, MODEL, true);
        let start = rig.start_under_way();
        assert_eq!(rig.cells().stop(Some(CELL))["ok"], true, "{kind:?}");
        assert!(rig.ends(&start), "{kind:?}: the stopped start goes on");
        assert!(
            !rig.folder.path.join("cache").join("m").exists(),
            "{kind:?}: its unfinished file stays, or the folders made for it do"
        );
        assert_eq!(rig.controller.sent(), [MODEL], "{kind:?}: nothing is asked for again");
        assert_eq!(
            (rig.phase(), rig.cells().table.ports().len()),
            (None, 0),
            "{kind:?}: no cell comes back, and no port is held"
        );
        assert!(rig.cells().records.get(CELL).is_empty(), "{kind:?}: and no run is on the record");
    }
}

/// The port is leased as the files begin to come, and for minutes nothing of the cell listens there. Another program that took it meanwhile is none of the cell's: the stop ends the start and leaves
/// that program alone. It was refused, and the copying went on with nobody to end it.
#[test]
fn a_stop_ends_a_start_whose_port_another_program_took() {
    for kind in [Kind::Own, Kind::Llama] {
        let mut other = std::process::Command::new("sleep").arg("60").spawn().unwrap();
        let port = Arc::new(Taken::default());
        let rig = StopRig::with_tools("port-taken", kind, port.clone());
        rig.starts(kind, MODEL, true);
        let start = rig.start_under_way();
        let mut marked = std::process::Command::new("sleep").arg("60").spawn().unwrap();
        let process = rig.folder.path.join("proc").join(marked.id().to_string());
        std::fs::create_dir_all(&process).unwrap();
        std::fs::write(process.join("environ"), format!("{}={CELL}\0", HostProcesses::CELL_ENV)).unwrap();
        port.0.store(other.id(), Ordering::SeqCst);
        let stopped = rig.cells().stop(Some(CELL));
        let ends = rig.ends(&start);
        std::fs::remove_dir_all(&process).unwrap();
        let lives = other.try_wait().unwrap().is_none();
        other.kill().unwrap();
        other.wait().unwrap();
        let stopped_marked = Soon::comes(|| marked.try_wait().unwrap().is_some());
        if !stopped_marked {
            marked.kill().unwrap();
            marked.wait().unwrap();
        }
        assert!(stopped_marked, "{kind:?}: the cell's marked process survived the stop");
        assert_eq!((&stopped["ok"], &stopped["detail"]), (&json!(true), &json!("not running")), "{kind:?}: {stopped}");
        assert!(ends && lives, "{kind:?}: the start ends: {ends}, the other program runs on: {lives}");
        assert_eq!((rig.phase(), rig.cells().table.ports().len()), (None, 0), "{kind:?}: no cell, and no port of it");
    }
}

/// With no start under way the port of the cell is its run's, one this scout lost track of: the stop cannot tell that whoever listens there is not it, and refuses.
#[test]
fn a_stop_of_no_start_does_not_say_stopped_while_its_port_is_listened_on() {
    let other = std::process::id();
    let port = Arc::new(Taken::default());
    let rig = StopRig::with_tools("port-of-lost", Kind::Own, port.clone());
    rig.starts(Kind::Own, MODEL, true);
    let start = rig.start_under_way();
    rig.cells().table.say(CELL, &json!({"phase": "error", "error": "it broke off"}));
    port.0.store(other, Ordering::SeqCst);
    let refused = rig.cells().stop(Some(CELL));
    port.0.store(0, Ordering::SeqCst);
    assert_eq!((&refused["ok"], &refused["listenerPid"]), (&json!(false), &json!(other)), "{refused}");
    rig.cells().stop(Some(CELL));
    assert!(rig.ends(&start));
}

#[test]
fn a_cell_saved_and_started_again_while_its_files_come_goes_on_with_them() {
    for (kind, keeps) in [(Kind::Own, true), (Kind::Own, false), (Kind::Llama, true), (Kind::Llama, false)] {
        let rig = StopRig::new("and-again", kind);
        rig.starts(kind, MODEL, keeps);
        rig.cells().stop(Some(CELL));
        rig.starts(kind, MODEL, keeps);
        rig.clock.pass(60);
        rig.controller.lets_all_go();
        assert!(
            Soon::comes(|| rig.phase() == Some(json!("running"))),
            "{kind:?}, {keeps}: {:?}",
            rig.cells().table.startup(CELL)
        );
        assert_eq!(rig.controller.sent(), [MODEL], "{kind:?}, keeps its files: {keeps} — one copy, not two");
    }
}

/// The first model is nobody's now, though a cell of the same name starts; and the first start's end is no word of the second.
#[test]
fn a_cell_started_again_with_another_model_leaves_the_first() {
    for kind in [Kind::Own, Kind::Llama] {
        let rig = StopRig::new("another", kind);
        rig.starts(kind, MODEL, true);
        let first = rig.start_under_way();
        rig.cells().stop(Some(CELL));
        rig.starts(kind, OTHER, true);
        assert!(rig.ends(&first) && !rig.temporary(MODEL).exists(), "{kind:?}: the first start goes on");
        let card = rig.cells().table.startup(CELL);
        assert_eq!((&card["phase"], &card["error"]), (&json!("downloading"), &json!("")), "{kind:?}");
        rig.controller.lets_all_go();
        assert!(Soon::comes(|| rig.phase() == Some(json!("running"))), "{kind:?}: {:?}", rig.cells().table.startup(CELL));
        assert_eq!(rig.controller.sent(), [MODEL, OTHER], "{kind:?}");
    }
}

/// The stop came between the last byte and the next step.
#[test]
fn files_that_came_whole_for_a_stopped_start_begin_nothing() {
    let rig = StopRig::new("came", Kind::Own);
    let cell = rig.cells().table.at(CELL);
    assert_eq!(rig.cells().goes_on(&cell, Ok(7)), Some(7));
    rig.cells().table.drop_cell(CELL);
    assert_eq!(rig.cells().goes_on(&cell, Ok(7)), None);
}

/// The stop found no process a moment before the start made one, and only then took the cell out of the table: the engine ran on in nobody's
/// name, and the page said «stopped» (issue #763). Here the cell leaves the table once the process is there, and not before.
#[test]
fn a_process_made_while_a_stop_looked_for_one_is_stopped_too() {
    for (kind, keeps) in [(Kind::Own, true), (Kind::Own, false), (Kind::Llama, true), (Kind::Llama, false)] {
        let tool = Arc::new(SlowTool::default());
        let rig = StopRig::with_tools("late", kind, tool.clone());
        rig.starts(kind, MODEL, keeps);
        let cell = rig.cells().table.find(CELL).unwrap();
        tool.is(Asked::Stands);
        let (stopped, pid) = std::thread::scope(|scope| {
            let stop = scope.spawn(|| rig.cells().stop(Some(CELL)));
            tool.is_waited_for();
            // The stop took its turn and paused while checking the port. Hold its last step until the process exists.
            let turn = cell.one_start();
            tool.is(Asked::Answers);
            rig.controller.lets_all_go();
            let begun = Soon::comes(|| !rig.cells().records.get(CELL).is_empty());
            let pid = cell.process.running_pid();
            drop(turn);
            assert!(begun, "{kind:?}: its start wrote no run down");
            (stop.join().unwrap(), pid.unwrap())
        });
        assert!(!HostProcesses::alive(pid), "{kind:?}: the engine runs on: {stopped}");
        assert_eq!(stopped["ok"], true, "{kind:?}: {stopped}");
        assert_ne!(stopped["detail"], "not running", "{kind:?}: it ran, and the stop says so");
        assert_eq!((rig.phase(), rig.cells().table.ports().len()), (None, 0), "{kind:?}: the cell is gone, and its port is free");
        assert!(rig.cells().records.get(CELL).is_empty(), "{kind:?}: no run is on the record");
        // The stop is answered before the library is asked whether it can bring the file again.
        let file = rig.folder.path.join("cache").join(MODEL);
        assert!(
            if keeps { file.exists() } else { Soon::comes(|| !file.exists()) },
            "{kind:?}: its file goes as after any stop of a run"
        );
    }
}

/// A server that handed its work to a child of another session leaves the child holding the card: whoever carries the cell's mark goes too.
#[test]
fn what_a_run_left_behind_goes_with_its_stop() {
    let rig = StopRig::new("left", Kind::Own);
    rig.starts(Kind::Own, MODEL, true);
    rig.controller.lets_all_go();
    assert!(Soon::comes(|| rig.phase() == Some(json!("running"))), "{:?}", rig.cells().table.startup(CELL));
    let mut child = std::process::Command::new("sleep").arg("60").spawn().unwrap();
    let facts = rig.folder.path.join("proc").join(child.id().to_string());
    std::fs::create_dir_all(&facts).unwrap();
    std::fs::write(facts.join("environ"), format!("CARAVAN_SCOUT_CELL={CELL}")).unwrap();
    let stopped = rig.cells().stop(Some(CELL));
    let gone = Soon::comes(|| child.try_wait().unwrap().is_some());
    drop(child.kill());
    child.wait().unwrap();
    assert!(gone, "the child runs on: {stopped}");
}
