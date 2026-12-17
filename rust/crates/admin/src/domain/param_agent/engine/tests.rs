//! Which help report a start's build is read by (#229, #306).
#![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::domain::runner::RunnerDefaults;

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
}

fn engine<'a>(registry: &'a RunnerRegistry, row: &'a Value, host: &'a Value, chosen: Option<&str>) -> ParamEngine<'a> {
    ParamEngine { id: "llama-server", row, registry, host: Some(host), chosen: chosen.map(str::to_string), now: 0, ttl: 0 }
}

#[test]
fn the_parameter_agent_reads_the_same_package_name_as_the_catalog() {
    let registry = registry();
    let host = json!({});
    let package = json!({"words": {"name": {"en": "Engine", "ru": "Движок"}}});
    assert_eq!(engine(&registry, &package, &host, None).identity()["words"], package["words"]);
    let legacy = json!({"labelKey": "runnerLlama"});
    let identity = engine(&registry, &legacy, &host, None).identity();
    assert_eq!(identity["labelKey"], legacy["labelKey"]);
    assert!(identity.get("words").is_none());
}

/// A start runs only on a version of its package in use on the machine (#424), and only the help of that version is the start's: not
/// a help of the build of before, which names no package — on a machine with no version in use either, where no start goes —, nor one
/// of another version, nor any for a chosen version the machine lost.
#[test]
fn only_the_help_of_the_version_in_use_is_the_start_s() {
    let registry = registry();
    let row = json!({});
    let pin = registry.plan("llama-server").unwrap().version().to_string();
    let path = format!("/home/u/engines/llama-server/{pin}");
    let before = json!({"state": "read", "build": "/home/u/llama.cpp/build/bin/llama-server:1:2"});
    let packaged =
        json!({"state": "read", "build": "b", "package": {"path": path, "version": pin, "commit": "c", "finishedAt": 5}});
    let legacy = json!({"installedEngines": []});
    assert!(
        !engine(&registry, &row, &legacy, None).matching_package(&legacy, &before),
        "negative: no version in use, and the help of the build of before is no start's"
    );
    assert!(!engine(&registry, &row, &legacy, None).matching_package(&legacy, &packaged), "negative: a version not in use");
    let installed = json!({"installedEngines": [
        {"engine": "llama-server", "version": pin, "state": "installed", "path": path, "commit": "c", "finishedAt": 5}
    ]});
    assert!(
        engine(&registry, &row, &installed, None).matching_package(&installed, &packaged),
        "the version in use, as installed"
    );
    assert!(!engine(&registry, &row, &installed, None).matching_package(&installed, &before), "negative: the build of before");
    let lost = engine(&registry, &row, &installed, Some("b12854"));
    assert!(
        !lost.matching_package(&installed, &before) && !lost.matching_package(&installed, &packaged),
        "negative: a lost choice"
    );
}
