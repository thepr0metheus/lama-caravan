//! A controller with a made-up secret in every place that may hold a real one (#772).

use super::Door;
use crate::cloud::catalog::ModelCatalog;
use crate::cloud::data::CloudData;
use crate::domain::param_groups::ParamGroups;
use crate::domain::runner::LINKED_SERVE;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::machine_runs::MachineRuns;
use crate::fleet::on_demand::OnDemandGroups;
use crate::monitoring::sampler::MonitorSampler;
use crate::store::base::Document;
use crate::store::topology::Topology;
use crate::tests::put_down;
use crate::web::access::RouteAccess;
use rules::{Coerce, OnDemandMark};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Made-up secrets, one for every place a real one may lie in, and every `GET` of the program's own table asked for them (#772). A new address is
/// asked too, without a word here: the table names it, and `openapi.json` the parameters it takes.
pub(super) struct Planted {
    pub(super) door: Door,
    /// The parameters of each address, as the program describes them.
    asked_with: BTreeMap<String, Vec<String>>,
    /// The secrets the program made itself: they carry no mark.
    made: Vec<String>,
}

impl Planted {
    /// Every secret of the test's own begins so.
    pub(super) const MARK: &str = "zq7-";
    /// A build on its fields, parked.
    pub(super) const FIELDS: &str = "c0a1b2c01";
    /// A build of its own command, running.
    pub(super) const OWN: &str = "c0a1b2c02";
    /// A build on the values of aliases and an engine ID with a line of its own, whose start failed.
    pub(super) const LINED: &str = "c0a1b2c03";
    /// The on-demand group of the build whose start failed.
    const GROUP: &str = "odg-1";
    /// A build its machine brings back after a fall.
    const AGAIN: &str = "c0a1b2c04";
    /// A cell of the machine that no record knows, starting.
    const STRANGER: &str = "c0a1b2c05";
    /// A cloud account whose address does not read: the slash in its password ends the host. It is the one the reports of an account are asked by, and
    /// none of them goes anywhere.
    const ODD_ACCOUNT: &str = "odd-address";

    pub(super) fn new(name: &str) -> Self {
        let door = Door::new(name);
        let now = door.app.now_whole();
        door.app.admin.saving(|doc| {
            doc.insert("hfToken".to_string(), json!("zq7-hub-token"));
            Self::dictionary(doc);
            doc.insert("engineMoves".to_string(), json!({"sierra": {"last": Self::moved(now)}}));
            Self::words_of_a_person(doc);
            let mut topology = Topology::of(doc);
            topology.hosts().insert("box".to_string(), Self::machine(now));
            for (cell, slot) in Self::builds() {
                topology.put_slot(cell, slot);
            }
        });
        Self::files(&door, now);
        Self::nominations(&door, now);
        Self::group(&door, now);
        // A run of the cell no record knows: its machine names the first letters of its line, and what follows a slash there is no model's name.
        let ran = json!({"id": Self::STRANGER, "running": true, "pid": 41, "startedAt": now - 60, "modelPath": "run --pw a/zq7-run-of-a-stranger"});
        MachineRuns::of(&door.app, now).follow("box", &json!({"llamaNodes": [ran]})).unwrap();
        MonitorSampler::of(&door.app).collect();
        let agent = door.app.agent_access.create("admin", "Scribe", now).unwrap()["account"]["id"].as_str().unwrap().to_string();
        let issued = door.app.agent_access.issue("admin", &agent, 1, now + 9_000, now).unwrap();
        let made = vec![door.app.auth.fleet_token_ensure().unwrap(), issued["token"].as_str().unwrap().to_string()];
        let described: Value = serde_json::from_str(&door.ask("", "GET", "/openapi.json", "").1).unwrap();
        let named = |said: &Value| {
            let rows = said["get"]["parameters"].as_array().into_iter().flatten();
            rows.filter_map(|row| row["name"].as_str().map(str::to_string)).collect()
        };
        let asked_with = described["paths"].as_object().unwrap().iter().map(|(path, said)| (path.clone(), named(said))).collect();
        Self { door, asked_with, made }
    }

    fn nominations(door: &Door, now: i64) {
        crate::nominations::Book::edit(&door.app.nominations, |book| {
            let by = json!({"user":"admin"});
            book["nominations"]["code"]["meaning"] = json!("Find sk-zq7-purpose in the sample.");
            book["nominations"]["n0"] = json!({"id":"n0","order":12,"name":"Sewing with sk-zq7-category","emoji":"🪡"});
            book["tasks"]["t1-1"] = json!({"id":"t1-1","nomination":"code","by":by,"at":now,
                "title":"Check sk-zq7-title","text":"Read sk-zq7-question","answer":"Use sk-zq7-reference"});
            book["participants"]["test-run"] = json!({"id":"test-run","name":"Blue sk-zq7-nickname",
                "cell":Self::FIELDS,"file":"sk-zq7-folder/default/weight.gguf","engine":"river","passes":0,"thinking":null});
            book["results"]["test-run"] = json!({"t1-1":{"mark":"yes","seconds":1,"version":"old","testedAt":"2026-01-02"}});
            Self::judged(book, now);
            book["changes"] = json!([{"id":1,"by":by,"at":now,"categories":["code"],"action":"tasks","ids":["t1-1"]}]);
            book["revision"] = json!(1);
            Ok(Value::Null)
        })
        .unwrap();
        door.app.answers.plant("sk-zq7-kept-answer", &format!("t1-1@{now}"));
        Self::judging(door, now);
    }

    /// A category that judges check: one answer they scored, the judge's name and model with it, and one that waits.
    fn judged(book: &mut Value, now: i64) {
        book["nominations"]["logic"]["check"] = json!("judges");
        for (id, spoiled) in [("t1-2", "zq7-spoiled-one"), ("t1-3", "zq7-spoiled-two")] {
            book["tasks"][id] = json!({"id":id,"nomination":"logic","by":{"user":"admin"},"at":now,"text":"Tell why.",
                "rule":"10 for whoever names sk-zq7-rule","spoiled":[spoiled]});
        }
        let said = json!({"agent":"Umber sk-zq7-judge","model":"river sk-zq7-judge-model","score":8,"round":1});
        book["results"]["test-run"]["t1-2"] =
            json!({"mark":"pending","seconds":2,"version":"old","testedAt":"2026-01-02","said":[said]});
        book["results"]["test-run"]["t1-3"] = json!({"mark":"pending","seconds":2,"version":"old","testedAt":"2026-01-02"});
    }

    /// A round over the answer that waits, one judge of it at work. Its file holds nothing but the judge's name and model that is not shut.
    fn judging(door: &Door, now: i64) {
        let lock = crate::nominations::Answers::of(&door.app).name().unwrap();
        let seat = json!({"name":"Umber sk-zq7-seat","named":now,"model":"river sk-zq7-seat-model","order":"zq7-seat-order",
            "key":{"mark":"zq7-seat-mark","pack":"zq7-seat-pack"},"scores":{"1":"zq7-seat-score"}});
        door.app.judging.plant(json!({"id":1,"nomination":"logic","kind":"waiting","word":"zq7-round-word","lock":lock,"at":now,
            "until":now + 9_000,"of":2,"questions":[format!("t1-3@{now}")],"deal":"zq7-round-deal","judges":[seat]}));
    }

    /// What the owner wrote of a model and of an engine, with a key in it: a text keeps its words, so a key there is known by its first letters alone.
    fn words_of_a_person(doc: &mut Document) {
        let note = json!({"id": "vllm", "name": "vLLM", "note": "Asks the hub with sk-zq7-engine-note at night."});
        doc.insert("engineCatalog".to_string(), json!({"groups": {"vllm": note}, "order": []}));
        let mut topology = Topology::of(doc);
        topology.model_notes().insert("maker".to_string(), json!("Its hub takes sk-zq7-model-note alone."));
        topology.model_params().insert("maker".to_string(), json!("--ctx 4096 --api-key sk-zq7-model-params"));
        topology.model_comments().insert("maker".to_string(), json!("Mine, by sk-zq7-model-comment."));
    }

    /// Two engine IDs of an engine the program's code does not describe, an alias whose command writes a key, one that holds a role and writes a key too,
    /// and the sets that give the first a value.
    fn dictionary(doc: &mut Document) {
        let id = |number: &str, version: &str, command: &str| {
            json!({"number": number, "rowId": format!("r-{:0>16}", number.to_lowercase()), "name": null, "engine": "sierra", "place": 1,
                   "version": {"kind": "exact", "value": version}, "launch": {"command": command, "health": "/health"}})
        };
        let mut ids = [
            id("E1", "0.8.0", "{home}/bin/serve --port {port} --hf-token zq7-launch-line --model {model} {commands}"),
            id("E2", "0.10.0", "{home}/bin/serve --port {port} --model {model} {commands}"),
        ];
        ids[0]["launch"]["health"] = json!("/zq7-launch-health/ready");
        let offered = json!({"words": ["--hf-token", "zq7-offered-word", "--ctx", "{v}"]});
        ids[1]["commandOffers"] = json!([{"alias": "u-ctx", "command": offered, "state": "waiting"}]);
        doc.insert("engineIds".to_string(), json!({"next": 3, "ids": ids}));
        let link =
            json!({"url": "https://zq7-link-name@host/x.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
        let added = json!({"from": "link", "by": "admin", "at": 100, "agreed": [], "link": link, "package": LINKED_SERVE});
        doc.insert("addedEngines".to_string(), json!({"sierra-serve": added}));
        let groups: Map<String, Value> =
            ParamGroups::seed_rows().into_iter().map(|row| (row["id"].as_str().unwrap().to_string(), row)).collect();
        doc.insert("paramGroups".to_string(), json!({"groups": groups, "order": ParamGroups::SEED}));
        let alias = |id: &str, place: i64, kind: Value, flag: &str| {
            let words = json!({"words": [flag, "{v}"]});
            json!({"id": id, "name": format!("Alias {id}"), "comment": "What it is for.", "group": ParamGroups::SEED[0], "place": place,
                   "role": null, "template": kind, "commands": {"E1": words, "E2": words}})
        };
        let mut key = alias("u-key", 2, json!({"type": "text"}), "--api-key");
        key["valueNotes"] = json!([{"value": "zq7-noted-value", "note": "For the night."}]);
        let mut word = alias("u-word", 3, json!({"type": "text"}), "--label");
        word["commands"]["E1"] = json!({"words": ["--hf-token", "zq7-command-word", "--label", "{v}"]});
        word["comment"] = json!("What it is for: sk-zq7-alias-comment.");
        let mut context = alias("u-ctx", 1, json!({"type": "number", "integer": true, "min": 0, "max": 1_048_576}), "--ctx");
        context["role"] = json!("context");
        let mut tongue = alias("u-tongue", 4, json!({"type": "text"}), "--hf-token");
        tongue["role"] = json!("target-language");
        doc.insert("paramEntries".to_string(), json!({"u-ctx": context, "u-key": key, "u-word": word, "u-tongue": tongue}));
        let set =
            |id: &str, secret: &str| json!({"id": id, "source": "owner", "name": id, "values": {"u-ctx": 4096, "u-key": secret}});
        doc.insert("launchSets".to_string(), json!({"night": set("night", "zq7-set-value")}));
    }

    fn builds() -> [(&'static str, Value); 4] {
        let build = |config: Value, rest: Value| {
            let mut slot = json!({"hostId": "box", "config": config, "createdAt": 100, "updatedAt": 200});
            for (key, said) in rest.as_object().unwrap() {
                slot[key] = said.clone();
            }
            slot
        };
        let own = r#"exec bash -c "HF_TOKEN=zq7-command run --api-key zq7-command-flag""#;
        [
            (
                Self::FIELDS,
                build(
                    json!({"RUNNER": "llama-server", "MODEL_FILE": "maker/a.gguf", "API_KEY": "zq7-field-key", "CTX_SIZE": "4096",
                           "ENV": "HF_TOKEN=zq7-env,zq7-env-tail\nCUDA_VISIBLE_DEVICES=1", "EXTRA_ARGS": "--api-key zq7-extra",
                           "HEALTH_PATH": "/health?key=zq7-health-path", "FIELD_OF_TOMORROW": "zq7-field-of-tomorrow",
                           "trainLayout": {"projector": 1}}),
                    json!({}),
                ),
            ),
            (
                Self::OWN,
                build(
                    json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": own, "ENV": "DEVICE=cuda"}),
                    json!({"commandHistory": [{"command": "run --api-key zq7-history", "env": "A=zq7-history-env", "ts": 100}],
                           "note": "For the night, with sk-zq7-cell-note."}),
                ),
            ),
            (
                Self::LINED,
                build(
                    json!({"RUNNER": "sierra", "MODEL_FILE": "maker/b.gguf"}),
                    json!({"engineId": "E1", "values": {"u-ctx": "4096", "u-key": "zq7-alias-value", "u-tongue": "zq7-role-value"}}),
                ),
            ),
            (Self::AGAIN, build(json!({"RUNNER": "llama-server", "MODEL_FILE": "maker/c.gguf"}), json!({}))),
        ]
    }

    /// The machine's record as its report left it: a run that still starts, one that failed, one on its way back, a start the caravan knows nothing of.
    /// Of a start a machine names the first letters of its line in the place of a model, and here they stand as a record of before keeps them.
    fn machine(now: i64) -> Value {
        let crash = |count: i64| json!({"count": count, "at": "2026-12-25T10:00:00+04:00", "reason": "zq7-crash-reason", "tail": "zq7-crash-tail"});
        let failed = |op: &str, of: &str| json!({"op": op, "error": format!("no such key: zq7-outside-{of}"), "at": now});
        json!({"id": "box", "name": "box", "ip": "127.0.0.1", "scoutVersion": "2.82.0", "lastSeen": now,
               "gpus": [{"index": 0, "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": 32_607}],
               "cpu": {"ram": {"usedGb": 8, "totalGb": 64}},
               "engines": [{"kind": "ollama", "port": 11_434, "state": "ok", "serverError": failed("start", "server"),
                            "downloadError": {"model": "maker/d", "error": "no such key: zq7-outside-download", "at": now},
                            "models": [{"name": "maker/e", "actionError": failed("unload", "model")}]}],
               "installedEngines": [
                   {"engine": "sierra", "version": "0.8.0", "state": "installed", "path": "/home/u/engines/sierra/0.8.0",
                    "source": {"git": {"url": "https://me:zq7-source-password@host/x.git", "tag": "0.8.0", "commit": "0123456789abcdef0123456789abcdef01234567"}}},
                   {"engine": "sierra", "version": "0.9.0", "state": "failed", "path": "", "error": "no such key: 'zq7-install-words'"}],
               "llamaNode": {"id": Self::LINED, "running": false, "phase": "error", "lastError": "zq7-last-error-alone",
                             "modelPath": "HF_TOKEN=zq7-line-alone serve"},
               "llamaNodes": [
                   {"id": Self::OWN, "port": 22_004, "running": true, "phase": "running", "listening": false, "healthPath": "/zq7-run-path", "startingTail": "zq7-starting-tail"},
                   {"id": Self::LINED, "running": false, "phase": "error", "lastError": "zq7-last-error", "crash": crash(3),
                    "modelPath": "HF_TOKEN=zq7-line-that-fell serve"},
                   {"id": Self::STRANGER, "running": false, "phase": "loading", "modelPath": "run --pw a/zq7-line-of-a-stranger"},
                   {"id": Self::AGAIN, "port": 22_005, "running": true, "phase": "starting", "crash": crash(1)}]})
    }

    /// The last move of `sierra`: the build whose start failed after it was put on E1.
    fn moved(now: i64) -> Value {
        let id = |number: &str, version: &str| json!({"number": number, "rowId": format!("r-{:0>16}", number.to_lowercase()), "version": version});
        json!({"at": now - 60, "to": id("E1", "0.8.0"), "newest": "0.10.0",
               "builds": [{"cellId": Self::LINED, "name": "Lined", "from": id("E2", "0.10.0"), "at": now - 60, "dropped": {}, "ready": null,
                           "updatedAt": null}]})
    }

    /// The files that lie beside the settings: the script of the controller's own server, the accounts, the journal of the proxies and what
    /// they do now.
    fn files(door: &Door, now: i64) {
        let paths = &door.app.paths;
        std::fs::create_dir_all(paths.start_script.parent().unwrap()).unwrap();
        let script =
            "# BEGIN LLAMA CONFIG\nAPI_KEY=\"zq7-script-key\"\nEXTRA_ARGS=\"--hf-token zq7-script-extra\"\n# END LLAMA CONFIG\n";
        std::fs::write(&paths.start_script, script).unwrap();
        let account = json!({"id": "openrouter-main", "kind": "openrouter", "name": "Main", "authMode": "apiKey", "enabled": true,
                             "baseUrl": "http://me:zq7-base-password@127.0.0.1:9/zq7-base-path?api_key=zq7-base-parameter",
                             "oauthConfig": {"tokenUrl": "http://me:zq7-token-password@127.0.0.1:9/token", "clientId": "zq7-client-id"}});
        let odd = json!({"id": Self::ODD_ACCOUNT, "type": "custom", "name": "Odd", "authMode": "apiKey", "enabled": true,
                         "baseUrl": "http://me:zq7-odd-password/zq7-odd-tail@127.0.0.1:9/v1"});
        let put_in = |data: &mut Value| {
            Coerce::put(data, "accounts", json!([account, odd]));
            Ok(())
        };
        CloudData::of(&door.app).change(put_in).unwrap();
        let keys = json!({"openrouter-main": {"apiKey": "zq7-cloud-key"}, Self::ODD_ACCOUNT: {"apiKey": "zq7-odd-key"}});
        put_down(&paths.provider_secrets_file, &keys);
        // Its models are known, so a read of the board asks its provider for none: a test has no internet.
        let catalog = ModelCatalog::of(&door.app);
        for account in ["openrouter-main", Self::ODD_ACCOUNT] {
            catalog.store_models(account, &[json!({"id": "maker/m"})]);
        }
        // One report of the odd account is asked no more: it failed three times under an older release, whose words named the address.
        for _ in 0..3 {
            let said = "unknown url type: http://me:zq7-odd-state/tail@127.0.0.1:9/v1/organization/costs";
            catalog.record_fail(&format!("{}:costs", Self::ODD_ACCOUNT), said, false);
        }
        let route = json!({"id": "client-a", "label": "Client A", "apiKey": "zq7-client-key", "priority": 1});
        put_down(&paths.agent_proxy_config_file, &json!({"routes": [route], "routers": []}));
        let request = |id: &str, said: &str| json!({"id": id, "routeId": "client-a", "path": "/v1/chat/completions", "request": {"model": "m", "lastTextPreview": said}});
        let refused = json!({"id": "r2", "routeId": "client-a", "status": 503, "error": "zq7-refused-request", "errorKind": OnDemandMark::FAILED});
        // A provider says the key back in its own words, in no spelling a list of keys knows, and gives its refusal a code of its own.
        let failed = |id: &str, status: u16, kind: &str, words: &str| {
            json!({"id": id, "routeId": "client-a", "status": status, "upstreamType": "cloud", "cloudAccountId": "openrouter-main",
                   "cloudModel": "maker/m", "startedAt": now, "finishedAt": now, "error": words, "errorKind": kind})
        };
        // The proxy keeps neither the parameters of an address nor the head of a request. A row that has them all the same is told without them.
        let asked = json!({"id": "r10", "routeId": "client-a", "path": "/v1/models?api_key=zq7-asked-parameter",
                           "headers": {"authorization": "Bearer zq7-asked-header"}});
        let echo = failed("r8", 401, "zq7-provider-code", "Invalid token zq7-provider-echo, says the provider");
        let own = failed("r9", 504, "upstream_timeout", "the read timed out");
        let rows = [
            json!({"time": now, "event": "finished", "route": "Client A", "item": request("r1", "zq7-preview-of-a-row"),
                   "cloudHeaders": {"cookie": "zq7-cloud-header"}, "active": [request("r3", "zq7-preview-beside")],
                   "queue": [request("r4", "zq7-preview-queued")]}),
            json!({"time": now, "event": OnDemandMark::FAILED, "route": "Client A", "item": {"id": "r2"}, "error": "zq7-refused-in-its-turn"}),
            json!({"time": now, "event": "upstream_response", "route": "Client A", "requestId": "r1", "status": 401,
                   "upstreamErrorBody": "{\"error\": \"no such key: sk-zq7-provider-said\"}",
                   "upstream_response": {"status": 401, "body": "no such key: zq7-provider-answered"}}),
            json!({"time": now, "event": "blocked", "route": "Client A", "item": refused}),
            json!({"time": now, "event": "blocked", "route": "Client A", "errorKind": OnDemandMark::FAILED, "error": "zq7-blocked-in-its-turn"}),
            json!({"time": now, "event": "finished", "route": "Client A", "path": asked["path"], "item": asked}),
            json!({"time": now, "event": "finished", "route": "Client A", "status": 401, "error": echo["error"], "errorKind": echo["errorKind"],
                   "item": echo}),
            json!({"time": now, "event": "finished", "route": "Client A", "status": 504, "error": own["error"], "errorKind": own["errorKind"],
                   "item": own}),
            json!({"time": now, "event": "pool_retry", "route": "Client A", "requestId": "r8", "status": 502, "reason": "status",
                   "upstreamErrorBody": "key provided: zq7-provider-retried"}),
        ];
        let day = os::LocalTime::of(now).unwrap().date();
        std::fs::create_dir_all(&paths.agent_proxy_log_dir).unwrap();
        let text: String = rows.iter().map(|row| format!("{row}\n")).collect();
        std::fs::write(paths.agent_proxy_log_dir.join(format!("{day}.jsonl")), text).unwrap();
        let agent = json!({"label": "Client A", "routeId": "client-a", "active": [request("r5", "zq7-preview-live")],
                           "recent": [request("r6", "zq7-preview-recent"), refused, echo, own], "last": request("r7", "zq7-preview-last")});
        let verdict = |kind: &str, words: &str| json!({"state": "error", "status": null, "kind": kind, "message": words, "checkedAt": now, "ageSec": 1});
        let health = json!({"cb:p": verdict("http 401", "no such key \"zq7-provider-health\""), "mm:a": verdict("connect", "Connection refused")});
        put_down(
            &paths.agent_proxy_state_file,
            &json!({"agents": {"client-a": agent}, "routes": [route], "outputHealth": health}),
        );
    }

    /// A second reading, after the empty list: the viewer also sees the name and date left in a pool (#775).
    pub(super) fn board_with_missing_model(&self, viewer: &str) -> Value {
        let output = MachineOutputs::output_id("box", "Iris");
        let row = json!({"id":"r1", "output":output, "outputName":"Iris", "deletedAt":Door::NOW - 60});
        CloudData::of(&self.door.app)
            .change(|data| {
                Coerce::put(data, "pools", json!([{"id":"garden-1", "name":"Garden", "steps":[row]}]));
                Ok(())
            })
            .unwrap();
        let (status, board) = self.door.get(viewer, "/api/topology");
        assert_eq!(status, 200);
        board
    }

    /// An on-demand group with the build whose start failed, in the words its machine said.
    fn group(door: &Door, now: i64) {
        let group = json!({"id": Self::GROUP, "hostId": "box", "cards": [0], "cellIds": [Self::LINED], "sliceMinutes": 1, "waitSeconds": 10,
                           "createdAt": 100, "on": true});
        door.app.admin.saving(|doc| Topology::of(doc).named(OnDemandGroups::SECTION).insert(Self::GROUP.to_string(), group));
        let mut swaps = door.app.on_demand.swaps();
        let swap = swaps.entry(Self::GROUP.to_string()).or_default();
        swap.record_failure(Self::LINED, "zq7-group-failure".to_string(), now as f64);
        swap.history.push_back(json!({"to": Self::LINED, "failedAt": now, "error": "zq7-group-history"}));
    }

    /// What a parameter of an address is asked with; a name nobody gave a word for is asked with one that fits none.
    fn word(name: &str) -> &'static str {
        match name {
            "hostId" => "box",
            "id" => Self::ODD_ACCOUNT,
            "cell" => Self::LINED,
            "routeId" => "client-a",
            "number" => "E1",
            "transfers" | "force" | "secrets" | "rev" => "1",
            "since" | "hostsSince" | "slim" | "summary" | "errors" => "0",
            "path" => "/v1/models",
            "limit" => "50",
            "date" | "event" | "route" | "client" | "range" | "period" | "days" | "group" => "",
            _ => "nothing-of-the-kind",
        }
    }

    /// Every address a `GET` reaches, bare and with its parameters.
    pub(super) fn addresses(&self) -> Vec<String> {
        let table = self.door.routes.paths().into_iter().filter(|(method, _)| *method == "GET").map(|(_, path)| path.to_string());
        let mut all = Vec::new();
        for path in table.chain(["/api/monitor/nvidia-smi".to_string(), "/api/monitor/btop".to_string()]) {
            let asked: Vec<String> =
                self.asked_with.get(&path).into_iter().flatten().map(|name| format!("{name}={}", Self::word(name))).collect();
            if !asked.is_empty() {
                all.push(format!("{path}?{}", asked.join("&")));
            }
            all.push(path);
        }
        all
    }

    /// Every question a viewer asks by a `POST`, of each build, but the way out: the path and the body.
    pub(super) fn questions(&self) -> Vec<(String, String)> {
        let table =
            self.door.routes.paths().into_iter().filter(|(method, _)| *method == "POST").map(|(_, path)| path.to_string());
        let paths: Vec<String> =
            table.filter(|path| RouteAccess::viewer_may("POST", path) && path != "/api/auth/logout").collect();
        let builds = [Self::FIELDS, Self::OWN, Self::LINED, Self::AGAIN];
        paths.iter().flat_map(|path| builds.map(|cell| (path.clone(), json!({"cellId": cell}).to_string()))).collect()
    }

    /// The secrets `text` holds.
    pub(super) fn found(&self, text: &str) -> BTreeSet<String> {
        let marked = text.match_indices(Self::MARK).map(|(at, _)| {
            let end = text[at..].find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '-').unwrap_or(text.len() - at);
            text[at..at + end].to_string()
        });
        marked.chain(self.made.iter().filter(|token| text.contains(token.as_str())).cloned()).collect()
    }

    /// Each address of the table that answers `cookie` with a secret, and which. A question asked by a `POST` stands under its path, whatever its build.
    pub(super) fn seen_by(&self, cookie: &str) -> BTreeMap<String, BTreeSet<String>> {
        let mut seen: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut look = |target: &str, (head, body): (String, String)| {
            let found = self.found(&format!("{head}\n{body}"));
            if !found.is_empty() {
                seen.entry(target.to_string()).or_default().extend(found);
            }
        };
        self.addresses().iter().for_each(|target| look(target, self.door.ask(cookie, "GET", target, "")));
        self.questions().iter().for_each(|(path, body)| look(path, self.door.ask(cookie, "POST", path, body)));
        seen
    }
}
