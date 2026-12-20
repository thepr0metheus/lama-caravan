#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use crate::app::App;
use crate::routes::AllRoutes;
use crate::store::agent_access::AgentAccess;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

const ACCOUNTS: &str = "/api/auth/agents";
const AUDIT: &str = "/api/auth/agent-audit";
const ME: &str = "/api/agent/me";

struct AgentStand {
    folder: TestFolder,
    clock: Arc<HandClock>,
    app: Arc<App>,
    routes: RouteTable,
    admin: String,
    viewer: String,
}

impl AgentStand {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        app.auth.create_user("observer", "a test password", "viewer", 1_000).unwrap();
        let cookie = |id| format!("caravan_session={}", app.auth.create_session(id, "local", "test", 1_000).unwrap());
        let (admin, viewer) = (cookie(1), cookie(2));
        Self { folder, clock, app, routes: AllRoutes::table().unwrap(), admin, viewer }
    }

    fn call(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> (u16, Value, String) {
        let body = body.map_or_else(String::new, |doc| doc.to_string());
        let extra = headers.iter().map(|(name, text)| format!("{name}: {text}\r\n")).collect::<String>();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
            body.len()
        );
        let response = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        let body = if body.is_empty() { Value::Null } else { serde_json::from_str(body).unwrap() };
        (status, body, head.to_string())
    }

    fn change(&self, doc: Value) -> (u16, Value, String) {
        self.call("POST", ACCOUNTS, &[("Cookie", &self.admin)], Some(doc))
    }

    fn create(&self, name: &str) -> String {
        let (status, created, _) = self.change(json!({"action": "create", "name": name}));
        assert_eq!(status, 200);
        assert_eq!(created["account"]["tokenState"], "unissued");
        created["account"]["id"].as_str().unwrap().to_string()
    }

    fn issue(&self, id: &str, revision: u64, until: i64) -> (String, String) {
        let (status, issued, headers) =
            self.change(json!({"action": "issue", "id": id, "revision": revision, "expiresAt": until}));
        assert_eq!(status, 200);
        assert!(headers.contains("Cache-Control: no-store"));
        (issued["token"].as_str().unwrap().to_string(), issued["operationId"].as_str().unwrap().to_string())
    }

    fn identify(&self, token: &str) -> (u16, Value, String) {
        self.call("GET", ME, &[("Authorization", &format!("bearer {token}"))], None)
    }
}

#[test]
fn agent_access_proves_identity_without_granting_the_browser_or_fleet_roles() {
    let stand = AgentStand::new("agent-access-guard");
    let id = stand.create("Codex");
    let other = stand.create("Claude Code");
    let (codex, _) = stand.issue(&id, 1, 2_000);
    let (claude, _) = stand.issue(&other, 1, 2_000);
    assert_ne!(codex, claude);
    let (status, identity, _) = stand.identify(&codex);
    assert_eq!(status, 200);
    assert_eq!(identity["id"], id);
    let mut operations: Vec<&str> =
        identity["operations"].as_array().unwrap().iter().map(|name| name.as_str().unwrap()).collect();
    operations.sort_unstable();
    assert_eq!(
        operations,
        [
            "agent_access_check",
            "agent_info",
            "aliases_find",
            "aliases_preview",
            "aliases_role",
            "aliases_save",
            "assembly_draft_save",
            "assembly_preview",
            "assembly_restart",
            "assembly_start",
            "assembly_stop",
            "catalog_find",
            "engine_check",
            "engine_ids_adapter_file",
            "engine_ids_adapter_revert",
            "engine_ids_adapter_review",
            "engine_ids_adapter_save",
            "engine_ids_list",
            "engine_ids_put",
            "engine_inspect",
            "engine_install",
            "engine_status",
            "engine_weights_download",
            "engine_weights_files",
            "launch_sets_preview",
            "launch_sets_save",
            "launch_sets_schema",
            "model_download",
            "model_download_cancel",
            "model_download_status",
            "model_files",
            "model_fits_find",
            "model_fits_set",
            "model_search",
            "operation_status",
            "weight_endings_find",
            "weight_endings_save"
        ]
    );
    let mut granted: Vec<&str> = identity["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|tool| tool["granted"] == true)
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    granted.sort_unstable();
    assert_eq!(granted, ["agent_access_check", "agent_info", "engine_ids_list"], "no grant opens only the tools that need none");
    assert_eq!(identity["grants"], json!([]));
    assert_eq!(stand.identify(&claude).1["id"], other);

    let (status, _, head) = stand.call("GET", ME, &[("Cookie", &stand.admin)], None);
    assert_eq!(status, 401);
    assert!(head.contains("WWW-Authenticate: Bearer"));
    let fleet = stand.app.auth.fleet_token_ensure().unwrap();
    assert_eq!(stand.identify(&fleet).0, 401);

    let authorization = format!("Bearer {codex}");
    for path in [ACCOUNTS, AUDIT, "/api/aliases", "/api/models/download"] {
        assert_eq!(
            stand.call("GET", path, &[("Authorization", &authorization), ("X-Caravan-Token", &codex)], None).0,
            401,
            "{path}"
        );
    }
    assert_eq!(stand.call("GET", "/metrics", &[("Authorization", &authorization)], None).0, 302);
    for path in [ACCOUNTS, AUDIT] {
        assert_eq!(stand.call("GET", path, &[("Cookie", &stand.viewer)], None).0, 403, "{path}");
    }
    assert_eq!(
        stand.call("POST", ACCOUNTS, &[("Cookie", &stand.viewer)], Some(json!({"action": "create", "name": "viewer"}))).0,
        403
    );
    assert_eq!(stand.call("POST", "/api/aliases/put", &[("Authorization", &authorization)], Some(json!({}))).0, 401);

    let list = stand.call("GET", ACCOUNTS, &[("Cookie", &stand.admin)], None).1;
    let state = stand.app.paths.auth_db.with_file_name("agent-access.json");
    assert_eq!(std::fs::metadata(&state).unwrap().permissions().mode() & 0o777, 0o600);
    let disk = std::fs::read_to_string(&state).unwrap();
    assert!(!disk.contains(&codex) && !disk.contains(&claude));
    assert!(!list.to_string().contains(&net::Sha256::of(codex.as_bytes())));
}

#[test]
fn agent_access_rotates_revokes_and_expires_tokens_without_reusing_stale_state() {
    let mut stand = AgentStand::new("agent-access-lifetime");
    let id = stand.create("agent");
    let (old, _) = stand.issue(&id, 1, 2_000);
    let (new, operation) = stand.issue(&id, 2, 1_010);
    assert_eq!(stand.identify(&old).0, 401);
    assert_eq!(stand.identify(&new).0, 200);
    assert_eq!(stand.change(json!({"action": "revoke", "id": id, "revision": 2})).0, 409);
    let path = format!("{AUDIT}?agentId={id}&operationId={operation}");
    let history = stand.call("GET", &path, &[("Cookie", &stand.admin)], None).1;
    assert_eq!(history["events"].as_array().unwrap().len(), 1);
    assert_eq!(history["events"][0]["action"], "rotate");
    assert_eq!(history["events"][0]["actor"], "operator");
    assert!(!history.to_string().contains(&new));

    stand.app = TestApp::with_clock(&stand.folder.path, &[], stand.clock.clone());
    assert_eq!(stand.identify(&new).0, 200);
    stand.clock.pass(10);
    assert_eq!(stand.identify(&new).0, 401);
    let (next, _) = stand.issue(&id, 3, 2_000);
    assert_eq!(stand.change(json!({"action": "revoke", "id": id, "revision": 4})).0, 200);
    stand.app = TestApp::with_clock(&stand.folder.path, &[], stand.clock.clone());
    assert_eq!(stand.identify(&next).0, 401);
    assert_eq!(stand.call("GET", ACCOUNTS, &[("Cookie", &stand.admin)], None).1["accounts"][0]["tokenState"], "revoked");
}

#[test]
fn agent_access_does_not_publish_a_failed_write_or_open_a_corrupt_file() {
    let folder = TestFolder::new("agent-access-write-failure");
    let path = folder.path.join("agent-access.json");
    let access = AgentAccess::open(path.clone());
    let created = access.create("owner", "agent", 1).unwrap();
    let id = created["account"]["id"].as_str().unwrap();
    let result = access.issue("owner", id, 1, 200, 1).unwrap();
    let proof = format!("Bearer {}", result["token"].as_str().unwrap());
    std::fs::rename(&path, folder.path.join("original")).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert_eq!(access.revoke("owner", id, 2, 2).err().unwrap().status, 503);
    assert!(access.identify(&proof, 2).unwrap().is_some());
    assert_eq!(access.audit(&crate::store::agent_access::AuditQuery { agent: Some(id), ..Default::default() }).unwrap().len(), 2);
    std::fs::remove_dir(&path).unwrap();
    std::fs::write(&path, b"{").unwrap();
    let corrupt = AgentAccess::open(path);
    assert_eq!(corrupt.identify(&proof, 2).err().unwrap().status, 503);
    assert_eq!(corrupt.create("owner", "agent", 1).unwrap_err().status, 503);
}

const ACCESS_CHECK: &str = "/api/agent/access-check";

impl AgentStand {
    fn rights(&self, id: &str, revision: u64, grants: Value) -> (u16, Value, String) {
        self.change(json!({"action": "set-grants", "id": id, "revision": revision, "grants": grants}))
    }

    fn check_access(&self, token: &str, request: Value) -> (u16, Value, String) {
        self.call("POST", ACCESS_CHECK, &[("Authorization", &format!("Bearer {token}"))], Some(request))
    }
}

struct AgentGrantCase;

impl AgentGrantCase {
    fn start(gpus: &[&str]) -> Value {
        json!({"action": "assemblies.start", "target": {
            "hostId": "box", "engineId": "strata", "modelId": "author/qwen", "gpuUuids": gpus
        }})
    }

    fn param(group: &str) -> Value {
        json!({"action":"params.read", "target":{"groupId":group}})
    }
}

#[test]
fn agent_access_checks_are_scoped_and_the_audit_connects_each_outcome() {
    let mut stand = AgentStand::new("agent-access-scopes");
    let first = stand.create("Codex");
    let second = stand.create("Claude Code");
    let (one, _) = stand.issue(&first, 1, 2_000);
    let (two, _) = stand.issue(&second, 1, 2_000);

    let on_a = AgentGrantCase::start(&["GPU-A"]);
    let on_b = AgentGrantCase::start(&["GPU-B"]);
    let on_both = AgentGrantCase::start(&["GPU-B", "GPU-A"]);
    let read = AgentGrantCase::param("tabChat");
    assert_eq!(stand.check_access(&one, on_a.clone()).0, 403, "an older account has no implicit rights");
    assert_eq!(stand.rights(&first, 2, json!([on_a, on_b])).0, 200);
    assert_eq!(stand.rights(&second, 2, json!([read])).0, 200);
    assert_eq!(stand.rights(&first, 2, json!([on_both])).0, 409, "the previous revision cannot restore rights");
    assert_eq!(stand.identify(&first).0, 401, "an account ID is no credential");
    assert_eq!(stand.identify(&one).1["grants"], json!([on_a, on_b]));
    assert_eq!(stand.identify(&two).1["grants"], json!([read]));

    let path = stand.app.paths.auth_db.with_file_name("agent-access.json");
    let before = std::fs::read(&path).unwrap();
    let (status, allowed, _) = stand.check_access(&one, on_a.clone());
    assert_eq!(status, 200);
    assert_eq!(allowed["allowed"], true);
    let (status, denied, _) = stand.check_access(&one, on_both.clone());
    assert_eq!(status, 403, "two independent grants do not authorize both cards");
    assert_eq!(denied["code"], "insufficient_scope");
    assert_eq!(stand.check_access(&one, AgentGrantCase::start(&[])).0, 403, "GPU permission does not permit CPU fallback");
    let mut other_host = on_a.clone();
    other_host["target"]["hostId"] = json!("other");
    assert_eq!(stand.check_access(&one, other_host).0, 403);
    let mut other_engine = on_a.clone();
    other_engine["target"]["engineId"] = json!("llama-server");
    assert_eq!(stand.check_access(&one, other_engine).0, 403);
    assert_eq!(stand.check_access(&one, read.clone()).0, 403);
    assert_eq!(stand.check_access(&two, on_a.clone()).0, 403);
    assert_eq!(stand.check_access(&two, read.clone()).0, 200);
    assert_eq!(stand.check_access(&two, AgentGrantCase::param("tabMemory")).0, 403);
    assert_eq!(stand.call("POST", ACCESS_CHECK, &[("Cookie", &stand.admin)], Some(read.clone())).0, 401);
    assert_eq!(stand.check_access(&one, json!({"action":"assemblies.start","target":{"hostId":"box"}})).0, 400);
    assert_eq!(std::fs::read(&path).unwrap(), before, "checks are visible in memory without rewriting the document");

    let event = |s: &AgentStand, decision: &Value| {
        let query = format!("{AUDIT}?agentId={first}&operationId={}", decision["operationId"].as_str().unwrap());
        s.call("GET", &query, &[("Cookie", &s.admin)], None).1["events"][0].clone()
    };
    let permitted_event = event(&stand, &allowed);
    let denied_event = event(&stand, &denied);
    assert_eq!(permitted_event["actor"], "Codex");
    assert_eq!(permitted_event["actorKind"], "agent");
    assert_eq!(permitted_event["target"], on_a["target"]);
    assert_eq!(permitted_event["action"], "assemblies.start");
    assert_eq!(permitted_event["result"], "allowed");
    assert_eq!(denied_event["result"], "denied");
    assert_eq!(denied_event["code"], "insufficient_scope");
    assert!(!denied_event.to_string().contains(&one));

    stand.app.agent_access.save_audit(Some(1_119));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    stand.app.agent_access.save_audit(Some(1_120));
    stand.app = TestApp::with_clock(&stand.folder.path, &[], stand.clock.clone());
    assert_eq!(event(&stand, &allowed), permitted_event);
    assert_eq!(event(&stand, &denied), denied_event);

    let (status, changed, _) = stand.rights(&first, 3, json!([on_both]));
    assert_eq!(status, 200);
    assert_eq!(event(&stand, &changed)["target"]["after"][0]["target"]["gpuUuids"], json!(["GPU-A", "GPU-B"]));
    assert_eq!(stand.check_access(&one, on_both).0, 200);
    let bearer = format!("Bearer {one}");
    let in_flight = stand.app.agent_access.identify(&bearer, 1_000).unwrap().unwrap();
    assert_eq!(stand.rights(&first, 4, json!([])).0, 200);
    let parsed = crate::store::agent_access::AgentRequest::read(&on_a).unwrap();
    assert_eq!(stand.app.agent_access.check(&in_flight, &parsed, 1_000).unwrap().unwrap()["allowed"], false);
    assert_eq!(stand.change(json!({"action":"revoke","id":first,"revision":5})).0, 200);
    assert!(stand.app.agent_access.check(&in_flight, &parsed, 1_000).unwrap().is_none());
    assert_eq!(stand.check_access(&one, read).0, 401);
}

#[test]
fn agent_access_refuses_unknown_fields_duplicates_and_stale_writes_without_changing_rights() {
    let stand = AgentStand::new("agent-access-invalid-scopes");
    let id = stand.create("agent");
    let (token, _) = stand.issue(&id, 1, 2_000);
    let valid = AgentGrantCase::param("tabMemory");
    for invalid in [
        json!({"action":"params.read","target":{"hostId":"box"}}),
        json!({"action":"params.read","target":{"groupId":"*","hostId":"box"}}),
        json!({"action":"unknown","target":{"groupId":"tabMemory"}}),
        json!({"action":"params.read","target":{"groupId":123}}),
        AgentGrantCase::start(&["GPU-A", "GPU-A"]),
    ] {
        assert_eq!(stand.rights(&id, 2, json!([invalid])).0, 400, "{invalid}");
    }
    assert_eq!(stand.rights(&id, 2, json!([valid, valid])).0, 400);
    assert_eq!(stand.rights(&id, 2, json!([valid])).0, 200);
    assert_eq!(stand.rights(&id, 2, json!([])).0, 409);
    assert_eq!(stand.check_access(&token, valid).0, 200);
}
