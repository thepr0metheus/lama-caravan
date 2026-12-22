//! The versions on this machine's own folders: each laid by the test with its mark, as an agent's install leaves it (#715), listed,
//! weighed against the cells and the trial that run, and removed alone.

use super::*;
use crate::tests::TestFolder;
use std::path::PathBuf;
use std::time::Duration;

/// I-2 of the review of plan #715: the person removes every version of an engine, one by one, as step 6 removes an engine's three
/// versions and another's one. Each removal takes its version's folder and nothing else: the engine's folder stays, empty, and the list
/// names no version of it; a folder beside the versions that carries no mark is nobody's version, and stays.
#[test]
fn every_version_of_an_engine_removed_one_by_one_leaves_its_folder_and_what_is_no_version() {
    let test = TestFolder::new("install-remove-all");
    let installs = EngineInstalls::new(&test.path.join("engines"));
    let lay = |engine: &str, version: &str| {
        let folder = test.path.join("engines").join(engine).join(version);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("server"), "a program of the version").unwrap();
        EngineShelf::write_mark(&folder, &json!({"engine": engine, "version": version, "state": "installed"})).unwrap();
        folder
    };
    let three = ["v1", "v2", "v3"].map(|version| (version, lay("sample", version)));
    let one = lay("single", "1.0");
    let unmarked = test.path.join("engines/sample/owners-notes");
    std::fs::create_dir_all(&unmarked).unwrap();
    installs.look();
    let tags = |listing: &Value| -> Vec<String> {
        listing
            .as_array()
            .unwrap()
            .iter()
            .map(|row| format!("{}@{}", row["engine"].as_str().unwrap(), row["version"].as_str().unwrap()))
            .collect()
    };
    assert_eq!(tags(&installs.installed()), ["sample@v1", "sample@v2", "sample@v3", "single@1.0"]);
    for (version, folder) in &three {
        let removed = installs.uninstall("sample", version, &[], None).unwrap();
        assert_eq!(removed["removed"], json!(folder.display().to_string()));
        assert!(!folder.exists(), "{version}: its folder goes");
    }
    let removed = installs.uninstall("single", "1.0", &[], None).unwrap();
    assert_eq!(removed["installed"], json!([]), "the list said back names no version of either: {removed}");
    assert!(!one.exists());
    assert_eq!(installs.installed(), json!([]), "nor does the report's");
    let left = |engine: &str| -> Vec<String> {
        let entries = std::fs::read_dir(test.path.join("engines").join(engine)).unwrap();
        entries.map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect()
    };
    assert_eq!(left("sample"), ["owners-notes"], "the folder with no mark stands");
    assert!(left("single").is_empty(), "the engine's folder stays, empty: the removal takes the version alone");
    let refused = installs.uninstall("sample", "owners-notes", &[], None).unwrap_err();
    assert_eq!(refused.status, 409, "a folder with no mark is nobody's version: {}", refused.message);
    assert!(unmarked.is_dir());
    assert_eq!(installs.uninstall("sample", "v1", &[], None).unwrap_err().status, 404, "a version removed is no more");
}

#[test]
fn the_watch_looks_again_and_its_first_pass_looks_at_nothing() {
    let test = TestFolder::new("install-watch");
    let installs = Arc::new(EngineInstalls::new(&test.path.join("engines")));
    let folder = test.path.join("engines/sample/v1");
    std::fs::create_dir_all(&folder).unwrap();
    EngineShelf::write_mark(&folder, &json!({"engine": "sample", "version": "v1", "state": "installed"})).unwrap();
    EngineInstalls::watch(&installs, Duration::from_millis(400));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(installs.installed(), Value::Null, "the first look is the start's: the watch's first pass looks at nothing");
    for _ in 0..200 {
        if installs.installed() != Value::Null {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(installs.installed()[0]["version"], json!("v1"), "the next pass looks");
}

#[test]
fn a_cell_or_a_trial_on_a_version_keeps_it_and_a_folder_not_the_installers_is_left_alone() {
    let test = TestFolder::new("install-kept");
    let installs = EngineInstalls::new(&test.path.join("engines"));
    let folder = test.path.join("engines/sample/v1");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(test.path.join("engines/vllm/bin")).unwrap();
    installs.look();
    assert_eq!(installs.installed(), json!([]), "folders with no mark are nobody's versions");
    let refused = installs.uninstall("sample", "v1", &[], None).err().unwrap();
    assert_eq!((refused.status, refused.message.ends_with("is not the installer's: it is not removed here")), (409, true));
    EngineShelf::write_mark(&folder, &json!({"engine": "sample", "version": "v1", "state": "installed"})).unwrap();
    let cell = RunningCell {
        id: "c22007".to_string(),
        model: "held.gguf".to_string(),
        command_lines: vec![format!("{}/venv/bin/python server.py --port 22007", folder.display())],
    };
    let refused = installs.uninstall("sample", "v1", &[cell], None).err().unwrap();
    assert_eq!((refused.status, refused.message.as_str()), (409, "the cell c22007 (held.gguf) runs on sample@v1: stop it first"));
    let refused = installs.uninstall("sample", "v1", &[], Some("sample@v1")).err().unwrap();
    assert_eq!((refused.status, refused.message.as_str()), (409, "the trial of sample@v1 is running: it ends first"));
    assert!(folder.is_dir());
    let refused = installs.uninstall("..", "v1", &[], None).err().unwrap();
    assert_eq!(refused.status, 400, "a word that leaves the shelf");
}

#[test]
fn a_cell_runs_on_a_version_when_a_command_line_names_a_path_in_it() {
    let folder = PathBuf::from("/home/u/engines/sample/v1");
    let cell = |line: &str| RunningCell { id: "c1".to_string(), model: String::new(), command_lines: vec![line.to_string()] };
    for runs in [
        "/home/u/engines/sample/v1/venv/bin/python serve.py",
        "server --lib=/home/u/engines/sample/v1/lib",
        "env LD_LIBRARY_PATH=/usr/lib:/home/u/engines/sample/v1/lib server",
        "cd /home/u/engines/sample/v1",
        "server '/home/u/engines/sample/v1/bin/x'",
    ] {
        assert!(cell(runs).runs_in(&folder), "{runs}");
    }
    for stays in
        ["/home/u/engines/sample/v10/bin/x", "/home/u/engines/sample/v1.bak/x", "/home/u/engines/sample/v", "llama-server -m x"]
    {
        assert!(!cell(stays).runs_in(&folder), "{stays}");
    }
}

#[test]
fn the_running_cells_are_read_off_the_views_with_every_process_of_theirs() {
    let views = [
        json!({"id": "c1", "running": true, "pid": 10, "pids": [11, 12], "modelPath": "/lib/models/held.gguf"}),
        json!({"id": "c2", "running": false, "pid": 20}),
        json!({"id": "c3", "running": true, "pid": 30}),
    ];
    let cells = RunningCell::of_views(&views, |pid| format!("line of {pid}"));
    let read: Vec<(String, String, Vec<String>)> =
        cells.into_iter().map(|cell| (cell.id, cell.model, cell.command_lines)).collect();
    let lines = |pids: &[i64]| pids.iter().map(|pid| format!("line of {pid}")).collect::<Vec<_>>();
    assert_eq!(
        read,
        [("c1".to_string(), "held.gguf".to_string(), lines(&[10, 11, 12])), ("c3".to_string(), String::new(), lines(&[30]))],
        "a stopped cell runs on nothing; a cell with no model is named alone"
    );
}

/// A mark that says `installing` is always `interrupted` (#715, decision 9 of plan 21418): the scout installs nothing, so only an install
/// that stopped half-way — an agent's that left its mark — writes it, and the card offers to remove the version as any that does not run.
#[test]
fn a_mark_left_installing_is_interrupted_and_one_that_does_not_read_is_said_so() {
    let test = TestFolder::new("install-marks");
    let shelf = EngineShelf::new(test.path.join("engines"));
    for (version, mark) in [("v1", "{\"state\": \"installing\"}"), ("v2", "not json"), ("v3", "{\"state\": \"sideways\"}")] {
        let folder = shelf.folder("sample", version);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(EngineShelf::MARK), mark).unwrap();
    }
    for hidden in [shelf.folder("sample", ".v4"), test.path.join("engines/.cache/v1")] {
        std::fs::create_dir_all(&hidden).unwrap();
        std::fs::write(hidden.join(EngineShelf::MARK), "{\"state\": \"installed\"}").unwrap();
    }
    std::fs::write(test.path.join("engines/sample/v5"), "a file, not a folder").unwrap();
    shelf.look();
    let states: Vec<Value> = shelf.listing().as_array().unwrap().iter().map(|row| row["state"].clone()).collect();
    assert_eq!(states, [json!("interrupted"), json!("unreadable"), json!("unreadable")]);
}
