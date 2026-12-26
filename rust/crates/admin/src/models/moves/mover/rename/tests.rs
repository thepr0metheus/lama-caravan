//! A rename run on real folders (issue #216): the path is changed whole and what names it follows — a stopped cell's saved config, the
//! library's header memory, the machines' copies — and a rename that finds its place changed since the plan changes nothing and says why.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::*;
use crate::models::moves::planner::MovePlanner;
use crate::models::moves::runner::MoveRunner;
use crate::models::moves::tests::{LIBRARY, Rig, blob};
use crate::models::stores::StoreRegistry;
use serde_json::json;
use std::collections::BTreeSet;

const FROM: &str = "M/a/UD-IQ4_XS";
const TO: &str = "M/a/UD-IQ4_XS-3";
const FIRST: &str = "M/a/UD-IQ4_XS/x-00001-of-00002.gguf";

/// A rig whose library holds a split model in a quant folder that does not say what it holds, a kept older build beside it, and a projector
/// in another folder of the same model.
fn library(name: &str) -> Rig {
    let rig = Rig::new(name);
    rig.put_library(FIRST, &blob(8, 1));
    rig.put_library("M/a/UD-IQ4_XS/x-00002-of-00002.gguf", &blob(9, 2));
    rig.put_library("M/a/UD-IQ4_XS/x-00001-of-00002.gguf.prev", &blob(3, 3));
    rig.put_library("M/a/default/mmproj.gguf", &blob(5, 4));
    assert!(StoreRegistry::of(&rig.app).add(&rig.lib.to_string_lossy(), "", false).is_ok());
    rig
}

/// The plan of renaming `from` to `to` in `store`.
fn planned(rig: &Rig, store: &str, from: &str, to: &str) -> MoveJob {
    let job = MovePlanner::of(&rig.app).plan(&[json!(from)], store, &BTreeSet::new(), Some(store), Some(to));
    job.map_err(|refused| refused.code).unwrap()
}

/// A stopped cell on a machine that reports it stopped, naming the split model and the projector, and one of another model. Each is kept
/// under its own id with no port, and reported by that id, as cells are since 2026-11-07.
fn stopped_cells(rig: &Rig) {
    rig.clock.each_look_takes(0);
    let now = rig.app.now_whole();
    rig.app.admin.saving(|doc| {
        doc.insert(
            "topology".to_string(),
            json!({"serverSlots": {
                       "c1": {"id": "c1", "hostId": "box", "model": FIRST, "config": {"MODEL_FILE": FIRST, "MMPROJ_FILE": "M/a/default/mmproj.gguf"}},
                       "c2": {"id": "c2", "hostId": "box", "config": {"MODEL_FILE": "M/a/UD-IQ4_XS-2/y.gguf"}}},
                   "hosts": {"box": {"lastSeen": now, "llamaNodes": [
                       {"id": "c1", "running": false, "phase": "stopped"}, {"id": "c2", "running": false, "phase": "stopped"}]}}}),
        );
    });
}

fn slot(rig: &Rig, id: &str) -> Value {
    rig.app.admin.read(|doc| doc["topology"]["serverSlots"][id].clone())
}

/// The negative self-check of the issue: a rename inside one library that is refused or left half-done goes red here.
#[test]
fn a_folder_renamed_inside_a_library_lies_at_its_new_path_whole_and_what_names_it_follows() {
    let rig = library("rename-run");
    stopped_cells(&rig);
    let said = json!({"general.architecture": "qwen"}).as_object().unwrap().clone();
    rig.app.library_meta.remember(LIBRARY, FIRST, 8, &said).unwrap();
    let done = rig.run(planned(&rig, LIBRARY, FROM, TO));
    assert_eq!((done.status.as_str(), done.items[0].state.as_str()), ("done", "done"), "{:?}", done.items[0]);
    assert_eq!(
        rig.library_files(),
        [
            "M/a/UD-IQ4_XS-3/x-00001-of-00002.gguf",
            "M/a/UD-IQ4_XS-3/x-00001-of-00002.gguf.prev",
            "M/a/UD-IQ4_XS-3/x-00002-of-00002.gguf",
            "M/a/default/mmproj.gguf",
        ],
        "every file of the folder, what is no model among them"
    );
    assert!(!rig.lib.join(FROM).exists(), "nothing is left at the old path");
    let c1 = slot(&rig, "c1");
    assert_eq!(c1["config"]["MODEL_FILE"], json!("M/a/UD-IQ4_XS-3/x-00001-of-00002.gguf"));
    assert_eq!(
        c1["model"],
        json!("M/a/UD-IQ4_XS-3/x-00001-of-00002.gguf"),
        "the slot's own word for its model, which its start goes by"
    );
    assert_eq!(c1["config"]["MMPROJ_FILE"], json!("M/a/default/mmproj.gguf"), "what lies elsewhere stays");
    assert_eq!(
        slot(&rig, "c2")["config"]["MODEL_FILE"],
        json!("M/a/UD-IQ4_XS-2/y.gguf"),
        "a name that only starts the same stays"
    );
    assert_eq!(done.followed, json!({"cells": ["box:c1"], "copies": []}));
    assert_eq!(rig.app.library_meta.lookup(LIBRARY, "M/a/UD-IQ4_XS-3/x-00001-of-00002.gguf", 8), Some(said));
    assert_eq!(rig.app.library_meta.lookup(LIBRARY, FIRST, 8), None);
    let summary = done.summary(rig.app.now());
    assert_eq!((&summary["files"][0]["path"], &summary["files"][0]["to"]), (&json!(FROM), &json!(TO)));
    assert_eq!((&summary["movedBytes"], &summary["followed"]["cells"]), (&json!(17), &json!(["box:c1"])));
}

#[test]
fn a_file_renamed_on_the_models_disk_takes_its_folder_away_once_it_is_empty() {
    let rig = Rig::new("rename-local-file");
    rig.put_local("L/a/Q8_0/q.gguf", &blob(4, 6));
    let done = rig.run(planned(&rig, "local", "L/a/Q8_0/q.gguf", "L/a/Q8_0-old/q.gguf"));
    assert_eq!(done.items[0].state, "done");
    assert_eq!(rig.local_files(), ["L/a/Q8_0-old/q.gguf"]);
    assert!(!rig.local.join("L/a/Q8_0").exists(), "the folder it emptied goes");
    assert_eq!(done.followed, json!({"cells": [], "copies": []}), "nobody named it, and no machine keeps a cache");
}

/// A rename goes on after a restart by itself. A caravan that did not read its settings cannot take the names along: the path stays what the settings
/// call it until they are read, and then the two change together.
#[test]
fn a_rename_waits_for_settings_that_did_not_read_and_takes_what_names_the_path_along() {
    let mut rig = library("rename-settings-unread");
    stopped_cells(&rig);
    let job = planned(&rig, LIBRARY, FROM, TO);
    rig.settings_do_not_read();
    let waited = std::sync::Mutex::new(Vec::new());
    let done = rig.run_watching(job, |job| {
        if job.status == "waiting" {
            waited.lock().unwrap().push((rig.lib.join(FROM).exists(), rig.lib.join(TO).exists()));
            rig.app.admin.import("s", |_| "{}".to_string()).unwrap();
            stopped_cells(&rig);
        }
    });
    assert_eq!(waited.into_inner().unwrap(), [(true, false)], "the old path, and one wait");
    assert_eq!(done.items[0].state, "done", "{:?}", done.items[0]);
    assert_eq!(slot(&rig, "c1")["config"]["MODEL_FILE"], json!("M/a/UD-IQ4_XS-3/x-00001-of-00002.gguf"));
    assert_eq!(done.followed["cells"], json!(["box:c1"]));
}

#[test]
fn a_rename_found_done_after_a_restart_does_what_follows_again_and_ends_done() {
    let rig = library("rename-restart");
    stopped_cells(&rig);
    let job = planned(&rig, LIBRARY, FROM, TO);
    std::fs::rename(rig.lib.join(FROM), rig.lib.join(TO)).unwrap();
    let done = rig.run(job);
    assert_eq!(done.items[0].state, "done", "{:?}", done.items[0]);
    assert_eq!(slot(&rig, "c1")["config"]["MODEL_FILE"], json!("M/a/UD-IQ4_XS-3/x-00001-of-00002.gguf"));
    assert_eq!(done.followed["cells"], json!(["box:c1"]));
}

#[test]
fn a_new_path_taken_after_the_plan_keeps_the_old_one_and_names_nothing_new() {
    let rig = library("rename-taken");
    stopped_cells(&rig);
    let job = planned(&rig, LIBRARY, FROM, TO);
    rig.put_library("M/a/UD-IQ4_XS-3/other.gguf", &blob(2, 9));
    let done = rig.run(job);
    assert_eq!((done.items[0].state.as_str(), done.items[0].note.as_str()), ("skipped", "name-taken"));
    assert!(rig.lib.join(FIRST).exists() && rig.lib.join("M/a/UD-IQ4_XS-3/other.gguf").exists(), "nothing written over");
    assert_eq!(slot(&rig, "c1")["config"]["MODEL_FILE"], json!(FIRST), "the cell still names where its model is");
    assert_eq!(done.followed, json!({}), "nothing changed, nothing followed");
}

/// Issue #758: a build saved after the plan with the old path in its own words would be left with it, so the mover asks again before the path
/// changes, and says the build.
#[test]
fn a_path_named_in_a_text_after_the_plan_keeps_its_place() {
    let rig = library("rename-late-own-words");
    let job = planned(&rig, LIBRARY, FROM, TO);
    rig.a_stopped_cell_with(json!({"EXTRA_ARGS": format!("--model-draft /mnt/models/{FIRST}")}));
    let done = rig.run(job);
    let item = &done.items[0];
    assert_eq!((item.state.as_str(), item.note.as_str(), item.detail.as_str()), ("skipped", "own-words", "box:c3f9a02b1"));
    assert!(rig.lib.join(FIRST).exists(), "it lies where the build says");
}

/// Issue #768: the program of an engine ID's own line takes what lies beside its model, and a file that came there after the plan would stay behind. The list of
/// the libraries does not show a file that is no model, so the mover looks at the folder itself, and says the build.
#[test]
fn what_came_beside_the_model_after_the_plan_keeps_it_where_it_is() {
    for (beside, state, note, detail) in [
        (Some("M/a/Q4/words.pack"), "skipped", "whole-folder", "box:c3f9a02b1"),
        (Some("M/a/Q4-old/words.pack"), "done", "", ""),
        (None, "done", "", ""),
    ] {
        let rig = library("rename-beside");
        rig.put_library("M/a/Q4/m.gguf", &blob(4, 1));
        let launch = json!({"command": "serve --model {model} --port {port}"});
        let row =
            json!({"number": "E1", "name": null, "engine": "seer", "version": {"kind": "none"}, "place": 1, "launch": launch});
        rig.app.admin.saving(|doc| doc.insert("engineIds".to_string(), json!({"next": 2, "ids": [row]})));
        rig.a_stopped_cell_with(json!({"RUNNER": "seer", "MODEL_FILE": "M/a/Q4/m.gguf"}));
        let job = planned(&rig, LIBRARY, "M/a/Q4/m.gguf", "M/a/Q5/m.gguf");
        beside.map(|rel| rig.put_library(rel, b"what no list shows"));
        let item = &rig.run(job).items[0];
        assert_eq!((item.state.as_str(), item.note.as_str(), item.detail.as_str()), (state, note, detail), "{beside:?}");
        assert_eq!(rig.lib.join("M/a/Q4/m.gguf").exists(), state == "skipped", "{beside:?}");
    }
}

#[test]
fn a_path_gone_after_the_plan_is_said_gone() {
    let rig = library("rename-gone");
    let job = planned(&rig, LIBRARY, FROM, TO);
    std::fs::remove_dir_all(rig.lib.join(FROM)).unwrap();
    let done = rig.run(job);
    assert_eq!((done.items[0].state.as_str(), done.items[0].note.as_str()), ("skipped", "local-gone"));
    assert!(!rig.lib.join(TO).exists());
}

#[test]
fn a_cell_that_began_to_read_after_the_plan_keeps_the_path_where_it_is() {
    let rig = library("rename-reading");
    let job = planned(&rig, LIBRARY, FROM, TO);
    rig.a_cell_names(FIRST);
    let done = rig.run(job);
    assert_eq!((done.items[0].state.as_str(), done.items[0].note.as_str()), ("skipped", "in-use"));
    assert_eq!(done.items[0].detail, "box:c22001", "the reader is named");
    assert!(rig.lib.join(FIRST).exists() && !rig.lib.join(TO).exists());
    assert_eq!(slot(&rig, "c22001")["config"]["MODEL_FILE"], json!(FIRST));
}

/// Issue #237: the mover asks again just before the path changes, and a cell of today that started since the plan — no port in its slot,
/// reported running by its id — is found by that id: the rename does not happen, and the reader is named by its machine and its id.
#[test]
fn a_running_cell_with_no_port_in_its_slot_that_began_to_read_after_the_plan_keeps_the_path() {
    let rig = library("rename-reading-by-id");
    let job = planned(&rig, LIBRARY, FROM, TO);
    rig.a_running_cell_reads(FIRST);
    let done = rig.run(job);
    assert_eq!((done.items[0].state.as_str(), done.items[0].note.as_str()), ("skipped", "in-use"));
    assert_eq!(done.items[0].detail, "box:c3f9a02b1", "the reader is named");
    assert!(rig.lib.join(FIRST).exists() && !rig.lib.join(TO).exists());
    assert_eq!(slot(&rig, Rig::CELL)["config"]["MODEL_FILE"], json!(FIRST), "its config still says where its model is");
}

#[test]
fn a_machine_whose_scout_cannot_rename_its_copies_is_named_and_the_rename_stands() {
    let rig = library("rename-old-scout");
    rig.app.admin.saving(|doc| {
        doc.insert(
            "topology".to_string(),
            json!({"hosts": {"hotel": {"id": "hotel", "scoutVersion": "2.54.0", "modelCache": {"keep": 1, "work": {"dir": "/ssd", "chosen": true}}},
                             "sierra": {"id": "sierra", "scoutVersion": "2.54.0"}}}),
        );
    });
    let done = rig.run(planned(&rig, LIBRARY, FROM, TO));
    assert_eq!(done.items[0].state, "done");
    let copies = done.followed["copies"].as_array().unwrap();
    assert_eq!(copies.len(), 1, "a machine that reports no cache is not asked: {copies:?}");
    assert_eq!((&copies[0]["hostId"], &copies[0]["ok"]), (&json!("hotel"), &json!(false)));
    assert!(Coerce::text(copies[0].get("why")).contains("2.55.0"), "{copies:?}");
}

#[test]
fn a_rename_stopped_before_it_began_never_changes_the_path() {
    let rig = library("rename-stopped");
    let mut job = planned(&rig, LIBRARY, FROM, TO);
    job.cancel = true;
    let done = rig.run(job);
    assert_eq!((done.status.as_str(), done.items[0].state.as_str()), ("cancelled", "cancelled"));
    assert!(rig.lib.join(FIRST).exists() && !rig.lib.join(TO).exists());
}

#[test]
fn a_rename_started_on_the_queue_runs_to_its_end_and_the_page_reads_where_it_went() {
    let rig = library("rename-queue");
    let runner = MoveRunner::of(&rig.app);
    let started = runner.start(&[json!(FROM)], LIBRARY, Some(LIBRARY), None, Some(TO)).map_err(|refused| refused.code).unwrap();
    assert_eq!((&started["files"][0]["path"], &started["files"][0]["to"]), (&json!(FROM), &json!(TO)));
    let mut waited = 0;
    while runner.summaries()[0]["status"] != json!("done") && waited < 1500 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        waited += 1;
    }
    let said = &runner.summaries()[0];
    assert_eq!((&said["status"], &said["itemsDone"]), (&json!("done"), &json!(1)), "{said}");
    assert_eq!(said["followed"], json!({"cells": [], "copies": []}));
    assert!(rig.lib.join(TO).is_dir() && !rig.lib.join(FROM).exists());
    let busy = runner.start(&[json!(TO)], LIBRARY, Some(LIBRARY), None, Some(FROM)).map_err(|refused| refused.code);
    assert!(busy.is_ok(), "the job ended: its paths are free again — {busy:?}");
}
