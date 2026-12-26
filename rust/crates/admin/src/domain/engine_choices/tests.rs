//! `EngineUse` and machine-level `EngineChoices::uses` / `standing` / `standings`, backed by `engineIds` (#648 step 1).
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::{EngineChoices, EnginePins, EngineUse};
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
use crate::store::base::Document;
use rules::AppError;
use serde_json::{Value, json};

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
}

fn row(version: &str, state: &str) -> Value {
    json!({"engine": "moonshine", "version": version, "state": state, "path": format!("/home/u/engines/moonshine/{version}")})
}

fn doc_with(installed: Value) -> Document {
    let mut doc = Document::new();
    let hosts = json!({"box": {"id": "box", "name": "Box", "installedEngines": installed}, "far": {"id": "far"}});
    doc.insert("topology".into(), json!({"hosts": hosts}));
    doc
}

/// The key a page says a refusal by, and the params of its words.
fn keyed(refused: &AppError) -> Value {
    let answer = refused.answer();
    json!([answer["key"], answer["params"]])
}

#[test]
fn a_start_runs_on_the_exact_version_of_its_engine_id_else_on_the_one_its_package_pins() {
    let installed = json!([row("0.1.5", "installed"), row("0.1.6", "installed"), row("0.1.7", "failed")]);
    let folder = |version: &str| format!("/home/u/engines/moonshine/{version}");
    let pin = Some("0.1.6");
    assert_eq!(
        EngineUse::of(Some(&installed), "moonshine", pin, Some("0.1.5")),
        EngineUse::Chosen { version: "0.1.5".into(), folder: folder("0.1.5") },
        "the exact version wins over the pin"
    );
    assert_eq!(
        EngineUse::of(Some(&installed), "moonshine", pin, None),
        EngineUse::Pin { version: "0.1.6".into(), folder: folder("0.1.6") },
        "package rule: the package's version"
    );
    for (said, chosen, why) in [
        (installed.clone(), "0.1.7", "an exact version whose install failed"),
        (installed.clone(), "0.1.4", "an exact version removed since"),
        (Value::Null, "0.1.5", "an exact version on a machine whose scout says nothing of its installs"),
    ] {
        let found = EngineUse::of(Some(&said), "moonshine", pin, Some(chosen));
        assert_eq!(found, EngineUse::Missing { version: chosen.into() }, "{why}");
        assert_eq!(
            (found.folder(), found.version(), found.chosen()),
            (None, None, Some(chosen)),
            "negative: {why} runs on nothing"
        );
        let refused = found.refusal("moonshine", "Box").unwrap();
        assert_eq!(refused.status, 409);
        for word in ["moonshine", chosen, "Box", "install the version on the machine or reassign the engine id on /engines"] {
            assert!(refused.message.contains(word), "the refusal names {word}: {}", refused.message);
        }
        let params = json!({"engine": "moonshine", "machine": "Box", "version": chosen});
        assert_eq!(keyed(&refused), json!(["engineStartNotWhole", params]), "a page says it in the reader's language: {why}");
    }
    assert!(
        EngineUse::of(Some(&installed), "moonshine", pin, None).refusal("moonshine", "Box").is_none(),
        "negative: a start that goes is refused by nothing"
    );
    assert_eq!(
        EngineUse::of(Some(&installed), "moonshine", pin, Some("0.1.5")).json(),
        json!({"state": "chosen", "version": "0.1.5", "chosen": "0.1.5"})
    );
    assert_eq!(
        EngineUse::Missing { version: "0.1.4".into() }.json(),
        json!({"state": "missing", "version": null, "chosen": "0.1.4"})
    );
    assert_eq!(
        EngineUse::None { pin: Some("0.1.6".into()), listed: true }.json(),
        json!({"state": "none", "version": null, "chosen": null})
    );
}

#[test]
fn a_start_with_no_version_in_use_runs_on_nothing_and_is_refused_in_words() {
    let pin = Some("0.1.6");
    let only = "moonshine runs only from a version of its package";
    for (installed, why) in [
        (json!([row("0.1.5", "installed")]), "another version, not chosen"),
        (json!([row("0.1.6", "failed")]), "the pin's install failed"),
        (json!([]), "nothing installed"),
    ] {
        let found = EngineUse::of(Some(&installed), "moonshine", pin, None);
        assert_eq!(found, EngineUse::None { pin: Some("0.1.6".into()), listed: true }, "{why}");
        assert_eq!((found.folder(), found.version(), found.chosen(), found.word()), (None, None, None, "none"), "{why}");
        let refused = found.refusal("moonshine", "Box").unwrap();
        assert_eq!(refused.status, 409, "{why}");
        assert_eq!(
            refused.message,
            format!(
                "{only}: none is in use on Box — 0.1.6, its package's version, is not installed there whole and no other is chosen: install it on /engines, «Install an engine»"
            ),
            "{why}"
        );
        let params = json!({"engine": "moonshine", "machine": "Box", "version": "0.1.6"});
        assert_eq!(keyed(&refused), json!(["engineStartNoneInUse", params]), "{why}");
    }
    let unsaid = EngineUse::of(Some(&Value::Null), "moonshine", pin, None);
    assert_eq!(unsaid, EngineUse::None { pin: Some("0.1.6".into()), listed: false });
    let refused = unsaid.refusal("moonshine", "Box").unwrap();
    assert_eq!(
        refused.message,
        format!(
            "{only}, and the scout of Box says nothing of the versions it installed: update the scout, then install one on /engines"
        )
    );
    assert_eq!(keyed(&refused), json!(["engineStartNotSaid", {"engine": "moonshine", "machine": "Box"}]));
    assert_eq!(EngineUse::of(None, "moonshine", pin, None), unsaid, "a record with no list at all is a scout that does not say");
    let sourceless = EngineUse::of(Some(&json!([row("0.1.6", "installed")])), "moonshine", None, None);
    assert_eq!(sourceless, EngineUse::None { pin: None, listed: true }, "a package that says no source pins nothing");
    let refused = sourceless.refusal("moonshine", "Box").unwrap();
    assert_eq!(refused.message, format!("{only}, and its package names no source to install one from"));
    assert_eq!(keyed(&refused), json!(["engineStartNoSource", {"engine": "moonshine", "machine": "Box"}]));
}

#[test]
fn what_each_engine_a_machine_names_starts_on_is_said_beside_its_installs() {
    let registry = registry();
    let mut doc = doc_with(json!([row("0.1.5", "installed"), row("0.1.6", "installed")]));
    doc.insert(
        EngineIds::KEY.into(),
        json!({"next": 3, "ids": [
            {"number": "E1", "name": null, "engine": "moonshine", "version": {"kind": "exact", "value": "0.1.5"}, "place": 1},
            {"number": "E2", "name": null, "engine": "strata", "version": {"kind": "exact", "value": "v0.2.18"}, "place": 2}
        ]}),
    );
    doc["topology"].as_object_mut().unwrap().insert(
        "serverSlots".into(),
        json!({
            "c1": {"hostId": "box", "engineId": "E1", "config": {"RUNNER": "moonshine"}},
            "c2": {"hostId": "box", "engineId": "E2", "config": {"RUNNER": "strata"}}
        }),
    );
    let record = doc["topology"]["hosts"]["box"].clone();
    let pins = EnginePins::of(&doc, &registry).unwrap();
    let uses = EngineChoices::uses(&doc, &pins, "box", &record).unwrap();
    assert_eq!(
        uses,
        json!({"moonshine": {"state": "chosen", "version": "0.1.5", "chosen": "0.1.5"},
               "strata": {"state": "missing", "version": null, "chosen": "v0.2.18"}}),
        "an engine of the list, and one on an exact engine ID of the machine"
    );
    doc.insert(
        EngineIds::KEY.into(),
        json!({"next": 2, "ids": [
            {"number": "E1", "name": null, "engine": "moonshine", "version": {"kind": "package"}, "place": 1}
        ]}),
    );
    doc["topology"].as_object_mut().unwrap().insert("serverSlots".into(), json!({}));
    let uses = EngineChoices::uses(&doc, &pins, "box", &record).unwrap();
    assert_eq!(uses, json!({"moonshine": {"state": "pin", "version": "0.1.6", "chosen": null}}));
    let far = doc["topology"]["hosts"]["far"].clone();
    assert_eq!(EngineChoices::uses(&doc, &pins, "far", &far).unwrap(), json!({}), "a scout that says nothing names no engine");
}

#[test]
fn how_a_machine_stands_with_a_package_is_its_whole_versions_and_their_use_or_nothing() {
    let registry = registry();
    let mut doc = doc_with(json!([row("0.1.5", "installed"), row("0.1.6", "installed"), row("0.1.7", "failed")]));
    let record = doc["topology"]["hosts"]["box"].clone();
    let standing = EngineChoices::standing(&doc, &registry, "box", &record, "moonshine");
    assert_eq!(
        standing,
        json!({"versions": ["0.1.5", "0.1.6"], "use": {"state": "pin", "version": "0.1.6", "chosen": null}, "pin": "0.1.6"})
    );
    doc.insert(
        EngineIds::KEY.into(),
        json!({"next": 2, "ids": [
            {"number": "E1", "name": null, "engine": "moonshine", "version": {"kind": "exact", "value": "0.1.5"}, "place": 1}
        ]}),
    );
    assert_eq!(EngineChoices::standing(&doc, &registry, "box", &record, "moonshine")["use"]["state"], json!("chosen"));
    doc.insert(EngineIds::KEY.into(), json!(["box"]));
    let unread = EngineChoices::standing(&doc, &registry, "box", &record, "moonshine");
    assert_eq!(unread["use"]["state"], json!("unreadable"), "negative: never «no choice»: {unread}");
    assert_eq!(unread["versions"], json!(["0.1.5", "0.1.6"]));
    let both = json!({"installedEngines": [row("0.1.6", "installed"), {"engine": "strata", "version": "v1", "state": "failed", "path": "/x"}]});
    let all = EngineChoices::standings(&doc, &registry, "box", &both);
    assert_eq!(
        all.as_object().map(|said| said.keys().cloned().collect::<Vec<_>>()),
        Some(vec!["moonshine".to_string()]),
        "{all}"
    );
    let failed = json!({"installedEngines": [row("0.1.7", "failed")]});
    assert_eq!(EngineChoices::standing(&doc, &registry, "box", &failed, "moonshine"), Value::Null, "negative: no version whole");
    assert_eq!(
        EngineChoices::standing(&doc, &registry, "far", &json!({"id": "far"}), "moonshine"),
        Value::Null,
        "negative: a scout that says nothing"
    );
}
