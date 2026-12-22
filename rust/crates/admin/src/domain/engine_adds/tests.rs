//! The set of added engines: what an add takes and refuses, the consent it records, the one-off that made the set, a removal, and the
//! catalog's rows that read it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test may stop where it found something wrong")]

use super::EngineAdds;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::engine_icon::IconGiven;
use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
use crate::store::base::Document;
use crate::store::topology::Topology;
use crate::tests::CatalogBefore;
use serde_json::{Value, json};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const URL: &str = "https://example.org/forge/fast-engine";

fn defaults() -> RunnerDefaults {
    RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }
}

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&defaults()).unwrap()
}

/// The catalog compiled in, with whisper's package as it stood before its source: a package of the catalog that says none.
fn registry_with_whisper_sourceless() -> RunnerRegistry {
    CatalogBefore::source_of("whisper").registry(&defaults())
}

/// A package of an engine's own, as its repository would carry it at `tag`.
fn package(id: &str, tag: &str) -> String {
    format!(
        "format = 1\n\n[engine]\nid = \"{id}\"\njobs = [\"llm\"]\n\n[words.name]\nen = \"Fast engine\"\nru = \"Быстрый движок\"\n\n\
         [words.about]\nen = \"A fork that is faster between the card and the RAM.\"\n\n\
         [source.git]\nurl = \"{URL}.git\"\ntag = \"{tag}\"\ncommit = \"{COMMIT}\"\n\n[license]\nspdx = \"MIT\"\n\n\
         [[install]]\nrun = \"cmake -B build\"\n"
    )
}

fn link(tag: &str) -> Value {
    json!({"url": URL, "tag": tag, "commit": COMMIT})
}

/// A package by link as an add wrote it before #715: kept in the set with its link and its text, and read as it was.
fn added_by_link(doc: &mut Document, tag: &str) {
    let consent = json!({"spdx": "MIT", "version": tag, "by": "owner", "at": 50});
    let entry = json!({"from": "link", "by": "owner", "at": 50, "agreed": [consent], "link": link(tag),
                       "package": package("fast-engine", tag)});
    doc.insert("addedEngines".to_string(), json!({"fast-engine": entry}));
}

fn refused(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> (u16, String) {
    let error = EngineAdds::add(doc, registry, body, "owner", 100).unwrap_err();
    (error.status, error.message)
}

fn row<'a>(rows: &'a [Value], id: &str) -> &'a Value {
    rows.iter().find(|row| row["id"] == id).unwrap_or_else(|| panic!("no row {id}"))
}

#[test]
fn an_engine_of_the_catalog_is_added_once_its_licence_is_agreed_to_as_it_was_shown() {
    let (registry, mut doc) = (registry(), Document::new());
    let moonshine = |license: Value| json!({"engine": "moonshine", "license": license});
    let unasked = refused(&mut doc, &registry, &moonshine(Value::Null));
    assert_eq!(unasked, (409, "moonshine 0.1.6 is under MIT: it is added once its licence is agreed to".to_string()));
    let other = refused(&mut doc, &registry, &moonshine(json!({"spdx": "MIT", "version": "0.1.5"})));
    assert_eq!(other.0, 409, "another version than the one shown: {}", other.1);
    let added =
        EngineAdds::add(&mut doc, &registry, &moonshine(json!({"spdx": "MIT", "version": "0.1.6"})), "owner", 100).unwrap();
    let consent = json!({"spdx": "MIT", "version": "0.1.6", "by": "owner", "at": 100});
    assert_eq!(added["added"], json!({"from": "catalog", "by": "owner", "at": 100, "agreed": [consent]}));
    EngineAdds::add(&mut doc, &registry, &moonshine(json!({"spdx": "MIT", "version": "0.1.6"})), "other", 200).unwrap();
    assert_eq!(doc["addedEngines"]["moonshine"]["agreed"], json!([consent]), "one consent once");
}

#[test]
fn an_engine_of_which_the_program_says_no_licence_is_added_with_none_agreed_to() {
    let (registry, mut doc) = (registry_with_whisper_sourceless(), Document::new());
    let added = EngineAdds::add(&mut doc, &registry, &json!({"engine": "custom"}), "owner", 7).unwrap();
    assert_eq!(added["added"]["agreed"], json!([]));
    let said = refused(&mut doc, &registry, &json!({"engine": "whisper", "license": {"spdx": "MIT"}}));
    assert_eq!(said, (409, "the program says no licence of whisper: there is none to agree to".to_string()));
    assert_eq!(refused(&mut doc, &registry, &json!({"engine": "no-such"})).0, 404);
    let foreign = refused(&mut doc, &registry, &json!({"engine": "ollama"}));
    assert_eq!(foreign.0, 409, "the user's own engine is no member: {}", foreign.1);
    assert_eq!(
        refused(&mut doc, &registry, &json!({})),
        (400, "engine is required: an engine of the catalog by its id".to_string())
    );
}

/// #715: a package by link and its picture are an add's no more. A body that says one is refused by the field's name, whatever else
/// it says, and nothing is written.
#[test]
fn an_add_that_says_a_package_by_link_or_its_picture_is_refused_by_the_field_s_name() {
    let (registry, mut doc) = (registry(), Document::new());
    let licence = json!({"spdx": "MIT", "version": "0.1.6"});
    for (field, value) in
        [("toml", json!(package("fast-engine", "v2"))), ("link", link("v2")), ("packageIconFile", json!("a.png"))]
    {
        let mut body = json!({"engine": "moonshine", "license": licence});
        body[field] = value;
        let message =
            format!("{field} is no field of an add: an add says engine and license — a package by link is added no more");
        assert_eq!(refused(&mut doc, &registry, &body), (400, message));
    }
    let package_alone =
        json!({"toml": package("fast-engine", "v2"), "link": link("v2"), "license": {"spdx": "MIT", "version": "v2"}});
    assert_eq!(refused(&mut doc, &registry, &package_alone).0, 400, "a package by link alone, as the old page sent it");
    assert_eq!(refused(&mut doc, &registry, &json!("moonshine")).0, 400, "no object");
    assert!(doc.get("addedEngines").is_none(), "nothing written");
    let rows = EngineCatalog::rows(&doc, &registry).unwrap();
    assert!(!rows.iter().any(|row| row["id"] == "fast-engine"), "no package came");
    EngineAdds::add(&mut doc, &registry, &json!({"engine": "moonshine", "license": licence}), "owner", 9).unwrap();
    assert_eq!(row(&EngineCatalog::rows(&doc, &registry).unwrap(), "moonshine")["added"]["from"], json!("catalog"));
}

#[test]
fn a_package_by_link_added_before_is_read_as_an_engine_of_the_catalog() {
    let (registry, mut doc) = (registry(), Document::new());
    added_by_link(&mut doc, "v2");
    let rows = EngineCatalog::rows(&doc, &registry).unwrap();
    let fast = row(&rows, "fast-engine");
    assert_eq!(
        (fast["package"].clone(), fast["registered"].clone(), fast["jobs"].clone(), fast["license"].clone()),
        (json!("link"), json!(false), json!(["llm"]), json!("MIT"))
    );
    assert_eq!(fast["words"]["name"], json!({"en": "Fast engine", "ru": "Быстрый движок"}));
    assert_eq!(fast["added"]["link"], link("v2"));
    assert!(fast["added"].get("package").is_none(), "the page reads the package's row, not its text");
    assert!(EngineCatalog::knows(&doc, &registry, "fast-engine").unwrap(), "its comments have a subject");
    let linked = EngineAdds::linked(&doc, &registry).unwrap();
    assert_eq!(linked.plan("fast-engine").map(rules::EnginePlan::version), Some("v2"), "its assemblies start as before");
}

#[test]
fn an_engine_leaves_the_caravan_only_when_no_machine_has_a_version_of_it() {
    let (registry, mut doc) = (registry(), Document::new());
    added_by_link(&mut doc, "v2");
    EngineCatalog::put(
        &mut doc,
        &registry,
        &json!({"id": "fast-engine", "name": "Fast", "note": "the owner's"}),
        IconGiven::Kept,
    )
    .unwrap();
    let installed =
        json!({"name": "Charlie", "installedEngines": [{"engine": "fast-engine", "version": "v2", "state": "failed"}]});
    Topology::of(&mut doc).hosts().insert("charlie".to_string(), installed);
    let kept = EngineAdds::remove(&mut doc, &json!({"engine": "fast-engine"})).unwrap_err();
    assert_eq!(
        (kept.status, kept.message.as_str()),
        (409, "fast-engine is installed on Charlie (v2): remove its versions there first")
    );
    Topology::of(&mut doc).hosts().insert("charlie".to_string(), json!({"name": "Charlie", "installedEngines": []}));
    EngineAdds::remove(&mut doc, &json!({"engine": "fast-engine"})).unwrap();
    let rows = EngineCatalog::rows(&doc, &registry).unwrap();
    assert!(!rows.iter().any(|row| row["id"] == "fast-engine"), "a package by link leaves wholly, its name of the catalog too");
    assert!(!EngineCatalog::knows(&doc, &registry, "fast-engine").unwrap());
    assert_eq!(EngineAdds::remove(&mut doc, &json!({"engine": "fast-engine"})).unwrap_err().status, 404, "not added any more");
    EngineAdds::add(&mut doc, &registry, &json!({"engine": "custom"}), "owner", 60).unwrap();
    EngineAdds::remove(&mut doc, &json!({"engine": "custom"})).unwrap();
    assert_eq!(row(&EngineCatalog::rows(&doc, &registry).unwrap(), "custom")["added"], json!(false), "in the catalog, not added");
}

/// #736: the refusal the page «Движки» shows names the machine as the board does; one nobody named, by the name its scout reports.
#[test]
fn an_engine_that_stays_is_said_on_machines_by_their_names_on_the_board() {
    let mut doc = Document::new();
    added_by_link(&mut doc, "v2");
    let installed = |name: &str| json!({"name": name, "installedEngines": [{"engine": "fast-engine", "version": "v2", "state": "installed"}]});
    let mut topology = Topology::of(&mut doc);
    topology.hosts().extend([("c".to_string(), installed("Charlie")), ("d".to_string(), installed("Delta"))]);
    topology.aliases().insert("c".to_string(), json!("Студия"));
    let kept = EngineAdds::remove(&mut doc, &json!({"engine": "fast-engine"})).unwrap_err();
    assert_eq!(kept.message, "fast-engine is installed on Студия (v2), Delta (v2): remove its versions there first");
}

#[test]
fn the_catalog_s_own_door_does_not_take_a_package_by_link_away() {
    let (registry, mut doc) = (registry(), Document::new());
    added_by_link(&mut doc, "v2");
    assert_eq!(EngineCatalog::remove(&mut doc, &registry, "fast-engine").unwrap_err().status, 409);
}

#[test]
fn the_one_off_adds_every_engine_with_an_assembly_or_an_install_and_runs_once() {
    let registry = registry();
    let mut doc = Document::new();
    let mut topology = Topology::of(&mut doc);
    let slots = topology.slots();
    slots.insert("c22001".to_string(), json!({"hostId": "hotel", "config": {"RUNNER": "llama-server"}}));
    slots.insert("c22002".to_string(), json!({"hostId": "hotel", "config": {"RUNNER": "ollama"}}));
    slots.insert("c22003".to_string(), json!({"hostId": "hotel", "config": {"RUNNER": "from-a-newer-caravan"}}));
    slots.insert("c22004".to_string(), json!({"hostId": "hotel", "config": {}}));
    let record = json!({"installedEngines": [{"engine": "moonshine", "version": "0.1.6", "state": "installed"}]});
    Topology::of(&mut doc).hosts().insert("hotel".to_string(), record);
    let added = EngineAdds::migrate(&mut doc, &registry, 500).unwrap();
    assert_eq!(added, ["llama-server", "moonshine"], "a config with no runner is llama.cpp's; Ollama is the user's own");
    assert_eq!(doc["addedEngines"]["moonshine"], json!({"from": "before", "by": null, "at": 500, "agreed": []}));
    assert!(EngineAdds::migrate(&mut doc, &registry, 600).is_none(), "once");
    let mut fresh = Document::new();
    assert_eq!(EngineAdds::migrate(&mut fresh, &registry, 1), Some(Vec::new()));
    assert!(fresh.get("addedEngines").is_none(), "nothing to add: no set written");
    assert_eq!(fresh["migrations"], json!([EngineAdds::MIGRATION]));
}

#[test]
fn a_set_that_does_not_read_is_named_not_read_as_nothing_added() {
    let registry = registry();
    let mut doc = Document::new();
    doc.insert("addedEngines".to_string(), json!({"llama-server": {"from": "nowhere"}}));
    let error = EngineCatalog::rows(&doc, &registry).unwrap_err();
    assert_eq!(error.status, 500, "{}", error.message);
    assert!(error.message.starts_with("the stored added engines are unreadable"), "{}", error.message);
    assert!(EngineAdds::migrate(&mut doc, &registry, 1).is_none(), "the one-off waits for a set it can add to");
}

#[test]
fn a_stored_package_that_no_longer_reads_has_a_row_that_says_why() {
    let registry = registry();
    let mut doc = Document::new();
    let entry = json!({"from": "link", "by": "owner", "at": 1, "agreed": [], "link": link("v2"),
                       "package": package("fast-engine", "v2").replace("format = 1", "format = 2")});
    doc.insert("addedEngines".to_string(), json!({"fast-engine": entry}));
    let rows = EngineCatalog::rows(&doc, &registry).unwrap();
    let fast = row(&rows, "fast-engine");
    assert!(fast["unreadable"].as_str().unwrap().contains("format"), "{fast}");
    assert!(fast.get("words").is_none(), "nothing it can no longer be taken to say");
}

/// The models' licence a catalog package names (`[license] models`) is said on its row: the window that adds the engine shows it
/// beside the engine's own licence, before anybody agrees (#715 — the window of an add by link said it, and the confirm that took its
/// place must not lose it). A row of no package says none, and says that it says none.
#[test]
fn a_catalog_row_says_the_licence_of_the_models_its_package_names_and_a_row_of_no_package_none() {
    let (registry, doc) = (registry_with_whisper_sourceless(), Document::new());
    let rows = EngineCatalog::rows(&doc, &registry).unwrap();
    let models = row(&rows, "moonshine")["licenseModels"].as_str().unwrap_or_default().to_string();
    assert!(models.starts_with("MIT since 2026-08-24 for every streaming model"), "{models:?}");
    assert_eq!(row(&rows, "custom").get("licenseModels"), Some(&Value::Null), "no package: no models' licence, said as null");
}

#[test]
fn every_row_of_an_engine_the_caravan_installs_says_whether_it_is_added_and_the_user_s_own_do_not() {
    let (registry, doc) = (registry_with_whisper_sourceless(), Document::new());
    let rows = EngineCatalog::rows(&doc, &registry).unwrap();
    assert_eq!(row(&rows, "moonshine")["added"], json!(false));
    assert_eq!(
        (row(&rows, "moonshine")["package"].clone(), row(&rows, "moonshine")["license"].clone()),
        (json!("catalog"), json!("MIT"))
    );
    assert_eq!(row(&rows, "moonshine")["version"], json!("0.1.6"), "the version a scout installs");
    assert_eq!(row(&rows, "whisper")["version"], Value::Null, "a package that says no source installs none");
    assert_eq!(
        row(&rows, "custom")["package"],
        Value::Null,
        "an engine of the program, and no package: a command the operator writes"
    );
    assert_eq!(row(&rows, "llama-server")["package"], json!("catalog"), "llama.cpp comes as a package of the catalog (#229)");
    assert!(row(&rows, "ollama").get("added").is_none(), "the user's own engine: no member of the set");
}
