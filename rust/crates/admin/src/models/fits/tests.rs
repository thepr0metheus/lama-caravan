#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::{ModelFits, ModelFitsMove};
use crate::app::App;
use crate::domain::author::Author;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
use crate::fleet::reports::FleetReads;
use crate::fleet::server_cells::{RunMeasure, ServerCells};
use crate::store::admin::AdminStore;
use crate::store::base::Document;
use crate::tests::{HandClock, TestApp, TestFolder};
use serde_json::{Value, json};
use std::path::Path;

const QWEN: &str = "Qwen/author/Q4/qwen-Q4.gguf";
const STRATA: &str = "Hy4-Flash-Strata/strata-engine/Hy4-Flash-SQ-64.strata";

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap()
}

/// The engine IDs of the documents below: two of llama.cpp, one of vLLM, one of no engine.
fn engine_ids() -> Value {
    json!({"next": 5, "ids": [
        {"number": "E1", "name": null, "engine": "llama-server", "version": {"kind": "package"}, "place": 1},
        {"number": "E2", "name": null, "engine": "llama-server", "version": {"kind": "exact", "value": "b12854"}, "place": 2},
        {"number": "E3", "name": null, "engine": "vllm", "version": {"kind": "package"}, "place": 3},
        {"number": "E4", "name": null, "engine": null, "version": {"kind": "none"}, "place": 4}
    ]})
}

/// A document of these engine IDs and nothing else.
fn doc() -> Document {
    let mut doc = Document::new();
    doc.insert(EngineIds::KEY.to_string(), engine_ids());
    doc
}

/// What a person's word answers, or its refusal's status and words.
fn said(doc: &mut Document, body: Value) -> Result<Value, (u16, String)> {
    ModelFits::said(doc, &registry(), &body, &Author::Operator("owner"), 1_000).map_err(|error| (error.status, error.message))
}

/// The marks as a read shows them.
fn shown(doc: &Document) -> Value {
    ModelFits::answer(doc, &registry()).unwrap()["fits"].clone()
}

/// The marks as the document keeps them, taken-off ones too.
fn kept(doc: &Document) -> Value {
    doc.get("topology").and_then(|topology| topology.get(ModelFits::KEY)).cloned().unwrap_or(Value::Null)
}

/// Issue #720: a person sets a mark and takes it off; a mark taken off is kept as such and shown as none, and only a word sets it again.
/// Set over a mark a run made, the mark stays the run's: a word does not make a run unseen.
#[test]
fn a_person_sets_and_takes_off_a_mark_and_a_run_seen_stays_seen() {
    let mut doc = doc();
    let set = said(&mut doc, json!({"model": "Qwen", "engineId": "E2", "fit": true})).unwrap();
    assert_eq!(
        set,
        json!({"ok": true, "model": "Qwen", "engineId": "E2", "fit": true, "fits": {"E2": {"source": "manual", "at": 1_000}}})
    );
    assert_eq!(kept(&doc)["Qwen"]["E2"]["by"], json!({"kind": "operator", "user": "owner"}), "the document keeps who set it");

    let off = said(&mut doc, json!({"model": "Qwen", "engineId": "E2", "fit": false})).unwrap();
    assert_eq!(off["fits"], json!({}), "a mark taken off is shown as none");
    assert_eq!(shown(&doc), json!({}), "and a model of no mark left is not named");
    assert_eq!(kept(&doc)["Qwen"]["E2"]["source"], json!("removed"), "but it is kept, so the caravan does not put it back");
    assert!(!ModelFits::ran(&mut doc, "Qwen", "E2", 1_100), "negative: a run does not put back what somebody took off");
    assert_eq!(
        said(&mut doc, json!({"model": "Qwen", "engineId": "E2", "fit": true})).unwrap()["fits"]["E2"]["source"],
        json!("manual")
    );

    assert!(ModelFits::ran(&mut doc, "Qwen", "E1", 1_200));
    let again = said(&mut doc, json!({"model": "Qwen", "engineId": "E1", "fit": true})).unwrap();
    assert_eq!(
        again["fits"]["E1"],
        json!({"source": "auto", "at": 1_200}),
        "negative: a word over a run seen keeps the run's mark"
    );
}

/// Issue #720: a word is held to the name of a folder of the models list, to an engine ID with an engine, and to true or false, in that
/// order, and a refused word changes nothing.
#[test]
fn a_word_is_held_to_a_folder_an_engine_id_with_an_engine_and_yes_or_no() {
    let mut doc = doc();
    for (body, status, words) in [
        (json!({"engineId": "E1", "fit": true}), 400, "model must be the name of a folder"),
        (json!({"model": "Qwen/author", "engineId": "E1", "fit": true}), 400, "model must be the name of a folder"),
        (json!({"model": "Qwen", "fit": true}), 400, "engineId must be the number of an engine ID"),
        (json!({"model": "Qwen", "engineId": 1, "fit": true}), 400, "engineId must be the number of an engine ID"),
        (json!({"model": "Qwen", "engineId": "E9", "fit": true}), 404, "no engine id E9"),
        (json!({"model": "Qwen", "engineId": "E4", "fit": true}), 409, "engine id E4 has no engine"),
        (json!({"model": "Qwen", "engineId": "E1"}), 400, "fit must be true or false"),
        (json!({"model": "Qwen", "engineId": "E1", "fit": "yes"}), 400, "fit must be true or false"),
    ] {
        let (got, message) = said(&mut doc, body.clone()).unwrap_err();
        assert_eq!(got, status, "{body}: {message}");
        assert!(message.contains(words), "{body}: {message}");
    }
    assert_eq!(kept(&doc), Value::Null, "negative: no refused word made a mark, nor the section");
}

/// Issue #720: a run marks its model `auto` where there was no mark or only somebody's word, and leaves a mark it saw already, and one
/// taken off, as they are.
#[test]
fn a_run_marks_its_model_where_nobody_took_the_mark_off() {
    let mut doc = doc();
    said(&mut doc, json!({"model": "Qwen", "engineId": "E2", "fit": true})).unwrap();
    said(&mut doc, json!({"model": "Qwen", "engineId": "E3", "fit": false})).unwrap();
    assert!(ModelFits::ran(&mut doc, "Qwen", "E1", 1_100), "no mark: the run's");
    assert!(ModelFits::ran(&mut doc, "Qwen", "E2", 1_100), "somebody's word: seen working now");
    assert!(!ModelFits::ran(&mut doc, "Qwen", "E1", 1_300), "negative: a mark seen keeps its moment");
    assert!(!ModelFits::ran(&mut doc, "Qwen", "E3", 1_300), "negative: a mark taken off stays off");
    assert_eq!(
        shown(&doc),
        json!({"Qwen": {"E1": {"source": "auto", "at": 1_100}, "E2": {"source": "auto", "at": 1_100}}}),
        "and the read shows the runs' marks and none taken off"
    );
}

/// Issue #720: a read shows no mark of a number no engine ID has; and an engine ID removed takes every mark of its number with it, the
/// ones taken off too, so a number given again (#708) starts with none — a read's filter alone would hand them on to the new one.
#[test]
fn the_marks_of_an_engine_id_go_with_it_and_a_number_given_again_starts_with_none() {
    let runners = registry();
    let mut doc = doc();
    said(&mut doc, json!({"model": "Qwen", "engineId": "E2", "fit": true})).unwrap();
    said(&mut doc, json!({"model": "Gemma", "engineId": "E2", "fit": false})).unwrap();
    said(&mut doc, json!({"model": "Gemma", "engineId": "E1", "fit": true})).unwrap();
    ModelFits::marks_of(&mut doc, "Qwen").insert("E7".to_string(), json!({"source": "manual", "at": 5}));
    assert_eq!(
        shown(&doc)["Qwen"],
        json!({"E2": {"source": "manual", "at": 1_000}}),
        "a number no engine ID has is shown as none"
    );

    EngineIds::remove(&mut doc, &runners, &json!({"number": "E2"})).unwrap();
    assert_eq!(kept(&doc), json!({"Gemma": {"E1": kept(&doc)["Gemma"]["E1"].clone()}}), "every mark of E2 went, and E7's");
    // The next new row takes the number freed (#708): it starts with no mark of the row before, kept or shown.
    let given = EngineIds::put(&mut doc, &runners, &json!({"engine": "vllm"})).unwrap();
    assert_eq!(given["engineId"]["number"], json!("E2"), "{given}");
    assert_eq!(kept(&doc), json!({"Gemma": {"E1": kept(&doc)["Gemma"]["E1"].clone()}}), "no record of E2 in any model");
    assert_eq!(
        shown(&doc),
        json!({"Gemma": {"E1": {"source": "manual", "at": 1_000}}}),
        "the new E2 has no mark of the one before"
    );
}

/// Issue #720, the reader's M2: marks of a number no engine ID has can lie in the document with no removal that took them — left by a
/// caravan of 2.2.7, which gives a number again (#708) and keeps no marks, or by a settings file loaded whole. A number given to a new
/// engine ID takes them out in the same write, the ones taken off too, whichever way the row is made: it starts with no mark of the one before.
#[test]
fn a_number_given_to_a_new_engine_id_takes_the_marks_left_of_it() {
    let runners = registry();
    let mut doc = doc();
    said(&mut doc, json!({"model": "Gemma", "engineId": "E1", "fit": true})).unwrap();
    let gemma_e1 = kept(&doc)["Gemma"]["E1"].clone();
    ModelFits::marks_of(&mut doc, "Qwen").insert("E5".to_string(), json!({"source": "auto", "at": 5}));
    ModelFits::marks_of(&mut doc, "Gemma").insert("E5".to_string(), json!({"source": "removed", "at": 6, "by": null}));
    let gemma_e6 = json!({"source": "manual", "at": 7, "by": null});
    ModelFits::marks_of(&mut doc, "Gemma").insert("E6".to_string(), gemma_e6.clone());

    let given = EngineIds::put(&mut doc, &runners, &json!({"engine": "vllm"})).unwrap();
    assert_eq!(given["engineId"]["number"], json!("E5"), "{given}");
    assert_eq!(
        kept(&doc),
        json!({"Gemma": {"E1": gemma_e1, "E6": gemma_e6}}),
        "no record of E5 in any model, the one taken off too"
    );
    assert_eq!(shown(&doc), json!({"Gemma": {"E1": {"source": "manual", "at": 1_000}}}), "the new E5 shows no mark");

    let added = EngineIds::ensure_for_engine(&mut doc, &runners, "basalt").unwrap();
    assert_eq!(added.number, "E6");
    assert_eq!(kept(&doc), json!({"Gemma": {"E1": gemma_e1}}), "a row made for a new engine takes the marks of its number too");
}

/// A report of machine `box` whose cells got ready at these moments.
fn report(runs: &[(&str, i64)]) -> Value {
    let nodes: Vec<Value> = runs
        .iter()
        .map(|(cell, at)| {
            json!({"id": cell, "running": true, "phase": "running", "pid": 4242, "uptimeSec": 50, "ready": {"at": at, "healthSeconds": 5.0}})
        })
        .collect();
    json!({"host": {"id": "box", "name": "Box"}, "llamaNodes": nodes})
}

/// The marks as the app's read shows them.
fn read(app: &App) -> Value {
    app.admin.read(|doc| ModelFits::answer(doc, &app.runners)).unwrap()["fits"].clone()
}

/// Issue #720: the first report of a run that got ready marks its model on its engine ID — a build of an engine of the registry and one
/// on an engine ID of its own launch line (#719) alike. A report that says the same run again changes nothing, so a mark taken off while
/// its build runs stays off, and so it does after the build's next run.
#[test]
fn a_run_that_got_ready_marks_its_model_and_a_mark_taken_off_stays_off() {
    let folder = TestFolder::new("fits-runs");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (llama, own) = app.admin.saving(|doc| {
        let llama = EngineIds::first_of_engine(doc, &app.runners, "llama-server").unwrap().unwrap().number;
        let launch = json!({"command": "{home}/polystrata --model {model} --port {port}"});
        let body = json!({"engine": "polystrata", "version": {"kind": "exact", "value": "v1.0"}, "launch": launch});
        let own = EngineIds::put(doc, &app.runners, &body).unwrap()["engineId"]["number"].as_str().unwrap().to_string();
        (llama, own)
    });
    let cells = ServerCells::of(&app);
    cells.fixture_on_engine("box", "c0000000a", Some(&json!({"MODEL_FILE": QWEN})), None, None, Some(&json!(llama))).unwrap();
    cells.fixture_on_engine("box", "c0000000b", Some(&json!({"MODEL_FILE": STRATA})), None, None, Some(&json!(own))).unwrap();
    let reads = FleetReads::of(&app);
    reads.record(&report(&[("c0000000a", 1_040), ("c0000000b", 1_050)]), false).unwrap();
    let mut seen =
        json!({"Qwen": {&llama: {"source": "auto", "at": 1_040}}, "Hy4-Flash-Strata": {&own: {"source": "auto", "at": 1_050}}});
    assert_eq!(read(&app), seen, "each run's model on its engine ID, at the moment it got ready");

    let off = json!({"model": "Qwen", "engineId": llama, "fit": false});
    app.admin.saving(|doc| ModelFits::said(doc, &app.runners, &off, &Author::Operator("owner"), 1_060)).unwrap();
    reads.record(&report(&[("c0000000a", 1_040), ("c0000000b", 1_050)]), false).unwrap();
    seen.as_object_mut().unwrap().remove("Qwen");
    assert_eq!(read(&app), seen, "negative: the same run said again does not put back the mark taken off");
    reads.record(&report(&[("c0000000a", 1_090)]), false).unwrap();
    assert_eq!(read(&app), seen, "negative: nor does the build's next run");

    let on = json!({"model": "Qwen", "engineId": llama, "fit": true});
    app.admin.saving(|doc| ModelFits::said(doc, &app.runners, &on, &Author::Operator("owner"), 1_100)).unwrap();
    reads.record(&report(&[("c0000000a", 1_090)]), false).unwrap();
    assert_eq!(read(&app)["Qwen"][&llama]["source"], json!("manual"), "negative: a run said again is no run seen after the word");
    reads.record(&report(&[("c0000000a", 1_120)]), false).unwrap();
    assert_eq!(read(&app)["Qwen"][&llama], json!({"source": "auto", "at": 1_120}), "the next run is");

    let other = "Other/author/Q4/other.strata";
    cells
        .fixture_on_engine("box", "c0000000b", Some(&json!({"MODEL_FILE": other})), Some(&json!(STRATA)), None, Some(&json!(own)))
        .unwrap();
    reads.record(&report(&[("c0000000b", 1_050)]), false).unwrap();
    assert_eq!(read(&app).get("Other"), None, "negative: a run of the model before, said again, marks no model saved since");

    reads.record(&report(&[("c0000000b", 1_125)]), false).unwrap();
    assert_eq!(read(&app)["Other"][&own]["at"], 1_125, "the new run marks the configured file even with the old record name");

    let word = json!({"model": "Hy4-Flash-Strata", "engineId": own, "fit": true});
    app.admin.saving(|doc| ModelFits::said(doc, &app.runners, &word, &Author::Operator("owner"), 1_130)).unwrap();
    assert_eq!(
        read(&app)["Hy4-Flash-Strata"][&own],
        json!({"source": "auto", "at": 1_050}),
        "a word over a run seen keeps the run's"
    );
}

/// Writes an `admin.json` at `path` from a release before #720: builds that got ready, the engines' marks of #23, and `extra` over them.
fn before_720(path: &Path, extra: Value) {
    let run = |at: i64| json!({"at": at, "healthSeconds": 20.5});
    let mut doc = json!({
        "engineIds": engine_ids(),
        "migrations": ["metrics-unsaid-2026-10", "threads-placed-2026-11"],
        "topology": {
            "serverSlots": {
                "c0000000a": {"id": "c0000000a", "hostId": "box", "engineId": "E1", "config": {"MODEL_FILE": QWEN}, "lastRun": run(900)},
                "c0000000b": {"id": "c0000000b", "hostId": "box", "engineId": "E1",
                              "config": {"MODEL_FILE": "Qwen/author/Q8/qwen-Q8.gguf"}, "lastRun": run(800)},
                "c0000000c": {"id": "c0000000c", "hostId": "box", "engineId": "E3", "config": {"RUNNER": "vllm", "VLLM_MODEL": "Gemma/author/AWQ"}},
                "c0000000d": {"id": "c0000000d", "hostId": "box", "engineId": "E2",
                              "config": {"MODEL_FILE": "/mnt/elsewhere/x/Q4/x.gguf"}, "lastRun": run(700)}
            },
            "modelEngines": {"Qwen": ["llama-server", "vllm"], "Gemma": ["vllm"]}
        }
    });
    for (key, value) in extra.as_object().unwrap() {
        doc["topology"][key] = value.clone();
    }
    std::fs::write(path, doc.to_string()).unwrap();
}

/// What the move fills `before_720`'s document with: the earliest run kept of each model on its engine ID, and #23's marks on every
/// engine ID of each engine, where no run marked the pair. A build of a path of its machine's own, and a build that never got ready,
/// mark nothing; an engine ID of no engine is never marked.
fn filled() -> Value {
    let carried = json!({"source": "manual", "at": null, "by": null});
    json!({
        "Qwen": {"E1": {"source": "auto", "at": 800}, "E2": carried, "E3": carried},
        "Gemma": {"E3": carried}
    })
}

/// Issue #720: a document of a release before the marks is filled at its opening, once, by its own mark in `migrations`, whether a reader
/// had made the section before or not.
#[test]
fn a_document_of_before_is_filled_once_whether_its_section_was_made_or_not() {
    let runners = registry();
    for (name, extra) in [("fits-filled", json!({})), ("fits-filled-seeded", json!({"modelEngineIds": {}}))] {
        let folder = TestFolder::new(name);
        let path = folder.path.join("admin.json");
        before_720(&path, extra);
        let store = AdminStore::open(path.clone(), 600, &runners, "20261219-120000");
        assert_eq!(store.read(kept), filled(), "{name}");
        let marks = store.read(|doc| doc["migrations"].clone());
        assert_eq!(
            marks,
            json!([RunMeasure::ENGINE_MOVE, "metrics-unsaid-2026-10", ModelFitsMove::MARK, "threads-placed-2026-11"]),
            "{name}: the move's own name, in the list's order"
        );
        let on_disk: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(on_disk["topology"][ModelFits::KEY], filled(), "{name}: and the file keeps them");
    }
}

/// Issue #720: the move runs once — a document reopened is not filled again, and a mark taken off stays off —, and at every opening the
/// marks of a number no engine ID has are let go: a release before #720 the owner went back to took the engine ID away and left them.
#[test]
fn a_document_reopened_is_not_filled_again_and_lets_go_the_marks_of_a_number_gone() {
    let runners = registry();
    let folder = TestFolder::new("fits-reopened");
    let path = folder.path.join("admin.json");
    before_720(&path, json!({}));
    let store = AdminStore::open(path.clone(), 600, &runners, "20261219-120000");
    let off = json!({"model": "Qwen", "engineId": "E3", "fit": false});
    store.saving(|doc| ModelFits::said(doc, &runners, &off, &Author::Operator("owner"), 1_000)).unwrap();
    store.saving(|doc| doc["topology"][ModelFits::KEY].as_object_mut().unwrap().remove("Gemma"));
    store.save().unwrap();
    drop(store);
    let again = AdminStore::open(path.clone(), 600, &runners, "20261219-130000");
    let marks = again.read(kept);
    assert_eq!(marks["Qwen"]["E3"]["source"], json!("removed"), "a mark taken off stays off");
    assert_eq!(marks.get("Gemma"), None, "negative: the move does not run twice");

    again.saving(|doc| {
        let ids = doc[EngineIds::KEY]["ids"].as_array_mut().unwrap();
        ids.retain(|row| row["number"] != json!("E2"));
    });
    again.save().unwrap();
    drop(again);
    let back = AdminStore::open(path, 600, &runners, "20261219-140000");
    let marks = back.read(kept);
    assert_eq!(marks["Qwen"].get("E2"), None, "the marks of E2 left with it");
    assert_eq!(marks["Qwen"]["E1"]["source"], json!("auto"), "negative: the marks of the engine IDs there are stay");
}
