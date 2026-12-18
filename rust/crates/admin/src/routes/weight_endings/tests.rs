#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the test's own, and answers it compares itself")]

use crate::app::App;
use crate::domain::weight_endings::WeightEndings;
use crate::routes::AllRoutes;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::sync::Arc;

const LIST: &str = "/api/weight-endings";
const SAVE: &str = "/api/weight-endings/save";
const AGENT: &str = "/api/agent/weight-endings";
const AGENT_SAVE: &str = "/api/agent/weight-endings/save";
const ACCOUNTS: &str = "/api/auth/agents";
const AUDIT: &str = "/api/auth/agent-audit";
const STRATA: &str = "Hy4-Flash-Strata/strata-engine/Hy4-Flash-SQ-64.strata";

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

    /// What the controller running now counts a weight file by — the rule, not the answer of one route.
    fn counts(&self, name: &str) -> bool {
        self.app.runners.weight_formats().of_name(name).is_some()
    }

    fn saved(&self) -> Vec<String> {
        self.app.admin.read(WeightEndings::stored)
    }
}

/// Issue #722: the page of engines reads the list with any signed-in account and saves it as an administrator, and what a save leaves is
/// the rule the whole caravan counts by, not only what one answer says. An empty list is the rule of before, said out loud.
#[test]
fn an_account_reads_the_list_and_only_an_administrator_saves_it() {
    let stand = Stand::new("weight-endings-page");
    let (status, before) = stand.as_viewer("GET", LIST, None);
    assert_eq!(status, 200, "negative: a viewer may read the rule of the caravan");
    assert_eq!(
        (&before["endings"], &before["changed"]),
        (&json!([]), &json!(null)),
        "nothing saved yet, and no one who saved it"
    );
    assert_eq!(before["formats"], json!([".gguf", ".basalt"]), "and that is the rule of before #722");
    assert_eq!(stand.as_viewer("POST", SAVE, Some(json!({"endings": ["strata"]}))).0, 403, "negative: a viewer writes nothing");

    let (status, saved) = stand.as_admin("POST", SAVE, Some(json!({"endings": [" .Strata ", "strata"]})));
    assert_eq!(status, 200, "{saved}");
    assert_eq!(
        saved["endings"],
        json!(["strata"]),
        "the word is read once: its dot off, its letters small, a word said twice one"
    );
    assert_eq!(saved["warnings"], json!([]), "a word the caravan did not know needs no warning");
    assert_eq!(
        saved["changed"],
        json!({"kind": "operator", "user": "operator", "at": 1_000}),
        "and the page is told who saved it"
    );
    assert!(stand.counts(STRATA), "and the controller running now counts by it, not only the answer");

    let (_, again) = stand.as_admin("GET", LIST, None);
    assert_eq!((&again["endings"], &again["formats"]), (&json!(["strata"]), &json!([".gguf", ".basalt", ".strata"])));
    assert_eq!(stand.as_admin("POST", SAVE, Some(json!({"endings": []}))).0, 200);
    assert!(!stand.counts(STRATA), "negative: the list back is the rule of before");
}

/// Issue #722, the two edges the owner named: a word that already means something is saved and answered with a warning, and a refusal
/// stands only for what no rule can read. A body that names no list is refused: a stray `POST {}` must not empty the field.
#[test]
fn any_word_that_can_be_read_is_saved_and_only_nonsense_is_refused() {
    let stand = Stand::new("weight-endings-words");
    let (status, answer) =
        stand.as_admin("POST", SAVE, Some(json!({"endings": ["strata", "GGUF", "safetensors", "basalt", "onnx", "json"]})));
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        answer["warnings"].as_array().unwrap().iter().map(|row| row["code"].as_str().unwrap()).collect::<Vec<_>>(),
        ["own", "folder", "package", "framework", "beside"],
        "every word the caravan knew comes back with its meaning; `strata`, which it did not, with nothing"
    );
    assert_eq!(
        answer["endings"],
        json!(["strata", "gguf", "safetensors", "basalt", "onnx", "json"]),
        "a warning never keeps a word from being saved"
    );
    assert_eq!(
        answer["formats"],
        json!([".gguf", ".basalt", ".strata", ".onnx", ".json"]),
        "and the rule grows by the words that add something only"
    );

    let before = stand.saved();
    for nonsense in [
        json!([""]),
        json!(["."]),
        json!([".."]),
        json!(["..strata"]),
        json!(["a/b"]),
        json!(["strata.txt"]),
        json!(["двоим"]),
        json!(["one two"]),
    ] {
        let (status, refused) = stand.as_admin("POST", SAVE, Some(json!({"endings": nonsense})));
        assert_eq!(status, 400, "negative: {refused}");
        assert_eq!(refused["key"], json!("weightEndingsWord"), "and the page is given the key to say it by");
    }
    let too_many: Vec<String> = (1..=21).map(|number| format!("w{number}")).collect();
    let (status, refused) = stand.as_admin("POST", SAVE, Some(json!({"endings": too_many})));
    assert_eq!(status, 400, "negative: the list is one screen");
    assert_eq!(refused["key"], json!("weightEndingsMost"), "and the page is given the limit to say it in the reader's language");
    assert_eq!(stand.saved(), before, "and none of them changed anything");

    let (status, empty) = stand.as_admin("POST", SAVE, Some(json!({})));
    assert_eq!(status, 400, "negative: a body without the list is not a wish to empty it: {empty}");
    assert_eq!(stand.saved(), before);
}

/// Issue #722: an agent reaches the same list through its own two routes. Reading it asks the right to read the catalog; writing asks a
/// grant of its own, and the journal names the agent that wrote, as it names an operator.
#[test]
fn an_agent_reads_the_rule_with_the_catalog_s_right_and_writes_it_under_its_own() {
    let stand = Stand::new("weight-endings-agent");
    let (_, plain) = stand.agent("Plain", json!([]));
    assert_eq!(stand.as_agent(&plain, "GET", AGENT, None).0, 403, "negative: an agent of no grants reads no rule");
    assert_eq!(stand.as_agent(&plain, "POST", AGENT_SAVE, Some(json!({"endings": ["strata"]}))).0, 403, "nor writes one");
    assert!(!stand.counts(STRATA), "and nothing was saved");

    let (_, reader) = stand.agent("Reader", json!([{"action": "catalog.read", "target": {"hostId": "box"}}]));
    let (status, said) = stand.as_agent(&reader, "GET", AGENT, None);
    assert_eq!(status, 200, "{said}");
    assert_eq!(said["formats"], json!([".gguf", ".basalt"]), "the same answer the page gets");
    assert_eq!(
        stand.as_agent(&reader, "POST", AGENT_SAVE, Some(json!({"endings": ["strata"]}))).0,
        403,
        "negative: reading is not writing"
    );

    let (id, writer) = stand.agent("Codex", json!([{"action": "weightEndings.write", "target": {}}]));
    let (status, saved) = stand.as_agent(&writer, "POST", AGENT_SAVE, Some(json!({"endings": ["strata"]})));
    assert_eq!(status, 200, "{saved}");
    assert_eq!(
        saved["changed"],
        json!({"kind": "agent", "agentId": id, "name": "Codex", "at": 1_000}),
        "the list keeps who wrote it"
    );
    assert!(stand.counts(STRATA), "and an agent's word is the rule of every library, as an operator's is");
    let events = stand.as_admin("GET", &format!("{AUDIT}?agentId={id}"), None).1["events"].clone();
    let written = events
        .as_array()
        .unwrap()
        .iter()
        .find(|event| event["action"] == json!("weightEndings.write"))
        .unwrap_or_else(|| panic!("the journal names no write: {events}"));
    assert_eq!((&written["result"], &written["agentId"], &written["target"]), (&json!("ok"), &json!(id), &json!({})));
}
