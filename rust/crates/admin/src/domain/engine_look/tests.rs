//! What the caravan makes of a look: the catalog's package for a link of its own, the repository's package with its source pinned where
//! it said none, a draft for the rest; and the check of an edited package, by the reading an add holds it to.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::domain::runner::RunnerDefaults;
use crate::tests::CatalogBefore;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const URL: &str = "https://example.org/forge/fast-engine";
const MIT: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy";

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
}

/// What a scout says of a repository at `v2`, with `package` its own when it carries one.
fn said(package: Option<&str>) -> Value {
    let package = package.map_or(Value::Null, |text| json!({"file": "caravan-engine.toml", "text": text, "whole": true}));
    json!({"ok": true, "url": URL, "tag": "v2", "commit": COMMIT, "tags": [{"tag": "v2", "commit": COMMIT}], "moreTags": 0,
           "files": ["CMakeLists.txt", "LICENSE", "README.md"], "package": package,
           "license": {"file": "LICENSE", "text": MIT, "whole": true},
           "readme": {"file": "README.md", "text": "# Fast\n\nA fast engine.\n", "whole": true}})
}

const OWN: &str = "format = 1\n\n[engine]\nid = \"fast-engine\"\njobs = [\"llm\"]\n\n[words.name]\nen = \"Fast\"\n\n[license]\nspdx = \"MIT\"\n\n\
                   [[install]]\nrun = \"cmake -B build\"\n";

#[test]
fn a_repository_s_own_package_is_read_its_source_pinned_where_it_looked() {
    let (registry, doc) = (registry(), Document::new());
    let answer = EngineLook::answer(&doc, &registry, "hotel", URL, &said(Some(OWN)), "").unwrap();
    assert_eq!((answer["found"].clone(), answer["engine"].clone()), (json!("repository"), json!("fast-engine")));
    let toml = answer["toml"].as_str().unwrap();
    assert!(toml.starts_with(OWN.trim_end()) && toml.contains(&format!("commit = \"{COMMIT}\"")), "{toml}");
    let check = &answer["check"];
    assert_eq!(
        (check["ok"].clone(), check["license"].clone(), check["version"].clone()),
        (json!(true), json!("MIT"), json!("v2"))
    );
    let commands: Vec<&str> = check["commands"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert_eq!(commands[1], format!("$ git fetch --depth 1 --no-tags {URL} +refs/tags/v2:refs/tags/v2"));
    assert_eq!(commands.last(), Some(&"$ sh -c cmake -B build"), "what the scout runs, said before it runs");
    assert_eq!((answer["added"].clone(), answer["editable"].clone()), (json!(false), json!(true)));
    assert_eq!(answer["look"]["license"], json!({"file": "LICENSE", "spdx": "MIT"}));
    assert!(answer["brief"].as_str().unwrap().contains(&format!("{URL}, tag v2, commit {COMMIT}")));
}

#[test]
fn a_repository_with_no_package_is_drafted_and_the_draft_is_checked_as_an_add_would_hold_it() {
    let (registry, doc) = (registry(), Document::new());
    let answer = EngineLook::answer(&doc, &registry, "hotel", URL, &said(None), "").unwrap();
    assert_eq!((answer["found"].clone(), answer["engine"].clone()), (json!("draft"), json!("fast-engine")));
    assert_eq!(answer["check"]["ok"], json!(true), "the draft reads: {}", answer["check"]);
    assert!(answer["gaps"].as_array().unwrap().iter().any(|gap| gap["at"] == "start.command"), "{}", answer["gaps"]);
    let edited = answer["toml"].as_str().unwrap().replace("[words.name]\nen = \"fast-engine\"\n", "");
    let link = json!({"url": URL, "tag": "v2", "commit": COMMIT});
    let checked = EngineLook::check(&registry, &json!({"toml": edited, "link": link})).unwrap();
    assert_eq!(
        (checked["check"]["ok"].clone(), checked["check"]["at"].clone(), checked["check"]["why"].clone()),
        (json!(false), json!("words.name"), json!("required")),
        "a refusal by its place, as the add would refuse it"
    );
    assert_eq!(
        EngineLook::check(&registry, &json!({"toml": edited})).unwrap_err().status,
        400,
        "a check says the link it holds to"
    );
}

#[test]
fn a_package_whose_id_is_the_caravan_s_own_is_refused_at_its_id() {
    let (registry, doc) = (registry(), Document::new());
    let answer =
        EngineLook::answer(&doc, &registry, "hotel", URL, &said(Some(&OWN.replace("fast-engine", "whisper"))), "").unwrap();
    assert_eq!((answer["check"]["ok"].clone(), answer["check"]["at"].clone()), (json!(false), json!("engine.id")));
}

/// The catalog compiled in, with whisper's package installing `URL` at `v2`: a link to it is whisper's. Its own source and licence are
/// taken out first (`CatalogBefore`): the test's are the only ones.
fn registry_with_whisper_from(commit: &str) -> RunnerRegistry {
    let source =
        format!("\n[source.git]\nurl = \"{URL}.git\"\ntag = \"v2\"\ncommit = \"{commit}\"\n\n[license]\nspdx = \"MIT\"\n");
    CatalogBefore::source_of("whisper")
        .with("whisper", &source)
        .registry(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() })
}

#[test]
fn a_link_to_a_package_of_the_catalog_is_that_package_read_only_with_its_pin_beside_the_look() {
    let doc = Document::new();
    let answer = EngineLook::answer(&doc, &registry_with_whisper_from(COMMIT), "hotel", URL, &said(Some(OWN)), "").unwrap();
    assert_eq!(
        (answer["found"].clone(), answer["engine"].clone(), answer["editable"].clone()),
        (json!("catalog"), json!("whisper"), json!(false))
    );
    assert_eq!(answer["check"]["license"], json!("MIT"), "the catalog's package, not the repository's own");
    assert_eq!(answer["check"]["pin"], json!({"tag": "v2", "commit": COMMIT, "looked": true}));
    assert_eq!(answer["added"], json!(false));
    let moved = EngineLook::answer(&doc, &registry_with_whisper_from(&"f".repeat(40)), "hotel", URL, &said(None), "").unwrap();
    assert_eq!(moved["check"]["pin"]["looked"], json!(false), "negative: the tag stands elsewhere than the package pins");
}

#[test]
fn a_link_to_the_repository_an_archive_s_package_is_made_in_is_that_package_and_another_is_a_draft() {
    let (registry, doc) = (registry(), Document::new());
    let basalt = EngineLook::answer(&doc, &registry, "hotel", "https://github.com/jesdga95/basalt.git", &said(None), "").unwrap();
    assert_eq!(
        (basalt["found"].clone(), basalt["engine"].clone(), basalt["editable"].clone()),
        (json!("catalog"), json!("basalt"), json!(false)),
        "the catalog's package, read-only"
    );
    let pinned = PackageShelf::built_in().unwrap().plans()["basalt"].version().to_string();
    assert_eq!(basalt["check"]["version"], json!(pinned), "its archive's version, the one its package pins");
    assert!(basalt["check"].get("pin").is_none(), "an archive pins no tag of the repository: {}", basalt["check"]);
    let ids = |answer: &Value| answer["engines"].as_array().unwrap().iter().map(|one| one["id"].clone()).collect::<Vec<_>>();
    assert_eq!(ids(&basalt), [json!("basalt")]);
    let other = EngineLook::answer(&doc, &registry, "hotel", "https://github.com/jesdga95/other", &said(None), "").unwrap();
    assert_eq!(
        (other["found"].clone(), other["engines"].clone()),
        (json!("draft"), json!([])),
        "negative: another repository is drafted"
    );
}

const STRATA: &str = "https://github.com/Niko1221/Strata";

/// One repository may be several engines of the catalog: the look offers them all — each by its name and what it is, its version and
/// whether it is in the caravan —, reads the first in the catalog's order that is not added yet, and reads the one the person chose.
#[test]
fn a_repository_of_two_engines_offers_both_and_reads_the_one_chosen() {
    let (registry, mut doc) = (registry(), Document::new());
    let strata = EngineLook::answer(&doc, &registry, "hotel", STRATA, &said(None), "").unwrap();
    let engines = strata["engines"].as_array().unwrap();
    assert_eq!(strata["engine"], json!("strata"), "the first of the catalog's order");
    assert_eq!(
        engines.iter().map(|one| one["id"].clone()).collect::<Vec<_>>(),
        [json!("strata"), json!("strata-ds")],
        "both, in the catalog's order"
    );
    let ds = &engines[1];
    assert_eq!(
        (ds["labelKey"].clone(), ds["aboutKey"].clone(), ds["added"].clone()),
        (json!("runnerStrataDs"), json!("runnerStrataDsBenefits"), json!(false))
    );
    assert_eq!(ds["version"], json!(registry.catalog_facts("strata-ds").unwrap().version()), "its own version");
    let chosen = EngineLook::answer(&doc, &registry, "hotel", STRATA, &said(None), "strata-ds").unwrap();
    assert_eq!((chosen["engine"].clone(), chosen["check"]["engine"].clone()), (json!("strata-ds"), json!("strata-ds")));
    assert!(chosen["toml"].as_str().unwrap().contains("id = \"strata-ds\""), "its package, read-only");
    doc.insert("addedEngines".into(), json!({"strata": {"from": "catalog", "by": "owner", "at": 1, "agreed": []}}));
    let next = EngineChoice::of(&doc, &registry, STRATA, "").unwrap();
    assert_eq!(next.read(), Some("strata-ds"), "the first not added yet");
    let offered = next.json(&registry);
    assert_eq!(
        (offered[0]["added"]["from"].clone(), offered[1]["added"].clone()),
        (json!("catalog"), json!(false)),
        "the one in the caravan said so, the other not"
    );
    let entry = json!({"from": "catalog", "by": "owner", "at": 1, "agreed": []});
    let both = json!({"strata": entry, "strata-ds": entry});
    doc.insert("addedEngines".into(), both);
    assert_eq!(EngineChoice::of(&doc, &registry, STRATA, "").unwrap().read(), Some("strata"), "all added: the first, said added");
}

/// The catalog's order is the operator's (`engineCatalog.order`): the one he placed first is read first.
#[test]
fn the_engine_read_by_default_is_the_first_of_the_operator_s_order() {
    let (registry, mut doc) = (registry(), Document::new());
    doc.insert("engineCatalog".into(), json!({"groups": {}, "order": ["strata-ds", "strata"]}));
    let choice = EngineChoice::of(&doc, &registry, STRATA, "").unwrap();
    assert_eq!(choice.read(), Some("strata-ds"));
    assert_eq!(choice.json(&registry)[0]["id"], json!("strata-ds"));
}

#[test]
fn an_engine_chosen_that_the_repository_is_not_is_refused_in_words() {
    let (registry, doc) = (registry(), Document::new());
    let unknown = EngineChoice::of(&doc, &registry, STRATA, "nope").err().unwrap();
    assert_eq!((unknown.status, unknown.message.as_str()), (404, "no engine \"nope\" in the catalog"));
    let elsewhere = EngineChoice::of(&doc, &registry, STRATA, "basalt").err().unwrap();
    assert_eq!(elsewhere.status, 409, "{}", elsewhere.message);
    assert!(elsewhere.message.starts_with("basalt is not made in https://github.com/Niko1221/Strata"), "{}", elsewhere.message);
    let error = EngineLook::answer(&doc, &registry, "hotel", STRATA, &said(None), "nope").unwrap_err();
    assert_eq!(error.status, 404, "the look refuses it too");
    let none = EngineChoice::of(&doc, &registry, "https://example.org/forge/other", "").unwrap();
    assert_eq!((none.read(), none.json(&registry)), (None, json!([])), "negative: a repository the catalog does not know");
}

#[test]
fn a_look_at_the_catalog_s_repository_asks_for_the_tag_its_package_pins() {
    let registry = registry_with_whisper_from(COMMIT);
    let read = EngineChoice::of(&Document::new(), &registry, URL, "").unwrap().read().map(str::to_string);
    assert_eq!(read.as_deref(), Some("whisper"), "the link is whisper's");
    assert_eq!(EngineLook::tag_to_look(&registry, read.as_deref(), ""), "v2", "the package's pin, not the newest");
    assert_eq!(EngineLook::tag_to_look(&registry, read.as_deref(), "v9"), "v9", "a tag asked is the tag looked at");
    assert_eq!(EngineLook::tag_to_look(&registry, None, ""), "", "negative: no engine of the catalog read: the newest");
    assert_eq!(EngineLook::tag_to_look(&registry, Some("basalt"), ""), "", "negative: an archive pins no tag of the repository");
}

#[test]
fn a_look_that_says_no_tag_is_no_look() {
    let (registry, doc) = (registry(), Document::new());
    let error = EngineLook::answer(&doc, &registry, "hotel", URL, &json!({"ok": true}), "").unwrap_err();
    assert_eq!(error.status, 502, "{}", error.message);
}
