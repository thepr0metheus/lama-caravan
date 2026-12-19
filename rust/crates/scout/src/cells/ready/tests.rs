//! A run measured at its first healthy answer (issue #301), on a machine of the test's own: a clock in the test's hand, a server that
//! says it is loading until the test lets it be ready, and tools that know the run's process — `ps` 20 MiB of the machine's memory,
//! `nvidia-smi` the run on the second of two cards. The run itself is a real process this scout launched, a `sleep`.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::cells::CellsParts;
use crate::commands::{Commands, NoAnswer, Ran};
use crate::config::ScoutConfig;
use crate::http_client::HttpClient;
use crate::models::files::SplitGguf;
use crate::paths::ScoutPaths;
use crate::process::LogPatterns;
use crate::state::ScoutState;
use crate::tests::{HandClock, HandDisks, StandIn, TestFolder};
use os::clock::Clock;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

/// The cell the tests start.
pub(in crate::cells) const CELL: &str = "c0a1b2c3d";

/// The machine's tools: two cards, and the run's process where the test has named it — nothing at all while `mute`.
#[derive(Default)]
pub(in crate::cells) struct Tools {
    pub(in crate::cells) run: Mutex<Option<i64>>,
    pub(in crate::cells) mute: AtomicBool,
    /// Only `nvidia-smi` mute: the cards are not read, the machine's memory is.
    pub(in crate::cells) no_cards: AtomicBool,
    /// What the run holds on its card, MiB: the test moves it.
    pub(in crate::cells) used_mib: AtomicI64,
}

impl Commands for Tools {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        let ran = |stdout: String| Ok(Ran { code: Some(0), stdout, stderr: String::new() });
        let run = *self.run.lock().unwrap();
        if self.mute.load(Ordering::SeqCst) {
            return Err(NoAnswer::NotFound);
        }
        match argv {
            ["ps", "-A", "-o", "pid=,ppid=,rss=,comm="] => ran(run.map_or_else(String::new, |pid| format!("{pid} 1 20480 sleep\n"))),
            ["nvidia-smi", ..] if self.no_cards.load(Ordering::SeqCst) => Err(NoAnswer::NotFound),
            ["nvidia-smi", query, ..] if query.starts_with("--query-compute-apps") => {
                let used = self.used_mib.load(Ordering::SeqCst);
                ran(run.map_or_else(String::new, |pid| format!("GPU-b, {pid}, sleep, {used}\nGPU-a, 99999, Xorg, 300\n")))
            }
            ["nvidia-smi", query, ..] if query.starts_with("--query-gpu=index,name") => ran(
                "0, NVIDIA GeForce RTX 3090, 24576, 300, 24276, 0, 41, 31.50, GPU-a\n1, NVIDIA GeForce RTX 5090, 32607, 31000, 1607, 0, 38, 20.10, GPU-b\n"
                    .to_string(),
            ),
            _ => Err(NoAnswer::NotFound),
        }
    }
}

/// One machine of the test's own, its cell's server standing in on the one port the start may lease.
pub(in crate::cells) struct ReadyRig {
    pub(in crate::cells) folder: TestFolder,
    pub(in crate::cells) cells: Arc<Cells>,
    pub(in crate::cells) clock: Arc<HandClock>,
    pub(in crate::cells) tools: Arc<Tools>,
    ready: Arc<AtomicBool>,
    server: StandIn,
}

impl ReadyRig {
    pub(in crate::cells) fn new(name: &str) -> Self {
        let folder = TestFolder::new(&format!("ready-{name}"));
        let ready = Arc::new(AtomicBool::new(false));
        let says = Arc::clone(&ready);
        let server = StandIn::serving(move |_| {
            if says.load(Ordering::SeqCst) {
                StandIn::answer("200 OK", b"{\"status\": \"ok\"}")
            } else {
                StandIn::answer("503 Service Unavailable", b"{\"error\": \"Loading model\"}")
            }
        });
        let said = json!({"modelsBasePath": folder.path.join("cache")});
        std::fs::write(folder.path.join("config.json"), said.to_string()).unwrap();
        let config = Arc::new(ScoutConfig::load(&folder.path.join("config.json")).unwrap());
        let tools = Arc::new(Tools::default());
        tools.used_mib.store(31_000, Ordering::SeqCst);
        let clock = HandClock::at(1_000);
        let (commands, clocks): (Arc<dyn Commands>, Arc<dyn Clock>) = (tools.clone(), clock.clone());
        let paths = ScoutPaths {
            root: folder.path.clone(),
            server_cells: folder.path.join("server-cells"),
            proc_root: folder.path.join("proc"),
            meminfo: folder.path.join("meminfo"),
            hwmon: std::path::PathBuf::from("/no/such/hwmon"),
            home: folder.path.clone(),
        };
        let machine = Machine::new(Arc::clone(&config), Arc::clone(&commands), Arc::clone(&clocks), &paths);
        let mut cells = Cells::new(CellsParts {
            machine: Arc::new(machine),
            config,
            state: Arc::new(ScoutState::load(&folder.path.join("state.json"), 0)),
            commands,
            http: Arc::new(HttpClient::new()),
            clock: clocks,
            paths: Arc::new(paths),
            patterns: Arc::new(LogPatterns::new().unwrap()),
            splits: Arc::new(SplitGguf::new().unwrap()),
            disks: Arc::new(HandDisks::default()),
        });
        // The kernel's groups of the test's own, where a test lays the scope of its run (`PeakWatch` reads `memory.peak` there).
        cells.processes = cells.processes.clone().groups_under(folder.path.join("cgroup"));
        Self { folder, cells: Arc::new(cells), clock, tools, ready, server }
    }

    /// The server's port: the one the start leases.
    fn port(&self) -> i64 {
        self.server.address().rsplit(':').next().unwrap().parse().unwrap()
    }

    /// Starts the cell, a process that only sleeps, waits until its start went all the way to the process, and names its pid to the tools.
    pub(in crate::cells) fn started(&self) -> i64 {
        let port = self.port();
        let payload = json!({"cellId": CELL, "ports": {"base": port, "upper": port}, "cellKind": "command", "command": "exec sleep 30",
            "shellLine": "exec sleep 30", "healthPath": "/health", "modelFiles": [], "config": {"MODEL_NAME": "voice"}, "cacheModels": false});
        let taken = Cells::start(&self.cells, payload.as_object().unwrap().clone()).unwrap();
        assert_eq!(taken["ok"], true, "the start is taken: {taken}");
        for _ in 0..1000 {
            let record = self.cells.records.get(CELL);
            if let Some((pid, _)) = self.cells.table.at(CELL).process.own_run().filter(|_| record.contains_key("healthPath")) {
                *self.tools.run.lock().unwrap() = Some(pid);
                return pid;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the start never came to its process: {:?}", self.cells.table.startup(CELL));
    }

    pub(in crate::cells) fn view(&self) -> Value {
        Value::Object(self.cells.view(&self.cells.table.at(CELL)))
    }

    pub(in crate::cells) fn stop(&self) {
        self.cells.table.at(CELL).process.stop();
    }
}

#[test]
fn a_run_is_measured_at_its_first_healthy_answer() {
    let rig = ReadyRig::new("measured");
    let watch = ReadyWatch::new(Arc::clone(&rig.cells));
    let pid = rig.started();
    rig.clock.pass(10);
    watch.tick();
    assert_eq!(rig.view().get("ready"), None, "negative: a server that is still loading is no ready run");
    rig.clock.pass(32);
    rig.ready.store(true, Ordering::SeqCst);
    watch.tick();
    let said = rig.view()["ready"].clone();
    assert_eq!(
        said,
        json!({"at": 1_042, "healthSeconds": 42.0, "vramMiB": [{"card": 1, "mib": 31_000}], "ramMiB": 20}),
        "the seconds from its launch, its own memory on the card it holds and the machine's, not another process's"
    );
    let asked = rig.server.targets().len();
    rig.clock.pass(5);
    watch.tick();
    assert_eq!(rig.server.targets().len(), asked, "negative: a run measured is not asked again");
    assert_eq!(rig.view()["ready"], said, "negative: and not measured again");
    assert_eq!(rig.cells.table.at(CELL).facts().ready.as_ref().map(|note| note.pid), Some(pid));
    rig.stop();
    assert_eq!(rig.view().get("ready"), None, "negative: a stopped cell says no run's measurement");
}

#[test]
fn a_reading_that_did_not_come_is_none_never_nothing() {
    let rig = ReadyRig::new("unread");
    let watch = ReadyWatch::new(Arc::clone(&rig.cells));
    rig.started();
    rig.ready.store(true, Ordering::SeqCst);
    rig.tools.mute.store(true, Ordering::SeqCst);
    rig.clock.pass(3);
    watch.tick();
    let said = rig.view()["ready"].clone();
    assert_eq!(
        said,
        json!({"at": 1_003, "healthSeconds": 3.0, "vramMiB": null, "ramMiB": null}),
        "no `ps`, no `nvidia-smi`: not measured, never 0"
    );
    rig.stop();
}

#[test]
fn a_run_this_scout_did_not_launch_is_not_measured() {
    let rig = ReadyRig::new("adopted");
    let watch = ReadyWatch::new(Arc::clone(&rig.cells));
    let pid = rig.started();
    let cell = rig.cells.table.at(CELL);
    let launch = cell.process.launch_spec();
    rig.stop();
    // A process of the cell that outlived a scout before this one: held again by its pid, its launch another scout's.
    let mut survivor = std::process::Command::new("sleep").arg("30").spawn().unwrap();
    let found = i64::from(survivor.id());
    assert_ne!(found, pid);
    cell.process.adopt(found, serde_json::Map::new(), None, 900, launch);
    *rig.tools.run.lock().unwrap() = Some(found);
    rig.ready.store(true, Ordering::SeqCst);
    watch.tick();
    assert_eq!(cell.facts().ready, None, "negative: its seconds to ready are nobody's here");
    // Reaped by the test that made it first: a child of the test's that is no more is gone, not a zombie the stop would wait out.
    drop(survivor.kill());
    drop(survivor.wait());
    cell.process.stop();
}
