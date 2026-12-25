//! A caravan whose file of the clients, of the pools or of the accounts' keys does not read, through the whole server (issue #769). Taken for an empty
//! list, such a file took every client, every pool and every key with the next edit.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use super::AllRoutes;
use crate::app::App;
use crate::tests::{HandClock, TestApp, TestFolder, put_down};
use crate::web::{RouteTable, server::ServedOnce};
use files::Unread;
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const NOW: u64 = 1_798_000_000;
const KEY: &str = "not-for-a-page";

/// A way a file stops reading: by a hand, by a disk with no room, by a crash in the middle of a write, by its rights.
type Break = (&'static str, fn(&Path));

const BREAKS: [Break; 4] = [
    ("a comma too many", |path| std::fs::write(path, Stand::text(path).replacen(',', ",,", 1)).unwrap()),
    ("half of it", |path| std::fs::write(path, &Stand::text(path)[..Stand::text(path).len() / 2]).unwrap()),
    ("0 bytes", |path| std::fs::write(path, "").unwrap()),
    (CLOSED, |path| Stand::rights(path, 0o000)),
];
const CLOSED: &str = "no right to read it";

/// A file of the board's lists: its part in the answer of the board, its name and the edits it takes. The first of them goes through once the file
/// reads, with no answer of a provider.
struct List {
    part: &'static str,
    file: &'static str,
    edits: Vec<(&'static str, Value)>,
}

impl List {
    fn all() -> [Self; 3] {
        let account = json!({"account": {"id": "key", "type": "custom", "name": "Named anew", "baseUrl": "http://127.0.0.1:9/v1", "authMode": "apiKey"}});
        [
            Self {
                part: "clients",
                file: "agent-proxies.json",
                edits: vec![
                    ("/api/consumers/create", json!({"name": "Second"})),
                    ("/api/consumers/deny", json!({"routeId": "client-1", "deny": ["pool:std"]})),
                    ("/api/agent-proxies/route-delete", json!({"routeId": "client-1"})),
                    ("/api/agent-proxies/policy", json!({"policy": {"maxSlots": 3}})),
                    ("/api/agent-proxy-entry", json!({"port": 23_990})),
                ],
            },
            Self {
                part: "pools",
                file: "cloud-providers.json",
                edits: vec![
                    ("/api/board-providers/add", json!({"kind": "anthropic"})),
                    ("/api/cloud-accounts/save", account),
                    ("/api/pools/create", json!({"name": "Second", "accountId": "key", "model": "m1"})),
                    ("/api/pools/delete", json!({"id": "std"})),
                    ("/api/cloud-accounts/delete", json!({"id": "key"})),
                ],
            },
            Self {
                part: "keys",
                file: "provider-secrets.json",
                edits: vec![
                    ("/api/cloud-accounts/key-delete", json!({"id": "key"})),
                    ("/api/cloud-accounts/key", json!({"id": "key", "apiKey": "another"})),
                    ("/api/cloud-accounts/delete", json!({"id": "key"})),
                ],
            },
        ]
    }
}

struct Stand {
    folder: TestFolder,
    app: Arc<App>,
    routes: RouteTable,
    admin: String,
}

impl Stand {
    /// One client, one account with its key, one pool of it.
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(NOW));
        app.auth.create_user("operator", "a test password", "admin", NOW as i64).unwrap();
        let admin = format!("Cookie: caravan_session={}\r\n", app.auth.create_session(1, "local", "test", NOW as i64).unwrap());
        let client = json!({"id": "client-1", "kind": "consumer", "label": "Worker", "apiKey": "a-client-s-key", "deny": []});
        // With the entry on: a new client is refused without one, whatever its file is.
        let clients = json!({"routes": [client], "policy": {"maxSlots": 2}, "entry": {"port": 23_456}});
        put_down(&app.paths.agent_proxy_config_file, &clients);
        let account =
            json!({"id": "key", "type": "custom", "name": "Key", "baseUrl": "http://127.0.0.1:9/v1", "authMode": "apiKey"});
        // Two accounts nobody has signed in yet: one signs in by a code, the other has a cabinet.
        let plan = json!({"id": "plan", "type": "openai-subscription", "accountType": "openai-subscription", "name": "Plan",
                          "baseUrl": "https://chatgpt.com/backend-api", "authMode": "oauth",
                          "oauthConfig": {"tokenUrl": "https://auth.test/token", "clientId": "app"}});
        let cabinet = json!({"id": "cabinet", "type": "qwen-token", "name": "Cabinet", "baseUrl": "http://127.0.0.1:9/v1", "authMode": "apiKey"});
        let row = json!({"id": "r1", "kind": "account", "accountId": "key", "model": "m1", "enabled": true});
        let pools = json!({"accounts": [account, plan, cabinet], "pools": [{"id": "std", "name": "Std", "steps": [row]}],
                           "boardProviders": ["openai"]});
        put_down(&app.paths.cloud_providers_file, &pools);
        put_down(&app.paths.provider_secrets_file, &json!({"key": {"apiKey": KEY, "savedAt": 1}}));
        Self { folder, app, routes: AllRoutes::table().unwrap(), admin }
    }

    fn start_again(&mut self) {
        self.app = TestApp::with_clock(&self.folder.path, &[], HandClock::at(NOW));
    }

    fn text(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    fn rights(path: &Path, mode: u32) {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn path(&self, file: &str) -> PathBuf {
        let paths = &self.app.paths;
        let lists = [&paths.agent_proxy_config_file, &paths.cloud_providers_file, &paths.provider_secrets_file];
        lists.into_iter().find(|path| path.ends_with(file)).unwrap().clone()
    }

    /// What the three files hold, whatever their rights: a refused edit changes none of them, the neighbours included.
    fn bytes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let of = |list: &List| {
            let path = self.path(list.file);
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            Self::rights(&path, 0o600);
            let held = std::fs::read(&path).unwrap();
            Self::rights(&path, mode);
            (list.file, held)
        };
        List::all().iter().map(of).collect()
    }

    /// The copies beside the lists' files, those of a broken one among them. The locks of the keys' writers are no copy.
    fn beside(&self) -> Vec<String> {
        let mut kept = Vec::new();
        for list in List::all() {
            let folder = std::fs::read_dir(self.path(list.file).parent().unwrap()).unwrap().flatten();
            let names = folder.map(|one| one.file_name().to_string_lossy().into_owned());
            kept.extend(names.filter(|name| name != list.file && name.starts_with(list.file) && !name.ends_with(".lock")));
        }
        kept.sort();
        kept
    }

    fn call(&self, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let body = body.to_string();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: board\r\n{}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.admin,
            body.len()
        );
        let answer = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, rest) = answer.split_once("\r\n\r\n").unwrap();
        // absent-ok: every address asked here answers with JSON, and one that does not has none of the fields a test looks for.
        (head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap(), serde_json::from_str(rest).unwrap_or_default())
    }

    fn board(&self) -> Value {
        let (status, said) = self.call("GET", "/api/topology", &json!({}));
        assert_eq!(status, 200, "{said}");
        said
    }

    /// The parts `files` loaded as a settings file, or, with `dry`, looked at: what the page hears.
    fn load(&self, files: &Value, dry: bool) -> Value {
        let bundle = json!({"kind": "lama-caravan-settings", "format": 1, "files": files});
        let (status, said) = self.call("POST", "/api/settings/import", &json!({"bundle": bundle, "dryRun": dry}));
        assert_eq!(status, 200, "{said}");
        said
    }

    /// Each edit of `list` refused with the file and the cause, and nothing changed by any of them.
    fn refuses(&self, list: &List, when: &str) {
        let (before, beside) = (self.bytes(), self.beside());
        for (path, body) in &list.edits {
            let (status, said) = self.call("POST", path, body);
            assert_eq!(
                (status, &said["key"], &said["params"]["file"]),
                (409, &json!(Unread::KEY), &json!(list.file)),
                "{when}, {path}: {said}"
            );
            assert!(!said.to_string().contains(KEY), "{when}, {path}: a key is in no refusal");
            assert!(self.bytes() == before, "{when}, {path}: every file as it was");
        }
        assert_eq!(self.beside(), beside, "{when}: no copy is made of a file nobody wrote over");
    }
}

#[test]
fn a_list_that_stopped_reading_takes_no_edit_and_its_last_document_is_drawn() {
    for list in List::all() {
        for (how, breaks) in BREAKS {
            let when = format!("{}, {how}", list.file);
            let mut stand = Stand::new("unread-list-edit");
            let whole = stand.board();
            assert_eq!(whole.get("unreadLists"), None, "negative, {when}: every file reads");
            let text = Stand::text(&stand.path(list.file));
            breaks(&stand.path(list.file));
            // Root reads a file of no rights: there it is no break.
            if how == CLOSED && std::fs::read(stand.path(list.file)).is_ok() {
                continue;
            }
            stand.refuses(&list, &when);
            let drawn = stand.board();
            assert_eq!(drawn["unreadLists"][list.part]["known"], json!(true), "{when}");
            for part in ["cloudAccounts", "pools"] {
                assert_eq!(drawn[part], whole[part], "{when}: {part} as the file said last");
            }
            assert_eq!(drawn["proxies"][0]["label"], json!("Worker"), "{when}: the client is on the board");
            stand.start_again();
            stand.refuses(&list, &format!("{when}, after a start"));
            assert_eq!(
                stand.board()["unreadLists"][list.part]["known"],
                json!(false),
                "{when}: no document of it is known after a start"
            );
            Stand::rights(&stand.path(list.file), 0o600);
            std::fs::write(stand.path(list.file), text).unwrap();
            let (path, body) = &list.edits[0];
            let (status, said) = stand.call("POST", path, body);
            assert_eq!(status, 200, "{when}, repaired with no start: {said}");
            assert_eq!(stand.board().get("unreadLists"), None, "{when}, repaired");
        }
    }
}

#[test]
fn an_account_whose_keys_nobody_read_is_not_said_to_have_none() {
    let mut stand = Stand::new("unread-list-keys");
    let account = |stand: &Stand| {
        let shown = stand.board()["cloudAccounts"][0].clone();
        (shown["hasCredential"].clone(), shown["credentialUnread"].clone())
    };
    assert_eq!(account(&stand), (json!(true), Value::Null), "the file reads");
    std::fs::write(stand.path("provider-secrets.json"), "{").unwrap();
    assert_eq!(account(&stand), (json!(true), Value::Null), "broken on the run: the keys read last are in force");
    stand.start_again();
    assert_eq!(account(&stand), (json!(false), json!(true)), "nobody knows whether it has a key");
    for asked in ["models", "api-costs", "openrouter-limits", "deepseek-balance"] {
        let (status, said) = stand.call("GET", &format!("/api/cloud-accounts/{asked}?id=key"), &json!({}));
        assert_eq!(
            (status, &said["params"]["file"]),
            (409, &json!("provider-secrets.json")),
            "{asked}: asked without its key, the provider would call the key bad: {said}"
        );
    }
    std::fs::write(stand.path("provider-secrets.json"), "{}").unwrap();
    assert_eq!(account(&stand), (json!(false), Value::Null), "negative: the file reads, and the account has no key");
}

#[test]
fn a_question_that_a_list_nobody_read_would_answer_is_refused_with_the_name_of_its_file() {
    let (clients, pools, keys) = ("agent-proxies.json", "cloud-providers.json", "provider-secrets.json");
    let named = || json!({"name": "Named"});
    let of = |id: &str| json!({"id": id});
    let level = json!({"poolId": "std", "stepId": "r1", "windowSeconds": 18_000, "pct": 90, "level": "stop"});
    let asked = [
        // "Unknown account", "unknown pool", "a client may not be closed to it": each would be said of an entry that is in the file.
        (pools, "POST", "/api/cloud-accounts/key", json!({"id": "key", "apiKey": "another"})),
        (pools, "POST", "/api/cloud-accounts/oauth/device-start", of("plan")),
        (pools, "POST", "/api/cloud-accounts/cabinet-pair", of("cabinet")),
        (pools, "POST", "/api/consumers/deny", json!({"routeId": "client-1", "deny": ["pool:std"]})),
        (pools, "POST", "/api/pools/level", level),
        (pools, "POST", "/api/consumers/probe", json!({"routeId": "client-1", "path": "/v1/audio/speech", "model": "Std"})),
        (pools, "GET", "/api/cloud-accounts/models?id=key", json!({})),
        (pools, "GET", "/api/cloud-accounts/catalogue?id=key", json!({})),
        (pools, "GET", "/api/cloud-accounts/subscription-usage?id=plan", json!({})),
        (pools, "GET", "/api/cloud-accounts/subscription-resets?id=plan", json!({})),
        (pools, "GET", "/api/pools/refs?id=std", json!({})),
        (clients, "GET", "/api/pools/refs?id=std", json!({})),
        // A pool's name is judged by the machines' models, which are in the clients' file, and by the accounts signed in.
        (clients, "POST", "/api/pools/create", named()),
        (keys, "POST", "/api/pools/create", named()),
        // The provider is not asked: what it gives there is nowhere to keep.
        (keys, "POST", "/api/cloud-accounts/oauth/device-start", of("plan")),
        (keys, "POST", "/api/cloud-accounts/cabinet-session", json!({"id": "cabinet", "cookie": "a=b"})),
        (keys, "GET", "/api/cloud-accounts/cabinet-credits?id=cabinet", json!({})),
        (keys, "GET", "/api/cloud-accounts/subscription-usage?id=plan", json!({})),
        // "Unknown token" is what the browser's bridge forgets its token by.
        (keys, "POST", "/api/cabinet-bridge/session", json!({"bridgeToken": "paired", "cookie": "a=b"})),
    ];
    let mut answered = Vec::new();
    for (file, method, path, body) in asked {
        let mut stand = Stand::new("unread-list-judged");
        let whole = Stand::text(&stand.path(file));
        std::fs::write(stand.path(file), "{\"routes\": [").unwrap();
        stand.start_again();
        let before = stand.bytes();
        let (status, said) = stand.call(method, path, &body);
        if (status, &said["key"], &said["params"]["file"]) != (409, &json!(Unread::KEY), &json!(file)) || stand.bytes() != before
        {
            answered.push(format!("{path} by {file}: {status} {said}"));
        }
        std::fs::write(stand.path(file), whole).unwrap();
        let (_, said) = stand.call(method, path, &body);
        assert_ne!(said["key"], json!(Unread::KEY), "negative, {path}, {file}: it reads, and the question is answered: {said}");
    }
    assert!(answered.is_empty(), "answered by a guess, or written over:\n{}", answered.join("\n"));
}

#[test]
fn a_loaded_settings_file_is_the_way_out_and_keeps_the_broken_file_beside() {
    let whole = json!({
        "agent-proxies": {"kind": "json", "content": {"routes": [{"id": "client-9", "kind": "consumer", "label": "Loaded", "apiKey": "k"}]}},
        "cloud-providers": {"kind": "json", "content": {"accounts": [], "pools": []}},
        "provider-secrets": {"kind": "json", "content": {"key": {"apiKey": "loaded", "savedAt": 2}}},
    });
    for list in List::all() {
        let stand = Stand::new("unread-list-load");
        std::fs::write(stand.path(list.file), "{\"routes\": [").unwrap();
        let name = list.file.trim_end_matches(".json");
        let mut others = whole.clone();
        others.as_object_mut().unwrap().remove(name);
        for dry in [true, false] {
            let said = stand.load(&others, dry);
            let left: Vec<_> =
                said["stillUnread"].as_array().unwrap().iter().map(|one| (&one["part"], &one["params"]["file"])).collect();
            assert_eq!(
                left,
                [(&json!(name), &json!(list.file))],
                "{}, dry {dry}: the file has no such part, and the refusals stay: {said}",
                list.file
            );
        }
        assert_eq!(Stand::text(&stand.path(list.file)), "{\"routes\": [", "{}: not brought, not touched", list.file);
        let said = stand.load(&json!({name: whole[name]}), false);
        assert_eq!((&said["ok"], said.get("stillUnread")), (&json!(true), None), "{}: {said}", list.file);
        let beside = stand.beside();
        assert!(beside.iter().any(|one| one.contains("unreadable")), "{}: {beside:?}", list.file);
        assert_eq!(stand.board().get("unreadLists"), None, "{}: it reads", list.file);
    }
}

/// One of the broken files cannot be kept beside itself: its folder takes no new file.
#[test]
fn a_load_that_cannot_keep_one_of_the_files_changes_none_of_them() {
    let stand = Stand::new("unread-list-unkept");
    let keys = stand.path("provider-secrets.json");
    std::fs::write(&keys, "{\"key\": ").unwrap();
    let before = stand.bytes();
    let folder = keys.parent().unwrap();
    Stand::rights(folder, 0o500);
    // Root writes in a sealed folder: there the load goes through, as the test above says.
    let sealed = std::fs::File::create(folder.join("probe")).is_err();
    let part = |content: Value| json!({"kind": "json", "content": content});
    let files = json!({"agent-proxies": part(json!({"routes": []})), "cloud-providers": part(json!({"accounts": [], "pools": []})),
                       "provider-secrets": part(json!({"key": {"apiKey": "loaded"}}))});
    let bundle = json!({"kind": "lama-caravan-settings", "format": 1, "files": files});
    let (_, said) = stand.call("POST", "/api/settings/import", &json!({"bundle": bundle}));
    Stand::rights(folder, 0o700);
    if sealed {
        assert_eq!(said["ok"], json!(false), "{said}");
        assert!(stand.bytes() == before, "the clients and the pools come before the keys, and are not written either");
    }
}

#[test]
fn a_load_of_what_a_broken_file_said_last_is_said_to_replace_it() {
    for (file, name) in [("agent-proxies.json", "agent-proxies"), ("cloud-providers.json", "cloud-providers")] {
        let stand = Stand::new("unread-list-same");
        let (status, given) = stand.call("GET", "/api/settings/export?secrets=1", &json!({}));
        assert_eq!(status, 200, "{given}");
        let does = || {
            let looked = stand.load(&given["bundle"]["files"], true);
            let of = looked["changes"].as_array().unwrap().iter().find(|row| row["name"] == name).unwrap();
            of["action"].clone()
        };
        assert_eq!(does(), json!("same"), "negative, {file}: it reads, and holds what the load brings");
        std::fs::write(stand.path(file), "{").unwrap();
        assert_eq!(does(), json!("replace"), "{file}: what it said last is not what it holds");
    }
}

#[test]
fn the_settings_are_not_given_away_while_one_of_the_lists_does_not_read() {
    for list in List::all() {
        let stand = Stand::new("unread-list-export");
        assert_eq!(stand.call("GET", "/api/settings/export?secrets=1", &json!({})).0, 200, "negative: every file reads");
        std::fs::write(stand.path(list.file), "").unwrap();
        let (status, said) = stand.call("GET", "/api/settings/export?secrets=1", &json!({}));
        assert_eq!(
            (status, &said["params"]["file"]),
            (409, &json!(list.file)),
            "a bundle without it would say that there is nothing: {said}"
        );
    }
}
