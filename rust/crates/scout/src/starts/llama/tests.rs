//! A llama cell's start follows the command the controller sent: a projector or a draft the command does not load is not asked of the cache keeper, not fetched,
//! not counted in the start's weight and not reported as the cell's. The rule by values first; then whole starts on a machine of the test's own (hand-made disks,
//! no tools, a controller that serves the files, and a server binary that is not there), so that each start ends where its process would begin, with all it asked,
//! fetched, counted and wrote down.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::LlamaLaunch;
use super::sent_args::Fetched;
use super::sent_args::SentArgs;
use crate::cells::{Cells, CellsParts};
use crate::commands::Commands;
use crate::config::ScoutConfig;
use crate::http_client::HttpClient;
use crate::machine::Machine;
use crate::models::files::SplitGguf;
use crate::paths::ScoutPaths;
use crate::process::LogPatterns;
use crate::state::ScoutState;
use crate::tests::{HandClock, HandDisks, NoTools, StandIn, TestFolder};
use os::clock::Clock;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::time::Duration;

/// The cell the tests start, and the one port its range offers it: the lease has nothing else to choose.
const CELL: &str = "c22101";
const PORT: i64 = 22101;
const MODEL: &str = "m/q4/model-Q4.gguf";
const PROJECTOR: &str = "m/mmproj-model.gguf";
const DRAFT: &str = "m/mtp-model.gguf";
/// What each file weighs on the controller: no two sums of them are alike, so a start's weight says which files it counted.
const SIZES: [(&str, usize); 3] = [(MODEL, 1000), (PROJECTOR, 70), (DRAFT, 300)];

fn sent(args: &[&str]) -> SentArgs {
    SentArgs::of(json!({"args": args}).as_object().unwrap())
}

#[test]
fn a_file_is_wanted_exactly_where_the_command_has_its_placeholder() {
    let draft = || DRAFT.to_string();
    let loads = sent(&["--model", SentArgs::MODEL, "--model-draft", SentArgs::DRAFT]);
    assert_eq!(
        loads.wanted(SentArgs::DRAFT, draft()),
        DRAFT,
        "the draft's placeholder stands after --model-draft: the command reads the draft"
    );
    assert_eq!(
        loads.wanted(SentArgs::PROJECTOR, PROJECTOR.to_string()),
        "",
        "the projector's placeholder is not there: the command reads no projector"
    );
    let off = sent(&["--model", SentArgs::MODEL]);
    assert_eq!(
        off.wanted(SentArgs::DRAFT, draft()),
        "",
        "speculation switched off: the builder wrote no draft, so none is wanted"
    );
    let inside = sent(&["--model", SentArgs::MODEL, "--x", "{{SPEC_PATH}}.bak"]);
    assert_eq!(inside.wanted(SentArgs::DRAFT, draft()), "", "a placeholder inside a word is never replaced, so it loads nothing");
    let none = SentArgs::of(&Map::new());
    assert_eq!(none.wanted(SentArgs::DRAFT, draft()), "", "no args: nothing is loaded, and the launch refuses the start");
}

#[test]
fn the_paths_go_where_the_placeholders_stand() {
    let files = Fetched {
        model: "/c/m.gguf".to_string(),
        mmproj: "/c/p.gguf".to_string(),
        spec: "/c/d.gguf".to_string(),
        said: crate::models::Told::default(),
    };
    let args = sent(&["-m", SentArgs::MODEL, "--mmproj", SentArgs::PROJECTOR, "--model-draft", SentArgs::DRAFT, "--port", "1"]);
    assert_eq!(
        args.resolved(&files).unwrap(),
        ["-m", "/c/m.gguf", "--mmproj", "/c/p.gguf", "--model-draft", "/c/d.gguf", "--port", "1"],
        "each placeholder takes its own file's path here, and every other word stays as the controller wrote it"
    );
    let refused = SentArgs::of(&Map::new()).resolved(&files).unwrap_err().message;
    assert!(refused.contains("controller sent no args"), "a start with no args is refused, not built here: {refused}");
    assert!(sent(&[]).resolved(&files).is_err(), "nor is an empty list a command");
}

/// One machine of the test's own, with a controller that serves the three files.
struct StartRig {
    folder: TestFolder,
    controller: StandIn,
    cells: Arc<Cells>,
}

impl StartRig {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(&format!("llama-start-{name}"));
        let controller = StandIn::serving(|head| {
            let target = head.split_whitespace().nth(1).unwrap_or_default();
            let asked = target.split_once("path=").map_or("", |(_, path)| path);
            match SIZES.iter().find(|(file, _)| *file == asked) {
                // A size probe (Range: bytes=0-0) is answered with the whole's length and one byte, not the file (issue #262).
                Some((_, size)) if head.contains("Range: bytes=0-0") => {
                    let mut out = format!("HTTP/1.1 206 Partial Content\r\nContent-Length: 1\r\nContent-Range: bytes 0-0/{size}\r\nConnection: close\r\n\r\n").into_bytes();
                    out.push(b'x');
                    out
                }
                Some((_, size)) => StandIn::answer("200 OK", &vec![b'x'; *size]),
                None => StandIn::answer("404 Not Found", b"nothing here"),
            }
        });
        let at = |rel: &str| folder.path.join(rel).to_string_lossy().into_owned();
        // The server binary is not there: the start ends where its process would begin.
        let said = json!({"modelsBasePath": at("cache"), "controllerUrl": controller.address(), "llamaServerBin": at("bin/llama-server")});
        std::fs::write(folder.path.join("config.json"), said.to_string()).unwrap();
        let config = Arc::new(ScoutConfig::load(&folder.path.join("config.json")).unwrap());
        let (commands, clock): (Arc<dyn Commands>, Arc<dyn Clock>) = (Arc::new(NoTools), HandClock::at(1000));
        let paths = ScoutPaths {
            root: folder.path.clone(),
            server_cells: folder.path.join("server-cells"),
            proc_root: folder.path.join("proc"),
            meminfo: folder.path.join("meminfo"),
            hwmon: std::path::PathBuf::from("/no/such/hwmon"),
            home: folder.path.clone(),
        };
        let cells = Cells::new(CellsParts {
            machine: Arc::new(Machine::new(Arc::clone(&config), Arc::clone(&commands), Arc::clone(&clock), &paths)),
            config,
            state: Arc::new(ScoutState::load(&folder.path.join("state.json"), 0)),
            commands,
            http: Arc::new(HttpClient::new()),
            clock,
            paths: Arc::new(paths),
            patterns: Arc::new(LogPatterns::new().unwrap()),
            splits: Arc::new(SplitGguf::new().unwrap()),
            disks: Arc::new(HandDisks::default()),
        });
        Self { folder, controller, cells: Arc::new(cells) }
    }

    /// What the controller sends to start the cell: the cell, the one port its range offers, the model, the command, the config.
    fn payload(args: &[&str], config: Value) -> Value {
        json!({"cellId": CELL, "ports": {"base": PORT, "upper": PORT}, "modelPath": MODEL, "args": args, "config": config, "cacheModels": false})
    }

    /// The request as the scout answers it, without waiting: a refusal comes back at once, and holds nothing.
    fn answer(&self, payload: Value) -> Value {
        Cells::start(&self.cells, payload.as_object().unwrap().clone()).unwrap()
    }

    /// Starts the cell with these args and this config, as the controller sends them, and waits for the start to end: at the binary that is not there, after all it does before. What the start said
    /// of itself on the way.
    fn start(&self, args: &[&str], config: Value) -> Value {
        let payload = Self::payload(args, config);
        let taken = Cells::start(&self.cells, payload.as_object().unwrap().clone()).unwrap();
        assert_eq!(taken["ok"], true, "the start is taken: {taken}");
        for _ in 0..1000 {
            let said = Value::Object(self.cells.table.startup(CELL));
            if !matches!(said["phase"].as_str(), Some("resolving" | "downloading" | "loading")) {
                let error = said["error"].as_str().unwrap_or_default();
                assert!(
                    error.contains("binary not found"),
                    "the start went all the way to its server, so what it did on the way is all it does: {said}"
                );
                return said;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the start did not end in 10 s: {:?}", self.cells.table.startup(CELL));
    }

    /// The files the start told the cache keeper it asks for, as the keeper's log has them.
    fn asked(&self) -> Vec<String> {
        let entries = self.cells.keeper.uses.entries();
        let entry = entries.iter().find(|entry| entry["cell"] == CELL).unwrap();
        entry["files"].as_array().unwrap().iter().map(|file| file.as_str().unwrap().to_string()).collect()
    }

    /// The files the controller was asked to send, in their order. A size probe (Range: bytes=0-0) asks a length, not a file, and is not one of them (issue #262).
    fn fetched(&self) -> Vec<String> {
        self.controller
            .asked()
            .iter()
            .filter(|head| !head.contains("Range: bytes=0-0"))
            .filter_map(|head| Some(head.split_whitespace().nth(1)?.split_once("path=")?.1.to_string()))
            .collect()
    }

    /// What the cell wrote down beside itself: what it was started with (`runtime`) and its command (`cmd`).
    fn written(&self) -> Value {
        let path = self.folder.path.join("server-cells").join(CELL).join("cell.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// Where the copy of `rel` lies here.
    fn copy_of(&self, rel: &str) -> String {
        self.folder.path.join("cache").join(rel).to_string_lossy().into_owned()
    }

    /// The word the command has after `flag`.
    fn after(written: &Value, flag: &str) -> Value {
        let words = written["cmd"].as_array().unwrap();
        let at = words.iter().position(|word| word == flag).unwrap();
        words[at + 1].clone()
    }
}

/// The machine the tests say: `MemTotal` and `MemAvailable` of `/proc/meminfo`, in GiB. The kernel counts the page cache of the models
/// already loaded as available (issue #166), so what is free here is not yet what a second model will find it can hold.
fn meminfo(gib_total: u64, gib_free: u64) -> String {
    format!("MemTotal: {:>15} kB\nMemAvailable: {:>15} kB\n", gib_total * 1024 * 1024, gib_free * 1024 * 1024)
}

/// The promise a llama start of the controller now carries: what its runner keeps in the machine's memory (`LlamaRam`).
fn promise(mib: i64) -> Value {
    json!({"reserveMiB": mib, "who": "llama.cpp", "why": "48 of 80 layers in memory", "lower": "N_GPU_LAYERS"})
}

/// Issue #166: two starts of one 70B with ~25 GiB in RAM each "fitted" in the free memory, the machine swapped, and systemd-oomd killed
/// the scout with the second model still loading. The promise the start carries is checked against the machine's own memory ledger BEFORE
/// the port is leased, and it stands in the cell's book while the cell is on its way up, so the next start sees it.
#[test]
fn a_llama_start_the_machine_cannot_hold_is_refused_by_its_own_promise() {
    let rig = StartRig::new("short-of-ram");
    std::fs::write(rig.folder.path.join("meminfo"), meminfo(60, 20)).unwrap();
    let mut payload = StartRig::payload(&["--model", SentArgs::MODEL], json!({"N_GPU_LAYERS": "32"}));
    payload["ram"] = promise(30720);
    let said = rig.answer(payload);
    assert_eq!(said["ok"], false, "a start the machine cannot hold is refused where it is asked: {said}");
    assert_eq!(
        said["error"],
        "llama.cpp wants 30.0 GiB of memory (48 of 80 layers in memory) but only 20.0 GiB is available (and 2 GiB stays for the system)",
        "the words name the machine's own figure and the part of the model that is here"
    );
    assert_eq!(
        Value::Object(rig.cells.table.startup(CELL)),
        json!({"phase": "idle"}),
        "and the refusal leaves nothing behind: the cell was never asked to be anywhere, and no port is leased to it"
    );
    // The same start, with what the machine can hold, goes on its way — and its promise is in the book from the request on: a second
    // start of the same figure meets it there, while the first model is still being read.
    let mut payload = StartRig::payload(&["--model", SentArgs::MODEL], json!({"N_GPU_LAYERS": "32"}));
    payload["ram"] = promise(10240);
    assert_eq!(rig.answer(payload)["ok"], true, "negative: what fits is taken");
    assert_eq!(rig.cells.table.at(CELL).facts().ram_mib, 10240, "the promise of this start, written down as it was made");
}

/// Issue #203 step A3b: a start whose need stands above the bound of the machine is refused before the port is leased, in the
/// very words the machine's interim log says and the form's warning figures out — one fact, one sentence. And the cell itself
/// hears the refusal, the way it hears a lease that failed: the watchdog and the autostart bring starts whose answer nobody
/// reads, and a cell that quietly stays down is the second silence this step came to end.
#[test]
fn a_llama_start_whose_need_stands_above_the_bound_is_refused_and_holds_no_port() {
    let rig = StartRig::new("above-bound");
    // A 60 GiB machine with 4 GiB free: the bound is 60 − 56 − 2 = 2 GiB, and this need beside its GiB wants 24.
    std::fs::write(rig.folder.path.join("meminfo"), meminfo(60, 4)).unwrap();
    let mut payload = StartRig::payload(&["--model", SentArgs::MODEL], json!({"N_GPU_LAYERS": "32"}));
    payload["ram"] = json!({"reserveMiB": 1024, "who": "llama.cpp", "why": "", "lower": "N_GPU_LAYERS",
        "need": {"weightsMiB": 1024, "kvMiB": 22528, "buffersMiB": 0, "draftMiB": 0, "totalMiB": 23552}});
    let said = rig.answer(payload);
    assert_eq!(said["ok"], false, "a start the bound cannot hold is refused where it is asked: {said}");
    assert_eq!(
        said["error"],
        "no room on this machine for a cell that needs 24.0 GiB: what is left of its memory beside residents and promises is 2.0 GiB — this start is refused (issue #203)",
        "the sentence the form's figures warn of and the interim log says, ending in the refusal itself"
    );
    let refused = Value::Object(rig.cells.table.startup(CELL));
    assert_eq!(refused["phase"], "error", "the cell says it did not start: {refused}");
    assert_eq!(refused["error"], said["error"], "and why, in the same words the answer carried: {refused}");
    assert_eq!(rig.cells.table.find(CELL).and_then(|cell| cell.port()), None, "negative: a refused start holds no port");
    // A start that names no promise at all weighs nothing of itself — the absence the form names `needUnweighed` (step A3) — and
    // is not refused by a need nobody measured: the machine's 2 GiB free beside the reserve hold it (issue #316).
    let payload = StartRig::payload(&["--model", SentArgs::MODEL], json!({"N_GPU_LAYERS": "32"}));
    assert_eq!(rig.answer(payload)["ok"], true, "negative: a need nobody weighed is never refused by that need");
}

/// Issue #316: a start that promises nothing on a machine with less than a GiB free beside the reserve is refused before its port is
/// leased, in the words of what the machine has free, and the cell hears the refusal. Started, such an engine grew past what was free,
/// and the kernel killed the Basalt beside it.
#[test]
fn a_start_of_no_promise_on_a_full_machine_is_refused_and_holds_no_port() {
    let rig = StartRig::new("no-free-room");
    // A 60 GiB machine with 2 GiB available: nothing is left beside the 2 GiB the machine keeps free.
    std::fs::write(rig.folder.path.join("meminfo"), meminfo(60, 2)).unwrap();
    let said = rig.answer(StartRig::payload(&["--model", SentArgs::MODEL], json!({"N_GPU_LAYERS": "32"})));
    assert_eq!(said["ok"], false, "{said}");
    assert_eq!(
        said["error"],
        "an engine that promises no memory has 0.0 GiB free on this machine beside what runs there and the cells still loading, 2.0 GiB kept free, less than the 1.0 GiB such an engine is given at least — this start is refused (issue #316)"
    );
    let refused = Value::Object(rig.cells.table.startup(CELL));
    assert_eq!((refused["phase"].clone(), refused["error"].clone()), (json!("error"), said["error"].clone()), "{refused}");
    assert_eq!(rig.cells.table.find(CELL).and_then(|cell| cell.port()), None, "negative: a refused start holds no port");
    // With 4 GiB available the machine has 2 GiB free beside its reserve: the start goes on, held to them.
    std::fs::write(rig.folder.path.join("meminfo"), meminfo(60, 4)).unwrap();
    let said = rig.answer(StartRig::payload(&["--model", SentArgs::MODEL], json!({"N_GPU_LAYERS": "32"})));
    assert_eq!(said["ok"], true, "negative: room enough is taken: {said}");
}

#[test]
fn a_draft_the_command_loads_is_asked_fetched_counted_and_reported() {
    let rig = StartRig::new("draft-loaded");
    let args = ["--model", SentArgs::MODEL, "--spec-type", "draft-mtp", "--model-draft", SentArgs::DRAFT];
    let ended = rig.start(&args, json!({"SPEC_TYPE": "draft-mtp", "SPEC_DRAFT_MODEL_FILE": DRAFT}));
    assert_eq!(
        rig.asked(),
        [MODEL, DRAFT],
        "the command loads the draft: the cache keeper must hold it for this start from its first byte, or another start's trim takes it half copied"
    );
    assert_eq!(
        rig.fetched(),
        [MODEL, DRAFT],
        "the command reads the draft from this machine's disk, so it is copied from the controller"
    );
    assert_eq!(
        ended["modelBytes"], 1300,
        "the server reads the model and the draft as it loads: the board counts its reading against both"
    );
    let written = rig.written();
    assert_eq!(
        written["runtime"]["specPath"],
        rig.copy_of(DRAFT),
        "the cell names the draft it reads: the purge spares it while the cell runs, and the board says the cell drafts"
    );
    assert_eq!(
        StartRig::after(&written, "--model-draft"),
        rig.copy_of(DRAFT),
        "the copy made is the file the command reads, not just a file on the disk"
    );
}

#[test]
fn a_draft_switched_off_is_neither_asked_nor_fetched_nor_counted_nor_reported() {
    let rig = StartRig::new("draft-off");
    // What the controller sends for a cell whose speculation is switched off: SPEC_TYPE "none" with the draft still named, and no --model-draft
    // (rust/crates/admin/src/fleet/start.rs, a_start_whose_speculation_is_switched_off_sends_no_draft).
    let ended = rig.start(&["--model", SentArgs::MODEL], json!({"SPEC_TYPE": "none", "SPEC_DRAFT_MODEL_FILE": DRAFT}));
    assert_eq!(
        rig.asked(),
        [MODEL],
        "a draft the command does not load is no file of this start: the cache keeper is not told to keep it"
    );
    assert_eq!(
        rig.fetched(),
        [MODEL],
        "nor is it copied: a big draft is gigabytes of disk and minutes of start for a file the cell never reads"
    );
    assert_eq!(
        ended["modelBytes"], 1000,
        "nor counted: the board would measure the cell's loading against a file it never reads, and the bar would stop short"
    );
    let runtime = &rig.written()["runtime"];
    assert_eq!(
        runtime["specPath"], "",
        "nor reported: the cell runs no draft, and a path here would spare a copy from the purge and say on the board that it drafts"
    );
    assert_eq!(
        runtime["specType"], "none",
        "the type stays the operator's word: speculation is off, and the board reads none with no path as no draft"
    );
}

#[test]
fn a_projector_the_command_loads_is_asked_fetched_counted_and_reported() {
    let rig = StartRig::new("projector-loaded");
    let ended = rig.start(&["--model", SentArgs::MODEL, "--mmproj", SentArgs::PROJECTOR], json!({"MMPROJ_FILE": PROJECTOR}));
    assert_eq!(
        rig.asked(),
        [MODEL, PROJECTOR],
        "the command loads the projector: the cache keeper must hold it for this start, as it holds the model"
    );
    assert_eq!(rig.fetched(), [MODEL, PROJECTOR], "the command reads the projector from this machine's disk, so it is copied");
    assert_eq!(ended["modelBytes"], 1070, "the server reads the model and the projector as it loads: the board counts both");
    let written = rig.written();
    assert_eq!(
        written["runtime"]["mmprojPath"],
        rig.copy_of(PROJECTOR),
        "the cell names the projector it reads: the purge spares it while the cell runs"
    );
    assert_eq!(
        StartRig::after(&written, "--mmproj"),
        rig.copy_of(PROJECTOR),
        "the copy made is the file the command reads, not just a file on the disk"
    );
}

#[test]
fn a_projector_the_command_does_not_load_is_left_alone() {
    let rig = StartRig::new("projector-unloaded");
    // No controller sends this today (its builder writes --mmproj whenever the config names a projector), and the rule is the draft's: the command decides.
    let ended = rig.start(&["--model", SentArgs::MODEL], json!({"MMPROJ_FILE": PROJECTOR}));
    assert_eq!(
        rig.asked(),
        [MODEL],
        "the command reads no projector: the config naming one makes it no file of this start, and the cache keeper is not told to keep it"
    );
    assert_eq!(rig.fetched(), [MODEL], "nor is it copied: bytes on the disk that the cell never reads");
    assert_eq!(ended["modelBytes"], 1000, "nor counted: the server reads the model alone as it loads");
    assert_eq!(
        rig.written()["runtime"]["mmprojPath"],
        "",
        "nor reported: a path here would spare the copy from the purge and say the cell sees pictures"
    );
}

#[test]
fn a_start_with_no_free_port_is_refused_and_its_cell_says_why() {
    let rig = StartRig::new("no-port");
    let other = rig.cells.table.at("c0a1b2c3e");
    rig.cells.table.hold(&other, Some(PORT));
    let payload = json!({"cellId": CELL, "ports": {"base": PORT, "upper": PORT}, "modelPath": MODEL, "args": ["--port", "{{PORT}}", "-m", SentArgs::MODEL], "config": {}, "cacheModels": false});
    let refused = Cells::start(&rig.cells, payload.as_object().unwrap().clone()).unwrap_err();
    assert_eq!(refused.status, 409, "{}", refused.message);
    assert!(refused.message.contains("no free port"), "{}", refused.message);
    let said = rig.cells.table.startup(CELL);
    assert_eq!(said["phase"], "error", "the cell says it did not start: {said:?}");
    assert!(said["error"].as_str().unwrap().contains("no free port"), "and why: {said:?}");
    assert_eq!(rig.cells.table.find(CELL).and_then(|cell| cell.port()), None, "negative: a refused start holds no port");
    assert_eq!(other.port(), Some(PORT), "negative: nor takes the other cell's");
}

#[test]
fn a_failed_group_start_cannot_remove_another_assembly_s_copy() {
    let rig = StartRig::new("shared-copy-repair");
    let other_id = "c22102";
    let shelf = &rig.cells.work_keeper;
    let work = rig.folder.path.join("work");
    shelf.set_work(&json!(work), &Value::Null).unwrap();
    let copy = work.join(MODEL);
    std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
    std::fs::write(&copy, b"shared copy").unwrap();
    rig.cells.work_models.downloaded.add(&copy);
    for id in [CELL, other_id] {
        shelf.hold(id, &[MODEL.to_string()]).unwrap();
    }
    let failed = rig.cells.table.at(CELL);
    rig.cells.table.hold(&failed, Some(PORT));
    let launch = LlamaLaunch {
        cells: Arc::clone(&rig.cells),
        id: CELL.to_string(),
        port: PORT,
        cell: failed,
        binary: String::new(),
        config: Map::new(),
        model: MODEL.to_string(),
        mmproj: String::new(),
        spec: String::new(),
        cache_models: true,
        quiet_check: false,
        work: true,
        args: sent(&["-m", SentArgs::MODEL]),
        hints: None,
        environment: Map::new(),
        name: String::new(),
        runner: String::new(),
    };
    let fetched = Fetched {
        model: copy.display().to_string(),
        mmproj: String::new(),
        spec: String::new(),
        said: crate::models::Told::default(),
    };
    let error = json!({"ok": false, "error": "unexpected end of file"});
    let log = rig.folder.path.join("failed.log");
    assert!(matches!(launch.after_corruption(&fetched, &error, &log), Some(None)));
    assert!(rig.cells.table.startup(CELL)["error"].as_str().unwrap().contains("assembly c22102 holds this copy"));

    let other = rig.cells.table.at(other_id);
    let pid = i64::from(std::process::id());
    other.process.adopt(pid, json!({"modelPath": copy}).as_object().unwrap().clone(), None, 0, None, None);
    assert_eq!(shelf.let_go(other_id), Some(true));
    assert!(matches!(launch.after_corruption(&fetched, &error, &log), Some(None)));
    assert!(rig.cells.table.startup(CELL)["error"].as_str().unwrap().contains("assembly c22102 is using this copy"));
    assert_eq!(other.process.status()["pid"], pid, "the other process still runs");
    assert_eq!(std::fs::read(&copy).unwrap(), b"shared copy");
    assert!(rig.fetched().is_empty(), "the refused repair did not overwrite the copy");
}

/// Issue #229: a start that names a version of llama.cpp's package (`engineHome`) runs that version's server or none — one the machine
/// does not have whole is refused in words before a port is leased, never started on the build of before in its place.
#[test]
fn a_start_on_a_version_the_machine_does_not_have_whole_is_refused_and_holds_no_port() {
    let rig = StartRig::new("version-refused");
    let folder = rig.folder.path.join("engines/llama-server/v1.1.0");
    std::fs::create_dir_all(&folder).unwrap();
    let mut payload = StartRig::payload(&["--port", "{{PORT}}", "-m", SentArgs::MODEL], json!({}));
    payload["engineHome"] = json!(folder.display().to_string());
    let refused = Cells::start(&rig.cells, payload.as_object().unwrap().clone()).unwrap_err();
    assert!(refused.message.contains("is not installed whole on this machine"), "{}", refused.message);
    assert_eq!(rig.cells.table.find(CELL).and_then(|cell| cell.port()), None, "negative: a refused start holds no port");
    crate::runtimes::installs::EngineShelf::write_mark(&folder, &json!({"state": "installed"})).unwrap();
    let refused = Cells::start(&rig.cells, payload.as_object().unwrap().clone()).unwrap_err();
    assert!(
        refused.message.contains("its build does not"),
        "a mark of a whole install with no server under it: {}",
        refused.message
    );
    let server = folder.join("build/bin/llama-server");
    std::fs::create_dir_all(server.parent().unwrap()).unwrap();
    std::fs::write(&server, "").unwrap();
    let taken = rig.answer(payload);
    assert_eq!(taken["ok"], true, "the version whole, its server there: the start is taken {taken}");
}

/// Issue #229: PrismML's start on a version of its package (`engineHome`) runs that version's release or none — one the machine does not
/// have whole is refused in words before a port is leased, never started on the runtime of before in its place.
#[test]
fn a_prism_start_on_a_version_the_machine_does_not_have_whole_is_refused_and_holds_no_port() {
    let rig = StartRig::new("prism-version-refused");
    let folder = rig.folder.path.join("engines/prism/prism-b10743-adfffbe");
    std::fs::create_dir_all(&folder).unwrap();
    let mut payload = StartRig::payload(&["--port", "{{PORT}}", "-m", SentArgs::MODEL], json!({"RUNNER": "prism"}));
    payload["engineHome"] = json!(folder.display().to_string());
    let refused = Cells::start(&rig.cells, payload.as_object().unwrap().clone()).unwrap_err();
    assert!(refused.message.contains("is not installed whole on this machine"), "{}", refused.message);
    assert_eq!(rig.cells.table.find(CELL).and_then(|cell| cell.port()), None, "negative: a refused start holds no port");
}

/// Issue #322: a fork of llama.cpp added by link (`RUNNER` names its package) starts as llama.cpp's own server does, from the version
/// folder the start names, laid out as llama.cpp's tree — or not at all: a start that names no version, or one the machine does not have
/// whole, is refused in words before a port is leased; before #322 every such start was «unknown native runner».
#[test]
fn a_fork_added_by_link_starts_from_its_version_s_tree_or_not_at_all() {
    let rig = StartRig::new("fork-version");
    let config = json!({"RUNNER": "sierra-fork"});
    let none = Cells::start(
        &rig.cells,
        StartRig::payload(&["--port", "{{PORT}}", "-m", SentArgs::MODEL], config.clone()).as_object().unwrap().clone(),
    )
    .unwrap_err();
    assert_eq!(none.message, "unknown native runner: sierra-fork", "no version named: no build of it here, said as before");
    let folder = rig.folder.path.join("engines/sierra-fork/v1");
    std::fs::create_dir_all(&folder).unwrap();
    let mut payload = StartRig::payload(&["--port", "{{PORT}}", "-m", SentArgs::MODEL], config);
    payload["engineHome"] = json!(folder.display().to_string());
    let refused = Cells::start(&rig.cells, payload.as_object().unwrap().clone()).unwrap_err();
    assert!(refused.message.contains("is not installed whole on this machine"), "{}", refused.message);
    assert_eq!(rig.cells.table.find(CELL).and_then(|cell| cell.port()), None, "negative: a refused start holds no port");
    crate::runtimes::installs::EngineShelf::write_mark(&folder, &json!({"state": "installed"})).unwrap();
    let server = folder.join("build/bin/llama-server");
    std::fs::create_dir_all(server.parent().unwrap()).unwrap();
    std::fs::write(&server, "").unwrap();
    let taken = rig.answer(payload);
    assert_eq!(taken["ok"], true, "the version whole, llama.cpp's server in its tree: the start is taken {taken}");
    let mut sneaky = StartRig::payload(&["--port", "{{PORT}}", "-m", SentArgs::MODEL], json!({"RUNNER": "../llama-server"}));
    sneaky["engineHome"] = json!(folder.display().to_string());
    let refused = Cells::start(&rig.cells, sneaky.as_object().unwrap().clone()).unwrap_err();
    assert!(refused.message.contains("names no engine's folder"), "negative: an id past its folder: {}", refused.message);
}
