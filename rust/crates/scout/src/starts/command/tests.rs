//! A command cell's start, whole, on a machine of the test's own (hand-made disks, no tools, a controller that serves one model file): the
//! environment its process starts with says where its line finds the models (`ModelsRoot`, issue #228) — the folder its file came to here,
//! or, for a start that names no file, the library of this machine. What the scout set is read off the launch it keeps (`extraEnv`), so the
//! test's own environment cannot answer for it; the process's log shows the process got it.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::CommandStart;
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
use rules::LibraryMark;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The cell the tests start, and the one port its range offers it.
const CELL: &str = "c22105";
const PORT: i64 = 22105;
/// The one model file the controller serves.
const MODEL: &str = "m/a/Q4/model.gguf";
/// The line the cell runs: it says the root it was given, and ends.
const LINE: &str = "printf 'root=%s\\n' \"${LLAMA_MODELS_DIR-}\"";

#[test]
fn exec_goes_only_when_it_is_the_first_word() {
    assert_eq!(CommandStart::without_exec("  exec  python3 x.py "), "python3 x.py");
    assert_eq!(CommandStart::without_exec("execute y"), "execute y");
    assert_eq!(CommandStart::without_exec("exec"), "exec");
}

/// One machine of the test's own, with a controller that serves the model file.
struct CommandRig {
    folder: TestFolder,
    _controller: StandIn,
    cells: Arc<Cells>,
}

impl CommandRig {
    fn new(name: &str) -> Self {
        let controller = StandIn::serving(|head| {
            let target = head.split_whitespace().nth(1).unwrap_or_default();
            match target.split_once("path=") {
                Some((_, asked)) if asked == MODEL => StandIn::answer("200 OK", b"GGUF model"),
                _ => StandIn::answer("404 Not Found", b"nothing here"),
            }
        });
        Self::with_controller(name, controller)
    }

    /// The same, with a controller that serves what this test asks of it.
    fn with_controller(name: &str, controller: StandIn) -> Self {
        let folder = TestFolder::new(&format!("command-start-{name}"));
        let said = json!({"modelsBasePath": folder.path.join("cache"), "controllerUrl": controller.address()});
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
        Self { folder, _controller: controller, cells: Arc::new(cells) }
    }

    /// The library of this machine, named as the operator names it: with the caravan's mark at its top, or a bare folder — a share that
    /// is not mounted leaves just that.
    fn library(&self, marked: bool) -> PathBuf {
        let library = self.folder.path.join("library");
        std::fs::create_dir_all(&library).unwrap();
        if marked {
            std::fs::write(library.join(LibraryMark::NAME), r#"{"role": "library"}"#).unwrap();
        }
        self.cells.models.off.set(false, Some(&library));
        library
    }

    /// Starts a command cell that names these model files, waits until its process is up, and says what the scout gave its environment
    /// beside the environment of its own, as the launch it keeps has it.
    fn started(&self, files: &[&str]) -> Value {
        self.started_as(LINE, files)
    }

    /// The same, for a start whose command — what the scout reads the launcher off — is `command`; its process runs the line above.
    fn started_as(&self, command: &str, files: &[&str]) -> Value {
        let payload = json!({"cellId": CELL, "ports": {"base": PORT, "upper": PORT}, "cellKind": "command", "command": command,
            "shellLine": LINE, "modelFiles": files, "config": {"MODEL_NAME": "voice"}, "cacheModels": false});
        let taken = Cells::start(&self.cells, payload.as_object().unwrap().clone()).unwrap();
        assert_eq!(taken["ok"], true, "the start is taken: {taken}");
        for _ in 0..1000 {
            let said = Value::Object(self.cells.table.startup(CELL));
            if !matches!(said["phase"].as_str(), Some("resolving" | "downloading" | "loading")) {
                assert_eq!(said["phase"], "running", "the start went all the way to its process: {said}");
                return self.cells.table.at(CELL).process.launch_spec().unwrap()["extraEnv"].clone();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the start did not end in 10 s: {:?}", self.cells.table.startup(CELL));
    }

    /// Whether the cell's process said `line`, within a few seconds of its start.
    fn printed(&self, line: &str) -> bool {
        for _ in 0..500 {
            let log = self.cells.log(Some(CELL), Some("20"), "");
            if log["lines"].as_array().is_some_and(|lines| lines.iter().any(|said| said == line)) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
}

/// Issue #228: a start of whisper or translate may name no model file, so the start used to export no root at all, and their models fell
/// back to a folder of the machine's home — a second copy of the model beside the library's. A start that names no file is given the
/// library of its machine now, by the same rule for every such start: nothing in it names an engine.
#[test]
fn a_command_that_names_no_model_file_starts_with_the_library_of_its_machine() {
    let rig = CommandRig::new("library");
    let library = rig.library(true);
    let root = library.display().to_string();
    let env = rig.started(&[]);
    assert_eq!(env["LLAMA_MODELS_DIR"], json!(root), "negative: not left to the folder its line falls back to: {env}");
    assert!(rig.printed(&format!("root={root}")), "the process starts with it: {:?}", rig.cells.log(Some(CELL), None, ""));
}

/// Issue #436: the scout gives no launcher a switch off the hub, whatever line was saved — a line of NLLB's of before #228 among them.
/// Whisper's and NLLB's launchers and servers set them themselves (engines/whisper/run_whisper.sh, engines/translate/run_translate.sh,
/// each server's `load`), and the controller's line says them for every engine whose package says how it takes its model. Until #436
/// this scout added them to those two launchers.
#[test]
fn the_scout_gives_no_launcher_a_switch_off_the_hub() {
    for (name, command) in [
        (
            "offline-translate",
            "env HUGGINGFACE_HUB_CACHE=/m/translate bash $HOME/run_translate.sh \"$PORT\" facebook/nllb eng_Latn rus_Cyrl",
        ),
        ("offline-whisper", "bash \"$HOME/run_whisper.sh\" \"$PORT\" large-v3 x"),
    ] {
        let rig = CommandRig::new(name);
        let env = rig.started_as(command, &[]);
        for word in ["HF_HUB_OFFLINE", "TRANSFORMERS_OFFLINE"] {
            assert!(env.get(word).is_none(), "{name}: no {word} from the scout: {env}");
        }
        assert!(env.get("CARAVAN_CELL_SCRATCH").is_some(), "{name}: and the rest of what a start exports is there: {env}");
    }
}

#[test]
fn a_command_on_a_machine_with_no_library_or_one_not_mounted_keeps_the_root_its_line_names() {
    let rig = CommandRig::new("no-library");
    let env = rig.started(&[]);
    assert!(env.get("LLAMA_MODELS_DIR").is_none(), "no library known here: nothing made up, the line keeps its fallback: {env}");
    assert!(env.get("CARAVAN_CELL_SCRATCH").is_some(), "and the rest of what a start exports is there: {env}");
    let rig = CommandRig::new("library-away");
    rig.library(false);
    let env = rig.started(&[]);
    assert!(env.get("LLAMA_MODELS_DIR").is_none(), "a library with no mark now is a share not mounted: not a root: {env}");
}

#[test]
fn a_command_with_a_model_file_reads_under_the_folder_its_file_came_to_and_not_the_library() {
    let rig = CommandRig::new("with-file");
    rig.library(true);
    let env = rig.started(&[MODEL]);
    let cache = rig.folder.path.join("cache").display().to_string();
    assert_eq!(env["LLAMA_MODELS_DIR"], json!(cache), "its file came to the cache, and the line finds it there: {env}");
}

/// Issue #262: a command cell's copy (a Strata cell is one) said each file's own size, so the bar fell back at every part's turn and
/// counted that part alone. The bar counts the WHOLE volume the start brings — every part of the split model and the draft — as a llama
/// cell's does. The draft's copy is held so the record stands at the second part's last word: the whole over both parts' bytes, not the
/// second part's own size.
#[test]
fn a_command_start_says_the_whole_volume_it_brings_not_the_file_it_is_on() {
    let s1 = "org/s/q4/s-00001-of-00002.gguf";
    let s2 = "org/s/q4/s-00002-of-00002.gguf";
    let draft = "org/s/q4/draft.gguf";
    let gate = Arc::new(AtomicBool::new(false));
    let held = Arc::clone(&gate);
    let controller = StandIn::serving(move |head| {
        let target = head.split_whitespace().nth(1).unwrap_or_default();
        let asked = target.split_once("path=").map_or("", |(_, path)| path);
        let body: &[u8] = match asked {
            a if a == s1 => b"aaaa",
            a if a == s2 => b"bbbb",
            a if a == draft => b"mm",
            _ => return StandIn::answer("404 Not Found", b"nothing here"),
        };
        // A size probe asks a length, not the file (issue #262): answered at once, even for the draft whose copy is held.
        if head.contains("Range: bytes=0-0") {
            let mut out = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Length: 1\r\nContent-Range: bytes 0-0/{}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes();
            out.push(b'x');
            return out;
        }
        if asked == draft {
            // Hold the draft's copy so the record stands at the second part's last word. Bounded: a failed assertion must not hang the server.
            for _ in 0..10_000 {
                if held.load(Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        StandIn::answer("200 OK", body)
    });
    let rig = CommandRig::with_controller("whole-copy", controller);
    let payload = json!({"cellId": CELL, "ports": {"base": PORT, "upper": PORT}, "cellKind": "command", "command": LINE,
        "shellLine": LINE, "modelFiles": [s1, draft], "config": {"MODEL_NAME": "voice"}, "cacheModels": true});
    let taken = Cells::start(&rig.cells, payload.as_object().unwrap().clone()).unwrap();
    assert_eq!(taken["ok"], true, "the start is taken: {taken}");
    let mut said = Value::Object(rig.cells.table.startup(CELL));
    for _ in 0..1000 {
        if said["downloadingFile"].as_str().is_some_and(|file| file.contains("s-00002")) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        said = Value::Object(rig.cells.table.startup(CELL));
    }
    assert!(
        said["downloadingFile"].as_str().is_some_and(|file| file.contains("s-00002")),
        "the copy reached the second part: {said}"
    );
    // The second part is four bytes: its last word lands at once. Give it a moment, then read the record the bar reads.
    for _ in 0..200 {
        if said["downloadedBytes"] == json!(8) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        said = Value::Object(rig.cells.table.startup(CELL));
    }
    assert_eq!(
        said["totalBytes"],
        json!(10),
        "the whole is the whole of every file the start brings — both parts and the draft — not the file it is on: {said}"
    );
    assert_eq!(
        said["downloadedBytes"],
        json!(8),
        "the first part's bytes stay counted when the copy moves to the second: {said}"
    );
    gate.store(true, Ordering::SeqCst);
    for _ in 0..1000 {
        if rig.cells.table.startup(CELL)["phase"] == json!("running") {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(rig.cells.table.startup(CELL)["phase"], json!("running"), "the start goes all the way to its process");
}
