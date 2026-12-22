//! The versions on the machines as the controller asks a stand-in scout: a removal, what is refused before the machine is asked, what
//! is kept of its answers, and what every machine has installed.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;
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

/// #715: a removal asks its own of the scout, for the install leaves the controller and the removal stays. A scout older than `REMOVES`
/// is refused in the words of a removal before the machine is asked; a scout of before the install left (2.79.0) removes a version and
/// refuses one a cell runs on in its words, as it did.
#[test]
fn a_removal_asks_a_scout_that_removes_versions_and_keeps_its_refusal() {
    let body = json!({"hostId": "box", "engine": "sample", "version": "v1"});
    let scout = WholeScout::answering("200 OK", &json!({"ok": true, "removed": "/home/u/engines/sample/v1", "installed": []}));
    let (_folder, app) = with_machine("installs-remove-old", &scout.address, "2.55.0");
    let refused = EngineInstalls::of(&app).uninstall(&body).unwrap_err();
    assert_eq!(
        (refused.status, refused.message.as_str()),
        (409, "box: its scout 2.55.0 does not remove engine versions — update the scout to 2.56.0")
    );
    assert!(scout.asked().is_empty(), "nothing went to the machine");
    let (_folder, app) = with_machine("installs-remove-2-79", &scout.address, "2.79.0");
    assert_eq!(EngineInstalls::of(&app).uninstall(&body).unwrap()["removed"], json!("/home/u/engines/sample/v1"));
    let held =
        WholeScout::answering("409 Conflict", &json!({"error": "the cell c22007 (held.gguf) runs on sample@v1: stop it first"}));
    let (_folder, app) = with_machine("installs-remove-held-2-79", &held.address, "2.79.0");
    let refused = EngineInstalls::of(&app).uninstall(&body).unwrap_err();
    assert_eq!(
        (refused.status, refused.message.as_str()),
        (409, "box: the cell c22007 (held.gguf) runs on sample@v1: stop it first")
    );
}

/// What every machine installed is its scout's word, and a scout that does not say is not known. A scout of before 2.80.0 still reports
/// its install job (`engineInstall`): #715 keeps the rest of its report and not that, and the machine's row says no job. No copy on the
/// NAS is made by a scout since #715 either: a row says none, and a trial is the one thing a scout's version is said for.
#[test]
fn what_every_machine_installed_is_its_scouts_word_and_a_scout_that_does_not_say_is_not_known() {
    let folder = TestFolder::new("installs-listed");
    let app = TestApp::over(&folder.path, &[]);
    let row = json!({"engine": "sample", "version": "v1", "state": "installed", "path": "/p", "sizeBytes": 1});
    let new = HostReport::of(
        &json!({"host": {"id": "box"}, "scoutVersion": "2.79.0", "installedEngines": [row],
                "engineInstall": {"running": false, "tag": "sample@v1"}}),
        100,
    )
    .unwrap();
    let old = HostReport::of(&json!({"host": {"id": "old"}, "scoutVersion": "2.55.0"}), 100).unwrap();
    assert_eq!(old["installedEngines"], Value::Null, "not known, not nothing");
    assert_eq!(new["installedEngines"], InstalledEngines::clean(Some(&json!([row]))));
    assert_eq!(new["scoutVersion"], json!("2.79.0"), "the rest of the report is kept");
    assert!(new.get("engineInstall").is_none(), "the install job is kept no more: {new}");
    app.admin.change(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), new.clone());
        Topology::of(doc).hosts().insert("old".to_string(), old.clone());
    });
    let answer = EngineInstalls::of(&app).installed().unwrap();
    let machines = answer["machines"].clone();
    let by_id = |id: &str| machines.as_array().unwrap().iter().find(|machine| machine["hostId"] == id).cloned().unwrap();
    assert_eq!(by_id("box")["installed"], new["installedEngines"]);
    assert_eq!(by_id("old")["installed"], Value::Null);
    assert!(by_id("box").get("job").is_none(), "no install job is said: {}", by_id("box"));
    assert!(by_id("box").get("copies").is_none(), "no copy on the NAS is said: {}", by_id("box"));
    let needs = answer["needs"].as_object().map(|needs| needs.keys().cloned().collect::<Vec<_>>());
    assert_eq!(needs, Some(vec!["trials".to_string()]), "{answer}");
    let pulled = HostReport::of_state(
        &json!({"host": {"id": "box"}, "installedEngines": [row], "engineInstall": {"running": true}}),
        "http://x",
        1,
    );
    assert_eq!(pulled["installedEngines"], json!([row]), "a pull says what a beat says");
    assert!(pulled.get("engineInstall").is_none(), "and keeps no install job either");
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
