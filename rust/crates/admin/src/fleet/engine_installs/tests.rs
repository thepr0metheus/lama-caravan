//! The installs as the controller asks a stand-in scout: what is refused before the machine is asked, what goes to it, what is kept of
//! its answers.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;
use crate::domain::author::Author;
use crate::domain::engine_icon::IconGiven;
use crate::fleet::reports::HostReport;
use crate::tests::{TestApp, TestFolder};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// A scout that answers every request with `answer`, and keeps each request whole, its head and its body: a plan comes in the body.
struct WholeScout {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
}

impl WholeScout {
    fn answering(status: &str, body: &Value) -> Self {
        Self::routed(&[("/", status, body.clone())])
    }

    /// A scout that answers each request with the answer of the first path its target starts with, 404 where none does.
    fn routed(answers: &[(&str, &str, Value)]) -> Self {
        let http = |status: &str, body: &Value| {
            let text = body.to_string();
            format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            )
        };
        let answers: Vec<(String, String)> =
            answers.iter().map(|(path, status, body)| (path.to_string(), http(status, body))).collect();
        let missing = http("404 Not Found", &json!({"error": "no such route"}));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&asked);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let request = Self::whole(&mut stream);
                let target = request.split_whitespace().nth(1).unwrap_or_default().to_string();
                let answer =
                    answers.iter().find(|(path, _)| target.starts_with(path.as_str())).map_or(&missing, |(_, answer)| answer);
                // Kept before it is answered: a test that reads the requests once its call came back finds this one there (pipeline
                // 1979 read none, the answer having come first).
                kept.lock().unwrap().push(request);
                drop(stream.write_all(answer.as_bytes()));
            }
        });
        Self { address, asked }
    }

    /// The request's head and as much body as its `Content-Length` says.
    fn whole(stream: &mut std::net::TcpStream) -> String {
        let mut bytes = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            if let Some((head, body)) = text.split_once("\r\n\r\n") {
                let length = head
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase().strip_prefix("content-length:").map(|said| said.trim().to_string())
                    })
                    .and_then(|said| said.parse::<usize>().ok())
                    .unwrap_or(0);
                if body.len() >= length {
                    return text;
                }
            }
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => return String::from_utf8_lossy(&bytes).into_owned(),
                Ok(count) => bytes.extend_from_slice(&chunk[..count]),
            }
        }
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

/// A controller with the machine `box`, its scout at `agent_url` and of `version`.
fn with_machine(name: &str, agent_url: &str, version: &str) -> (TestFolder, Arc<App>) {
    let folder = TestFolder::new(name);
    let app = TestApp::over(&folder.path, &[]);
    let host = json!({"id": "box", "agentUrl": agent_url, "scoutVersion": version});
    app.admin.change(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), host);
    });
    (folder, app)
}

fn plan() -> EnginePlan {
    let commit = "0123456789abcdef0123456789abcdef01234567";
    EnginePlan::read(&json!({"engine": "sample", "source": {"git": {"url": "https://x/s.git", "tag": "v1", "commit": commit}}}))
        .unwrap()
}

#[test]
fn an_install_is_refused_by_name_before_the_machine_is_asked() {
    let scout = WholeScout::answering("200 OK", &json!({"running": true}));
    let (_folder, app) = with_machine("installs-refused", &scout.address, "2.55.0");
    let installs = EngineInstalls::of(&app);
    let refused = |body: Value| installs.install(&body, &Author::Operator("owner"), None).unwrap_err();
    assert_eq!(
        (refused(json!({"hostId": "box"})).status, refused(json!({"hostId": "box"})).message),
        (400, "engine is required".to_string())
    );
    let unknown = refused(json!({"hostId": "box", "engine": "no-such"}));
    assert_eq!((unknown.status, unknown.message.as_str()), (404, "no engine \"no-such\" in the catalog"));
    // An engine the program knows and no package with a source installs (a custom command is the operator's own line): the caravan does
    // not install it — as a package of the catalog that says no source is told.
    let sourceless = refused(json!({"hostId": "box", "engine": "custom"}));
    assert_eq!(sourceless.status, 409, "an engine the program knows, with no source to install: {}", sourceless.message);
    assert!(sourceless.message.starts_with("custom: its package says no source"), "{}", sourceless.message);
    let not_added = refused(json!({"hostId": "box", "engine": "whisper"}));
    assert_eq!(
        (not_added.status, not_added.message.as_str()),
        (409, "whisper is not added to the caravan: add it on /engines first — its licence is agreed to there"),
        "a package with a source is installed only once it is added"
    );
    let old = installs.install_plan("box", &plan()).unwrap_err();
    assert_eq!(
        (old.status, old.message.as_str()),
        (409, "box: its scout 2.55.0 does not install engines — update the scout to 2.56.0")
    );
    assert_eq!(installs.install_plan("ghost", &plan()).unwrap_err().status, 404, "a machine that never reported");
    assert_eq!(installs.install_plan("", &plan()).unwrap_err().message, "hostId is required");
    assert!(scout.asked().is_empty(), "nothing went to the machine");
}

#[test]
fn a_plan_goes_to_the_scout_and_its_refusal_keeps_its_status_and_words() {
    let lacks = json!({"error": "this machine lacks what sample@v1 needs: cmake (not on the PATH)."});
    let scout = WholeScout::answering("409 Conflict", &lacks);
    let (_folder, app) = with_machine("installs-lacks", &scout.address, "2.56.0");
    let refused = EngineInstalls::of(&app).install_plan("box", &plan()).unwrap_err();
    assert_eq!(refused.status, 409, "not now, in the machine's words — not a broken scout");
    assert_eq!(refused.message, "box: this machine lacks what sample@v1 needs: cmake (not on the PATH).");
    let job = json!({"running": true, "tag": "sample@v1", "startedAt": 5, "lines": []});
    let scout = WholeScout::answering("200 OK", &job);
    let (_folder, app) = with_machine("installs-started", &scout.address, "2.56.0");
    let started = EngineInstalls::of(&app).install_plan("box", &plan()).unwrap();
    assert_eq!(
        started,
        json!({"ok": true, "hostId": "box", "engine": "sample", "version": "v1", "job": job, "copy": false, "trial": null}),
        "a scout of before 2.65.0 is handed no trial"
    );
    let request = scout.asked().remove(0);
    assert!(request.starts_with("POST /api/engines/install "), "{request}");
    let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body, json!({"plan": plan().json()}), "the plan as the package said it");
    assert_eq!(EnginePlan::read(&body["plan"]).unwrap(), plan(), "and as the scout reads it back");
}

/// The caravan's copy of the version goes with an install (#225) when one serves the plan and the scout takes it: a scout of before is
/// sent the plan alone, and a copy of other pins is not handed.
#[test]
fn an_install_is_handed_the_copy_that_serves_its_plan_when_its_scout_takes_one() {
    use crate::engine_copies::EngineCopies;
    use crate::engine_copies::inventory::{CopyInventory, CopyPiece, PieceKind};
    let scout = WholeScout::answering("200 OK", &json!({"running": true}));
    let folder = TestFolder::new("installs-copy");
    let copies = folder.path.join("copies");
    std::fs::create_dir_all(&copies).unwrap();
    let app = TestApp::over(&folder.path, &[("CARAVAN_ENGINE_COPIES_DIR", copies.to_str().unwrap())]);
    let host = |version: &str| json!({"id": "box", "agentUrl": scout.address, "scoutVersion": version});
    app.admin.change(|doc| Topology::of(doc).hosts().insert("box".to_string(), host("2.60.0")));
    let store = EngineCopies::of(&app).store();
    let arrived = store.incoming().unwrap();
    std::fs::write(&arrived, b"snapshot").unwrap();
    let sum = net::Sha256::of(b"snapshot");
    store.keep(&arrived, &sum).unwrap();
    let piece = CopyPiece {
        kind: PieceKind::Git,
        name: "source.tar.gz".to_string(),
        url: Some("https://x/s.git".to_string()),
        sha256: sum.clone(),
        bytes: 8,
        facts: serde_json::Map::new(),
    };
    store.write(&CopyInventory::of(&plan(), "MIT", vec![piece], "owner", 1)).unwrap();
    let handed = EngineInstalls::of(&app).install_plan("box", &plan()).unwrap();
    assert_eq!(handed["copy"], json!(true), "{handed}");
    let body: Value = serde_json::from_str(scout.asked().remove(0).split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body["copy"], json!({"pieces": [{"kind": "git", "name": "source.tar.gz", "sha256": sum}]}));
    assert_eq!(body["plan"], plan().json(), "the plan goes as it went before");
    app.admin.change(|doc| Topology::of(doc).hosts().insert("box".to_string(), host("2.59.0")));
    let alone = EngineInstalls::of(&app).install_plan("box", &plan()).unwrap();
    assert_eq!(alone["copy"], json!(false), "negative: a scout of before takes no copy");
    let body: Value = serde_json::from_str(scout.asked().remove(1).split_once("\r\n\r\n").unwrap().1).unwrap();
    assert!(body.get("copy").is_none(), "{body}");
    app.admin.change(|doc| Topology::of(doc).hosts().insert("box".to_string(), host("2.60.0")));
    let mut other = plan().json();
    other["source"]["git"]["commit"] = json!("f".repeat(40));
    let other = EnginePlan::read(&other).unwrap();
    assert_eq!(EngineInstalls::of(&app).install_plan("box", &other).unwrap()["copy"], json!(false), "a copy of other pins");
}

/// A plan that names files beside its source (#225) goes only to a scout that fetches them: an older one would refuse the plan by its
/// field; a plan that names none goes to it as before.
#[test]
fn a_plan_with_files_beside_its_source_goes_only_to_a_scout_that_fetches_them() {
    let scout = WholeScout::answering("200 OK", &json!({"running": true}));
    let (_folder, app) = with_machine("installs-fetch", &scout.address, "2.58.0");
    let mut said = plan().json();
    said["fetch"] = json!([{"url": "https://x/k.bin", "sha256": "a".repeat(64), "name": "k.bin"}]);
    let with_files = EnginePlan::read(&said).unwrap();
    let old = EngineInstalls::of(&app).install_plan("box", &with_files).unwrap_err();
    assert_eq!(
        (old.status, old.message.as_str()),
        (409, "box: its scout 2.58.0 does not fetch the files a package names beside its source — update the scout to 2.59.0")
    );
    assert!(scout.asked().is_empty(), "nothing went to the machine");
    EngineInstalls::of(&app).install_plan("box", &plan()).unwrap();
    assert_eq!(scout.asked().len(), 1, "negative: a plan with no file beside its source goes to it");
    let (_folder, app) = with_machine("installs-fetch-new", &scout.address, "2.59.0");
    EngineInstalls::of(&app).install_plan("box", &with_files).unwrap();
    let request = scout.asked().remove(1);
    let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body["plan"]["fetch"], said["fetch"], "the files go with the plan, as the package said them");
}

#[test]
fn an_engine_of_the_catalog_that_says_a_source_goes_to_its_machine_by_name() {
    let job = json!({"running": true, "tag": "moonshine@0.1.6", "startedAt": 5, "lines": []});
    let scout = WholeScout::answering("200 OK", &job);
    let (_folder, app) = with_machine("installs-by-name", &scout.address, "2.56.0");
    let plan = app.runners.plan("moonshine").unwrap().clone();
    let agreed = json!({"engine": "moonshine", "license": {"spdx": "MIT", "version": plan.version()}});
    app.admin.change(|doc| EngineAdds::add(doc, &app.runners, &agreed, "owner", 1, IconGiven::Kept)).unwrap();
    let started = EngineInstalls::of(&app)
        .install(&json!({"hostId": "box", "engine": "moonshine"}), &Author::Operator("owner"), None)
        .unwrap();
    assert_eq!(
        started,
        json!({"ok": true, "hostId": "box", "engine": "moonshine", "version": plan.version(), "job": job, "copy": false, "trial": null})
    );
    let request = scout.asked().remove(0);
    assert!(request.starts_with("POST /api/engines/install "), "{request}");
    let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body, json!({"plan": plan.json()}), "the package's plan, whole, as the registry keeps it");
}

/// An engine stands on a machine only once it is added to the caravan and its licence at the version installed is agreed to (#224): the
/// machine is not asked before.
#[test]
fn an_engine_not_added_or_whose_licence_nobody_agreed_to_is_not_installed() {
    let scout = WholeScout::answering("200 OK", &json!({"running": true}));
    let (_folder, app) = with_machine("installs-not-added", &scout.address, "2.56.0");
    let installs = EngineInstalls::of(&app);
    let asked = json!({"hostId": "box", "engine": "moonshine"});
    let not_added = installs.install(&asked, &Author::Operator("owner"), None).unwrap_err();
    assert_eq!(
        (not_added.status, not_added.message.as_str()),
        (409, "moonshine is not added to the caravan: add it on /engines first — its licence is agreed to there")
    );
    app.admin.change(|doc| {
        let mut topology = Topology::of(doc);
        topology.slots().insert("c22001".to_string(), json!({"hostId": "box", "config": {"RUNNER": "moonshine"}}));
        EngineAdds::migrate(doc, &app.runners, 5)
    });
    let unagreed = installs.install(&asked, &Author::Operator("owner"), None).unwrap_err();
    assert_eq!(
        (unagreed.status, unagreed.message.as_str()),
        (409, "moonshine@0.1.6 is under MIT, and nobody agreed to it yet: add it again on /engines"),
        "an engine that stood on the caravan before: its licence is asked before its first install"
    );
    assert!(scout.asked().is_empty(), "nothing went to the machine");
    let agreed = json!({"engine": "moonshine", "license": {"spdx": "MIT", "version": "0.1.6"}});
    app.admin.change(|doc| EngineAdds::add(doc, &app.runners, &agreed, "owner", 6, IconGiven::Kept)).unwrap();
    installs.install(&asked, &Author::Operator("owner"), None).unwrap();
    assert_eq!(scout.asked().len(), 1, "negative: agreed to, it goes");
}

#[test]
fn a_removal_keeps_the_machines_list_at_once_and_a_refusal_keeps_its_status() {
    let row =
        json!({"engine": "sample", "version": "v2", "state": "installed", "path": "/home/u/engines/sample/v2", "sizeBytes": 10});
    let answer =
        json!({"ok": true, "engine": "sample", "version": "v1", "removed": "/home/u/engines/sample/v1", "installed": [row]});
    let scout = WholeScout::answering("200 OK", &answer);
    let (_folder, app) = with_machine("installs-removed", &scout.address, "2.56.0");
    let installs = EngineInstalls::of(&app);
    assert_eq!(installs.uninstall(&json!({"hostId": "box", "engine": "sample"})).unwrap_err().status, 400);
    let removed = installs.uninstall(&json!({"hostId": "box", "engine": "sample", "version": "v1"})).unwrap();
    assert_eq!(removed["removed"], json!("/home/u/engines/sample/v1"));
    let request = scout.asked().remove(0);
    assert!(request.starts_with("POST /api/engines/uninstall "), "{request}");
    assert!(request.ends_with(r#"{"engine": "sample", "version": "v1"}"#), "{request}");
    let kept = app.admin.change(|doc| Topology::of(doc).hosts().get("box").cloned().unwrap());
    assert_eq!(
        kept["installedEngines"],
        InstalledEngines::clean(Some(&json!([row]))),
        "the record says it before the next report"
    );
    let cell = json!({"error": "the cell c22007 (held.gguf) runs on sample@v1: stop it first"});
    let scout = WholeScout::answering("409 Conflict", &cell);
    let (_folder, app) = with_machine("installs-kept", &scout.address, "2.56.0");
    let refused = EngineInstalls::of(&app).uninstall(&json!({"hostId": "box", "engine": "sample", "version": "v1"})).unwrap_err();
    assert_eq!(
        (refused.status, refused.message.as_str()),
        (409, "box: the cell c22007 (held.gguf) runs on sample@v1: stop it first")
    );
}

/// The owner's question of #714: a version of an engine an engine ID starts by its own line — no package of the caravan, as
/// PolyStrata's — is removed by the same route as any version. The controller asks no catalog; the scout removes a folder with the
/// installer's mark, which such an install writes too.
#[test]
fn a_version_of_an_engine_with_no_package_is_removed_as_any_other() {
    let answer = json!({"ok": true, "engine": "polystrata", "version": "v0.2.20-poly.15",
        "removed": "/home/u/engines/polystrata/v0.2.20-poly.15", "installed": []});
    let scout = WholeScout::answering("200 OK", &answer);
    let (_folder, app) = with_machine("installs-own-line", &scout.address, "2.56.0");
    assert!(!app.runners.knows("polystrata"), "no package of the caravan describes it");
    let asked = json!({"hostId": "box", "engine": "polystrata", "version": "v0.2.20-poly.15"});
    let removed = EngineInstalls::of(&app).uninstall(&asked).unwrap();
    assert_eq!(removed["removed"], json!("/home/u/engines/polystrata/v0.2.20-poly.15"));
    let request = scout.asked().remove(0);
    assert!(request.ends_with(r#"{"engine": "polystrata", "version": "v0.2.20-poly.15"}"#), "{request}");
}

#[test]
fn the_job_is_followed_from_where_the_reader_stands() {
    let scout = WholeScout::answering("200 OK", &json!({"running": true, "lines": ["one"], "next": 6, "dropped": 0}));
    let (_folder, app) = with_machine("installs-follow", &scout.address, "2.56.0");
    let installs = EngineInstalls::of(&app);
    assert_eq!(installs.status("box", "5").unwrap()["next"], json!(6));
    installs.status("box", "").unwrap();
    let targets: Vec<String> = scout.asked().iter().map(|head| head.split_whitespace().nth(1).unwrap().to_string()).collect();
    assert_eq!(targets, ["/api/engines/install-status?since=5", "/api/engines/install-status?since=0"]);
    let refused = installs.status("box", "five").unwrap_err();
    assert_eq!((refused.status, refused.message.as_str()), (400, "since is a count of lines: five"));
}

#[test]
fn what_every_machine_installed_is_its_scouts_word_and_a_scout_that_does_not_say_is_not_known() {
    let folder = TestFolder::new("installs-listed");
    let app = TestApp::over(&folder.path, &[]);
    let row = json!({"engine": "sample", "version": "v1", "state": "installed", "path": "/p", "sizeBytes": 1});
    let new = HostReport::of(
        &json!({"host": {"id": "box"}, "scoutVersion": "2.56.0", "installedEngines": [row],
                                     "engineInstall": {"running": false, "tag": "sample@v1"}}),
        100,
    )
    .unwrap();
    let old = HostReport::of(&json!({"host": {"id": "old"}, "scoutVersion": "2.55.0"}), 100).unwrap();
    assert_eq!(
        (old["installedEngines"].clone(), old["engineInstall"].clone()),
        (Value::Null, Value::Null),
        "not known, not nothing"
    );
    assert_eq!(new["installedEngines"], InstalledEngines::clean(Some(&json!([row]))));
    assert_eq!(new["engineInstall"], json!({"running": false, "tag": "sample@v1"}));
    app.admin.change(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), new.clone());
        Topology::of(doc).hosts().insert("old".to_string(), old.clone());
    });
    let machines = EngineInstalls::of(&app).installed().unwrap()["machines"].clone();
    let by_id = |id: &str| machines.as_array().unwrap().iter().find(|machine| machine["hostId"] == id).cloned().unwrap();
    assert_eq!(by_id("box")["installed"], new["installedEngines"]);
    assert_eq!((by_id("old")["installed"].clone(), by_id("old")["job"].clone()), (Value::Null, Value::Null));
    let pulled = HostReport::of_state(
        &json!({"host": {"id": "box"}, "installedEngines": [row], "engineInstall": {"running": true}}),
        "http://x",
        1,
    );
    assert_eq!(
        (pulled["installedEngines"].clone(), pulled["engineInstall"].clone()),
        (json!([row]), json!({"running": true})),
        "a pull says what a beat says"
    );
}

const LOOKED: &str = "fedcba9876543210fedcba9876543210fedcba98";
const MIT: &str = "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy";

/// What a scout's look at a tag of Strata's repository says (`RepoLook::look`): the tag, its commit, the tags, its licence file.
fn look_at(tag: &str, licence: Option<&str>) -> Value {
    let licence = licence.map_or(Value::Null, |text| json!({"file": "LICENSE", "text": text}));
    json!({"ok": true, "url": "https://github.com/Niko1221/Strata.git", "tag": tag, "commit": LOOKED,
           "tags": [{"tag": tag, "commit": LOOKED}], "moreTags": 0, "files": ["LICENSE"], "license": licence})
}

/// A request's body, as the stand-in scout kept it.
fn body_of(request: &str) -> Value {
    serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap()
}

/// Issue #306: another tag of a package from git is looked at by the machine's scout for its commit and its licence file, and installed by
/// the package's plan with its source moved to that tag — once a person agreed to that licence at that version.
#[test]
fn another_tag_of_a_git_package_is_looked_at_on_the_machine_and_installed_once_its_licence_is_agreed_to() {
    let job = json!({"running": true, "tag": "strata@v0.2.23", "startedAt": 5, "lines": []});
    let scout = WholeScout::routed(&[
        ("/api/engines/inspect", "200 OK", look_at("v0.2.23", Some(MIT))),
        ("/api/engines/install", "200 OK", job.clone()),
    ]);
    let (_folder, app) = with_machine("installs-tag", &scout.address, "2.58.0");
    let pinned = app.runners.plan("strata").unwrap().clone();
    let added = json!({"engine": "strata", "license": {"spdx": "MIT", "version": pinned.version()}});
    app.admin.change(|doc| EngineAdds::add(doc, &app.runners, &added, "owner", 1, IconGiven::Kept)).unwrap();
    let installs = EngineInstalls::of(&app);
    let asked = json!({"hostId": "box", "engine": "strata", "tag": "v0.2.23"});
    let unagreed = installs.install(&asked, &Author::Operator("owner"), None).unwrap_err();
    assert_eq!(
        (unagreed.status, unagreed.message.as_str()),
        (409, "strata@v0.2.23 is under MIT, and nobody agreed to it yet: agree to it on /engines, «Update…»")
    );
    let requests = scout.asked();
    assert_eq!(requests.len(), 1, "the look, and no install: {requests:?}");
    assert!(requests[0].starts_with("POST /api/engines/inspect "), "{}", requests[0]);
    assert_eq!(body_of(&requests[0]), json!({"url": "https://github.com/Niko1221/Strata.git", "tag": "v0.2.23"}));
    let agreed = json!({"engine": "strata", "version": "v0.2.23", "spdx": "MIT"});
    app.admin.change(|doc| EngineAdds::agree(doc, &app.runners, &agreed, "owner", 2)).unwrap();
    let started = installs.install(&asked, &Author::Operator("owner"), None).unwrap();
    assert_eq!(
        started,
        json!({"ok": true, "hostId": "box", "engine": "strata", "version": "v0.2.23", "job": job, "copy": false, "trial": null})
    );
    let sent = body_of(&scout.asked()[2]);
    let plan = EnginePlan::read(&sent["plan"]).unwrap();
    assert_eq!(
        plan.source,
        rules::EngineSource::Git {
            url: "https://github.com/Niko1221/Strata.git".into(),
            tag: "v0.2.23".into(),
            commit: LOOKED.into()
        },
        "the tag at the commit the scout saw it at"
    );
    assert_eq!((&plan.install, &plan.needs), (&pinned.install, &pinned.needs), "every other part as the package says it");
    let before = scout.asked().len();
    installs
        .install(&json!({"hostId": "box", "engine": "strata", "tag": pinned.version()}), &Author::Operator("owner"), None)
        .unwrap();
    let request = scout.asked()[before].clone();
    assert!(
        request.starts_with("POST /api/engines/install "),
        "negative: the pin's own tag is the package's plan, no look: {request}"
    );
    assert_eq!(body_of(&request)["plan"], pinned.json());
}

/// What a tag's look cannot vouch for is refused in words: a licence file the caravan cannot name, none at all, a scout that does not look.
#[test]
fn a_tag_whose_licence_nobody_could_agree_to_or_that_no_scout_looks_at_is_refused_in_words() {
    for (licence, words) in [
        (Some("All rights reserved."), "strata v0.2.23: its licence file LICENSE is no licence the caravan recognizes"),
        (None, "strata v0.2.23: no licence file at its root"),
    ] {
        let scout = WholeScout::routed(&[("/api/engines/inspect", "200 OK", look_at("v0.2.23", licence))]);
        let (_folder, app) = with_machine("installs-tag-licence", &scout.address, "2.58.0");
        let added = json!({"engine": "strata", "license": {"spdx": "MIT", "version": "v0.2.19"}});
        app.admin.change(|doc| EngineAdds::add(doc, &app.runners, &added, "owner", 1, IconGiven::Kept)).unwrap();
        let refused = EngineInstalls::of(&app)
            .install(&json!({"hostId": "box", "engine": "strata", "tag": "v0.2.23"}), &Author::Operator("owner"), None)
            .unwrap_err();
        assert_eq!(refused.status, 409, "{}", refused.message);
        assert!(refused.message.starts_with(words), "{}", refused.message);
        assert!(
            scout.asked().iter().all(|request| !request.starts_with("POST /api/engines/install ")),
            "negative: nothing installed"
        );
    }
    let scout = WholeScout::routed(&[]);
    let (_folder, app) = with_machine("installs-tag-old", &scout.address, "2.57.0");
    let added = json!({"engine": "strata", "license": {"spdx": "MIT", "version": "v0.2.19"}});
    app.admin.change(|doc| EngineAdds::add(doc, &app.runners, &added, "owner", 1, IconGiven::Kept)).unwrap();
    let old = EngineInstalls::of(&app)
        .install(&json!({"hostId": "box", "engine": "strata", "tag": "v0.2.23"}), &Author::Operator("owner"), None)
        .unwrap_err();
    assert_eq!(
        (old.status, old.message.as_str()),
        (409, "box: its scout 2.57.0 does not look at repositories — update the scout to 2.58.0")
    );
    assert!(scout.asked().is_empty(), "nothing went to the machine");
}

/// A frozen package installs no other version, and the versions of an engine from an archive or from pip are exactly those its package
/// names past its pin: refused in words before the machine is asked. An archive's that the package pins installs by its own archive.
#[test]
fn a_frozen_package_and_a_version_the_catalog_does_not_name_are_refused_and_an_archive_s_newer_one_installs() {
    let scout = WholeScout::answering("200 OK", &json!({"running": true}));
    let (_folder, app) = with_machine("installs-other", &scout.address, "2.60.0");
    for (engine, version) in [("strata-ds", "v0.2.13.1"), ("moonshine", "0.1.6"), ("basalt", "0.5.5")] {
        let added = json!({"engine": engine, "license": {"spdx": "MIT", "version": version}});
        app.admin.change(|doc| EngineAdds::add(doc, &app.runners, &added, "owner", 1, IconGiven::Kept)).unwrap();
    }
    let installs = EngineInstalls::of(&app);
    let refused = |engine: &str, tag: &str| {
        installs.install(&json!({"hostId": "box", "engine": engine, "tag": tag}), &Author::Operator("owner"), None).unwrap_err()
    };
    let frozen = refused("strata-ds", "v0.2.23");
    assert_eq!(frozen.status, 409);
    assert!(
        frozen.message.starts_with("strata-ds is frozen on v0.2.13.1, and installs no other version: Strata runs DeepSeek"),
        "{}",
        frozen.message
    );
    let catalog = refused("moonshine", "0.1.7");
    assert_eq!(
        (catalog.status, catalog.message.as_str()),
        (409, "moonshine 0.1.7: versions of this engine come from the caravan's catalog — its package installs 0.1.6")
    );
    assert_eq!(refused("basalt", "../0.6.0").status, 400, "a version that names no folder");
    let unagreed = refused("basalt", "0.6.0");
    assert_eq!(
        (unagreed.status, unagreed.message.as_str()),
        (409, "basalt@0.6.0 is under MIT, and nobody agreed to it yet: agree to it on /engines, «Update…»")
    );
    assert!(scout.asked().is_empty(), "nothing went to the machine");
    let agreed = json!({"engine": "basalt", "version": "0.6.0"});
    app.admin.change(|doc| EngineAdds::agree(doc, &app.runners, &agreed, "owner", 2)).unwrap();
    installs.install(&json!({"hostId": "box", "engine": "basalt", "tag": "0.6.0"}), &Author::Operator("owner"), None).unwrap();
    let plan = EnginePlan::read(&body_of(&scout.asked()[0])["plan"]).unwrap();
    assert_eq!(plan.tag(), "basalt@0.6.0");
    let rules::EngineSource::Archive { url, sha256, .. } = &plan.source else { panic!("not an archive") };
    assert_eq!(url, "https://github.com/jesdga95/basalt/releases/download/v0.6.0/basalt-v0.6.0-linux-x64.tar.gz");
    assert_eq!(sha256, "e80111049e09a9598959f0e51eb3096f06a4944ad5f1de6c90763b96478917fb", "the archive the package pins for it");
}

/// What every machine's assemblies start on is said beside its installs (#306), and a version is chosen through the controller's own word.
#[test]
fn the_machines_say_what_their_assemblies_start_on_and_a_version_is_chosen_for_one() {
    let (_folder, app) = with_machine("installs-uses", "http://127.0.0.1:9", "2.60.0");
    let row = |version: &str| json!({"engine": "moonshine", "version": version, "state": "installed", "path": format!("/home/u/engines/moonshine/{version}")});
    app.admin.change(|doc| {
        let mut topology = Topology::of(doc);
        let record = topology.hosts().get_mut("box").unwrap();
        Coerce::put(record, "installedEngines", json!([row("0.1.5"), row("0.1.6")]));
    });
    let uses = |app: &App| EngineInstalls::of(app).installed().unwrap()["machines"][0]["uses"].clone();
    assert_eq!(uses(&app), json!({"moonshine": {"state": "pin", "version": "0.1.6", "chosen": null}}));
    app.admin.saving(|doc| {
        let row_num =
            crate::domain::engine_ids::EngineIds::first_of_engine(doc, &app.runners, "moonshine").unwrap().unwrap().number;
        crate::domain::engine_ids::EngineIds::put(
            doc,
            &app.runners,
            &json!({"number": row_num, "version": {"kind": "exact", "value": "0.1.5"}}),
        )
        .unwrap();
    });
    assert_eq!(uses(&app), json!({"moonshine": {"state": "chosen", "version": "0.1.5", "chosen": "0.1.5"}}));
}
