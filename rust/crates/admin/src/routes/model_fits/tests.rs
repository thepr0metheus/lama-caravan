#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the test's own, and answers it compares itself")]

use crate::app::App;
use crate::domain::engine_ids::EngineIds;
use crate::routes::AllRoutes;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::sync::Arc;

const FITS: &str = "/api/model-fits";
const AGENT: &str = "/api/agent/model-fits";
const ACCOUNTS: &str = "/api/auth/agents";
const AUDIT: &str = "/api/auth/agent-audit";

/// The controller with two accounts, a viewer and an administrator, and the routes of the real one.
struct Stand {
    _folder: TestFolder,
    app: Arc<App>,
    admin: String,
    viewer: String,
    routes: RouteTable,
}

impl Stand {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        app.auth.create_user("observer", "a test password", "viewer", 1_000).unwrap();
        let cookie = |id| format!("caravan_session={}", app.auth.create_session(id, "local", "test", 1_000).unwrap());
        Self { _folder: folder, routes: AllRoutes::table().unwrap(), admin: cookie(1), viewer: cookie(2), app }
    }

    fn call(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> (u16, Value) {
        let body = body.map_or_else(String::new, |doc| doc.to_string());
        let extra = headers.iter().map(|(name, text)| format!("{name}: {text}\r\n")).collect::<String>();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
            body.len()
        );
        let response = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, answer) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, if answer.is_empty() { Value::Null } else { serde_json::from_str(answer).unwrap() })
    }

    fn as_admin(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Cookie", self.admin.as_str())], body)
    }

    fn as_viewer(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Cookie", self.viewer.as_str())], body)
    }

    /// An agent's account with these grants, its token issued: its ID and its token.
    fn agent(&self, name: &str, grants: Value) -> (String, String) {
        let (_, created) = self.as_admin("POST", ACCOUNTS, Some(json!({"action": "create", "name": name})));
        let id = created["account"]["id"].as_str().unwrap().to_string();
        let issue = json!({"action": "issue", "id": id, "revision": 1, "expiresAt": 9_000});
        let token = self.as_admin("POST", ACCOUNTS, Some(issue)).1["token"].as_str().unwrap().to_string();
        let set = json!({"action": "set-grants", "id": id, "revision": 2, "grants": grants});
        assert_eq!(self.as_admin("POST", ACCOUNTS, Some(set)).0, 200, "the grants of {name}");
        (id, token)
    }

    fn as_agent(&self, token: &str, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Authorization", &format!("Bearer {token}"))], body)
    }

    /// The number of llama.cpp's first engine ID.
    fn llama(&self) -> String {
        self.app.admin.read(|doc| EngineIds::first_of_engine(doc, &self.app.runners, "llama-server")).unwrap().unwrap().number
    }
}

/// Issue #720: any signed-in account reads the marks, only an administrator sets and takes them off, and a caller of no session reads
/// nothing. A refused word changes nothing.
#[test]
fn an_account_reads_the_marks_and_only_an_administrator_sets_them() {
    let stand = Stand::new("model-fits-page");
    let llama = stand.llama();
    assert_eq!(stand.call("GET", FITS, &[], None).0, 401, "negative: no session, no marks");
    assert_eq!(stand.as_viewer("GET", FITS, None), (200, json!({"ok": true, "fits": {}})), "a viewer reads; none set yet");
    let set = json!({"model": "Qwen", "engineId": llama, "fit": true});
    assert_eq!(stand.as_viewer("POST", FITS, Some(set.clone())).0, 403, "negative: a viewer sets nothing");

    for (body, status) in [
        (json!({"model": "", "engineId": llama, "fit": true}), 400),
        (json!({"model": "Qwen", "engineId": "E99", "fit": true}), 404),
        (json!({"model": "Qwen", "engineId": llama, "fit": "yes"}), 400),
    ] {
        let (got, refused) = stand.as_admin("POST", FITS, Some(body.clone()));
        assert_eq!(got, status, "{body}: {refused}");
        assert!(refused["error"].is_string(), "{body}: the refusal says why: {refused}");
    }
    assert_eq!(stand.as_viewer("GET", FITS, None).1["fits"], json!({}), "negative: no refused word made a mark");

    let (status, answer) = stand.as_admin("POST", FITS, Some(set));
    assert_eq!(status, 200, "{answer}");
    let mark = json!({"source": "manual", "at": 1_000});
    assert_eq!(answer["fits"], json!({&llama: mark}), "the answer is the model's marks as a read shows them");
    assert_eq!(stand.as_viewer("GET", FITS, None).1["fits"], json!({"Qwen": {&llama: mark}}));
    let off = json!({"model": "Qwen", "engineId": llama, "fit": false});
    assert_eq!(stand.as_admin("POST", FITS, Some(off)).1["fits"], json!({}), "taken off, it is shown as none");
    assert_eq!(stand.as_viewer("GET", FITS, None).1["fits"], json!({}));
}

/// Issue #720: an agent reads the marks with any of four grants — the catalog's, its own write, the engine IDs' write, a draft's — and
/// sets one under a grant of its own that names no resource. The journal names the write, and a refused write the same way.
#[test]
fn an_agent_reads_with_any_of_four_grants_and_writes_under_its_own() {
    let stand = Stand::new("model-fits-agent");
    let llama = stand.llama();
    let set = json!({"model": "Qwen", "engineId": llama, "fit": true});
    assert_eq!(stand.call("GET", AGENT, &[], None).0, 401, "negative: no token, no marks");
    let (_, plain) = stand.agent("Plain", json!([]));
    assert_eq!(stand.as_agent(&plain, "GET", AGENT, None).0, 403, "negative: an agent of no grants reads no marks");
    assert_eq!(stand.as_agent(&plain, "POST", AGENT, Some(set.clone())).0, 403, "nor sets one");

    let placement = json!({"hostId": "box", "engineId": "llama-server", "modelId": "Qwen", "gpuUuids": []});
    for (name, grant) in [
        ("Catalog", json!({"action": "catalog.read", "target": {"hostId": "box"}})),
        ("Draft", json!({"action": "drafts.prepare", "target": placement})),
        ("Engines", json!({"action": "engine_ids.write", "target": {}})),
    ] {
        let (_, token) = stand.agent(name, json!([grant]));
        assert_eq!(stand.as_agent(&token, "GET", AGENT, None), (200, json!({"ok": true, "fits": {}})), "{name} reads");
        assert_eq!(stand.as_agent(&token, "POST", AGENT, Some(set.clone())).0, 403, "negative: {name} does not write");
    }

    let (id, writer) = stand.agent("Codex", json!([{"action": "model_fits.write", "target": {}}]));
    let (status, said) = stand.as_agent(&writer, "POST", AGENT, Some(set));
    assert_eq!(status, 200, "{said}");
    assert_eq!(said["fits"], json!({&llama: {"source": "manual", "at": 1_000}}));
    assert_eq!(
        stand.as_agent(&writer, "GET", AGENT, None).1["fits"],
        json!({"Qwen": {&llama: {"source": "manual", "at": 1_000}}})
    );
    let (status, refused) =
        stand.as_agent(&writer, "POST", AGENT, Some(json!({"model": "Qwen", "engineId": "E99", "fit": true})));
    assert_eq!((status, &refused["code"]), (404, &json!("not_found")), "{refused}");

    let events = stand.as_admin("GET", &format!("{AUDIT}?agentId={id}"), None).1["events"].clone();
    let results: Vec<(&Value, &Value)> = events
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["action"] == json!("model_fits.write"))
        .map(|event| (&event["result"], &event["target"]))
        .collect();
    assert_eq!(results.len(), 2, "the write and the refused write: {events}");
    assert!(results.contains(&(&json!("ok"), &json!({}))) && results.contains(&(&json!("refused"), &json!({}))), "{events}");
}
