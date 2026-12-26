//! One start of a cell at a time (issue #755), on a machine of the test's own: a controller that serves one model file, a `llama-server` that is
//! a script, and a tool that lists the listening ports — asked by a start after it found the cell free and before it says it is under way.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use crate::cells::Cells;
use crate::cells::logs::CellLogs;
use crate::commands::{Commands, NoAnswer, Ran};
use crate::errors::AppError;
use crate::starts::StartRequest;
use crate::tests::{HandClock, Soon, StandIn, TestCells, TestFolder};
use os::clock::Clock;
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[path = "stopped/tests.rs"]
mod stopped;

/// The cell the tests start, and the one port its range offers.
pub(crate) const CELL: &str = "c22107";
const PORT: i64 = 22107;
/// The one model file the controller serves.
pub(crate) const MODEL: &str = "m/a/Q4/model.gguf";

/// No tool answers. The first start to list the ports waits there for a second one, a moment at most.
#[derive(Default)]
struct Gate {
    came: Mutex<usize>,
    more: Condvar,
}

impl Commands for Gate {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        if argv.first() == Some(&"ss") {
            let mut came = self.came.lock().unwrap();
            *came += 1;
            self.more.notify_all();
            if *came == 1 {
                drop(self.more.wait_timeout_while(came, Duration::from_millis(300), |came| *came < 2).unwrap());
            }
        }
        Err(NoAnswer::NotFound)
    }
}

/// How the cell is started: by its own command, or as llama.cpp's.
#[derive(Debug, Clone, Copy)]
enum Kind {
    Own,
    Llama,
}

/// The machine.
pub(crate) struct TurnRig {
    folder: TestFolder,
    _controller: StandIn,
    pub(crate) rig: TestCells,
    pub(crate) clock: Arc<HandClock>,
}

impl TurnRig {
    /// Its controller serves the model file and nothing else.
    pub(crate) fn new(name: &str) -> Self {
        Self::with_controller(name, Self::model)
    }

    /// The answer to a request of the model file; nothing here otherwise.
    pub(crate) fn model(head: &str) -> Vec<u8> {
        let target = head.split_whitespace().nth(1).unwrap_or_default();
        match target.split_once("path=") {
            Some((_, asked)) if asked == MODEL => StandIn::answer("200 OK", b"GGUF model"),
            _ => StandIn::answer("404 Not Found", b"nothing here"),
        }
    }

    pub(crate) fn with_controller(name: &str, answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        Self::with_tools(name, answer, Arc::new(Gate::default()))
    }

    /// The same with these tools of the machine.
    fn with_tools(name: &str, answer: impl Fn(&str) -> Vec<u8> + Send + 'static, tools: Arc<dyn Commands>) -> Self {
        let folder = TestFolder::new(&format!("turn-{name}"));
        let controller = StandIn::serving(answer);
        let clock = HandClock::at(1000);
        let clocks: Arc<dyn Clock> = clock.clone();
        let rig = TestCells::with(&folder, controller.address(), tools, clocks);
        let made = Self { folder, _controller: controller, rig, clock };
        let server = made.folder.path.join("bin").join("llama-server");
        std::fs::create_dir_all(server.parent().unwrap()).unwrap();
        std::fs::write(&server, format!("#!/bin/sh\n{}\n", made.line())).unwrap();
        std::fs::set_permissions(&server, std::fs::Permissions::from_mode(0o755)).unwrap();
        made
    }

    pub(crate) fn cells(&self) -> &Arc<Cells> {
        &self.rig.cells
    }

    pub(crate) fn path(&self, name: &str) -> std::path::PathBuf {
        self.folder.path.join(name)
    }

    pub(crate) fn file(&self, name: &str) -> String {
        self.path(name).display().to_string()
    }

    /// 20 GiB of the machine's memory are free from now on.
    pub(crate) fn short_of_memory(&self) {
        std::fs::write(self.path("meminfo"), "MemTotal: 62914560 kB\nMemAvailable: 20971520 kB\n").unwrap();
    }

    /// What a run of the cell does: it says it was made, and stays.
    pub(crate) fn line(&self) -> String {
        format!("echo run >> '{}'; exec sleep 30", self.file("runs"))
    }

    /// What a run does that says when it can hear a stop (`hears`) and when it heard one (`heard`), and leaves once it is let go (`leaves`): what is
    /// said of a run being stopped is asked then, however slow the machine.
    pub(crate) fn slow_to_leave(&self) -> String {
        let [hears, heard, leaves] = ["hears", "heard", "leaves"].map(|name| self.file(name));
        format!(
            "trap 'touch \"{heard}\"; until [ -e \"{leaves}\" ]; do sleep 0.05; done; exit 0' TERM; touch \"{hears}\"; while :; do sleep 0.05; done"
        )
    }

    /// The file `name` of such a run is there.
    pub(crate) fn comes(&self, name: &str) {
        for _ in 0..1000 {
            if self.path(name).exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("no {name} in 20 s");
    }

    /// Such a run leaves now.
    pub(crate) fn let_go(&self) {
        std::fs::write(self.path("leaves"), "").unwrap();
    }

    /// The process the cell's record names: a start writes it a moment after it says «running».
    fn recorded(&self) -> Option<i64> {
        for _ in 0..500 {
            if let Some(pid) = self.cells().records.get(CELL).get("pid").and_then(Value::as_i64) {
                return Some(pid);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }

    /// How many processes were made for the cell: the word of the last of the `awaited` is waited for, however slow the machine, and a moment more for
    /// that of one too many.
    pub(crate) fn runs(&self, awaited: usize) -> usize {
        let said = || std::fs::read_to_string(self.path("runs")).unwrap_or_default().lines().count();
        for _ in 0..1000 {
            if said() >= awaited {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(100));
        said()
    }

    fn asks(&self, kind: Kind) -> Value {
        let ports = json!({"base": PORT, "upper": PORT});
        match kind {
            Kind::Own => json!({"cellId": CELL, "ports": ports, "cellKind": "command", "command": "exec sleep 30",
                "shellLine": self.line(), "modelFiles": [], "config": {"MODEL_NAME": "voice"}, "cacheModels": false}),
            Kind::Llama => json!({"cellId": CELL, "ports": ports, "modelPath": MODEL, "args": ["--model", "{{MODEL_PATH}}"],
                "config": {"MODEL_FILE": MODEL}, "cacheModels": false}),
        }
    }

    /// An own command's request, for the tests beside.
    pub(crate) fn command(&self) -> Value {
        self.asks(Kind::Own)
    }

    /// A llama cell's: its model comes from the controller.
    pub(crate) fn llama(&self) -> Value {
        self.asks(Kind::Llama)
    }

    pub(crate) fn start(&self, asked: &Value) -> Result<Value, AppError> {
        Cells::start(self.cells(), asked.as_object().unwrap().clone())
    }

    /// What the cell says of its start once nothing of it is on its way.
    pub(crate) fn settled(&self) -> Value {
        for _ in 0..1000 {
            let said = Value::Object(self.cells().table.startup(CELL));
            if !matches!(said["phase"].as_str(), Some("resolving" | "downloading" | "loading")) {
                return said;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the start did not end in 10 s: {:?}", self.cells().table.startup(CELL));
    }
}

impl Drop for TurnRig {
    /// Its runs end with the test.
    fn drop(&mut self) {
        self.cells().stop(None);
    }
}

/// A group and a person ask for the same cell in one second: one run is made, its port, its record and its phase are its own, and the other
/// start hears that it is under way.
#[test]
fn two_starts_in_one_second_make_one_run() {
    for kind in [Kind::Own, Kind::Llama] {
        let rig = TurnRig::new(&format!("two-{kind:?}"));
        let asked = rig.asks(kind);
        let answers = std::thread::scope(|scope| {
            let both = [(); 2].map(|()| scope.spawn(|| rig.start(&asked).unwrap()));
            both.map(|one| one.join().unwrap())
        });
        let (taken, refused): (Vec<&Value>, Vec<&Value>) = answers.iter().partition(|said| said["ok"] == true);
        assert_eq!((taken.len(), refused.len()), (1, 1), "{kind:?}: one is taken: {answers:?}");
        assert_eq!(refused[0]["underWay"], true, "{kind:?}: the other hears it is under way: {refused:?}");
        assert_eq!(rig.settled()["phase"], "running", "{kind:?}: the first goes on: {:?}", rig.settled());
        let cell = rig.cells().table.at(CELL);
        let run = cell.process.own_run().map(|(pid, _)| pid);
        assert_eq!(cell.port(), Some(PORT), "{kind:?}: its port stays its own");
        assert_eq!(rig.recorded(), run, "{kind:?}: its record is of its run");
        assert_eq!(rig.runs(1), 1, "{kind:?}: one process");
    }
}

/// The process of a start comes a moment before its phase says «running». A start asked in that moment finds the one before it all the same: it
/// was in neither of the two, and the second went on beside it.
#[test]
fn a_start_whose_process_comes_between_two_looks_is_under_way() {
    let rig = TurnRig::new("between-looks");
    let cell = rig.cells().table.at(CELL);
    rig.cells().table.say(CELL, &json!({"phase": "loading"}));
    let mut run = std::process::Command::new("sleep").arg("30").spawn().unwrap();
    let said = std::thread::scope(|scope| {
        let mut facts = cell.facts();
        let second = scope.spawn(|| rig.cells().turn(&cell).err());
        // It looks as far as it can while the phase is kept from it. One slower than this finds the process at its first look.
        std::thread::sleep(Duration::from_millis(200));
        cell.process.adopt(i64::from(run.id()), serde_json::Map::new(), None, 900, None, None);
        facts.startup.insert("phase".to_string(), json!("running"));
        drop(facts);
        second.join().unwrap()
    });
    run.kill().unwrap();
    run.wait().unwrap();
    assert_eq!(said.map(|said| said["underWay"].clone()), Some(json!(true)), "the second start goes no further");
}

/// What a start of a busy cell hears: that it is under way, and how far it came. A cell being stopped is not under way.
#[test]
fn a_busy_cell_says_how_far_it_came() {
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let rig = TurnRig::with_controller("busy", move |head| {
        wait.recv_timeout(Duration::from_secs(5)).unwrap();
        TurnRig::model(head)
    });
    let asked = rig.asks(Kind::Llama);
    assert_eq!(rig.start(&asked).unwrap()["ok"], true);
    let second = rig.start(&asked).unwrap();
    assert_eq!((&second["ok"], &second["underWay"]), (&json!(false), &json!(true)), "its files come: {second}");
    assert!(["resolving", "downloading"].contains(&second["phase"].as_str().unwrap()), "{second}");
    for _ in 0..4 {
        go.send(()).unwrap();
    }
    assert_eq!(rig.settled()["phase"], "running");
    let third = rig.start(&asked).unwrap();
    assert_eq!(
        (&third["underWay"], &third["phase"]),
        (&json!(true), &json!("loading")),
        "its server has not answered yet: {third}"
    );
}

/// A cell being stopped is on no way up: whoever waits for the cell must not take it for a start under way.
#[test]
fn a_cell_being_stopped_is_not_under_way() {
    let rig = TurnRig::new("being-stopped");
    let mut slow = rig.asks(Kind::Own);
    slow["shellLine"] = json!(rig.slow_to_leave());
    assert_eq!(rig.start(&slow).unwrap()["ok"], true);
    assert_eq!(rig.settled()["phase"], "running");
    rig.comes("hears");
    std::thread::scope(|scope| {
        let stopping = scope.spawn(|| rig.cells().stop(Some(CELL)));
        rig.comes("heard");
        let said = rig.start(&slow).unwrap();
        rig.let_go();
        assert_eq!((&said["ok"], said.get("underWay")), (&json!(false), None), "{said}");
        assert_eq!(stopping.join().unwrap()["ok"], true);
    });
}

/// Every process is said to run still, until the test lets them go.
#[derive(Default)]
struct Lingers {
    gone: AtomicBool,
    asked: AtomicBool,
}

impl Commands for Lingers {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        if argv.first() != Some(&"ps") || self.gone.load(Ordering::SeqCst) {
            return Err(NoAnswer::NotFound);
        }
        self.asked.store(true, Ordering::SeqCst);
        Ok(Ran { code: Some(0), stdout: "worker".to_string(), stderr: String::new() })
    }
}

/// The process of a run is gone, and the stop still ends what the run left behind, up to 10 seconds. A start asked meanwhile is refused as before any other end of a stop. It took the process that was
/// being ended for a run of the cell the scout had lost, and said that the cell was up.
#[test]
fn a_start_asked_while_a_stop_ends_what_a_run_left_is_refused() {
    let tools = Arc::new(Lingers::default());
    let rig = TurnRig::with_tools("being-swept", TurnRig::model, tools.clone());
    let asked = rig.command();
    assert_eq!(rig.start(&asked).unwrap()["ok"], true);
    assert_eq!(rig.settled()["phase"], "running");
    let mut left = std::process::Command::new("sleep").arg("60").spawn().unwrap();
    let marks = rig.path("proc").join(left.id().to_string());
    std::fs::create_dir_all(&marks).unwrap();
    std::fs::write(marks.join("environ"), format!("CARAVAN_SCOUT_CELL={CELL}\0")).unwrap();
    let cell = rig.cells().table.at(CELL);
    let (said, held, stopped) = std::thread::scope(|scope| {
        let stopping = scope.spawn(|| rig.cells().stop(Some(CELL)));
        Soon::until("the sweep", || tools.asked.load(Ordering::SeqCst));
        let said = rig.start(&asked).unwrap();
        let held = cell.process.running_pid();
        std::fs::remove_dir_all(&marks).unwrap();
        tools.gone.store(true, Ordering::SeqCst);
        (said, held, stopping.join().unwrap())
    });
    drop(left.kill());
    left.wait().unwrap();
    assert_eq!((&said["ok"], said.get("underWay"), held), (&json!(false), None, None), "{said}");
    assert!(said["error"].as_str().unwrap().contains("is being stopped"), "{said}");
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(rig.cells().stopped.names(), [CELL], "the stop is the last word");
    assert_eq!(rig.start(&asked).unwrap()["ok"], true, "the next start is taken");
    assert_eq!(rig.settled()["phase"], "running");
}

/// A run of the cell that this scout lost track of is the one its asker wants: it is held again, and the asker hears it is under way. The crash said of
/// the cell was a second copy's, started beside it.
#[test]
fn a_run_the_scout_lost_is_held_again_and_is_under_way() {
    let rig = TurnRig::new("lost-run");
    let mut run = std::process::Command::new("sleep").arg("30").spawn().unwrap();
    let pid = i64::from(run.id());
    let marks = rig.path("proc").join(pid.to_string());
    std::fs::create_dir_all(&marks).unwrap();
    std::fs::write(marks.join("environ"), format!("CARAVAN_SCOUT_CELL={CELL}\0")).unwrap();
    let cell = rig.cells().table.at(CELL);
    cell.facts().crash = Some(crate::cells::watchdog::CrashNote::unseen(990.0, "out of memory".to_string(), String::new()));
    let said = rig.start(&rig.asks(Kind::Own)).unwrap();
    let heard = [&said["ok"], &said["underWay"], &said["adopted"], &said["pid"]];
    let (held, crash) = (cell.process.running_pid(), cell.facts().crash.clone());
    // Its parent is this test: one that is no more would stay a zombie, and the stop at the end would wait for it.
    run.kill().unwrap();
    run.wait().unwrap();
    assert_eq!(heard, [&json!(false), &json!(true), &json!(true), &json!(pid)], "{said}");
    assert_eq!((held, crash), (Some(pid), None));
}

/// A start refused leaves the cell to the next one, whatever refused it: no memory, no port, no folder for its copies, no file.
#[test]
fn a_refused_start_leaves_the_next_one_its_turn() {
    let rig = TurnRig::new("refused");
    rig.short_of_memory();
    let short = json!({"reserveMiB": 30720, "who": "llama.cpp", "why": "", "lower": "N_GPU_LAYERS"});
    for kind in [Kind::Own, Kind::Llama] {
        let good = rig.asks(kind);
        let with = |key: &str, value: Value| {
            let mut asked = good.clone();
            asked[key] = value;
            asked
        };
        let neighbour = rig.cells().table.at("c22999");
        let lease = crate::cells::lease::PortLease::of(Some(&json!({"base": PORT, "upper": PORT}))).unwrap();
        for (why, asked) in [("memory", with("ram", short.clone())), ("no folder", with("workFolder", json!(true)))] {
            let said = rig.start(&asked);
            assert!(said.as_ref().map_or(true, |said| said["ok"] == false), "{kind:?}, {why}: refused: {said:?}");
        }
        rig.cells().table.lease(&neighbour, &lease, &std::collections::BTreeSet::new(), None, None).unwrap();
        assert!(rig.start(&good).is_err(), "{kind:?}: no port is free");
        rig.cells().table.release(&neighbour);
        let missing = if matches!(kind, Kind::Own) {
            with("modelFiles", json!(["m/none.gguf"]))
        } else {
            with("modelPath", json!("m/none.gguf"))
        };
        assert_eq!(rig.start(&missing).unwrap()["ok"], true, "{kind:?}: the file is looked for after the answer");
        assert_eq!(rig.settled()["phase"], "error", "{kind:?}: and is not there");
        let taken = rig.start(&good).unwrap();
        assert_eq!(taken["ok"], true, "{kind:?}: the next start is taken: {taken}");
        assert_eq!(rig.settled()["phase"], "running", "{kind:?}");
        rig.cells().stop(Some(CELL));
    }
}

/// The thread of a start that panics says the start failed and gives the port back: the phase it left would keep the cell busy for good. Its
/// words go to no other start: a cell stopped meanwhile is another one.
#[test]
fn a_start_that_breaks_off_is_not_under_way_for_good() {
    let rig = TurnRig::new("breaks-off");
    let asked = rig.asks(Kind::Own);
    let request = || StartRequest::of(Arc::clone(rig.cells()), asked.as_object().unwrap().clone());
    let broken = |cell: &Arc<crate::cells::table::Cell>| {
        let mut start = request();
        let turn = rig.cells().turn(cell).unwrap();
        start.lease_port(cell).unwrap();
        turn.begins("m");
        start
    };
    let cell = rig.cells().table.at(CELL);
    broken(&cell).in_background(&cell, || panic!("a fault of the scout's own"));
    let said = rig.settled();
    assert_eq!((&said["phase"], cell.port()), (&json!("error"), None), "it failed, and holds no port: {said}");
    assert!(said["error"].as_str().unwrap().contains("broke off"), "{said}");
    assert_eq!(rig.start(&asked).unwrap()["ok"], true, "the next start is taken");
    assert_eq!(rig.settled()["phase"], "running");

    let (go, wait) = std::sync::mpsc::channel::<()>();
    rig.cells().stop(Some(CELL));
    let old = rig.cells().table.at(CELL);
    broken(&old).in_background(&old, move || {
        wait.recv_timeout(Duration::from_secs(5)).unwrap();
        panic!("a fault of the scout's own");
    });
    rig.cells().stop(Some(CELL));
    assert_eq!(rig.start(&asked).unwrap()["ok"], true);
    assert_eq!(rig.settled()["phase"], "running");
    go.send(()).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(rig.settled()["phase"], "running", "negative: the start before the stop says nothing of this one");
    assert_eq!(rig.cells().table.at(CELL).port(), Some(PORT), "negative: nor takes its port");
}

/// A start refused before it began says nothing of the crash before it: how often the cell fell, why, and that the watchdog brings it back
/// stay said. A start taken begins the count anew.
#[test]
fn a_refused_start_leaves_the_crash_before_it_said() {
    let rig = TurnRig::new("crash-said");
    rig.short_of_memory();
    let note = crate::cells::watchdog::CrashNote::unseen(990.0, "out of memory".to_string(), String::new());
    let cell = rig.cells().table.at(CELL);
    cell.facts().crash = Some(note.clone());
    for kind in [Kind::Own, Kind::Llama] {
        let mut asked = rig.asks(kind);
        asked["ram"] = json!({"reserveMiB": 30720, "who": "llama.cpp", "why": "", "lower": "N_GPU_LAYERS"});
        assert_eq!(rig.start(&asked).unwrap()["ok"], false, "{kind:?}");
        assert_eq!(cell.facts().crash.as_ref(), Some(&note), "{kind:?}: refused");
    }
    assert_eq!(rig.start(&rig.asks(Kind::Own)).unwrap()["ok"], true);
    assert_eq!(cell.facts().crash, None, "taken");
}

/// The library has lost the model since the last run. Whoever opens the log of the run that reads the copy here is told so first; a run whose model came from the library has nothing of
/// the kind there.
#[test]
fn a_run_from_the_machine_s_own_copy_says_so_at_the_head_of_its_log() {
    for (kind, name) in [(Kind::Own, CellLogs::COMMAND), (Kind::Llama, CellLogs::LLAMA)] {
        let lost = Arc::new(AtomicBool::new(false));
        let is_lost = Arc::clone(&lost);
        let rig = TurnRig::with_controller(&format!("own-copy-{name}"), move |head| {
            if is_lost.load(Ordering::SeqCst) { StandIn::answer("404 Not Found", b"") } else { TurnRig::model(head) }
        });
        let mut asked = rig.asks(kind);
        asked["modelFiles"] = json!([MODEL]);
        let log_of_run = |count: usize| {
            assert_eq!(rig.start(&asked).unwrap()["ok"], true, "{kind:?}");
            assert_eq!(rig.settled()["phase"], "running", "{kind:?}: {}", rig.settled());
            assert_eq!(rig.runs(count), count, "{kind:?}");
            std::fs::read_to_string(rig.cells().logs.named(name, CELL)).unwrap()
        };
        let first = log_of_run(1);
        assert!(!first.contains("the copy here"), "{kind:?}: its model came from the library: {first}");
        lost.store(true, Ordering::SeqCst);
        rig.cells().stop(Some(CELL));
        let second = log_of_run(2);
        let head = second.lines().next().unwrap_or_default();
        assert!(head.starts_with(&format!("[caravan-scout] {MODEL}: ")), "{kind:?}: {second}");
        let copy = rig.path("cache").join(MODEL).display().to_string();
        for words in ["the library does not have all of it", "the assembly runs from the copy here", &copy] {
            assert!(head.contains(words), "{kind:?}: «{words}» is not in {head}");
        }
        assert!(!head.contains("delete"), "{kind:?}: it is the last copy: {head}");
    }
}

/// A copy with the right length can still be an earlier model. The check must not hold the start up.
#[test]
fn the_machine_reports_another_file_of_the_same_length_without_waiting_for_the_library() {
    for (kind, name) in [(Kind::Own, CellLogs::COMMAND), (Kind::Llama, CellLogs::LLAMA)] {
        let asked = Arc::new(AtomicBool::new(false));
        let free = Arc::new(AtomicBool::new(false));
        let (question, release) = (asked.clone(), free.clone());
        let rig = TurnRig::with_controller(&format!("pieces-{name}"), move |head| {
            if head.contains("bytes=0-0") && head.contains('&') {
                question.store(true, Ordering::SeqCst);
                Soon::comes(|| release.load(Ordering::SeqCst));
                return StandIn::answer(
                    "206 Partial Content\r\nContent-Range: bytes 0-0/10\r\nX-Caravan-Source: second\r\nX-Caravan-Pieces: different",
                    b"G",
                );
            }
            TurnRig::model(head)
        });
        let mut start = rig.asks(kind);
        start["modelFiles"] = json!([MODEL]);
        start["cacheModels"] = json!(true);
        start["inPlace"] = json!({MODEL: {"size": 10}});
        assert_eq!(rig.start(&start).unwrap()["ok"], true);
        assert_eq!(rig.settled()["phase"], "running");
        assert_eq!(rig.cells().stop(Some(CELL))["ok"], true);
        assert_eq!(rig.start(&start).unwrap()["ok"], true);
        let running = rig.settled();
        let did_ask = Soon::comes(|| asked.load(Ordering::SeqCst));
        let path = rig.cells().logs.named(name, CELL);
        let previous = path.with_extension("previous");
        std::fs::rename(&path, &previous).unwrap();
        std::fs::write(&path, "next run").unwrap();
        free.store(true, Ordering::SeqCst);
        assert!(did_ask, "{kind:?}: no question about the copy");
        assert_eq!(running["phase"], "running", "{running}");
        Soon::until("the note of the different model", || {
            std::fs::read_to_string(&previous)
                .is_ok_and(|log| log.contains("the library has another file") && log.contains(MODEL))
        });
        let note = std::fs::read_to_string(&previous).unwrap();
        assert!(note.contains("cannot confirm that its file is complete"), "{note}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "next run");
        assert_eq!(std::fs::read(rig.path("cache").join(MODEL)).unwrap(), b"GGUF model");
    }
}

#[test]
fn quiet_checks_drop_both_streams_only_for_the_requested_launch() {
    for kind in [Kind::Own, Kind::Llama] {
        let rig = TurnRig::new(&format!("quiet-{kind:?}"));
        let line = format!("echo fictional-prompt; echo fictional-cache >&2; {}", rig.line());
        let mut asked = rig.asks(kind);
        match kind {
            Kind::Own => asked["shellLine"] = json!(line),
            Kind::Llama => std::fs::write(rig.path("bin/llama-server"), format!("#!/bin/sh\n{line}\n")).unwrap(),
        }
        for (index, quiet) in [false, true, false].into_iter().enumerate() {
            let mut request = asked.clone();
            if quiet {
                request["quietCheck"] = json!(true);
            }
            let started = rig.start(&request).unwrap();
            assert_eq!(started["ok"], true, "{started}");
            assert_eq!(rig.runs(index + 1), index + 1);
            let cell = rig.cells().table.at(CELL);
            let lines = cell.process.log().lines(None);
            rig.cells().stop(Some(CELL));
            if quiet {
                assert_eq!(lines.len(), 1, "{lines:?}");
                assert!(lines[0].starts_with("[caravan-scout] Model check"), "{lines:?}");
                assert!(lines[0].contains("normal start"));
            } else {
                assert!(lines.iter().any(|l| l == "fictional-prompt"), "{lines:?}");
                assert!(lines.iter().any(|l| l == "fictional-cache"), "{lines:?}");
            }
        }
    }
}

#[test]
fn quiet_checks_keep_a_crash_retry_quiet_and_explain_the_missing_diagnostics() {
    let rig = TurnRig::new("quiet-retry");
    let mut request = rig.command();
    request["quietCheck"] = json!(true);
    request["shellLine"] = json!(format!("echo private-example >&2; echo run >> '{}'; exit 7", rig.file("runs")));
    assert_eq!(rig.start(&request).unwrap()["ok"], true);
    let cell = rig.cells().table.at(CELL);
    for n in 1..=2 {
        assert_eq!(rig.runs(n), n);
        let status = cell.process.status();
        assert_eq!(status["running"], false);
        assert!(status["lastError"].as_str().unwrap().contains("normal start"), "{status:?}");
        assert!(!cell.process.log().tail().contains("private-example"));
        if n == 1 {
            assert_eq!(cell.process.relaunch(crate::cells::ledger::Promises::NONE)["ok"], true);
        }
    }
}
