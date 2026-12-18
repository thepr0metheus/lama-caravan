//! The set of added engines: what an add takes and refuses, the consent it records, the one-off that made the set, a removal, and the
//! catalog's rows that read it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test may stop where it found something wrong")]

use super::EngineAdds;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::engine_icon::{EngineIcon, IconGiven};
use crate::domain::runner::{PackageShelf, RunnerDefaults, RunnerRegistry};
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

/// The catalog compiled in, with whisper's package saying the repository it comes from: a link to it is whisper's. Its own source and
/// licence are taken out first (`CatalogBefore`): the test's are the only ones.
fn registry_with_whisper_from_git() -> RunnerRegistry {
    let source = format!(
        "\n[source.git]\nurl = \"https://example.org/forge/Whisper.git\"\ntag = \"v1.7\"\ncommit = \"{COMMIT}\"\n\n[license]\nspdx = \"MIT\"\n"
    );
    CatalogBefore::source_of("whisper").with("whisper", &source).registry(&defaults())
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

fn refused(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> (u16, String) {
    let error = EngineAdds::add(doc, registry, body, "owner", 100, IconGiven::Kept).unwrap_err();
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
    let added = EngineAdds::add(
        &mut doc,
        &registry,
        &moonshine(json!({"spdx": "MIT", "version": "0.1.6"})),
        "owner",
        100,
        IconGiven::Kept,
    )
    .unwrap();
    let consent = json!({"spdx": "MIT", "version": "0.1.6", "by": "owner", "at": 100});
    assert_eq!(added["added"], json!({"from": "catalog", "by": "owner", "at": 100, "agreed": [consent]}));
    EngineAdds::add(&mut doc, &registry, &moonshine(json!({"spdx": "MIT", "version": "0.1.6"})), "other", 200, IconGiven::Kept)
        .unwrap();
    assert_eq!(doc["addedEngines"]["moonshine"]["agreed"], json!([consent]), "one consent once");
    assert!(EngineAdds::agreed(&doc, "moonshine", "MIT", Some("0.1.6")).unwrap());
    assert!(!EngineAdds::agreed(&doc, "moonshine", "MIT", Some("0.1.7")).unwrap(), "negative: another version is not agreed to");
}

/// #306: the licence of another version than the package's, agreed to on its own — the licence the page showed for that version, else
/// the package's —, recorded as an add records one; whoever agreed first stays the record.
#[test]
fn the_licence_of_another_version_is_agreed_to_as_an_add_records_one() {
    let (registry, mut doc) = (registry(), Document::new());
    let agree = |doc: &mut Document, body: Value, who: &str, at: i64| EngineAdds::agree(doc, &registry, &body, who, at);
    let refused = |doc: &mut Document, body: Value| {
        let error = agree(doc, body, "owner", 1).unwrap_err();
        (error.status, error.message)
    };
    assert_eq!(refused(&mut doc, json!({"engine": "strata"})), (400, "engine and version are required".to_string()));
    assert_eq!(refused(&mut doc, json!({"version": "v0.2.23"})), (400, "engine and version are required".to_string()));
    assert_eq!(refused(&mut doc, json!({"engine": "strata", "version": "../v"})).0, 400, "a version that names no folder");
    assert_eq!(
        refused(&mut doc, json!({"engine": "strata", "version": "v0.2.23"})),
        (409, "strata is not added to the caravan: add it on /engines first — its licence is agreed to there".to_string())
    );
    EngineAdds::add(
        &mut doc,
        &registry,
        &json!({"engine": "strata", "license": {"spdx": "MIT", "version": "v0.2.19"}}),
        "owner",
        5,
        IconGiven::Kept,
    )
    .unwrap();
    assert_eq!(
        refused(&mut doc, json!({"engine": "strata", "version": "v0.2.23", "spdx": "MIT AND"})).0,
        400,
        "no SPDX expression"
    );
    let answer = agree(&mut doc, json!({"engine": "strata", "version": "v0.2.23", "spdx": "Apache-2.0"}), "owner", 10).unwrap();
    assert_eq!(
        answer["added"]["agreed"],
        json!([{"spdx": "MIT", "version": "v0.2.19", "by": "owner", "at": 5}, {"spdx": "Apache-2.0", "version": "v0.2.23", "by": "owner", "at": 10}]),
        "the licence the page showed for that version"
    );
    agree(&mut doc, json!({"engine": "strata", "version": "v0.2.23", "spdx": "Apache-2.0"}), "other", 20).unwrap();
    agree(&mut doc, json!({"engine": "strata", "version": "v0.2.24"}), "owner", 30).unwrap();
    let agreed = doc["addedEngines"]["strata"]["agreed"].as_array().unwrap().clone();
    assert_eq!(agreed.len(), 3, "one consent once, whoever agreed first: {agreed:?}");
    assert_eq!(
        agreed[2],
        json!({"spdx": "MIT", "version": "v0.2.24", "by": "owner", "at": 30}),
        "none said: the package's licence"
    );
    assert!(EngineAdds::agreed(&doc, "strata", "Apache-2.0", Some("v0.2.23")).unwrap());
    assert!(!EngineAdds::agreed(&doc, "strata", "MIT", Some("v0.2.23")).unwrap(), "negative: a consent to another licence of it");
    EngineAdds::add(&mut doc, &registry, &json!({"engine": "custom"}), "owner", 7, IconGiven::Kept).unwrap();
    assert_eq!(
        refused(&mut doc, json!({"engine": "custom", "version": "b9000"})),
        (409, "the program says no licence of custom: there is none to agree to".to_string())
    );
}

#[test]
fn an_engine_of_which_the_program_says_no_licence_is_added_with_none_agreed_to() {
    let (registry, mut doc) = (registry_with_whisper_sourceless(), Document::new());
    let added = EngineAdds::add(&mut doc, &registry, &json!({"engine": "custom"}), "owner", 7, IconGiven::Kept).unwrap();
    assert_eq!(added["added"]["agreed"], json!([]));
    let said = refused(&mut doc, &registry, &json!({"engine": "whisper", "license": {"spdx": "MIT"}}));
    assert_eq!(said, (409, "the program says no licence of whisper: there is none to agree to".to_string()));
    assert_eq!(refused(&mut doc, &registry, &json!({"engine": "no-such"})).0, 404);
    let foreign = refused(&mut doc, &registry, &json!({"engine": "ollama"}));
    assert_eq!(foreign.0, 409, "the user's own engine is no member: {}", foreign.1);
    assert_eq!(refused(&mut doc, &registry, &json!({})).0, 400, "neither an engine nor a package");
    assert_eq!(refused(&mut doc, &registry, &json!({"engine": "whisper", "toml": "x"})).0, 400, "both");
}

#[test]
fn a_link_that_is_a_package_of_the_catalog_adds_that_one_and_no_new_package_comes() {
    let (registry, mut doc) = (registry_with_whisper_from_git(), Document::new());
    assert_eq!(
        registry.catalog_by_link("git@example.org:forge/whisper.git"),
        vec!["whisper"],
        "one repository, written otherwise"
    );
    let toml = package("whisper-cpp", "v1.7");
    let link = json!({"url": "https://example.org/forge/whisper", "tag": "v1.7", "commit": COMMIT});
    let new = refused(&mut doc, &registry, &json!({"toml": toml, "link": link, "license": {"spdx": "MIT", "version": "v1.7"}}));
    assert_eq!(new.0, 409, "{}", new.1);
    assert!(new.1.contains("is the catalog's whisper"), "{}", new.1);
    let body = json!({"engine": "whisper", "link": link, "license": {"spdx": "MIT", "version": "v1.7"}});
    let added = EngineAdds::add(&mut doc, &registry, &body, "owner", 9, IconGiven::Kept).unwrap();
    assert_eq!(added["added"]["link"], link, "the link it was added by");
    assert!(doc["addedEngines"]["whisper"].get("package").is_none(), "no package text: the catalog's own stands");
    let stranger = json!({"engine": "whisper", "link": {"url": URL, "tag": "v1", "commit": COMMIT}, "license": {"spdx": "MIT", "version": "v1.7"}});
    assert_eq!(refused(&mut doc, &registry, &stranger).0, 409, "negative: a link that is not whisper's");
}

/// A package that installs from an archive or by pip says the repository it is made in (`engine.repository`): a link to it is the
/// package's as a link to a `[source.git]` is — one rule for every source, the address written either way. The catalog's Basalt and
/// Moonshine say theirs.
#[test]
fn a_link_to_the_repository_a_package_is_made_in_is_that_package_whatever_it_installs_from() {
    let (registry, mut doc) = (registry(), Document::new());
    assert_eq!(registry.catalog_by_link("https://github.com/jesdga95/basalt"), vec!["basalt"], "an archive's package");
    assert_eq!(
        registry.catalog_by_link("git@github.com:Moonshine-AI/moonshine.git"),
        vec!["moonshine"],
        "pip's, its address written otherwise"
    );
    let none: Vec<&str> = Vec::new();
    assert_eq!(
        registry.catalog_by_link("https://github.com/jesdga95/basalt-fork"),
        none,
        "negative: another repository is none's"
    );
    // The version the catalog's package pins, read from it: the licence agreed to is that version's.
    let pinned = PackageShelf::built_in().unwrap().plans()["basalt"].version().to_string();
    let link = json!({"url": "https://github.com/jesdga95/basalt", "tag": format!("v{pinned}"), "commit": COMMIT});
    let licence = json!({"spdx": "MIT", "version": pinned});
    let new = refused(
        &mut doc,
        &registry,
        &json!({"toml": package("basalt-fork", &format!("v{pinned}")), "link": link, "license": licence}),
    );
    assert_eq!(new.0, 409, "{}", new.1);
    assert!(new.1.contains("is the catalog's basalt"), "a link to it adds no new package: {}", new.1);
    let added = EngineAdds::add(
        &mut doc,
        &registry,
        &json!({"engine": "basalt", "link": link, "license": licence}),
        "owner",
        9,
        IconGiven::Kept,
    )
    .unwrap();
    assert_eq!(added["added"]["link"], link, "added by the link to the repository it is made in");
}

/// One repository may be several engines of the catalog: Strata's is Strata's and Strata · DeepSeek's. A link to it finds both, by their
/// ids, and adds either — the second as well as the first —, never a new package.
#[test]
fn a_repository_of_two_engines_is_a_link_to_either_and_to_no_new_package() {
    let (registry, mut doc) = (registry(), Document::new());
    assert_eq!(registry.catalog_by_link("https://github.com/Niko1221/Strata"), vec!["strata", "strata-ds"]);
    let facts = registry.catalog_facts("strata-ds").unwrap();
    let Some(rules::EngineSource::Git { tag, commit, .. }) = facts.plan.as_ref().map(|plan| &plan.source) else {
        panic!("Strata · DeepSeek installs from its repository")
    };
    let link = json!({"url": "https://github.com/Niko1221/Strata", "tag": tag, "commit": commit});
    let licence = json!({"spdx": facts.license, "version": facts.version()});
    let body = json!({"engine": "strata-ds", "link": link, "license": licence});
    let added = EngineAdds::add(&mut doc, &registry, &body, "owner", 9, IconGiven::Kept).unwrap();
    assert_eq!(added["added"]["link"], link, "the repository's second engine, by its link");
    let new = refused(&mut doc, &registry, &json!({"toml": package("strata-fork", tag), "link": link, "license": licence}));
    assert!(new.1.contains("is the catalog's strata, strata-ds: add one of them"), "{}", new.1);
}

#[test]
fn a_package_by_link_is_kept_with_its_link_and_read_as_an_engine_of_the_catalog() {
    let (registry, mut doc) = (registry(), Document::new());
    let body = json!({"toml": package("fast-engine", "v2"), "link": link("v2"), "license": {"spdx": "MIT", "version": "v2"}});
    let added = EngineAdds::add(&mut doc, &registry, &body, "owner", 50, IconGiven::Kept).unwrap();
    assert_eq!((added["engine"].clone(), added["added"]["from"].clone()), (json!("fast-engine"), json!("link")));
    assert!(added["added"].get("package").is_none(), "the page reads the package's row, not its text");
    assert_eq!(doc["addedEngines"]["fast-engine"]["package"], json!(package("fast-engine", "v2")));
    let rows = EngineCatalog::rows(&doc, &registry).unwrap();
    let fast = row(&rows, "fast-engine");
    assert_eq!(
        (fast["package"].clone(), fast["registered"].clone(), fast["jobs"].clone(), fast["license"].clone()),
        (json!("link"), json!(false), json!(["llm"]), json!("MIT"))
    );
    assert_eq!(fast["words"]["name"], json!({"en": "Fast engine", "ru": "Быстрый движок"}));
    assert_eq!(fast["added"]["link"], link("v2"));
    assert!(EngineCatalog::knows(&doc, &registry, "fast-engine").unwrap(), "its comments have a subject");
    let linked = EngineAdds::linked(&doc, &registry).unwrap();
    assert_eq!(linked.plan("fast-engine").map(rules::EnginePlan::version), Some("v2"), "a machine installs it from its plan");
}

#[test]
fn a_package_by_link_is_refused_by_its_place_when_it_is_not_its_own_or_not_what_was_looked_at() {
    let (registry, mut doc) = (registry(), Document::new());
    let ask = |toml: String, link: Value| json!({"toml": toml, "link": link, "license": {"spdx": "MIT", "version": "v2"}});
    let at = |doc: &mut Document, body: &Value| {
        let error = EngineAdds::add(doc, &registry, body, "owner", 1, IconGiven::Kept).unwrap_err();
        error.said.map(|said| said.params["at"].clone()).unwrap_or_else(|| panic!("no place: {}", error.message))
    };
    let keyed = package("fast-engine", "v2").replace("[words.name]", "[words]\nlabel_key = \"runnerLlama\"\n\n[words.name]");
    assert_eq!(at(&mut doc, &ask(keyed, link("v2"))), "words.label_key", "a word of the caravan's dictionary");
    let nameless = package("fast-engine", "v2").replace("[words.name]\nen = \"Fast engine\"\nru = \"Быстрый движок\"\n\n", "");
    assert_eq!(at(&mut doc, &ask(nameless, link("v2"))), "words.name");
    let unlicensed = package("fast-engine", "v2").replace("[license]\nspdx = \"MIT\"\n\n", "");
    assert_eq!(at(&mut doc, &ask(unlicensed, link("v2"))), "license.spdx");
    assert_eq!(
        at(&mut doc, &ask(package("fast-engine", "v2"), link("v3"))),
        "source.git.tag",
        "another tag than the one looked at"
    );
    let moved = json!({"url": URL, "tag": "v2", "commit": "f".repeat(40)});
    assert_eq!(at(&mut doc, &ask(package("fast-engine", "v2"), moved)), "source.git.commit");
    assert_eq!(at(&mut doc, &ask(package("whisper", "v2"), link("v2"))), "engine.id", "an id the caravan has of its own");
    assert_eq!(
        at(&mut doc, &ask(package("fast-engine", "v2").replace("format = 1", "format = 1\ncolour = 1"), link("v2"))),
        "colour"
    );
    let unlinked = refused(&mut doc, &registry, &json!({"toml": package("fast-engine", "v2")}));
    assert_eq!(unlinked.0, 400, "a package by link says the link: {}", unlinked.1);
    assert!(doc.get("addedEngines").is_none(), "nothing refused is kept");
}

#[test]
fn an_engine_leaves_the_caravan_only_when_no_machine_has_a_version_of_it() {
    let (registry, mut doc) = (registry(), Document::new());
    let body = json!({"toml": package("fast-engine", "v2"), "link": link("v2"), "license": {"spdx": "MIT", "version": "v2"}});
    EngineAdds::add(&mut doc, &registry, &body, "owner", 50, IconGiven::Kept).unwrap();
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
    EngineAdds::add(&mut doc, &registry, &json!({"engine": "custom"}), "owner", 60, IconGiven::Kept).unwrap();
    EngineAdds::remove(&mut doc, &json!({"engine": "custom"})).unwrap();
    assert_eq!(row(&EngineCatalog::rows(&doc, &registry).unwrap(), "custom")["added"], json!(false), "in the catalog, not added");
}

#[test]
fn the_catalog_s_own_door_does_not_take_a_package_by_link_away() {
    let (registry, mut doc) = (registry(), Document::new());
    let body = json!({"toml": package("fast-engine", "v2"), "link": link("v2"), "license": {"spdx": "MIT", "version": "v2"}});
    EngineAdds::add(&mut doc, &registry, &body, "owner", 50, IconGiven::Kept).unwrap();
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

#[test]
fn linked_package_has_no_authority_to_replace_operator_aliases() {
    let (registry, mut doc) = (registry(), Document::new());
    crate::tests::OwnerAliases::put(&mut doc, &registry);
    let entries = doc["paramEntries"].clone();
    let tag = "v1";
    let body = json!({"toml":package("fast-engine",tag),"link":link(tag),"license":{"spdx":"MIT","version":tag}});
    EngineAdds::add(&mut doc, &registry, &body, "operator", 1000, IconGiven::Kept).unwrap();
    assert_eq!(doc["paramEntries"], entries);
}

#[test]
fn replacing_a_linked_package_keeps_the_icon_override_until_cleared() {
    let (registry, mut doc) = (registry(), Document::new());
    let add = |tag: &str, icon: &str| {
        json!({
            "toml": package("fast-engine", tag).replace("jobs =", &format!("icon = {icon:?}\njobs =")),
            "link": link(tag), "license": {"spdx": "MIT", "version": tag},
        })
    };
    let first = add("v1", "🌙");
    EngineAdds::add(&mut doc, &registry, &first, "owner", 100, IconGiven::Chosen(EngineIcon::emoji("🧪").unwrap())).unwrap();
    let second = add("v2", "🦙");
    EngineAdds::add(&mut doc, &registry, &second, "owner", 200, IconGiven::Kept).unwrap();
    let rows = EngineCatalog::rows(&doc, &registry).unwrap();
    assert_eq!(row(&rows, "fast-engine")["icon"], "🧪");
    assert_eq!(row(&rows, "fast-engine")["version"], "v2");
    EngineCatalog::put(&mut doc, &registry, &json!({"id":"fast-engine","name":"Fast engine"}), IconGiven::Cleared).unwrap();
    let rows = EngineCatalog::rows(&doc, &registry).unwrap();
    assert_eq!(row(&rows, "fast-engine")["icon"], "🦙");
}

/// Issue #325: a fork added by link is a runner of the registry (#322), and its id stays its package's: a new text of it from the same
/// repository replaces its own, while an id of the program's own is still refused, and a package of another repository does not take
/// a linked id over.
#[test]
fn a_fork_added_by_link_takes_a_new_text_of_its_own_and_its_id_stays_its_package_s() {
    let (registry, mut doc) = (registry(), Document::new());
    let fork = crate::domain::runner::LINKED_FORK;
    let fork_link = json!({"url": "https://example.org/sierra-fork", "tag": "v1", "commit": COMMIT});
    let body = |text: &str, link: &Value| json!({"toml": text, "link": link, "license": {"spdx": "MIT", "version": "v1"}});
    EngineAdds::add(&mut doc, &registry, &body(fork, &fork_link), "owner", 100, IconGiven::Kept).unwrap();
    EngineAdds::linked(&doc, &registry).unwrap();
    assert!(
        registry.knows("sierra-fork") && !registry.own("sierra-fork"),
        "a runner of the registry, no engine of the program's own"
    );
    let renamed = fork.replace("en = \"Sierra fork\"", "en = \"Sierra fork, edited\"");
    EngineAdds::add(&mut doc, &registry, &body(&renamed, &fork_link), "owner", 200, IconGiven::Kept).unwrap();
    assert_eq!(doc["addedEngines"]["sierra-fork"]["package"], json!(renamed), "the new text replaces its own");
    let elsewhere = json!({"url": "https://example.org/other-fork", "tag": "v1", "commit": COMMIT});
    let (status, words) = refused(
        &mut doc,
        &registry,
        &body(&renamed.replace("example.org/sierra-fork.git", "example.org/other-fork.git"), &elsewhere),
    );
    assert_eq!(
        (status, words.as_str()),
        (
            409,
            "sierra-fork is added already from https://example.org/sierra-fork: a package of another repository takes an id of its own"
        )
    );
    let own = package("llama-server", "v1");
    let (status, words) =
        refused(&mut doc, &registry, &json!({"toml": own, "link": link("v1"), "license": {"spdx": "MIT", "version": "v1"}}));
    assert!(
        status == 400 && words.contains("an engine of the caravan's own"),
        "negative: the program's own id: {status} {words}"
    );
}
