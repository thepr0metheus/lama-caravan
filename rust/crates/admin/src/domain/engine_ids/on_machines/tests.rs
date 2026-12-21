//! Tests of `onMachines` (#714): what each machine that runs assemblies says of an engine ID's version, in eight words that are never
//! drawn as one another, and `missingMachines` read from the same words.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::MachinesSeenAt;
use crate::app::App;
use crate::domain::engine_ids::EngineIds;
use crate::store::topology::Topology;
use crate::tests::{HandClock, TestApp, TestFolder};
use serde_json::{Map, Value, json};

const ENGINE: &str = "polystrata";
const VERSION: &str = "v0.2.20-poly.15";
const NOW: i64 = 10_000;
const TTL: i64 = 180;

fn version_row(engine: &str, version: &str, state: &str, path: &str) -> Value {
    json!({"engine": engine, "version": version, "state": state, "path": path, "sizeBytes": 10, "error": ""})
}

fn machine(name: &str, last_seen: i64, installed: Value) -> Value {
    let mut record = json!({"name": name, "scoutPlatform": "linux-x86_64", "lastSeen": last_seen});
    if !installed.is_null() {
        record["installedEngines"] = installed;
    }
    record
}

/// The machines of the tests: one for each word, and a Mac whose scout runs no assemblies.
fn machines() -> Map<String, Value> {
    let full = format!("/home/u/engines/{ENGINE}/{VERSION}");
    let said = |state: &str| json!([version_row(ENGINE, VERSION, state, &full)]);
    let other: Vec<Value> =
        (1..=64).map(|n| version_row("other", &format!("v{n}"), "installed", &format!("/home/u/engines/other/v{n}"))).collect();
    let mut hosts = Map::new();
    for (id, record) in [
        ("a", machine("Alpha", NOW - 5, said("installed"))),
        (
            "b",
            machine("Bravo", NOW - 5, json!([version_row(ENGINE, VERSION, "installed", "engines/polystrata/v0.2.20-poly.15")])),
        ),
        ("c", machine("Charlie", NOW - 1_000, said("failed"))),
        ("d", machine("Delta", NOW - 5, said("interrupted"))),
        ("e", machine("Echo", NOW - 5, said("unreadable"))),
        ("f", machine("Foxtrot", NOW - 5, said("installing"))),
        ("g", machine("Golf", 0, Value::Null)),
        ("h", machine("Hotel", NOW - 5, json!([]))),
        (
            "i",
            machine("India", NOW - 5, json!([version_row("PolyStrata", VERSION, "installed", "/home/u/engines/PolyStrata/x")])),
        ),
        ("j", machine("Juliett", NOW - 5, Value::Array(other))),
        ("l", machine("Lima", NOW - 5, json!([version_row(ENGINE, "0.2.20-poly.15", "installed", "/home/u/engines/p/0.2.20")]))),
    ] {
        hosts.insert(id.to_string(), record);
    }
    let mut mac = machine("Mac", NOW - 5, said("installed"));
    mac["scoutPlatform"] = json!("darwin-arm64");
    hosts.insert("m".to_string(), mac);
    hosts
}

fn engine_id(app: &App) -> String {
    app.admin.saving(|doc| {
        *Topology::of(doc).hosts() = machines();
        let body = json!({"engine": ENGINE, "version": {"kind": "exact", "value": VERSION}, "launch": {"command": "{home}/run --port {port}"}});
        EngineIds::put(doc, &app.runners, &body).unwrap()["engineId"]["number"].as_str().unwrap().to_string()
    })
}

fn row_of(list: &Value, number: &str) -> Value {
    list["engineIds"].as_array().unwrap().iter().find(|row| row["number"] == json!(number)).cloned().unwrap()
}

#[test]
fn each_machine_says_its_own_word_and_only_a_whole_install_is_installed() {
    let folder = TestFolder::new("on-machines-words");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(NOW as u64));
    let number = engine_id(&app);
    let seen = MachinesSeenAt::new(NOW, TTL);
    let listed = app.admin.read(|doc| EngineIds::list_seen(doc, &app.runners, seen)).unwrap();
    let row = row_of(&listed, &number);
    let on: Vec<(String, String, bool)> = row["onMachines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|said| {
            let keys: Vec<&str> = said.as_object().unwrap().keys().map(String::as_str).collect();
            assert_eq!(keys, ["hostId", "name", "online", "state"], "no path and nothing else: {said}");
            (
                said["hostId"].as_str().unwrap().to_string(),
                said["state"].as_str().unwrap().to_string(),
                said["online"] == json!(true),
            )
        })
        .collect();
    let want = [
        ("a", "installed", true),
        ("b", "unreadable", true),
        ("c", "failed", false),
        ("d", "interrupted", true),
        ("e", "unreadable", true),
        ("f", "installing", true),
        ("g", "unknown", false),
        ("h", "absent", true),
        ("i", "absent", true),
        ("j", "unknown", true),
        ("l", "absent", true),
    ];
    let want: Vec<(String, String, bool)> =
        want.iter().map(|(id, state, online)| (id.to_string(), state.to_string(), *online)).collect();
    assert_eq!(on, want, "a Mac runs no assemblies and is not listed");
    assert_eq!(row["onMachines"][0]["name"], json!("Alpha"));
}

#[test]
fn missing_machines_are_every_machine_without_a_whole_install_and_writes_say_no_liveness() {
    let folder = TestFolder::new("on-machines-missing");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(NOW as u64));
    let number = engine_id(&app);
    let listed = app.admin.read(|doc| EngineIds::list(doc, &app.runners)).unwrap();
    let row = row_of(&listed, &number);
    let missing: Vec<&str> = row["missingMachines"].as_array().unwrap().iter().map(|m| m["hostId"].as_str().unwrap()).collect();
    assert_eq!(missing, ["b", "c", "d", "e", "f", "g", "h", "i", "j", "l"]);
    assert!(row.get("onMachines").is_none(), "a list without the moment says no liveness: {row}");
    let seen = app.admin.read(|doc| EngineIds::list_seen(doc, &app.runners, MachinesSeenAt::new(NOW, TTL))).unwrap();
    assert_eq!(row_of(&seen, &number)["missingMachines"], row["missingMachines"], "the same words in both lists");
    let written = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &json!({"number": number, "name": "named"}))).unwrap();
    assert!(written["engineId"].get("onMachines").is_none(), "{}", written["engineId"]);
    assert_eq!(written["engineId"]["missingMachines"], row["missingMachines"]);
}

#[test]
fn an_engine_id_without_a_version_is_on_no_machine() {
    let folder = TestFolder::new("on-machines-no-version");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(NOW as u64));
    app.admin.saving(|doc| *Topology::of(doc).hosts() = machines());
    let made = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &json!({"name": "commands only"}))).unwrap();
    let number = made["engineId"]["number"].as_str().unwrap().to_string();
    let seen = app.admin.read(|doc| EngineIds::list_seen(doc, &app.runners, MachinesSeenAt::new(NOW, TTL))).unwrap();
    assert_eq!(row_of(&seen, &number)["onMachines"], json!([]));
    assert_eq!(row_of(&seen, &number)["missingMachines"], json!([]));
}
