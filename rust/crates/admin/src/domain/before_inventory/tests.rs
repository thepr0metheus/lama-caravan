//! The inventory of before (#422): the homes a scout says stand, kept as said and no further, and the assemblies of a machine that start
//! on no version of their package.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::{ReportedHomes, VersionlessCells};
use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
use crate::fleet::reports::HostReport;
use crate::store::base::Document;
use serde_json::{Value, json};

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
}

/// The version the catalog's package `engine` pins, installed whole on a machine.
fn installed(registry: &RunnerRegistry, engine: &str) -> Value {
    let version = registry.plan(engine).unwrap().version().to_string();
    json!({"engine": engine, "version": version, "state": "installed", "path": format!("/home/u/engines/{engine}/{version}")})
}

/// A slot the board would draw as an assembly: one that names something to serve.
fn configured(slot: &Value) -> bool {
    slot["config"].as_object().is_some_and(|config| !config.is_empty())
}

/// The machine `box` with llama.cpp's pinned version installed whole and its record's list `installed`; its assemblies, and one of
/// another machine.
fn doc(installed: &Value) -> Document {
    let mut doc = Document::new();
    let slots = json!({
        "c1": {"hostId": "box", "config": {"MODEL_FILE": "a.gguf"}},
        "c2": {"hostId": "box", "config": {"RUNNER": "moonshine", "MOONSHINE_MODEL": "base"}},
        "c3": {"hostId": "box", "config": {"RUNNER": "custom", "COMMAND": "python3 serve.py"}},
        "c4": {"hostId": "box", "engineId": "E5", "config": {"RUNNER": "whisper", "WHISPER_MODEL": "small"}},
        "c5": {"hostId": "far", "config": {"RUNNER": "moonshine", "MOONSHINE_MODEL": "base"}},
        "c6": {"hostId": "box"},
        "c7": {"hostId": " box ", "config": {"RUNNER": "seamless", "MODEL_FILE": "m"}},
    });
    doc.insert("topology".into(), json!({"serverSlots": slots, "hosts": {"box": {"id": "box", "installedEngines": installed}}}));
    // whisper's exact engine ID gone from the machine: its start is refused (`EngineUse::Missing`), it runs on nothing of before.
    doc.insert(
        "engineIds".into(),
        json!({"next": 6, "ids": [
            {"number": "E1", "name": null, "engine": "llama-server", "version": {"kind": "package"}, "place": 1},
            {"number": "E2", "name": null, "engine": "moonshine", "version": {"kind": "package"}, "place": 2},
            {"number": "E3", "name": null, "engine": "seamless", "version": {"kind": "package"}, "place": 3},
            {"number": "E4", "name": null, "engine": "whisper", "version": {"kind": "package"}, "place": 4},
            {"number": "E5", "name": null, "engine": "whisper", "version": {"kind": "exact", "value": "0.0.1"}, "place": 5}
        ]}),
    );
    doc
}

#[test]
fn the_assemblies_that_start_on_no_version_are_named_and_no_other() {
    let registry = registry();
    let list = json!([installed(&registry, "llama-server")]);
    let doc = doc(&list);
    let record = doc["topology"]["hosts"]["box"].clone();
    let found = VersionlessCells::of(&doc, &registry, "box", &record, configured).unwrap();
    assert_eq!(
        found,
        vec![json!({"cellId": "c2", "engine": "moonshine"}), json!({"cellId": "c7", "engine": "seamless"})],
        "negative: llama.cpp on its pinned version, a typed command, a chosen version gone, another machine's, a reserved cell"
    );
    let moonshine =
        json!([installed(&registry, "llama-server"), installed(&registry, "moonshine"), installed(&registry, "seamless")]);
    assert_eq!(
        VersionlessCells::of(&doc, &registry, "box", &json!({"installedEngines": moonshine}), configured).unwrap(),
        Vec::<Value>::new(),
        "the package's version installed whole: its assemblies start on it"
    );
}

/// A scout that says nothing of its installs (before 2.56.0): a start there names no version, and the inventory says so of every
/// assembly of a package — not knowing what is installed is not «a version is installed».
#[test]
fn a_machine_whose_scout_says_no_installs_starts_every_package_s_assembly_on_none() {
    let registry = registry();
    let doc = doc(&Value::Null);
    let found = VersionlessCells::of(&doc, &registry, "box", &json!({"installedEngines": null}), configured).unwrap();
    let cells: Vec<&str> = found.iter().map(|row| row["cellId"].as_str().unwrap()).collect();
    assert_eq!(cells, ["c1", "c2", "c7"]);
}

#[test]
fn stored_choices_that_do_not_read_refuse_the_inventory_as_they_refuse_a_start() {
    let registry = registry();
    let mut doc = doc(&json!([]));
    doc.insert("engineIds".into(), json!(["not a table"]));
    let refused = VersionlessCells::of(&doc, &registry, "box", &json!({}), configured).unwrap_err();
    assert!(refused.message.contains("unreadable"), "{}", refused.message);
}

#[test]
fn the_homes_a_scout_says_are_kept_as_said_and_only_so() {
    let said = json!({"homesBefore": [
        {"engine": "whisper", "path": "/home/u/wsr"},
        {"engine": "../whisper", "path": "/home/u/wsr"},
        {"engine": "vllm", "path": "vllm-venv"},
        {"engine": "vllm"},
        {"engine": "vllm", "path": format!("/{}", "x".repeat(300))},
        "wsr",
    ]});
    let record = ReportedHomes::with(json!({"id": "box"}), &said);
    assert_eq!(
        record["homesBefore"],
        json!([{"engine": "whisper", "path": "/home/u/wsr"}]),
        "negative: no engine, no whole path"
    );
    assert_eq!(
        ReportedHomes::with(json!({"id": "box"}), &json!({"homesBefore": []}))["homesBefore"],
        json!([]),
        "looked, none stands"
    );
    assert_eq!(
        ReportedHomes::with(json!({"id": "box"}), &json!({})),
        json!({"id": "box"}),
        "a scout before 2.71.0 says none: no field, not an empty list"
    );
}

/// A beat and a pull of the scout's state are kept alike: the homes ride both into the machine's record, and neither makes a list of
/// a scout that says none.
#[test]
fn a_beat_and_a_pull_keep_the_homes_alike() {
    let homes = json!([{"engine": "vllm", "path": "/home/u/vllm-venv"}]);
    let beat = HostReport::of(&json!({"host": {"id": "box"}, "homesBefore": homes}), 100).unwrap();
    assert_eq!(beat["homesBefore"], homes);
    let state = json!({"host": {"id": "box"}, "homesBefore": homes});
    let pulled = HostReport::of(&HostReport::of_state(&state, "http://box:8092", 100), 100).unwrap();
    assert_eq!(pulled["homesBefore"], homes, "a pull of the state keeps them as a beat does");
    let older = HostReport::of(&HostReport::of_state(&json!({"host": {"id": "box"}}), "http://box:8092", 100), 100).unwrap();
    assert_eq!(older.get("homesBefore"), None, "negative: a scout before 2.71.0 says none, and its record has no list");
}
