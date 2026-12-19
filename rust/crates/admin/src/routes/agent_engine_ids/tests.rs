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

/// Issue #719 step 4: admin and agent `engine-ids/put` and `remove` immediately update `RunnerRegistry::weight_formats`,
/// invalidate model caches so `/api/models` sees `.myext` right away (without Basalt parsing), and persist across restart via `ToldAtStart::read`.
#[test]
fn engine_id_weight_formats_http_admin_agent_cache_invalidation_and_restart() {
    let stand = Stand::new("engine-id-weight-formats-http");
    let rel = "PolyStrata/org/Q4/fake-model.myext";
    let file = stand.app.models_dir().join(rel);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"non-basalt binary weights").unwrap();

    // Warm the model list cache BEFORE declaring `.myext`.
    let (status, before) = stand.as_admin("GET", "/api/models/rows", None);
    assert_eq!(status, 200);
    let has_model = |resp: &Value| {
        resp["models"].as_array().unwrap().iter().any(|row| row["path"] == json!(rel) && row["kind"] == json!("model"))
    };
    assert!(!has_model(&before), "unregistered .myext must not appear in /api/models/rows");

    // Agent with `engine_ids.write` creates an engine ID declaring `.myext`.
    let writer = stand.agent("FormatWriter", json!([{"action": "engine_ids.write", "target": {}}]));
    let (status, created) = stand.as_agent(
        &writer,
        "POST",
        "/api/agent/engine-ids/put",
        Some(json!({
            "engine": "polystrata",
            "version": {"kind": "exact", "value": "v0.2.20-poly.15"},
            "launch": {"command": "{home}/polystrata --model {model} --port {port}"},
            "weightFormats": [".MYEXT", "myext"]
        })),
    );
    assert_eq!(status, 200, "{created}");
    assert_eq!(created["engineId"]["weightFormats"], json!(["myext"]));
    let num = created["engineId"]["number"].as_str().unwrap().to_string();

    // Immediately visible in /api/models/rows (cache invalidated on write, even within 5s TTL and same HandClock).
    let (status, after) = stand.as_admin("GET", "/api/models/rows", None);
    assert_eq!(status, 200);
    let row = after["models"].as_array().unwrap().iter().find(|r| r["path"] == json!(rel)).expect("model listed immediately");
    assert_eq!((&row["kind"], &row["format"]), (&json!("model"), &json!("myext")));
    assert!(row.get("sections").is_none());

    // Restarting a fresh controller over the same folder picks up `.myext` via `ToldAtStart::read`.
    assert!(stand.app.admin.save_if_touched());
    let restarted = TestApp::with_clock(&stand._folder.path, &[], HandClock::at(2_000));
    assert_eq!(restarted.runners.weight_formats().of_name(rel), Some("myext"));

    // Admin clears weightFormats via POST /api/engine-ids/put -> immediately disappears from /api/models/rows.
    let (status, cleared) = stand.as_admin("POST", "/api/engine-ids/put", Some(json!({"number": num, "weightFormats": []})));
    assert_eq!(status, 200, "{cleared}");
    assert!(cleared["engineId"].get("weightFormats").is_none());
    let (status, after_clear) = stand.as_admin("GET", "/api/models/rows", None);
    assert_eq!(status, 200);
    assert!(!has_model(&after_clear), "clearing weightFormats immediately removes file from /api/models/rows");

    // Admin sets `.myext` again, then removes the engine ID -> immediately disappears again.
    let (status, _) = stand.as_admin("POST", "/api/engine-ids/put", Some(json!({"number": num, "weightFormats": ["myext"]})));
    assert_eq!(status, 200);
    assert!(has_model(&stand.as_admin("GET", "/api/models/rows", None).1));
    let (status, _) = stand.as_admin("POST", "/api/engine-ids/remove", Some(json!({"number": num})));
    assert_eq!(status, 200);
    assert!(!has_model(&stand.as_admin("GET", "/api/models/rows", None).1), "removing engine ID immediately drops its formats");
}

/// Issue #719 step 4 (I1): admin preview/put and agent put return #722 `warnings` for `json` and `gguf` with HTTP 200,
/// save the words without refusing by meaning, and omit `warnings` when the list is clean.
#[test]
fn engine_id_weight_formats_warnings_on_admin_preview_put_and_agent_put() {
    let stand = Stand::new("engine-id-weight-formats-warnings");
    let writer = stand.agent("WarnWriter", json!([{"action": "engine_ids.write", "target": {}}]));

    let check_json_gguf_warnings = |resp: &Value, label: &str| {
        let warnings = resp["warnings"].as_array().unwrap_or_else(|| panic!("{label}: missing warnings in {resp}"));
        let pairs: Vec<(&str, &str)> = warnings
            .iter()
            .map(|w| {
                assert!(!w["says"].as_str().unwrap_or("").is_empty(), "{label}: empty says in {w}");
                (w["word"].as_str().unwrap(), w["code"].as_str().unwrap())
            })
            .collect();
        assert_eq!(pairs, vec![("json", "beside"), ("gguf", "own")], "{label}: unexpected warnings {resp}");
    };

    // 1. POST /api/engine-ids/preview with json + gguf -> 200 + warnings; with myext -> 200 without warnings key.
    let (status, prev_warn) =
        stand.as_admin("POST", "/api/engine-ids/preview", Some(json!({"engine": "ollama", "weightFormats": ["json", "gguf"]})));
    assert_eq!(status, 200, "{prev_warn}");
    check_json_gguf_warnings(&prev_warn, "admin preview");

    let (status, prev_clean) =
        stand.as_admin("POST", "/api/engine-ids/preview", Some(json!({"engine": "ollama", "weightFormats": ["myext"]})));
    assert_eq!(status, 200, "{prev_clean}");
    assert!(prev_clean.get("warnings").is_none(), "clean preview must omit warnings: {prev_clean}");

    // 2. POST /api/engine-ids/put with json + gguf -> 200 (not 400), saved, with warnings; then clean -> 200 without warnings.
    let (status, admin_put) =
        stand.as_admin("POST", "/api/engine-ids/put", Some(json!({"engine": "ollama", "weightFormats": ["json", "gguf"]})));
    assert_eq!(status, 200, "{admin_put}");
    assert_eq!(admin_put["engineId"]["weightFormats"], json!(["json", "gguf"]));
    check_json_gguf_warnings(&admin_put, "admin put");
    let admin_num = admin_put["engineId"]["number"].as_str().unwrap().to_string();

    let (status, admin_clean) =
        stand.as_admin("POST", "/api/engine-ids/put", Some(json!({"number": admin_num, "weightFormats": ["myext"]})));
    assert_eq!(status, 200, "{admin_clean}");
    assert_eq!(admin_clean["engineId"]["weightFormats"], json!(["myext"]));
    assert!(admin_clean.get("warnings").is_none(), "clean admin put must omit warnings: {admin_clean}");

    // 3. POST /api/agent/engine-ids/put with json + gguf -> 200 (not 400), saved, with warnings; then clean -> 200 without warnings.
    let (status, agent_put) = stand.as_agent(
        &writer,
        "POST",
        "/api/agent/engine-ids/put",
        Some(json!({"engine": "ollama", "weightFormats": [".json", ".GGUF"]})),
    );
    assert_eq!(status, 200, "{agent_put}");
    assert_eq!(agent_put["engineId"]["weightFormats"], json!(["json", "gguf"]));
    check_json_gguf_warnings(&agent_put, "agent put");
    let agent_num = agent_put["engineId"]["number"].as_str().unwrap().to_string();

    let (status, agent_clean) = stand.as_agent(
        &writer,
        "POST",
        "/api/agent/engine-ids/put",
        Some(json!({"number": agent_num, "weightFormats": ["myext"]})),
    );
    assert_eq!(status, 200, "{agent_clean}");
    assert_eq!(agent_clean["engineId"]["weightFormats"], json!(["myext"]));
    assert!(agent_clean.get("warnings").is_none(), "clean agent put must omit warnings: {agent_clean}");
}
