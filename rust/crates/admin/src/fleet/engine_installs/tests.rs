//! The versions on the machines as the controller asks a stand-in scout: a removal, what is refused before the machine is asked, what
//! is kept of its answers, and what every machine has installed.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;
use crate::fleet::reports::HostReport;
use crate::tests::{StandIn, TestApp, TestFolder};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// A scout that answers every request with `answer`, and keeps each request whole, its head and its body: a plan comes in the body.
struct WholeScout {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
}

impl WholeScout {
    /// A scout that says its machine's state, with no cell on it, and answers everything else so.
    fn answering(status: &str, body: &Value) -> Self {
        Self::routed(&[("/api/state", "200 OK", Self::state(&json!({}))), ("/", status, body.clone())])
    }

    /// What the scout of `box` says of its machine (`GET /api/state`), with `also`.
    fn state(also: &Value) -> Value {
        let mut said =
            json!({"controllerUrl": "http://controller", "host": {"id": "box", "name": "Box"}, "scoutVersion": "2.80.0"});
        Coerce::extend(&mut said, also);
        said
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
        let mut answers: Vec<(String, String)> =
            answers.iter().map(|(path, status, body)| (path.to_string(), http(status, body))).collect();
        answers.insert(0, ("/api/pairing".to_string(), http("200 OK", &json!({"hostId":"box"}))));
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
                if target != "/api/pairing" {
                    kept.lock().unwrap().push(request);
                }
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

    /// The paths asked of it, in order.
    fn paths(&self) -> Vec<String> {
        self.asked().iter().map(|asked| asked.split_whitespace().nth(1).unwrap().to_string()).collect()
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
    assert_eq!(scout.paths(), ["/api/state", "/api/engines/uninstall"], "what the machine says now, then the removal");
    let request = scout.asked().remove(1);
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
        (409, "Box: the cell c22007 (held.gguf) runs on sample@v1: stop it first")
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
    let request = scout.asked().remove(1);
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
        (409, "Box: the cell c22007 (held.gguf) runs on sample@v1: stop it first")
    );
}

/// What every machine installed is its scout's word, and a scout that does not say is not known. An older scout still reports two jobs the
/// caravan has no more — an install (`engineInstall`, before 2.80.0, #715) and a version's trial (`engineTrial`, before 2.81.0, #760): the
/// rest of its report is kept and not those, and the machine's row says no job, no trial, and no copy on the NAS.
#[test]
fn what_every_machine_installed_is_its_scouts_word_and_a_scout_that_does_not_say_is_not_known() {
    let folder = TestFolder::new("installs-listed");
    let app = TestApp::over(&folder.path, &[]);
    let row = json!({"engine": "sample", "version": "v1", "state": "installed", "path": "/p", "sizeBytes": 1});
    let new = HostReport::of(
        &json!({"host": {"id": "box"}, "scoutVersion": "2.79.0", "installedEngines": [row],
                "engineInstall": {"running": false, "tag": "sample@v1"},
                "engineTrial": {"running": true, "tag": "sample@v1", "verdict": null}}),
        100,
    )
    .unwrap();
    let old = HostReport::of(&json!({"host": {"id": "old"}, "scoutVersion": "2.55.0"}), 100).unwrap();
    assert_eq!(old["installedEngines"], Value::Null, "not known, not nothing");
    assert_eq!(new["installedEngines"], InstalledEngines::clean(Some(&json!([row]))));
    assert_eq!(new["scoutVersion"], json!("2.79.0"), "the rest of the report is kept");
    assert!(new.get("engineInstall").is_none(), "the install job is kept no more: {new}");
    assert!(new.get("engineTrial").is_none(), "nor is the trial of a version: {new}");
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
    for gone in ["tries", "trial", "trials"] {
        assert!(by_id("box").get(gone).is_none(), "no trial is said ({gone}): {}", by_id("box"));
    }
    assert!(answer.get("needs").is_none(), "and no scout is asked for one: {answer}");
    let pulled = HostReport::of_state(
        &json!({"host": {"id": "box"}, "installedEngines": [row], "engineInstall": {"running": true},
                "engineTrial": {"running": true, "tag": "sample@v1"}}),
        "http://x",
        1,
    );
    assert_eq!(pulled["installedEngines"], json!([row]), "a pull says what a beat says");
    assert!(
        pulled.get("engineInstall").is_none() && pulled.get("engineTrial").is_none(),
        "and keeps no job of the two: {pulled}"
    );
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

/// The machine `box` of `with_machine` with the versions 0.8.0, 0.8.0.1 and 0.10.0 of an engine outside the program's code, E1 and E2 for the first
/// and the last, and build `c0a1b2c3d` on E1: what the rule of a needed version (#760) is asked of.
fn with_versions(name: &str, agent_url: &str) -> (TestFolder, Arc<App>) {
    let (folder, app) = with_machine(name, agent_url, "2.80.0");
    let row = |version: &str| json!({"engine": "sierra", "version": version, "state": "installed", "path": format!("/home/u/engines/sierra/{version}"), "sizeBytes": 10});
    let id = |number: &str, version: &str, place: i64| {
        json!({"number": number, "rowId": format!("r-00000000000000{number}").to_lowercase().replace("e", "a"), "name": null, "engine": "sierra",
               "version": {"kind": "exact", "value": version}, "place": place,
               "launch": {"command": "{home}/serve --host {host} --port {port} --model {model}", "health": "/health"}})
    };
    app.admin.saving(|doc| {
        doc.insert("engineIds".to_string(), json!({"next": 3, "ids": [id("E1", "0.8.0", 1), id("E2", "0.10.0", 2)]}));
        let mut topology = Topology::of(doc);
        Coerce::put(&mut topology.hosts()["box"], "installedEngines", json!([row("0.8.0"), row("0.8.0.1"), row("0.10.0")]));
        let config = json!({"RUNNER": "sierra", "MODEL_FILE": "Org/M-GGUF/Q4/m.gguf"});
        topology.put_slot(HELD, json!({"id": HELD, "hostId": "box", "engineId": "E1", "label": "Night shift", "config": config}));
    });
    (folder, app)
}

const HELD: &str = "c0a1b2c3d";

fn put_on(app: &App, number: &str) {
    app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot(HELD).unwrap(), "engineId", json!(number)));
}

/// What a removal of `version` answers: "removed", or the key and the builds of its refusal.
fn removal(app: &App, version: &str) -> String {
    match EngineInstalls::of(app).uninstall(&json!({"hostId": "box", "engine": "sierra", "version": version})) {
        Ok(_) => "removed".to_string(),
        Err(refused) => {
            assert_eq!(refused.status, 409, "{}", refused.message);
            let said = refused.said.unwrap_or_else(|| panic!("a refusal the page can say: {}", refused.message));
            format!("{} {}", said.key, said.params["builds"])
        }
    }
}

fn removing_scout() -> WholeScout {
    WholeScout::answering("200 OK", &json!({"ok": true, "removed": "/home/u/engines/sierra", "installed": []}))
}

/// #760, the rule of a needed version: a build on its engine ID needs it — stopped, or of another machine: it may be moved there. The machine is
/// not asked. The scout looks only at what runs.
#[test]
fn a_version_a_build_is_kept_on_is_not_removed() {
    let scout = removing_scout();
    let (_folder, app) = with_versions("installs-needed", &scout.address);
    assert_eq!(removal(&app, "0.8.0"), "engineVersionHeld Night shift (c0a1b2c3d)", "a stopped build is a build");
    app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot(HELD).unwrap(), "hostId", json!("far")));
    assert_eq!(removal(&app, "0.8.0"), "engineVersionHeld Night shift (c0a1b2c3d)");
    assert!(scout.asked().is_empty(), "nothing went to the machine");
    assert_eq!(removal(&app, "0.10.0"), "removed", "negative: no build is on it");
    put_on(&app, "E2");
    assert_eq!(removal(&app, "0.10.0"), "engineVersionHeld Night shift (c0a1b2c3d)");
    assert_eq!(removal(&app, "0.8.0"), "removed", "negative: its build went to another version");
}

/// An engine ID of the package's version needs the version the package pins now.
#[test]
fn a_version_a_build_is_kept_on_by_its_package_is_not_removed() {
    let scout = removing_scout();
    let (_folder, app) = with_versions("installs-needed-pin", &scout.address);
    let pin = app.runners.plan("moonshine").unwrap().version().to_string();
    app.admin.saving(|doc| {
        doc.insert(
            "engineIds".to_string(),
            json!({"next": 2, "ids": [
            {"number": "E1", "name": null, "engine": "moonshine", "version": {"kind": "package"}, "place": 1}]}),
        );
    });
    let removal = |version: &str| {
        EngineInstalls::of(&app)
            .uninstall(&json!({"hostId": "box", "engine": "moonshine", "version": version}))
            .map_err(|why| why.said.unwrap().key)
    };
    assert_eq!(removal(&pin).unwrap_err(), "engineVersionHeld");
    assert!(removal("0.0.1").is_ok(), "negative: another version than the one it pins");
}

/// Attention point 1 of #760: a build put on another version goes on from the folder its process began on, until that process ends. The machine is
/// asked now: its last report is of before.
#[test]
fn a_version_a_process_runs_from_is_not_removed_until_it_ends() {
    let scout = |nodes: Value| {
        let removed = json!({"ok": true, "removed": "/home/u/engines/sierra/0.8.0", "installed": []});
        let state = WholeScout::state(&json!({"llamaNodes": nodes}));
        WholeScout::routed(&[("/api/state", "200 OK", state), ("/", "200 OK", removed)])
    };
    let running = scout(json!([{"id": HELD, "running": true, "phase": "running", "pid": 41}]));
    let ended = scout(json!([]));
    let (_folder, app) = with_versions("installs-runs", &running.address);
    FleetReads::of(&app).pull("box").unwrap();
    put_on(&app, "E2");
    assert_eq!(removal(&app, "0.8.0"), "engineVersionRuns Night shift (c0a1b2c3d)");
    assert_eq!(running.paths(), ["/api/state", "/api/state"], "the removal did not go to the machine");
    app.admin.saving(|doc| Coerce::put(&mut Topology::of(doc).hosts()["box"], "agentUrl", json!(ended.address)));
    assert_eq!(removal(&app, "0.8.0"), "removed", "its last report said that the process runs");
}

/// Attention point 2 of #760: a machine keeps the whole start of a build for its boot, and takes it when the controller does not answer. Each one of the
/// engine is made anew before a folder goes, by what its build is now: the machine does not say which folder the kept one names. One that could not be
/// keeps the version.
#[test]
fn a_start_kept_for_a_boot_is_made_anew_before_a_folder_goes() {
    let kept = |runner: &str| json!({"autostart": [HELD], "autostartRequests": {HELD: {"config": {"RUNNER": runner}, "engineId": "E1"}}});
    let list = json!([{"engine": "sierra", "version": "0.10.0", "state": "installed", "path": "/home/u/engines/sierra/0.10.0"}]);
    let scout = |also: &Value, autostart: &str| {
        let mut state = WholeScout::state(also);
        Coerce::put(&mut state, "installedEngines", list.clone());
        WholeScout::routed(&[
            ("/api/llama-node/autostart", autostart, json!({"ok": true, "autostart": [HELD]})),
            ("/api/state", "200 OK", state),
            (
                "/api/engines/uninstall",
                "200 OK",
                json!({"ok": true, "removed": "/home/u/engines/sierra/0.8.0", "installed": list}),
            ),
        ])
    };
    let taken = scout(&kept("sierra"), "200 OK");
    let (_folder, app) = with_versions("installs-boots", &taken.address);
    put_on(&app, "E2");
    assert_eq!(removal(&app, "0.8.0"), "removed");
    assert_eq!(taken.paths(), ["/api/state", "/api/llama-node/autostart", "/api/engines/uninstall"]);
    assert!(taken.asked()[1].contains("/home/u/engines/sierra/0.10.0"), "the start it has now: {}", taken.asked()[1]);

    let silent = scout(&kept("sierra"), "500 Internal Server Error");
    let (_folder, app) = with_versions("installs-boots-kept", &silent.address);
    put_on(&app, "E2");
    assert_eq!(removal(&app, "0.8.0"), "engineVersionBoots Night shift (c0a1b2c3d)");
    assert_eq!(silent.paths(), ["/api/state", "/api/llama-node/autostart"], "the folder stays");

    // Negatives: a start of another engine names no folder of this one, and a build that went to another machine is not started on this one.
    let other = scout(&kept("tango"), "200 OK");
    let (_folder, app) = with_versions("installs-boots-other", &other.address);
    put_on(&app, "E2");
    assert_eq!(removal(&app, "0.8.0"), "removed");
    assert_eq!(other.paths(), ["/api/state", "/api/engines/uninstall"]);
    let gone = scout(&kept("sierra"), "200 OK");
    let (_folder, app) = with_versions("installs-boots-gone", &gone.address);
    put_on(&app, "E2");
    app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot(HELD).unwrap(), "hostId", json!("far")));
    assert_eq!(removal(&app, "0.8.0"), "removed");
    assert_eq!(gone.paths(), ["/api/state", "/api/engines/uninstall"], "its autostart is not turned on where it is now");
}

/// A machine that does not say what runs on it keeps its versions.
#[test]
fn a_silent_machine_keeps_its_versions() {
    let scout =
        WholeScout::routed(&[("/api/engines/uninstall", "200 OK", json!({"ok": true, "removed": "/x", "installed": []}))]);
    let (_folder, app) = with_versions("installs-silent", &scout.address);
    let refused =
        EngineInstalls::of(&app).uninstall(&json!({"hostId": "box", "engine": "sierra", "version": "0.10.0"})).unwrap_err();
    let said = refused.said.unwrap();
    assert_eq!((refused.status, said.key, said.params["host"].as_str()), (502, "engineMachineSilent", "box"));
    assert_eq!(scout.paths(), ["/api/state"]);
}

/// What came of the machine while a folder went is said by a key the pages have words for (#760): it is silent, or it refuses and why, in its own words. It
/// is called what the board calls it, and its refusal keeps its status.
#[test]
fn a_machine_that_refuses_a_removal_is_told_from_a_silent_one() {
    let answer = |status: &str, body: &str| StandIn::answer(status, "Content-Type: application/json\r\n", body.as_bytes());
    let refused = |removal: Vec<u8>| {
        let state = answer("200 OK", &WholeScout::state(&json!({})).to_string());
        let scout = StandIn::scout("box", move |request| {
            if request.starts_with("POST /api/engines/uninstall ") { removal.clone() } else { state.clone() }
        });
        let (_folder, app) = with_machine("installs-told", scout.address(), "2.80.0");
        app.admin.saving(|doc| Topology::of(doc).aliases().insert("box".to_string(), json!("Night box")));
        let why = EngineInstalls::of(&app).uninstall(&json!({"hostId": "box", "engine": "sample", "version": "v1"})).unwrap_err();
        (why.status, why.answer())
    };
    let cell = "the cell c22007 (held.gguf) runs on sample@v1: stop it first";
    let params = json!({"host": "Night box", "why": cell});
    assert_eq!(
        refused(answer("409 Conflict", &json!({"error": cell}).to_string())),
        (409, json!({"error": format!("Night box: {cell}"), "key": "engineMachineRefused", "params": params}))
    );
    let (status, cut) = refused(Vec::new());
    assert_eq!((status, &cut["key"], &cut["params"]), (502, &json!("engineMachineSilent"), &json!({"host": "Night box"})));
    let (status, odd) = refused(answer("200 OK", "<html>"));
    assert_eq!((status, &odd["key"], &odd["params"]["host"]), (502, &json!("engineMachineRefused"), &json!("Night box")));
    assert!(odd["params"]["why"].as_str().unwrap().starts_with("an unusable reply: "), "it did answer: {odd}");
}

/// Nothing is removed while nobody can say who needs it.
#[test]
fn a_version_is_not_removed_while_the_engine_ids_do_not_read() {
    let scout = removing_scout();
    let (_folder, app) = with_versions("installs-unread", &scout.address);
    app.admin.saving(|doc| doc.insert("engineIds".to_string(), json!({"next": 2, "ids": "lost"})));
    let refused = EngineInstalls::of(&app).uninstall(&json!({"hostId": "box", "engine": "sierra", "version": "0.8.0"}));
    assert_eq!(refused.unwrap_err().status, 500);
    assert!(scout.asked().is_empty());
}
