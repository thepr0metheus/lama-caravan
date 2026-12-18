//! Who trusts a package an agent installs (#296): one request to one exact package, what an approval adds and what it no longer holds,
//! the ceiling of the requests, and what an administrator's word is refused for.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::{AskedPackage, EngineTrust, TrustAsk, TrustStanding};
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_icon::IconGiven;
use crate::domain::runner::{LinkSeen, RunnerDefaults, RunnerRegistry};
use crate::store::base::Document;
use serde_json::{Value, json};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const URL: &str = "https://example.org/forge/fast-engine";

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
}

/// A package of an engine's own at `tag`, its install step `step`.
fn package(id: &str, tag: &str, step: &str) -> String {
    format!(
        "format = 1\n\n[engine]\nid = \"{id}\"\njobs = [\"llm\"]\n\n[words.name]\nen = \"Fast engine\"\n\n\
         [source.git]\nurl = \"{URL}\"\ntag = \"{tag}\"\ncommit = \"{COMMIT}\"\n\n[license]\nspdx = \"MIT\"\n\n\
         [[install]]\nrun = \"{step}\"\n"
    )
}

fn ask(id: &str, step: &str) -> TrustAsk {
    TrustAsk::Package {
        toml: package(id, "v2", step),
        link: LinkSeen { url: URL.into(), tag: "v2".into(), commit: COMMIT.into() },
    }
}

fn asked(doc: &mut Document, registry: &RunnerRegistry, ask: &TrustAsk) -> TrustStanding {
    let package = AskedPackage::of(doc, registry, ask).unwrap();
    EngineTrust::ask(doc, &package, "box", ("a1", "Codex"), 100).unwrap()
}

fn request(standing: &TrustStanding) -> Value {
    match standing {
        TrustStanding::Asked(request) => request.clone(),
        other => panic!("no request: {other:?}"),
    }
}

fn approve(doc: &mut Document, registry: &RunnerRegistry, id: &Value) -> Result<Value, rules::AppError> {
    let body = json!({"id": id, "decision": "approve", "license": {"spdx": "MIT", "version": "v2"}});
    EngineTrust::decide(doc, registry, &body, "owner", 200)
}

#[test]
fn one_exact_package_is_one_request() {
    let (registry, mut doc) = (registry(), Document::new());
    let first = request(&asked(&mut doc, &registry, &ask("fast", "cmake -B build")));
    assert_eq!(first["state"], "pending");
    assert!(first["id"].as_str().unwrap().starts_with("tr") && first["id"].as_str().unwrap().len() == 18, "{first}");
    assert_eq!(request(&asked(&mut doc, &registry, &ask("fast", "cmake -B build")))["id"], first["id"], "the same package");
    let other = request(&asked(&mut doc, &registry, &ask("fast", "cmake -B out")));
    assert_ne!(other["id"], first["id"], "another text is another package");
    assert_eq!(EngineTrust::list(&doc).unwrap().len(), 2);
    assert_eq!(EngineTrust::list(&doc).unwrap()[0]["id"], other["id"], "the newest first");
}

#[test]
fn an_approval_adds_the_package_and_one_that_no_longer_holds_is_asked_again() {
    let (registry, mut doc) = (registry(), Document::new());
    let pending = request(&asked(&mut doc, &registry, &ask("fast", "cmake -B build")));
    let decided = approve(&mut doc, &registry, &pending["id"]).unwrap();
    assert_eq!((decided["request"]["state"].clone(), decided["added"]["by"].clone()), (json!("approved"), json!("owner")));
    assert_eq!(EngineAdds::package_text(&doc, "fast").unwrap(), Some(package("fast", "v2", "cmake -B build")));
    assert_eq!(
        asked(&mut doc, &registry, &ask("fast", "cmake -B build")),
        TrustStanding::Trusted,
        "the same text is trusted now"
    );
    assert_eq!(approve(&mut doc, &registry, &pending["id"]).unwrap_err().status, 409, "decided once");
    EngineAdds::remove(&mut doc, &json!({"engine": "fast"})).unwrap();
    let again = request(&asked(&mut doc, &registry, &ask("fast", "cmake -B build")));
    assert_eq!(
        (again["id"].clone(), again["state"].clone(), again["askedAgain"].clone()),
        (pending["id"].clone(), json!("pending"), json!(true))
    );
}

#[test]
fn a_package_trusted_otherwise_closes_its_request() {
    let (registry, mut doc) = (registry(), Document::new());
    let pending = request(&asked(&mut doc, &registry, &ask("fast", "cmake -B build")));
    let add = json!({"toml": package("fast", "v2", "cmake -B build"), "link": {"url": URL, "tag": "v2", "commit": COMMIT},
        "license": {"spdx": "MIT", "version": "v2"}});
    EngineAdds::add(&mut doc, &registry, &add, "owner", 150, IconGiven::Kept).unwrap();
    assert_eq!(asked(&mut doc, &registry, &ask("fast", "cmake -B build")), TrustStanding::Trusted);
    let kept = EngineTrust::list(&doc).unwrap();
    assert_eq!((kept[0]["id"].clone(), kept[0]["state"].clone()), (pending["id"].clone(), json!("approved")));
    assert!(
        kept[0]["decided"]["why"].as_str().unwrap().contains("on /engines"),
        "named, not drawn as an approval of nobody: {}",
        kept[0]
    );
}

#[test]
fn the_requests_have_a_ceiling_and_a_pending_one_is_never_dropped() {
    let (registry, mut doc) = (registry(), Document::new());
    let ids: Vec<Value> =
        (0..64).map(|at| request(&asked(&mut doc, &registry, &ask("fast", &format!("make {at}"))))["id"].clone()).collect();
    let package = AskedPackage::of(&doc, &registry, &ask("fast", "make 64")).unwrap();
    let full = EngineTrust::ask(&mut doc, &package, "box", ("a1", "Codex"), 100).unwrap_err();
    assert_eq!(full.status, 409, "every request is pending: {}", full.message);
    EngineTrust::decide(&mut doc, &registry, &json!({"id": ids[3], "decision": "refuse", "why": "no"}), "owner", 300).unwrap();
    EngineTrust::ask(&mut doc, &package, "box", ("a1", "Codex"), 100).unwrap();
    let kept: Vec<Value> = EngineTrust::list(&doc).unwrap().iter().map(|row| row["id"].clone()).collect();
    assert_eq!(kept.len(), 64);
    assert!(!kept.contains(&ids[3]), "the decided one went");
    assert!(ids.iter().enumerate().filter(|(at, _)| *at != 3).all(|(_, id)| kept.contains(id)), "no pending one went");
}

#[test]
fn an_administrator_s_word_is_refused_by_name() {
    let (registry, mut doc) = (registry(), Document::new());
    let pending = request(&asked(&mut doc, &registry, &ask("fast", "cmake -B build")));
    let decide = |doc: &mut Document, body: Value| EngineTrust::decide(doc, &registry, &body, "owner", 200).unwrap_err();
    assert_eq!(decide(&mut doc, json!({"decision": "approve"})).message, "id is required");
    assert_eq!(decide(&mut doc, json!({"id": pending["id"], "decision": "maybe"})).status, 400);
    assert_eq!(decide(&mut doc, json!({"id": "tr0000000000000000", "decision": "approve"})).status, 404);
    let unagreed = decide(&mut doc, json!({"id": pending["id"], "decision": "approve"}));
    assert_eq!(unagreed.status, 409, "a licence nobody agreed to: {}", unagreed.message);
    let rows = doc.get_mut("engineTrustRequests").unwrap().as_object_mut().unwrap();
    rows.values_mut().next().unwrap()["commands"] = json!(["$ something else"]);
    let changed =
        decide(&mut doc, json!({"id": pending["id"], "decision": "approve", "license": {"spdx": "MIT", "version": "v2"}}));
    assert_eq!(changed.status, 409, "what the administrator was shown is what is approved: {}", changed.message);
    assert!(!EngineAdds::is_added(&doc, "fast").unwrap(), "negative: nothing was added");
}

#[test]
fn an_ask_names_an_engine_or_a_package_one_of_the_two() {
    let read = |body: Value| TrustAsk::read(&body);
    assert_eq!(read(json!({"engine": "moonshine"})).unwrap(), TrustAsk::Engine("moonshine".into()));
    assert!(read(json!({"engine": "moonshine", "toml": "x"})).is_err(), "both");
    assert!(read(json!({})).is_err(), "neither");
    assert!(read(json!({"engine": "Moon Shine"})).is_err(), "no engine's id");
    assert!(read(json!({"engine": "moonshine", "link": {"url": URL}})).is_err(), "a link with an engine's id");
    assert!(read(json!({"toml": "x"})).is_err(), "a package with no link");
    let (registry, doc) = (registry(), Document::new());
    let missing = AskedPackage::of(&doc, &registry, &TrustAsk::Engine("no-such".into())).unwrap_err();
    assert_eq!(missing.status, 404);
    let catalog = AskedPackage::of(&doc, &registry, &TrustAsk::Engine("moonshine".into())).unwrap();
    assert!(!catalog.trusted(&doc).unwrap(), "negative: a catalog engine not added is not trusted");
}

#[test]
fn the_same_text_looked_at_another_commit_is_another_package() {
    let (registry, mut doc) = (registry(), Document::new());
    let text = format!(
        "format = 1\n\n[engine]\nid = \"boxed\"\njobs = [\"llm\"]\n\n[words.name]\nen = \"Boxed\"\n\n\
         [source.archive]\nurl = \"https://example.org/boxed-1.0.tar.gz\"\nsha256 = \"{}\"\nversion = \"1.0\"\n\n[license]\nspdx = \"MIT\"\n",
        "ab".repeat(32)
    );
    let at = |commit: &str| TrustAsk::Package {
        toml: text.clone(),
        link: LinkSeen { url: URL.into(), tag: "v1".into(), commit: commit.into() },
    };
    let first = request(&asked(&mut doc, &registry, &at(COMMIT)));
    let body = json!({"id": first["id"], "decision": "approve", "license": {"spdx": "MIT", "version": "1.0"}});
    EngineTrust::decide(&mut doc, &registry, &body, "owner", 200).unwrap();
    assert_eq!(asked(&mut doc, &registry, &at(COMMIT)), TrustStanding::Trusted);
    let moved = request(&asked(&mut doc, &registry, &at("1123456789abcdef0123456789abcdef01234567")));
    assert_eq!(
        moved["state"], "pending",
        "an approval holds for the commit it was given at, and the same text read elsewhere asks again"
    );
    assert_ne!(moved["id"], first["id"]);
}
