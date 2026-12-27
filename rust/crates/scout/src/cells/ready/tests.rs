//! A run measured at its first healthy answer (issue #301), on a machine of the test's own: a clock in the test's hand, a server that
//! says it is loading until the test lets it be ready, and tools that know the run's process — `ps` 20 MiB of the machine's memory,
//! `nvidia-smi` the run on the second of two cards. The run itself is a real process this scout launched, a `sleep`.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::cells::CellsParts;
use crate::cells::peak::PeakWatch;
use crate::cells::table::CellTable;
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
pub(crate) const CELL: &str = "c0a1b2c3d";

/// The machine's tools: two cards, and the run's process where the test has named it — nothing at all while `mute`.
#[derive(Default)]
pub(crate) struct Tools {
    pub(crate) run: Mutex<Option<i64>>,
    pub(crate) mute: AtomicBool,
    /// Only `nvidia-smi` mute: the cards are not read, the machine's memory is.
    pub(crate) no_cards: AtomicBool,
    /// What the run holds on its card, MiB: the test moves it.
    pub(crate) used_mib: AtomicI64,
    /// What happens on the machine as `nvidia-smi` is asked, before it answers: by its question (`Tools::question`).
    pub(crate) at_smi: Mutex<Option<AtSmi>>,
    /// The questions it does not answer in time.
    pub(crate) unanswered: Mutex<Vec<&'static str>>,
}

/// Something that happens on the machine at a question of `nvidia-smi`, and may move what the tools say.
type AtSmi = Box<dyn Fn(&Tools, &str) + Send>;

impl Tools {
    /// Which question of `nvidia-smi` it is: the processes on the cards, the cards, or their buses; none for another tool.
    fn question(argv: &[&str]) -> Option<&'static str> {
        match argv {
            ["nvidia-smi", query, ..] if query.starts_with("--query-compute-apps") => Some("apps"),
            ["nvidia-smi", query, ..] if query.starts_with("--query-gpu=index,name") => Some("cards"),
            ["nvidia-smi", ..] => Some("links"),
            _ => None,
        }
    }
}

impl Commands for Tools {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        let ran = |stdout: String| Ok(Ran { code: Some(0), stdout, stderr: String::new() });
        let run = *self.run.lock().unwrap();
        if self.mute.load(Ordering::SeqCst) {
            return Err(NoAnswer::NotFound);
        }
        if let Some(question) = Self::question(argv) {
            if let Some(happens) = self.at_smi.lock().unwrap().as_ref() {
                happens(self, question);
            }
            if self.unanswered.lock().unwrap().contains(&question) {
                return Err(NoAnswer::TimedOut);
            }
        }
        match argv {
            ["ps", "-A", "-o", "pid=,ppid=,rss=,comm="] => {
                ran(run.map_or_else(String::new, |pid| format!("{pid} 1 20480 sleep\n")))
            }
            ["ps", "-p", asked, "-o", "command="] if run.is_some_and(|pid| pid.to_string() == *asked) => {
                ran("sleep 30\n".to_string())
            }
            ["nvidia-smi", ..] if self.no_cards.load(Ordering::SeqCst) => Err(NoAnswer::NotFound),
            ["nvidia-smi", query, ..] if query.starts_with("--query-compute-apps") => {
                let used = self.used_mib.load(Ordering::SeqCst);
                ran(run.map_or_else(String::new, |pid| format!("GPU-b, {pid}, sleep, {used}\nGPU-a, 99999, Xorg, 300\n")))
            }
            ["nvidia-smi", query, ..] if query.starts_with("--query-gpu=index,name") => {
                let used = self.used_mib.load(Ordering::SeqCst);
                let free = 32_607 - used;
                ran(format!(
                    "0, NVIDIA GeForce RTX 3090, 24576, 300, 24276, 0, 41, 31.50, GPU-a\n1, NVIDIA GeForce RTX 5090, 32607, {used}, {free}, 0, 38, 20.10, GPU-b\n"
                ))
            }
            _ => Err(NoAnswer::NotFound),
        }
    }
}

/// What a test lets happen on the machine at a moment of its own.
type Happening = Option<Box<dyn Fn() + Send>>;

/// One machine of the test's own, its cell's server standing in on the one port the start may lease.
pub(crate) struct ReadyRig {
    pub(crate) folder: TestFolder,
    pub(crate) cells: Arc<Cells>,
    /// The cells of the scouts before this one (`next_scout`), the first of them first.
    before: Vec<Arc<Cells>>,
    pub(crate) clock: Arc<HandClock>,
    pub(crate) tools: Arc<Tools>,
    ready: Arc<AtomicBool>,
    /// What happens on the machine while its server is asked its figures.
    at_metrics: Arc<Mutex<Happening>>,
    server: StandIn,
}

impl ReadyRig {
    pub(crate) fn new(name: &str) -> Self {
        let folder = TestFolder::new(&format!("ready-{name}"));
        let ready = Arc::new(AtomicBool::new(false));
        let at_metrics: Arc<Mutex<Happening>> = Arc::default();
        let (says, meanwhile) = (Arc::clone(&ready), Arc::clone(&at_metrics));
        let server = StandIn::serving(move |head| {
            if head.starts_with("GET /metrics ")
                && let Some(happens) = meanwhile.lock().unwrap().as_ref()
            {
                happens();
            }
            if says.load(Ordering::SeqCst) {
                StandIn::answer("200 OK", b"{\"status\": \"ok\", \"total_slots\": 4}")
            } else {
                StandIn::answer("503 Service Unavailable", b"{\"error\": \"Loading model\"}")
            }
        });
        let said = json!({"modelsBasePath": folder.path.join("cache")});
        std::fs::write(folder.path.join("config.json"), said.to_string()).unwrap();
        let tools = Arc::new(Tools::default());
        tools.used_mib.store(31_000, Ordering::SeqCst);
        let clock = HandClock::at(1_000);
        let cells = Self::cells_in(&folder, &tools, &clock);
        Self { folder, cells, before: Vec::new(), clock, tools, ready, at_metrics, server }
    }

    /// The cells of a scout that starts on this machine: what the one before it wrote down, and no run held yet.
    fn cells_in(folder: &TestFolder, tools: &Arc<Tools>, clock: &Arc<HandClock>) -> Arc<Cells> {
        let config = Arc::new(ScoutConfig::load(&folder.path.join("config.json")).unwrap());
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
        Arc::new(cells)
    }

    /// The scout starts again, and the run goes on: the next one finds it by its record, as a scout that updated itself does.
    fn next_scout(&mut self) {
        let next = Self::cells_in(&self.folder, &self.tools, &self.clock);
        next.adopt_survivors();
        self.before.push(std::mem::replace(&mut self.cells, next));
    }

    /// The server's port: the one the start leases.
    fn port(&self) -> i64 {
        self.server.address().rsplit(':').next().unwrap().parse().unwrap()
    }

    /// Starts the cell, a process that only sleeps, waits until its start went all the way to the process, and names its pid to the tools.
    pub(crate) fn started(&self) -> i64 {
        self.started_asked_at("/health")
    }

    /// The same, its server asked its health at `health`; "" as the controller sends the start of a command it knows no address of.
    fn started_asked_at(&self, health: &str) -> i64 {
        let port = self.port();
        let payload = json!({"cellId": CELL, "ports": {"base": port, "upper": port}, "cellKind": "command", "command": "exec sleep 30",
            "shellLine": "exec sleep 30", "healthPath": health, "modelFiles": [], "config": {"MODEL_NAME": "voice"}, "cacheModels": false});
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

    pub(crate) fn view(&self) -> Value {
        Value::Object(self.cells.view(&self.cells.table.at(CELL)))
    }

    pub(crate) fn stop(&self) {
        // The scout that launched the run first: until its parent has waited for it, a process that ended is one that runs to the others.
        for cells in self.before.iter().chain([&self.cells]) {
            cells.table.at(CELL).process.stop();
        }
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
    cell.process.adopt(found, serde_json::Map::new(), None, 900, launch, None);
    *rig.tools.run.lock().unwrap() = Some(found);
    rig.ready.store(true, Ordering::SeqCst);
    watch.tick();
    assert_eq!(cell.facts().ready, None, "negative: its seconds to ready are nobody's here");
    let view = rig.view();
    assert_eq!(
        (&view["running"], view.get("loading")),
        (&json!(true), None),
        "#751: it may answer for hours, so it says no load"
    );
    // Reaped by the test that made it first: a child of the test's that is no more is gone, not a zombie the stop would wait out.
    drop(survivor.kill());
    drop(survivor.wait());
    cell.process.stop();
}

/// Issue #772 (Н006, Н055): a scout that updated itself or fell in the minutes of a load came back and said the run was up. It got requests it
/// refused, and what its load took nobody measured.
#[test]
fn a_run_taken_over_as_it_loads_goes_on_loading_and_is_measured() {
    let mut rig = ReadyRig::new("taken-over");
    let pid = rig.started();
    let said = |rig: &ReadyRig| {
        let view = rig.view();
        (view["running"].clone(), view["phase"].clone(), view.get("loading").cloned())
    };
    rig.clock.pass(10);
    rig.next_scout();
    assert_eq!(rig.cells.table.at(CELL).process.own_run(), Some((pid, 1_000.0)), "the same run, launched when it was");
    assert_eq!(said(&rig), (json!(true), json!("running"), Some(json!(true))), "it loads");
    assert!(rig.cells.table.coming(CELL), "and the memory it promised is still to be taken");
    let record = rig.cells.records.get(CELL);
    assert_eq!(CellRecords::unanswered(&record, pid + 1), None, "negative: the word is of this process and of no other");
    rig.next_scout();
    assert_eq!(said(&rig).2, Some(json!(true)), "one more restart in the same load changes nothing");
    rig.clock.pass(32);
    rig.ready.store(true, Ordering::SeqCst);
    ReadyWatch::new(Arc::clone(&rig.cells)).tick();
    assert_eq!(
        rig.view()["ready"],
        json!({"at": 1_042, "healthSeconds": 42.0, "vramMiB": [{"card": 1, "mib": 31_000}], "ramMiB": 20}),
        "its whole load, from its launch by the first scout"
    );
    rig.next_scout();
    assert_eq!(said(&rig), (json!(true), json!("running"), None), "negative: it answered, and no scout after that waits for it");
    rig.stop();
}

/// The other half of it: a run that got ready while no scout looked is up. A record of a scout that kept no such word says nothing of a load.
#[test]
fn a_run_that_answered_unseen_or_whose_record_says_nothing_is_up_and_not_measured() {
    for answered in [true, false] {
        let mut rig = ReadyRig::new(&format!("unseen-{answered}"));
        let pid = rig.started();
        rig.clock.pass(10);
        if answered {
            rig.ready.store(true, Ordering::SeqCst);
        } else {
            rig.cells.records.answered(CELL, pid);
        }
        rig.next_scout();
        let view = rig.view();
        assert_eq!((&view["running"], view.get("loading")), (&json!(true), None), "answered: {answered}");
        assert_eq!(CellRecords::unanswered(&rig.cells.records.get(CELL), pid), None, "answered: {answered}: nobody waits for it");
        rig.ready.store(true, Ordering::SeqCst);
        ReadyWatch::new(Arc::clone(&rig.cells)).tick();
        assert_eq!(rig.view().get("ready"), None, "answered: {answered}: negative: how long it took nobody saw");
        rig.stop();
    }
}

/// Issue #772 (Н013): a server that loads answers nothing about itself, and that silence was kept for half a minute. A model of four places was given its
/// requests one by one all that time.
#[test]
fn how_many_requests_it_takes_at_once_is_known_as_soon_as_it_is_ready() {
    let rig = ReadyRig::new("places");
    let watch = ReadyWatch::new(Arc::clone(&rig.cells));
    rig.started();
    let places = || rig.cells.probe.slots_total(rig.port());
    assert_eq!(places(), None, "it loads, and says nothing of itself");
    rig.ready.store(true, Ordering::SeqCst);
    assert_eq!(places(), None, "negative: what was heard is kept while nothing is known to have changed");
    watch.tick();
    assert_eq!(places(), Some(4), "the clock stands still, and it is asked again");
    rig.stop();
}

/// Issue #772 (Н046): `nvidia-smi` left the run out of its list at its first answer, or did not answer. «Holds no card» was its measurement until its next
/// start, and its group put it beside a model that had the whole card.
#[test]
fn a_measurement_that_named_no_card_is_completed_by_the_first_look_that_names_one() {
    for unread in [false, true] {
        let rig = ReadyRig::new(&format!("completed-{unread}"));
        let (ready, peak) = (ReadyWatch::new(Arc::clone(&rig.cells)), PeakWatch::new(Arc::clone(&rig.cells)));
        let holds = |mib: i64| rig.tools.used_mib.store(mib, Ordering::SeqCst);
        let look = || {
            rig.clock.pass(PeakWatch::EVERY.as_secs());
            peak.tick();
            rig.view()["ready"]["vramMiB"].clone()
        };
        rig.started();
        holds(0);
        rig.tools.no_cards.store(unread, Ordering::SeqCst);
        rig.clock.pass(42);
        rig.ready.store(true, Ordering::SeqCst);
        ready.tick();
        let first = if unread { Value::Null } else { json!([]) };
        assert_eq!(rig.view()["ready"]["vramMiB"], first, "unread: {unread}");
        assert_eq!(look(), first, "unread: {unread}: negative: a run no look names on a card is one that needs none");
        rig.tools.no_cards.store(false, Ordering::SeqCst);
        holds(31_000);
        look();
        assert_eq!(
            rig.view()["ready"],
            json!({"at": 1_042, "healthSeconds": 42.0, "vramMiB": [{"card": 1, "mib": 31_000}], "ramMiB": 20}),
            "unread: {unread}: the same measurement, its card named"
        );
        holds(32_000);
        assert_eq!(
            look(),
            json!([{"card": 1, "mib": 31_000}]),
            "unread: {unread}: negative: a card once named stays as it was measured"
        );
        rig.stop();
    }
}

/// Issue #751: the board drew a model green from the moment it had a process, minutes before it could answer. The word stands beside
/// `running`, which decides who a request goes to and stays as it was.
#[test]
fn a_run_says_it_loads_until_its_first_healthy_answer() {
    let rig = ReadyRig::new("loads");
    let watch = ReadyWatch::new(Arc::clone(&rig.cells));
    rig.started();
    let said = || {
        let view = rig.view();
        (view["running"].clone(), view["phase"].clone(), view.get("loading").cloned())
    };
    assert_eq!(said(), (json!(true), json!("running"), Some(json!(true))), "a process, and no answer yet");
    rig.clock.pass(10);
    watch.tick();
    assert_eq!(said().2, Some(json!(true)), "its server answers that it is loading");
    rig.ready.store(true, Ordering::SeqCst);
    watch.tick();
    assert_eq!(said(), (json!(true), json!("running"), None), "it answers: no word of a load");
    rig.stop();
    assert_eq!(rig.view().get("loading"), None, "negative: a stopped cell loads nothing");
}

/// Issues #751, #772: a cell is on its way from the first word of its start until its server answers, and one that stands is not.
#[test]
fn a_cell_is_on_its_way_until_it_answers() {
    let rig = ReadyRig::new("on-its-way");
    let is_on_its_way = || rig.cells.on_their_way().contains(CELL);
    rig.cells.table.at(CELL);
    for phase in CellTable::LOADING {
        rig.cells.table.say(CELL, &json!({"phase": phase}));
        assert!(is_on_its_way(), "{phase}");
    }
    for phase in ["idle", "error", "running"] {
        rig.cells.table.say(CELL, &json!({"phase": phase}));
        assert!(!is_on_its_way(), "negative: it has no process, whatever it says of its start: {phase}");
    }
    let watch = ReadyWatch::new(Arc::clone(&rig.cells));
    rig.started();
    assert!(is_on_its_way(), "a process, and no answer yet");
    rig.ready.store(true, Ordering::SeqCst);
    watch.tick();
    assert!(!is_on_its_way(), "negative: it answers");
    rig.cells.table.at("c2");
    rig.cells.table.say("c2", &json!({"phase": "downloading"}));
    assert_eq!(
        rig.cells.on_their_way(),
        BTreeSet::from(["c2".to_string()]),
        "one of the machine's cells starts, and it is named"
    );
    rig.stop();
    assert!(!is_on_its_way(), "negative: it stands");
}

/// The reader's Important 1 on !1236: a server on its way out holds its port and answers nobody, so its figures are waited for a second. The run
/// ended in that second: the view said it runs and no word of a load, which reads as ready, and a request went to it.
#[test]
fn a_run_that_ends_while_it_is_looked_at_is_not_said_to_run_without_its_load() {
    let rig = ReadyRig::new("ends-meanwhile");
    rig.started();
    let cell = rig.cells.table.at(CELL);
    *rig.at_metrics.lock().unwrap() = Some(Box::new(move || drop(cell.process.stop())));
    let said = || {
        let view = rig.view();
        (view["running"].clone(), view.get("loading").cloned())
    };
    assert_eq!(said(), (json!(true), Some(json!(true))), "as it was when it was looked at");
    assert_eq!(said(), (json!(false), None), "negative: it is gone, and loads nothing");
}

/// The same second the other way: its server answered its health meanwhile. A run is ready or it loads, never both.
#[test]
fn a_run_that_gets_ready_while_it_is_looked_at_says_no_load() {
    let rig = ReadyRig::new("ready-meanwhile");
    let pid = rig.started();
    let cell = rig.cells.table.at(CELL);
    *rig.at_metrics.lock().unwrap() = Some(Box::new(move || {
        let figures = RunReady { at: 1_000, health_seconds: 3.0, vram_mib: None, ram_mib: None };
        cell.facts().ready = Some(ReadyNote { pid, figures });
    }));
    let view = rig.view();
    assert_eq!((view["ready"]["healthSeconds"].clone(), view.get("loading")), (json!(3.0), None), "{view}");
    rig.stop();
}

/// Issue #751: a run nobody asks its health would load for ever by the rule above.
#[test]
fn a_run_nobody_asks_its_health_says_no_load() {
    let rig = ReadyRig::new("loads-unasked");
    rig.started_asked_at("");
    assert_eq!(rig.view()["healthPath"], "");
    assert_eq!(rig.view()["running"], true);
    assert_eq!(rig.view().get("loading"), None, "a command whose start named no address of its health");
    assert!(rig.cells.on_their_way().is_empty(), "nor does the heartbeat hurry for it, hours on end");
    rig.stop();
}

/// The reader's Minor 6 on !1234: an address typed as `health` was asked by nobody, and its run loaded for good.
#[test]
fn a_health_address_typed_without_its_slash_is_asked_like_any_other() {
    let rig = ReadyRig::new("no-slash");
    let watch = ReadyWatch::new(Arc::clone(&rig.cells));
    rig.started_asked_at(" health ");
    assert_eq!(rig.view()["healthPath"], "/health");
    assert_eq!(rig.view().get("loading"), Some(&json!(true)));
    rig.ready.store(true, Ordering::SeqCst);
    rig.clock.pass(3);
    watch.tick();
    assert_eq!(rig.server.targets().last().map(String::as_str), Some("/health"));
    assert_eq!((rig.view()["ready"]["healthSeconds"].clone(), rig.view().get("loading")), (json!(3.0), None));
    rig.stop();
}

/// Issue #751: a look at the cards was kept 10 s whoever came or went meanwhile. A start right after a stop was refused by the memory of
/// the cell just stopped, and one beside a cell that had just loaded was let through by the memory that cell had taken since.
#[test]
fn a_look_at_the_cards_is_over_once_a_run_comes_gets_ready_or_goes() {
    let rig = ReadyRig::new("look");
    let watch = ReadyWatch::new(Arc::clone(&rig.cells));
    let holds = |mib: i64| rig.tools.used_mib.store(mib, Ordering::SeqCst);
    let said = || {
        let machine = &rig.cells.machine;
        let apps = machine.compute_apps_read().unwrap();
        let mine = apps.iter().find(|app| app["gpuUuid"] == "GPU-b").map(|app| app["usedMiB"].clone());
        (machine.gpus()[1]["memoryFreeMiB"].clone(), mine)
    };
    holds(0);
    assert_eq!(said(), (json!("32607"), None));
    holds(100);
    assert_eq!(said(), (json!("32607"), None), "negative: nobody came or went, and the look is kept as it was");
    // The clock stands all the while.
    rig.started();
    assert_eq!(said(), (json!("32507"), Some(json!(100))), "a run came");
    holds(31_000);
    assert_eq!(said(), (json!("32507"), Some(json!(100))), "negative: it loads, as it did at the last look");
    rig.ready.store(true, Ordering::SeqCst);
    watch.tick();
    assert_eq!(said(), (json!("1607"), Some(json!(31_000))), "it got ready");
    rig.stop();
    holds(0);
    *rig.tools.run.lock().unwrap() = None;
    assert_eq!(said(), (json!("32607"), None), "it went");
    holds(700);
    rig.cells.stop(Some("c0a1b2c3e"));
    assert_eq!(said(), (json!("31907"), None), "a stop may end a process this scout held no more: the cards are asked after any");
}

/// Issue #751: the driver may give a card's memory back a moment after the process is gone, so the first look after a change is not kept
/// for long.
#[test]
fn the_first_look_after_a_run_went_is_soon_taken_again() {
    let rig = ReadyRig::new("look-settles");
    rig.started();
    let holds = |mib: i64| rig.tools.used_mib.store(mib, Ordering::SeqCst);
    let free = || rig.cells.machine.gpus()[1]["memoryFreeMiB"].clone();
    rig.stop();
    holds(9_000);
    assert_eq!(free(), "23607", "its memory is not all back yet");
    holds(0);
    rig.clock.pass(1);
    assert_eq!(free(), "23607");
    rig.clock.pass(1);
    assert_eq!(free(), "32607", "two seconds later the cards are asked again");
    holds(500);
    rig.clock.pass(4);
    assert_eq!(free(), "32607", "negative: and then every 5 s, as while nobody comes or goes");
    rig.clock.pass(1);
    assert_eq!(free(), "32107");
}

/// Issue #761: a machine whose `nvidia-smi` hangs answers neither of the look's two questions in its 5 s. The look is kept from its end: kept from its
/// beginning it would be over as soon as it was made, and each of those who read it for one report would wait for a look of its own.
#[test]
fn a_look_that_took_long_is_kept_as_long_as_any_other() {
    let rig = ReadyRig::new("look-slow");
    let (asked, clock) = (Arc::new(AtomicI64::new(0)), Arc::clone(&rig.clock));
    let counts = Arc::clone(&asked);
    *rig.tools.unanswered.lock().unwrap() = vec!["apps", "cards"];
    *rig.tools.at_smi.lock().unwrap() = Some(Box::new(move |_, _| {
        counts.fetch_add(1, Ordering::SeqCst);
        clock.pass(5);
    }));
    let machine = &rig.cells.machine;
    let look = machine.look();
    assert_eq!((look.at, look.error.as_str()), (1_000.0, "nvidia-smi did not answer in 5 s"), "it says when it was begun");
    drop((machine.compute_apps_read(), machine.temperatures(), machine.temperatures_unread(), machine.gpus()));
    assert_eq!(asked.load(Ordering::SeqCst), 2, "each question once for all of them");
    rig.clock.pass(5);
    drop(machine.gpus());
    assert_eq!(asked.load(Ordering::SeqCst), 4, "negative: and both again five seconds later");
}

/// Issue #751, case 25: an assembly stopped, another started at once — «only 1.6 GiB VRAM is free», said by a look of before the stop.
#[test]
fn a_start_right_after_a_stop_is_weighed_by_the_card_as_it_stands() {
    let rig = ReadyRig::new("look-start");
    rig.started();
    assert_eq!(rig.cells.machine.gpus()[1]["memoryFreeMiB"], "1607", "the board looked while the first one held the card");
    let next = json!({"cellId": "c0a1b2c3e", "ports": {"base": 23_990, "upper": 23_999}, "cellKind": "command", "command": "exec sleep 30",
        "shellLine": "exec sleep 30", "healthPath": "/health", "modelFiles": [], "config": {"MODEL_NAME": "next"}, "cacheModels": false,
        "vram": {"device": "1", "reserveMiB": 20_000, "who": "vLLM", "why": "", "lower": "GPU memory"}});
    let start = || Cells::start(&rig.cells, next.as_object().unwrap().clone()).unwrap();
    let refused = start();
    assert_eq!(
        (&refused["ok"], refused["error"].as_str().unwrap().contains("only 1.6 GiB VRAM is free")),
        (&json!(false), true),
        "{refused}"
    );
    rig.cells.stop(Some(CELL));
    rig.tools.used_mib.store(0, Ordering::SeqCst);
    *rig.tools.run.lock().unwrap() = None;
    let taken = start();
    assert_eq!(taken["ok"], true, "the card is free: {taken}");
    rig.cells.stop(Some("c0a1b2c3e"));
}
