//! The gate of new assemblies (#223, #760): one rule on every machine — a package added by link that no engine ID names is not offered.
//! No other engine and no version is held back: the record of a failed trial, which a data file of before still keeps, holds nothing. The
//! same rule is held to contract/engine_gate.json (tests/contract.rs), which the build window's test reads the gate from as well.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::EngineGate;
use crate::domain::runner::{LINKED_SERVE, RunnerDefaults, RunnerRegistry};
use crate::store::base::Document;
use serde_json::{Value, json};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
}

/// A package added by link that nothing starts: its package says neither its start line nor cells of llama.cpp's.
fn package() -> String {
    format!(
        "format = 1\n\n[engine]\nid = \"fast-engine\"\njobs = [\"llm\"]\n\n[words.name]\nen = \"Fast engine\"\n\n[words.about]\nen = \"A fork.\"\n\n\
         [source.git]\nurl = \"https://example.org/fast-engine.git\"\ntag = \"v1\"\ncommit = \"{COMMIT}\"\n\n[license]\nspdx = \"MIT\"\n\n\
         [[install]]\nrun = \"make\"\n"
    )
}

fn by_link(package: &str) -> Value {
    json!({"from": "link", "by": "owner", "at": 50, "agreed": [], "package": package,
           "link": {"url": "https://example.org/fast-engine", "tag": "v1", "commit": COMMIT}})
}

fn id_of(number: &str, engine: &str) -> Value {
    json!({"number": number, "name": null, "engine": engine, "version": {"kind": "package"}, "place": 1})
}

/// Engine `id` added by link with `package`, and Basalt the one engine an engine ID names.
fn doc(id: &str, package: &str) -> Document {
    let mut doc = Document::new();
    doc.insert("addedEngines".into(), json!({id: by_link(package)}));
    doc.insert("engineIds".into(), json!({"next": 3, "ids": [id_of("E1", "basalt")]}));
    doc
}

/// Two machines: `box` has the version of the engine `id` whole and one of Basalt's, `other` says no list of its installs.
fn hosts(id: &str) -> Vec<Value> {
    let installed = |engine: &str, version: &str| json!({"engine": engine, "version": version, "state": "installed", "path": format!("/home/u/engines/{engine}/{version}")});
    vec![json!({"id": "box", "installedEngines": [installed(id, "v1"), installed("basalt", "0.5.5")]}), json!({"id": "other"})]
}

fn annotated(doc: &Document, id: &str) -> Vec<Value> {
    let mut hosts = hosts(id);
    EngineGate::annotate(doc, &registry(), &mut hosts);
    hosts
}

#[test]
fn a_package_by_link_no_engine_id_names_is_held_back_on_every_machine_installed_there_or_not() {
    let hosts = annotated(&doc("fast-engine", &package()), "fast-engine");
    for host in &hosts {
        assert_eq!(host["engineGate"], json!({"fast-engine": {"offered": false, "version": "v1"}}), "{host}");
    }
    let served = annotated(&doc("sierra-serve", LINKED_SERVE), "sierra-serve");
    assert_eq!(
        served[1]["engineGate"],
        json!({"sierra-serve": {"offered": false, "version": "v1"}}),
        "one that a runner starts is held back as one that nothing starts"
    );
}

#[test]
fn an_engine_id_of_the_package_opens_it_and_the_machine_keeps_the_record_it_had() {
    let mut doc = doc("fast-engine", &package());
    doc["engineIds"]["ids"].as_array_mut().unwrap().push(id_of("E2", "fast-engine"));
    assert_eq!(annotated(&doc, "fast-engine"), hosts("fast-engine"), "nothing is held back: no key of the gate");
}

/// What the trials of before kept (`engineTrials`, #223) stays in a data file and is read by nothing (#760).
#[test]
fn a_failed_trial_a_data_file_still_keeps_holds_nothing_back() {
    let mut doc = doc("fast-engine", &package());
    doc.shift_remove("addedEngines");
    let verdict = json!({"engine": "basalt", "version": "0.5.5", "job": "llm", "model": "m", "state": "failed", "why": "exit code 3", "startedAt": 100, "endedAt": 101});
    doc.insert("engineTrials".into(), json!({"box": {"basalt": {"0.5.5": {"verdict": verdict, "at": 100}}}}));
    assert_eq!(annotated(&doc, "basalt"), hosts("basalt"));
    doc.insert("engineTrials".into(), json!("not a table"));
    assert_eq!(annotated(&doc, "basalt"), hosts("basalt"), "nor does a store of them that does not read");
}

/// The registry's own runner answers for its id, whatever package a link once brought under that name (`LinkedPackages::assembly_refusal`).
#[test]
fn an_engine_of_the_program_is_never_held_back() {
    let mut doc = doc("basalt", &package().replace("fast-engine", "basalt"));
    doc["engineIds"]["ids"] = json!([]);
    assert_eq!(annotated(&doc, "basalt"), hosts("basalt"));
}

#[test]
fn a_package_that_does_not_read_is_held_back_and_names_no_version() {
    let hosts = annotated(&doc("fast-engine", "format = 1\n"), "fast-engine");
    assert_eq!(hosts[0]["engineGate"], json!({"fast-engine": {"offered": false}}), "the version is not known, and none is said");
}

#[test]
fn what_does_not_read_is_said_on_every_machine_and_holds_nothing_back() {
    for (key, words) in
        [("engineIds", "stored engineIds is unreadable"), ("addedEngines", "the stored added engines are unreadable")]
    {
        let mut doc = doc("fast-engine", &package());
        doc.insert(key.into(), json!("not a table"));
        for host in annotated(&doc, "fast-engine") {
            assert!(host.get("engineGate").is_none(), "negative: no engine is held back by a guess: {host}");
            assert!(host["engineGateError"].as_str().unwrap().contains(words), "{host}");
        }
    }
}
