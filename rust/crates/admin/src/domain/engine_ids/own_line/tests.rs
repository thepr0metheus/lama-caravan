//! Tests of issue #721: a build on an engine ID that starts by its own line (#719) for an engine the registry has no row of — what the
//! build window reads of such an ID, and the start that answers with the same reason.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use crate::app::App;
use crate::domain::aliases::Aliases;
use crate::domain::assembly::AssemblyFields;
use crate::domain::author::Author;
use crate::domain::engine_ids::EngineIds;
use crate::domain::param_entries::ParamEntries;
use crate::domain::runner::LINKED_SERVE;
use crate::fleet::adapter_assets::AdapterAssets;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::cell_talk::CellTalk;
use crate::fleet::on_demand::OnDemandGroups;
use crate::fleet::reports::FleetReads;
use crate::fleet::server_cells::{PeakKeep, RunMeasure};
use crate::fleet::start::ScoutStart;
use crate::routes::AllRoutes;
use crate::store::topology::Topology;
use crate::tests::{HandClock, OwnerAliases, PinsHeld, StandIn, TestApp, TestFolder};
use crate::topology::server::TopologyServer;
use crate::web::server::ServedOnce;
use rules::Coerce;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The engine of the tests: a folder of an engine no registry row describes, as PolyStrata's on the live caravan (E34, 20.12.2026).
const ENGINE: &str = "lineengine";

/// PolyStrata's line on the live caravan (#721, note 20716): its adapter, its version's folder, the model, the commands of its aliases.
const LINE: &str = "bash {adapter}/run.sh {home} --host {host} --port {port} --model {model} -- {commands} {extra}";

/// The fields the runner of the line keeps each role in, as a registry row tells them (`roleFields`): the window's alone, `CTX_SIZE`, for
/// an engine the caravan's code does not describe (`UnknownRunner`). The plan of the machine's map places a build on the line by them (the
/// review of !1202, finding 1).
fn line_role_fields() -> Value {
    json!({"context": ["CTX_SIZE"]})
}

/// A machine `box` whose scout takes adapters (2.77.0), and an engine ID of `ENGINE` with `line`: its number.
fn engine_id(app: &App, line: &str) -> String {
    app.admin.saving(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), json!({"name": "Box", "scoutVersion": "2.77.0", "gpus": []}));
        let made = EngineIds::put(
            doc,
            &app.runners,
            &json!({"engine": ENGINE, "version": {"kind": "exact", "value": "v1.0"}, "launch": {"command": line, "health": "/health"}}),
        )
        .unwrap();
        made["engineId"]["number"].as_str().unwrap().to_string()
    })
}

/// The first revision of the adapter of engine ID `number`, saved by one agent; read and marked by another when `reviewed`.
fn adapter(app: &App, number: &str, reviewed: bool) {
    let store = AdapterAssets::of(app).store();
    app.admin.saving(|doc| {
        let file = json!({"name": "run.sh", "content": "#!/bin/sh\nexit 0\n", "executable": true});
        EngineIds::adapter_save(
            doc,
            &app.runners,
            &store,
            &json!({"number": number, "files": [file]}),
            &Author::Agent { id: "a1", name: "Writer" },
            5000,
        )
        .unwrap();
    });
    if reviewed {
        review(app, number);
    }
}

/// The first revision of the adapter of engine ID `number`, read and marked by another agent than its writer.
fn review(app: &App, number: &str) {
    app.admin.saving(|doc| {
        let read = crate::tests::ReviewMark::of(doc, &app.runners, number);
        EngineIds::adapter_review(doc, &app.runners, &read, &Author::Agent { id: "a2", name: "Reviewer" }, 5001).unwrap();
    });
}

/// The row of engine ID `number` as the build window reads it (`GET /api/aliases`).
fn form_row(app: &App, number: &str) -> Value {
    let listed = app.admin.read(|doc| Aliases::list(doc, &app.runners)).unwrap();
    listed["engineIds"].as_array().unwrap().iter().find(|row| row["number"] == json!(number)).cloned().unwrap()
}

/// What a start of a build on engine ID `number` answers before the scout is asked: its refusal, or "starts".
fn start(app: &App, number: &str) -> String {
    let body = json!({"hostId": "box", "cellId": "c22199", "engineId": number, "modelPath": "Org/M-GGUF/Q4_K_M/m.gguf", "config": {"RUNNER": ENGINE}});
    match ScoutStart::of(app).payload(&body) {
        Ok(_) => "starts".to_string(),
        Err(refused) => format!("{} {}", refused.status, refused.message),
    }
}

#[test]
fn the_build_window_reads_of_an_engine_id_with_its_own_line_that_it_starts_by_it_and_why_not_yet() {
    let folder = TestFolder::new("own-line-form-row");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let number = engine_id(&app, LINE);
    assert!(!app.runners.knows(ENGINE), "the registry has no row of the engine: it starts by its engine ID's line alone");

    // The line names its adapter, and none is kept: the start refuses, and the window reads the same reason.
    let row = form_row(&app, &number);
    assert_eq!(
        row["ownLine"],
        json!({"refusal": "noAdapter", "modelField": "MODEL_FILE", "roleFields": line_role_fields()}),
        "{row}"
    );
    assert!(start(&app, &number).starts_with("409 "), "the start refuses it as the window says: {}", start(&app, &number));
    assert!(start(&app, &number).contains("no adapter is attached"), "{}", start(&app, &number));

    // An adapter nobody else read: refused by the start with 409, said by the window.
    adapter(&app, &number, false);
    assert_eq!(form_row(&app, &number)["ownLine"]["refusal"], json!("unreviewed"));
    assert_eq!(start(&app, &number), format!("409 {}", AdapterAssets::UNREVIEWED_MSG));

    // Read and marked by another agent: the window opens the card, and the start goes by the line.
    review(&app, &number);
    let row = form_row(&app, &number);
    assert_eq!(row["ownLine"], json!({"refusal": null, "modelField": "MODEL_FILE", "roleFields": line_role_fields()}), "{row}");
    assert_eq!(start(&app, &number), "starts");

    // Its line takes the commands of the aliases: a build on the ID keeps its values, as the start sends them (#651), and the fields
    // beside them its line and the caravan read.
    assert_eq!(row["fromCommands"], json!(true), "{row}");
    let kept: Vec<&str> = row["serviceFields"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    for field in ["RUNNER", "MODEL_FILE", "EXTRA_ARGS", "MODEL_NAME", "ENV", "LLAMA_MODELS_DIR"] {
        assert!(kept.contains(&field), "{field} is kept beside the values: {kept:?}");
    }
}

#[test]
fn an_engine_id_without_its_own_line_says_none_and_a_line_without_commands_keeps_fields() {
    let folder = TestFolder::new("own-line-negatives");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    // A line that takes no command of an alias and names no adapter: it starts now, and its builds keep their fields.
    let number = engine_id(&app, "{home}/bin/serve --host {host} --port {port} --model {model} {extra}");
    let row = form_row(&app, &number);
    assert_eq!(row["ownLine"], json!({"refusal": null, "modelField": "MODEL_FILE", "roleFields": line_role_fields()}), "{row}");
    assert_eq!(row["fromCommands"], json!(false), "negative: no {{commands}} in the line, no values: {row}");
    assert_eq!(row["serviceFields"], Value::Null, "{row}");
    // An engine ID of an engine the registry describes, with no line of its own: nothing said of a line, as before.
    let llama = app.admin.saving(|doc| {
        let made = EngineIds::put(doc, &app.runners, &json!({"engine": "llama-server"})).unwrap();
        made["engineId"]["number"].as_str().unwrap().to_string()
    });
    let row = form_row(&app, &llama);
    assert!(row.get("ownLine").is_none(), "negative: an ID with no line of its own says none: {row}");
}

/// The window's alias (`AliasRole::Context`) given command `words` on engine ID `number`: its ID.
fn context_on(app: &App, number: &str, words: &[&str]) -> String {
    app.admin.saving(|doc| {
        let entries = ParamEntries::section(doc, "paramEntries").unwrap();
        let record = entries.values_mut().find(|record| record["role"] == json!("context")).unwrap();
        record["commands"][number] = json!({"words": words});
        record["id"].as_str().unwrap().to_string()
    })
}

/// `POST path` of the caravan's routes, signed in as an administrator: the status line and the answer.
fn asked(app: &App, path: &str, body: &Value) -> (String, Value) {
    if app.auth.list_users().unwrap().is_empty() {
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
    }
    let cookie = format!("caravan_session={}", app.auth.create_session(1, "local", "test", app.now_whole()).unwrap());
    let body = body.to_string();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCookie: {cookie}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let response = ServedOnce::answer(app, &AllRoutes::table().unwrap(), &request).unwrap();
    let (head, answer) = response.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap_or_default().to_string(), serde_json::from_str::<Value>(answer).unwrap())
}

/// The window's path of a build on such an ID (#721 items 2 and 3), by the routes the window asks: the line block shows the ID's own
/// line with the words of the build's values; the save keeps the values on the ID, and the rule of one assembly (#724) finds the build
/// it saved; the start of the saved build goes by the line, its adapter handed to the scout, with no figure of memory asked first.
#[test]
fn the_window_shows_saves_and_starts_a_build_on_an_engine_id_with_its_own_line() {
    let folder = TestFolder::new("own-line-window-path");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    app.admin.saving(|doc| OwnerAliases::put(doc, &app.runners));
    let number = engine_id(&app, LINE);
    adapter(&app, &number, true);
    let context = context_on(&app, &number, &["--ctx-size", "{v}"]);
    let config = json!({"RUNNER": ENGINE, "MODEL_FILE": "Org/M-GGUF/Q4_K_M/m.gguf"});
    let values = json!({context.as_str(): "8192"});

    let (status, shown) = asked(
        &app,
        "/api/llama-command-preview",
        &json!({"config": config, "runnerCommand": true, "hostId": "box", "engineId": number, "values": values}),
    );
    let tokens: Vec<&str> = shown["tokens"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    assert!(status.contains("200") && shown["ok"] == json!(true), "{status}: {shown}");
    assert!(tokens.iter().any(|word| word.ends_with("/run.sh")), "the ID's own line: {tokens:?}");
    assert!(tokens.windows(2).any(|pair| pair == ["--ctx-size", "8192"]), "with the words of its values: {tokens:?}");

    let (status, saved) = asked(
        &app,
        "/api/topology/server-cell/save-config",
        &json!({"hostId": "box", "config": config, "engineId": number, "values": values}),
    );
    assert!(status.contains("200"), "the save keeps a build on the line with its values: {status}: {saved}");
    let cell = saved["cellId"].as_str().unwrap().to_string();
    let slot = app.admin.change(|doc| Topology::of(doc).slot(&cell));
    assert_eq!((&slot["engineId"], &slot["values"]), (&json!(number), &values), "{slot}");
    let (_, same) =
        asked(&app, "/api/topology/server-cell/same-assembly", &json!({"hostId": "box", "config": config, "values": values}));
    assert_eq!(same["cellId"], json!(cell), "the rule of one assembly finds it: {same}");

    let body = CellOps::of(&app).scout_start_body("box", &cell, &slot, true).unwrap();
    let payload = ScoutStart::of(&app).payload(&body).unwrap();
    let line = payload["shellLine"].as_str().unwrap();
    assert!(line.contains("/run.sh") && line.contains("--ctx-size 8192"), "the start goes by the line with its values: {line}");
    assert_eq!((&payload["adapterAssets"]["engineId"], &payload["healthPath"]), (&json!(number), &json!("/health")), "{payload}");
}

#[test]
fn a_kept_build_switches_to_an_engine_id_with_its_own_line() {
    let folder = TestFolder::new("kept-build-to-own-line");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    app.admin.saving(|doc| OwnerAliases::put(doc, &app.runners));
    let number = engine_id(&app, LINE);
    adapter(&app, &number, true);
    let context = context_on(&app, &number, &["--ctx-size", "{v}"]);
    let file = "Org/M-GGUF/Q4_K_M/m.gguf";
    let save = "/api/topology/server-cell/save-config";
    let first = json!({"hostId": "box", "config": {"RUNNER": "llama-server", "MODEL_FILE": file}, "values": {}});
    let (status, made) = asked(&app, save, &first);
    assert!(status.contains("200"), "{status}: {made}");
    let cell = made["cellId"].as_str().unwrap();
    let values = json!({context.as_str(): "8192"});
    let next = json!({"cellId": cell, "engineId": number, "config": {"RUNNER": ENGINE, "MODEL_FILE": file}, "values": values});
    let (status, changed) = asked(&app, save, &next);
    assert!(status.contains("200"), "{status}: {changed}");
    let slot = app.admin.change(|doc| Topology::of(doc).slot(cell));
    assert_eq!(slot["engineId"], number);
    assert_eq!(slot["values"], values);
    assert_eq!(slot["config"]["RUNNER"], ENGINE);
    assert_eq!(slot["config"]["MODEL_FILE"], file);
    let body = CellOps::of(&app).scout_start_body("box", cell, &slot, true).unwrap();
    let payload = ScoutStart::of(&app).payload(&body).unwrap();
    assert!(payload["shellLine"].as_str().unwrap().contains("--ctx-size 8192"));
}

/// The review of !1202, finding 2: the line of the Settings step, asked as the window asks it — the launch's config and values, the engine
/// ID the window picked, the machine it is built for — is the line of that ID, run from the folder of that ID's version on that machine:
/// of two IDs of one engine each its own. Either refusal of the line is said as the start says it, and the words of the build's values
/// stand in the line. Asked as the window asked before the review — no engine ID, no machine — the controller finds no line of an ID.
#[test]
fn the_settings_line_of_a_build_on_the_line_is_its_ids_line_from_the_folder_of_its_version_on_the_machine() {
    let folder = TestFolder::new("own-line-settings-line");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    app.admin.saving(|doc| OwnerAliases::put(doc, &app.runners));
    let first = engine_id(&app, LINE);
    let second = app.admin.saving(|doc| {
        let line =
            json!({"command": "{home}/serve --host {host} --port {port} --model {model} -- {commands}", "health": "/health"});
        let said = json!({"engine": ENGINE, "version": {"kind": "exact", "value": "v2.0"}, "launch": line});
        EngineIds::put(doc, &app.runners, &said).unwrap()["engineId"]["number"].as_str().unwrap().to_string()
    });
    app.admin.saving(|doc| {
        let installed =
            json!([{"engine": ENGINE, "version": "v2.0", "state": "installed", "path": "/srv/engines/lineengine/v2.0"}]);
        Topology::of(doc).hosts().get_mut("box").unwrap()["installedEngines"] = installed;
    });
    let context = context_on(&app, &second, &["--ctx-size", "{v}"]);
    let config = json!({"RUNNER": ENGINE, "MODEL_FILE": "Org/M-GGUF/Q4_K_M/m.gguf"});
    let line = |number: &str, values: &Value| {
        let body = json!({"config": config, "runnerCommand": true, "values": values, "engineId": number, "hostId": "box"});
        let (status, shown) = asked(&app, "/api/llama-command-preview", &body);
        let tokens: Vec<String> =
            shown["tokens"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        (status, shown, tokens)
    };

    let (status, shown, _) = line(&first, &json!({}));
    assert!(
        shown["ok"] == json!(false) && shown["error"].as_str().unwrap().contains("no adapter is attached"),
        "{status}: {shown}"
    );
    adapter(&app, &first, false);
    let (status, shown, _) = line(&first, &json!({}));
    assert_eq!(
        (shown["ok"].clone(), shown["error"].clone()),
        (json!(false), json!(AdapterAssets::UNREVIEWED_MSG)),
        "{status}: {shown}"
    );
    review(&app, &first);
    let (_, shown, tokens) = line(&first, &json!({}));
    assert!(tokens.iter().any(|word| word.ends_with("/run.sh")), "{shown}");
    assert!(
        tokens.contains(&"CARAVAN_ENGINE_HOME=~/engines/lineengine/v1.0".to_string()),
        "v1.0 is on no list of the machine: {tokens:?}"
    );

    let (_, shown, tokens) = line(&second, &json!({context.as_str(): "8192"}));
    assert!(
        tokens.contains(&"CARAVAN_ENGINE_HOME=/srv/engines/lineengine/v2.0".to_string()),
        "the folder the machine lists: {shown}"
    );
    assert!(
        tokens.contains(&"$CARAVAN_ENGINE_HOME/serve".to_string()),
        "the second ID's own line, run from that folder: {tokens:?}"
    );
    assert!(tokens.windows(2).any(|pair| pair == ["--ctx-size", "8192"]), "the words of its values: {tokens:?}");
    assert!(!tokens.iter().any(|word| word.ends_with("/run.sh")), "negative: not the first ID's line: {tokens:?}");

    let before = json!({"config": config, "runnerCommand": true, "values": {}});
    let (_, shown) = asked(&app, "/api/llama-command-preview", &before);
    let words = shown["tokens"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(" ");
    assert!(
        !words.contains("/run.sh") && !words.contains("/serve"),
        "negative: no engine ID, no machine — no line of an ID: {shown}"
    );
}

/// The review of !1202, finding 4: the board's row of a kept build on such an ID says the line's refusal now (`ownLine`, the window's
/// reading of the line, `OwnLine::form`) before any start is tried, and says none from the reading after the adapter is marked as read.
/// The last refused start (`startRefusal`) is another fact, history, untouched by it; a build with no line of its own has no `ownLine`.
#[test]
fn the_board_row_of_a_kept_build_on_the_line_says_its_refusal_now_until_the_adapter_is_read() {
    let folder = TestFolder::new("own-line-board-row");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let number = engine_id(&app, LINE);
    app.admin.saving(|doc| {
        let kept = json!({"hostId": "box", "engineId": number, "config": {"RUNNER": ENGINE, "MODEL_FILE": "Org/M-GGUF/Q4_K_M/m.gguf"}, "values": {}});
        Topology::of(doc).put_slot("c3f9a02b1", kept);
        Topology::of(doc).put_slot("c22001", json!({"hostId": "box", "config": {"RUNNER": "llama-server", "MODEL_FILE": "m.gguf"}}));
    });
    let row = |cell: &str| {
        let rows = TopologyServer::of(&app).state()["llamaServers"].clone();
        rows.as_array().unwrap().iter().find(|row| row["cellId"] == json!(cell)).cloned().unwrap()
    };
    let said = || {
        let kept = row("c3f9a02b1");
        (kept["ownLine"]["refusal"].clone(), kept["startRefusal"].clone())
    };
    assert_eq!(said(), (json!("noAdapter"), Value::Null), "before any start: {}", row("c3f9a02b1"));
    adapter(&app, &number, false);
    assert_eq!(said(), (json!("unreviewed"), Value::Null), "{}", row("c3f9a02b1"));
    review(&app, &number);
    assert_eq!(said(), (Value::Null, Value::Null), "{}", row("c3f9a02b1"));
    assert_eq!(
        row("c3f9a02b1")["ownLine"],
        json!({"refusal": null, "modelField": "MODEL_FILE", "roleFields": line_role_fields()})
    );
    assert!(row("c22001").get("ownLine").is_none(), "negative: a build with no line of its own: {}", row("c22001"));
}

/// The model of a kept build on the line, a file of the library.
const MODEL: &str = "Org/M-GGUF/Q4_K_M/m.gguf";
/// The kept build on the line the group tests take into a group.
const CELL: &str = "c3f9a02b1";

/// A scout of `box` as a real one answers the ask of a group's copies (`Cells::hold_shelf`): its SSD cache takes them when the ask says
/// that shelf (`workFolder`), and its model cache refuses them in the scout's own words (`CacheKeeper::group_destination`). It keeps every
/// request it heard, its body with it.
fn shelf_scout() -> StandIn {
    StandIn::scout("box", |request| {
        let asked: Value =
            request.split_once("\r\n\r\n").and_then(|(_, body)| serde_json::from_str(body).ok()).unwrap_or(Value::Null);
        let (status, said) = if asked["workFolder"] == json!(true) {
            ("200 OK", json!({"ok": true, "cellId": asked["cellId"], "needBytes": 0, "files": 1}))
        } else {
            let words =
                "the model cache keeps no copies for an on-demand group: an assembly of a group lives on the fast disk, not here";
            ("409 Conflict", json!({"ok": false, "error": words}))
        };
        StandIn::answer(status, "Content-Type: application/json\r\n", said.to_string().as_bytes())
    })
}

/// The machine `box` as its scout reports it, the scout answering at `scout`: one card, its fast disk for the groups chosen as `chosen`
/// says, every engine's package installed (`PinsHeld`), and the kept build on the line running on the card where `running` says.
fn reported(app: &App, scout: &StandIn, chosen: bool, running: bool) {
    let card = json!({"index": 0, "uuid": "GPU-0", "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": 32_607});
    let (nodes, apps) = if running {
        (
            json!([{"id": CELL, "running": true, "phase": "running", "pid": 41, "pids": [41]}]),
            json!([{"gpuUuid": "GPU-0", "pid": 41, "usedMiB": 9_000}]),
        )
    } else {
        (json!([]), json!([]))
    };
    let said = json!({"host": {"id": "box", "name": "Box"}, "scoutVersion": "2.80.0", "agentUrl": scout.address(), "gpus": [card],
        "modelCache": {"keep": 1, "work": {"dir": "/mnt/nvme", "chosen": chosen}}, "installedEngines": PinsHeld::list(&app.runners),
        "llamaNodes": nodes, "computeApps": apps});
    FleetReads::of(app).record(&said, false).unwrap();
}

/// The build of engine `runner` on engine ID `number` kept on `box` as `CELL`, its card named in its settings as a group asks of a build it
/// takes, and the body its start sends.
fn kept_build(app: &App, runner: &str, number: &str) -> Value {
    let config = json!({"RUNNER": runner, "MODEL_FILE": MODEL, "ENV": "CUDA_VISIBLE_DEVICES=0"});
    let slot = json!({"hostId": "box", "engineId": number, "config": config, "values": {}});
    app.admin.saving(|doc| Topology::of(doc).put_slot(CELL, slot));
    start_body(app)
}

/// The body that starts `CELL` as the document keeps it now.
fn start_body(app: &App) -> Value {
    let slot = app.admin.change(|doc| Topology::of(doc).slot(CELL));
    CellOps::of(app).scout_start_body("box", CELL, &slot, false).unwrap()
}

/// The body of the ask of a group's copies the scout heard, as JSON.
fn hold_asked(scout: &StandIn) -> Value {
    let asked = scout.asked();
    let hold =
        asked.iter().find(|request| request.starts_with("POST /api/llama-node/cache/work/hold ")).cloned().unwrap_or_default();
    hold.split_once("\r\n\r\n").and_then(|(_, body)| serde_json::from_str(body).ok()).unwrap_or(Value::Null)
}

/// The model that the scout of this test accepts for the group's shelf must be available in the library too.
fn available_model(app: &App) {
    let file = app.models_dir().join(MODEL);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, b"GGUF").unwrap();
}

/// An empty on-demand group of the card of `box`, whose list says the kept build on the line may join it: its id.
fn open_group(app: &App) -> String {
    available_model(app);
    let groups = OnDemandGroups::of(app);
    let made = groups.create(&json!({"hostId": "box", "cards": [0], "cellIds": []})).unwrap();
    let listed = groups.list("box").unwrap();
    let admits = listed["groups"][0]["admits"].as_array().unwrap();
    assert!(admits.iter().any(|row| row["cellId"] == json!(CELL) && row["may"] == json!(true)), "it may join: {listed}");
    made["group"]["id"].as_str().unwrap().to_string()
}

/// The answer of an add that took the assembly in: a refusal ends the test with its words.
fn added(app: &App, body: &Value) -> Value {
    let answer = OnDemandGroups::of(app).add(body).unwrap_or_else(|why| panic!("{} {}", why.status, why.message));
    let cells: Vec<&Value> = answer["group"]["cells"].as_array().unwrap().iter().map(|cell| &cell["cellId"]).collect();
    assert_eq!(cells, [&json!(CELL)], "the assembly is in the group: {answer}");
    answer
}

/// Issue #756: a build on an engine ID's own line keeps its files where every assembly of an on-demand group keeps them — on its machine's
/// SSD cache, said to the scout by `workFolder` — and nowhere else changes. Asked of a group's shelf, its start's payload says that shelf,
/// and is the payload of its start outside the group but for that word; where nobody chose the shelf, it is refused in the words every
/// assembly of a group hears. Outside a group it starts as it did, whether or not the shelf is chosen.
#[test]
fn a_build_on_its_own_line_keeps_its_files_on_the_fast_disk_as_an_assembly_of_a_group_and_starts_as_before_outside() {
    let folder = TestFolder::new("own-line-group-shelf");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let number = engine_id(&app, LINE);
    adapter(&app, &number, true);
    let scout = shelf_scout();
    reported(&app, &scout, true, false);
    let body = kept_build(&app, ENGINE, &number);

    let outside = ScoutStart::of(&app).payload(&body).unwrap();
    assert_eq!(outside.get("workFolder"), None, "outside a group: the start is as it was: {outside}");
    let inside = ScoutStart::of_group(&app, "g7").payload(&body).unwrap();
    assert_eq!(inside["workFolder"], json!(true), "asked of a group's shelf: the SSD cache: {inside}");
    let mut but_the_shelf = inside.clone();
    but_the_shelf.as_object_mut().unwrap().remove("workFolder");
    assert_eq!(but_the_shelf, outside, "and nothing else of the start changes");
    assert_eq!(inside["modelFiles"], json!([MODEL]), "the files the scout brings to that shelf: {inside}");
    let line = inside["command"].as_str().unwrap();
    assert!(
        line.contains(&format!("\"${{LLAMA_MODELS_DIR:-$HOME/llama-model-cache}}\"/{MODEL}")),
        "its line reads the model under the root the scout says, the folder the file came to: {line}"
    );

    reported(&app, &scout, false, false);
    let refused = ScoutStart::of_group(&app, "g7").payload(&body).unwrap_err();
    assert_eq!(refused.status, 409, "{}", refused.message);
    assert!(
        refused.message.contains("an assembly of the on-demand group g7 keeps its files on its machine's disk")
            && refused.message.contains("no folder is chosen for them on Box"),
        "the words every assembly of a group hears: {}",
        refused.message
    );
    let outside = ScoutStart::of(&app).payload(&body).unwrap();
    assert_eq!(outside.get("workFolder"), None, "negative: outside a group no shelf is asked for, chosen or not");
}

/// Issue #756, the live refusal: a build on an engine ID's own line, standing, dragged into a group. The list says it may join, and the add
/// takes it: its copies are asked of the machine's SSD cache with the payload its start carries (`workFolder`), and the scout takes them.
/// From then on each start of it from the group says that shelf. Before #756 the ask named no shelf, and the scout refused it with the words
/// of the model cache.
#[test]
fn a_standing_build_on_its_own_line_joins_a_group_and_its_starts_read_the_fast_disk() {
    let folder = TestFolder::new("own-line-group-join");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let number = engine_id(&app, LINE);
    adapter(&app, &number, true);
    let scout = shelf_scout();
    reported(&app, &scout, true, false);
    kept_build(&app, ENGINE, &number);
    let group = open_group(&app);

    let answer = added(&app, &json!({"groupId": group, "cellId": CELL}));
    assert_eq!(answer["copies"]["copies"][0]["asked"], json!(true), "its copies were asked of the machine: {answer}");
    let held = hold_asked(&scout);
    assert_eq!((&held["workFolder"], &held["modelFiles"]), (&json!(true), &json!([MODEL])), "of its SSD cache: {held}");
    let start = ScoutStart::of(&app).payload(&start_body(&app)).unwrap();
    assert_eq!(start["workFolder"], json!(true), "a start of it from the group reads that shelf: {start}");
}

/// Issue #756: what the list says of a build on an engine ID's own line before a transfer is what the add answers, where its machine has no
/// folder for a group's files too. The refusal is the controller's own, so the machine is asked nothing and keeps nothing.
#[test]
fn a_build_on_its_own_line_is_listed_as_the_add_answers_where_no_folder_is_chosen() {
    let folder = TestFolder::new("own-line-group-folder");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let number = engine_id(&app, LINE);
    adapter(&app, &number, true);
    let scout = shelf_scout();
    reported(&app, &scout, true, false);
    kept_build(&app, ENGINE, &number);
    let group = open_group(&app);

    reported(&app, &scout, false, false);
    let listed = OnDemandGroups::of(&app).list("box").unwrap()["groups"][0]["admits"][0].clone();
    let refused = OnDemandGroups::of(&app).add(&json!({"groupId": group, "cellId": CELL})).unwrap_err();
    assert!(refused.message.contains("no folder is chosen for them on Box"), "{}", refused.message);
    assert_eq!((refused.status, &listed["may"], &listed["error"]), (409, &json!(false), &json!(refused.message)), "{listed}");
    assert_eq!(scout.targets(), Vec::<String>::new(), "nothing was asked of the machine");
}

/// Issue #756, the other case: a build on an engine ID's own line that runs on the group's card is taken in with the group switched on
/// («Взять её в группу и включить», `switchOn`). It keeps running there as the group's own — nothing is stopped —, its copies are asked
/// of the SSD cache while it runs from the files it has, and its next start from the group reads the new shelf.
#[test]
fn a_running_build_on_its_own_line_is_taken_into_a_group_and_keeps_its_card() {
    let folder = TestFolder::new("own-line-group-take");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let number = engine_id(&app, LINE);
    adapter(&app, &number, true);
    let scout = shelf_scout();
    reported(&app, &scout, true, true);
    kept_build(&app, ENGINE, &number);
    let group = open_group(&app);

    let answer = added(&app, &json!({"groupId": group, "cellId": CELL, "switchOn": true}));
    assert_eq!(answer["group"]["on"], json!(true), "{answer}");
    assert_eq!(
        scout.targets(),
        ["/api/pairing", "/api/llama-node/cache/work/hold"],
        "its copies asked of the SSD cache, and nothing stopped"
    );
    assert_eq!(hold_asked(&scout)["workFolder"], json!(true), "{:?}", scout.asked());
    let start = ScoutStart::of(&app).payload(&start_body(&app)).unwrap();
    assert_eq!(start["workFolder"], json!(true), "its next start from the group reads that shelf: {start}");
}

/// Issue #756: an engine ID's own line on an engine the registry describes, whose runner keeps its files on the SSD cache at every start
/// (`work_folder`, Strata's). The line is the ID's own, not the runner's: outside a group the build reads the model cache as it did before
/// #756 — a move to the SSD cache would be a new copy of tens of gigabytes nobody asked for. In a group it keeps its files on the SSD
/// cache as every assembly of a group does, and a refusal there names the group, not the runner.
#[test]
fn an_own_line_on_an_engine_whose_runner_keeps_the_fast_disk_moves_there_only_with_a_group() {
    let folder = TestFolder::new("own-line-work-runner");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    assert!(app.runners.get("strata").row().work_folder, "the runner of the test keeps its files on the SSD cache");
    let number = app.admin.saving(|doc| {
        let said = json!({"engine": "strata", "version": {"kind": "package"}, "launch": {"command": "serve --host {host} --port {port} --model {model}", "health": "/health"}});
        EngineIds::put(doc, &app.runners, &said).unwrap()["engineId"]["number"].as_str().unwrap().to_string()
    });
    let scout = shelf_scout();
    reported(&app, &scout, false, false);
    let body = kept_build(&app, "strata", &number);

    let outside = ScoutStart::of(&app).payload(&body).unwrap_or_else(|why| panic!("{} {}", why.status, why.message));
    assert_eq!(outside.get("workFolder"), None, "outside a group: the model cache, as before, chosen shelf or not: {outside}");
    assert!(outside["shellLine"].as_str().unwrap().contains("exec serve "), "and it starts by the ID's line: {outside}");
    let refused = ScoutStart::of_group(&app, "g7").payload(&body).unwrap_err();
    assert!(
        refused.message.contains("an assembly of the on-demand group g7") && !refused.message.contains("a strata cell"),
        "in a group: the group's words, not the runner's: {}",
        refused.message
    );
    reported(&app, &scout, true, false);
    let inside = ScoutStart::of_group(&app, "g7").payload(&body).unwrap();
    assert_eq!(inside["workFolder"], json!(true), "{inside}");
}

/// Where a build on the line says that it is ready in the tests below: an address no engine of the catalog says it at.
const READY_AT: &str = "/readyz";

/// An engine ID of `engine` that starts by its own line and says at `READY_AT` that it is ready: its number.
fn line_ready_at(app: &App, engine: &str) -> String {
    let version = if app.runners.knows(engine) { json!({"kind": "package"}) } else { json!({"kind": "exact", "value": "v1.0"}) };
    let line = json!({"command": "{home}/serve --host {host} --port {port} --model {model}", "health": READY_AT});
    let said = json!({"engine": engine, "version": version, "launch": line});
    app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &said).unwrap()["engineId"]["number"].as_str().unwrap().to_string())
}

/// The reader's Important 1 on !1236: where a build says that it is ready is one fact. Its start tells it to the machine, and whoever asks the
/// build itself reads the same (`EngineIds::health_path`): the line's address on an ID's own line, whatever its engine's is and its settings say; the
/// settings' of a command, none where they say none; of an engine that names only where its server says it, that one.
#[test]
fn a_build_is_asked_where_its_start_told_the_machine_that_it_says_it_is_ready() {
    let folder = TestFolder::new("own-line-ready-at");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    available_model(&app);
    let scout = shelf_scout();
    reported(&app, &scout, true, false);
    // Two packages of their own start line, added by link: one names only where its server says it, one another path for a build that names none.
    let linked = |id: &str, health: &str| {
        let link = json!({"url": format!("https://example.org/{id}.git"), "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
        let package =
            LINKED_SERVE.replace("sierra-serve", id).replace("health = \"/health\"\ndefault_health_path = \"/health\"", health);
        json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": package})
    };
    app.admin.saving(|doc| {
        let one = linked("sierra-one", "health = \"/up\"");
        let two = linked("sierra-two", "health = \"/up\"\ndefault_health_path = \"/ready\"");
        doc.insert("addedEngines".to_string(), json!({"sierra-one": one, "sierra-two": two}));
        for engine in ["sierra-one", "sierra-two"] {
            let path = format!("/home/u/engines/{engine}/v1");
            let installed = json!({"engine": engine, "version": "v1", "state": "installed", "path": path});
            Topology::of(doc).hosts()["box"]["installedEngines"].as_array_mut().unwrap().push(installed);
        }
    });
    let on_line = |engine: &str| {
        let config = json!({"RUNNER": engine, "MODEL_FILE": MODEL, "HEALTH_PATH": "/typed"});
        json!({"hostId": "box", "engineId": line_ready_at(&app, engine), "config": config, "values": {}})
    };
    let command =
        |health: &str| json!({"hostId": "box", "config": {"RUNNER": "custom", "COMMAND": "serve $PORT", "HEALTH_PATH": health}});
    let by_package = |engine: &str| json!({"hostId": "box", "config": {"RUNNER": engine, "MODEL_FILE": MODEL}});
    // Its engine ID names `sierra-two`, its settings still say the engine it was on before: the ID says the engine (#772).
    let left_on = |engine: &str| {
        let said = json!({"engine": "sierra-two", "version": {"kind": "package"}});
        let number = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &said).unwrap()["engineId"]["number"].clone());
        json!({"hostId": "box", "engineId": number, "config": {"RUNNER": engine, "MODEL_FILE": MODEL}})
    };
    let builds = [
        (on_line(ENGINE), Some(READY_AT), READY_AT),
        (on_line("strata"), Some(READY_AT), READY_AT),
        (on_line("llama-server"), Some(READY_AT), READY_AT),
        (command("/up"), Some("/up"), "/up"),
        (command(""), Some(""), ""),
        (by_package("sierra-one"), Some("/up"), "/up"),
        (by_package("sierra-two"), Some("/ready"), "/ready"),
        (left_on("sierra-one"), Some("/ready"), "/ready"),
        // llama.cpp's own server starts by no command line: its start names no address, its scout asks it where llama.cpp says it, and a word typed for a
        // command that stood in these settings before says nothing of it.
        (json!({"hostId": "box", "config": {"MODEL_FILE": MODEL, "HEALTH_PATH": "/typed"}, "values": {}}), None, "/health"),
    ];
    let asked_at = |slot: &Value| app.admin.read(|doc| EngineIds::health_path(doc, &app.runners, slot));
    for (slot, told, asked) in builds {
        app.admin.saving(|doc| Topology::of(doc).put_slot(CELL, slot.clone()));
        let start = ScoutStart::of(&app)
            .payload(&start_body(&app))
            .unwrap_or_else(|why| panic!("{} {}: {slot}", why.status, why.message));
        assert_eq!(start.get("healthPath").and_then(Value::as_str), told, "its start: {slot}");
        assert_eq!(asked_at(&slot), asked, "whoever asks it: {slot}");
    }
    // What no line says and nobody here knows — an engine taken away since, a cell no build keeps — is asked as llama.cpp's server, as it was started.
    for slot in [json!({"hostId": "box", "config": {"RUNNER": "nobody-knows"}}), Value::Null] {
        assert_eq!(asked_at(&slot), "/health", "{slot}");
    }
}

/// The same Important 1, by whoever asks: a build on an ID's own line, taken over by its machine's program amid its load, loads for its group, for a
/// message of its page and on the board until the line's address answers. Its engine names no address, or one the line's server does not answer at:
/// the group took the first for ready as soon as its port listened, the board wrote that it runs.
#[test]
fn a_build_on_its_own_line_loads_for_its_group_its_page_and_the_board_until_the_lines_address_answers() {
    for (engine, on_its_way) in [(ENGINE, "warming"), ("strata", "loading"), ("llama-server", "warming")] {
        let folder = TestFolder::new(&format!("own-line-loads-{engine}"));
        let clock = HandClock::at(5000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let loaded = Arc::new(AtomicBool::new(false));
        let ready = Arc::clone(&loaded);
        let scout = StandIn::serving_at_once(move |request| {
            if request.split_whitespace().nth(1) != Some(&format!("/api/cell/{CELL}{READY_AT}")) {
                return StandIn::answer("404 Not Found", "", b"{}");
            }
            if ready.load(Ordering::SeqCst) {
                return StandIn::answer("200 OK", "", b"{\"status\": \"ok\"}");
            }
            StandIn::answer(
                "503 Service Unavailable",
                "",
                br#"{"error": {"code": 503, "message": "Loading model", "type": "unavailable_error"}}"#,
            )
        });
        let number = line_ready_at(&app, engine);
        app.admin.saving(|doc| {
            let run = json!({"id": CELL, "running": true, "phase": "running", "adopted": true, "listening": true});
            let host = json!({"id": "box", "name": "Box", "ip": "127.0.0.1", "agentUrl": scout.address(), "gpus": [], "llamaNodes": [run]});
            Topology::of(doc).hosts().insert("box".to_string(), host);
            let config = json!({"RUNNER": engine, "MODEL_FILE": MODEL});
            Topology::of(doc).put_slot(CELL, json!({"hostId": "box", "engineId": number, "config": config, "values": {}}));
        });
        let said = || {
            let card = TopologyServer::of(&app).state()["llamaServers"][0].clone();
            let talk = CellTalk::of(&app);
            let board = [card["phase"].clone(), card["status"]["phase"].clone(), card["modelReady"].clone()];
            (talk.healthy(CELL, None), talk.answers(CELL), board)
        };
        assert_eq!(said(), (false, false, [json!(on_its_way), json!(on_its_way), json!(false)]), "{engine}: it loads");
        loaded.store(true, Ordering::SeqCst);
        // The board remembers what llama.cpp's server said for 3 s.
        clock.pass(4);
        assert_eq!(said(), (true, true, [json!("running"), json!("running"), json!(true)]), "{engine}: it is ready");
        app.admin.change(|doc| {
            Topology::of(doc).hosts().get_mut("box").unwrap()["llamaNodes"][0]["healthPath"] = json!("/original");
        });
        clock.pass(4);
        let (healthy, _, board) = said();
        assert!(
            !healthy && board[2] == false && CellTalk::of(&app).health_path(CELL).unwrap() == "/original",
            "the process still uses its original address: {engine} {board:?}"
        );
    }
}

/// The variables the line of a start exports, in its order, as `NAME="VALUE"`, without where it listens and where its models lie: the words the
/// line block shows of them.
fn exports(shell_line: &str) -> Vec<String> {
    let said = shell_line.split("; ").filter_map(|word| word.strip_prefix("export "));
    said.filter(|word| !word.starts_with("PORT=") && !word.starts_with("LLAMA_MODELS_DIR=")).map(str::to_string).collect()
}

/// The line of a start of a build on engine ID `number` with the settings `config`, asked as a start asks it.
fn line_of(app: &App, number: &str, config: &Value) -> String {
    let body = json!({"hostId": "box", "cellId": CELL, "engineId": number, "modelPath": MODEL, "config": config, "values": {}});
    let payload = ScoutStart::of(app).payload(&body).unwrap_or_else(|why| panic!("{} {}: {body}", why.status, why.message));
    payload["shellLine"].as_str().unwrap().to_string()
}

/// Issue #762: a card's number says one card on every engine — the board's, which is `nvidia-smi`'s. An engine ID's own line exported the
/// build's `ENV` alone, so CUDA numbered the cards fastest first: `CUDA_VISIBLE_DEVICES=1` of a build put its model on the RTX 3090 of a
/// machine whose card 1 is an RTX 5090. The line gives the order every engine is given, before the `ENV`, and where the settings name no card
/// it gives nothing else: with the word taken out it is the line of before, to the letter, whoever its engine's runner is.
#[test]
fn an_own_line_numbers_the_cards_as_the_board_does_and_changes_in_nothing_else() {
    let folder = TestFolder::new("own-line-card-order");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let scout = shelf_scout();
    reported(&app, &scout, true, false);
    let order = "export CUDA_DEVICE_ORDER=\"PCI_BUS_ID\"; ";
    for engine in [ENGINE, "llama-server", "prism", "strata", "vllm"] {
        let number = line_ready_at(&app, engine);
        let config = json!({"RUNNER": engine, "MODEL_FILE": MODEL, "WORKDIR": "~/runs",
            "ENV": "CUDA_VISIBLE_DEVICES=1,LABEL=two words"});
        let line = line_of(&app, &number, &config);
        assert_eq!(line.matches("CUDA_DEVICE_ORDER").count(), 1, "{engine}: said once: {line}");
        let (_, rest) = line.split_once("/serve --host").unwrap();
        let home = exports(&line).first().cloned().unwrap();
        assert!(home.starts_with("CARAVAN_ENGINE_HOME="), "{engine}: {line}");
        assert_eq!(
            line.replacen(order, "", 1),
            format!(
                "set -euo pipefail; export PORT={}; export {home}; export CUDA_VISIBLE_DEVICES=\"1\"; export LABEL=\"two words\"; \
                 cd \"$HOME/runs\"; exec \"$CARAVAN_ENGINE_HOME\"/serve --host{rest}",
                crate::config::args::LlamaArgs::LEASED_PORT
            ),
            "{engine}: the line of before, and the order alone beside it"
        );
        assert!(
            line.find(order).unwrap() < line.find("export CUDA_VISIBLE_DEVICES").unwrap(),
            "{engine}: before the build's own words: {line}"
        );
    }
}

/// An engine ID of `engine` with a line that writes what its process sees of the cards: the order, and the cards, `every` where nothing
/// hides one, nothing where all are hidden. `words`: what stands behind it.
fn cards_seen_by(app: &App, engine: &str, words: &str) -> String {
    let version = if app.runners.knows(engine) { json!({"kind": "package"}) } else { json!({"kind": "exact", "value": "v1.0"}) };
    let command = format!("printf %s \"$CUDA_DEVICE_ORDER|${{CUDA_VISIBLE_DEVICES-every}}\" {words}");
    let said = json!({"engine": engine, "version": version, "launch": {"command": Coerce::strip(&command), "health": "/health"}});
    app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &said).unwrap()["engineId"]["number"].as_str().unwrap().to_string())
}

/// What the process of the own line of engine ID `number` prints, started by a real shell for a build of `config`.
fn printed(app: &App, number: &str, config: &Value) -> String {
    let line = line_of(app, number, config).replace(crate::config::args::LlamaArgs::LEASED_PORT, "22999");
    let ran = std::process::Command::new("/bin/bash").env_clear().env("HOME", "/h").arg("-c").arg(&line).output().unwrap();
    assert!(ran.status.success(), "{line}: {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8(ran.stdout).unwrap()
}

/// Issue #772: the card chosen in the settings of a build is the card its model lies on, by an engine ID's own line too. The page wrote
/// `DEVICE: CUDA1`, showed card 1 and counted its room; the line had no word for the field, and the model took card 0. The process sees the
/// cards the settings name, as it does by the engine's own line; the `ENV` of the build stands over them, and an engine whose settings have no
/// field of cards is pinned by its `ENV` alone.
#[test]
fn the_process_of_an_own_line_sees_the_cards_the_settings_of_its_build_name() {
    let folder = TestFolder::new("own-line-settings-cards");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let scout = shelf_scout();
    reported(&app, &scout, true, false);
    let seen = |engine: &str, settings: Value| {
        let mut config = json!({"RUNNER": engine, "MODEL_FILE": MODEL});
        config.as_object_mut().unwrap().extend(settings.as_object().unwrap().clone());
        printed(&app, &cards_seen_by(&app, engine, ""), &config)
    };
    for engine in ["llama-server", "prism"] {
        assert_eq!(seen(engine, json!({"DEVICE": "CUDA1"})), "PCI_BUS_ID|1", "{engine}: the card of the page");
        assert_eq!(seen(engine, json!({"DEVICE": "CUDA1,CUDA0"})), "PCI_BUS_ID|1,0", "{engine}: two of them, in their order");
        assert_eq!(seen(engine, json!({})), "PCI_BUS_ID|every", "negative: {engine}: a build that names none sees every card");
        assert_eq!(seen(engine, json!({"N_GPU_LAYERS": "0"})), "PCI_BUS_ID|", "{engine}: on the processor it sees no card");
        let draft = json!({"DEVICE": "CUDA1", "trainLayout": {"draft": 0}});
        assert_eq!(seen(engine, draft), "PCI_BUS_ID|1,0", "{engine}: the card of its draft beside its own");
        let pinned = json!({"DEVICE": "CUDA1", "ENV": "CUDA_VISIBLE_DEVICES=0"});
        assert_eq!(seen(engine, pinned), "PCI_BUS_ID|0", "{engine}: the operator's word wins");
    }
    assert_eq!(
        seen("strata-ds", json!({"STRATA_DEVICES": "CUDA1"})),
        "PCI_BUS_ID|1",
        "a package with a field of cards of its own"
    );
    assert_eq!(seen("strata-ds", json!({})), "PCI_BUS_ID|every", "negative: which names none");
    for engine in [ENGINE, "vllm"] {
        assert_eq!(seen(engine, json!({"DEVICE": "CUDA1"})), "PCI_BUS_ID|every", "negative: {engine}: no field of its settings");
        assert_eq!(seen(engine, json!({"ENV": "CUDA_VISIBLE_DEVICES=1"})), "PCI_BUS_ID|1", "{engine}: its ENV says the card");
    }
}

/// A line that names its cards itself counts the cards of the machine: with a mask over them `--device CUDA1` names no card, and the server
/// leaves. Such a line is given the numbering alone, as before #772; the same word typed for one build says the same.
#[test]
fn an_own_line_that_names_its_cards_itself_is_given_no_mask() {
    let folder = TestFolder::new("own-line-names-cards");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let scout = shelf_scout();
    reported(&app, &scout, true, false);
    let config = |more: &str| json!({"RUNNER": "llama-server", "MODEL_FILE": MODEL, "DEVICE": "CUDA1", "EXTRA_ARGS": more});
    let masked = |number: &str, more: &str| line_of(&app, number, &config(more)).contains("export CUDA_VISIBLE_DEVICES=");
    for words in ["--device CUDA1", "--device=CUDA1", "-dev CUDA1", "--cards 1"] {
        let number = cards_seen_by(&app, "llama-server", words);
        let line = line_of(&app, &number, &config(""));
        let before = concat!(
            r#"set -euo pipefail; export PORT={{PORT}}; export CARAVAN_ENGINE_HOME="${CARAVAN_ENGINE_HOME:-/home/u/engines/llama-server/v1.1.0}"; "#,
            r#"export CUDA_DEVICE_ORDER="PCI_BUS_ID"; exec printf %s "$CUDA_DEVICE_ORDER|${CUDA_VISIBLE_DEVICES-every}" "#
        );
        assert_eq!(line, format!("{before}{words}"));
        assert!(!masked(&number, ""), "the line: {words}");
    }
    let open = cards_seen_by(&app, "llama-server", "{extra}");
    assert!(!masked(&open, "--device CUDA1"), "the build's own words, where the line takes them");
    let mut wrong = Vec::new();
    for engine in ["llama-server", "prism"] {
        let line = cards_seen_by(&app, engine, "{extra}");
        for (device, words) in [
            ("CUDA1", "--split-mode none --main-gpu 1"),
            ("CUDA1", "-mg=1"),
            ("CUDA0", "--device-draft CUDA1"),
            ("CUDA0", "-devd=CUDA1"),
            ("CUDA0", "--spec-draft-device=CUDA1"),
            ("CUDA0", "-ot 'blk.*=CUDA1'"),
            ("CUDA0", "--override-tensor=blk.*=CPU,other=CUDA1"),
            ("CUDA0", "--device CUDA1"),
            ("CUDA0", "-dev=CUDA1"),
            ("CUDA0", "--cards 1"),
        ] {
            let cfg = json!({"RUNNER":engine,"MODEL_FILE":MODEL,"DEVICE":device,"EXTRA_ARGS":words});
            let direct = cards_seen_by(&app, engine, words);
            let actual = line_of(&app, &direct, &cfg);
            let without_selection = json!({"RUNNER":engine,"MODEL_FILE":MODEL,"EXTRA_ARGS":words});
            if actual != line_of(&app, &direct, &without_selection)
                || !actual.ends_with(words)
                || actual.contains("export CUDA_VISIBLE_DEVICES=")
                || line_of(&app, &line, &cfg).contains("export CUDA_VISIBLE_DEVICES=")
            {
                wrong.push((engine, words));
            }
        }
        for words in [
            "",
            "--device-draft CPU",
            "--main-gpu",
            "-ot .*CUDA1=CPU",
            "--override-tensor=blk.*=CPU",
            "--not-device CUDA1",
            "--main-gpu-test=1",
            "tag=CUDA1",
        ] {
            let cfg = json!({"RUNNER":engine,"MODEL_FILE":MODEL,"DEVICE":"CUDA0","EXTRA_ARGS":words});
            assert!(line_of(&app, &line, &cfg).contains("export CUDA_VISIBLE_DEVICES=\"0\""), "{engine} {words}");
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Issue #762: what the operator writes of the order in a build's `ENV` stands, as on every other engine: the process sees that word. A build
/// that says none, and one that says the caravan's own word, start alike: the line some builds carry as a way round is no harm.
#[test]
fn the_process_of_an_own_line_sees_the_operators_order_of_the_cards_over_the_caravans() {
    let folder = TestFolder::new("own-line-card-order-seen");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let number = cards_seen_by(&app, ENGINE, "");
    let seen = |env: &str| printed(&app, &number, &json!({"RUNNER": ENGINE, "MODEL_FILE": MODEL, "ENV": env}));
    assert_eq!(seen(""), "PCI_BUS_ID|every", "no word of the build's: the board's order");
    assert_eq!(seen("CUDA_VISIBLE_DEVICES=1"), "PCI_BUS_ID|1", "card 1 of the build is card 1 of the board");
    assert_eq!(seen("CUDA_DEVICE_ORDER=PCI_BUS_ID,CUDA_VISIBLE_DEVICES=1"), "PCI_BUS_ID|1", "the line of the way round");
    assert_eq!(seen("CUDA_DEVICE_ORDER=FASTEST_FIRST,CUDA_VISIBLE_DEVICES=1"), "FASTEST_FIRST|1", "the operator's own word");
}

/// Issue #762: the line block shows of an engine ID's own line what its start exports, in the start's order: the order of the cards and the
/// build's `ENV` after it, which it never showed. A key in that `ENV` is dots in the words and in the text, as on an engine of a package
/// (`the_preview_of_a_package_s_line_is_the_line_whole_with_its_variables`).
#[test]
fn the_line_block_shows_the_variables_an_own_line_starts_with_and_hides_its_keys() {
    let folder = TestFolder::new("own-line-shown-env");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let number = engine_id(&app, "{home}/bin/serve --host {host} --port {port} --model {model} {extra}");
    let shown = |env: &str| {
        let config = json!({"RUNNER": ENGINE, "MODEL_FILE": MODEL, "ENV": env});
        let body = json!({"config": config, "runnerCommand": true, "hostId": "box", "engineId": number});
        let (status, shown) = asked(&app, "/api/llama-command-preview", &body);
        assert!(status.contains("200") && shown["ok"] == json!(true), "{status}: {shown}");
        let words: Vec<String> =
            shown["tokens"].as_array().unwrap().iter().map(|word| word.as_str().unwrap().to_string()).collect();
        let program = words.iter().position(|word| word.ends_with("/bin/serve")).unwrap();
        (words[..program].to_vec(), line_of(&app, &number, &config), shown)
    };
    let home = "CARAVAN_ENGINE_HOME=~/engines/lineengine/v1.0";
    let order = "CUDA_DEVICE_ORDER=\"PCI_BUS_ID\"";

    let (words, line, _) = shown("");
    assert_eq!(words, [home, order], "a build that says no variable: {line}");

    let (words, line, answer) = shown(
        "CUDA_VISIBLE_DEVICES=1,VLLM_API_KEY=fake-own-line,HF_TOKEN=fake-own-line,DB_PASSWORD=fake-own-line,LABEL=two words",
    );
    assert!(line.contains("export VLLM_API_KEY=\"fake-own-line\""), "the start is given the key itself: {line}");
    assert_eq!(
        words,
        [
            home,
            order,
            "CUDA_VISIBLE_DEVICES=\"1\"",
            "VLLM_API_KEY=\"••••\"",
            "HF_TOKEN=\"••••\"",
            "DB_PASSWORD=\"••••\"",
            "LABEL=\"two words\""
        ]
    );
    assert!(!answer.to_string().contains("fake-own-line"), "the key is in no part of the answer: {answer}");
    let command = answer["command"].as_str().unwrap();
    assert!(command.starts_with(&words.join(" ")) && command.contains("/bin/serve --host 127.0.0.1"), "{command}");
    let started: Vec<String> = exports(&line).into_iter().map(|word| word.replace("fake-own-line", "••••")).collect();
    assert_eq!(words[1..], started[1..], "the block shows the variables of the start, in its order");

    let (words, line, _) = shown("CUDA_DEVICE_ORDER=FASTEST_FIRST");
    assert_eq!(words, [home, order, "CUDA_DEVICE_ORDER=\"FASTEST_FIRST\""], "the operator's word last, as it wins: {line}");
}

/// Issue #772: the line block says of each word of an own line whose it is, as it says it of a line the caravan builds: the words of a setting
/// are its alias's, the operator's own words are theirs, the rest is the line's. The settings show beside each value the words it says in the
/// command, and on such an engine they showed the alias's pattern with a hole in it.
#[test]
fn the_words_of_an_own_line_say_which_setting_said_each_of_them() {
    let folder = TestFolder::new("own-line-word-sources");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    app.admin.saving(|doc| OwnerAliases::put(doc, &app.runners));
    // An empty placeholder at its head and a glued one: neither moves the words of the others.
    let number = engine_id(&app, "{name} {home}/bin/serve --port {port} {commands} --log x --set={commands} {extra}");
    let context = context_on(&app, &number, &["--ctx-size", "{v}"]);
    let shown = |values: Value, own: &str| {
        let config = json!({"RUNNER": ENGINE, "MODEL_FILE": MODEL, "ENV": "LABEL=two words", "EXTRA_ARGS": own});
        let body = json!({"config": config, "runnerCommand": true, "hostId": "box", "engineId": number, "values": values});
        let (status, shown) = asked(&app, "/api/llama-command-preview", &body);
        assert!(status.contains("200") && shown["ok"] == json!(true), "{status}: {shown}");
        let list = |key: &str| shown[key].as_array().unwrap_or_else(|| panic!("no {key}: {shown}")).clone();
        let (words, sources, aliases) = (list("tokens"), list("sources"), list("aliases"));
        assert_eq!((words.len(), words.len()), (sources.len(), aliases.len()), "one of each a word: {shown}");
        let said = |at: usize| (words[at].clone(), sources[at].clone(), aliases[at].clone());
        (0..words.len()).map(said).filter(|(_, source, _)| source != "service").collect::<Vec<_>>()
    };
    let alias = |word: &str| (json!(word), json!("alias"), json!(context));
    let own = |word: &str| (json!(word), json!("own"), Value::Null);
    assert_eq!(
        shown(json!({context.as_str(): "8192"}), "--verbose 'a b'"),
        [alias("--ctx-size"), alias("8192"), alias("8192"), own("--verbose"), own("a b")],
        "a word glued to the line's own letters is the line's"
    );
    assert_eq!(shown(json!({}), ""), [], "negative: no value and no own word: every word is the line's");
}

/// Issue #762: the order of the cards is no setting of a build, so a build measured before its line said it is the build measured. Its slot
/// is as the version before kept it, its last run (`lastRun`) and the most its runs held (`peak`) with the print of its settings that
/// version made. It runs on the line of before; both stay its own, and so they do once it is started by the line of now: the peak goes on
/// from what was kept, and no run of another build begins.
#[test]
fn a_build_measured_before_its_own_line_said_the_order_of_the_cards_stays_measured() {
    let folder = TestFolder::new("own-line-card-order-measured");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let number = engine_id(&app, "{home}/bin/serve --host {host} --port {port} --model {model}");
    let config = json!({"RUNNER": ENGINE, "MODEL_FILE": MODEL, "ENV": "CUDA_VISIBLE_DEVICES=1"});
    let print_of_before = "83e73f153b0db5f4";
    let ready =
        |at: i64, card: i64| json!({"at": at, "healthSeconds": 12.5, "vramMiB": [{"card": 1, "mib": card}], "ramMiB": 900});
    let most = |at: i64, card: i64| json!({"ramMiB": 950, "ramAt": 4000, "vramMiB": [{"card": 1, "mib": card, "at": at}]});
    let with = |mut record: Value, more: Value| {
        record.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        record
    };
    app.admin.saving(|doc| {
        let kept = json!({"of": print_of_before, "engine": number});
        let last = with(ready(4000, 20_000), with(kept.clone(), json!({"began": {"engine": ENGINE, "version": "v1.0"}})));
        let peak = with(most(4000, 20_100), with(kept, json!({"run": 41})));
        let slot = json!({"hostId": "box", "engineId": number, "config": config, "values": {}, "lastRun": last, "peak": peak});
        Topology::of(doc).put_slot(CELL, slot);
    });
    let heard = |pid: i64, ready: Value, peak: Value| {
        let node = json!({"id": CELL, "running": true, "phase": "running", "pid": pid, "ready": ready, "peak": peak});
        let said = json!({"host": {"id": "box", "name": "Box"}, "scoutVersion": "2.80.0", "gpus": [], "llamaNodes": [node]});
        FleetReads::of(&app).record(&said, false).unwrap();
        let (fields, slot) = (AssemblyFields::read(&app.runners).unwrap(), app.admin.change(|doc| Topology::of(doc).slot(CELL)));
        (RunMeasure::of(&fields, &slot), PeakKeep::of(&fields, &slot))
    };
    let measured = |figures: Value| with(json!({"state": "measured"}), figures);

    let now = heard(41, ready(4000, 20_000), most(4000, 20_100));
    assert_eq!(now, (measured(ready(4000, 20_000)), measured(most(4000, 20_100))), "it runs on the line of before");

    assert!(line_of(&app, &number, &config).contains("CUDA_DEVICE_ORDER"), "its next start says the order");
    let now = heard(42, ready(4900, 20_000), most(4900, 20_050));
    assert_eq!(
        now,
        (measured(ready(4900, 20_000)), measured(most(4000, 20_100))),
        "a run on the line of now adds to the same peak"
    );
}

#[test]
fn the_board_heeds_the_scout_while_a_model_loads() {
    let card_at = |engine: &str, code: &'static str, raw: &'static [u8]| {
        let folder = TestFolder::new(&format!("loading-scout-{engine}"));
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
        let scout = StandIn::serving_at_once(move |_| if code.is_empty() { Vec::new() } else { StandIn::answer(code, "", raw) });
        let number = line_ready_at(&app, engine);
        app.admin.saving(|doc| {
            let run = json!({"id": CELL, "running": true, "phase": "running", "healthPath": "/health", "loading": true, "listening": true});
            let host = json!({"id": "box", "name":"Box", "ip":"127.0.0.1", "agentUrl": scout.address(), "gpus": [], "llamaNodes": [run]});
            Topology::of(doc).hosts().insert("box".to_string(), host);
            let config = json!({"RUNNER": engine, "MODEL_FILE": MODEL});
            Topology::of(doc).put_slot(CELL, json!({"hostId":"box", "engineId":number, "config":config, "values":{}}));
        });
        TopologyServer::of(&app).state()["llamaServers"][0].clone()
    };
    let mut wrong = Vec::new();
    let oom = "RuntimeError: CUDA out of memory";
    for engine in ["whisper", "voice-clone", "strata"] {
        for (code, raw, error) in [
            ("500 Internal Server Error", r#"{"error":"RuntimeError: CUDA out of memory"}"#, oom),
            ("401 Unauthorized", "", "the cell refuses the caravan (HTTP 401 on /health)"),
            ("404 Not Found", "", "HTTP 404 on /health"),
            ("404 Not Found", r#"{"error":"no such cell"}"#, "no such cell"),
            ("409 Conflict", r#"{"error":"no process"}"#, "no process"),
            ("503 Service Unavailable", r#"{"error":"load failed"}"#, "load failed"),
            ("", "", ""),
            ("504 Gateway Timeout", "", ""),
            ("503 Service Unavailable", "", ""),
            ("200 OK", "", ""),
        ] {
            let card = card_at(engine, code, raw.as_bytes());
            let expected = if error.is_empty() { json!({"phase":"loading"}) } else { json!({"phase":"broken","error":error}) };
            if card["status"] != expected || card["modelReady"] != false {
                wrong.push(json!([engine, code, raw, card["status"], card["modelReady"]]));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    let llama = card_at("llama-server", "504 Gateway Timeout", b"");
    assert_eq!(json!([llama["phase"], llama["modelReady"]]), json!(["warming", false]));
}

#[test]
fn a_projector_or_draft_card_keeps_its_number_in_both_lines() {
    let folder = TestFolder::new("own-line-projector-cards");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    reported(&app, &shelf_scout(), true, false);
    let mut wrong = Vec::new();
    for engine in ["llama-server", "prism"] {
        let extra = cards_seen_by(&app, engine, "{extra}");
        for (key, gpu, cpu) in [
            ("--device-draft", "CUDA1,RPC[host:port]", "none"),
            ("-mmdev", "CUDA1", "none"),
            ("--mmproj-device", "CUDA1", "none"),
            ("-otd", "blk.*=CUDA1", "blk.*=CPU"),
            ("--override-tensor-draft", "blk.*=CUDA1", "blk.*=CPU"),
            ("--spec-draft-override-tensor", "blk.*=CUDA1", "blk.*=CPU"),
        ] {
            for join in [" ", "="] {
                for (value, masked) in [(gpu, false), (cpu, true)] {
                    let words = if join == " " && value.contains('=') {
                        format!("{key} '{value}'")
                    } else {
                        format!("{key}{join}{value}")
                    };
                    let direct = cards_seen_by(&app, engine, &words);
                    for (device, index) in [("CUDA0", 0), ("CUDA1", 1)] {
                        for (id, more) in [(&direct, ""), (&extra, words.as_str())] {
                            let mut config = json!({"RUNNER":engine,"MODEL_FILE":MODEL,"DEVICE":device,"EXTRA_ARGS":more});
                            let line = line_of(&app, id, &config);
                            config.as_object_mut().unwrap().remove("DEVICE");
                            let same = line_of(&app, id, &config);
                            let mask = format!("export CUDA_VISIBLE_DEVICES=\"{index}\"");
                            let valid = if masked {
                                line.contains(&mask)
                            } else {
                                line == same && !line.contains("export CUDA_VISIBLE_DEVICES=")
                            };
                            if !valid || (more.is_empty() && !line.ends_with(&words)) {
                                wrong.push((engine, device, words.clone(), more.is_empty()));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn a_projector_or_draft_flag_in_the_engine_help_cannot_lose_its_card() {
    let folder = TestFolder::new("own-line-help-cards");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    reported(&app, &shelf_scout(), true, false);
    let engine = "llama-server";
    let id = cards_seen_by(&app, engine, "{extra}");
    let help = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../contract/llama-server-help.txt"));
    let mut checked = Vec::new();
    let mut missing = Vec::new();
    for row in help.lines().filter(|row| row.starts_with('-')) {
        let arg = if row.contains("=<buffer type>") {
            "blk.*=CUDA1"
        } else if row.contains("<dev1,dev2,..>") || row.split_whitespace().any(|v| v == "DEVICE") {
            "CUDA1"
        } else {
            continue;
        };
        for flag in
            row.split(|c: char| c == ',' || c.is_whitespace()).filter(|v| !v.is_empty()).take_while(|v| v.starts_with('-'))
        {
            checked.push(flag);
            let cfg = json!({"RUNNER":engine,"MODEL_FILE":MODEL,"DEVICE":"CUDA0","EXTRA_ARGS":format!("{flag} {arg}")});
            if line_of(&app, &id, &cfg).contains("export CUDA_VISIBLE_DEVICES=") {
                missing.push(flag);
            }
        }
    }
    assert!(checked.len() >= 12, "{checked:?}");
    assert!(missing.is_empty(), "{missing:?}");
}
