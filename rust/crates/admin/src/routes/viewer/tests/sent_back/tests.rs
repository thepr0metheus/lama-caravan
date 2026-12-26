//! What a viewer or an agent reads in the place of a key does not come back as a value: such a save is refused whole, and what is kept stays (#772).

use super::Door;
use super::planted::Planted;
use crate::config::shown::ShownLine;
use crate::config::shown::sent_back::SentBack;
use crate::config::shown::viewer::ViewerSight;
use crate::domain::param_groups::ParamGroups;
use crate::store::base::Document;
use crate::store::topology::Topology;
use serde_json::{Value, json};

/// A controller whose settings hold keys, an administrator signed in to it, and an agent that may write its engine IDs.
struct Senders {
    planted: Planted,
    admin: String,
    agent: String,
}

impl Senders {
    /// What stands in the place of a key: for a viewer, in a line shown, and behind the word a page says there.
    const MARKS: [&str; 3] = [ViewerSight::MARK, ShownLine::MASK, SentBack::SIGN];
    const AGENT: &str = "/api/agent/engine-ids/put";

    fn new(name: &str) -> Self {
        let planted = Planted::new(name);
        let mut senders = Self { admin: planted.door.sign_in("admin"), agent: String::new(), planted };
        let agents = |senders: &Self, asked: Value| {
            let (status, said) = senders.saves("/api/auth/agents", &asked.to_string());
            assert_eq!(status, 200, "{asked}: {said}");
            said
        };
        let id = agents(&senders, json!({"action": "create", "name": "Writer"}))["account"]["id"].clone();
        let grants = json!([{"action": "engine_ids.write", "target": {}}]);
        agents(&senders, json!({"action": "set-grants", "id": id, "revision": 1, "grants": grants}));
        let issued = agents(&senders, json!({"action": "issue", "id": id, "revision": 2, "expiresAt": Door::NOW + 9_000}));
        senders.agent = issued["token"].as_str().unwrap().to_string();
        senders
    }

    /// The status and the words of the answer to a save at `path`: the agent's at its own address, the administrator's at any other.
    fn saves(&self, path: &str, body: &str) -> (u16, Value) {
        let (more, cookie) = match path {
            Self::AGENT => (format!("Authorization: Bearer {}\r\n", self.agent), ""),
            _ => (String::new(), self.admin.as_str()),
        };
        let (head, body) = self.planted.door.ask_saying(&more, cookie, "POST", path, body);
        (Door::status(&head), serde_json::from_str(&body).unwrap())
    }

    /// Every kind of a save that writes a key: its address, what is sent, with `{key}` in the place of the key, and the field that holds it.
    fn kinds() -> [(&'static str, Value, &'static str); 7] {
        let build = |cell: &str, rest: Value| {
            let mut sent = json!({"hostId": "box", "cellId": cell, "cacheModels": false});
            for (name, said) in rest.as_object().unwrap() {
                sent[name] = said.clone();
            }
            sent
        };
        let own = |command: &str, env: &str| {
            build(
                Planted::OWN,
                json!({"config": {"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": command, "ENV": env, "HEALTH_PATH": "/health"}}),
            )
        };
        let valued = build(
            Planted::LINED,
            json!({"engineId": "E1", "values": {"u-ctx": "4096", "u-key": "{key}"},
                   "config": {"RUNNER": "sierra", "MODEL_FILE": "maker/b.gguf", "ENV": "CUDA_VISIBLE_DEVICES=0"}}),
        );
        let set = json!({"id": "night", "name": "night", "source": "owner", "values": {"u-ctx": 4096, "u-key": "{key}"}});
        let alias = json!({"id": "u-word", "name": "Alias u-word", "comment": "What it is for.", "group": ParamGroups::SEED[0], "template": {"type": "text"},
                           "commands": {"E1": {"words": ["--hf-token", "{key}", "--label", "{v}"]}}});
        let line = "{home}/bin/serve --port {port} --hf-token {key} --model {model} {commands}";
        let id = json!({"number": "E1", "engine": "sierra", "name": null, "version": {"kind": "exact", "value": "0.8.0"},
                        "launch": {"command": line, "health": "/health"}});
        let config = "/api/topology/server-cell/save-config";
        [
            (config, own("HF_TOKEN={key} serve --port 1", "DEVICE=cuda"), "config.COMMAND"),
            (config, own("serve --port 1", "HF_TOKEN={key}\nDEVICE=cuda"), "config.ENV"),
            (config, valued, "values.u-key"),
            ("/api/launch-sets/put", set, "values.u-key"),
            ("/api/aliases/put", alias, "commands.E1.words"),
            ("/api/engine-ids/put", id.clone(), "launch.command"),
            (Self::AGENT, id, "launch.command"),
        ]
    }

    fn kept(&self) -> Document {
        self.planted.door.app.admin.read(Clone::clone)
    }
}

#[test]
fn a_mark_is_no_value_of_a_save_and_what_is_kept_stays() {
    let senders = Senders::new("sent-back-saves");
    for (place, (path, sent, field)) in Senders::kinds().into_iter().enumerate() {
        let sent = |key: &str| sent.to_string().replace("{key}", key);
        for mark in Senders::MARKS {
            let kept = senders.kept();
            // Alone, and as somebody left it who typed beside it.
            for said in [mark.to_string(), format!("{mark}9")] {
                let (status, refusal) = senders.saves(path, &sent(&said));
                assert_eq!(status, 400, "{path}, {field}: {refusal}");
                assert_eq!(
                    (&refusal["key"], &refusal["params"]),
                    (&json!("hiddenSentBack"), &json!({"field": field})),
                    "{path}: {refusal}"
                );
                assert!(
                    refusal["error"].as_str().unwrap().starts_with(field),
                    "{path}: the words without a page name the field too: {refusal}"
                );
            }
            assert!(senders.kept() == kept, "{path}, {field}: nothing of the settings changed");
        }
        let typed = format!("zq7-typed-{place}");
        let (status, said) = senders.saves(path, &sent(&typed));
        assert_eq!(status, 200, "negative: the same save with a key in that place is taken, {path}, {field}: {said}");
        assert!(Value::Object(senders.kept()).to_string().contains(&typed), "{path}, {field}: and the key is kept");
    }
}

/// What a machine reports it reads of its own processes, and nobody but its owner knows an account's password: neither is what somebody read here before.
#[test]
fn a_machine_s_report_and_a_password_may_hold_any_words() {
    let senders = Senders::new("sent-back-others");
    let door = &senders.planted.door;
    let token = door.app.auth.fleet_token_ensure().unwrap();
    for (place, mark) in Senders::MARKS.into_iter().enumerate() {
        let line = format!("loading with --label {mark}");
        door.hears(
            &token,
            &[json!({"id": Planted::OWN, "running": true, "port": 22_004, "pid": 41, "phase": "starting", "startingTail": line})],
        );
        let heard = door.app.admin.saving(|doc| Topology::of(doc).hosts()["box"]["llamaNodes"][0]["startingTail"].clone());
        assert_eq!(heard, json!(line), "the report is taken whole");
        let (name, password) = (format!("person-{place}"), format!("{mark} of eight letters"));
        let (status, said) =
            senders.saves("/api/auth/users", &json!({"username": name, "password": password, "role": "viewer"}).to_string());
        assert_eq!(status, 200, "{said}");
        let (head, said) = door.ask("", "POST", "/api/auth/login", &json!({"username": name, "password": password}).to_string());
        assert_eq!(Door::status(&head), 200, "{said}");
    }
}

/// The settings file is the caravan's own: what a release of before let into the settings goes out in it and comes back, the keys beside it too.
#[test]
fn a_settings_file_with_marks_in_it_goes_out_and_comes_back() {
    let senders = Senders::new("sent-back-file");
    let door = &senders.planted.door;
    door.app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let slot = &mut topology.slots()[Planted::OWN];
        slot["commandHistory"] = json!(
            Senders::MARKS.map(|mark| json!({"command": format!("run --api-key {mark}"), "env": "A=zq7-history-env", "ts": 100}))
        );
        slot["config"]["ENV"] = json!(format!("HF_TOKEN={}\nDEVICE=cuda", ShownLine::MASK));
    });
    let slots = |senders: &Senders| senders.planted.door.app.admin.saving(|doc| Topology::of(doc).slots().clone());
    let kept = slots(&senders);
    let (status, told) = door.get(&senders.admin, "/api/settings/export?secrets=1");
    assert_eq!(status, 200);
    let gone = slots(&senders);
    door.app.admin.saving(|doc| Topology::of(doc).slots().clear());
    assert!(slots(&senders) != gone, "the condition: the builds are gone before the file is loaded");
    let (status, done) = senders.saves("/api/settings/import", &json!({"bundle": told["bundle"]}).to_string());
    assert_eq!((status, &done["ok"]), (200, &json!(true)), "{done}");
    assert_eq!(slots(&senders), kept);
}
