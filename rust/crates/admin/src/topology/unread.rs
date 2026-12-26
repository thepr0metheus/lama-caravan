//! The files of the board's lists that do not read, as the board says it: a list nobody read drawn as an empty one says that there is nothing.

use crate::app::App;
use files::Look;
use rules::Coerce;
use serde_json::{Map, Value, json};

/// The files of the clients, the pools and the keys that do not read now (issue #769).
pub struct UnreadLists;

impl UnreadLists {
    /// The part of the board's answer.
    pub const PART: &'static str = "unreadLists";

    fn looks(app: &App) -> [(&'static str, Look); 3] {
        [("clients", app.proxies.look()), ("pools", app.cloud_file.look()), ("keys", app.secrets_file.look())]
    }

    /// Whether each of them has read at least once. What a client sees is worked out of the three together: out of two of them it is another list.
    pub fn all_known(app: &App) -> bool {
        Self::looks(app).iter().all(|(_, look)| look.unknown().is_none())
    }

    /// By the list's name: the refusal a change of it meets, and `known`, whether what the board draws is what the file said last. None while all of them
    /// read.
    pub fn of(app: &App) -> Option<Value> {
        let mut lists = Map::new();
        for (name, look) in Self::looks(app) {
            if let Some(unread) = &look.unread {
                let mut said = unread.refusal().answer();
                Coerce::put(&mut said, "known", json!(look.unknown().is_none()));
                lists.insert(name.to_string(), said);
            }
        }
        (!lists.is_empty()).then_some(Value::Object(lists))
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::pools::PoolDesk;
    use crate::fleet::machine_models::MachineOutputs;
    use crate::fleet::reports::FleetReads;
    use crate::proxies::config::ProxiesConfig;
    use crate::tests::{TestApp, TestFolder, put_down};
    use crate::topology::watch::BoardWatch;
    use crate::topology::{RouterOutputs, TopologyState};
    use files::Unread;
    use rules::AppError;
    use std::path::PathBuf;
    use std::sync::Arc;

    /// The three files by the names of their lists.
    fn paths(app: &App) -> [(&'static str, PathBuf); 3] {
        let paths = &app.paths;
        [
            ("clients", &paths.agent_proxy_config_file),
            ("pools", &paths.cloud_providers_file),
            ("keys", &paths.provider_secrets_file),
        ]
        .map(|(name, path)| (name, path.clone()))
    }

    /// A caravan whose three files hold a record each.
    fn holding(folder: &TestFolder) -> Arc<App> {
        let app = TestApp::over(&folder.path, &[]);
        let client = json!({"id": "client-hotel", "label": "hotel", "kind": "consumer", "apiKey": "lcv1_hotel"});
        let account =
            json!({"id": "key", "type": "custom", "name": "Key", "baseUrl": "http://127.0.0.1:9/v1", "authMode": "apiKey"});
        let texts = [
            json!({"routes": [client], "routers": [{"id": "router:default"}], "entry": {"port": 23_456}}),
            json!({"accounts": [account], "pools": [{"id": "std", "name": "Std", "steps": []}]}),
            json!({"key": {"apiKey": "not-for-a-page"}}),
        ];
        for ((_, path), text) in paths(&app).iter().zip(&texts) {
            put_down(path, text);
        }
        // What a caravan writes of its own accord at its start is written.
        RouterOutputs::follow(&app);
        app
    }

    /// One change of the list `name`, as a person makes it.
    fn change(app: &App, name: &str) -> Result<(), AppError> {
        match name {
            "clients" => ProxiesConfig::of(app).set_policy(&json!({"maxSlots": 3})).map(drop),
            "pools" => PoolDesk::of(app).create(Some(&json!("New")), None, None, None, None).map(drop),
            _ => app.vault.put_api_key("new", "made-up").map_err(AppError::from),
        }
    }

    /// Of each of the three files: the record it was given first, and whether the change is in it.
    fn records(app: &App) -> [(bool, bool); 3] {
        let read = |path: PathBuf| {
            std::fs::read(path).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok()).unwrap_or_default()
        };
        let [clients, pools, keys] = paths(app).map(|(_, path)| read(path));
        let named = |name: &str| Coerce::list(pools.get("pools")).iter().any(|pool| pool["name"] == name);
        [
            (clients["routes"][0]["apiKey"] == "lcv1_hotel", clients["policy"]["maxSlots"] == 3),
            (pools["accounts"][0]["id"] == "key" && named("Std"), named("New")),
            (keys["key"]["apiKey"] == "not-for-a-page", keys["new"]["apiKey"] == "made-up"),
        ]
    }

    /// The second reader's experiment on !1279: a file renamed under a running caravan was taken for one that never was. One change wrote a file of that
    /// change alone, and of the clients' file a look at the board did, so the entry let nobody in.
    #[test]
    fn a_file_that_is_gone_is_written_by_nobody_and_nothing_of_it_is_lost_once_it_is_back() {
        for (at, whole) in [(0, false), (1, false), (2, false), (0, true), (1, true), (2, true)] {
            let folder = TestFolder::new(&format!("unread-gone-{at}-{whole}"));
            let app = holding(&folder);
            let (name, path) = paths(&app)[at].clone();
            let case = format!("{name}, {}", if whole { "with its folder" } else { "alone" });
            let gone = if whole { path.parent().unwrap().to_path_buf() } else { path };
            // The lists the board draws, and what it says of their files.
            let board = || {
                let board = TopologyState::of(&app).state(true).unwrap();
                let lists = ["proxies", "pools", "cloudAccounts", "routers", "entryModels"].map(|part| board[part].clone());
                (lists, board[UnreadLists::PART][name].clone())
            };
            let (drawn, nothing) = board();
            assert_eq!(nothing, Value::Null, "{case}");
            let aside = folder.path.join("aside");
            std::fs::rename(&gone, &aside).unwrap();
            // A board is open, and nothing is asked of it but looks.
            let (still, said) = board();
            BoardWatch::pass(&app);
            RouterOutputs::make_good(&app);
            assert_eq!(still, drawn, "{case}: what the file said last is drawn");
            assert_eq!((&said["key"], &said["known"]), (&json!(Unread::GONE), &json!(true)), "{case}: {said}");
            assert!(!gone.exists(), "{case}: a look at the board writes nothing");
            let refused = change(&app, name).unwrap_err();
            assert_eq!((refused.status, refused.said.unwrap().key), (409, Unread::GONE), "{case}");
            assert!(!gone.exists(), "{case}: and nor does the change");
            std::fs::rename(&aside, &gone).unwrap();
            assert_eq!(board(), (drawn, Value::Null), "{case}: back, it is read with no start");
            change(&app, name).unwrap();
            let left = records(&app);
            assert_eq!(left.map(|(before, _)| before), [true; 3], "{case}: the records of before are there");
            assert!(left[at].1, "{case}: and so is the change");
        }
    }

    /// The first start, as ever; and a file the caravan wrote itself is one it has read.
    #[test]
    fn a_file_that_was_not_there_at_the_start_is_begun_and_one_that_was_begun_is_missed() {
        for at in 0..3 {
            let folder = TestFolder::new(&format!("unread-first-{at}"));
            let app = holding(&folder);
            let (name, path) = paths(&app)[at].clone();
            app.admin.save().unwrap();
            std::fs::remove_file(&path).unwrap();
            let app = TestApp::over(&folder.path, &[]);
            assert_eq!(UnreadLists::of(&app), None, "{name}: no file since the start is a first start");
            change(&app, name).unwrap();
            assert_eq!(records(&app)[at], (false, true), "{name}: the file begins with the change");
            std::fs::remove_file(&path).unwrap();
            assert_eq!(change(&app, name).unwrap_err().said.unwrap().key, Unread::GONE, "{name}");
            assert!(!path.exists(), "{name}: written by the caravan itself, and gone, it is not begun again");
        }
    }

    #[test]
    fn the_board_says_which_lists_do_not_read_and_whether_it_draws_the_last_ones() {
        let folder = TestFolder::new("unread-lists-on-the-board");
        let app = TestApp::over(&folder.path, &[]);
        for path in [&app.paths.agent_proxy_config_file, &app.paths.provider_secrets_file] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        }
        let said = || TopologyState::of(&app).state(false).unwrap()[UnreadLists::PART].clone();
        assert_eq!(said(), Value::Null, "negative: with every file read, or not there, the answer has no such part");
        std::fs::write(&app.paths.agent_proxy_config_file, r#"{"routes": [{"id": "c1"},]}"#).unwrap();
        std::fs::write(&app.paths.provider_secrets_file, r#"{"openai": {"apiKey": "not-for-a-page"},}"#).unwrap();
        let lists = said();
        assert_eq!(lists.as_object().unwrap().keys().collect::<Vec<_>>(), ["clients", "keys"], "{lists}");
        for (name, file) in [("clients", "agent-proxies.json"), ("keys", "provider-secrets.json")] {
            assert_eq!(
                (&lists[name]["key"], &lists[name]["params"]["file"]),
                (&json!("settingsUnread"), &json!(file)),
                "{lists}"
            );
            let why = lists[name]["params"]["why"].as_str().unwrap();
            assert!(why.contains(" at line 1 column "), "the place in the file, for whoever repairs it: {lists}");
            assert_eq!(lists[name]["known"], json!(false), "{name}: the file has not read once");
        }
        assert!(!lists.to_string().contains("not-for-a-page"), "no word of a file is said: {lists}");
        std::fs::write(&app.paths.agent_proxy_config_file, r#"{"routes": []}"#).unwrap();
        std::fs::remove_file(&app.paths.provider_secrets_file).unwrap();
        let gone = said()["keys"].clone();
        assert_eq!(
            (&gone["key"], &gone["known"]),
            (&json!("settingsGone"), &json!(false)),
            "taken away, it is no list with nothing in it"
        );
        std::fs::write(&app.paths.provider_secrets_file, "{}").unwrap();
        assert_eq!(said(), Value::Null, "repaired, they are lists again with no start");
        std::fs::write(&app.paths.agent_proxy_config_file, r#"{"routes": ["#).unwrap();
        assert_eq!(said()["clients"]["known"], json!(true), "broken on the run: the last list is drawn");
    }

    #[test]
    fn what_a_client_sees_is_not_known_while_one_of_the_files_it_is_worked_out_of_is_not() {
        let client = json!({"id": "c1", "kind": "consumer", "label": "One", "apiKey": "a-client-s-key"});
        let row = json!({"id": "s1", "kind": "account", "accountId": "key", "model": "m1", "enabled": true});
        let account =
            json!({"id": "key", "type": "custom", "name": "Key", "baseUrl": "http://127.0.0.1:9/v1", "authMode": "apiKey"});
        let said = [
            ("clients", json!({"routes": [client], "entry": {"port": 23_456}})),
            ("pools", json!({"accounts": [account], "pools": [{"id": "std", "name": "Std", "steps": [row]}]})),
            ("keys", json!({"key": {"apiKey": "not-for-a-page"}})),
        ];
        for broken in ["clients", "pools", "keys"] {
            let folder = TestFolder::new(&format!("unread-sees-{broken}"));
            let app = TestApp::over(&folder.path, &[]);
            let files = [&app.paths.agent_proxy_config_file, &app.paths.cloud_providers_file, &app.paths.provider_secrets_file];
            for (path, (name, holds)) in files.iter().zip(&said) {
                put_down(path, holds);
                if *name == broken {
                    std::fs::write(path, "{").unwrap();
                }
            }
            // Whether each part of the board that is worked out of the three is known, a client's own list the last.
            let known = || {
                let board = TopologyState::of(&app).state(false).unwrap();
                let parts = ["entryModels", "denyChoices", "liveCatalog", "reader"].map(|part| !board[part].is_null());
                let clients = board["proxies"].as_array().unwrap().iter().filter(|row| row["kind"] == json!("consumer"));
                (parts, clients.map(|client| client["models"].is_array()).collect::<Vec<_>>())
            };
            let one = |known: bool| if broken == "clients" { Vec::new() } else { vec![known] };
            assert_eq!(known(), ([false; 4], one(false)), "{broken}: a list worked out of the other two is another list");
            let at = said.iter().position(|(name, _)| *name == broken).unwrap();
            put_down(files[at], &said[at].1);
            assert_eq!(known(), ([true; 4], vec![true]), "{broken}: repaired, all of it is known with no start");
            std::fs::write(files[at], "{").unwrap();
            assert_eq!(known(), ([true; 4], vec![true]), "{broken}: broken on the run, the last list is in force");
        }
    }
    #[test]
    fn what_the_machines_run_is_on_the_board_whichever_of_the_files_does_not_read() {
        let model = MachineOutputs::output_id("hotel", "m1");
        let output = json!({"id": model, "target": "machine:m1", "upstreamType": "machine", "upstreamModel": "m1", "upstreamHost": "10.0.0.5", "upstreamPort": 18_091});
        let pool = json!({"id": "cb:std", "target": "pool:std", "upstreamType": "cloud", "providerId": "std"});
        let clients =
            json!({"routes": [], "routers": [{"id": "router:default", "outputs": [output, pool]}], "entry": {"port": 23_456}});
        let pools = json!({"accounts": [], "pools": [{"id": "std", "name": "Std", "steps": []}]});
        let report = json!({
            "host": {"id": "hotel", "name": "hotel", "ip": "10.0.0.5"}, "agentUrl": "http://10.0.0.5:18091",
            "entryModels": [{"id": "m1", "caravan": {"state": "running", "slots": 1, "busy": 0, "copies": []}}],
        });
        for (broken, drawn) in [
            (&["clients"][..], &[model.as_str(), "cb:std"][..]),
            (&["pools"], &[&model, "cb:std"]),
            (&["clients", "pools"], &[&model]),
        ] {
            let folder = TestFolder::new(&format!("unread-machines-{}", broken.join("-")));
            let app = TestApp::over(&folder.path, &[]);
            for (name, path, holds) in
                [("clients", &app.paths.agent_proxy_config_file, &clients), ("pools", &app.paths.cloud_providers_file, &pools)]
            {
                put_down(path, holds);
                if broken.contains(&name) {
                    std::fs::write(path, "{").unwrap();
                }
            }
            FleetReads::of(&app).record(&report, false).unwrap();
            let board = TopologyState::of(&app).state(false).unwrap();
            let outputs: Vec<&str> =
                board["routers"][0]["outputs"].as_array().unwrap().iter().filter_map(|output| output["id"].as_str()).collect();
            assert_eq!(outputs, drawn, "{broken:?}: the machine's scout says what it runs, not the files");
        }
    }
}
