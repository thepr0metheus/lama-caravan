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

/// #653: a build's flags are read to the end of the list the scout sends — vLLM's real one holds 385 —, a flag it lacks is said to be
/// lacking, and a help that came as no list says nothing of any flag.
#[test]
fn every_flag_of_a_long_list_is_known_and_one_it_lacks_is_not() {
    let registry = registry();
    let pin = registry.plan("vllm").unwrap().version().to_string();
    let package = json!({"path": format!("/home/u/engines/vllm/{pin}"), "version": pin, "commit": null, "finishedAt": 5});
    let mut list: Vec<String> = (0..384).map(|at| format!("--a-flag-{at}")).collect();
    list.push("--max-num-seqs".into());
    let machine = |help: Value| {
        let mut row = package.clone();
        Coerce::put(&mut row, "engine", json!("vllm"));
        Coerce::put(&mut row, "state", json!("installed"));
        json!({"lastSeen": 5, "installedEngines": [row], "buildFlags": {"vllm": help}})
    };
    let host = machine(json!({"state": "read", "build": "b", "package": package, "flags": list}));
    let row = json!({});
    let vllm = ParamEngine { id: "vllm", row: &row, registry: &registry, host: Some(&host), chosen: None, now: 10, ttl: 100 };
    assert_eq!(vllm.flags().count(), 385);
    assert_eq!(vllm.evidence("--max-num-seqs")["status"], "observed", "{}", vllm.evidence("--max-num-seqs"));
    assert_eq!(vllm.evidence("--not-a-flag")["reason"], "The selected build's help does not list this flag");
    let unread =
        machine(json!({"state": "failed", "error": "its help shows the way to the list of its flags, and is not the list"}));
    let vllm = ParamEngine { host: Some(&unread), ..vllm };
    assert_eq!(
        (vllm.flags().count(), &vllm.evidence("--max-num-seqs")["reason"]),
        (0, &json!("The scout has not read help for this engine"))
    );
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
