#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use super::{AgentRun, RunAsk};
use crate::app::App;
use crate::routes::AllRoutes;
use crate::store::agent_access::{AgentIdentity, AgentRequest};
use crate::store::topology::Topology;
use crate::tests::{HandClock, PinsHeld, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

const MODEL: &str = "m/q.gguf";

/// What the scout of the stand does and has done: how it answers a start, whether it says its state, the nodes it says, and how many
/// starts and stops it took.
struct ScoutBook {
    host: &'static str,
    start: &'static str,
    state: bool,
    nodes: Vec<Value>,
    starts: usize,
    stops: usize,
    slow_ms: u64,
    /// The starts it took, as the controller sent them.
    sent: Vec<Value>,
}

/// A scout that reads each request whole, and answers by its book: a start `ok`, `refuse`, or `lost` — taken, and its answer never sent.
struct FakeScout {
    address: String,
    book: Arc<Mutex<ScoutBook>>,
}

impl FakeScout {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let book = Arc::new(Mutex::new(ScoutBook {
            host: "box",
            start: "ok",
            state: true,
            nodes: Vec::new(),
            starts: 0,
            stops: 0,
            slow_ms: 0,
            sent: Vec::new(),
        }));
        let kept = Arc::clone(&book);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let book = Arc::clone(&kept);
                std::thread::spawn(move || Self::serve(stream, &book));
            }
        });
        Self { address, book }
    }

    fn request(stream: &mut TcpStream) -> Option<(String, Value)> {
        let mut raw = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let read = stream.read(&mut chunk).ok().filter(|read| *read > 0)?;
            raw.extend_from_slice(&chunk[..read]);
            let Some(end) = raw.windows(4).position(|four| four == b"\r\n\r\n") else { continue };
            let head = String::from_utf8_lossy(&raw[..end]).into_owned();
            let length = head
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase().strip_prefix("content-length:").map(|said| said.trim().parse::<usize>().unwrap())
                })
                .unwrap_or(0);
            while raw.len() < end + 4 + length {
                let read = stream.read(&mut chunk).ok().filter(|read| *read > 0)?;
                raw.extend_from_slice(&chunk[..read]);
            }
            let body = serde_json::from_slice(&raw[end + 4..end + 4 + length]).unwrap_or(Value::Null);
            return Some((head.lines().next().unwrap_or("").to_string(), body));
        }
    }

    fn serve(mut stream: TcpStream, book: &Mutex<ScoutBook>) {
        let Some((line, body)) = Self::request(&mut stream) else { return };
        let (answer, slow) = {
            let mut book = book.lock().unwrap();
            let answer = if line.starts_with("POST /api/llama-node/start") {
                book.starts += 1;
                book.sent.push(body.clone());
                let cell = body["cellId"].clone();
                match book.start {
                    "refuse" => Some(json!({"ok": false, "error": "no room on the card"})),
                    "drop" => None,
                    started => {
                        book.nodes.push(json!({"id": cell, "running": false, "phase": "resolving"}));
                        (started == "ok").then(
                            || json!({"ok": true, "status": "starting", "phase": "resolving", "cellId": cell, "port": 22001}),
                        )
                    }
                }
            } else if line.starts_with("POST /api/llama-node/stop") {
                book.stops += 1;
                book.nodes.retain(|node| node["id"] != body["cellId"]);
                Some(json!({"ok": true}))
            } else if line.starts_with("GET /api/pairing") {
                Some(json!({"hostId":book.host}))
            } else if line.starts_with("GET /api/state") {
                book.state.then(|| json!({"host":{"id":book.host},"llamaNodes": book.nodes}))
            } else {
                Some(json!({"error": "no such path"}))
            };
            (answer, book.slow_ms)
        };
        std::thread::sleep(std::time::Duration::from_millis(slow));
        if let Some(answer) = answer {
            let body = answer.to_string();
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            drop(stream.write_all(head.as_bytes()));
            drop(stream.write_all(body.as_bytes()));
        }
    }

    fn book(&self) -> std::sync::MutexGuard<'_, ScoutBook> {
        self.book.lock().unwrap()
    }
}

/// A controller with one machine of two cards behind the fake scout, an 8 GiB model, and an agent account.
struct Stand {
    _folder: TestFolder,
    clock: Arc<HandClock>,
    app: Arc<App>,
    routes: RouteTable,
    admin: String,
    scout: FakeScout,
}

impl Stand {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        let admin = format!("caravan_session={}", app.auth.create_session(1, "local", "test", 1_000).unwrap());
        let model = app.models_dir().join(MODEL);
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::File::create(&model).unwrap().set_len(8 * 1024 * 1024 * 1024).unwrap();
        let stand = Self { _folder: folder, clock, app, routes: AllRoutes::table().unwrap(), admin, scout: FakeScout::new() };
        stand.report(&[]);
        stand
    }

    /// The machine's report now: its two cards, and the nodes it says.
    fn report(&self, nodes: &[Value]) {
        let card = |index: &str, uuid: &str| json!({"index": index, "uuid": uuid, "name": "RTX", "memoryTotalMiB": "24576", "memoryFreeMiB": "20000"});
        let record = json!({"id": "box", "name": "Box", "lastSeen": self.app.now_whole(), "agentUrl": self.scout.address,
            "scoutVersion": "2.99.0", "cpu": {"ram": {"totalGb": 64.0, "usedGb": 16.0}}, "gpus": [card("0", "GPU-a"), card("1", "GPU-b")],
            "buildFlags": {"llama-server": {"state": "read"}}, "llamaNodes": nodes});
        let record = PinsHeld::in_record(&self.app.runners, record);
        self.app.admin.saving(|doc| Topology::of(doc).hosts().insert("box".to_string(), record));
    }

    fn call(&self, method: &str, path: &str, headers: &[(&str, &str)], body: Option<Value>) -> (u16, Value) {
        let body = body.map_or_else(String::new, |doc| doc.to_string());
        let extra = headers.iter().map(|(name, text)| format!("{name}: {text}\r\n")).collect::<String>();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{body}",
            body.len()
        );
        let response = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, if body.is_empty() { Value::Null } else { serde_json::from_str(body).unwrap() })
    }

    fn admin(&self, body: Value) -> Value {
        let (status, said) = self.call("POST", "/api/auth/agents", &[("Cookie", self.admin.as_str())], Some(body));
        assert_eq!(status, 200, "{said}");
        said
    }

    /// An account with a token and these grants: its ID and its token.
    fn agent(&self, grants: Value) -> (String, String) {
        let id = self.admin(json!({"action": "create", "name": "Codex"}))["account"]["id"].as_str().unwrap().to_string();
        let token = self.admin(json!({"action": "issue", "id": id, "revision": 1, "expiresAt": 9_000}))["token"]
            .as_str()
            .unwrap()
            .to_string();
        self.admin(json!({"action": "set-grants", "id": id, "revision": 2, "grants": grants}));
        (id, token)
    }

    fn revision(&self, id: &str) -> Value {
        self.call("GET", "/api/auth/agents", &[("Cookie", self.admin.as_str())], None).1["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|account| account["id"] == id)
            .unwrap()["revision"]
            .clone()
    }

    fn regrant(&self, id: &str, grants: Value) {
        self.admin(json!({"action": "set-grants", "id": id, "revision": self.revision(id), "grants": grants}));
    }

    /// The start `ask` of `agent` accepted by `run`, and not handed to the scout yet: its row.
    fn accepted(&self, run: &AgentRun<'_>, agent: &AgentIdentity, ask: &RunAsk) -> Value {
        let view = run.view();
        let accepted = self
            .app
            .admin
            .saving(|doc| self.app.agent_access.with_current(agent, 1_000, |call| Ok(run.accept(doc, call, ask, &view, 1_000))));
        accepted.unwrap().unwrap().unwrap_or_else(|said| panic!("{said:?}")).0
    }

    fn post(&self, token: &str, path: &str, body: Value) -> (u16, Value) {
        self.call("POST", path, &[("Authorization", &format!("Bearer {token}"))], Some(body))
    }

    fn operation(&self, token: &str, id: &str) -> (u16, Value) {
        self.call("GET", &format!("/api/agent/operations?id={id}"), &[("Authorization", &format!("Bearer {token}"))], None)
    }

    /// The machine's report says this list of installs (`installedEngines`); null for a scout that says nothing of them.
    fn installs(&self, list: Value) {
        self.app.admin.saving(|doc| {
            Topology::of(doc).hosts().get_mut("box").unwrap()["installedEngines"] = list;
        });
    }

    /// The machine's report says this of llama.cpp's help (`buildFlags`); none for a report that says nothing of it.
    fn help(&self, row: Option<Value>) {
        self.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let flags = &mut topology.hosts().get_mut("box").unwrap()["buildFlags"];
            *flags = row.map_or_else(|| json!({}), |row| json!({"llama-server": row}));
        });
    }

    /// The agent's draft on these cards: its ID and revision.
    fn draft(&self, token: &str, gpus: Value) -> (String, u64) {
        let body = json!({"hostId": "box", "engineId": "llama-server", "modelId": MODEL, "gpuUuids": gpus});
        let (status, saved) = self.post(token, "/api/agent/drafts/save", body);
        assert_eq!(status, 200, "{saved}");
        (saved["draft"]["id"].as_str().unwrap().to_string(), saved["draft"]["revision"].as_u64().unwrap())
    }
}

fn placement(action: &str, gpus: Value) -> Value {
    json!({"action": action, "target": {"hostId": "box", "engineId": "llama-server", "modelId": MODEL, "gpuUuids": gpus}})
}

fn start_grants() -> Value {
    json!([placement("drafts.prepare", json!(["GPU-a", "GPU-b"])), placement("assemblies.start", json!(["GPU-a"]))])
}

fn start(draft: &str, revision: u64, key: &str) -> Value {
    json!({"draftId": draft, "revision": revision, "key": key})
}

#[test]
fn a_draft_recreates_a_deleted_cell_with_the_same_values_and_engine_id() {
    for deleted in [false, true] {
        let stand = Stand::new("agent-draft-retry");
        let (_, token) = stand.agent(json!([placement("drafts.prepare", json!([])), placement("assemblies.start", json!([]))]));
        let (draft, revision) = stand.draft(&token, json!([]));
        if deleted {
            stand.app.admin.saving(|doc| crate::domain::agent_assembly::AgentDrafts::assign_cell(doc, &draft, "c000000ff"));
        }
        let (_, answer) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "empty"));
        let cell = answer["operation"]["cellId"].as_str().expect("saved draft");
        let slot = stand.app.admin.change(|doc| Topology::of(doc).slot(cell));
        assert_eq!(slot["values"], json!({}), "{answer}");
        let id = stand.app.admin.change(|doc| {
            crate::domain::engine_ids::EngineIds::first_of_engine(doc, &stand.app.runners, "llama-server")
                .unwrap()
                .unwrap()
                .number
        });
        assert_eq!(slot["engineId"], id);
    }
}

#[test]
fn an_agent_starts_its_draft_and_sees_it_ready_and_a_retry_is_the_same_operation() {
    let stand = Stand::new("agent-run-start");
    let (_, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    let (status, started) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "first"));
    assert_eq!(status, 200, "{started}");
    let op = &started["operation"];
    assert_eq!((op["state"].clone(), op["kind"].clone()), (json!("handed"), json!("start")));
    let cell = op["cellId"].as_str().unwrap().to_string();
    assert_eq!((started["assembly"]["state"].clone(), started["ready"].clone()), (json!("starting"), json!(false)));
    assert!(started["operation"].get("request").is_none(), "the fingerprint stays the controller's");
    let config = stand.app.admin.change(|doc| Topology::of(doc).slot(&cell))["config"].clone();
    assert_eq!(
        (config["DEVICE"].clone(), config["MODEL_FILE"].clone()),
        (json!("CUDA0"), json!(MODEL)),
        "the draft's plan is the cell"
    );

    let (_, again) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "first"));
    assert_eq!(again["operation"]["id"], op["id"], "a retry of the request is its operation");
    let (status, second) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "second"));
    assert_eq!(
        (status, second["code"].clone()),
        (409, json!("already_running")),
        "negative: no report since the start, no second one"
    );
    assert_eq!(stand.scout.book().starts, 1, "one start reached the scout");
    let (status, reused) = stand.post(&token, "/api/agent/cells/stop", json!({"cellId": cell, "key": "first"}));
    assert_eq!(status, 403, "negative: a stop needs its own right: {reused}");

    stand.clock.pass(5);
    stand.report(&[json!({"id": cell, "running": true, "phase": "running", "loading": true})]);
    let (_, loading) = stand.operation(&token, op["id"].as_str().unwrap());
    assert_eq!(loading["ready"], false, "the process is up, but the server has not answered its health check");
    assert_eq!(loading["assembly"]["state"], "starting");
    assert_eq!(loading["assembly"]["phase"], "running", "keep the scout's phase");

    stand.clock.pass(5);
    stand.report(&[json!({"id": cell, "running": true, "phase": "running"})]);
    let (_, read) = stand.operation(&token, op["id"].as_str().unwrap());
    assert_eq!((read["assembly"]["state"].clone(), read["assembly"]["source"].clone()), (json!("ready"), json!("report")));
    assert_eq!(read["ready"], true, "the scout's health check passed: the assembly is ready");
}

/// Issue #348: a help the scout found the file of and could not read is no refusal of the start — the plan's command never came from it.
/// An engine with no version of its package in use on the machine is refused before anything reaches the scout (#424), whatever help
/// of a build of before the machine reads: one its scout says no version of, or one whose scout says nothing of its installs.
#[test]
fn a_help_the_scout_could_not_read_starts_and_an_engine_with_no_version_in_use_is_refused() {
    let stand = Stand::new("agent-run-help-unread");
    let (_, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    for (installs, code, key) in
        [(json!([]), "engine_not_installed", "none-installed"), (Value::Null, "engine_install_unknown", "unsaid")]
    {
        stand.installs(installs);
        let (status, refused) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, key));
        assert_eq!((status, refused["code"].clone()), (409, json!("plan_unavailable")), "negative: {key}: {refused}");
        assert_eq!(refused["reasons"], json!([{"code": code}]), "{key}");
    }
    assert_eq!(stand.scout.book().starts, 0, "no refused plan reached the scout");

    stand.installs(PinsHeld::list(&stand.app.runners));
    stand.help(Some(json!({"state": "failed", "error": "help contained no flags"})));
    let (status, started) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "unread"));
    assert_eq!(status, 200, "an unread help is not a missing engine: {started}");
    assert_eq!(started["operation"]["state"], "handed");
    assert_eq!(stand.scout.book().starts, 1);
}

#[test]
fn a_parallel_request_with_the_same_key_starts_once_and_one_with_another_key_is_refused() {
    let stand = Stand::new("agent-run-parallel");
    let (_, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    stand.scout.book().slow_ms = 400;
    let asks = [("same", "k"), ("same", "k"), ("other", "k2")];
    let said: Vec<(u16, Value)> = std::thread::scope(|scope| {
        let runs: Vec<_> = asks
            .iter()
            .enumerate()
            .map(|(at, (_, key))| {
                let stand = &stand;
                let (token, draft) = (token.clone(), draft.clone());
                scope.spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(at as u64 * 100));
                    stand.post(&token, "/api/agent/cells/start", start(&draft, revision, key))
                })
            })
            .collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    assert_eq!(said[0].1["operation"]["id"], said[1].1["operation"]["id"], "{said:?}");
    assert_eq!((said[2].0, said[2].1["code"].clone()), (409, json!("busy")), "negative: another request while one is under way");
    assert_eq!(stand.scout.book().starts, 1);
}

#[test]
fn another_machine_never_gets_a_start_or_confirms_one_by_its_state() {
    let stand = Stand::new("agent-run-other");
    let (_, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    stand.scout.book().host = "other";
    let (_, refused) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "k"));
    assert_eq!(refused["operation"]["state"], "failed", "{refused}");
    assert_eq!(refused["operation"]["reason"]["code"], "start_refused");
    assert_eq!(stand.scout.book().starts, 0);
}

#[test]
fn a_lost_answer_is_reconciled_with_the_scout_s_state_and_never_started_twice() {
    let stand = Stand::new("agent-run-lost");
    let (_, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    {
        let mut book = stand.scout.book();
        book.start = "lost";
        book.state = false;
    }
    let (status, lost) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "k"));
    assert_eq!(status, 200, "{lost}");
    assert_eq!(lost["operation"]["state"], "reconciling", "negative: a lost answer is no failure and no success");
    assert_eq!(lost["operation"]["reason"]["code"], "scout_unanswered");
    stand.scout.book().state = true;
    stand.scout.book().host = "other";
    let (_, foreign) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "k"));
    assert_eq!(foreign["operation"]["state"], "reconciling", "another machine cannot confirm a lost start");
    stand.scout.book().host = "box";
    let (_, retried) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "k"));
    assert_eq!(retried["operation"]["id"], lost["operation"]["id"]);
    assert_eq!(retried["operation"]["state"], "handed", "the scout's state says the cell is on its way: {retried}");
    assert_eq!(retried["assembly"]["state"], "starting");
    assert_eq!(stand.scout.book().starts, 1, "the retry read the scout's state and started nothing");
}

/// A start whose answer was lost and which the scout never took: its state has no run of the cell, and the operation failed, said so.
#[test]
fn a_lost_start_the_scout_never_took_fails_by_its_state() {
    let stand = Stand::new("agent-run-dropped");
    let (_, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    stand.scout.book().start = "drop";
    let (_, dropped) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "k"));
    assert_eq!(dropped["operation"]["state"], "failed", "{dropped}");
    assert_eq!(dropped["operation"]["reason"]["code"], "not_started");
    assert_eq!(dropped["ready"], false);
    stand.scout.book().start = "refuse";
    let (_, refused) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "k2"));
    assert_eq!(refused["operation"]["reason"], json!({"code": "scout_refused", "message": "no room on the card"}), "{refused}");
}

#[test]
fn a_stale_plan_a_withdrawn_right_and_a_foreign_card_are_refused_in_words() {
    let stand = Stand::new("agent-run-refusals");
    let (id, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-b"]));
    let (status, foreign) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "b"));
    assert_eq!(
        (status, foreign["code"].clone()),
        (403, json!("insufficient_scope")),
        "negative: a card outside the start's grant"
    );
    let (status, stale) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision + 1, "c"));
    assert_eq!((status, stale["code"].clone()), (409, json!("revision_changed")), "negative: a revision the draft is not at");

    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    let gone = json!({"id": "box", "name": "Box", "lastSeen": 1_000, "agentUrl": stand.scout.address, "scoutVersion": "2.99.0",
        "gpus": [{"index": "1", "uuid": "GPU-b", "name": "RTX"}], "buildFlags": {"llama-server": {"state": "read"}}, "llamaNodes": []});
    let gone = PinsHeld::in_record(&stand.app.runners, gone);
    stand.app.admin.saving(|doc| Topology::of(doc).hosts().insert("box".to_string(), gone));
    let (status, missing) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "d"));
    assert_eq!((status, missing["code"].clone()), (409, json!("plan_unavailable")), "{missing}");
    assert!(missing["reasons"].as_array().unwrap().iter().any(|reason| reason["code"] == "gpu_missing"));
    stand.report(&[]);

    // The right withdrawn between the acceptance and the handing: the operation ends refused, and nothing reaches the scout.
    let agent = stand.app.agent_access.identify(&format!("Bearer {token}"), 1_000).unwrap().unwrap();
    let run = AgentRun::of(&stand.app, "localhost");
    let op = stand.accepted(&run, &agent, &RunAsk::start(&start(&draft, revision, "e")).unwrap());
    stand.regrant(&id, json!([placement("drafts.prepare", json!(["GPU-a"]))]));
    let refused = run.recheck(&agent, op);
    assert_eq!((refused["state"].clone(), refused["reason"]["code"].clone()), (json!("refused"), json!("insufficient_scope")));
    assert_eq!(stand.scout.book().starts, 0);
    let (status, _) = stand.operation(&token, refused["id"].as_str().unwrap());
    assert_eq!(status, 403, "negative: an operation whose right is withdrawn is not read either");
    stand.admin(json!({"action": "revoke", "id": id, "revision": stand.revision(&id)}));
    assert_eq!(stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "f")).0, 401, "negative: a revoked token");
}

/// The agent deleted between the acceptance and the handing (#768): the operation ends refused, and nothing reaches the scout.
#[test]
fn an_accepted_start_of_an_agent_deleted_since_does_not_go() {
    let stand = Stand::new("agent-run-deleted");
    let (id, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    let agent = stand.app.agent_access.identify(&format!("Bearer {token}"), 1_000).unwrap().unwrap();
    let run = AgentRun::of(&stand.app, "localhost");
    let op = stand.accepted(&run, &agent, &RunAsk::start(&start(&draft, revision, "e")).unwrap());
    stand.admin(json!({"action": "delete", "id": id, "revision": stand.revision(&id)}));
    let refused = run.recheck(&agent, op);
    assert_eq!((&refused["state"], &refused["reason"]["code"]), (&json!("refused"), &json!("token_not_current")), "{refused}");
    assert_eq!(stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "f")).0, 401);
    assert_eq!(stand.scout.book().starts, 0);
}

#[test]
fn a_stop_and_a_restart_of_an_assigned_assembly_are_rights_of_their_own() {
    let stand = Stand::new("agent-run-stop");
    let config = json!({"RUNNER": "llama-server", "MODEL_FILE": MODEL, "DEVICE": "CUDA0", "N_GPU_LAYERS": "auto"});
    stand.app.admin.saving(|doc| {
        Topology::of(doc).put_slot("c1234abcd", json!({"hostId": "box", "values": {}, "config": config, "model": MODEL}))
    });
    stand.report(&[json!({"id": "c1234abcd", "running": true, "phase": "running"})]);
    let assigned = |action: &str| {
        let mut grant = placement(action, json!(["GPU-a"]));
        grant["target"]["cellId"] = json!("c1234abcd");
        grant
    };
    let cell = |action: &str| json!({"action": action, "target": {"hostId": "box", "cellId": "c1234abcd"}});
    let (id, token) = stand.agent(json!([assigned("assemblies.startAssigned")]));
    let (status, running) = stand.post(&token, "/api/agent/cells/start", json!({"cellId": "c1234abcd", "key": "s"}));
    assert_eq!((status, running["code"].clone()), (409, json!("already_running")));
    let (status, _) = stand.post(&token, "/api/agent/cells/stop", json!({"cellId": "c1234abcd", "key": "t"}));
    assert_eq!(status, 403, "negative: a start right is no stop right");
    let (status, _) = stand.post(&token, "/api/agent/cells/restart", json!({"cellId": "c1234abcd", "key": "r"}));
    assert_eq!(status, 403, "negative: nor a restart right");

    stand.regrant(&id, json!([cell("assemblies.stop")]));
    let (status, stopped) = stand.post(&token, "/api/agent/cells/stop", json!({"cellId": "c1234abcd", "key": "t"}));
    assert_eq!((status, stopped["operation"]["state"].clone()), (200, json!("handed")), "{stopped}");
    assert_eq!(stand.scout.book().stops, 1);

    stand.regrant(&id, json!([cell("assemblies.restart")]));
    let (status, _) = stand.post(&token, "/api/agent/cells/restart", json!({"cellId": "c1234abcd", "key": "r"}));
    assert_eq!(status, 403, "negative: a restart starts, and needs the right to start what the assembly runs");
    stand.regrant(&id, json!([cell("assemblies.restart"), assigned("assemblies.startAssigned")]));
    let (status, restarted) = stand.post(&token, "/api/agent/cells/restart", json!({"cellId": "c1234abcd", "key": "r"}));
    assert_eq!((status, restarted["operation"]["state"].clone()), (200, json!("handed")), "{restarted}");
    let book = stand.scout.book();
    assert_eq!((book.stops, book.starts), (2, 1), "a restart is the board's stop and start");
}

impl Stand {
    /// The journal of one account as the administrator reads it, newest first.
    fn audit(&self, query: &str) -> Vec<Value> {
        let (status, said) =
            self.call("GET", &format!("/api/auth/agent-audit?{query}"), &[("Cookie", self.admin.as_str())], None);
        assert_eq!(status, 200, "{said}");
        said["events"].as_array().unwrap().clone()
    }
}

/// Issue #350: a refusal at the acceptance opens no operation, and the journal says it all the same.
#[test]
fn refusals_at_the_acceptance_are_journalled_as_events_and_open_no_operation() {
    let stand = Stand::new("agent-run-refusal-journal");
    let (id, token) = stand.agent(start_grants());
    let (foreign, foreign_revision) = stand.draft(&token, json!(["GPU-b"]));
    let (status, _) = stand.post(&token, "/api/agent/cells/start", start(&foreign, foreign_revision, "b"));
    assert_eq!(status, 403);
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    let (status, _) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision + 1, "c"));
    assert_eq!(status, 409);
    let (status, unread) = stand.post(&token, "/api/agent/cells/start", json!({"key": "d"}));
    assert_eq!((status, unread["code"].clone()), (400, json!("invalid_parameter")), "{unread}");

    let refusals: Vec<Value> =
        stand.audit(&format!("agentId={id}")).into_iter().filter(|event| event["result"] == "refused").collect();
    let seen: Vec<(Value, Value, Value, Value, Value)> = refusals
        .iter()
        .map(|event| {
            (
                event["action"].clone(),
                event["target"].clone(),
                event["code"].clone(),
                event["operationId"].clone(),
                event["repeats"].clone(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            (json!("assemblies.start"), Value::Null, json!("invalid_parameter"), Value::Null, json!(1)),
            (
                json!("assemblies.start"),
                json!({"draftId": draft, "revision": revision + 1}),
                json!("revision_changed"),
                Value::Null,
                json!(1)
            ),
            (
                json!("assemblies.start"),
                json!({"draftId": foreign, "revision": foreign_revision}),
                json!("insufficient_scope"),
                Value::Null,
                json!(1)
            ),
        ],
        "newest first, each with its action, target, result and code, and no operation"
    );
    assert!(
        refusals.iter().all(|event| event["agentId"] == id.as_str() && event["actorKind"] == "agent" && event["at"] == 1_000)
    );
    assert!(refusals.iter().all(|event| event.get("key").is_none()), "negative: the request's key stays out of the journal");

    let (status, started) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "e"));
    assert_eq!(status, 200, "{started}");
    let op = started["operation"]["id"].as_str().unwrap();
    let accepted = stand.audit(&format!("operationId={op}"));
    assert_eq!(accepted.len(), 1, "an accepted operation is journalled once: {accepted:?}");
    assert_eq!(accepted[0]["result"], "accepted");
    let (_, again) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "e"));
    assert_eq!(again["operation"]["id"], op, "a retry of the request is its operation");
    assert_eq!(stand.audit(&format!("operationId={op}")).len(), 1, "negative: a retry journals no second acceptance");
    let opened = stand.app.admin.read(|doc| doc.get("agentOperations").cloned());
    assert_eq!(
        opened.as_ref().and_then(Value::as_object).map(|rows| rows.len()),
        Some(1),
        "negative: refusals open no operation: {opened:?}"
    );
}

/// Issue #350: a flood of one refusal is one event with its count, and no refusal evicts an accepted operation.
#[test]
fn a_thousand_same_refusals_are_one_event_and_evict_nothing_accepted() {
    let stand = Stand::new("agent-run-refusal-flood");
    let (id, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    let (_, started) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "a"));
    let op = started["operation"]["id"].as_str().unwrap().to_string();
    for _ in 0..1000 {
        let (status, _) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision + 1, "b"));
        assert_eq!(status, 409);
    }
    let refused = |stand: &Stand| -> Vec<Value> {
        stand.audit(&format!("agentId={id}")).into_iter().filter(|event| event["result"] == "refused").collect()
    };
    let flood = refused(&stand);
    assert_eq!(flood.len(), 1, "one event for the flood: {flood:?}");
    assert_eq!((flood[0]["code"].clone(), flood[0]["repeats"].clone()), (json!("revision_changed"), json!(1000)));
    assert_eq!(stand.audit(&format!("operationId={op}")).len(), 1, "the accepted operation stays");

    stand.clock.pass(60);
    stand.post(&token, "/api/agent/cells/start", start(&draft, revision + 1, "b"));
    let later = refused(&stand);
    assert_eq!(later.len(), 2, "a minute after the event's first, the same refusal is a new event");
    assert_eq!(
        (later[0]["repeats"].clone(), later[0]["at"].clone(), later[1]["repeats"].clone()),
        (json!(1), json!(1_060), json!(1000))
    );

    // Past the ceiling of refusal events, the oldest refusal goes, and the acceptance, the token's issue and the grants stay.
    let agent = stand.app.agent_access.identify(&format!("Bearer {token}"), 1_060).unwrap().unwrap();
    stand
        .app
        .agent_access
        .with_current(&agent, 1_060, |call| {
            for cell in 0..600 {
                call.refuse("assemblies.stop", json!({"cellId": format!("c{cell:08x}")}), "insufficient_scope");
            }
            Ok(())
        })
        .unwrap()
        .unwrap();
    stand.app.agent_access.save_audit(None);
    let saved: Value =
        serde_json::from_slice(&std::fs::read(stand.app.paths.auth_db.with_file_name("agent-access.json")).unwrap()).unwrap();
    let all = saved["audit"].as_array().unwrap();
    let refusals = all.iter().filter(|event| event["kind"] == "refusal").count();
    assert_eq!(refusals, 512, "refusal events stop at their ceiling");
    assert!(all.iter().all(|event| event["code"] != "revision_changed"), "the oldest refusals went first");
    assert_eq!(stand.audit(&format!("operationId={op}")).len(), 1, "negative: no refusal evicts an accepted operation");
    let managed: Vec<Value> =
        all.iter().filter(|event| event["actorKind"] == "admin").map(|event| event["action"].clone()).collect();
    assert_eq!(managed, vec![json!("create"), json!("issue"), json!("set-grants")], "the account's changes stay");
}

/// Issue #349: the preview of a draft says its cards fit only by a whole figure, and the figure of a start of it is the scout's own
/// measurement of that very run — the report a scout sends after the start, read by the controller as every report is. Before a run,
/// the preview promises nothing either way; after it, `fits` and `above` are the run's, and a draft of other settings is not weighed by
/// it.
#[test]
fn a_started_draft_is_weighed_by_its_measured_run_and_never_before_it() {
    let stand = Stand::new("agent-run-measured-preview");
    let mut grants = start_grants();
    grants.as_array_mut().unwrap().push(json!({"action": "params.read", "target": {"groupId": "tabContext"}}));
    let (_, token) = stand.agent(grants);
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    let preview = |values: Value| {
        let body =
            json!({"hostId": "box", "engineId": "llama-server", "modelId": MODEL, "gpuUuids": ["GPU-a"], "values": values});
        let (status, said) = stand.post(&token, "/api/agent/drafts/preview", body);
        assert_eq!(status, 200, "{said}");
        said["memory"]["vram"].clone()
    };
    let before = preview(json!({}));
    assert_eq!((before["lastRun"].clone(), before["needFrom"].clone()), (Value::Null, json!("parts")), "{before}");
    assert_eq!(before["fit"], "unweighed", "negative: no run, no whole figure — no `fits`");

    let (status, started) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "measure"));
    assert_eq!(status, 200, "{started}");
    let cell = started["operation"]["cellId"].as_str().unwrap().to_string();
    assert_eq!(preview(json!({}))["lastRun"], json!({"state": "unmeasured"}), "the assembly is kept, its run not measured yet");

    // The scout's report of the run, as it reaches the controller: the run got ready holding `mib` of card 0, which has 20000 free.
    let ran = |at: i64, mib: i64| {
        let card = |index: &str, uuid: &str| json!({"index": index, "uuid": uuid, "name": "RTX", "memoryTotalMiB": "24576", "memoryFreeMiB": "20000"});
        let ready = json!({"at": at, "healthSeconds": 12.5, "vramMiB": [{"card": 0, "mib": mib}], "ramMiB": 2048});
        let payload = json!({"host": {"id": "box", "name": "Box"}, "agentUrl": stand.scout.address, "scoutVersion": "2.99.0",
            "cpu": {"ram": {"totalGb": 64.0, "usedGb": 16.0}}, "gpus": [card("0", "GPU-a"), card("1", "GPU-b")],
            "installedEngines": PinsHeld::list(&stand.app.runners), "buildFlags": {"llama-server": {"state": "read"}},
            "llamaNodes": [{"id": cell, "running": true, "phase": "running", "pid": 4242, "uptimeSec": 13, "ready": ready}]});
        crate::fleet::reports::FleetReads::of(&stand.app).record(&payload, false).unwrap();
    };
    ran(1_010, 12_000);
    let measured = preview(json!({}));
    assert_eq!(measured["lastRun"]["state"], "measured", "{measured}");
    assert_eq!(
        (measured["needFrom"].clone(), measured["needMiB"].clone(), measured["freeMiB"].clone(), measured["fit"].clone()),
        (json!("lastRun"), json!(12_000), json!(20_000), json!("fits")),
        "the run's own figure, against the card's free memory"
    );
    assert_eq!(measured["unweighed"], json!([]), "a measured run is the whole of what the start put on the card");

    ran(1_020, 26_000);
    let big = preview(json!({}));
    assert_eq!(
        (big["needMiB"].clone(), big["fit"].clone()),
        (json!(26_000), json!("above")),
        "a run that held more than is free"
    );

    let other = preview(json!({"context": 4096}));
    assert_eq!(other["lastRun"], Value::Null, "another window is another assembly, of which nothing ran: {other}");
    assert_eq!(
        (other["needFrom"].clone(), other["fit"].clone()),
        (json!("parts"), json!("unweighed")),
        "negative: a stale run decides nothing"
    );
}

impl Stand {
    /// The journal as it is saved on disk, every event, oldest first.
    fn saved_audit(&self) -> Vec<Value> {
        self.app.agent_access.save_audit(None);
        let saved: Value =
            serde_json::from_slice(&std::fs::read(self.app.paths.auth_db.with_file_name("agent-access.json")).unwrap()).unwrap();
        saved["audit"].as_array().unwrap().clone()
    }
}

/// Issue #358: a flood of permission checks evicts only older checks: an accepted operation, the token's issue and the grants stay.
#[test]
fn six_hundred_access_checks_evict_only_older_checks_and_never_an_accepted_operation() {
    let stand = Stand::new("agent-run-check-flood");
    let (id, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    let (status, started) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "a"));
    assert_eq!(status, 200, "{started}");
    let op = started["operation"]["id"].as_str().unwrap().to_string();
    let operations_before = stand.saved_audit().iter().filter(|event| event["kind"] == "operation").count();

    let mut checks = Vec::new();
    for _ in 0..600 {
        let (status, said) = stand.post(&token, "/api/agent/access-check", placement("assemblies.start", json!(["GPU-a"])));
        assert_eq!((status, said["allowed"].clone()), (200, json!(true)), "{said}");
        checks.push(said["operationId"].as_str().unwrap().to_string());
    }

    let accepted = stand.audit(&format!("operationId={op}"));
    assert_eq!(accepted.len(), 1, "negative: the checks evicted the accepted operation: {accepted:?}");
    assert_eq!((accepted[0]["kind"].clone(), accepted[0]["result"].clone()), (json!("operation"), json!("accepted")));
    let all = stand.saved_audit();
    let count = |kind: &str| all.iter().filter(|event| event["kind"] == kind).count();
    assert_eq!(count("check"), 512, "checks stop at their ceiling");
    assert_eq!(count("operation"), operations_before, "no operation outcome went for a check");
    assert!(stand.audit(&format!("operationId={}", checks[0])).is_empty(), "the oldest checks went first");
    assert_eq!(stand.audit(&format!("operationId={}", checks[599])).len(), 1, "the latest check stays");
    let managed: Vec<Value> =
        all.iter().filter(|event| event["actorKind"] == "admin").map(|event| event["action"].clone()).collect();
    assert_eq!(managed, vec![json!("create"), json!("issue"), json!("set-grants")], "the account's changes stay");
    assert!(stand.audit(&format!("agentId={id}")).iter().all(|event| event["kind"] == "check"), "the newest are the checks");
}

/// Issue #358: far past the checks' ceiling every operation outcome stays, operations evict only older operations, refusals
/// evict no operation, and a change of the account evicts none of the three kinds.
#[test]
fn checks_far_past_their_ceiling_keep_every_operation_and_operations_evict_only_operations() {
    let stand = Stand::new("agent-run-check-ceiling");
    let (id, token) = stand.agent(start_grants());
    let agent = stand.app.agent_access.identify(&format!("Bearer {token}"), 1_000).unwrap().unwrap();
    let journal = |range: std::ops::Range<usize>| {
        stand
            .app
            .agent_access
            .with_current(&agent, 1_000, |call| {
                for n in range {
                    call.journal(&format!("op-{n}"), "assemblies.start", json!({"draftId": "d"}), "accepted", None);
                }
                Ok(())
            })
            .unwrap()
            .unwrap();
    };
    let request = AgentRequest::read(&placement("assemblies.start", json!(["GPU-a"]))).unwrap();
    let checks = |times: usize| {
        for _ in 0..times {
            stand.app.agent_access.check(&agent, &request, 1_000).unwrap().unwrap();
        }
    };
    journal(0..10);
    checks(2_000);
    journal(10..20);
    checks(2_000);
    let all = stand.saved_audit();
    let count = |kind: &str| all.iter().filter(|event| event["kind"] == kind).count();
    assert_eq!((count("check"), count("operation")), (512, 20), "negative: 4000 checks evicted operation outcomes");
    assert_eq!(stand.audit("operationId=op-0").len(), 1, "the first operation stays through 4000 checks");

    journal(20..600);
    let all = stand.saved_audit();
    let count = |kind: &str| all.iter().filter(|event| event["kind"] == kind).count();
    assert_eq!((count("check"), count("operation")), (512, 512), "operations stop at their own ceiling and evict no check");
    assert!(stand.audit("operationId=op-87").is_empty(), "the oldest operations went first");
    assert_eq!(stand.audit("operationId=op-88").len(), 1);

    stand
        .app
        .agent_access
        .with_current(&agent, 1_000, |call| {
            for cell in 0..600 {
                call.refuse("assemblies.stop", json!({"cellId": format!("c{cell:08x}")}), "insufficient_scope");
            }
            Ok(())
        })
        .unwrap()
        .unwrap();
    let all = stand.saved_audit();
    let count = |kind: &str| all.iter().filter(|event| event["kind"] == kind).count();
    assert_eq!(
        (count("check"), count("operation"), count("refusal")),
        (512, 512, 512),
        "negative: refusals evicted another kind"
    );
    assert_eq!(stand.audit("operationId=op-88").len(), 1, "no refusal evicts an accepted operation");

    for _ in 0..3 {
        stand.regrant(&id, start_grants());
    }
    let all = stand.saved_audit();
    let count = |kind: &str| all.iter().filter(|event| event["kind"] == kind).count();
    assert_eq!(
        (count("check"), count("operation"), count("refusal")),
        (512, 512, 512),
        "negative: a change of the account evicted a request event"
    );
    assert_eq!(stand.audit("operationId=op-88").len(), 1, "the oldest kept operation stays through the account's changes");
    let managed = all.iter().filter(|event| event["actorKind"] == "admin").count();
    assert_eq!(managed, 6, "the account's changes stay, the three of its making and the three later grants");
    assert_eq!(all.len(), 3 * 512 + 6, "the journal holds at most 1536 request events and every account change");
}

#[test]
fn a_bound_draft_keeps_the_second_id_and_a_new_one_uses_the_first() {
    for bound in [false, true] {
        let stand = Stand::new("draft-engine-number");
        let (_, token) = stand.agent(json!([placement("drafts.prepare",json!([])),placement("assemblies.start",json!([])),
            {"action":"params.read","target":{"groupId":"tabContext"}}]));
        let first = stand.app.admin.saving(|doc| {
            let first = crate::domain::engine_ids::EngineIds::first_of_engine(doc, &stand.app.runners, "llama-server")
                .unwrap()
                .unwrap()
                .number;
            let ids = doc.get_mut("engineIds").unwrap();
            ids["ids"]
                .as_array_mut()
                .unwrap()
                .push(json!({"number":"E999","engine":"llama-server","version":{"kind":"package"},"place":999}));
            ids["next"] = json!(1000);
            let alias = &mut doc.get_mut("paramEntries").unwrap()["context"];
            alias["commands"]["E999"] = json!({"words":["--second-window","{v}"]});
            first
        });
        let body = json!({"hostId":"box","engineId":"llama-server","modelId":MODEL,"gpuUuids":[],"values":{"context":"16384"}});
        let (status, saved) = stand.post(&token, "/api/agent/drafts/save", body);
        assert_eq!(status, 200, "{saved}");
        let draft = saved["draft"]["id"].as_str().unwrap();
        let revision = saved["draft"]["revision"].as_u64().unwrap();
        if bound {
            stand.app.admin.saving(|doc| {
                crate::domain::agent_assembly::AgentDrafts::assign_cell(doc, draft, "c000000ff");
                Topology::of(doc).put_slot(
                    "c000000ff",
                    json!({"id":"c000000ff","engineId":"E999","hostId":"box","config":{"MODEL_FILE":MODEL,"CTX_SIZE":"8192"}}),
                );
            });
        }
        let (_, started) = stand.post(&token, "/api/agent/cells/start", start(draft, revision, "bound"));
        let cell = started["operation"]["cellId"].as_str().unwrap_or_else(|| panic!("{started}"));
        let slot = stand.app.admin.change(|doc| Topology::of(doc).slot(cell));
        let expected = if bound { "E999" } else { &first };
        assert_eq!(slot["engineId"], expected, "{started}");
        let view = stand.app.admin.read(|doc| crate::domain::engine_ids::EngineIds::slot_config(doc, &stand.app.runners, &slot));
        assert_eq!(view["roleWords"]["context"], "16384");
        assert_eq!(slot["values"]["context"], "16384");
    }
}

/// #721: an agent drafts and starts an assembly on an engine the caravan's code does not describe, where its engine ID keeps its own
/// start line — the path the build window takes. Until another agent reads the line's adapter, the plan says why in the window's words
/// (`engine_line_refused`, `unreviewed`) and nothing starts; read, the start goes by the line, its adapter handed to the scout.
#[test]
fn an_agent_drafts_and_starts_an_assembly_on_an_engine_id_with_its_own_line() {
    use crate::domain::author::Author;
    use crate::domain::engine_ids::EngineIds;
    use crate::fleet::adapter_assets::AdapterAssets;
    let stand = Stand::new("agent-run-own-line");
    let runners = &stand.app.runners;
    let line = json!({"command": "bash {adapter}/run.sh --host {host} --port {port} --model {model}", "health": "/model-up"});
    let number = stand.app.admin.saving(|doc| {
        let made = EngineIds::put(
            doc,
            runners,
            &json!({"engine": "lineengine", "version": {"kind": "exact", "value": "v1.0"}, "launch": line}),
        );
        made.unwrap()["engineId"]["number"].as_str().unwrap().to_string()
    });
    let store = AdapterAssets::of(&stand.app).store();
    let file = json!({"name": "run.sh", "content": "#!/bin/sh\nexit 0\n", "executable": true});
    stand.app.admin.saving(|doc| {
        let saved = json!({"number": number, "files": [file]});
        EngineIds::adapter_save(doc, runners, &store, &saved, &Author::Agent { id: "a1", name: "Writer" }, 1_000).unwrap();
    });
    let target = json!({"hostId": "box", "engineId": "lineengine", "modelId": MODEL, "gpuUuids": ["GPU-a"]});
    let (_, token) =
        stand.agent(json!([{"action": "drafts.prepare", "target": target}, {"action": "assemblies.start", "target": target}]));

    let (status, planned) = stand.post(&token, "/api/agent/drafts/preview", target.clone());
    assert_eq!(status, 200, "no \"Unknown engine\": {planned}");
    assert_eq!(
        planned["reasons"],
        json!([{"code": "engine_line_refused", "engineId": number, "refusal": "unreviewed"}]),
        "{planned}"
    );
    let (status, saved) = stand.post(&token, "/api/agent/drafts/save", target.clone());
    assert_eq!(status, 200, "{saved}");
    let (draft, revision) = (saved["draft"]["id"].as_str().unwrap().to_string(), saved["draft"]["revision"].as_u64().unwrap());
    let (status, refused) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "unread"));
    assert_eq!((status, refused["code"].clone()), (409, json!("plan_unavailable")), "negative: an unread adapter starts nothing");
    assert_eq!(stand.scout.book().starts, 0, "{refused}");

    stand.app.admin.saving(|doc| {
        let read = crate::tests::ReviewMark::of(doc, runners, &number);
        EngineIds::adapter_review(doc, runners, &read, &Author::Agent { id: "a2", name: "Reviewer" }, 1_001).unwrap();
    });
    let (status, started) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "read"));
    assert_eq!(status, 200, "{started}");
    let sent = stand.scout.book().sent.first().cloned().unwrap();
    let shell = sent["shellLine"].as_str().unwrap();
    assert!(shell.contains("/run.sh"), "the start goes by the line: {sent}");
    assert!(shell.contains("; export CUDA_DEVICE_ORDER=\"PCI_BUS_ID\"; "), "its cards numbered as the board's (#762): {sent}");
    assert_eq!(sent["adapterAssets"]["engineId"], json!(number), "{sent}");
    stand.check_health_wait(&token, &started["operation"], &number);
}

impl Stand {
    /// Even a working chat can return 404 at the health address. The scout keeps saying loading until a 2xx answer.
    fn check_health_wait(&self, token: &str, op: &Value, number: &str) {
        use crate::fleet::on_demand::OnDemandSwitch;
        let seconds = OnDemandSwitch::START_LIMIT as u64;
        let read = |after, loading| {
            self.clock.pass(after);
            self.report(&[json!({"id": op["cellId"], "phase": "running", "running": true, "loading": loading})]);
            let (status, answer) = self.operation(token, op["id"].as_str().unwrap());
            assert_eq!(status, 200, "{answer}");
            assert_eq!(answer["operation"]["state"], "handed", "{answer}");
            answer
        };
        for after in [5, seconds - 5] {
            let wait = read(after, true);
            assert_eq!(wait["ready"], false);
            assert_eq!(wait["assembly"]["state"], "starting");
            assert!(!wait.to_string().contains("/model-up"), "an operation does not publish the address");
            assert_eq!(
                wait["assembly"]["error"],
                format!("engine ID {number}: waiting for its health address to answer"),
                "{wait}"
            );
        }
        let late = read(1, true);
        assert_eq!(late["ready"], false);
        assert_eq!(late["assembly"]["state"], "failed", "{late}");
        assert!(!late.to_string().contains("/model-up"));
        let why = format!("engine ID {number} did not answer at its health address in {} min", seconds / 60);
        assert_eq!(late["assembly"]["error"], why);
        let ready = read(1, false);
        assert_eq!(ready["ready"], true, "{ready}");
        assert_eq!(ready["assembly"]["state"], "ready");
        assert!(ready["assembly"]["error"].is_null());
    }
}

/// #721, the review of !1202: an agent's assembly on an engine ID whose own line takes the commands of the aliases (`{commands}`, as
/// PolyStrata's E34): the draft keeps the agent's value, the start saves the assembly with it on that ID, the stored value read again is
/// the same, and the line the scout is sent carries its words.
#[test]
fn an_agent_saves_an_assembly_on_an_engine_id_whose_line_takes_the_commands_and_reads_its_value_again() {
    use crate::domain::author::Author;
    use crate::domain::engine_ids::EngineIds;
    use crate::fleet::adapter_assets::AdapterAssets;
    let stand = Stand::new("agent-run-own-line-commands");
    let runners = &stand.app.runners;
    let line = json!({"command": "bash {adapter}/run.sh --host {host} --port {port} --model {model} -- {commands}", "health": "/health"});
    let number = stand.app.admin.saving(|doc| {
        let said = json!({"engine": "lineengine", "version": {"kind": "exact", "value": "v1.0"}, "launch": line});
        let number = EngineIds::put(doc, runners, &said).unwrap()["engineId"]["number"].as_str().unwrap().to_string();
        doc.get_mut("paramEntries").unwrap()["context"]["commands"][number.as_str()] = json!({"words": ["--ctx-size", "{v}"]});
        number
    });
    let store = AdapterAssets::of(&stand.app).store();
    let file = json!({"name": "run.sh", "content": "#!/bin/sh\nexit 0\n", "executable": true});
    stand.app.admin.saving(|doc| {
        let saved = json!({"number": number, "files": [file]});
        EngineIds::adapter_save(doc, runners, &store, &saved, &Author::Agent { id: "a1", name: "Writer" }, 1_000).unwrap();
        let read = crate::tests::ReviewMark::of(doc, runners, &number);
        EngineIds::adapter_review(doc, runners, &read, &Author::Agent { id: "a2", name: "Reviewer" }, 1_001).unwrap();
    });
    let target = json!({"hostId": "box", "engineId": "lineengine", "modelId": MODEL, "gpuUuids": ["GPU-a"]});
    let grants = json!([{"action": "drafts.prepare", "target": target}, {"action": "assemblies.start", "target": target},
        {"action": "params.read", "target": {"groupId": "tabContext"}}]);
    let (_, token) = stand.agent(grants);

    let mut asked = target.clone();
    asked["values"] = json!({"context": "16384"});
    let (status, saved) = stand.post(&token, "/api/agent/drafts/save", asked);
    assert_eq!(
        (status, saved["draft"]["values"]["context"].clone()),
        (200, json!("16384")),
        "the draft keeps the value: {saved}"
    );
    let (draft, revision) = (saved["draft"]["id"].as_str().unwrap().to_string(), saved["draft"]["revision"].as_u64().unwrap());
    let (status, started) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "commands"));
    assert_eq!(status, 200, "{started}");
    let cell = started["operation"]["cellId"].as_str().unwrap_or_else(|| panic!("{started}")).to_string();
    let slot = stand.app.admin.change(|doc| Topology::of(doc).slot(&cell));
    assert_eq!((&slot["engineId"], &slot["values"]["context"]), (&json!(number), &json!("16384")), "the stored assembly: {slot}");
    let view = stand.app.admin.read(|doc| EngineIds::slot_config(doc, runners, &slot));
    assert_eq!(view["roleWords"]["context"], json!("16384"), "the value read again: {view:?}");
    let sent = stand.scout.book().sent.first().cloned().unwrap();
    let shell = sent["shellLine"].as_str().unwrap();
    assert!(shell.contains("/run.sh") && shell.contains("--ctx-size 16384"), "the line carries the words of the value: {sent}");
}

/// #721: an engine ID of its own line for an engine the caravan's code does not describe takes the files of the weight formats it
/// declares (#719 step 4), for an agent as for the build window (`OwnLine.formatWhy` of the page): a draft of a file of another format says
/// why (`engine_id_format`), and its start would be refused by it; an ID that declares the file's format, or none, takes it.
#[test]
fn an_agent_draft_on_an_engine_id_with_its_own_line_takes_the_files_of_its_weight_formats() {
    use crate::domain::author::Author;
    use crate::domain::engine_ids::EngineIds;
    use crate::fleet::adapter_assets::AdapterAssets;
    let stand = Stand::new("agent-run-own-line-formats");
    let runners = &stand.app.runners;
    let line = json!({"command": "bash {adapter}/run.sh --host {host} --port {port} --model {model}", "health": "/health"});
    let number = stand.app.admin.saving(|doc| {
        let said = json!({"engine": "lineengine", "version": {"kind": "exact", "value": "v1.0"}, "launch": line, "weightFormats": ["strata"]});
        EngineIds::put(doc, runners, &said).unwrap()["engineId"]["number"].as_str().unwrap().to_string()
    });
    let store = AdapterAssets::of(&stand.app).store();
    let file = json!({"name": "run.sh", "content": "#!/bin/sh\nexit 0\n", "executable": true});
    stand.app.admin.saving(|doc| {
        let saved = json!({"number": number, "files": [file]});
        EngineIds::adapter_save(doc, runners, &store, &saved, &Author::Agent { id: "a1", name: "Writer" }, 1_000).unwrap();
    });
    stand.app.admin.saving(|doc| {
        let read = crate::tests::ReviewMark::of(doc, runners, &number);
        EngineIds::adapter_review(doc, runners, &read, &Author::Agent { id: "a2", name: "Reviewer" }, 1_001).unwrap();
    });
    let target = json!({"hostId": "box", "engineId": "lineengine", "modelId": MODEL, "gpuUuids": ["GPU-a"]});
    let (_, token) = stand.agent(json!([{"action": "drafts.prepare", "target": target}]));

    let (status, planned) = stand.post(&token, "/api/agent/drafts/preview", target.clone());
    assert_eq!(status, 200, "{planned}");
    assert_eq!(
        planned["reasons"],
        json!([{"code": "engine_id_format", "engineId": number, "formats": ["strata"], "format": "gguf"}]),
        "negative: a GGUF on an engine ID of .strata files: {planned}"
    );
    for formats in [json!(["gguf", "strata"]), json!([])] {
        stand.app.admin.saving(|doc| EngineIds::put(doc, runners, &json!({"number": number, "weightFormats": formats})).unwrap());
        let (status, planned) = stand.post(&token, "/api/agent/drafts/preview", target.clone());
        assert_eq!((status, planned["reasons"].clone()), (200, json!([])), "formats {formats}: {planned}");
    }
}

/// The wait begins with the process, even after a long download or a restart of a build that was ready before.
#[test]
fn a_new_process_gets_its_own_time_to_load_on_an_old_operation() {
    use crate::fleet::on_demand::OnDemandSwitch;
    let stand = Stand::new("agent-new-process");
    let (_, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    let (_, start) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "k"));
    let op = &start["operation"];
    let handed = op["handedAt"].as_i64().unwrap();
    let seconds = OnDemandSwitch::START_LIMIT as u64;
    let read = |after, phase: &str, loading, began: i64| {
        stand.clock.pass(after);
        stand.report(&[json!({"id": op["cellId"], "phase": phase, "running": phase == "running",
            "loading": loading, "startedAt": began})]);
        let (_, answer) = stand.operation(&token, op["id"].as_str().unwrap());
        assert_eq!(answer["operation"]["state"], "handed", "{answer}");
        answer["assembly"]["state"].clone()
    };
    assert_eq!(read(1, "running", true, handed - seconds as i64), "starting", "a process older than the handover");
    assert_eq!(read(seconds, "downloading", false, handed), "starting");
    let first = stand.app.now_whole();
    assert_eq!(read(1, "running", true, first), "starting", "the copy took longer than the health deadline");
    assert_eq!(read(1, "running", false, first), "ready");
    // The handover is already older than the deadline. The restart must get its own full wait.
    let next = stand.app.now_whole();
    assert_eq!(read(7, "running", true, next), "starting", "the operator restarted the build");
    assert_eq!(read(seconds - 7, "running", true, next), "starting");
    assert_eq!(read(1, "running", true, next), "failed");
    assert_eq!(read(1, "running", false, next), "ready");
}

/// A lost answer is reconciled from the running process. Its pending health check survives another read (#772).
#[test]
fn a_lost_answer_of_a_run_that_still_loads_is_not_ready() {
    let stand = Stand::new("agent-run-lost-loading");
    let (_, token) = stand.agent(start_grants());
    let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
    {
        let mut book = stand.scout.book();
        book.start = "lost";
        book.state = false;
    }
    let (_, lost) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "k"));
    assert_eq!(lost["operation"]["state"], "reconciling");
    let op = lost["operation"]["id"].as_str().unwrap().to_string();
    {
        let mut book = stand.scout.book();
        book.state = true;
        for node in &mut book.nodes {
            node["running"] = json!(true);
            node["phase"] = json!("running");
            node["loading"] = json!(true);
        }
    }
    let (_, read) = stand.operation(&token, &op);
    assert_eq!(read["operation"]["state"], "handed", "{read}");
    let (_, again) = stand.operation(&token, &op);
    assert_eq!((read["ready"].clone(), again["ready"].clone()), (json!(false), json!(false)), "the model still loads: {read}");
    assert_eq!(again["operation"]["scout"]["loading"], true);
    assert_eq!(again["assembly"]["source"], "scout");
    assert!(again["assembly"]["error"].as_str().unwrap().contains("waiting for its health address to answer"));
    assert!(!again.to_string().contains("/health"));
    stand.clock.pass(1);
    let cell = &again["operation"]["cellId"];
    stand.report(&[json!({"id": cell, "running": true, "phase": "running"})]);
    assert_eq!(stand.operation(&token, &op).1["ready"], true, "a new report supersedes the recovered state");
}

impl Stand {
    /// An agent's start that the machine took: its token, its operation's ID and its cell.
    fn taken(&self) -> (String, String, String) {
        let (_, token) = self.agent(start_grants());
        let (draft, revision) = self.draft(&token, json!(["GPU-a"]));
        let (_, started) = self.post(&token, "/api/agent/cells/start", start(&draft, revision, "k"));
        let said = |key: &str| started["operation"][key].as_str().unwrap().to_string();
        (token, said("id"), said("cellId"))
    }

    /// The assembly of operation `op`, read `after` seconds with a new report of these nodes.
    fn heard(&self, token: &str, op: &str, after: u64, nodes: &[Value]) -> Value {
        self.clock.pass(after);
        self.report(nodes);
        let (status, answer) = self.operation(token, op);
        assert_eq!((status, answer["operation"]["state"].clone()), (200, json!("handed")), "{answer}");
        assert_eq!(answer["ready"], json!(answer["assembly"]["state"] == "ready"), "{answer}");
        answer["assembly"].clone()
    }
}

/// #793: a person or a group stopped an assembly that an agent started. The answer says so in words, and it says nothing of the kind by a report that may
/// have set out before the start.
#[test]
fn an_agent_is_told_that_its_assembly_was_stopped_after_its_start() {
    let stand = Stand::new("agent-run-stopped");
    let (token, op, cell) = stand.taken();
    let other = json!({"id": "c0000000a", "running": true, "phase": "running"});
    let mine = |phase: &str| json!({"id": cell, "running": phase == "running", "phase": phase});

    let early = stand.heard(&token, &op, 5, std::slice::from_ref(&other));
    assert_eq!(
        (early["state"].clone(), early["source"].clone()),
        (json!("starting"), json!("scout")),
        "a report gathered before the start: {early}"
    );
    let stands = json!({"id": cell, "running": false, "phase": null, "lastError": null});
    for nodes in [vec![other.clone(), stands], vec![other.clone()], vec![]] {
        let stopped = stand.heard(&token, &op, 11, &nodes);
        assert_eq!((stopped["state"].clone(), stopped["source"].clone()), (json!("stopped"), json!("report")), "{stopped}");
        let words = stopped["error"].as_str().unwrap();
        assert!(
            words.starts_with("engine ID ") && words.contains(" does not run: a person or its on-demand group stopped it"),
            "{words}"
        );
    }
    // Started again by a person: the same operation says what the assembly does now.
    let again = stand.heard(&token, &op, 11, &[other.clone(), mine("resolving")]);
    assert_eq!((again["state"].clone(), again["error"].clone()), (json!("starting"), Value::Null), "{again}");
    assert_eq!(stand.heard(&token, &op, 11, &[other, mine("running")])["state"], "ready");

    stand.clock.pass(3_600);
    let (_, silent) = stand.operation(&token, &op);
    assert_eq!(
        (silent["assembly"]["state"].clone(), silent["assembly"]["error"].clone()),
        (json!("unknown"), Value::Null),
        "negative: a machine nobody hears says no stop: {silent}"
    );
}

/// #793: the machine starts a fallen assembly again 10 s later. An agent hears that it is on its way and why it fell, and «failed» once its machine leaves it.
#[test]
fn an_agent_waits_for_the_start_a_machine_owes_a_fallen_assembly() {
    let stand = Stand::new("agent-run-fell");
    let (token, op, cell) = stand.taken();
    let other = json!({"id": "c0000000a", "running": true, "phase": "running"});
    let fell = |note: Value| {
        let mut node = json!({"id": cell, "running": false, "phase": "error", "lastError": "out of memory"});
        node.as_object_mut().unwrap().extend(note.as_object().unwrap().clone());
        [other.clone(), node]
    };
    // The watchdog has not looked yet, then it says which start it owes. A machine may say no reason of a fall.
    let owes = json!({"crashed": true, "crash": {"count": 1, "failedInRow": 1, "retryTry": 2}});
    let unsaid = json!({"crashed": true, "lastError": null});
    for (note, fell_of) in [(json!({"crashed": true}), "fell: out of memory"), (owes, "fell: out of memory"), (unsaid, "fell")] {
        let owed = stand.heard(&token, &op, 2, &fell(note));
        assert_eq!((owed["state"].clone(), owed["phase"].clone()), (json!("starting"), json!("error")), "{owed}");
        let words = owed["error"].as_str().unwrap();
        assert!(
            words.starts_with("engine ID ") && words.ends_with(&format!(" {fell_of}; its machine starts it again by itself")),
            "{words}"
        );
    }
    let up = json!({"id": cell, "running": true, "phase": "running", "crash": {"count": 1, "failedInRow": 1}});
    assert_eq!(stand.heard(&token, &op, 12, &[other.clone(), up])["state"], "ready", "its second start took");
    let left = json!({"crashed": true, "crash": {"count": 3, "failedInRow": 3, "gaveUp": true}});
    let down = stand.heard(&token, &op, 12, &fell(left));
    assert_eq!(
        (down["state"].clone(), down["error"].clone()),
        (json!("failed"), json!("out of memory")),
        "its machine leaves it down: {down}"
    );
    let refused = stand.heard(&token, &op, 12, &fell(json!({})));
    assert_eq!(refused["state"], "failed", "negative: a start that came to no process is owed nothing: {refused}");
}

/// #793: the answer to a start was lost, and the model fell before the machine was asked what it does. The start was taken: its machine brings it up again,
/// and the agent hears so before the machine's next report too.
#[test]
fn a_lost_start_that_fell_and_is_owed_another_was_handed() {
    let fell = |ruled: Value| {
        let mut note = json!({"count": 1, "reason": "out of memory", "tail": "the end of the log"});
        note.as_object_mut().unwrap().extend(ruled.as_object().unwrap().clone());
        note
    };
    for (note, state, doing, words) in [
        (fell(json!({"retryTry": 2})), "handed", "starting", "out of memory; its machine starts it again by itself"),
        (fell(json!({"gaveUp": true})), "failed", "failed", "out of memory"),
    ] {
        let stand = Stand::new("agent-run-lost-fell");
        let (_, token) = stand.agent(start_grants());
        let (draft, revision) = stand.draft(&token, json!(["GPU-a"]));
        {
            let mut book = stand.scout.book();
            book.start = "lost";
            book.state = false;
        }
        let (_, lost) = stand.post(&token, "/api/agent/cells/start", start(&draft, revision, "k"));
        assert_eq!(lost["operation"]["state"], "reconciling", "{lost}");
        {
            let mut book = stand.scout.book();
            book.state = true;
            for node in &mut book.nodes {
                node["phase"] = json!("error");
                node["lastError"] = json!("out of memory");
                node["crash"] = note.clone();
            }
        }
        let (_, read) = stand.operation(&token, lost["operation"]["id"].as_str().unwrap());
        assert_eq!(read["operation"]["state"], state, "{read}");
        let live = &read["assembly"];
        assert_eq!(
            (live["state"].clone(), live["source"].clone()),
            (json!(doing), json!("scout")),
            "before its machine's next report: {read}"
        );
        assert!(live["error"].as_str().unwrap().ends_with(words), "{live}");
        assert!(!read.to_string().contains("the end of the log"), "the log of the fall is no agent's to read here: {read}");
        assert_eq!(stand.scout.book().starts, 1, "asked, and never started twice");
    }
}
