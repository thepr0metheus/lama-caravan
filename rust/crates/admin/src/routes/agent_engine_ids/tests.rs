//! HTTP tests for `/api/engine-ids/adapter/*`, `/api/agent/engine-ids/*`, and `/api/cell-assets/engine-id` (issue #719).
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "test assertions")]

use crate::app::App;
use crate::routes::AllRoutes;
use crate::tests::{HandClock, ReviewMark, TestApp, TestFolder};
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
        let host = if headers.iter().any(|(name, _)| *name == "Host") { "" } else { "Host: localhost\r\n" };
        let request = format!(
            "{method} {path} HTTP/1.1\r\n{host}Content-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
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
    // The mark names the row's key and the files read, on both routes (#714): 400 by the field without them.
    let mark = || stand.app.admin.read(|doc| ReviewMark::of(doc, &stand.app.runners, &num));
    let read = mark();
    for field in ["rowId", "files"] {
        let mut bad = read.clone();
        bad.as_object_mut().unwrap().remove(field);
        let (st_agent, body_agent) =
            stand.as_agent(&reviewer_token, "POST", "/api/agent/engine-ids/adapter/review", Some(bad.clone()));
        assert_eq!(st_agent, 400, "agent without {field}: {body_agent}");
        assert!(body_agent["error"].as_str().unwrap().contains(field), "{body_agent}");
        let (st_admin, body_admin) = stand.as_admin("POST", "/api/engine-ids/adapter/review", Some(bad));
        assert_eq!(st_admin, 400, "admin without {field}: {body_admin}");
    }

    // Writer CANNOT self-review even though Writer holds `engine_ids.review` (403)!
    let (status, denied) = stand.as_agent(&writer_token, "POST", "/api/agent/engine-ids/adapter/review", Some(read.clone()));
    assert_eq!(status, 403, "{denied}");

    // Reviewer can read the file and approve rev 1!
    let (status, file_json) =
        stand.as_agent(&reviewer_token, "GET", &format!("/api/agent/engine-ids/adapter/file?number={num}&name=run.sh"), None);
    assert_eq!(status, 200, "{file_json}");
    assert_eq!(file_json["content"], script);
    let (status, approved) = stand.as_agent(&reviewer_token, "POST", "/api/agent/engine-ids/adapter/review", Some(read));
    assert_eq!(status, 200, "{approved}");
    assert_eq!(approved["engineId"]["launch"]["adapter"]["ready"], true);

    // Stale rev race: writer saves v2 and v3; the mark of the v2 read is refused (#714), and current v3 stays unreviewed.
    let (status, _) = stand.as_agent(
        &writer_token,
        "POST",
        "/api/agent/engine-ids/adapter/save",
        Some(json!({"number": num, "files": [{"name": "run.sh", "content": "#!/bin/sh\necho v2\n", "executable": true}]})),
    );
    assert_eq!(status, 200);
    let read_v2 = mark();
    let (status, _) = stand.as_agent(
        &writer_token,
        "POST",
        "/api/agent/engine-ids/adapter/save",
        Some(json!({"number": num, "files": [{"name": "run.sh", "content": "#!/bin/sh\necho v3\n", "executable": true}]})),
    );
    assert_eq!(status, 200);
    let (status, stale) = stand.as_agent(&reviewer_token, "POST", "/api/agent/engine-ids/adapter/review", Some(read_v2));
    assert_eq!(status, 409, "{stale}");
    let (_, listed) = stand.as_agent(&reviewer_token, "GET", "/api/agent/engine-ids", None);
    let row = listed["engineIds"].as_array().unwrap().iter().find(|row| row["number"] == json!(num)).cloned().unwrap();
    assert_eq!(row["launch"]["adapter"]["current"], 3);
    assert_eq!(row["launch"]["adapter"]["ready"], false);
    let revs = row["launch"]["adapter"]["revisions"].as_array().unwrap();
    assert_eq!(revs.iter().find(|r| r["rev"] == 2).unwrap()["reviewed"], false);
    assert_eq!(revs.iter().find(|r| r["rev"] == 3).unwrap()["reviewed"], false);

    // Neither the file nor the mark is a viewer's.
    let (status, refused) = stand.as_viewer("GET", &format!("/api/engine-ids/adapter/file?number={num}&name=run.sh"), None);
    assert_eq!((status, &refused["key"]), (403, &json!("onlyAdminSees")), "#772: an adapter's file may hold a key");
    assert_eq!(stand.as_viewer("POST", "/api/engine-ids/adapter/review", Some(mark())).0, 403);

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

/// Issue #772: an agent that writes engine IDs reads a line as it is, one that reviews them has its keys hidden, and any other reads the name of its program, in
/// the list of engine IDs and in the one a search for aliases carries. An adapter's text is read whole by who writes it and by who reviews it, and by nobody else in any part.
#[test]
fn a_line_is_told_by_the_right_to_write_it_and_an_adapter_s_text_to_who_writes_or_reviews_it() {
    let stand = Stand::new("agent-engine-ids-keys");
    let reads = json!({"action": "params.read", "target": {"groupId": "tabContext"}});
    let writer = stand.agent("Writer", json!([reads, {"action": "engine_ids.write", "target": {}}]));
    let reviewer = stand.agent("Reviewer", json!([reads, {"action": "engine_ids.review", "target": {}}]));
    let reader = stand.agent("Reader", json!([reads, {"action": "catalog.read", "target": {"hostId": "box"}}]));
    let nobody = stand.agent("Nobody", json!([reads]));
    let line = "{adapter}/run.sh --port {port} --hf-token zq7-line --env=API_KEY=zq7-variable --pw zq7-nameless";
    let row = json!({"engine": "polystrata", "version": {"kind": "exact", "value": "v1"}, "launch": {"command": line, "health": "/zq7-ready"}});
    let (status, created) = stand.as_agent(&writer, "POST", "/api/agent/engine-ids/put", Some(row));
    assert_eq!(status, 200, "{created}");
    let number = created["engineId"]["number"].as_str().unwrap().to_string();
    let script = "#!/bin/sh\nexport HF_TOKEN=zq7-script\nexec serve --port \"$1\"\n";
    let files = json!({"number": number, "files": [{"name": "run.sh", "content": script, "executable": true}, {"name": "NOTES", "content": "zq7-notes"}]});
    assert_eq!(stand.as_agent(&writer, "POST", "/api/agent/engine-ids/adapter/save", Some(files)).0, 200);
    let file = |token: &str, name: &str| {
        stand.as_agent(token, "GET", &format!("/api/agent/engine-ids/adapter/file?number={number}&name={name}"), None)
    };
    let read = |token: &str| {
        ["/api/agent/engine-ids", "/api/agent/aliases/find"].map(|path| {
            let (_, listed) = stand.as_agent(token, "GET", path, None);
            let row = listed["engineIds"].as_array().unwrap().iter().find(|row| row["number"] == json!(number)).cloned().unwrap();
            (row["launch"]["command"].clone(), row["launch"]["health"].clone())
        })
    };
    let both = |command: &str, health: &str| [(json!(command), json!(health)), (json!(command), json!(health))];
    let hidden = "{adapter}/run.sh --port {port} --hf-token •••• --env=API_KEY=•••• --pw zq7-nameless";
    assert_eq!(read(&writer), both(line, "/zq7-ready"), "who writes a line reads it whole");
    assert_eq!(read(&reviewer), both(hidden, "••••"), "who reviews an adapter reads how it is started");
    for other in [&reader, &nobody] {
        assert_eq!(read(other), both("run.sh ••••", "••••"));
    }
    for whole in [&writer, &reviewer] {
        let (status, told) = file(whole, "run.sh");
        assert_eq!((status, &told["content"]), (200, &json!(script)));
        assert_eq!(told.get("opensBy"), None, "negative: a text that is told needs no other right");
    }
    let closed = |name: &str, language: Value, size: usize| {
        json!({"ok": true, "number": number, "rev": 1, "name": name, "size": size, "language": language,
               "opensBy": ["engine_ids.write", "engine_ids.review"]})
    };
    assert_eq!(file(&reader, "run.sh"), (200, closed("run.sh", json!("shell"), script.len())));
    assert_eq!(file(&reader, "NOTES"), (200, closed("NOTES", Value::Null, 9)), "a language nobody can tell is none");
    assert_eq!(file(&nobody, "run.sh").0, 403);
}

/// Issue #772: an agent reads the commands of an alias as they are where it may change that alias. Any other reads them with the keys hidden: in the
/// dictionary, in what is offered for the alias, and in the answer to a write of its own.
#[test]
fn an_agent_reads_the_commands_of_an_alias_it_may_not_change_with_the_keys_hidden() {
    let stand = Stand::new("agent-alias-keys");
    let grant = |action: &str, group: &str| json!({"action": action, "target": {"groupId": group}});
    let (reads, writes_ids) = (grant("params.read", "tabMemory"), json!({"action": "engine_ids.write", "target": {}}));
    let keeper = stand.agent("Keeper", json!([reads, writes_ids, grant("aliases.write", "tabMemory")]));
    let neighbour = stand.agent("Neighbour", json!([reads, writes_ids, grant("aliases.write", "tabContext")]));
    let row = json!({"engine": "polystrata", "version": {"kind": "exact", "value": "v1"},
                     "launch": {"command": "{adapter}/run.sh --port {port} {commands}"}});
    let (status, created) = stand.as_agent(&keeper, "POST", "/api/agent/engine-ids/put", Some(row));
    assert_eq!(status, 200, "{created}");
    let (number, key) = (created["engineId"]["number"].clone(), created["engineId"]["rowId"].clone());
    let id = number.as_str().unwrap();
    stand.app.admin.saving(|doc| {
        let alias = |place: i64, name: &str, command: Value| {
            json!({"id": name, "name": name, "comment": "What it is for.", "group": "tabMemory", "place": place, "role": null,
                   "template": {"type": "text"}, "commands": {id: command}})
        };
        let mut entries = json!({"u-door": alias(1, "u-door", json!({"words": ["--api-key", "{v}"]})),
                                 "u-word": alias(2, "u-word", json!({"words": ["--hf-token", "zq7-word", "--say", "{v}"]})),
                                 "u-size": alias(3, "u-size", json!({"words": ["--size", "{v}"]}))});
        entries["u-door"]["valueNotes"] = json!([{"value": "zq7-noted", "note": "For the night."}]);
        entries["u-door"]["comment"] = json!("What it is for: sk-zq7-comment.");
        entries["u-size"]["valueNotes"] = json!([{"value": "4", "note": "Enough."}]);
        doc.insert("paramEntries".to_string(), entries);
        let row = doc["engineIds"]["ids"].as_array_mut().unwrap().iter_mut().find(|row| row["number"] == number).unwrap();
        let offer = |alias: &str, words: Value| json!({"alias": alias, "command": {"words": words}, "state": "waiting"});
        row["commandOffers"] = json!([
            offer("u-word", json!(["--hf-token=zq7-offered", "--say", "{v}"])),
            offer("u-gone", json!(["--auth", "zq7-gone", "{v}"]))
        ]);
    });
    let read = |token: &str| {
        let (status, found) = stand.as_agent(token, "GET", "/api/agent/aliases/find", None);
        assert_eq!(status, 200, "{found}");
        let aliases = found["aliases"].as_array().unwrap();
        let alias = |name: &str| aliases.iter().find(|row| row["id"] == json!(name)).cloned().unwrap();
        let own = json!({"number": number, "rowId": key, "name": "A name"});
        let (status, put) = stand.as_agent(token, "POST", "/api/agent/engine-ids/put", Some(own));
        assert_eq!(status, 200, "{put}");
        let (_, listed) = stand.as_agent(token, "GET", "/api/agent/engine-ids", None);
        let offers =
            |row: &Value| [&row["commandOffers"][0], &row["commandOffers"][1]].map(|offer| offer["command"]["words"].clone());
        let of_list =
            |said: &Value| offers(said["engineIds"].as_array().unwrap().iter().find(|row| row["number"] == number).unwrap());
        assert_eq!(
            (of_list(&found), of_list(&listed)),
            (offers(&put["engineId"]), offers(&put["engineId"])),
            "each answer tells them alike"
        );
        json!({"word": alias("u-word")["commands"][id]["words"], "door": alias("u-door")["valueNotes"], "size": alias("u-size"),
               "comment": alias("u-door")["comment"],
               "offers": offers(&put["engineId"])})
    };
    let kept = stand.as_admin("GET", "/api/aliases", None).1["aliases"].clone();
    let (whole, hidden) = (read(&keeper), read(&neighbour));
    assert_eq!(whole["word"], json!(["--hf-token", "zq7-word", "--say", "{v}"]), "who may change the alias reads it whole");
    assert_eq!(whole["door"], json!([{"value": "zq7-noted", "note": "For the night."}]));
    assert_eq!(whole["comment"], json!("What it is for: sk-zq7-comment."));
    assert_eq!(
        hidden["comment"],
        json!("What it is for: ••••."),
        "its words stay, and a key known by its first letters does not"
    );
    let gone = json!(["--auth", "••••", "{v}"]);
    assert_eq!(
        whole["offers"],
        json!([["--hf-token=zq7-offered", "--say", "{v}"], gone]),
        "an alias that is no more is nobody's to change"
    );
    assert_eq!(
        hidden["word"],
        json!(["--hf-token", "••••", "--say", "{v}"]),
        "the right to change another group's aliases is not one to these"
    );
    assert_eq!(hidden["door"], json!([{"value": "••••", "note": "••••"}]), "the values of an alias that gives them to a key");
    assert_eq!(hidden["offers"], json!([["--hf-token=••••", "--say", "{v}"], gone]));
    assert_eq!(hidden["size"], whole["size"], "negative: an alias of no key is told whole");
    assert_eq!(stand.as_admin("GET", "/api/aliases", None).1["aliases"], kept, "what is kept is as it was");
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

/// Issue #714, step 3: the window «Команды алиасов» opens to an administrator alone — no sign-in 401, a reader 403, an agent's token
/// refused —, an agent offers commands with `put` and its record goes to the agents' journal, the commands taken change no assembly of
/// another ID, and an agent never erases a line with its adapter; the agents' list says `onMachines`.
#[test]
fn the_window_of_commands_answers_by_rights_and_an_agent_offers_but_never_erases() {
    use crate::store::topology::Topology;
    let stand = Stand::new("engine-id-commands-http");
    let writer = stand.agent("Installer", json!([{"action": "engine_ids.write", "target": {}}]));
    let reader = stand.agent("Reader", json!([]));
    let (status, made) = stand.as_admin(
        "POST",
        "/api/aliases/put",
        Some(json!({"name": "Context", "comment": "Context window.", "group": "tabMemory",
            "template": {"type": "number", "integer": true, "min": 1, "max": 1_048_576}})),
    );
    assert_eq!(status, 200, "{made}");
    let ctx = made["id"].as_str().unwrap().to_string();
    let (status, created) = stand.as_agent(
        &writer,
        "POST",
        "/api/agent/engine-ids/put",
        Some(json!({"engine": "polystrata", "version": {"kind": "exact", "value": "v1"},
            "launch": {"command": "{adapter}/run.sh --port {port} -- {commands}"}})),
    );
    assert_eq!(status, 200, "{created}");
    let (num, key) =
        (created["engineId"]["number"].as_str().unwrap().to_string(), created["engineId"]["rowId"].as_str().unwrap().to_string());
    let file = json!({"name": "run.sh", "content": "#!/bin/sh\n", "executable": true});
    let (status, _) = stand.as_agent(
        &writer,
        "POST",
        "/api/agent/engine-ids/adapter/save",
        Some(json!({"number": num, "rowId": key, "files": [file]})),
    );
    assert_eq!(status, 200);
    let audit_before = stand.as_admin("GET", "/api/auth/agent-audit", None).1.to_string().matches("engine_ids.write").count();
    let offers = json!([{"alias": ctx, "command": {"words": ["--ctx", "{v}"]}}]);
    let (status, offered) = stand.as_agent(
        &writer,
        "POST",
        "/api/agent/engine-ids/put",
        Some(json!({"number": num, "rowId": key, "commandOffers": offers})),
    );
    assert_eq!(status, 200, "{offered}");
    assert_eq!(offered["engineId"]["launch"]["adapter"]["current"], json!(1), "the adapter stays as it was");
    let audit_after = stand.as_admin("GET", "/api/auth/agent-audit", None).1.to_string().matches("engine_ids.write").count();
    assert!(audit_after > audit_before, "the agent's write is in its journal");
    let (status, refused) =
        stand.as_agent(&writer, "POST", "/api/agent/engine-ids/put", Some(json!({"number": num, "rowId": key, "launch": null})));
    assert_eq!(status, 409, "{refused}");
    let (status, listed) = stand.as_agent(&reader, "GET", "/api/agent/engine-ids", None);
    assert_eq!(status, 200);
    let row = listed["engineIds"].as_array().unwrap().iter().find(|row| row["number"] == json!(num)).cloned().unwrap();
    assert!(row["launch"]["adapter"].is_object(), "the line and its adapter are in place: {row}");
    assert!(row["onMachines"].is_array(), "the agents' list says where the version stands: {row}");

    // An assembly of another ID: its lines are the same before and after the take.
    stand.app.admin.saving(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), json!({"name": "Box", "scoutVersion": "2.77.0", "gpus": []}));
        let config = json!({"RUNNER": "llama-server", "MODEL_FILE": "m.gguf"});
        Topology::of(doc).put_slot("c22001", json!({"hostId": "box", "engineId": "E1", "config": config, "values": {}}));
    });
    let lines_before = stand.as_admin("GET", "/api/aliases/lines", None);
    assert!(lines_before.1.to_string().contains("c22001"), "the lines name the assembly: {}", lines_before.1);

    let preview = json!({"number": num, "from": "offers"});
    let decline = json!({"number": num, "rowId": key});
    for (path, body) in [
        ("/api/engine-ids/commands/preview", &preview),
        ("/api/engine-ids/commands/take", &preview),
        ("/api/engine-ids/offers/decline", &decline),
    ] {
        assert_eq!(stand.call("POST", path, &[], Some(body.clone())).0, 401, "{path}: no sign-in");
        assert_eq!(stand.as_viewer("POST", path, Some(body.clone())).0, 403, "{path}: a reader");
        assert_eq!(stand.as_agent(&writer, "POST", path, Some(body.clone())).0, 401, "{path}: an agent's token is no sign-in");
    }
    let (status, shown) = stand.as_admin("POST", "/api/engine-ids/commands/preview", Some(preview));
    assert_eq!(status, 200, "{shown}");
    let take = json!({"number": num, "rowId": key, "from": "offers", "aliases": [ctx], "digest": shown["digest"]});
    let (status, taken) = stand.as_admin("POST", "/api/engine-ids/commands/take", Some(take));
    assert_eq!(status, 200, "{taken}");
    assert_eq!(taken["engineId"]["commandOffers"][0]["state"], json!("taken"));
    let (status, declined) = stand.as_admin("POST", "/api/engine-ids/offers/decline", Some(decline));
    assert_eq!(status, 200, "{declined}");
    assert_eq!(stand.as_admin("GET", "/api/aliases/lines", None), lines_before, "no assembly of another ID changed");
    let (_, again) = stand.as_agent(
        &writer,
        "POST",
        "/api/agent/engine-ids/put",
        Some(json!({"number": num, "rowId": key, "commandOffers": offers})),
    );
    assert!(again["error"].as_str().unwrap().contains(&ctx), "an offer a person took is not asked again: {again}");
}

/// The words of «Поставить движок» (#714) done as an agent would do them: every call they name, with the bodies they show, is made to the
/// caravan's own routes under the grants they name, and each is taken; the ID made has the line the words gave and the offers they showed.
/// The calls the install words name, in their order: the method, the path past the caravan's address and, after a POST, the line of its
/// JSON as the words write it.
fn words_calls(text: &str, caravan: &str) -> Vec<(String, String, Option<String>)> {
    let mut calls = Vec::new();
    let mut lines = text.lines().map(str::trim);
    while let Some(line) = lines.next() {
        let Some((method, path)) = line.split_once(&format!(" {caravan}")) else { continue };
        if matches!(method, "GET" | "POST") {
            let body = (method == "POST").then(|| lines.next().unwrap().to_string());
            calls.push((method.to_string(), path.to_string(), body));
        }
    }
    calls
}

/// The keys of an object, in order: what a body of the words says, to hold against what its route reads.
fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    keys
}

/// A board with machine sierra, as its scout reports it, and two aliases of group tabMemory: what the install words are tried on.
fn install_stand(name: &str) -> (Stand, Vec<String>) {
    use crate::store::topology::Topology;
    let stand = Stand::new(name);
    stand.app.admin.saving(|doc| {
        let sierra = json!({"id": "sierra", "name": "sierra-pc", "ip": "10.0.0.20", "scoutPlatform": "linux-x86_64"});
        Topology::of(doc).hosts().insert("sierra".to_string(), sierra);
    });
    let mut aliases = Vec::new();
    for (name, template) in [
        ("Context", json!({"type": "number", "integer": true, "min": 1, "max": 1_048_576})),
        ("Flash", json!({"type": "boolean"})),
    ] {
        let draft = json!({"name": name, "comment": "Offered by a test.", "group": "tabMemory", "template": template});
        let (status, made) = stand.as_admin("POST", "/api/aliases/put", Some(draft));
        assert_eq!(status, 200, "{made}");
        aliases.push(made["id"].as_str().unwrap().to_string());
    }
    (stand, aliases)
}

const CARAVAN: &str = "https://caravan.example";

/// The words for sierra and PolyStrata, asked as the window asks them, behind a proxy that says https.
fn install_words(stand: &Stand) -> String {
    let asked = json!({"hostId": "sierra", "link": "https://github.com/simplexai-labs/PolyStrata"});
    let at = [("Cookie", stand.admin.as_str()), ("Host", "caravan.example"), ("X-Forwarded-Proto", "https")];
    assert_eq!(stand.as_viewer("POST", "/api/engine-ids/install-brief", Some(asked.clone())).0, 403, "a reader gets no words");
    let (status, said) = stand.call("POST", "/api/engine-ids/install-brief", &at, Some(asked));
    assert_eq!(status, 200, "{said}");
    said["text"].as_str().unwrap().to_string()
}

#[test]
fn every_call_of_the_install_words_is_taken_by_the_routes_they_name() {
    use crate::domain::engine_ids::{EngineIdLaunch, InstallBrief};
    let (stand, aliases) = install_stand("engine-install-brief-http");
    let text = install_words(&stand);
    let calls = words_calls(&text, CARAVAN);
    let named: Vec<(&str, &str)> = calls.iter().map(|(method, path, _)| (method.as_str(), path.as_str())).collect();
    let put = "/api/agent/engine-ids/put";
    assert_eq!(
        named,
        [
            ("GET", "/api/agent/me"),
            ("POST", put),
            ("GET", "/api/agent/engine-ids"),
            ("POST", "/api/agent/engine-ids/adapter/save"),
            ("GET", "/api/agent/aliases/find"),
            ("POST", put),
        ],
        "every call of the words, in their order:\n{text}"
    );

    // The bodies as the words write them say what their routes read, the nested objects too: the route's top level as its description
    // (openapi.json) has it, the rest as the routes read it. A field with a default carries another value, so a field lost is seen.
    let written = |at: usize| -> Value { serde_json::from_str(calls[at].2.as_deref().unwrap()).unwrap() };
    let (make, adapter, offers) = (written(1), written(3), written(5));
    assert_eq!(keys(&make), ["engine", "launch", "version"]);
    assert_eq!(keys(&make["version"]), ["kind", "value"]);
    assert_eq!(keys(&make["launch"]), ["command", "health"]);
    assert_eq!(keys(&adapter), ["files", "number", "rowId"]);
    assert_eq!(keys(&adapter["files"][0]), ["content", "executable", "name"]);
    assert_eq!(keys(&offers), ["commandOffers", "number", "rowId"]);
    assert_eq!(keys(&offers["commandOffers"][0]), ["alias", "command"]);
    assert_eq!(keys(&offers["commandOffers"][0]["command"]), ["words"]);
    assert_eq!(keys(&offers["commandOffers"][1]), ["alias", "none"]);
    let spec: Value = serde_json::from_str(include_str!("../openapi.json")).unwrap();
    let schema = |path: &str| spec["paths"][path]["post"]["requestBody"]["content"]["application/json"]["schema"].clone();
    for (at, path) in [(1, put), (3, "/api/agent/engine-ids/adapter/save"), (5, put)] {
        for key in keys(&written(at)) {
            assert!(schema(path)["properties"].get(key).is_some(), "{path} takes {key}");
        }
    }
    for offer in offers["commandOffers"].as_array().unwrap() {
        for key in keys(offer) {
            assert!(schema(put)["properties"]["commandOffers"]["items"]["properties"].get(key).is_some(), "an offer takes {key}");
        }
    }
    assert_ne!(make["launch"]["health"], json!(EngineIdLaunch::DEFAULT_HEALTH), "a health path lost would read as the default");
    let file = &adapter["files"][0];
    assert!(
        !file["name"].as_str().unwrap().ends_with(".sh") && file["executable"] == json!(true),
        "an executable lost would read as .sh's default"
    );

    // Walked with an agent's token of the grants the words name: every call is taken; one with the key of another row's making is refused
    // and writes nothing.
    let grants: Vec<Value> = InstallBrief::GRANTS
        .iter()
        .map(|action| json!({"action": action, "target": if *action == "params.read" { json!({"groupId": "tabMemory"}) } else { json!({}) }}))
        .collect();
    let token = stand.agent("Installer", Value::Array(grants));
    let (mut number, mut key, mut kept) = (String::new(), String::new(), Vec::new());
    let row_of = |listed: &Value, number: &str| {
        listed["engineIds"].as_array().unwrap().iter().find(|row| row["number"] == json!(number)).cloned().unwrap()
    };
    for (at, (method, path, raw)) in calls.iter().enumerate() {
        let body = raw.as_deref().map(|raw| {
            let mut filled = raw.replace("<version>", "v0.2.20").replace("<number>", &number).replace("<rowId>", &key);
            for alias in &aliases {
                filled = filled.replacen("<alias id>", alias, 1);
            }
            serde_json::from_str::<Value>(&filled).unwrap_or_else(|error| panic!("{path}: {error}: {filled}"))
        });
        if let Some(mut other) = body.clone().filter(|body| body.get("rowId").is_some()) {
            other["rowId"] = json!("r-0000000000000000");
            let before = row_of(&stand.as_agent(&token, "GET", "/api/agent/engine-ids", None).1, &number);
            let (status, answer) = stand.as_agent(&token, method, path, Some(other));
            assert_eq!(status, 409, "{path} with the key of another making: {answer}");
            let after = row_of(&stand.as_agent(&token, "GET", "/api/agent/engine-ids", None).1, &number);
            assert_eq!(after, before, "negative: {path} with the key of another making writes nothing");
        }
        let (status, answer) = stand.as_agent(&token, method, path, body.clone());
        assert_eq!(status, 200, "{method} {path}: {answer}");
        if at == 1 {
            number = answer["engineId"]["number"].as_str().unwrap().to_string();
            key = answer["engineId"]["rowId"].as_str().unwrap().to_string();
        }
        if at == 2 {
            let machines = row_of(&answer, &number)["onMachines"].clone();
            assert!(
                machines.as_array().unwrap().iter().any(|machine| machine["hostId"] == "sierra"),
                "the words' hostId: {machines}"
            );
        }
        kept.push(body);
    }

    // What the routes keep is what the words wrote, read by the words' own call of the list.
    let (_, listed) = stand.as_agent(&token, "GET", &calls[2].1, None);
    let row = row_of(&listed, &number);
    let make = kept[1].clone().unwrap();
    assert_eq!((&row["engine"], &row["version"]), (&make["engine"], &make["version"]), "{row}");
    assert_eq!(row["launch"]["command"], make["launch"]["command"]);
    assert_eq!(row["launch"]["health"], make["launch"]["health"], "the health path the words wrote, not the default");
    assert!(row["launch"]["command"].as_str().unwrap().contains("{commands}"), "the aliases reach the engine: {row}");
    let file = &kept[3].as_ref().unwrap()["files"][0];
    let saved = &row["launch"]["adapter"]["files"][0];
    assert_eq!((&saved["name"], &saved["executable"]), (&file["name"], &file["executable"]), "{row}");
    assert_eq!(saved["sha256"], json!(Sha256::of(file["content"].as_str().unwrap().as_bytes())));
    let offered: Vec<Value> = kept[5].as_ref().unwrap()["commandOffers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|offer| {
            let mut waiting = offer.clone();
            waiting["state"] = json!("waiting");
            waiting
        })
        .collect();
    assert_eq!(row["commandOffers"], json!(offered), "one command and one «none», as written, both waiting");
}

#[test]
fn the_words_name_a_machine_as_the_list_of_machines_names_it() {
    let (stand, _) = install_stand("engine-install-brief-name");
    let renamed = json!({"hostId": "sierra", "name": "Студия"});
    assert_eq!(stand.as_admin("POST", "/api/topology/client-alias", Some(renamed)).0, 200);
    let (_, installed) = stand.as_admin("GET", "/api/engines/installed", None);
    let machine =
        installed["machines"].as_array().unwrap().iter().find(|machine| machine["hostId"] == "sierra").cloned().unwrap();
    assert_eq!(machine["name"], json!("Студия"), "the list says the name a person gave: {machine}");
    let text = install_words(&stand);
    assert!(text.contains("The machine: Студия (hostId sierra), address 10.0.0.20"), "the name of the list:\n{text}");
    assert!(!text.contains("sierra-pc"), "negative: not the scout's own name:\n{text}");
}
