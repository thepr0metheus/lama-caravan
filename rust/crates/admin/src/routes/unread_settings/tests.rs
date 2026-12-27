//! A caravan that did not read its settings, through the whole server: the route table, the guard of sessions and the gate after it.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use super::AllRoutes;
use crate::app::App;
use crate::models::moves::runner::MoveRunner;
use crate::store::topology::Topology;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::web::access::{Access, RouteAccess};
use crate::web::{RouteTable, server::ServedOnce};
use files::Unread;
use rules::AutostartRecovery;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

/// The settings with a comma too many, as a hand edit leaves them.
const BROKEN: &str = r#"{"hfToken":"hf_x",,"topology":{"serverSlots":{"c1":{"id":"c1","hostId":"box"}}}}"#;
const NOW: u64 = 1_798_000_000;
const HEARTBEAT: &str = "/api/topology/client-heartbeat";

/// The report of a machine that keeps the start of one build for its boot.
fn report() -> Value {
    let kept = json!({"config": {"RUNNER": "llama-server", "MODEL_FILE": "m.gguf"}, "modelPath": "m.gguf"});
    json!({"host": {"id": "box", "name": "Box"}, "autostartRequests": {"c7": kept}})
}

struct Stand {
    folder: TestFolder,
    app: Arc<App>,
    routes: RouteTable,
    file: PathBuf,
    admin: String,
    viewer: String,
    agent: String,
}

impl Stand {
    /// The accounts are made while the settings read; then the file breaks and the caravan starts again.
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(NOW));
        let at = NOW as i64;
        app.auth.create_user("operator", "a test password", "admin", at).unwrap();
        app.auth.create_user("observer", "a test password", "viewer", at).unwrap();
        let cookie = |id| format!("Cookie: caravan_session={}\r\n", app.auth.create_session(id, "local", "test", at).unwrap());
        let (admin, viewer) = (cookie(1), cookie(2));
        let file = app.paths.admin_state_file.clone();
        let mut stand = Self { folder, app, routes: AllRoutes::table().unwrap(), file, admin, viewer, agent: String::new() };
        let made = stand.asked("/api/auth/agents", json!({"action": "create", "name": "worker"})).1;
        let issue = json!({"action": "issue", "id": made["account"]["id"], "revision": 1, "expiresAt": at + 1_000});
        let token = stand.asked("/api/auth/agents", issue).1["token"].as_str().unwrap().to_string();
        stand.agent = format!("Authorization: Bearer {token}\r\n");
        std::fs::write(&stand.file, BROKEN).unwrap();
        stand.start_again();
        stand
    }

    fn start_again(&mut self) {
        self.app = TestApp::with_clock(&self.folder.path, &[], HandClock::at(NOW));
    }

    fn call(&self, who: &str, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let body = body.to_string();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: board\r\n{who}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let answer = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, rest) = answer.split_once("\r\n\r\n").unwrap();
        // absent-ok: a page is no JSON, and nothing here reads one.
        (head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap(), serde_json::from_str(rest).unwrap_or_default())
    }

    fn asked(&self, path: &str, body: Value) -> (u16, Value) {
        self.call(&self.admin, "POST", path, &body)
    }

    /// What the scout of a machine that has builds asks and reports, by its token; it reads the controller's word on the builds it keeps.
    fn scout(&self, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let token = self.app.auth.fleet_token_ensure().unwrap();
        self.call(&format!("X-Caravan-Token: {token}\r\n{}: 1\r\n", AutostartRecovery::HEADER), method, path, body)
    }

    /// The parts `files` loaded as a settings file, or, with `dry`, looked at: what the page hears.
    fn load(&self, files: &Value, dry: bool) -> Value {
        let bundle = json!({"kind": "lama-caravan-settings", "format": 1, "files": files});
        let (status, said) = self.asked("/api/settings/import", json!({"bundle": bundle, "dryRun": dry}));
        assert_eq!(status, 200, "{said}");
        said
    }

    fn repaired(&mut self) {
        std::fs::write(&self.file, BROKEN.replacen(",,", ",", 1)).unwrap();
        self.start_again();
    }

    fn untouched(&self, after: &str) {
        assert_eq!(std::fs::read_to_string(&self.file).unwrap(), BROKEN, "{after}");
        let beside = std::fs::read_dir(self.file.parent().unwrap()).unwrap().flatten();
        let kept: Vec<_> =
            beside.map(|one| one.file_name()).filter(|name| name.to_string_lossy().contains("unreadable")).collect();
        assert!(kept.is_empty(), "{after}: {kept:?}");
    }
}

#[test]
fn every_edit_of_the_route_table_is_refused_with_the_file_the_cause_and_the_way_out() {
    let stand = Stand::new("unread-every-edit");
    let why = serde_json::from_str::<Value>(BROKEN).unwrap_err().to_string();
    let mut refused = 0;
    for (method, path) in stand.routes.paths().into_iter().filter(|(method, path)| RouteAccess::edits(method, path)) {
        let who = if RouteAccess::kind(method, path) == Access::Agent { &stand.agent } else { &stand.admin };
        let (status, said) = stand.call(who, method, path, &json!({}));
        assert_eq!((status, &said["key"]), (409, &json!(Unread::KEY)), "{method} {path}: {said}");
        assert_eq!(said["params"], json!({"file": "admin.json", "why": why}), "{method} {path}");
        refused += 1;
    }
    assert!(refused > 150, "the whole table was asked, not a part of it: {refused}");
    stand.untouched("after every refusal");
}

/// The test above takes its list from `RouteAccess::edits` itself: an address let through by mistake leaves the list, and is not missed there.
#[test]
fn a_machine_is_not_let_go_while_the_settings_are_unread() {
    let stand = Stand::new("unread-disconnect");
    let (status, said) = stand.asked("/api/topology/scout/disconnect", json!({"hostId": "box"}));
    assert_eq!((status, &said["key"]), (409, &json!(Unread::KEY)), "{said}");
}

/// The body of a refused edit is not read: on a connection kept, the next request would begin in the middle of it.
#[test]
fn a_refused_edit_ends_its_connection() {
    let stand = Stand::new("unread-connection");
    let body = "GET /api/auth/me HTTP/1.1\r\nHost: board\r\nConnection: close\r\n\r\n";
    let raw = format!(
        "POST /api/models/gc HTTP/1.1\r\nHost: board\r\n{}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        stand.admin,
        body.len()
    );
    let said = ServedOnce::answer(&stand.app, &stand.routes, &raw).unwrap();
    assert!(said.starts_with("HTTP/1.1 409 "), "{said}");
    assert_eq!(said.matches("HTTP/1.1 ").count(), 1, "the body is no request: {said}");
}

#[test]
fn nobody_without_the_right_to_edit_hears_of_the_file() {
    let stand = Stand::new("unread-no-right");
    let edit = json!({"paths": ["m.gguf"], "withCells": []});
    let refusal = json!({"error": "read-only account", "key": "accountOnlyReads", "params": {}});
    assert_eq!(stand.call(&stand.viewer, "POST", "/api/models/gc", &edit), (403, refusal));
    assert_eq!(stand.call("", "POST", "/api/models/gc", &edit).0, 401);
    assert_eq!(stand.call("", "POST", "/api/agent/drafts/save", &edit).0, 401);
}

#[test]
fn questions_pages_accounts_and_machines_go_on() {
    let stand = Stand::new("unread-questions");
    let config = json!({"config": {}, "extraArgs": "--jinja"});
    for path in ["/api/parse-extra-args", "/api/llama-command-preview", "/api/aliases/basis"] {
        assert_ne!(stand.asked(path, config.clone()).0, 409, "{path}");
    }
    for path in ["/api/topology", "/api/models", "/api/engine-ids", "/api/on-demand", "/api/settings/backups"] {
        let (status, said) = stand.call(&stand.admin, "GET", path, &json!({}));
        assert!(status == 200 || status == 404, "{path}: {status} {said}");
    }
    assert_eq!(stand.scout("POST", HEARTBEAT, &report()).0, 200, "a machine's report is taken");
    let sign_in = json!({"username": "operator", "password": "a test password"});
    assert_eq!(stand.call("", "POST", "/api/auth/login", &sign_in).0, 200);
    assert_eq!(stand.asked("/api/auth/logout", json!({})).0, 200);
    stand.app.admin.save_if_touched();
    stand.untouched("after a machine's report and the writer's pass");
}

#[test]
fn the_repaired_file_and_a_restart_bring_everything_back() {
    let mut stand = Stand::new("unread-repaired");
    let note = json!({"model": "m.gguf", "note": "mine"});
    assert_eq!(stand.asked("/api/model-notes", note.clone()).0, 409);
    stand.repaired();
    assert_eq!(stand.app.admin.store().unread(), None);
    assert_eq!(stand.app.admin.read(|doc| doc["hfToken"].clone()), "hf_x");
    assert_ne!(stand.asked("/api/model-notes", note).0, 409, "and nothing is forbidden any more");
}

/// A load that brings no file is an answer of 200, as every refusal of a load is, and has the key of its words (#787).
#[test]
fn a_load_that_brings_no_file_is_said_by_a_key() {
    let stand = Stand::new("unread-no-file");
    let said = json!({"ok": false, "error": "no settings bundle in the request", "key": "settingsNoBundle", "params": {}});
    for body in [
        json!({}),
        json!({"dryRun": true}),
        json!({"bundle": null}),
        json!({"bundle": "a text"}),
        json!({"bundle": [], "dryRun": true}),
    ] {
        assert_eq!(stand.asked("/api/settings/import", body.clone()), (200, said.clone()), "{body}");
    }
    stand.untouched("after a load of nothing");
}

#[test]
fn a_loaded_settings_file_lifts_the_refusals_and_keeps_the_file_that_did_not_read() {
    let stand = Stand::new("unread-loaded");
    // Settings that did not read are not exported: the file would say that there are none.
    let (status, said) = stand.asked("/api/settings/export", json!({"secrets": true}));
    assert_eq!((status, &said["key"]), (409, &json!(Unread::KEY)), "{said}");
    let content = json!({"hfToken": "hf_y", "topology": {"serverSlots": {"c2": {"id": "c2", "hostId": "box"}}}});
    let bundle =
        json!({"kind": "lama-caravan-settings", "format": 1, "files": {"admin-state": {"kind": "json", "content": content}}});
    let (status, preview) = stand.asked("/api/settings/import", json!({"bundle": bundle, "dryRun": true}));
    assert_eq!((status, &preview["ok"]), (200, &json!(true)), "{preview}");
    stand.untouched("a look at what a load would change changes nothing");
    let (status, loaded) = stand.asked("/api/settings/import", json!({"bundle": bundle}));
    assert_eq!((status, &loaded["ok"]), (200, &json!(true)), "{loaded}");
    let kept: Vec<String> = std::fs::read_dir(stand.file.parent().unwrap())
        .unwrap()
        .flatten()
        .filter(|one| one.file_name().to_string_lossy().starts_with("admin.json.unreadable-"))
        .map(|one| std::fs::read_to_string(one.path()).unwrap())
        .collect();
    assert_eq!(kept, [BROKEN], "the file that did not read is beside, once");
    // The copy of before the load names the settings it could not hold, and takes no empty list for them.
    let before: Value = serde_json::from_slice(&std::fs::read(loaded["backup"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(before["files"]["admin-state"]["content"], Value::Null);
    assert!(before["files"]["admin-state"]["omitted"].as_str().unwrap().contains("did not read"), "{before}");
    assert_eq!(stand.app.admin.store().unread(), None);
    assert_eq!(stand.app.admin.read(|doc| doc["hfToken"].clone()), "hf_y");
    assert_ne!(stand.asked("/api/model-notes", json!({"model": "m.gguf", "note": "mine"})).0, 409);
    assert_eq!(stand.asked("/api/settings/export", json!({})).0, 200);
}

#[test]
fn a_load_that_cannot_keep_the_file_changes_nothing_at_all() {
    use std::os::unix::fs::PermissionsExt;
    let stand = Stand::new("unread-load-refused");
    let folder = stand.file.parent().unwrap();
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    // Root writes in a sealed folder: there the load goes through, as the test above says.
    let sealed = std::fs::File::create(folder.join("probe")).is_err();
    let files = json!({
        "controller-config": {"kind": "text", "content": "CTX_SIZE=\"1\"\n"},
        "admin-state": {"kind": "json", "content": {"hfToken": "hf_y"}},
    });
    let bundle = json!({"kind": "lama-caravan-settings", "format": 1, "files": files});
    let (_, said) = stand.asked("/api/settings/import", json!({"bundle": bundle}));
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    if sealed {
        assert_eq!(said["ok"], false, "{said}");
        assert!(said["error"].as_str().unwrap().contains("not kept beside"), "{said}");
        stand.untouched("after a load that was refused");
        assert!(!stand.app.paths.start_script.exists(), "the parts written before the settings are not written either");
        assert_eq!(stand.asked("/api/model-notes", json!({})).0, 409, "and edits stay refused");
    }
}

/// The write itself fails after the file is kept beside: a disk that filled up between the two. Nothing is loaded, and nobody is told it was.
#[test]
fn a_load_whose_write_fails_leaves_the_file_and_the_refusals_and_says_so() {
    let stand = Stand::new("unread-half-way");
    // A folder in the place of the file the write goes through first (`AtomicFile`).
    let thread: String = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect();
    let in_the_way = stand.file.with_file_name(format!("admin.json.{}.{thread}.tmp", std::process::id()));
    std::fs::create_dir(&in_the_way).unwrap();
    let files = json!({"admin-state": {"kind": "json", "content": {"hfToken": "hf_y"}}});
    let bundle = json!({"kind": "lama-caravan-settings", "format": 1, "files": files});
    let load = || stand.asked("/api/settings/import", json!({"bundle": bundle})).1;
    let said = load();
    let unread = stand.app.admin.store().unread().is_some();
    std::fs::remove_dir(&in_the_way).unwrap();
    stand.app.admin.saving(|doc| doc.insert("version".into(), json!(1)));
    stand.app.admin.save_if_touched();
    assert_eq!(std::fs::read_to_string(&stand.file).unwrap(), BROKEN, "the file is as it was");
    assert!(unread, "the refusals stay");
    assert_eq!(said["ok"], false, "and the person hears that nothing was loaded: {said}");
    assert_eq!(load()["ok"], true, "the second load goes through");
    assert_eq!(stand.app.admin.store().unread(), None);
}

/// A refusal that comes after the first write leaves half a load behind, and here the first write is over: the refusals would be lifted or not by luck.
#[test]
fn a_file_with_a_part_that_cannot_be_taken_leaves_the_file_and_the_refusals() {
    let stand = Stand::new("unread-load-wrong");
    let launch = json!({"kind": "text", "content": "CTX_SIZE=\"1\"\n"});
    let said = stand.load(&json!({"controller-config": launch, "admin-state": {"kind": "json", "content": []}}), false);
    assert_eq!(said["ok"], false, "{said}");
    stand.untouched("after a file with no settings object in it");
    assert!(!stand.app.paths.start_script.exists(), "nor is the part before it written");
    assert_eq!(stand.asked("/api/model-notes", json!({})).0, 409);
}

/// A settings file may hold a part of the settings alone. One without the document that did not read ends nothing: whoever loads it hears that.
#[test]
fn a_load_that_brings_no_settings_document_says_that_the_refusals_stay() {
    let stand = Stand::new("unread-load-part");
    let part = json!({"model-catalog": {"kind": "json", "content": {"endpoints": {}}}, "admin-state": {"kind": "json", "content": null}});
    for dry in [true, false] {
        let said = stand.load(&part, dry);
        assert_eq!((&said["ok"], said["stillUnread"].as_array().map(Vec::len)), (&json!(true), Some(1)), "dry {dry}: {said}");
        let left = &said["stillUnread"][0];
        assert_eq!(
            (&left["key"], &left["params"]["file"], &left["part"]),
            (&json!(Unread::KEY), &json!("admin.json"), &json!("admin-state")),
            "{said}"
        );
        stand.untouched("a load of another part leaves the file that did not read");
        assert_eq!(stand.asked("/api/model-notes", json!({})).0, 409, "dry {dry}");
    }
    let whole = json!({"admin-state": {"kind": "json", "content": {"hfToken": "hf_y"}}});
    for dry in [true, false] {
        let said = stand.load(&whole, dry);
        assert_eq!((&said["ok"], said.get("stillUnread")), (&json!(true), None), "negative, dry {dry}: {said}");
    }
}

/// A file made without secrets counts on the keys the caravan holds, and those of the settings nobody read are not at hand.
#[test]
fn a_load_over_unread_settings_says_that_the_token_stays_empty() {
    let mut stand = Stand::new("unread-load-token");
    let files = json!({"admin-state": {"kind": "json", "content": {"hfToken": "__redacted__"}}});
    assert_eq!(stand.load(&files, true)["emptied"], json!(["admin-state.hfToken"]), "said before the load");
    stand.repaired();
    assert_eq!(stand.load(&files, true).get("emptied"), None, "negative: the settings read, and the token is there");
    std::fs::write(&stand.file, BROKEN).unwrap();
    stand.start_again();
    assert_eq!(stand.load(&files, false)["emptied"], json!(["admin-state.hfToken"]), "and with it");
    assert_eq!(stand.app.admin.read(|doc| doc["hfToken"].clone()), "");
}

/// A move under way waits for the settings, whole (`Mover::settings_read`). Whoever does not want to wait for a repair stops it: the source is where it
/// was, and nothing of the settings is written.
#[test]
fn a_move_that_waits_for_the_settings_is_stopped_by_the_person() {
    let stand = Stand::new("unread-move-stopped");
    let source = stand.app.models_dir().join("M/m.gguf");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, "weights").unwrap();
    let end = |id: &str, kind: &str, root: PathBuf| json!({"id": id, "name": id, "root": root.to_string_lossy(), "kind": kind});
    let job = json!({
        "id": "mv-1", "createdAt": 1, "status": "running",
        "source": end("local", "local", stand.app.models_dir()), "target": end("lib", "library", stand.folder.path.join("lib")),
        "items": [{"key": "M/m.gguf", "files": [{"rel": "M/m.gguf", "size": 7, "stamp": []}]}],
    });
    std::fs::create_dir_all(&stand.app.paths.store_moves_dir).unwrap();
    std::fs::write(stand.app.paths.store_moves_dir.join("mv-1.json"), job.to_string()).unwrap();
    assert_eq!(MoveRunner::of(&stand.app).resume(), 1, "the start picks it up");
    let (status, said) = stand.asked("/api/model-stores/moves/cancel", json!({"id": "mv-1"}));
    assert_eq!((status, &said["ok"]), (200, &json!(true)), "{said}");
    let state = || MoveRunner::of(&stand.app).summaries()[0]["status"].clone();
    for _ in 0..1500 {
        if state() == "cancelled" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(state(), "cancelled");
    assert!(source.exists(), "the source stays");
    stand.untouched("after a move that was stopped");
    let (status, said) = stand.asked("/api/model-stores/move", json!({"paths": ["M/m.gguf"], "target": "lib"}));
    assert_eq!((status, &said["key"]), (409, &json!(Unread::KEY)), "negative: a new move is an edit: {said}");
}

/// An empty list of builds takes every build from the machine: its scout forgets them, and what it may start by itself. No list takes nothing.
#[test]
fn a_machine_hears_nothing_of_its_builds_while_the_settings_are_unread() {
    let mut stand = Stand::new("unread-heartbeat");
    let (status, said) = stand.scout("POST", HEARTBEAT, &report());
    assert_eq!((status, &said["ok"], &said["host"]["id"]), (200, &json!(true), &json!("box")), "{said}");
    for field in ["cells", AutostartRecovery::ACK, AutostartRecovery::FORGET_IDS] {
        assert!(said.get(field).is_none(), "{field}: {said}");
    }
    let slots = |stand: &Stand| stand.app.admin.change(|doc| Topology::of(doc).slots().keys().cloned().collect::<Vec<_>>());
    assert!(slots(&stand).is_empty(), "the build the scout keeps is no whole record of what the settings hold");
    stand.repaired();
    let (_, said) = stand.scout("POST", HEARTBEAT, &report());
    assert!(
        said["cells"].is_array() && said[AutostartRecovery::ACK] == true,
        "negative: the same report, the settings read: {said}"
    );
    assert_eq!(slots(&stand), ["c1", "c7"]);
}

/// Without the header of recovery (`AutostartRecovery::HEADER`), as a scout of before it reports.
#[test]
fn a_scout_that_names_no_recovery_hears_no_empty_list_either() {
    let mut stand = Stand::new("unread-old-scout");
    let heard = |stand: &Stand| {
        let token = stand.app.auth.fleet_token_ensure().unwrap();
        stand.call(&format!("X-Caravan-Token: {token}\r\n"), "POST", HEARTBEAT, &report())
    };
    let (status, said) = heard(&stand);
    assert_eq!((status, &said["ok"]), (200, &json!(true)), "{said}");
    assert!(said.get("cells").is_none(), "{said}");
    stand.repaired();
    assert!(heard(&stand).1["cells"].is_array(), "negative: the settings read, and it hears its builds");
}

/// A refused load is an answer of 200 as well: with the key of its words, or the page shows the English of the program (#772).
#[test]
fn a_refused_load_says_the_key_of_its_words() {
    let stand = Stand::new("unread-load-words");
    let part = |content: Value| json!({"admin-state": {"kind": "json", "content": content}});
    let broken = part(json!({"engineMoves": {"sierra": {"hidden": 7}}}));
    let said = json!({"ok": false, "error": "engineMoves.sierra.hidden in this settings file does not read",
                      "key": "settingsMovesUnread", "params": {"place": "engineMoves.sierra.hidden"}});
    assert_eq!((stand.load(&broken, true), stand.load(&broken, false)), (said.clone(), said));
    let wrong = json!({"ok": false, "error": "admin-state in this settings file is not a JSON object", "key": "settingsBrokenFile", "params": {}});
    assert_eq!(stand.load(&part(json!([])), true), wrong, "a part nobody can take has its words too (#787)");
    assert_eq!(stand.load(&part(json!({})), true).get("key"), None, "negative: a file that is taken is refused by nobody");
}

/// "No such build" makes a scout forget the start it keeps. A controller that does not answer leaves it the last word it heard.
#[test]
fn a_machine_that_asks_to_start_a_build_of_unread_settings_is_answered_as_by_no_controller() {
    let mut stand = Stand::new("unread-cell-start");
    let asked = |stand: &Stand, cell: &str, more: &str| {
        stand.scout("GET", &format!("/api/fleet/cell-start?hostId=box&cell={cell}{more}"), &json!({}))
    };
    for more in ["", "&fell=1"] {
        let (status, said) = asked(&stand, "c1", more);
        assert_eq!(status, 503, "{more}: {said}");
        assert!(said["error"].as_str().unwrap().contains("admin.json"), "{said}");
    }
    stand.app.admin.change(|doc| Topology::of(doc).put_slot("c9", json!({"id": "c9", "hostId": "box"})));
    assert_eq!(asked(&stand, "c9", "").0, 200, "a build that is in the settings of now is answered for as ever");
    stand.repaired();
    for more in ["", "&fell=1"] {
        assert_eq!(asked(&stand, "c1", more).0, 200, "negative: the settings read");
    }
    assert_eq!(asked(&stand, "c8", ""), (200, json!({"ok": true, "request": null})), "and a build they lack is none");
}

/// The clean-up offers what nobody needs. Nobody in the memory of now is not nobody.
#[test]
fn a_list_of_the_library_calls_no_file_unused_while_the_settings_are_unread() {
    let mut stand = Stand::new("unread-lists");
    let folder = stand.app.models_dir().join("M/maker/Q4");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("m-Q4.gguf"), "x").unwrap();
    let list = |stand: &Stand| stand.call(&stand.admin, "GET", "/api/models/unused", &json!({})).1;
    let said = list(&stand);
    let row = &said["files"][0];
    assert_eq!(row["path"], "M/maker/Q4/m-Q4.gguf", "the files are listed: {said}");
    for unsaid in [&row["referenced"], &row["referencedBy"], &row["readBy"], &said["unusedCount"], &said["unusedGb"]] {
        assert_eq!(unsaid, &Value::Null, "{said}");
    }
    assert!(row.get("referenced").is_some(), "said to be unknown, not left out");
    assert_eq!(said["ownersUnknown"]["key"], Unread::KEY, "and why: {said}");
    let (here, away) = (stand.app.models_dir(), stand.app.models_dir().with_extension("away"));
    std::fs::rename(&here, &away).unwrap();
    let said = list(&stand);
    assert_eq!(
        (&said["ok"], &said["ownersUnknown"]["key"]),
        (&json!(false), &json!(Unread::KEY)),
        "and with no folder of models: {said}"
    );
    std::fs::rename(&away, &here).unwrap();
    stand.repaired();
    let said = list(&stand);
    assert_eq!((&said["files"][0]["referenced"], &said["unusedCount"]), (&json!(false), &json!(1)), "negative: {said}");
    assert!(said.get("ownersUnknown").is_none(), "{said}");
}
