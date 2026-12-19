//! An agent installs an engine by link (#296) against a stand-in scout on loopback: what is refused before the machine is asked, what
//! waits for an administrator, what goes to the scout once trusted, and how the engine stands there. No network, no machine, no model.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use crate::app::App;
use crate::fleet::engine_trials::EngineTrialRuns;
use crate::routes::AllRoutes;
use crate::store::topology::Topology;
use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::sync::Arc;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const URL: &str = "https://example.org/mw/project-maya";
const TAG: &str = "v1.1.84";
const INSPECT: &str = "/api/agent/engines/inspect";
const CHECK: &str = "/api/agent/engines/check";
const INSTALL: &str = "/api/agent/engines/install";
const STATUS: &str = "/api/agent/engines/status";
const REQUESTS: &str = "/api/engines/trust-requests";
const DECIDE: &str = "/api/engines/trust-requests/decide";

/// The package an agent wrote for Project Maya: a build, and nothing of its start or its parameters.
fn maya() -> String {
    format!(
        "format = 1\n\n[engine]\nid = \"maya\"\njobs = [\"llm\"]\n\n[words.name]\nen = \"Project Maya\"\n\n\
         [source.git]\nurl = \"{URL}\"\ntag = \"{TAG}\"\ncommit = \"{COMMIT}\"\n\n[license]\nspdx = \"MIT\"\n\n\
         [[install]]\nrun = \"cmake -B build && cmake --build build -j\"\n"
    )
}

fn link() -> Value {
    json!({"url": URL, "tag": TAG, "commit": COMMIT})
}

/// A controller with the machine `box`, its scout a stand-in, an administrator and a viewer.
struct Stand {
    _folder: TestFolder,
    app: Arc<App>,
    routes: RouteTable,
    admin: String,
    viewer: String,
    scout: StandIn,
}

impl Stand {
    fn new(name: &str) -> Self {
        let job = json!({"running": true, "tag": format!("maya@{TAG}"), "startedAt": 1_000, "lines": []}).to_string();
        let look =
            json!({"ok": true, "url": URL, "tag": TAG, "commit": COMMIT, "tags": [{"tag": TAG, "commit": COMMIT}], "moreTags": 0,
            "files": ["CMakeLists.txt", "LICENSE", "README.md"], "package": null,
            "license": {"file": "LICENSE", "text": "Permission is hereby granted, free of charge, to any person", "whole": true},
            "readme": {"file": "README.md", "text": "Project Maya runs language models.", "whole": true}})
            .to_string();
        let row = |path: &str, body: String| (path.to_string(), "200 OK".to_string(), String::new(), body.into_bytes());
        let scout = StandIn::table_whole(vec![row("/api/engines/install", job), row("/api/engines/inspect", look)]);
        let folder = TestFolder::new(name);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        app.auth.create_user("observer", "a test password", "viewer", 1_000).unwrap();
        let cookie = |id| format!("caravan_session={}", app.auth.create_session(id, "local", "test", 1_000).unwrap());
        let (admin, viewer) = (cookie(1), cookie(2));
        let host = json!({"id": "box", "name": "Box", "agentUrl": scout.address(), "scoutVersion": "2.64.0", "lastSeen": 1_000});
        app.admin.change(|doc| {
            Topology::of(doc).hosts().insert("box".to_string(), host);
        });
        Self { _folder: folder, app, routes: AllRoutes::table().unwrap(), admin, viewer, scout }
    }

    fn call(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> (u16, Value) {
        let body = body.map_or_else(String::new, |doc| doc.to_string());
        let extra = headers.iter().map(|(name, text)| format!("{name}: {text}\r\n")).collect::<String>();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
            body.len()
        );
        let response = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, if body.is_empty() { Value::Null } else { serde_json::from_str(body).unwrap() })
    }

    fn as_admin(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Cookie", self.admin.as_str())], body)
    }

    fn as_agent(&self, token: &str, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Authorization", &format!("Bearer {token}"))], body)
    }

    /// An account with a token and these grants: its ID and its token.
    fn agent(&self, name: &str, grants: Value) -> (String, String) {
        let (_, created) = self.as_admin("POST", "/api/auth/agents", Some(json!({"action": "create", "name": name})));
        let id = created["account"]["id"].as_str().unwrap().to_string();
        let issue = json!({"action": "issue", "id": id, "revision": 1, "expiresAt": 9_000});
        let token = self.as_admin("POST", "/api/auth/agents", Some(issue)).1["token"].as_str().unwrap().to_string();
        let set = json!({"action": "set-grants", "id": id, "revision": 2, "grants": grants});
        assert_eq!(self.as_admin("POST", "/api/auth/agents", Some(set)).0, 200);
        (id, token)
    }

    fn install(&self, token: &str, body: Value) -> (u16, Value) {
        self.as_agent(token, "POST", INSTALL, Some(body))
    }

    fn maya_install(&self, token: &str) -> (u16, Value) {
        self.install(token, json!({"hostId": "box", "toml": maya(), "link": link()}))
    }

    fn audit(&self, agent: &str) -> Vec<Value> {
        self.audit_query(&format!("agentId={agent}"))
    }

    fn audit_query(&self, query: &str) -> Vec<Value> {
        self.as_admin("GET", &format!("/api/auth/agent-audit?{query}"), None).1["events"].as_array().unwrap().clone()
    }

    fn requests(&self) -> Vec<Value> {
        self.as_admin("GET", REQUESTS, None).1["requests"].as_array().unwrap().clone()
    }

    fn approve(&self, id: &str) -> (u16, Value) {
        let body = json!({"id": id, "decision": "approve", "license": {"spdx": "MIT", "version": TAG}});
        self.as_admin("POST", DECIDE, Some(body))
    }

    fn installs_asked(&self) -> usize {
        self.scout.targets().iter().filter(|target| target.starts_with("/api/engines/install")).count()
    }
}

fn install_right(host: &str, engine: &str) -> Value {
    json!({"action": "engines.install", "target": {"hostId": host, "engineId": engine}})
}

#[test]
fn a_machine_outside_the_grants_is_refused_before_its_scout_is_asked() {
    let stand = Stand::new("agent-engines-scope");
    let (id, token) = stand.agent("Claude Code", json!([install_right("elsewhere", "maya")]));
    let (status, refused) = stand.maya_install(&token);
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")), "{refused}");
    let words = refused["error"].as_str().unwrap();
    assert!(
        words.contains("engines.install") && words.contains("Agent accounts"),
        "the words name the grant and who gives it: {words}"
    );
    let look = json!({"hostId": "box", "url": URL});
    let (status, refused) = stand.as_agent(&token, "POST", INSPECT, Some(look));
    assert_eq!(
        (status, refused["code"].clone()),
        (403, json!("insufficient_scope")),
        "a look on a machine of no grant: {refused}"
    );
    assert!(stand.scout.asked().is_empty(), "nothing went to the machine");
    assert!(stand.requests().is_empty(), "negative: a machine outside the grants opens no request for an administrator");
    let refusals: Vec<Value> = stand.audit(&id).into_iter().filter(|event| event["kind"] == "refusal").collect();
    assert_eq!(refusals.len(), 2, "each refusal is journalled: {refusals:?}");
    assert!(refusals.iter().all(|event| event["code"] == "insufficient_scope" && event["action"] == "engines.install"));
    assert_eq!(refusals[0]["target"], json!({"hostId": "box"}));
    assert_eq!(refusals[0]["result"], "refused");
    assert_eq!(refusals[0].get("operationId"), Some(&Value::Null));
    let (no_grant, none) = stand.agent("Nobody", json!([]));
    let check = json!({"toml": maya(), "link": link()});
    let (status, refused) = stand.as_agent(&none, "POST", CHECK, Some(check));
    assert_eq!(
        (status, refused["code"].clone()),
        (403, json!("insufficient_scope")),
        "a check needs a grant of engines.install: {refused}"
    );
    let events = stand.audit(&no_grant);
    let check = &events[0];
    assert_eq!(check["kind"], "refusal");
    assert_eq!(check["result"], "refused");
    assert_eq!(check["code"], "insufficient_scope");
    assert_eq!(check.get("operationId"), Some(&Value::Null));
    assert_eq!(check.get("target"), Some(&Value::Null));
}

#[test]
fn a_new_package_waits_for_an_administrator_and_a_repeat_is_the_same_request() {
    let stand = Stand::new("agent-engines-asked");
    let (id, token) = stand.agent("Codex", json!([install_right("box", "maya")]));
    let (status, asked) = stand.maya_install(&token);
    assert_eq!((status, asked["status"].clone()), (202, json!("awaiting_approval")), "{asked}");
    let request = &asked["request"];
    assert_eq!(
        (request["state"].clone(), request["engine"].clone(), request["version"].clone()),
        (json!("pending"), json!("maya"), json!(TAG))
    );
    assert_eq!(request["packageSha256"], json!(net::Sha256::of(maya().as_bytes())), "the request names the exact text");
    assert_eq!(request["link"], link(), "and the commit it is pinned at");
    assert!(
        request["commands"].as_array().unwrap().iter().any(|line| line.as_str().unwrap().contains("cmake --build")),
        "{request}"
    );
    assert_eq!(request["agent"]["name"], "Codex");
    let (status, again) = stand.maya_install(&token);
    assert_eq!((status, again["request"]["id"].clone()), (202, request["id"].clone()), "a repeat is the same request");
    assert_eq!(stand.requests().len(), 1, "no second request");
    assert_eq!(stand.installs_asked(), 0, "nothing went to the machine");
    let journalled = stand.audit(&id);
    let pending: Vec<&Value> = journalled.iter().filter(|event| event["operationId"] == request["id"]).collect();
    assert!(
        !pending.is_empty() && pending.iter().all(|event| event["result"] == "pending" && event["code"] == "approval_required")
    );
    assert_eq!(pending[0]["target"]["packageSha256"], request["packageSha256"], "the journal names the package and the machine");
    assert_eq!(pending[0]["target"]["hostId"], "box");
    let (status, _) = stand.call(
        "POST",
        DECIDE,
        &[("Cookie", stand.viewer.as_str())],
        Some(json!({"id": request["id"], "decision": "approve"})),
    );
    assert_eq!(status, 403, "negative: a viewer decides nothing");
}

#[test]
fn an_approved_package_installs_by_the_wizard_s_plan_and_a_changed_one_asks_again() {
    let stand = Stand::new("agent-engines-approved");
    let (id, token) = stand.agent("Codex", json!([install_right("box", "maya")]));
    let request = stand.maya_install(&token).1["request"]["id"].as_str().unwrap().to_string();
    let wrong = json!({"id": request, "decision": "approve", "license": {"spdx": "Apache-2.0", "version": TAG}});
    let (status, refused) = stand.as_admin("POST", DECIDE, Some(wrong));
    assert_eq!(status, 409, "a licence the request does not show is agreed to nothing: {refused}");
    assert_eq!(stand.requests()[0]["state"], "pending", "the request waits still");
    let (status, approved) = stand.approve(&request);
    assert_eq!((status, approved["request"]["state"].clone()), (200, json!("approved")), "{approved}");
    assert_eq!(approved["request"]["decided"]["by"], "operator");
    assert_eq!(approved["added"]["from"], "link", "the package is added as the wizard adds one: {approved}");
    assert_eq!(stand.approve(&request).0, 409, "a request is decided once");
    let (status, installing) = stand.maya_install(&token);
    assert_eq!((status, installing["status"].clone()), (200, json!("installing")), "{installing}");
    assert_eq!(installing["job"]["tag"], json!(format!("maya@{TAG}")));
    assert_eq!(stand.installs_asked(), 1, "the install went to the machine once");
    let operation = installing["operationId"].as_str().unwrap();
    let events: Vec<Value> = stand.audit(&id).into_iter().filter(|event| event["operationId"] == operation).collect();
    let results: Vec<&str> = events.iter().map(|event| event["result"].as_str().unwrap()).collect();
    assert_eq!(results, ["ok", "accepted"], "accepted before the machine was asked, and what came of it: {events:?}");
    let changed = maya().replace("cmake --build build -j", "cmake --build build -j && rm -rf /tmp/x");
    let (status, asked) = stand.install(&token, json!({"hostId": "box", "toml": changed, "link": link()}));
    assert_eq!((status, asked["status"].clone()), (202, json!("awaiting_approval")), "a changed package asks again: {asked}");
    assert_ne!(asked["request"]["id"].as_str().unwrap(), request);
    let moved = json!({"url": URL, "tag": TAG, "commit": "1123456789abcdef0123456789abcdef01234567"});
    let (status, _) = stand.install(
        &token,
        json!({"hostId": "box", "toml": maya().replace(COMMIT, moved["commit"].as_str().unwrap()), "link": moved}),
    );
    assert_eq!(status, 202, "another commit is another package");
    assert_eq!(stand.installs_asked(), 1, "negative: neither went to the machine");
}

#[test]
fn a_refused_package_stays_refused_and_goes_nowhere() {
    let stand = Stand::new("agent-engines-refused");
    let (_, token) = stand.agent("Codex", json!([install_right("box", "maya")]));
    let request = stand.maya_install(&token).1["request"]["id"].clone();
    let (status, refused) =
        stand.as_admin("POST", DECIDE, Some(json!({"id": request, "decision": "refuse", "why": "builds as root"})));
    assert_eq!((status, refused["request"]["state"].clone()), (200, json!("refused")));
    let (status, answer) = stand.maya_install(&token);
    assert_eq!((status, answer["code"].clone()), (409, json!("trust_refused")), "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("builds as root"), "the administrator's words: {answer}");
    assert_eq!(stand.installs_asked(), 0);
}

#[test]
fn a_version_held_whole_or_installing_is_not_installed_twice() {
    let stand = Stand::new("agent-engines-twice");
    let (_, token) = stand.agent("Codex", json!([install_right("box", "maya")]));
    let request = stand.maya_install(&token).1["request"]["id"].as_str().unwrap().to_string();
    stand.approve(&request);
    let tag = format!("maya@{TAG}");
    stand.app.admin.change(|doc| {
        let mut topology = Topology::of(doc);
        let host = topology.hosts().get_mut("box").unwrap();
        host["engineInstall"] = json!({"running": true, "tag": tag, "lines": ["$ git fetch"]});
    });
    let (status, answer) = stand.maya_install(&token);
    assert_eq!(
        (status, answer["status"].clone(), answer["job"]["running"].clone()),
        (200, json!("installing"), json!(true)),
        "{answer}"
    );
    let path = format!("/home/u/engines/maya/{TAG}");
    stand.app.admin.change(|doc| {
        let mut topology = Topology::of(doc);
        let host = topology.hosts().get_mut("box").unwrap();
        host["engineInstall"] = json!({"running": false, "tag": tag});
        host["installedEngines"] = json!([{"engine": "maya", "version": TAG, "state": "installed", "path": path}]);
    });
    let (status, answer) = stand.maya_install(&token);
    assert_eq!((status, answer["status"].clone(), answer["path"].clone()), (200, json!("installed"), json!(path)), "{answer}");
    let message = answer["message"].as_str().unwrap();
    for words in ["already installed", "sent nothing to the scout", "engine_status"] {
        assert!(message.contains(words), "{message}");
    }
    assert!(answer.get("operationId").is_none(), "the repeat started no operation");
    assert_eq!(stand.installs_asked(), 0, "a repeat never installs twice");
}

#[test]
fn the_right_to_install_writes_nothing_to_the_dictionary() {
    let stand = Stand::new("agent-engines-no-dictionary");
    let (_, token) = stand.agent("Codex", json!([install_right("box", "maya")]));
    let save = json!({"id": "u-dry", "alias": {"label": "Dry", "group": "sampling", "kind": {"type": "number"}},
        "binding": {"engine": "maya", "host": "box", "flag": "--dry", "value": 1}, "revision": "0".repeat(64)});
    let (status, refused) = stand.as_agent(&token, "POST", "/api/agent/aliases/save", Some(save));
    assert_eq!((status, refused["code"].clone()), (403, json!("insufficient_scope")), "{refused}");
}

#[test]
fn the_status_names_the_version_and_what_the_caravan_lacks_to_start_and_bind_it() {
    let stand = Stand::new("agent-engines-status");
    let (id, token) = stand.agent("Codex", json!([install_right("box", "maya")]));
    let status_of = |token: &str| stand.as_agent(token, "GET", &format!("{STATUS}?hostId=box&engine=maya"), None);
    let audit = stand.audit(&id);
    let (status, unknown) = status_of(&token);
    assert_eq!(
        (status, unknown["code"].clone()),
        (404, json!("not_found")),
        "an engine the caravan holds no package of: {unknown}"
    );
    assert_eq!(stand.audit(&id), audit, "a status read of a missing package leaves no event");
    let request = stand.maya_install(&token).1["request"]["id"].as_str().unwrap().to_string();
    stand.approve(&request);
    let path = format!("/home/u/engines/maya/{TAG}");
    stand.app.admin.change(|doc| {
        let mut topology = Topology::of(doc);
        let host = topology.hosts().get_mut("box").unwrap();
        host["installedEngines"] = json!([{"engine": "maya", "version": TAG, "state": "installed", "path": path}]);
    });
    EngineTrialRuns::of(&stand.app)
        .refuse("box", "maya", TAG, "maya is added by link: there is nothing to start it with yet")
        .unwrap();
    let audit = stand.audit(&id);
    let (status, standing) = status_of(&token);
    assert_eq!(status, 200, "{standing}");
    assert_eq!((standing["package"]["version"].clone(), standing["trust"]["state"].clone()), (json!(TAG), json!("trusted")));
    assert_eq!((standing["install"]["state"].clone(), standing["install"]["path"].clone()), (json!("installed"), json!(path)));
    assert_eq!(standing["trial"]["state"], "refused");
    let gaps: Vec<&str> = standing["gaps"].as_array().unwrap().iter().map(|gap| gap["at"].as_str().unwrap()).collect();
    assert_eq!(gaps, ["start", "arguments", "help", "trial"], "what is missing for a start and for bindings: {standing}");
    assert!(!gaps.contains(&"install"), "negative: the version stands whole");
    let start = standing["gaps"][0]["says"].as_str().unwrap();
    assert!(start.contains("no start line (`[start]`)"), "#398: what would start it, in words: {start}");
    assert_eq!(standing["bindings"], json!([]), "no binding yet");
    assert_eq!(stand.audit(&id), audit, "a successful status poll leaves no event");
    let (other_id, other) = stand.agent("Claude Code", json!([install_right("elsewhere", "maya")]));
    let audit = stand.audit(&other_id);
    assert_eq!(status_of(&other).0, 403, "negative: the status of a machine outside the grants");
    assert_eq!(stand.audit(&other_id), audit, "a refused status poll leaves no event");
}

#[test]
fn a_catalog_engine_is_trusted_once_added_with_its_licence() {
    let stand = Stand::new("agent-engines-catalog");
    let (_, token) = stand.agent("Codex", json!([install_right("box", "moonshine")]));
    let (status, asked) = stand.install(&token, json!({"hostId": "box", "engine": "moonshine"}));
    assert_eq!((status, asked["request"]["from"].clone()), (202, json!("catalog")), "a catalog engine not added waits: {asked}");
    let facts = stand.app.runners.catalog_facts("moonshine").unwrap().clone();
    let license = json!({"spdx": facts.license.clone().unwrap(), "version": facts.version().unwrap()});
    let decide = json!({"id": asked["request"]["id"], "decision": "approve", "license": license});
    let (status, approved) = stand.as_admin("POST", DECIDE, Some(decide));
    assert_eq!((status, approved["added"]["from"].clone()), (200, json!("catalog")), "{approved}");
    let (status, installing) = stand.install(&token, json!({"hostId": "box", "engine": "moonshine"}));
    assert_eq!((status, installing["status"].clone()), (200, json!("installing")), "{installing}");
    assert_eq!(stand.installs_asked(), 1);
}

#[test]
fn a_look_and_a_check_say_the_trust_of_the_package_they_read() {
    let stand = Stand::new("agent-engines-look");
    let (_, token) = stand.agent("Codex", json!([install_right("box", "maya")]));
    let (status, look) = stand.as_agent(&token, "POST", INSPECT, Some(json!({"hostId": "box", "url": URL})));
    assert_eq!((status, look["found"].clone()), (200, json!("draft")), "the wizard's own look: {look}");
    assert_eq!(look["trust"]["state"], "untrusted", "the draft reads, and nobody trusts it yet: {look}");
    assert_eq!(look["trust"]["engine"], "project-maya");
    assert_eq!(look["trust"]["granted"], false, "the draft's id is not the granted one");
    assert!(look.get("installBy").is_none(), "a new package has no hint to install by ID: {look}");
    let check = json!({"toml": maya(), "link": link()});
    let (status, checked) = stand.as_agent(&token, "POST", CHECK, Some(check.clone()));
    assert_eq!(
        (status, checked["check"]["ok"].clone(), checked["trust"]["state"].clone()),
        (200, json!(true), json!("untrusted"))
    );
    let request = stand.maya_install(&token).1["request"]["id"].as_str().unwrap().to_string();
    assert_eq!(stand.as_agent(&token, "POST", CHECK, Some(check.clone())).1["trust"]["state"], "pending");
    stand.approve(&request);
    assert_eq!(stand.as_agent(&token, "POST", CHECK, Some(check)).1["trust"]["state"], "trusted");
    let (_, look) = stand.as_agent(&token, "POST", INSPECT, Some(json!({"hostId": "box", "url": URL})));
    assert!(look.get("installBy").is_none(), "the added package has another engine ID, maya: {look}");
    let (status, refused) = stand.as_agent(&token, "POST", CHECK, Some(json!({"toml": maya(), "link": link(), "x": 1})));
    assert_eq!((status, refused["code"].clone()), (400, json!("invalid_parameter")), "an unknown field: {refused}");
}

#[test]
fn a_look_guides_install_by_id_only_for_the_added_engine_at_the_same_pin() {
    let stand = Stand::new("agent-engines-look-added");
    let (_, token) = stand.agent("Codex", json!([install_right("box", "project-maya")]));
    let toml = maya().replace("id = \"maya\"", "id = \"project-maya\"");
    let add = |tag: &str, commit: &str| {
        let package = toml.replace(TAG, tag).replace(COMMIT, commit);
        let body = json!({"toml": package, "link": {"url": URL, "tag": tag, "commit": commit},
            "license": {"spdx": "MIT", "version": tag}});
        let (status, added) = stand.as_admin("POST", "/api/engines/add", Some(body));
        assert_eq!(status, 200, "{added}");
    };
    let inspect = |url: &str| {
        let (status, looked) = stand.as_agent(&token, "POST", INSPECT, Some(json!({"hostId": "box", "url": url})));
        assert_eq!(status, 200, "{looked}");
        looked
    };
    add(TAG, COMMIT);
    let looked = inspect(URL);
    assert_eq!(looked["found"], "draft", "where the inspected text came from");
    assert_eq!(looked["engine"], "project-maya");
    assert_eq!(looked["installBy"], "engine", "{looked}");
    assert_eq!(looked["trust"]["state"], "untrusted", "trust still describes the generated text");
    assert_eq!(looked["trust"]["granted"], true);
    let (status, installed) = stand.install(&token, json!({"hostId": looked["hostId"], "engine": looked["engine"]}));
    assert_eq!((status, &installed["status"]), (200, &json!("installing")), "{installed}");
    assert!(stand.requests().is_empty(), "the stored package installs without a trust request");
    assert_eq!(stand.installs_asked(), 1);

    let other = inspect("https://example.org/other/project-maya");
    assert_eq!(other["engine"], "project-maya");
    assert!(other.get("installBy").is_none(), "the same ID from another URL: {other}");
    for (tag, commit) in [("v1.1.86", COMMIT), (TAG, "1123456789abcdef0123456789abcdef01234567")] {
        add(tag, commit);
        let other = inspect(URL);
        assert!(other.get("installBy").is_none(), "a different pin: {other}");
    }
}

#[test]
fn a_check_reports_the_draft_gaps_until_the_package_addresses_them() {
    let stand = Stand::new("agent-engines-check-gaps");
    let (_, token) = stand.agent("Codex", json!([install_right("box", "project-maya")]));
    let (status, looked) = stand.as_agent(&token, "POST", INSPECT, Some(json!({"hostId": "box", "url": URL})));
    assert_eq!(status, 200);
    let look = &looked["look"];
    let check = |toml: &str| {
        stand.as_agent(
            &token,
            "POST",
            CHECK,
            Some(json!({"toml": toml,
            "link": {"url": look["url"], "tag": look["tag"], "commit": look["commit"]}})),
        )
    };
    let draft = looked["toml"].as_str().unwrap();
    let (status, checked) = check(draft);
    assert_eq!((status, &checked["check"]["ok"], &checked["verdict"]), (200, &json!(true), &json!("incomplete")));
    let gaps = looked["gaps"].as_array().unwrap();
    let places: Vec<&str> = gaps.iter().map(|gap| gap["at"].as_str().unwrap()).collect();
    assert_eq!(places, ["engine.jobs", "install", "start.command", "models.give"]);
    assert_eq!(checked["gaps"], looked["gaps"], "same places and words as the inspect answer");

    let without_notes = draft.lines().filter(|line| !line.starts_with('#')).collect::<Vec<_>>().join("\n");
    let (status, checked) = check(&without_notes);
    assert_eq!((status, &checked["verdict"]), (200, &json!("incomplete")));
    let places: Vec<&str> = checked["gaps"].as_array().unwrap().iter().map(|gap| gap["at"].as_str().unwrap()).collect();
    assert_eq!(places, ["engine.jobs", "start.command", "models.give"], "missing fields also show without notes");

    let edited = draft.replace("[engine]\n", "[engine]\njobs = [\"llm\"]\n")
        + "\n[start]\ncommand = \"{home}/build/maya --port {port} --host {host} --model {model}\"\n\
           \n[models]\ngive = \"file\"\n";
    let (status, checked) = check(&edited);
    assert_eq!((status, &checked["verdict"], &checked["gaps"]), (200, &json!("incomplete"), &json!([gaps[1]])));

    let reviewed = edited.lines().filter(|line| !line.starts_with("#   install: ")).collect::<Vec<_>>().join("\n");
    let (status, checked) = check(&reviewed);
    assert_eq!((status, &checked["verdict"], &checked["gaps"]), (200, &json!("complete"), &json!([])));
    assert_eq!(checked["trust"]["state"], "untrusted", "a complete package still needs trust");
    assert_eq!(stand.scout.targets().len(), 1, "only inspection calls the scout");
    assert!(stand.requests().is_empty(), "check never opens an approval request");
}

#[test]
fn each_accepted_engine_look_journals_its_target_without_an_operation() {
    let stand = Stand::new("agent-engines-look-audit");
    let (id, token) = stand.agent("Codex", json!([install_right("box", "maya")]));
    let looked = |target: Value| {
        json!({"kind": "look", "actorKind": "agent", "actor": "Codex", "agentId": id, "action": "engines.install",
            "at": 1_000, "result": "looked", "code": null, "target": target, "operationId": null})
    };
    let (status, _) = stand.as_agent(&token, "POST", INSPECT, Some(json!({"hostId": "box", "url": URL})));
    assert_eq!(status, 200);
    let catalog = json!({"hostId": "box", "url": "https://github.com/ggml-org/llama.cpp", "engine": "llama-server"});
    let (status, _) = stand.as_agent(&token, "POST", INSPECT, Some(catalog));
    assert_eq!(status, 200);
    let (status, _) = stand.as_agent(&token, "POST", CHECK, Some(json!({"toml": maya(), "link": link()})));
    assert_eq!(status, 200);

    let named = looked(json!({"hostId": "box", "engineId": "llama-server"}));
    assert_eq!(stand.audit_query("hostId=box"), [named.clone(), looked(json!({"hostId": "box"}))]);
    assert_eq!(stand.audit_query("engineId=llama-server&hostId=box"), [named]);
    assert_eq!(stand.audit_query("engineId=maya"), [looked(json!({"engineId": "maya"}))]);
    assert!(stand.audit_query("engineId=project-maya").is_empty(), "a draft's inferred engine is not a named target");

    let invalid_package = json!({"toml": "[engine]\nid = \"not an id\"\n", "link": link()});
    let (status, checked) = stand.as_agent(&token, "POST", CHECK, Some(invalid_package));
    assert_eq!((status, &checked["check"]["ok"]), (200, &json!(false)));
    assert_eq!(checked["verdict"], "refused");
    assert_eq!(checked.get("gaps"), Some(&Value::Null), "the refusal gives the place to fix first");
    assert_eq!(stand.audit(&id)[0], looked(json!({})), "an accepted check of an invalid package needs no invented target");
}

#[test]
fn newer_engine_looks_evict_the_oldest_look_and_keep_the_install_outcome() {
    let stand = Stand::new("agent-engines-look-retention");
    let (_, token) = stand.agent("Codex", json!([install_right("box", "maya")]));
    let request = stand.maya_install(&token).1["request"]["id"].as_str().unwrap().to_string();
    assert_eq!(stand.approve(&request).0, 200);
    let (status, installing) = stand.maya_install(&token);
    assert_eq!(status, 200);
    let operation = installing["operationId"].as_str().unwrap();
    let outcomes = stand.audit_query(&format!("operationId={operation}"));
    assert_eq!(outcomes[0]["result"], "ok");

    assert_eq!(stand.as_agent(&token, "POST", INSPECT, Some(json!({"hostId": "box", "url": URL}))).0, 200);
    let check = json!({"toml": maya(), "link": link()});
    for _ in 0..512 {
        assert_eq!(stand.as_agent(&token, "POST", CHECK, Some(check.clone())).0, 200);
    }

    assert_eq!(stand.audit_query(&format!("operationId={operation}")), outcomes, "the install outcome stayed in the journal");
    assert_eq!(stand.audit_query("engineId=maya")[0]["kind"], "look", "recent checks are in the journal");
    assert!(stand.audit_query("hostId=box").iter().all(|event| event["kind"] != "look"), "the oldest look was evicted");
}

/// The machine's next report after an install of llama.cpp's package: the version whole, and the help of its server read off it.
fn llama_reported(stand: &Stand) -> String {
    let plan = stand.app.runners.plan("llama-server").unwrap().clone();
    let version = plan.version().to_string();
    let commit = plan.json()["source"]["git"]["commit"].clone();
    let path = format!("/home/u/engines/llama-server/{version}");
    let installed = json!({"engine": "llama-server", "version": version, "state": "installed", "path": path, "commit": commit, "finishedAt": 1_000});
    let help = json!({"state": "read", "build": format!("{path}/build/bin/llama-server:1:2"), "flags": ["--dry-multiplier", "--dry-base", "--port"],
        "package": {"path": path, "version": version, "commit": commit, "finishedAt": 1_000}});
    stand.app.admin.change(|doc| {
        let mut topology = Topology::of(doc);
        let host = topology.hosts().get_mut("box").unwrap();
        host["installedEngines"] = json!([installed]);
        host["buildFlags"] = json!({"llama-server": help});
    });
    version
}

fn dry_alias(stand: &Stand) -> (String, Value) {
    let engine = stand.app.admin.read(|doc| {
        crate::domain::engine_ids::EngineIds::first_of_engine(doc, &stand.app.runners, "llama-server").unwrap().unwrap().number
    });
    let draft = json!({"name": "DRY multiplier", "comment": "The DRY penalty multiplier.", "group": "tabChat",
        "template": {"type": "number", "min": 0, "max": 5},
        "commands": {&engine: {"words": ["--dry-multiplier", "{v}"]}}});
    (engine, draft)
}

#[test]
fn a_trusted_install_sees_the_alias_command_in_the_installed_help() {
    let stand = Stand::new("agent-engines-binding");
    let group = json!({"groupId": "tabChat"});
    let grants = json!([install_right("box", "llama-server"), {"action": "aliases.write", "target": group},
        {"action": "params.read", "target": group}]);
    let (_, token) = stand.agent("Codex", grants);
    let facts = stand.app.runners.catalog_facts("llama-server").unwrap().clone();
    let license = json!({"spdx": facts.license.clone().unwrap(), "version": facts.version().unwrap()});
    assert_eq!(stand.as_admin("POST", "/api/engines/add", Some(json!({"engine": "llama-server", "license": license}))).0, 200);
    let (status, installing) = stand.install(&token, json!({"hostId": "box", "engine": "llama-server"}));
    assert_eq!((status, installing["status"].clone()), (200, json!("installing")), "{installing}");
    llama_reported(&stand);
    let (engine, draft) = dry_alias(&stand);
    let change =
        |path: &str, body: &Value| stand.as_agent(&token, "POST", &format!("/api/agent/aliases/{path}"), Some(body.clone()));
    let (status, preview) = change("preview", &draft);
    assert_eq!(status, 200, "{preview}");
    assert_eq!(preview["examples"][&engine]["words"][0], "--dry-multiplier");
    let (status, saved) = change("save", &draft);
    assert_eq!(status, 200, "{saved}");
    let (_, standing) = stand.as_agent(&token, "GET", &format!("{STATUS}?hostId=box&engine=llama-server"), None);
    let bound = standing["bindings"].as_array().unwrap().iter().find(|row| row["aliasId"] == saved["id"]).unwrap();
    assert_eq!(bound["evidence"]["status"], "observed");
    assert_eq!(bound["needsCheck"], false);
    assert_eq!(bound["args"], json!(["--dry-multiplier", "{v}"]));
    assert!(bound.get("by").is_none());
}

#[test]
fn a_version_names_who_installed_it_the_agent_or_the_operator() {
    let stand = Stand::new("agent-engines-installers");
    let (id, token) = stand.agent("Codex", json!([install_right("box", "maya")]));
    let request = stand.maya_install(&token).1["request"]["id"].as_str().unwrap().to_string();
    stand.approve(&request);
    let installing = stand.maya_install(&token).1;
    let tag = format!("maya@{TAG}");
    let installers = |stand: &Stand| stand.as_admin("GET", "/api/engines/installed", None).1["machines"][0]["installers"].clone();
    let by = installers(&stand)[&tag].clone();
    assert_eq!(
        (by["kind"].clone(), by["agentId"].clone(), by["name"].clone()),
        (json!("agent"), json!(id), json!("Codex")),
        "{by}"
    );
    assert_eq!(by["operationId"], installing["operationId"], "the operation that installed it");
    let status = stand.as_agent(&token, "GET", &format!("{STATUS}?hostId=box&engine=maya"), None).1;
    assert_eq!(status["install"]["installedBy"], by, "engine_status reads the same record");
    let (status, _) = stand.as_admin("POST", "/api/engines/install", Some(json!({"hostId": "box", "engine": "maya"})));
    assert_eq!(status, 200);
    let by = installers(&stand)[&tag].clone();
    assert_eq!(
        (by["kind"].clone(), by["user"].clone()),
        (json!("operator"), json!("operator")),
        "installed again from /engines: {by}"
    );
    assert!(by.get("operationId").is_none(), "an operator's install names no agent's operation");
    let blank = Stand::new("agent-engines-installers-none");
    assert_eq!(installers(&blank), json!({}), "negative: nothing installed through the controller names nobody");
}

#[test]
fn an_operator_reads_the_status_an_agent_reads_with_every_binding() {
    let stand = Stand::new("agent-engines-session-status");
    let (_, token) = stand.agent("Codex", json!([install_right("box", "llama-server")]));
    llama_reported(&stand);
    let (_, draft) = dry_alias(&stand);
    let (status, saved) = stand.as_admin("POST", "/api/aliases/put", Some(draft));
    assert_eq!(status, 200, "{saved}");
    let path = format!("{STATUS}?hostId=box&engine=llama-server").replace("/api/agent/engines/", "/api/engines/");
    let (status, operator) = stand.as_admin("GET", &path, None);
    assert_eq!(status, 200, "{operator}");
    let (status, viewer) = stand.call("GET", &path, &[("Cookie", stand.viewer.as_str())], None);
    assert_eq!((status, &viewer), (200, &operator), "a viewer reads it too");
    let agent = stand.as_agent(&token, "GET", &format!("{STATUS}?hostId=box&engine=llama-server"), None).1;
    for key in ["package", "trust", "install", "trial", "use", "gaps"] {
        assert_eq!(operator[key], agent[key], "{key}: one answer for both");
    }
    let every = operator["bindings"].as_array().unwrap().len();
    assert_eq!(
        (agent["bindings"].as_array().unwrap().len(), agent["bindingsOutsideGrants"].clone()),
        (0, json!(every)),
        "the agent holds no params.read: each binding counted, none shown"
    );
    let bound = operator["bindings"].as_array().unwrap().iter().find(|row| row["aliasId"] == saved["id"]).unwrap();
    assert_eq!((bound["needsCheck"].clone(), bound["evidence"]["status"].clone()), (json!(false), json!("observed")), "{bound}");
    assert!(bound.get("by").is_none());
    assert_eq!(operator["bindingsOutsideGrants"], 0);
    let (status, _) = stand.as_admin("GET", "/api/engines/status?hostId=box", None);
    assert_eq!(status, 400, "no engine named");
}

#[test]
fn the_agent_and_editor_store_identical_alias_rows() {
    let stand = Stand::new("agent-alias-identical");
    let (_, token) = stand.agent("Codex", json!([{"action": "aliases.write", "target": {"groupId": "tabChat"}}]));
    let (_, draft) = dry_alias(&stand);
    let (status, edited) = stand.as_admin("POST", "/api/aliases/put", Some(draft.clone()));
    assert_eq!(status, 200, "{edited}");
    let mut draft = draft;
    draft["id"] = edited["id"].clone();
    let (status, saved) = stand.as_agent(&token, "POST", "/api/agent/aliases/save", Some(draft));
    assert_eq!(status, 200, "{saved}");
    let persisted = stand.app.admin.read(|doc| doc["paramEntries"][saved["id"].as_str().unwrap()].to_string());
    assert_eq!(saved["alias"].to_string(), persisted);
    assert_eq!(edited["alias"].to_string(), persisted);
    assert!(saved["alias"].get("authors").is_none());
}

#[test]
fn an_agent_reads_and_writes_the_notes_of_alias_values_as_the_editor_does() {
    let stand = Stand::new("agent-alias-value-notes");
    let write = json!({"action": "aliases.write", "target": {"groupId": "tabChat"}});
    let read = json!({"action": "params.read", "target": {"groupId": "tabChat"}});
    let (_, token) = stand.agent("Editor", json!([write, read]));
    let notes =
        json!([{"value": "Answer briefly.", "note": "short answers"}, {"value": "Think first.", "note": "slower, better"}]);
    let draft = json!({"name": "System prompt", "comment": "Text before the chat.", "group": "tabChat", "template": {"type": "text"},
                       "valueNotes": notes});
    let (status, preview) = stand.as_agent(&token, "POST", "/api/agent/aliases/preview", Some(draft.clone()));
    assert_eq!((status, preview["ok"].clone()), (200, json!(true)), "{preview}");
    let (status, saved) = stand.as_agent(&token, "POST", "/api/agent/aliases/save", Some(draft.clone()));
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["alias"]["valueNotes"], notes);
    let (_, found) = stand.as_agent(&token, "GET", "/api/agent/aliases/find?q=System", None);
    assert_eq!(found["aliases"][0]["valueNotes"], notes, "the agent reads what it wrote");
    let operator = stand.as_admin("GET", "/api/aliases", None).1;
    let listed = operator["aliases"].as_array().unwrap().iter().find(|row| row["id"] == saved["id"]).unwrap();
    assert_eq!(listed["valueNotes"], notes, "the page reads what the agent wrote");
    // The same draft again changes nothing; the same draft with one note changed is a change.
    let (_, again) = stand.as_agent(
        &token,
        "POST",
        "/api/agent/aliases/save",
        Some(json!({"id": saved["id"], "name": "System prompt",
        "comment": "Text before the chat.", "group": "tabChat", "template": {"type": "text"}, "valueNotes": notes})),
    );
    assert_eq!(again["unchanged"], json!(true), "{again}");
    // An agent that leaves the field out does not wipe the words of the owner: the alias is as it was.
    let (_, left_out) = stand.as_agent(
        &token,
        "POST",
        "/api/agent/aliases/save",
        Some(json!({"id": saved["id"], "name": "System prompt",
        "comment": "Text before the chat.", "group": "tabChat", "template": {"type": "text"}})),
    );
    assert_eq!(
        (left_out["unchanged"].clone(), left_out["alias"]["valueNotes"].clone()),
        (json!(true), notes.clone()),
        "{left_out}"
    );
    // A value the alias's own rule refuses is the same keyed 400 on the agent's path.
    let mut long = draft;
    long["id"] = saved["id"].clone();
    long["valueNotes"] = json!([{"value": "x".repeat(161), "note": "too long"}]);
    let (status, refused) = stand.as_agent(&token, "POST", "/api/agent/aliases/save", Some(long));
    assert_eq!((status, refused["key"].clone()), (400, json!("bvTextLength")), "{refused}");
    // A token that may only read cannot write a note.
    let (_, reader) = stand.agent("Reader", json!([{"action": "params.read", "target": {"groupId": "tabChat"}}]));
    let (status, _) = stand.as_agent(
        &reader,
        "POST",
        "/api/agent/aliases/save",
        Some(json!({"id": saved["id"], "name": "System prompt",
        "comment": "Text before the chat.", "group": "tabChat", "template": {"type": "text"}, "valueNotes": []})),
    );
    assert_eq!(status, 403);
    assert_eq!(stand.app.admin.read(|doc| doc["paramEntries"][saved["id"].as_str().unwrap()]["valueNotes"].clone()), notes);
}

#[test]
fn the_journal_is_searched_by_engine_and_machine() {
    let stand = Stand::new("agent-engines-journal");
    let (id, token) = stand.agent("Codex", json!([install_right("box", "maya"), install_right("box", "moonshine")]));
    stand.maya_install(&token);
    stand.install(&token, json!({"hostId": "box", "engine": "moonshine"}));
    stand.install(&token, json!({"hostId": "elsewhere", "engine": "maya"}));
    let events = |query: &str| stand.audit_query(query);
    let maya = events("engineId=maya&hostId=box");
    assert!(!maya.is_empty(), "the install of maya on box is found");
    assert!(maya.iter().all(|event| event["target"]["engineId"] == "maya" && event["target"]["hostId"] == "box"), "{maya:?}");
    let moonshine = events("engineId=moonshine");
    assert!(!moonshine.is_empty() && moonshine.iter().all(|event| event["target"]["engineId"] == "moonshine"), "{moonshine:?}");
    let elsewhere = events("hostId=elsewhere");
    assert!(!elsewhere.is_empty() && elsewhere.iter().all(|event| event["target"]["hostId"] == "elsewhere"), "{elsewhere:?}");
    assert_eq!(events(&format!("agentId={id}&engineId=maya&hostId=box")), maya, "an account narrows it no further here");
    assert!(events("engineId=no-such").is_empty(), "negative: an engine nobody named finds nothing");
}

#[test]
fn agent_alias_batch_is_atomic_and_retries_keep_the_same_record() {
    let stand = Stand::new("agent-alias-batch");
    let (_, token) = stand.agent(
        "Editor",
        json!([
            {"action": "aliases.write", "target": {"groupId": "tabChat"}},
            {"action": "params.read", "target": {"groupId": "tabChat"}}
        ]),
    );
    let approved = json!({"name": "Agent draft", "comment": "An example", "group": "tabChat", "template": {"type": "text"}});
    let mut denied = approved.clone();
    denied["name"] = json!("Outside scope");
    denied["group"] = json!("tabMemory");
    let save = |body| stand.as_agent(&token, "POST", "/api/agent/aliases/save", Some(body));
    assert_eq!(save(json!({"aliases": [approved, denied]})).0, 403);
    assert!(stand.app.admin.read(|doc| doc.get("paramEntries").and_then(Value::as_object).is_none_or(|map| map.is_empty())));
    let (status, added) = save(approved.clone());
    assert_eq!(status, 200, "{added}");
    assert!(added["id"].as_str().unwrap().starts_with("u-"));
    assert_eq!(added["alias"].as_object().unwrap().len(), 8);
    let (status, retry) = save(approved);
    assert_eq!(status, 200, "{retry}");
    assert_eq!(retry["alias"], added["alias"]);
    assert_eq!(retry["unchanged"], true);
}

#[test]
fn alias_role_transfers_check_both_groups_and_use_the_editors_validation() {
    let stand = Stand::new("agent-alias-role");
    let (_, narrow) = stand.agent("Chat editor", json!([{"action": "aliases.write", "target": {"groupId": "tabChat"}}]));
    let (_, both) = stand.agent(
        "Both groups",
        json!([
            {"action": "aliases.write", "target": {"groupId": "tabChat"}},
            {"action": "aliases.write", "target": {"groupId": "tabMemory"}}
        ]),
    );
    let source = json!({"name": "Context window", "comment": "Context", "group": "tabChat", "role": "context",
        "template": {"type": "number", "integer": true, "min": 1, "max": 4096}});
    let target = json!({"name": "Incompatible target", "comment": "Other", "group": "tabMemory", "template": {"type": "text"}});
    let put = |body| stand.as_admin("POST", "/api/aliases/put", Some(body));
    let (status, from) = put(source);
    assert_eq!(status, 200, "{from}");
    let (status, to) = put(target);
    assert_eq!(status, 200, "{to}");
    let role = json!({"role": "context", "to": to["id"]});
    for suffix in ["", "/preview"] {
        let agent_path = format!("/api/agent/aliases/role{suffix}");
        let admin_path = format!("/api/aliases/role{suffix}");
        assert_eq!(stand.as_agent(&narrow, "POST", &agent_path, Some(role.clone())).0, 403);
        let (agent_status, agent) = stand.as_agent(&both, "POST", &agent_path, Some(role.clone()));
        let (admin_status, admin) = stand.as_admin("POST", &admin_path, Some(role.clone()));
        assert_eq!(agent_status, admin_status);
        assert_eq!(agent["error"], admin["error"]);
        assert!(agent["error"].is_string());
    }

    let (_, draft) = dry_alias(&stand);
    let engine = draft["commands"].as_object().unwrap().keys().next().unwrap();
    let target = json!({"name": "Protected target", "comment": "Restricted command", "group": "tabMemory",
        "template": {"type": "number", "integer": true, "min": 1, "max": 4096},
        "commands": {engine: {"words": ["--lora", "{v}"]}}});
    let (status, to) = put(target);
    assert_eq!(status, 200, "{to}");
    let role = json!({"role": "context", "to": to["id"]});
    assert_eq!(stand.as_agent(&both, "POST", "/api/agent/aliases/role", Some(role)).0, 403);
    assert_eq!(stand.app.admin.read(|doc| doc["paramEntries"][from["id"].as_str().unwrap()]["role"].clone()), "context");
}
