//! HTTP tests for `/api/engine-ids/adapter/*`, `/api/agent/engine-ids/*`, and `/api/cell-assets/engine-id` (issue #719).
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "test assertions")]

use crate::app::App;
use crate::routes::AllRoutes;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use net::Sha256;
use serde_json::{Value, json};
use std::sync::Arc;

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
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(2_000));
        app.auth.create_user("operator", "a test password", "admin", 2_000).unwrap();
        app.auth.create_user("observer", "a test password", "viewer", 2_000).unwrap();
        let cookie = |id| format!("caravan_session={}", app.auth.create_session(id, "local", "test", 2_000).unwrap());
        Self { _folder: folder, routes: AllRoutes::table().unwrap(), admin: cookie(1), viewer: cookie(2), app }
    }

    fn call_raw(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> (u16, String, String) {
        let body = body.map_or_else(String::new, |doc| doc.to_string());
        let extra = headers.iter().map(|(name, text)| format!("{name}: {text}\r\n")).collect::<String>();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
            body.len()
        );
        let response = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, answer) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, head.to_string(), answer.to_string())
    }

    fn call(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> (u16, Value) {
        let (status, _, answer) = self.call_raw(method, path, headers, body);
        (status, if answer.is_empty() { Value::Null } else { serde_json::from_str(&answer).unwrap() })
    }

    fn as_admin(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Cookie", self.admin.as_str())], body)
    }

    fn as_viewer(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.call(method, path, &[("Cookie", self.viewer.as_str())], body)
    }

    fn agent(&self, name: &str, grants: Value) -> String {
        let (_, created) = self.as_admin("POST", "/api/auth/agents", Some(json!({"action": "create", "name": name})));
        let id = created["account"]["id"].as_str().unwrap().to_string();
        let issue = json!({"action": "issue", "id": id, "revision": 1, "expiresAt": 9_000});
        let token = self.as_admin("POST", "/api/auth/agents", Some(issue)).1["token"].as_str().unwrap().to_string();
        let set = json!({"action": "set-grants", "id": id, "revision": 2, "grants": grants});
        assert_eq!(self.as_admin("POST", "/api/auth/agents", Some(set)).0, 200);
        token
    }

    fn as_agent(&self, token: &str, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let bearer = format!("Bearer {token}");
        self.call(method, path, &[("Authorization", bearer.as_str())], body)
    }
}

#[test]
fn agent_scopes_self_review_ban_viewer_restrictions_and_scout_asset_download() {
    let stand = Stand::new("agent-engine-ids-http");
    let bare_token = stand.agent("Bare", json!([]));
    let writer_token = stand
        .agent("Writer", json!([{"action": "engine_ids.write", "target": {}}, {"action": "engine_ids.review", "target": {}}]));
    let reviewer_token = stand.agent("Reviewer", json!([{"action": "engine_ids.review", "target": {}}]));

    // Bare agent cannot write or read adapter file (403).
    assert_eq!(
        stand
            .as_agent(
                &bare_token,
                "POST",
                "/api/agent/engine-ids/put",
                Some(json!({
                    "engine": "polystrata",
                    "version": {"kind": "exact", "value": "v1"},
                    "launch": {"command": "{adapter}/run.sh --port {port}"}
                }))
            )
            .0,
        403
    );

    // Writer creates custom engine ID and saves adapter rev 1.
    let (status, created) = stand.as_agent(
        &writer_token,
        "POST",
        "/api/agent/engine-ids/put",
        Some(json!({
            "engine": "polystrata",
            "version": {"kind": "exact", "value": "v1"},
            "launch": {"command": "{adapter}/run.sh --port {port}", "health": "/readyz"}
        })),
    );
    assert_eq!(status, 200, "{created}");
    let num = created["engineId"]["number"].as_str().unwrap().to_string();

    let script = "#!/bin/sh\necho hi\n";
    let (status, saved) = stand.as_agent(
        &writer_token,
        "POST",
        "/api/agent/engine-ids/adapter/save",
        Some(json!({"number": num, "files": [{"name": "run.sh", "content": script, "executable": true}]})),
    );
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["engineId"]["launch"]["adapter"]["ready"], false);

    // Review without rev (or with null/0) is rejected with 400 on both agent and admin routes.
    for bad in [json!({"number": num}), json!({"number": num, "rev": null}), json!({"number": num, "rev": 0})] {
        let (st_agent, body_agent) =
            stand.as_agent(&reviewer_token, "POST", "/api/agent/engine-ids/adapter/review", Some(bad.clone()));
        assert_eq!(st_agent, 400, "agent bad={bad}: {body_agent}");
        let (st_admin, body_admin) = stand.as_admin("POST", "/api/engine-ids/adapter/review", Some(bad.clone()));
        assert_eq!(st_admin, 400, "admin bad={bad}: {body_admin}");
    }

    // Writer CANNOT self-review even though Writer holds `engine_ids.review` (403)!
    let (status, denied) =
        stand.as_agent(&writer_token, "POST", "/api/agent/engine-ids/adapter/review", Some(json!({"number": num, "rev": 1})));
    assert_eq!(status, 403, "{denied}");

    // Reviewer can read the file and approve rev 1!
    let (status, file_json) =
        stand.as_agent(&reviewer_token, "GET", &format!("/api/agent/engine-ids/adapter/file?number={num}&name=run.sh"), None);
    assert_eq!(status, 200, "{file_json}");
    assert_eq!(file_json["content"], script);
    let (status, approved) =
        stand.as_agent(&reviewer_token, "POST", "/api/agent/engine-ids/adapter/review", Some(json!({"number": num, "rev": 1})));
    assert_eq!(status, 200, "{approved}");
    assert_eq!(approved["engineId"]["launch"]["adapter"]["ready"], true);

    // Stale rev race: writer saves v2 and v3; reviewing stale v2 leaves current v3 unreviewed (ready == false).
    let (status, _) = stand.as_agent(
        &writer_token,
        "POST",
        "/api/agent/engine-ids/adapter/save",
        Some(json!({"number": num, "files": [{"name": "run.sh", "content": "#!/bin/sh\necho v2\n", "executable": true}]})),
    );
    assert_eq!(status, 200);
    let (status, _) = stand.as_agent(
        &writer_token,
        "POST",
        "/api/agent/engine-ids/adapter/save",
        Some(json!({"number": num, "files": [{"name": "run.sh", "content": "#!/bin/sh\necho v3\n", "executable": true}]})),
    );
    assert_eq!(status, 200);
    let (status, stale) =
        stand.as_agent(&reviewer_token, "POST", "/api/agent/engine-ids/adapter/review", Some(json!({"number": num, "rev": 2})));
    assert_eq!(status, 200, "{stale}");
    assert_eq!(stale["engineId"]["launch"]["adapter"]["current"], 3);
    assert_eq!(stale["engineId"]["launch"]["adapter"]["ready"], false);
    let revs = stale["engineId"]["launch"]["adapter"]["revisions"].as_array().unwrap();
    assert_eq!(revs.iter().find(|r| r["rev"] == 2).unwrap()["reviewed"], true);
    assert_eq!(revs.iter().find(|r| r["rev"] == 3).unwrap()["reviewed"], false);

    // Viewer can read adapter file on admin path, but cannot write.
    assert_eq!(stand.as_viewer("GET", &format!("/api/engine-ids/adapter/file?number={num}&name=run.sh"), None).0, 200);
    assert_eq!(stand.as_viewer("POST", "/api/engine-ids/adapter/review", Some(json!({"number": num, "rev": 3}))).0, 403);

    // Scout fetches raw bytes with X-Asset-Sha256 under fleet token; unauthenticated request is 401.
    let fleet = stand.app.auth.fleet_token_ensure().unwrap();
    let asset_path = format!("/api/cell-assets/engine-id?id={num}&rev=1&name=run.sh");
    assert_eq!(stand.call_raw("GET", &asset_path, &[], None).0, 401);
    let (status, head, body) = stand.call_raw("GET", &asset_path, &[("X-Caravan-Token", fleet.as_str())], None);
    assert_eq!(status, 200);
    assert_eq!(body, script);
    let want_sha = Sha256::of(script.as_bytes());
    assert!(head.contains(&format!("X-Asset-Sha256: {want_sha}")), "missing X-Asset-Sha256 in {head}");
}
