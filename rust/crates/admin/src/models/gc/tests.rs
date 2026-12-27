//! What may go from the models folder, and who holds a model while a move or a deletion asks.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::rename::left::LeftBehind;
use super::*;
use crate::store::topology::Topology;
use rules::CellId;

#[test]
fn the_parts_of_a_file_are_one_group() {
    assert_eq!(ModelGc::part_group("a/b-00001-of-00003.gguf"), "a/b-*-of-00003.gguf");
    assert_eq!(ModelGc::part_group("b-00002-of-00003.gguf"), "b-*-of-00003.gguf");
    assert_eq!(ModelGc::part_group("a/b.gguf"), "a/b.gguf");
}

#[test]
fn one_owner_is_said_once() {
    let mut found = References::default();
    found.add(Some(&json!("/a/b.gguf")), "h:1");
    found.add(Some(&json!("a/b.gguf")), "h:1");
    found.add(Some(&json!("a/b.gguf")), "h:2");
    found.add(Some(&json!(" ")), "h:3");
    assert_eq!(found.owners.get("a/b.gguf").unwrap(), &["h:1", "h:2"]);
    assert_eq!(found.refs.len(), 1);
}

/// The topology of the tests below: cells by `(host, port of before, config)` and machines by what they reported. A cell is kept as the
/// controller keeps a cell of before since 2026-11-07 (`SlotsByCell`): under `c<port>`, with no port; a report that names a node by its
/// port alone is a scout's of before, which names that cell the same (`ServerCells::node_cell`).
pub(super) fn topology(app: &App, cells: &[(&str, i64, Value)], hosts: Value) {
    let slots: Map<String, Value> = cells
        .iter()
        .map(|(host, port, config)| {
            let id = CellId::of_port(*port);
            (id.clone(), json!({"id": id, "hostId": host, "config": config}))
        })
        .collect();
    app.admin.saving(|doc| doc.insert("topology".to_string(), json!({"serverSlots": slots, "hosts": hosts})));
}

pub(super) fn put(app: &App, rel: &str, bytes: &[u8]) -> PathBuf {
    let path = app.models_dir().join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}

pub(super) fn controller(name: &str) -> (crate::tests::TestFolder, std::sync::Arc<App>) {
    let folder = crate::tests::TestFolder::new(&format!("gc-{name}"));
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    (folder, app)
}

/// A clock that stands, so that "reported just now" stays so.
pub(super) fn controller_at(name: &str, now: u64) -> (crate::tests::TestFolder, std::sync::Arc<App>) {
    let folder = crate::tests::TestFolder::new(&format!("gc-{name}"));
    let app = crate::tests::TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(now));
    (folder, app)
}

/// The builds a rename would leave behind.
pub(super) fn cells(left: Option<LeftBehind>) -> Vec<String> {
    left.map(|left| left.cells).unwrap_or_default()
}

pub(super) fn refused(app: &App, files: Value) -> Option<(u16, String)> {
    ModelGc::of(app).delete(&json!({"files": files})).err().map(|error| (error.status, error.message))
}

#[test]
fn a_model_a_cell_names_is_not_deleted_nor_any_part_of_its_group() {
    let (_folder, app) = controller("named");
    let first = put(&app, "R/r-00001-of-00002.gguf", b"1");
    let second = put(&app, "R/r-00002-of-00002.gguf", b"2");
    let plain = put(&app, "C/c.gguf", b"3");
    topology(
        &app,
        &[("box", 1, json!({"MODEL_FILE": "R/r-00002-of-00002.gguf"})), ("box", 2, json!({"MMPROJ_FILE": "C/c.gguf"}))],
        json!({}),
    );
    for rel in ["R/r-00001-of-00002.gguf", "R/r-00002-of-00002.gguf", "C/c.gguf"] {
        let (status, words) = refused(&app, json!([rel])).unwrap();
        assert_eq!(status, 409, "{rel}");
        assert!(words.contains("referenced"), "{words}");
    }
    assert!(first.exists() && second.exists() && plain.exists());
}

#[test]
fn another_spelling_of_a_named_model_is_refused_as_it_is() {
    let (_folder, app) = controller("spelled");
    let model = put(&app, "R/r.gguf", b"1");
    let part = put(&app, "S/s-00001-of-00002.gguf", b"2");
    put(&app, "S/s-00002-of-00002.gguf", b"3");
    let folder = put(&app, "faster-whisper-large-v3/Systran/default/model.bin", b"4");
    topology(
        &app,
        &[
            ("box", 1, json!({"MODEL_FILE": "R/r.gguf"})),
            ("box", 2, json!({"MODEL_FILE": "S/s-00002-of-00002.gguf"})),
            ("box", 3, json!({"RUNNER": "whisper"})),
        ],
        json!({}),
    );
    for rel in [
        "R/../R/r.gguf",
        "./R/r.gguf",
        "R//r.gguf",
        "/R/r.gguf",
        " R/r.gguf ",
        "none/../R/r.gguf",
        "S/../S/s-00001-of-00002.gguf",
        "./S/s-00001-of-00002.gguf",
        "faster-whisper-large-v3/Systran/default/",
    ] {
        assert_eq!(refused(&app, json!([rel])).map(|said| said.0), Some(409), "{rel}");
    }
    assert!(model.exists() && part.exists() && folder.exists());
}

/// The spellings of a path a build starts by as it does by `rel` itself (#763).
pub(in crate::models) fn spellings(rel: &str) -> [String; 3] {
    let (first, rest) = rel.split_once('/').unwrap();
    [format!("./{rel}"), format!("{first}//{rest}"), format!("{first}/none/../{rest}")]
}

/// Issue #763: a field may write the path of its file with more than its folders in it, and the build starts by it all the same. The file was
/// nobody's: a page offered to delete it. So were the other parts of its model, what lies in a folder named so, what a start finds beside it,
/// and the folder of an engine's table.
#[test]
fn a_file_is_named_by_whatever_spelling_a_field_writes_its_path_in() {
    let (_folder, app) = controller("spelled-in-a-field");
    let table = "Qwen4-35B-A3B-Strata/strata-engine/compact";
    let beside = format!("{table}/Qwen4-35B-A3B-PLE-Q4.gguf");
    let parts = ["S/a/s-00001-of-00002.gguf", "S/a/s-00002-of-00002.gguf"];
    for rel in ["M/a/x.gguf", parts[0], parts[1], "F/a/BF16/model.safetensors", "O/a/Q4/omni.gguf", "O/a/tts/tts.gguf", &beside] {
        put(&app, rel, b"weights");
    }
    let strata = format!("{table}/Qwen4-35B-A3B-Compact.strata");
    type Build = fn(&str) -> Value;
    let cases: [(&str, &str, Build); 6] = [
        ("M/a/x.gguf", "M/a/x.gguf", |path| json!({"MODEL_FILE": path})),
        ("M/a/x.gguf", "M/a/x.gguf", |path| json!({"MODEL_FILE": "N/n.gguf", "MMPROJ_FILE": path})),
        (parts[1], parts[0], |path| json!({"MODEL_FILE": path})),
        ("F/a/BF16", "F/a/BF16", |path| json!({"RUNNER": "vllm", "VLLM_MODEL": path})),
        ("O/a/tts/tts.gguf", "O/a/Q4/omni.gguf", |path| json!({"RUNNER": "minicpm-omni", "MODEL_FILE": path})),
        (&beside, &strata, |path| json!({"RUNNER": "strata", "MODEL_FILE": path})),
    ];
    for (asked, named, build) in cases {
        for path in spellings(named).into_iter().chain([named.to_string()]) {
            topology(&app, &[("box", 1, build(&path))], json!({}));
            assert_eq!(refused(&app, json!([asked])).map(|said| said.0), Some(409), "{asked}, named {path}");
            let mut rows = [json!({"path": asked})];
            ModelGc::of(&app).name_copies(rows.iter_mut());
            assert_eq!(rows[0]["referencedBy"], json!(["box:c1"]), "{asked}, named {path}");
        }
    }
    for (beside, why) in [
        ("../M/a/x.gguf", "a path that leads out of the library is none of its files"),
        ("M/../../M/a/x.gguf", "out of it and back"),
        ("M/a..b/../x.gguf", "another file"),
        ("M/a/../x.gguf", "a file of the folder above"),
        ("m/a/x.gguf", "letters are not touched"),
    ] {
        topology(&app, &[("box", 1, json!({"MODEL_FILE": beside}))], json!({}));
        let who = ModelGc::of(&app).losing(&Owners::of(&ModelGc::of(&app).references()), "M/a/x.gguf");
        assert!(who.is_empty(), "negative, {beside}: {why}");
    }
}

#[test]
fn only_a_model_can_be_deleted_and_only_when_it_was_asked_for_by_name() {
    let (_folder, app) = controller("kinds");
    let note = put(&app, "A/notes.txt", b"n");
    let folder_of_models = put(&app, "A/a.gguf", b"a");
    for files in [json!(null), json!([]), json!("A/a.gguf")] {
        assert!(refused(&app, files.clone()).unwrap().1.contains("non-empty list"), "{files}");
    }
    assert!(refused(&app, json!(["A/notes.txt"])).unwrap().1.contains("not a gguf"));
    assert!(refused(&app, json!(["A"])).unwrap().1.contains("not a gguf"), "a folder of GGUFs is no model of its own");
    assert!(note.exists() && folder_of_models.exists());
}

#[test]
fn what_nobody_names_goes_and_the_answer_says_what_went() {
    let (_folder, app) = controller("goes");
    let gguf = put(&app, "A/a.gguf", &vec![b'a'; 1 << 20]);
    let cache = put(&app, "whisper/models--x/blobs/one", &vec![b'b'; 1 << 20]);
    put(&app, "Keep/k.gguf", b"k");
    let said = ModelGc::of(&app).delete(&json!({"files": ["A/a.gguf", "gone.gguf", "whisper/models--x"]})).unwrap();
    assert_eq!(
        said,
        json!({"ok": true, "deleted": ["A/a.gguf", "whisper/models--x"], "freedGb": 0.0, "kept": [], "strata": [], "cells": [], "stopped": []}),
        "gone already is not said to be deleted; no machine keeps a Strata folder here, so the cascade is empty"
    );
    assert!(!gguf.exists() && !cache.parent().unwrap().parent().unwrap().exists());
    assert!(app.models_dir().join("Keep/k.gguf").exists());
}

/// Issue #259: the empty quant folder and the empty parents above it go with the last file, in the same deletion — not left for a later cleanup.
#[test]
fn deleting_the_last_file_takes_the_empty_folders_above_it() {
    let (_folder, app) = controller("prune-last");
    let root = app.models_dir();
    let file = put(&app, "M/a/Q/x.gguf", b"x");
    let said = ModelGc::of(&app).delete(&json!({"files": ["M/a/Q/x.gguf"]})).unwrap();
    assert_eq!(said["deleted"], json!(["M/a/Q/x.gguf"]));
    assert!(!file.exists());
    assert!(!root.join("M/a/Q").exists(), "the empty quant folder goes with its last file");
    assert!(!root.join("M/a").exists(), "the empty author folder goes too");
    assert!(!root.join("M").exists(), "the empty model folder goes too");
}

/// A folder that still holds a file is not empty and stays, whatever was deleted beside it.
#[test]
fn a_folder_that_still_holds_a_file_stays() {
    let (_folder, app) = controller("prune-keeps");
    let root = app.models_dir();
    put(&app, "M/a/Q/x.gguf", b"x");
    let keep = put(&app, "M/a/Q/y.gguf", b"y");
    ModelGc::of(&app).delete(&json!({"files": ["M/a/Q/x.gguf"]})).unwrap();
    assert!(keep.exists());
    assert!(root.join("M/a/Q").exists(), "a file is left: the folder stays");
    assert!(root.join("M/a").exists() && root.join("M").exists());
}

/// Empty is read by what the folder holds: a `.part` of an interrupted download is content, so the folder is not empty and stays.
#[test]
fn a_partial_left_in_the_folder_keeps_it() {
    let (_folder, app) = controller("prune-part");
    let root = app.models_dir();
    put(&app, "M/a/Q/x.gguf", b"x");
    let part = put(&app, "M/a/Q/y.gguf.part", b"partial");
    ModelGc::of(&app).delete(&json!({"files": ["M/a/Q/x.gguf"]})).unwrap();
    assert!(part.exists());
    assert!(root.join("M/a/Q").exists(), "a .part is content: the folder is not empty");
}

/// Deleting a whole artifact folder takes the empty parent above it too, as a file's deletion does.
#[test]
fn deleting_a_whole_folder_takes_the_empty_parent_above_it() {
    let (_folder, app) = controller("prune-folder");
    let root = app.models_dir();
    put(&app, "whisper/models--x/blobs/one", b"w");
    ModelGc::of(&app).delete(&json!({"files": ["whisper/models--x"]})).unwrap();
    assert!(!root.join("whisper/models--x").exists());
    assert!(!root.join("whisper").exists(), "the empty parent goes with the folder");
}

/// The service-folder decision (issue #259): a folder a cell reads from keeps its referenced file — the GC refuses that file — so the folder
/// never empties through a deletion. Deleting an unreferenced sibling leaves the cell's file and the folder standing.
#[test]
fn a_folder_a_cell_reads_from_stays_while_its_file_is_named() {
    let (_folder, app) = controller("prune-referenced");
    let root = app.models_dir();
    put(&app, "M/a/default/mmproj.gguf", b"p");
    put(&app, "M/a/default/extra.gguf", b"e");
    topology(&app, &[("box", 1, json!({"MMPROJ_FILE": "M/a/default/mmproj.gguf"}))], json!({}));
    assert_eq!(refused(&app, json!(["M/a/default/mmproj.gguf"])).unwrap().0, 409);
    ModelGc::of(&app).delete(&json!({"files": ["M/a/default/extra.gguf"]})).unwrap();
    assert!(root.join("M/a/default/mmproj.gguf").exists());
    assert!(root.join("M/a/default").exists(), "the cell's file is still there: the folder stays");
}

#[test]
fn a_cell_is_taken_to_be_reading_unless_its_machine_says_otherwise() {
    let (_folder, app) = controller_at("running", 100_000);
    let now = 100_000;
    topology(
        &app,
        &[],
        json!({
            "box": {"lastSeen": now, "llamaNodes": [
                {"id": "c3f9a02b1", "port": 22001, "running": true},
                {"id": "c0badcafe", "running": false, "phase": "loading"},
                {"id": "c5e6f7a80", "running": false, "phase": "error"},
                {"id": "c22037", "port": 22044, "running": false, "phase": "downloading"},
                {"id": "c1a2b3c4d", "running": false, "phase": "stopped"},
                {"port": 22031, "running": true},
            ]},
            "gone": {"lastSeen": now - 90_000, "llamaNodes": [{"id": "c22035", "running": false}]},
            "never": {"llamaNodes": []},
        }),
    );
    let asked: BTreeSet<String> = [
        "box:c3f9a02b1",
        "box:c0badcafe",
        "box:c5e6f7a80",
        "box:c22037",
        "box:c1a2b3c4d",
        "box:c22001",
        "box:c22034",
        "box:c22031",
        "box:22031",
        "box:?",
        "gone:c22035",
        "never:c22038",
        "nobody:c22036",
        "legacy",
    ]
    .iter()
    .map(|who| (*who).to_string())
    .collect();
    let busy: Vec<String> = ModelGc::of(&app).running_owners(asked).into_iter().collect();
    assert_eq!(
        busy,
        [
            "box:22031",
            "box:?",
            "box:c0badcafe",
            "box:c22031",
            "box:c22037",
            "box:c3f9a02b1",
            "gone:c22035",
            "legacy",
            "never:c22038",
            "nobody:c22036"
        ],
        "running or about to, found by its id whatever port it leased; a scout of before names its cell by its port; a report too old or \
         none at all, or a cell no id names: not known, and taken for yes"
    );
    let free = ["box:c5e6f7a80", "box:c1a2b3c4d", "box:c22001", "box:c22034"];
    assert!(
        free.iter().all(|who| !busy.contains(&(*who).to_string())),
        "negative: failed, stopped or not in its report is free — and a cell of before is not the one that leased its old port now"
    );
}

#[test]
fn who_holds_a_file_is_asked_by_its_group_and_named() {
    let (_folder, app) = controller_at("holders", 100_000);
    topology(
        &app,
        &[
            ("box", 22001, json!({"MODEL_FILE": "C/c.gguf"})),
            ("box", 22002, json!({"MODEL_FILE": "D/d-00001-of-00002.gguf"})),
            ("hotel", 22021, json!({"MODEL_FILE": "D/d-00001-of-00002.gguf"})),
            ("box", 22003, json!({"MODEL_FILE": "E/e.gguf"})),
        ],
        json!({"box": {"lastSeen": 100_000, "llamaNodes": [{"port": 22001, "running": true}, {"port": 22003, "running": false, "phase": "error"}]}}),
    );
    let gc = ModelGc::of(&app);
    let ask = |rel: &str| gc.holders(&[rel.to_string()]);
    assert_eq!(ask("C/c.gguf"), ["box:c22001"]);
    assert_eq!(ask("E/e.gguf"), Vec::<String>::new(), "its cell fell: the model may travel");
    assert_eq!(
        ask("D/d-00002-of-00002.gguf"),
        ["hotel:c22021"],
        "the other part; a machine with no report; a stopped cell does not hold it"
    );
    assert_eq!(ask("A/a.gguf"), Vec::<String>::new());
    assert_eq!(gc.holders(&[]), Vec::<String>::new());
}

#[test]
fn what_a_cell_names_counts_whichever_way_it_names_it() {
    let (_folder, app) = controller("names");
    let root = app.models_dir().to_string_lossy().into_owned();
    topology(
        &app,
        &[
            ("h", 1, json!({"MODEL_FILE": "/a/m.gguf", "MMPROJ_FILE": "a/p.gguf", "SPEC_DRAFT_MODEL_FILE": "a/d.gguf"})),
            ("h", 2, json!({"RUNNER": "vllm", "VLLM_MODEL": format!("{root}/ck/pt/")})),
            ("h", 3, json!({"RUNNER": "vllm", "VLLM_MODEL": "/elsewhere/ckpt"})),
            ("h", 4, json!({"RUNNER": "whisper"})),
            ("h", 5, json!({"RUNNER": "Whisper", "WHISPER_MODEL": "tiny"})),
            ("h", 6, json!({"RUNNER": "translate"})),
        ],
        json!({}),
    );
    let found = ModelGc::of(&app).references();
    let refs: Vec<&str> = found.refs.iter().map(String::as_str).collect();
    assert_eq!(
        refs,
        [
            "a/d.gguf",
            "a/m.gguf",
            "a/p.gguf",
            "ck/pt",
            "faster-whisper-large-v3/Systran/default",
            "faster-whisper-tiny/Systran/default",
            "nllb-200-distilled-600M/facebook/default",
        ],
        "a speech cell names its folder of the library, and no cache of before (#436)"
    );
    assert_eq!(found.owners["a/m.gguf"], ["h:c1"]);
}

/// Issue #436: a running whisper cell reads the folder of its size in the library, and its cache of before is no cell's: the clean-up lists
/// that cache whole, as a hub cache, among the models nobody names, and deletes it.
#[test]
fn a_whisper_cell_holds_its_library_folder_and_its_cache_of_before_goes() {
    let (_folder, app) = controller_at("whisper-repos", 100_000);
    let cases = [
        ("large-v3-turbo", "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default"),
        ("distil-large-v3", "faster-distil-whisper-large-v3/Systran/default"),
        ("small", "faster-whisper-small/Systran/default"),
    ];
    for (_, path) in cases {
        put(&app, &format!("{path}/model.bin"), b"model");
    }
    let caches = [
        "whisper/models--mobiuslabsgmbh--faster-whisper-large-v3-turbo",
        "whisper/models--Systran--faster-distil-whisper-large-v3",
        "whisper/models--Systran--faster-whisper-small",
    ];
    for path in caches {
        put(&app, &format!("{path}/blobs/one"), b"cache of before");
    }
    topology(
        &app,
        &[
            ("box", 1, json!({"RUNNER": "whisper", "WHISPER_MODEL": cases[0].0})),
            ("box", 2, json!({"RUNNER": "whisper", "WHISPER_MODEL": cases[1].0})),
            ("box", 3, json!({"RUNNER": "whisper", "WHISPER_MODEL": cases[2].0})),
        ],
        json!({"box": {"id": "box", "lastSeen": 100_000, "llamaNodes": [
            {"id": "c1", "running": true}, {"id": "c2", "running": true}, {"id": "c3", "running": true}
        ]}}),
    );
    let listing = ModelGc::of(&app).list_unused();
    let rows = listing["files"].as_array().unwrap();
    let row = |path: &str| rows.iter().find(|row| row["path"] == path).unwrap();
    for ((_, path), owner) in cases.into_iter().zip(["box:c1", "box:c2", "box:c3"]) {
        let model = row(path);
        assert_eq!((&model["kind"], &model["referenced"]), (&json!("table"), &json!(true)), "{path} was listed as free");
        assert_eq!(model["referencedBy"], json!([owner]));
        assert_eq!(model["readBy"], json!([owner]));
        assert_eq!(refused(&app, json!([path])).unwrap().0, 409);
        assert_eq!(std::fs::read(app.models_dir().join(path).join("model.bin")).unwrap(), b"model");
    }
    for path in caches {
        let cache = row(path);
        assert_eq!(
            (&cache["kind"], &cache["referenced"], &cache["referencedBy"]),
            (&json!("hf-cache"), &json!(false), &json!([])),
            "negative: {path} is no cell's"
        );
    }
    assert_eq!(listing["unusedCount"], json!(3));
    let said = ModelGc::of(&app).delete(&json!({"files": caches})).unwrap();
    assert_eq!(said["deleted"], json!(caches), "the clean-up deletes the caches of before whole");
    assert!(!app.models_dir().join("whisper").exists(), "and the empty folder above them");
}

/// Issue #437, finding 2: a Moonshine recognizer's folder holds `.ort` files no format names, and the clean-up's walk saw no model in it —
/// a folder nobody could free nor keep. Its package's table names it now: a cell's language holds its folder, another language's folder
/// is listed unused, each with its runner and its word.
#[test]
fn a_recognizer_s_folder_is_a_model_of_the_clean_up_and_a_cell_s_language_holds_it() {
    let (_folder, app) = controller_at("moonshine-folders", 100_000);
    let (korean, spanish) = ("tiny-ko/moonshine-ai/quantized", "small-streaming-es/moonshine-ai/quantized_26_08_24");
    for path in [korean, spanish] {
        put(&app, &format!("{path}/encoder_model.ort"), b"ort");
    }
    topology(
        &app,
        &[("box", 1, json!({"RUNNER": "moonshine", "MOONSHINE_MODEL": "ko"}))],
        json!({"box": {"id": "box", "lastSeen": 100_000, "llamaNodes": [{"id": "c1", "running": true}]}}),
    );
    let listing = ModelGc::of(&app).list_unused();
    let rows = listing["files"].as_array().unwrap();
    let row = |path: &str| rows.iter().find(|row| row["path"] == path).unwrap_or_else(|| panic!("{path}: no model of the walk"));
    let held = row(korean);
    assert_eq!((&held["kind"], &held["runner"], &held["word"]), (&json!("table"), &json!("moonshine"), &json!("ko")));
    assert_eq!((&held["referenced"], &held["readBy"]), (&json!(true), &json!(["box:c1"])));
    let free = row(spanish);
    assert_eq!((&free["referenced"], &free["word"]), (&json!(false), &json!("es")), "negative: no cell's language");
    assert_eq!(listing["unusedCount"], json!(1));
    assert_eq!(refused(&app, json!([korean])).unwrap().0, 409, "a live cell's recognizer is not deleted");
}

/// Issue #546, the finding of #529 (note 14705): a Strata cell names its Qwen4 build by the build's `.strata` file, inside the build's
/// folder, and the clean-up held a folder only where a cell named the folder itself — the build a running cell reads was listed unused,
/// and offered for deletion. A file of a table's folder is a part of its folder's model (`ModelTables::hold`): the cell that names it
/// holds the folder whole, which is not deleted apart from its assembly; the folder of a build no cell names stays free.
#[test]
fn a_qwen4_build_a_saved_cell_names_by_its_strata_file_is_held_whole() {
    let (_folder, app) = controller_at("qwen4-held", 100_000);
    let (compact, balanced) = ("Qwen4-35B-A3B-Strata/strata-engine/compact", "Qwen4-35B-A3B-Strata/strata-engine/balanced");
    for (build, name) in [(compact, "Compact"), (balanced, "Balanced")] {
        put(&app, &format!("{build}/Qwen4-35B-A3B-{name}.strata"), b"build");
        put(&app, &format!("{build}/Qwen4-35B-A3B-PLE-Q4.gguf"), b"GGUF");
    }
    topology(
        &app,
        &[("box", 1, json!({"RUNNER": "strata", "MODEL_FILE": format!("{compact}/Qwen4-35B-A3B-Compact.strata")}))],
        json!({"box": {"id": "box", "lastSeen": 100_000, "llamaNodes": [{"id": "c1", "running": true}]}}),
    );
    let listing = ModelGc::of(&app).list_unused();
    let rows = listing["files"].as_array().unwrap();
    let row = |path: &str| rows.iter().find(|row| row["path"] == path).unwrap_or_else(|| panic!("{path}: no model of the walk"));
    let held = row(compact);
    assert_eq!((&held["kind"], &held["runner"], &held["word"]), (&json!("table"), &json!("strata"), &json!("compact")));
    assert_eq!(
        (&held["referenced"], &held["referencedBy"], &held["readBy"]),
        (&json!(true), &json!(["box:c1"]), &json!(["box:c1"])),
        "the build its cell reads, whole"
    );
    assert_eq!(refused(&app, json!([compact])).unwrap().0, 409, "not deleted apart from its assembly");
    assert!(app.models_dir().join(compact).join("Qwen4-35B-A3B-Compact.strata").is_file());
    let free = row(balanced);
    assert_eq!((&free["referenced"], &free["referencedBy"]), (&json!(false), &json!([])), "negative: a build no cell names");
    assert_eq!(listing["unusedCount"], json!(1));
}

#[test]
fn the_list_says_of_each_model_who_names_it_and_who_reads_it() {
    let (_folder, app) = controller_at("list", 100_000);
    put(&app, "A/a.gguf", b"aa");
    put(&app, "B/b-00001-of-00002.gguf", b"b");
    put(&app, "B/b-00002-of-00002.gguf", b"bb");
    put(&app, "whisper/models--x/blobs/one", b"xxx");
    topology(
        &app,
        &[("box", 1, json!({"MODEL_FILE": "B/b-00002-of-00002.gguf"})), ("box", 2, json!({"MODEL_FILE": "whisper/models--x"}))],
        json!({"box": {"lastSeen": 100_000, "llamaNodes": [{"port": 1, "running": true}]}}),
    );
    let listing = ModelGc::of(&app).list_unused();
    let rows = listing["files"].as_array().unwrap();
    let row = |path: &str| rows.iter().find(|row| row["path"] == path).unwrap();
    assert_eq!(
        (&row("A/a.gguf")["referenced"], &row("A/a.gguf")["sizeBytes"], &row("A/a.gguf")["group"]),
        (&json!(false), &json!(2), &json!("A/a.gguf"))
    );
    let part = row("B/b-00001-of-00002.gguf");
    assert_eq!(
        (&part["referenced"], &part["referencedBy"], &part["readBy"]),
        (&json!(true), &json!(["box:c1"]), &json!(["box:c1"])),
        "by its sister"
    );
    assert_eq!(part["group"], json!("B/b-*-of-00002.gguf"));
    let cache = row("whisper/models--x");
    assert_eq!(
        (&cache["kind"], &cache["sizeBytes"], &cache["referencedBy"], &cache["readBy"]),
        (&json!("hf-cache"), &json!(3), &json!(["box:c2"]), &json!([])),
        "named, and stopped"
    );
    assert_eq!(listing["unusedCount"], json!(1));
    std::fs::remove_dir_all(app.models_dir()).unwrap();
    let none = ModelGc::of(&app).list_unused();
    assert_eq!(
        (&none["ok"], &none["error"], &none["files"]),
        (&json!(false), &json!("models dir not found"), &json!([])),
        "not an empty folder"
    );
}

/// Issue #787: the question before a folder goes said «1 model file» of one that held dozens. Its row says how many files the deletion erases, in its folders
/// too, hidden ones and the rest of a broken download among them. A folder that does not read to the end has no number, and that is not nought.
#[test]
fn the_row_of_a_folder_says_how_many_files_its_deletion_erases() {
    use crate::models::walk::Met;
    use std::os::unix::fs::PermissionsExt;
    let (_folder, app) = controller("folder-files");
    let (cache, checkpoint, empty) = ("whisper/models--x", "birch/maker/default", "whisper/models--y");
    for file in ["blobs/one", "blobs/two.incomplete", "refs/main", ".no_exist/a/b"] {
        put(&app, &format!("{cache}/{file}"), b"x");
    }
    for file in ["config.json", "model.safetensors", "sight/sight.onnx"] {
        put(&app, &format!("{checkpoint}/{file}"), b"{}");
    }
    put(&app, "A/a.gguf", b"a");
    std::fs::create_dir_all(app.models_dir().join(empty)).unwrap();
    std::fs::create_dir_all(app.models_dir().join(cache).join("snapshots/1")).unwrap();
    std::os::unix::fs::symlink("../../blobs/one", app.models_dir().join(cache).join("snapshots/1/model.bin")).unwrap();
    let said = |path: &str| {
        let listing = ModelGc::of(&app).list_unused();
        let row = listing["files"].as_array().unwrap().iter().find(|row| row["path"] == path).cloned();
        row.expect("a row of the list").get("files").cloned()
    };
    assert_eq!([said(cache), said(checkpoint), said(empty)], [Some(json!(4)), Some(json!(3)), Some(json!(0))]);
    assert_eq!(said("A/a.gguf"), None, "negative: a file is itself");
    let closed = app.models_dir().join(checkpoint).join("sight");
    let may = |mode: u32| std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(mode)).unwrap();
    may(0o000);
    let (is_closed, unread) = (std::fs::read_dir(&closed).is_err(), said(checkpoint));
    may(0o755);
    assert!(!is_closed || unread.is_none(), "a folder in it is closed: {unread:?}");
    let there = || Walker::files(&app.models_dir()).iter().filter(|(_, met)| *met == Met::File).count();
    let before = there();
    ModelGc::of(&app).delete(&json!({"files": [cache]})).unwrap();
    assert_eq!(before - there(), 4, "as many as its row said, and the rest is there");
}

#[test]
fn basalt_cleanup_respects_live_references_and_deletes_only_the_selected_pack() {
    let (_folder, app) = controller("basalt-cleanup");
    let rel = "model/owner/IQ1_S/model.basalt";
    let pack = put(&app, rel, b"basalt");
    let other = put(&app, "model/owner/IQ2_XS/model.basalt", b"other");
    topology(&app, &[("box", 1, json!({"RUNNER":"basalt","MODEL_FILE":rel}))], json!({}));
    assert_eq!(refused(&app, json!([rel])).unwrap().0, 409);
    assert!(pack.exists());
    topology(&app, &[], json!({}));
    ModelGc::of(&app).delete(&json!({"files":[rel]})).unwrap();
    assert!(!pack.exists());
    assert!(other.exists());
}

/// Issue #435: the clean-up lists and deletes the files of the formats the packages declare, and no other: an ending no package declares
/// is no model it may take, until a package says it.
#[test]
fn the_clean_up_takes_the_formats_the_packages_declare_and_no_other() {
    let (_folder, app) = controller("declared-format");
    let rel = "Tile-Model/owner/Q4/model.tile";
    let tile = put(&app, rel, b"tile");
    let listed =
        |app: &App| ModelGc::of(app).list_unused()["files"].as_array().unwrap().iter().any(|row| row["path"] == json!(rel));
    assert!(!listed(&app), "negative: no package declares the ending");
    assert_eq!(refused(&app, json!([rel])).map(|refusal| refusal.0), Some(400), "negative: and it is not deleted");
    assert!(tile.exists());
    let fork = crate::domain::runner::LINKED_FORK.replace("formats = [\"gguf\"]", "formats = [\"gguf\", \"tile\"]");
    app.runners.linked(vec![("sierra-fork".to_string(), fork)]);
    assert!(listed(&app), "a package declares it: an unused model of the library");
    ModelGc::of(&app).delete(&json!({"files": [rel]})).unwrap();
    assert!(!tile.exists());
    app.runners.linked(Vec::new());
}

/// Issue #722: the clean-up sees the files of an ending the operator added the same way it sees a package's format, and forgets them the
/// moment the word goes back — a file the rule stopped naming is nobody's model to delete, and the operator is not offered to delete it.
#[test]
fn the_clean_up_lists_an_ending_the_operator_added_only_while_the_word_stands() {
    let (_folder, app) = controller("spoken-ending-gc");
    let rel = "Hy4-Flash-Strata/strata-engine/Hy4-Flash-Vision.strata";
    let file = put(&app, rel, b"strata");
    let listed =
        |app: &App| ModelGc::of(app).list_unused()["files"].as_array().unwrap().iter().any(|row| row["path"] == json!(rel));
    assert!(!listed(&app), "negative: no word yet, and the file is not offered");
    app.runners.spoken(vec!["strata".to_string()]);
    assert!(listed(&app), "the word stands: an unused model of the library, of the ending it is");
    app.runners.spoken(Vec::new());
    assert_eq!(
        refused(&app, json!([rel])).map(|refusal| refusal.0),
        Some(400),
        "negative: the word back, and it is no longer deletable"
    );
    assert!(file.exists(), "and nothing went");
}

/// Issue #215: the files a runner declares are the files the GC keeps. A strata-ds set is five files the library keeps apart; the Engram
/// (103 GiB) and the meta a live cell reads are not unused, and the operator is not offered to delete them. What nobody names still goes.
#[test]
fn the_engram_and_meta_of_a_live_strata_ds_set_are_not_unused() {
    let (_folder, app) = controller_at("strata-ds-live", 100_000);
    let set =
        "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";
    let engram = "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ4_NL/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf";
    let meta = "DeepSeek-V4.1-Flash-1017-GGUF/unsloth/Q8_K_XL/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf";
    let draft = "DeepSeek-V4.1-Flash-1017-GGUF/unsloth/Q8_0/dspark-DeepSeek-V4.1-Flash-1017-Q8_0.gguf";
    let mmproj = "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/BF16/mmproj-DeepSeek-V4.1-Flash-1017-BF16.gguf";
    for rel in [set, engram, meta, draft, mmproj] {
        put(&app, rel, b"x");
    }
    let unused = put(&app, "Other/unused.gguf", b"y");
    topology(
        &app,
        &[(
            "box",
            22001,
            json!({
                "RUNNER": "strata-ds", "MODEL_FILE": set, "STRATA_ENGRAM_FILE": engram,
                "STRATA_META_FILE": meta, "SPEC_DRAFT_MODEL_FILE": draft, "MMPROJ_FILE": mmproj,
            }),
        )],
        json!({"box": {"lastSeen": 100_000, "llamaNodes": [{"port": 22001, "running": true}]}}),
    );
    let listing = ModelGc::of(&app).list_unused();
    let rows = listing["files"].as_array().unwrap();
    let row = |path: &str| rows.iter().find(|row| row["path"] == path).unwrap();
    for rel in [set, engram, meta, draft, mmproj] {
        assert_eq!(row(rel)["referenced"], json!(true), "{rel}: a live set reads it");
        assert_eq!(row(rel)["readBy"], json!(["box:c22001"]), "{rel}: the live cell reads it");
    }
    assert_eq!(row("Other/unused.gguf")["referenced"], json!(false), "what nobody names is still unused");
    assert_eq!(listing["unusedCount"], json!(1));
    for rel in [engram, meta] {
        assert_eq!(refused(&app, json!([rel])).unwrap().0, 409, "{rel}: the GC will not delete a live set's file");
    }
    assert!(unused.exists());
}

/// A stopped cell's files are counted as before: referenced, so the GC will not delete them, but not read — a move may travel them (issue #215).
#[test]
fn a_stopped_strata_ds_cell_still_names_its_files_but_does_not_read_them() {
    let (_folder, app) = controller_at("strata-ds-stopped", 100_000);
    let engram = "Set/IQ4_NL/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf";
    let meta = "Set/Q8_K_XL/m-00001-of-00009.gguf";
    put(&app, engram, b"e");
    put(&app, meta, b"m");
    topology(
        &app,
        &[(
            "box",
            22001,
            json!({
                "RUNNER": "strata-ds", "MODEL_FILE": "Set/IQ1_M/s-00001-of-00006.gguf",
                "STRATA_ENGRAM_FILE": engram, "STRATA_META_FILE": meta,
            }),
        )],
        json!({"box": {"lastSeen": 100_000, "llamaNodes": [{"port": 22001, "running": false, "phase": "stopped"}]}}),
    );
    let gc = ModelGc::of(&app);
    let listing = gc.list_unused();
    let rows = listing["files"].as_array().unwrap();
    let row = |path: &str| rows.iter().find(|row| row["path"] == path).unwrap();
    for rel in [engram, meta] {
        assert_eq!(row(rel)["referenced"], json!(true), "{rel}: a stopped cell still names it");
        assert_eq!(row(rel)["readBy"], json!([]), "{rel}: but does not read it");
    }
    assert_eq!(gc.holders(&[engram.to_string(), meta.to_string()]), Vec::<String>::new());
}

/// A runner with a declaration keeps exactly the files it declares: llama-server's three, as before (issue #215). Transcribe declares only
/// MODEL_FILE, so a leftover MMPROJ_FILE of its cell names nothing it reads: the declaration is knowledge, and it is trusted.
#[test]
fn a_runner_keeps_the_files_it_declares_and_no_others() {
    let (_folder, app) = controller("declared");
    put(&app, "L/model.gguf", b"1");
    put(&app, "L/mmproj.gguf", b"2");
    put(&app, "L/draft.gguf", b"3");
    put(&app, "T/asr.gguf", b"4");
    put(&app, "T/leftover.gguf", b"5");
    topology(
        &app,
        &[
            (
                "box",
                1,
                json!({"MODEL_FILE": "L/model.gguf", "MMPROJ_FILE": "L/mmproj.gguf", "SPEC_DRAFT_MODEL_FILE": "L/draft.gguf"}),
            ),
            ("box", 2, json!({"RUNNER": "transcribe", "MODEL_FILE": "T/asr.gguf", "MMPROJ_FILE": "T/leftover.gguf"})),
        ],
        json!({}),
    );
    let found = ModelGc::of(&app).references();
    for rel in ["L/model.gguf", "L/mmproj.gguf", "L/draft.gguf", "T/asr.gguf"] {
        assert!(found.refs.contains(rel), "{rel}: the runner declares it");
    }
    assert!(
        !found.refs.contains("T/leftover.gguf"),
        "transcribe declares only MODEL_FILE: its leftover MMPROJ_FILE names nothing it reads"
    );
}

/// Issue #215, the regression the declaration fix brought: a runner that declares no files was read as "reads none", and the MODEL_FILE a
/// live custom or voice-clone cell names looked unused — the Engram trap turned around, a live file offered for deletion. Silence is not
/// knowledge: the GC keeps the files the config names by the conservative stand-in's declaration, as it did before the declaration existed.
#[test]
fn a_live_cell_of_a_silent_runner_keeps_the_file_it_names() {
    let (_folder, app) = controller_at("silent-live", 100_000);
    put(&app, "C/custom.gguf", b"c");
    put(&app, "C/proj.gguf", b"p");
    put(&app, "V/voice.gguf", b"v");
    let unused = put(&app, "U/unused.gguf", b"u");
    topology(
        &app,
        &[
            (
                "box",
                22001,
                json!({"RUNNER": "custom", "COMMAND": "bash ~/run_custom.sh \"$PORT\"", "MODEL_FILE": "C/custom.gguf", "MMPROJ_FILE": "C/proj.gguf"}),
            ),
            ("box", 22002, json!({"RUNNER": "voice-clone", "TTS_ENGINE": "xtts", "MODEL_FILE": "V/voice.gguf"})),
        ],
        json!({"box": {"lastSeen": 100_000, "llamaNodes": [{"port": 22001, "running": true}, {"port": 22002, "running": true}]}}),
    );
    let listing = ModelGc::of(&app).list_unused();
    let rows = listing["files"].as_array().unwrap();
    let row = |path: &str| rows.iter().find(|row| row["path"] == path).unwrap();
    for (rel, who) in [("C/custom.gguf", "box:c22001"), ("C/proj.gguf", "box:c22001"), ("V/voice.gguf", "box:c22002")] {
        assert_eq!(
            row(rel)["referenced"],
            json!(true),
            "{rel}: a live cell names it, and the GC does not know the runner reads none"
        );
        assert_eq!(row(rel)["readBy"], json!([who]), "{rel}: the live cell reads it");
    }
    assert_eq!(row("U/unused.gguf")["referenced"], json!(false), "what nobody names is still unused");
    assert_eq!(listing["unusedCount"], json!(1));
    for rel in ["C/custom.gguf", "C/proj.gguf", "V/voice.gguf"] {
        assert_eq!(refused(&app, json!([rel])).unwrap().0, 409, "{rel}: the GC will not delete a live cell's file");
    }
    assert!(unused.exists());
}

/// The conservative keeping of a silent runner costs nothing where the config names no real file: whisper and translate keep their models in
/// folders of the library by their own rule, and a leftover MODEL_FILE pointing at nothing adds a reference to nothing — no row is drawn for
/// it, the folders are kept as before, and what nobody names still goes (issue #215), the caches of before among it (#436).
#[test]
fn a_silent_runners_leftover_model_file_of_no_file_keeps_nothing_and_breaks_nothing() {
    let (_folder, app) = controller("silent-cache");
    put(&app, "whisper/models--Systran--faster-whisper-large-v3/blobs/x", b"w");
    let direct = "faster-whisper-large-v3/Systran/default";
    put(&app, &format!("{direct}/model.bin"), b"w");
    put(&app, "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default/model.bin", b"unreferenced");
    put(&app, "translate/models--facebook--nllb-200-distilled-600M/blobs/y", b"t");
    // Issue #228: the library folder /hf downloads an NLLB checkpoint into is the translate cell's; its cache of before is no cell's (#436).
    let nllb = "nllb-200-distilled-600M/facebook/default";
    put(&app, &format!("{nllb}/pytorch_model.bin"), b"t");
    put(&app, "nllb-200-3.3B/facebook/default/pytorch_model.bin", b"unreferenced");
    put(&app, "U/unused.gguf", b"u");
    topology(
        &app,
        &[
            ("box", 1, json!({"RUNNER": "whisper", "MODEL_FILE": "ghost/absent.gguf"})),
            ("box", 2, json!({"RUNNER": "translate", "MODEL_FILE": "ghost/absent-too.gguf"})),
        ],
        json!({}),
    );
    let gc = ModelGc::of(&app);
    let found = gc.references();
    assert!(found.refs.contains("ghost/absent.gguf"), "the conservative declaration reads the leftover field");
    assert!(found.refs.contains("ghost/absent-too.gguf"), "the conservative declaration reads the leftover field");
    let listing = gc.list_unused();
    let rows = listing["files"].as_array().unwrap();
    assert!(
        !rows.iter().any(|row| row["path"].as_str().is_some_and(|path| path.starts_with("ghost/"))),
        "a reference to a file that is not there draws no row and keeps nothing"
    );
    let row = |path: &str| rows.iter().find(|row| row["path"] == path).unwrap();
    for rel in [direct, nllb] {
        assert_eq!(row(rel)["referenced"], json!(true), "{rel}: the cell names the folder");
        assert_eq!(refused(&app, json!([rel])).unwrap().0, 409);
    }
    for rel in ["whisper/models--Systran--faster-whisper-large-v3", "translate/models--facebook--nllb-200-distilled-600M"] {
        assert_eq!((&row(rel)["kind"], &row(rel)["referenced"]), (&json!("hf-cache"), &json!(false)), "negative: {rel}");
    }
    assert_eq!(
        (row(nllb)["kind"].as_str(), row(nllb)["runner"].as_str(), row(nllb)["group"].as_str()),
        (Some("table"), Some("translate"), Some(nllb)),
        "one row, the translator's"
    );
    assert_eq!(row("U/unused.gguf")["referenced"], json!(false));
    assert_eq!(row("faster-whisper-large-v3-turbo/mobiuslabsgmbh/default")["referenced"], json!(false));
    assert_eq!(row("nllb-200-3.3B/facebook/default")["referenced"], json!(false), "negative: a checkpoint no cell names");
    assert_eq!(listing["unusedCount"], json!(5));
}

/// GR00T reads two folders: the checkpoint and the backbone. The backbone is a file the runner declares beside its model, and the GC keeps it too (issue #215).
#[test]
fn a_gr00t_cells_backbone_is_named_beside_its_checkpoint() {
    let (_folder, app) = controller("gr00t");
    topology(
        &app,
        &[(
            "box",
            1,
            json!({"RUNNER": "gr00t", "MODEL_FILE": "Policy/author/BF16", "GR00T_BACKBONE": "Cosmos-Reason2-2B/nvidia/BF16"}),
        )],
        json!({}),
    );
    let found = ModelGc::of(&app).references();
    assert!(found.refs.contains("Policy/author/BF16"));
    assert!(
        found.refs.contains("Cosmos-Reason2-2B/nvidia/BF16"),
        "the backbone is a file the runner declares: the GC keeps it too"
    );
}

/// Issue #762: where a build leaves the field of the backbone empty, or has none, GR00T's line says the folder itself, and the start reads it.
/// The clean-up read the filled fields alone: it offered the backbone of a saved build as nobody's, and a rename took it from under that build.
#[test]
fn a_gr00t_cell_that_leaves_its_backbone_to_the_line_of_its_engine_names_it_too() {
    const BACKBONE: &str = "Cosmos-Reason2-2B/nvidia/BF16";
    let unsaid = json!({"RUNNER": "gr00t", "MODEL_FILE": "Policy/author/BF16"});
    let mut empty = unsaid.clone();
    empty["GR00T_BACKBONE"] = json!("");
    for config in [empty, unsaid] {
        let (_folder, app) = controller("gr00t-line");
        for folder in [BACKBONE, "Other-2B/nvidia/BF16"] {
            put(&app, &format!("{folder}/config.json"), b"{}");
            put(&app, &format!("{folder}/model.safetensors"), b"w");
        }
        topology(&app, &[("box", 1, config.clone())], json!({}));
        let gc = ModelGc::of(&app);
        let listing = gc.list_unused();
        let said: Vec<_> = listing["files"].as_array().unwrap().iter().map(|row| (&row["path"], &row["referencedBy"])).collect();
        let who = [(&json!(BACKBONE), &json!(["box:c1"])), (&json!("Other-2B/nvidia/BF16"), &json!([]))];
        assert_eq!(said, who, "{config}");
        assert_eq!(refused(&app, json!([BACKBONE])).map(|said| said.0), Some(409), "{config}");
        for from in [BACKBONE, "Cosmos-Reason2-2B/nvidia", "Cosmos-Reason2-2B"] {
            assert_eq!(
                cells(gc.left_behind(from, "Renamed-2B", &[])),
                ["box:c1"],
                "{from}: its line would say the old path, {config}"
            );
        }
        assert_eq!(gc.left_behind("Other-2B/nvidia/BF16", "Renamed-2B", &[]), None, "negative: {config}");
        assert_eq!(gc.left_behind("Policy/author/BF16", "Renamed-2B", &[]), None, "a field follows: {config}");
    }
}

/// The same of every engine of the catalog: what a start hands its scout to read (`Runner::model_file_values`) the clean-up counts as named, whatever
/// the build's own fields say of it — a path, nothing, or no such field. A package that comes with a file of its line's own is held by it too.
#[test]
fn whatever_the_start_of_a_build_reads_is_named_by_the_build() {
    let (_folder, app) = controller("read-at-start");
    let mut of_the_line = Vec::new();
    for runner in app.runners.all() {
        let row = runner.row();
        let says = |words: &dyn Fn(&str) -> Option<String>| {
            let fields = row.model_files.iter().filter_map(|field| Some(((*field).to_string(), json!(words(field)?))));
            Value::Object(std::iter::once(("RUNNER".to_string(), json!(row.id))).chain(fields).collect())
        };
        for config in [says(&|field| Some(format!("Set/{field}/Q8/x.gguf"))), says(&|_| Some(String::new())), says(&|_| None)] {
            topology(&app, &[("box", 1, config.clone())], json!({}));
            let named = ModelGc::of(&app).references().owners;
            for (field, path) in runner.model_file_values(&BuildFields::of_value(&config)) {
                assert_eq!(
                    named.get(&path),
                    Some(&vec!["box:c1".to_string()]),
                    "{path}, which the start of {config} reads as {field}"
                );
                if Coerce::text(config.get(&field)).is_empty() {
                    of_the_line.push(row.id);
                }
            }
        }
    }
    assert_eq!(
        of_the_line,
        ["gr00t", "gr00t"],
        "the engines whose line names a file by itself: the rule above has something to hold"
    );
}

/// Issue #762: a start may read a folder whole and find its files there by their names. MiniCPM-o's build picks one file of ten, and its start
/// takes the folder two steps above it (`FolderRule::Entry`): the other nine were nobody's, and offered to be deleted. What lies in a folder a
/// build reads is the build's: a deletion names the build and takes it along, and while it runs the file does not move.
#[test]
fn every_file_of_a_folder_a_start_reads_whole_is_named_by_its_build() {
    let (_folder, app) = controller_at("folder-read-whole", 100_000);
    let (picked, voice) = ("Omni-GGUF/maker/Q4_K_M/omni.gguf", "Omni-GGUF/maker/default/token2wav.gguf");
    let beside = ["Omni-GGUF/other/default/token2wav.gguf", "Omni-GGUF/maker-2/default/token2wav.gguf"];
    for rel in [picked, voice].into_iter().chain(beside) {
        put(&app, rel, b"weights");
    }
    let hosts = json!({"box": {"lastSeen": 100_000, "llamaNodes": [{"port": 1, "running": true}]}});
    topology(&app, &[("box", 1, json!({"RUNNER": "minicpm-omni", "MODEL_FILE": picked}))], hosts);
    let gc = ModelGc::of(&app);
    let listing = gc.list_unused();
    for row in listing["files"].as_array().unwrap() {
        let who = if beside.contains(&row["path"].as_str().unwrap()) { json!([]) } else { json!(["box:c1"]) };
        assert_eq!((&row["referencedBy"], &row["readBy"]), (&who, &who), "{}", row["path"]);
    }
    assert_eq!(listing["unusedCount"], json!(beside.len()));
    assert_eq!(refused(&app, json!([voice])).map(|said| said.0), Some(409));
    assert_eq!(gc.holders(&[voice.to_string()]), ["box:c1"], "it runs, and a move waits for none");
    assert_eq!(gc.holders(&beside.map(str::to_string)), Vec::<String>::new(), "negative: a folder beside it");
}

/// The controller's own config is read by the same declaration: a legacy strata-ds block names its Engram, and the GC keeps it (issue #215).
#[test]
fn the_controllers_own_config_is_read_by_the_same_declaration() {
    let (_folder, app) = controller("legacy-strata-ds");
    put(&app, "Set/IQ4_NL/engram.gguf", b"e");
    std::fs::create_dir_all(app.paths.start_script.parent().unwrap()).unwrap();
    std::fs::write(
        &app.paths.start_script,
        "# BEGIN LLAMA CONFIG\nRUNNER=\"strata-ds\"\nMODEL_FILE=\"Set/IQ1_M/s-00001-of-00006.gguf\"\nSTRATA_ENGRAM_FILE=\"Set/IQ4_NL/engram.gguf\"\n# END LLAMA CONFIG\n",
    )
    .unwrap();
    let found = ModelGc::of(&app).references();
    assert!(found.refs.contains("Set/IQ4_NL/engram.gguf"), "the legacy block's Engram is kept");
    assert_eq!(found.owners["Set/IQ4_NL/engram.gguf"], ["legacy"]);
    for (fields, rel, why) in [
        ("RUNNER=\"gr00t\"", "Cosmos-Reason2-2B/nvidia/BF16", "what the line of its engine says itself (#762)"),
        ("RUNNER=\"custom\"\nMODEL_FILE=\"C/custom.gguf\"", "C/custom.gguf", "a runner that declares no files"),
    ] {
        std::fs::write(&app.paths.start_script, format!("# BEGIN LLAMA CONFIG\n{fields}\n# END LLAMA CONFIG\n")).unwrap();
        assert_eq!(ModelGc::of(&app).references().owners[rel], ["legacy"], "{why}");
    }
}

/// A rename inside a store (issue #216): every saved cell that names something there names it at the new path — its model, the files its
/// runner declares, vLLM's model — each written back as the cell wrote it, and nothing that only starts the same moves.
#[test]
fn a_rename_takes_every_path_a_saved_cell_names_there_and_nothing_beside_it() {
    let (_folder, app) = controller("rename-refs");
    let root = app.models_dir().to_string_lossy().into_owned();
    topology(
        &app,
        &[
            (
                "h",
                1,
                json!({"MODEL_FILE": "M/a/Q/x-00001-of-00002.gguf", "MMPROJ_FILE": "M/a/default/mmproj.gguf", "SPEC_DRAFT_MODEL_FILE": "/M/a/Q/d.gguf"}),
            ),
            ("h", 2, json!({"RUNNER": "vllm", "VLLM_MODEL": format!("{root}/M/a/Q/ck/")})),
            ("h", 3, json!({"RUNNER": "vllm", "VLLM_MODEL": "M/a/Q"})),
            ("h", 4, json!({"MODEL_FILE": "M/a/Q-extra/y.gguf", "MMPROJ_FILE": "/elsewhere/M/a/Q/p.gguf"})),
            (
                "h",
                5,
                json!({"RUNNER": "strata-ds", "MODEL_FILE": "N/b/S/s-00001-of-00006.gguf", "STRATA_ENGRAM_FILE": "M/a/Q/engram.gguf"}),
            ),
            ("h", 6, json!({"RUNNER": "vllm", "VLLM_MODEL": "/elsewhere/M/a/Q"})),
            (
                "h",
                7,
                json!({"MODEL_FILE": "./M/a/Q/y.gguf", "MMPROJ_FILE": "//M//a/Q/p.gguf", "SPEC_DRAFT_MODEL_FILE": "M/b/../a/Q/d.gguf"}),
            ),
            ("h", 8, json!({"RUNNER": "vllm", "VLLM_MODEL": format!("{root}//M/a/./Q//")})),
        ],
        json!({}),
    );
    app.admin.saving(|doc| doc["topology"]["serverSlots"]["c4"]["model"] = json!("M/a/Q/x-00001-of-00002.gguf"));
    let gc = ModelGc::of(&app);
    assert_eq!(gc.rename_references("M/a/Q", "M/a/Q2"), ["h:c1", "h:c2", "h:c3", "h:c4", "h:c5", "h:c7", "h:c8"]);
    let slot = |id: &str| app.admin.read(|doc| doc["topology"]["serverSlots"][id].clone());
    assert_eq!(
        slot("c1")["config"],
        json!({"MODEL_FILE": "M/a/Q2/x-00001-of-00002.gguf", "MMPROJ_FILE": "M/a/default/mmproj.gguf", "SPEC_DRAFT_MODEL_FILE": "/M/a/Q2/d.gguf"}),
        "each field as the cell wrote it, its leading slash kept; what lies elsewhere stays"
    );
    assert_eq!(
        slot("c2")["config"]["VLLM_MODEL"],
        json!(format!("{root}/M/a/Q2/ck/")),
        "a path of the models folder, its slash at the end kept"
    );
    assert_eq!(slot("c3")["config"]["VLLM_MODEL"], json!("M/a/Q2"));
    assert_eq!(slot("c4")["config"]["MODEL_FILE"], json!("M/a/Q-extra/y.gguf"), "a name that only starts the same stays");
    assert_eq!(slot("c4")["model"], json!("M/a/Q2/x-00001-of-00002.gguf"), "the slot's own word for its model follows");
    assert_eq!(
        slot("c4")["config"]["MMPROJ_FILE"],
        json!("/elsewhere/M/a/Q/p.gguf"),
        "read past its slash it is no path under M/a/Q"
    );
    assert_eq!(slot("c5")["config"]["STRATA_ENGRAM_FILE"], json!("M/a/Q2/engram.gguf"), "a file its runner declares");
    assert_eq!(
        slot("c6")["config"]["VLLM_MODEL"],
        json!("/elsewhere/M/a/Q"),
        "a path elsewhere on the disk is none of the store's"
    );
    assert_eq!(
        slot("c7")["config"],
        json!({"MODEL_FILE": "M/a/Q2/y.gguf", "MMPROJ_FILE": "//M/a/Q2/p.gguf", "SPEC_DRAFT_MODEL_FILE": "M/a/Q2/d.gguf"}),
        "a path of another spelling follows too, and is written plain (#763)"
    );
    assert_eq!(slot("c8")["config"]["VLLM_MODEL"], json!(format!("{root}/M/a/Q2//")));
    let refs: Vec<String> = gc.references().refs.into_iter().filter(|rel| rel.starts_with("M/a/Q/")).collect();
    assert_eq!(refs, Vec::<String>::new(), "nothing names the old place any more");
    assert_eq!(gc.rename_references("M/a/Q", "M/a/Q2"), Vec::<String>::new(), "done twice, the second finds nothing to do");
}

/// Who reads something at a place: what lies in it, and a folder a cell reads whole that holds it.
#[test]
fn whoever_reads_inside_a_place_or_the_folder_around_it_holds_it() {
    let (_folder, app) = controller_at("holders-in", 100_000);
    topology(
        &app,
        &[
            ("box", 1, json!({"MODEL_FILE": "M/a/Q/x.gguf"})),
            ("box", 2, json!({"RUNNER": "vllm", "VLLM_MODEL": "M/b"})),
            ("box", 3, json!({"MODEL_FILE": "M/a/Q-extra/y.gguf"})),
        ],
        json!({"box": {"lastSeen": 100_000, "llamaNodes": [{"port": 1, "running": true}, {"port": 2, "running": true}, {"port": 3, "running": true}]}}),
    );
    let gc = ModelGc::of(&app);
    assert_eq!(gc.holders_in("M/a/Q"), ["box:c1"], "not the folder whose name only starts the same");
    assert_eq!(gc.holders_in("M/b/SAFE/sub"), ["box:c2"], "a folder read whole holds what lies in it");
    assert_eq!(gc.holders_in("M/c"), Vec::<String>::new());
}

/// Issue #271: a file a saved assembly names is deleted together with that assembly when `withCells` is set — the slot goes (its server
/// stopped on its machine by the one flow of the machine page, `CellOps::slot_delete`), the file goes after it, and the answer names the
/// assembly it took. Without the flag the file is refused as before.
#[test]
fn a_referenced_file_goes_with_its_assembly_when_asked() {
    let (_folder, app) = controller("with-cells");
    let file = put(&app, "M/a/Q/x.gguf", b"x");
    let id = CellId::of_port(1);
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "M/a/Q/x.gguf"}))], json!({}));
    assert_eq!(
        refused(&app, json!(["M/a/Q/x.gguf"])).map(|said| said.0),
        Some(409),
        "without the flag the file is still refused"
    );
    assert!(file.exists());
    let said = ModelGc::of(&app).delete(&json!({"files": ["M/a/Q/x.gguf"], "withCells": true})).unwrap();
    assert_eq!(said["deleted"], json!(["M/a/Q/x.gguf"]));
    assert_eq!(said["cells"], json!([{"cellId": id, "hostId": "box"}]));
    assert!(!file.exists());
    assert!(!app.admin.change(|doc| Topology::of(doc).has_slot(&id)), "the assembly is gone");
}

/// One assembly naming two of the picked files is deleted once, and said once.
#[test]
fn one_assembly_naming_two_picked_files_is_deleted_once() {
    let (_folder, app) = controller("one-cell-two-files");
    let a = put(&app, "M/a/Q/x.gguf", b"x");
    let b = put(&app, "M/a/Q/y.gguf", b"y");
    let id = CellId::of_port(1);
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "M/a/Q/x.gguf", "MMPROJ_FILE": "M/a/Q/y.gguf"}))], json!({}));
    let said = ModelGc::of(&app).delete(&json!({"files": ["M/a/Q/x.gguf", "M/a/Q/y.gguf"], "withCells": true})).unwrap();
    assert_eq!(said["deleted"], json!(["M/a/Q/x.gguf", "M/a/Q/y.gguf"]));
    assert_eq!(said["cells"], json!([{"cellId": id, "hostId": "box"}]), "one assembly, said once");
    assert!(!a.exists() && !b.exists());
    assert!(!app.admin.change(|doc| Topology::of(doc).has_slot(&id)));
}

/// A part of a split model no cell names directly is still the model's: the assembly naming another part goes with it, and the other part
/// stays (now unreferenced).
#[test]
fn deleting_one_part_takes_the_assembly_naming_another_part() {
    let (_folder, app) = controller("part-group-cells");
    let first = put(&app, "S/s-00001-of-00002.gguf", b"1");
    let second = put(&app, "S/s-00002-of-00002.gguf", b"2");
    let id = CellId::of_port(1);
    topology(&app, &[("box", 1, json!({"MODEL_FILE": "S/s-00001-of-00002.gguf"}))], json!({}));
    let said = ModelGc::of(&app).delete(&json!({"files": ["S/s-00002-of-00002.gguf"], "withCells": true})).unwrap();
    assert_eq!(said["cells"], json!([{"cellId": id, "hostId": "box"}]));
    assert!(!second.exists());
    assert!(first.exists(), "only the picked part goes; the other part is now unreferenced");
    assert!(!app.admin.change(|doc| Topology::of(doc).has_slot(&id)));
}

/// Every assembly of a split model is named for each part (`Owners::of_file` gathers the whole model's namers) and taken with any part —
/// the page names exactly the assemblies the deletion takes.
#[test]
fn every_assembly_of_a_split_model_is_named_for_each_part_and_taken() {
    let (_folder, app) = controller("split-two-cells");
    put(&app, "S/s-00001-of-00002.gguf", b"1");
    put(&app, "S/s-00002-of-00002.gguf", b"2");
    let a = CellId::of_port(1);
    let b = CellId::of_port(2);
    topology(
        &app,
        &[
            ("box", 1, json!({"MODEL_FILE": "S/s-00001-of-00002.gguf"})),
            ("gpu", 2, json!({"MODEL_FILE": "S/s-00002-of-00002.gguf"})),
        ],
        json!({}),
    );
    let found = ModelGc::of(&app).references();
    let owners = Owners::of(&found);
    assert_eq!(owners.of_file("S/s-00001-of-00002.gguf"), [format!("box:{a}"), format!("gpu:{b}")]);
    assert_eq!(
        owners.of_file("S/s-00002-of-00002.gguf"),
        [format!("box:{a}"), format!("gpu:{b}")],
        "each part names the whole model's assemblies"
    );
    let said = ModelGc::of(&app).delete(&json!({"files": ["S/s-00001-of-00002.gguf"], "withCells": true})).unwrap();
    assert_eq!(said["cells"], json!([{"cellId": a, "hostId": "box"}, {"cellId": b, "hostId": "gpu"}]));
    assert!(!app.admin.change(|doc| Topology::of(doc).has_slot(&a)));
    assert!(!app.admin.change(|doc| Topology::of(doc).has_slot(&b)));
}

/// The controller's own launch config is no assembly to delete: a file it names is refused even with `withCells`, and stays.
#[test]
fn the_controllers_own_config_is_no_assembly_to_delete() {
    let (_folder, app) = controller("legacy-with-cells");
    let file = put(&app, "L/l.gguf", b"l");
    std::fs::create_dir_all(app.paths.start_script.parent().unwrap()).unwrap();
    std::fs::write(&app.paths.start_script, "# BEGIN LLAMA CONFIG\nMODEL_FILE=\"L/l.gguf\"\n# END LLAMA CONFIG\n").unwrap();
    let error = ModelGc::of(&app).delete(&json!({"files": ["L/l.gguf"], "withCells": true})).unwrap_err();
    assert_eq!(error.status, 409);
    assert!(error.message.contains("launch config"), "{}", error.message);
    assert!(file.exists());
}

/// An assembly that cannot be deleted (its slot names no machine) keeps the file: the deletion says so rather than take a file whose assembly
/// record would stay.
#[test]
fn a_file_whose_assembly_cannot_be_deleted_is_kept() {
    let (_folder, app) = controller("cell-no-machine");
    let file = put(&app, "M/m.gguf", b"m");
    let id = CellId::of_port(1);
    app.admin.saving(|doc| {
        doc.insert(
            "topology".to_string(),
            json!({"serverSlots": {id.clone(): {"id": id, "config": {"MODEL_FILE": "M/m.gguf"}}}, "hosts": {}}),
        )
    });
    let said = ModelGc::of(&app).delete(&json!({"files": ["M/m.gguf"], "withCells": true})).unwrap();
    assert_eq!((&said["ok"], &said["deleted"], &said["cells"]), (&json!(false), &json!([]), &json!([])));
    assert!(said["error"].as_str().unwrap().contains("has no machine"), "{said}");
    assert!(file.exists());
    assert!(app.admin.change(|doc| Topology::of(doc).has_slot(&id)), "the assembly stays");
}

/// A build whose settings the controller could not take waits on the board, and all it says is the request its machine keeps (#768): the clean-up read the
/// slot, found no word in it, and deleted the build's file with no question. Its model, the files of its fields, of its own words and of its values are its;
/// with an engine ID nobody here knows, so is all that lies beside its model. Settings saved since are the build's words, and the request is not.
#[test]
fn a_build_that_waits_on_the_board_needs_the_files_of_its_request() {
    let (_folder, app) = controller("waits");
    let (model, sight, extra, table) =
        ("W/maker/Q4/w.gguf", "S/maker/default/s.gguf", "E/maker/default/e.gguf", "T/maker/default/t.gguf");
    let (beside, elsewhere) = ("W/maker/Q4/voice.gguf", "W/maker/Q8/w.gguf");
    for rel in [model, sight, extra, table, beside, elsewhere] {
        put(&app, rel, b"weights");
    }
    let waits = |engine_id: &str| {
        let config = json!({"RUNNER": "llama-server", "MMPROJ_FILE": sight, "EXTRA_ARGS": format!("--lora /mnt/models/{extra}")});
        let request = json!({"config": config, "modelPath": model, "values": {"A1": format!("/mnt/models/{table}")}, "engineId": engine_id});
        topology(&app, &[("box", 1, json!({}))], json!({}));
        app.admin.saving(|doc| {
            let slot = doc["topology"]["serverSlots"]["c1"].as_object_mut().unwrap();
            slot.remove("config");
            slot.insert("adoptRefused".to_string(), json!({"reason": "no engine id", "at": 1, "request": request}));
        });
    };
    let needed = || {
        let list = ModelGc::of(&app).list_unused();
        let rows = list["files"].as_array().unwrap().iter().filter(|row| row["referencedBy"] == json!(["box:c1"]));
        rows.map(|row| row["path"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    waits("E24");
    assert_eq!(needed(), [extra, sight, table, beside, model], "its engine ID is gone: what lies beside its model is its too");
    for rel in [model, sight, extra, table, beside] {
        assert_eq!(refused(&app, json!([elsewhere, rel])).map(|said| said.0), Some(409), "{rel}");
    }
    let left = |from: &str| cells(ModelGc::of(&app).left_behind(from, "Z/maker/Q4", &[]));
    for from in [model, "W/maker", sight, extra, table] {
        assert_eq!(left(from), ["box:c1"], "a rename writes into no request a machine keeps: {from}");
    }
    assert_eq!(left(elsewhere), Vec::<String>::new(), "negative");
    waits("");
    assert_eq!(needed(), [extra, sight, table, model], "an engine the program knows says which files it reads");
    app.admin.saving(|doc| {
        doc["topology"]["serverSlots"]["c1"]["config"] = json!({"RUNNER": "llama-server", "MODEL_FILE": elsewhere})
    });
    assert_eq!(needed(), [elsewhere], "its settings were saved: the request is a word of before");
    waits("E24");
    let said = ModelGc::of(&app).delete(&json!({"files": [model], "withCells": true})).unwrap();
    assert_eq!(
        (&said["deleted"], &said["cells"]),
        (&json!([model]), &json!([{"cellId": "c1", "hostId": "box"}])),
        "agreed to, it goes with its file"
    );
    assert_eq!(needed(), Vec::<String>::new());
}
