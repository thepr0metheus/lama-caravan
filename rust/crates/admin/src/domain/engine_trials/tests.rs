//! The trials the controller keeps (#223): what a package's memory rule makes of a trial's figures, one record per version kept once a
//! trial, a record that no longer reads said so, and a store that does not read refused.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::EngineTrials;
use crate::domain::runner::{CardShare, MemoryRule};
use crate::store::base::Document;
use rules::{TrialFigures, TrialState, TrialVerdict};
use serde_json::json;

fn verdict(version: &str, state: &str, started_at: i64) -> TrialVerdict {
    let why = if state == "passed" { "" } else { "no health in 600 s" };
    TrialVerdict::read(&json!({
        "engine": "sample", "version": version, "job": "llm", "model": "m/a/q.gguf", "state": state, "why": why,
        "startedAt": started_at, "endedAt": started_at + 60, "on": {"card": 0, "name": "RTX 3090"},
        "figures": {"healthSeconds": 12.5, "askSeconds": 0.4, "vramMiB": [{"card": 0, "mib": 1500}], "ramMiB": 900},
        "caches": [], "answer": "Hello.", "log": ["ready"],
    }))
    .unwrap()
}

#[test]
fn the_memory_rule_of_a_package_decides_what_of_a_trial_is_kept() {
    let figures = verdict("1.0", "passed", 1).figures;
    assert_eq!(EngineTrials::memory(Some(MemoryRule::Gguf), &figures), json!({"rule": "gguf", "kept": "rule"}));
    assert_eq!(
        EngineTrials::memory(Some(MemoryRule::Fixed(2048)), &figures),
        json!({"rule": "fixed", "kept": "rule", "fixedMiB": 2048}),
        "a fixed rule keeps its own figure, whatever the trial weighed"
    );
    assert_eq!(
        EngineTrials::memory(Some(MemoryRule::Free { floor_mib: Some(6144), reserve_mib: None }), &figures),
        json!({"rule": "free", "kept": "rule", "floorMiB": 6144}),
        "an engine that takes what is free keeps the least its start asks: what it took was what the trial's card had free (#410)"
    );
    assert_eq!(
        EngineTrials::memory(Some(MemoryRule::Free { floor_mib: None, reserve_mib: Some(256) }), &figures),
        json!({"rule": "free", "kept": "rule", "floorMiB": null}),
        "negative: no least named is no least, never 0 and never the trial's figure"
    );
    assert_eq!(
        EngineTrials::memory(Some(MemoryRule::Share(CardShare::new(0.9))), &figures),
        json!({"rule": "share", "kept": "rule", "share": 0.9}),
        "an engine that takes a share of its card keeps its share: what it took was that share of the trial's card (#411)"
    );
    assert_eq!(
        EngineTrials::memory(Some(MemoryRule::Measure), &figures),
        json!({"rule": "measure", "kept": "measured", "vramMiB": 1500, "ramMiB": 900})
    );
    assert_eq!(
        EngineTrials::memory(None, &figures),
        json!({"rule": null, "kept": "measured", "vramMiB": 1500, "ramMiB": 900}),
        "no rule: the trial's figure stands for the version"
    );
    assert_eq!(
        EngineTrials::memory(None, &TrialFigures::default()),
        json!({"rule": null, "kept": "unweighed", "vramMiB": null, "ramMiB": null}),
        "negative: nothing weighed is not weighed — never 0"
    );
}

#[test]
fn a_version_keeps_its_last_trial_once_however_often_a_report_says_it() {
    let mut doc = Document::new();
    let first = verdict("1.0", "failed", 100);
    let record = EngineTrials::record(&first, None, "2.1.60", 160);
    assert!(EngineTrials::keep(&mut doc, "box", &first, record.clone()).unwrap(), "the first trial is kept");
    assert!(!EngineTrials::keep(&mut doc, "box", &first, record).unwrap(), "the same trial said again changes nothing");
    assert_eq!(EngineTrials::state(&doc, "box", "sample", "1.0").unwrap(), Some(TrialState::Failed));
    let again = verdict("1.0", "passed", 200);
    assert!(EngineTrials::keep(&mut doc, "box", &again, EngineTrials::record(&again, None, "2.1.60", 260)).unwrap());
    assert_eq!(
        EngineTrials::state(&doc, "box", "sample", "1.0").unwrap(),
        Some(TrialState::Passed),
        "the last trial is the version's"
    );
    assert_eq!(EngineTrials::state(&doc, "box", "sample", "2.0").unwrap(), None, "negative: a version never tried has none");
    assert_eq!(EngineTrials::state(&doc, "far", "sample", "1.0").unwrap(), None, "negative: a trial is its machine's alone");
    let kept = EngineTrials::of_host(&doc, "box").unwrap();
    assert_eq!(kept["sample"]["1.0"]["verdict"]["startedAt"], json!(200));
    assert_eq!(
        (kept["sample"]["1.0"]["caravan"].clone(), kept["sample"]["1.0"]["keptAt"].clone()),
        (json!("2.1.60"), json!(260))
    );
    assert_eq!(EngineTrials::of_host(&doc, "far").unwrap(), json!({}), "a machine never tried keeps an empty table");
}

#[test]
fn a_machine_keeps_a_bounded_number_of_versions_of_an_engine() {
    let mut doc = Document::new();
    for at in 0..70 {
        let tried = verdict(&format!("1.{at}"), "passed", at);
        EngineTrials::keep(&mut doc, "box", &tried, EngineTrials::record(&tried, None, "x", at)).unwrap();
    }
    let kept = EngineTrials::of_host(&doc, "box").unwrap();
    let versions = kept["sample"].as_object().unwrap();
    assert_eq!(versions.len(), 64, "the oldest go first");
    assert!(versions.contains_key("1.69") && !versions.contains_key("1.0"));
}

#[test]
fn a_record_that_no_longer_reads_is_said_so_and_a_store_that_does_not_read_is_refused() {
    let mut doc = Document::new();
    doc.insert("engineTrials".into(), json!({"box": {"sample": {"1.0": {"verdict": {"engine": "sample"}}, "2.0": {}}}}));
    let kept = EngineTrials::of_host(&doc, "box").unwrap();
    assert!(kept["sample"]["1.0"]["unreadable"].as_str().unwrap().starts_with("verdict.version"), "{kept}");
    assert_eq!(kept["sample"]["2.0"], json!({"unreadable": "a record with no verdict"}));
    assert_eq!(
        EngineTrials::state(&doc, "box", "sample", "1.0").unwrap(),
        None,
        "an unreadable record is no state, never a pass"
    );
    doc.insert("engineTrials".into(), json!({"box": {"sample": {"../x": {}}}}));
    let refused = EngineTrials::of_host(&doc, "box").unwrap_err();
    assert_eq!(refused.status, 500, "{}", refused.message);
    doc.insert("engineTrials".into(), json!(["not a table"]));
    assert_eq!(EngineTrials::of_host(&doc, "box").unwrap_err().status, 500);
}
