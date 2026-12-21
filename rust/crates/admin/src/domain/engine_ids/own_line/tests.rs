//! Tests of issue #721: a build on an engine ID that starts by its own line (#719) for an engine the registry has no row of — what the
//! build window reads of such an ID, and the start that answers with the same reason.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use crate::app::App;
use crate::domain::aliases::Aliases;
use crate::domain::author::Author;
use crate::domain::engine_ids::EngineIds;
use crate::domain::param_entries::ParamEntries;
use crate::fleet::adapter_assets::AdapterAssets;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::start::ScoutStart;
use crate::routes::AllRoutes;
use crate::store::topology::Topology;
use crate::tests::{HandClock, OwnerAliases, TestApp, TestFolder};
use crate::topology::server::TopologyServer;
use crate::web::server::ServedOnce;
use serde_json::{Value, json};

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
