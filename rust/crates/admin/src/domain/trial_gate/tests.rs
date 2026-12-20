//! The gate of new assemblies by the trial of the version they would start on (#223): a failed trial holds a catalog engine back, an
//! engine added by link stays back until its version passed, a version never tried is offered and says so, an engine that starts on no
//! version of its package has no gate. An engine an engine ID starts by its own line (#721) is held to contract/trial_gate.json
//! (tests/contract.rs), the table the build window's test reads the gate from as well.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::TrialGate;
use crate::domain::engine_trials::EngineTrials;
use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
use crate::store::base::Document;
use rules::TrialVerdict;
use serde_json::{Value, json};

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
}

fn installed(engine: &str, version: &str) -> Value {
    json!({"engine": engine, "version": version, "state": "installed", "path": format!("/home/u/engines/{engine}/{version}")})
}

/// The machine `box` with Basalt's pinned version and a version of an engine added by link (`linked`, exact engine ID) installed whole.
fn doc() -> Document {
    let mut doc = Document::new();
    let record = json!({"id": "box", "installedEngines": [installed("basalt", "0.5.5"), installed("linked", "v1"), installed("moonshine", "0.1.5")]});
    doc.insert("topology".into(), json!({"hosts": {"box": record}}));
    doc.insert(
        "engineIds".into(),
        json!({"next": 3, "ids": [
            {"number": "E1", "name": null, "engine": "basalt", "version": {"kind": "package"}, "place": 1},
            {"number": "E2", "name": null, "engine": "linked", "version": {"kind": "exact", "value": "v1"}, "place": 2}
        ]}),
    );
    doc
}

fn tried(doc: &mut Document, engine: &str, version: &str, state: &str, at: i64) {
    let why = if state == "passed" { "" } else { "the engine ended before it answered its health: exit code 3" };
    let verdict = TrialVerdict::read(&json!({
        "engine": engine, "version": version, "job": "llm", "model": "m", "state": state, "why": why, "startedAt": at, "endedAt": at + 1,
    }))
    .unwrap();
    EngineTrials::keep(doc, "box", &verdict, EngineTrials::record(&verdict, None, "x", at)).unwrap();
}

fn gates(doc: &Document) -> Value {
    let mut hosts = vec![doc["topology"]["hosts"]["box"].clone()];
    TrialGate::annotate(doc, &registry(), &mut hosts);
    hosts.remove(0)["engineGate"].clone()
}

#[test]
fn a_failed_trial_holds_a_catalog_engine_back_and_a_version_never_tried_is_offered_and_says_so() {
    let mut doc = doc();
    let untried = gates(&doc);
    assert_eq!(
        untried["basalt"],
        json!({"offered": true, "trial": "untried", "version": "0.5.5"}),
        "no trial run yet: offered, said"
    );
    tried(&mut doc, "basalt", "0.5.5", "failed", 100);
    let failed = gates(&doc);
    assert_eq!(failed["basalt"]["offered"], json!(false), "{failed}");
    assert_eq!(failed["basalt"]["why"], json!("the engine ended before it answered its health: exit code 3"));
    tried(&mut doc, "basalt", "0.5.5", "passed", 200);
    assert_eq!(
        gates(&doc)["basalt"],
        json!({"offered": true, "trial": "passed", "version": "0.5.5"}),
        "a later pass opens it again"
    );
    tried(&mut doc, "basalt", "0.5.5", "refused", 300);
    let refused = gates(&doc);
    assert_eq!((refused["basalt"]["offered"].clone(), refused["basalt"]["trial"].clone()), (json!(true), json!("refused")));
    assert!(
        refused.get("moonshine").is_none(),
        "negative: moonshine starts on no version of its package here — no gate: {refused}"
    );
}

#[test]
fn an_engine_added_by_link_is_offered_only_once_its_version_passed() {
    let mut doc = doc();
    assert_eq!(gates(&doc)["linked"], json!({"offered": false, "trial": "untried", "version": "v1"}));
    tried(&mut doc, "linked", "v1", "refused", 100);
    assert_eq!(gates(&doc)["linked"]["offered"], json!(false), "a refused trial is no pass");
    tried(&mut doc, "linked", "v1", "passed", 200);
    assert_eq!(gates(&doc)["linked"]["offered"], json!(true));
}

#[test]
fn a_record_that_does_not_read_offers_a_catalog_engine_says_why_and_a_store_that_does_not_read_is_said_on_the_machine() {
    let mut doc = doc();
    doc.insert("engineTrials".into(), json!({"box": {"basalt": {"0.5.5": {"verdict": {"engine": "basalt"}}}}}));
    let gate = gates(&doc)["basalt"].clone();
    assert_eq!((gate["offered"].clone(), gate["trial"].clone()), (json!(true), json!("unreadable")), "{gate}");
    assert!(gate["why"].as_str().unwrap().starts_with("verdict.version"), "{gate}");
    doc.insert("engineTrials".into(), json!("not a table"));
    let mut hosts = vec![doc["topology"]["hosts"]["box"].clone()];
    TrialGate::annotate(&doc, &registry(), &mut hosts);
    assert!(hosts[0].get("engineGate").is_none(), "negative: no gate is drawn by a guess");
    assert!(hosts[0]["engineGateError"].as_str().unwrap().contains("unreadable"), "{}", hosts[0]);
}

#[test]
fn a_machine_that_starts_no_version_of_a_package_keeps_the_record_it_had() {
    let mut doc = Document::new();
    doc.insert(
        "topology".into(),
        json!({"hosts": {"box": {"id": "box", "installedEngines": [installed("moonshine", "0.1.5")]}}}),
    );
    let mut hosts = vec![doc["topology"]["hosts"]["box"].clone()];
    TrialGate::annotate(&doc, &registry(), &mut hosts);
    assert!(
        hosts[0].get("engineGate").is_none() && hosts[0].get("engineGateError").is_none(),
        "no gate, no new key: {}",
        hosts[0]
    );
}
