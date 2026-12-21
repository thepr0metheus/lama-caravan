//! Tests of the window «Команды алиасов» (#714): `preview` shows the rows and their digest, `take` writes exactly the rows shown or
//! nothing, `decline` leaves out what waits; a row made again under the same number is never written by an old window.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use crate::app::App;
use crate::domain::engine_ids::EngineIds;
use crate::domain::engine_ids::offers::tests::{LINE, alias, own_line, put};
use crate::routes::AllRoutes;
use crate::store::topology::Topology;
use crate::tests::{HandClock, OwnerAliases, TestApp, TestFolder};
use crate::web::server::ServedOnce;
use serde_json::{Value, json};

fn preview(app: &App, body: &Value) -> Result<Value, (u16, String)> {
    app.admin
        .read(|doc| EngineIds::commands_preview(doc, &app.runners, body))
        .map_err(|refused| (refused.status, refused.message))
}

fn take(app: &App, body: &Value) -> Result<Value, (u16, String)> {
    app.admin.saving(|doc| EngineIds::commands_take(doc, &app.runners, body)).map_err(|refused| (refused.status, refused.message))
}

fn decline(app: &App, body: &Value) -> Result<Value, (u16, String)> {
    app.admin
        .saving(|doc| EngineIds::offers_decline(doc, &app.runners, body))
        .map_err(|refused| (refused.status, refused.message))
}

fn entries(app: &App) -> Value {
    app.admin.read(|doc| doc["paramEntries"].clone())
}

fn commands_of(app: &App, alias: &str) -> Value {
    app.admin.read(|doc| doc["paramEntries"][alias]["commands"].clone())
}

fn offer_states(app: &App, number: &str) -> Vec<String> {
    let rows = app.admin.read(|doc| EngineIds::rows(doc, &app.runners)).unwrap();
    let row = rows.into_iter().find(|row| row.number == number).unwrap();
    row.offers.all().iter().map(|offer| offer.state.word().to_string()).collect()
}

/// Three aliases with offers on an own-line ID — a list, a switch, a number — and one the agent says the engine has no flag for.
struct Offered {
    number: String,
    key: String,
    kv: String,
    flash: String,
    ctx: String,
    seed: String,
}

impl Offered {
    fn new(app: &App, line: &str) -> Self {
        let kv = alias(app, "KV type", json!({"type": "list"}));
        let flash = alias(app, "Flash", json!({"type": "boolean"}));
        let ctx = alias(app, "Context", json!({"type": "number", "integer": true, "min": 1, "max": 1_048_576}));
        let seed = alias(app, "Seed", json!({"type": "number", "integer": true, "min": 0, "max": 9}));
        Self::on(app, line, [kv, flash, ctx, seed])
    }

    /// A row made again with `line` and the same offers on the same aliases.
    fn again(&self, app: &App) -> Self {
        Self::on(app, LINE, [self.kv.clone(), self.flash.clone(), self.ctx.clone(), self.seed.clone()])
    }

    fn on(app: &App, line: &str, [kv, flash, ctx, seed]: [String; 4]) -> Self {
        let (number, key) = own_line(app, line);
        let offers = json!([
            {"alias": kv, "command": {"words": ["--kv", "{v}"], "choices": ["fp16", "q8_0", "int8"]}},
            {"alias": flash, "command": {"on": ["--flash"], "off": []}},
            {"alias": ctx, "command": {"words": ["--ctx", "{v}"]}},
            {"alias": seed, "none": "no such flag"},
        ]);
        put(app, &json!({"number": number, "rowId": key, "commandOffers": offers})).unwrap();
        Self { number, key, kv, flash, ctx, seed }
    }

    fn shown(&self, app: &App) -> Value {
        preview(app, &json!({"number": self.number, "from": "offers"})).unwrap()
    }

    fn take(&self, app: &App, aliases: &[&String], digest: &Value) -> Result<Value, (u16, String)> {
        take(app, &json!({"number": self.number, "rowId": self.key, "from": "offers", "aliases": aliases, "digest": digest}))
    }
}

#[test]
fn preview_shows_each_offer_as_it_would_be_written_and_take_writes_the_chosen_ones_alone() {
    let folder = TestFolder::new("take-offers");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let o = Offered::new(&app, LINE);
    let shown = o.shown(&app);
    assert_eq!((&shown["number"], &shown["rowId"], &shown["from"]), (&json!(o.number), &json!(o.key), &json!("offers")));
    let rows: Vec<(String, String, bool)> = shown["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["alias"].as_str().unwrap().to_string(),
                row["status"].as_str().unwrap().to_string(),
                row["checked"] == json!(true),
            )
        })
        .collect();
    let want = [(&o.kv, "ready", true), (&o.flash, "ready", true), (&o.ctx, "ready", true), (&o.seed, "none", false)];
    let want: Vec<(String, String, bool)> = want.iter().map(|(a, s, c)| ((*a).clone(), s.to_string(), *c)).collect();
    assert_eq!(rows, want);
    assert_eq!(shown["rows"][0]["source"], json!({"words": ["--kv", "{v}"], "choices": ["fp16", "q8_0", "int8"]}));
    assert_eq!(shown["rows"][3]["none"], json!("no such flag"));
    assert_eq!(shown["rows"][0]["name"], json!("KV type"));
    assert!(shown["digest"].as_str().is_some_and(|digest| digest.len() == 64), "{shown}");

    let other_before: Vec<Value> = [&o.kv, &o.flash, &o.ctx].iter().map(|a| commands_of(&app, a)).collect();
    let taken = o.take(&app, &[&o.kv, &o.ctx], &shown["digest"]).unwrap();
    assert_eq!(taken["engineId"]["number"], json!(o.number));
    assert_eq!(commands_of(&app, &o.kv)[&o.number], json!({"words": ["--kv", "{v}"], "choices": ["fp16", "q8_0", "int8"]}));
    assert_eq!(commands_of(&app, &o.ctx)[&o.number], json!({"words": ["--ctx", "{v}"]}));
    assert_eq!(commands_of(&app, &o.flash), other_before[1], "negative: the switch was not chosen and is not written");
    assert_eq!(offer_states(&app, &o.number), ["taken", "waiting", "taken", "waiting"], "the rest wait");

    // What is left waits: a second preview shows it alone, and a decline leaves it out.
    let again = o.shown(&app);
    let left: Vec<&str> = again["rows"].as_array().unwrap().iter().map(|row| row["alias"].as_str().unwrap()).collect();
    assert_eq!(left, [o.flash.as_str(), o.seed.as_str()]);
    let declined = decline(&app, &json!({"number": o.number, "rowId": o.key})).unwrap();
    assert_eq!(declined["engineId"]["number"], json!(o.number));
    assert_eq!(offer_states(&app, &o.number), ["taken", "declined", "taken", "declined"]);
    assert_eq!(o.shown(&app)["rows"], json!([]));
    assert!(app.admin.save_if_touched());
    let restarted = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    assert_eq!(offer_states(&restarted, &o.number), ["taken", "declined", "taken", "declined"], "a restart reads the same");
}

#[test]
fn take_writes_all_the_chosen_rows_or_none() {
    let folder = TestFolder::new("take-all-or-none");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let o = Offered::new(&app, LINE);
    let shown = o.shown(&app);
    let before = (entries(&app), offer_states(&app, &o.number));
    let refused = o.take(&app, &[&o.kv, &o.ctx, &o.seed], &shown["digest"]).unwrap_err();
    assert_eq!(refused.0, 400, "a row with no command cannot be taken: {refused:?}");
    assert!(refused.1.contains(&o.seed), "the refusal names the alias: {refused:?}");
    assert_eq!((entries(&app), offer_states(&app, &o.number)), before, "nothing written");

    // A command a person wrote on /params meanwhile: the row says it is there, and the old digest no longer holds.
    app.admin.saving(|doc| doc["paramEntries"][&o.ctx]["commands"][&o.number] = json!({"words": ["--context", "{v}"]}));
    let changed = o.take(&app, &[&o.kv], &shown["digest"]).unwrap_err();
    assert_eq!(changed.0, 409, "{changed:?}");
    let fresh = o.shown(&app);
    let ctx_row = fresh["rows"].as_array().unwrap().iter().find(|row| row["alias"] == json!(o.ctx)).unwrap().clone();
    assert_eq!((&ctx_row["status"], &ctx_row["checked"]), (&json!("exists"), &json!(false)), "{ctx_row}");
    assert_eq!(ctx_row["target"], json!({"words": ["--context", "{v}"]}));
    let over = o.take(&app, &[&o.ctx], &fresh["digest"]).unwrap_err();
    assert_eq!(over.0, 409, "a command that is there is never written over: {over:?}");
    assert_eq!(commands_of(&app, &o.ctx)[&o.number], json!({"words": ["--context", "{v}"]}));
}

#[test]
fn a_changed_offer_or_a_row_made_again_refuses_the_old_window() {
    let folder = TestFolder::new("take-digest");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let o = Offered::new(&app, LINE);
    let shown = o.shown(&app);
    put(&app, &json!({"number": o.number, "rowId": o.key, "commandOffers": [{"alias": o.kv, "command": {"words": ["--kv", "{v}"], "choices": ["fp16"]}}]})).unwrap();
    let before = entries(&app);
    let changed = o.take(&app, &[&o.kv], &shown["digest"]).unwrap_err();
    assert_eq!(changed.0, 409, "{changed:?}");
    assert_eq!(entries(&app), before, "nothing written");
    let missing = take(&app, &json!({"number": o.number, "rowId": o.key, "from": "offers", "aliases": [o.kv]})).unwrap_err();
    assert_eq!(missing.0, 400, "the digest is asked: {missing:?}");
    let no_key =
        take(&app, &json!({"number": o.number, "from": "offers", "aliases": [o.kv], "digest": shown["digest"]})).unwrap_err();
    assert_eq!(no_key.0, 400, "the key is asked: {no_key:?}");

    // The ID removed and made again with the same fields and offers: the same number, the old key and digest refused.
    let old = o.shown(&app);
    app.admin.saving(|doc| EngineIds::remove(doc, &app.runners, &json!({"number": o.number}))).unwrap();
    let again = o.again(&app);
    assert_eq!(again.number, o.number);
    let before = (entries(&app), offer_states(&app, &again.number));
    let stale = take(
        &app,
        &json!({"number": o.number, "rowId": o.key, "from": "offers", "aliases": [again.ctx], "digest": old["digest"]}),
    )
    .unwrap_err();
    assert_eq!(stale.0, 409, "{stale:?}");
    let stale_decline = decline(&app, &json!({"number": o.number, "rowId": o.key})).unwrap_err();
    assert_eq!(stale_decline.0, 409, "{stale_decline:?}");
    assert_eq!((entries(&app), offer_states(&app, &again.number)), before, "the new row and the dictionary are as they were");
}

#[test]
fn commands_of_another_id_go_as_shown_and_a_source_made_again_is_refused() {
    let folder = TestFolder::new("take-from-id");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let o = Offered::new(&app, LINE);
    // A second version of the same engine, and another engine: the window checks all of the first's rows, none of the second's.
    let (same, same_key) = own_line(&app, LINE);
    let other = put(&app, &json!({"engine": "vllm"})).unwrap()["engineId"].clone();
    let shown = o.shown(&app);
    o.take(&app, &[&o.kv, &o.ctx], &shown["digest"]).unwrap();
    let from_same = preview(&app, &json!({"number": same, "from": o.number})).unwrap();
    assert_eq!(from_same["fromRowId"], json!(o.key));
    let checked: Vec<bool> = from_same["rows"].as_array().unwrap().iter().map(|row| row["checked"] == json!(true)).collect();
    assert_eq!(checked, [true, true], "{from_same}");
    let from_other = preview(&app, &json!({"number": other["number"], "from": o.number})).unwrap();
    assert!(from_other["rows"].as_array().unwrap().iter().all(|row| row["checked"] == json!(false)), "{from_other}");
    let sources: Vec<&str> = from_same["sources"].as_array().unwrap().iter().map(|s| s["from"].as_str().unwrap()).collect();
    assert_eq!(sources[0], "offers", "{from_same}");
    assert_eq!(sources[1], o.number, "the same engine's IDs first: {from_same}");

    let body = |from_key: &str, digest: &Value| json!({"number": same, "rowId": same_key, "from": o.number, "fromRowId": from_key, "aliases": [o.kv], "digest": digest});
    let no_source_key = take(
        &app,
        &json!({"number": same, "rowId": same_key, "from": o.number, "aliases": [o.kv], "digest": from_same["digest"]}),
    );
    assert_eq!(no_source_key.unwrap_err().0, 400);
    take(&app, &body(&o.key, &from_same["digest"])).unwrap();
    assert_eq!(commands_of(&app, &o.kv)[&same], commands_of(&app, &o.kv)[&o.number]);
    let stale = take(&app, &body("r-0000000000000000", &from_same["digest"])).unwrap_err();
    assert_eq!(stale.0, 409, "the source made again: {stale:?}");
}

fn statuses(shown: &Value) -> Vec<(String, String, bool)> {
    let rows = shown["rows"].as_array().unwrap().iter();
    rows.map(|row| {
        (row["alias"].as_str().unwrap().to_string(), row["status"].as_str().unwrap().to_string(), row["checked"] == json!(true))
    })
    .collect()
}

#[test]
fn offers_of_two_puts_add_up_and_a_person_takes_both() {
    let folder = TestFolder::new("take-two-puts");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (number, key) = own_line(&app, LINE);
    let kv = alias(&app, "KV type", json!({"type": "list"}));
    let ctx = alias(&app, "Context", json!({"type": "number", "integer": true, "min": 1, "max": 1_048_576}));
    let kv_command = json!({"words": ["--kv", "{v}"], "choices": ["fp16", "q8_0"]});
    // The agent's text asks offers only for the aliases with no command and no offer (plan 21064, rule 2): first A, then B alone.
    put(&app, &json!({"number": number, "rowId": key, "commandOffers": [{"alias": kv, "command": kv_command}]})).unwrap();
    put(
        &app,
        &json!({"number": number, "rowId": key, "commandOffers": [{"alias": ctx, "command": {"words": ["--ctx", "{v}"]}}]}),
    )
    .unwrap();
    let shown = preview(&app, &json!({"number": number, "from": "offers"})).unwrap();
    assert_eq!(statuses(&shown), [(kv.clone(), "ready".to_string(), true), (ctx.clone(), "ready".to_string(), true)], "{shown}");
    take(&app, &json!({"number": number, "rowId": key, "from": "offers", "aliases": [kv, ctx], "digest": shown["digest"]}))
        .unwrap();
    assert_eq!(commands_of(&app, &kv)[&number], kv_command);
    assert_eq!(commands_of(&app, &ctx)[&number], json!({"words": ["--ctx", "{v}"]}));
    assert_eq!(offer_states(&app, &number), ["taken", "taken"]);
}

#[test]
fn a_line_without_its_commands_place_shows_the_offers_refused_and_takes_them_once_the_place_is_back() {
    let folder = TestFolder::new("take-no-place");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let o = Offered::new(&app, LINE);
    // The operator takes `{commands}` out of the line: the offers stay (the review of !1205, 3).
    let without = "bash {adapter}/run.sh {home} --host {host} --port {port} --model {model} -- {extra}";
    put(&app, &json!({"number": o.number, "rowId": o.key, "launch": {"command": without}})).unwrap();
    assert_eq!(offer_states(&app, &o.number), ["waiting"; 4]);
    let shown = o.shown(&app);
    let refused = |alias: &String| (alias.clone(), "refused".to_string(), false);
    assert_eq!(
        statuses(&shown),
        [refused(&o.kv), refused(&o.flash), refused(&o.ctx), (o.seed.clone(), "none".to_string(), false)]
    );
    assert!(shown["rows"][0]["refusal"].as_str().is_some_and(|why| why.contains("{commands}")), "{shown}");
    let before = entries(&app);
    let taken = o.take(&app, &[&o.kv], &shown["digest"]).unwrap_err();
    assert_eq!(taken.0, 400, "the window's own digest takes nothing either: {taken:?}");
    assert!(taken.1.contains("{commands}") && taken.1.contains(&o.kv), "{taken:?}");
    assert_eq!((entries(&app), offer_states(&app, &o.number)), (before, vec!["waiting".to_string(); 4]), "nothing written");

    // The place back: the same offers are ready, and go.
    put(&app, &json!({"number": o.number, "rowId": o.key, "launch": {"command": LINE}})).unwrap();
    let back = o.shown(&app);
    let ready = |alias: &String| (alias.clone(), "ready".to_string(), true);
    assert_eq!(statuses(&back), [ready(&o.kv), ready(&o.flash), ready(&o.ctx), (o.seed.clone(), "none".to_string(), false)]);
    o.take(&app, &[&o.kv], &back["digest"]).unwrap();
    assert_eq!(commands_of(&app, &o.kv)[&o.number], json!({"words": ["--kv", "{v}"], "choices": ["fp16", "q8_0", "int8"]}));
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
    (head.lines().next().unwrap().to_string(), serde_json::from_str(answer).unwrap())
}

#[test]
fn the_line_of_the_id_says_the_flags_taken_and_no_other() {
    let folder = TestFolder::new("take-line");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5_000));
    app.admin.saving(|doc| {
        OwnerAliases::put(doc, &app.runners);
        Topology::of(doc).hosts().insert("box".to_string(), json!({"name": "Box", "scoutVersion": "2.77.0", "gpus": []}));
    });
    let o = Offered::new(&app, "{home}/serve --host {host} --port {port} --model {model} -- {commands}");
    let shown = o.shown(&app);
    o.take(&app, &[&o.kv, &o.ctx], &shown["digest"]).unwrap();
    let values = json!({o.kv.as_str(): "q8_0", o.ctx.as_str(): "8192"});
    let config = json!({"RUNNER": "polystrata", "MODEL_FILE": "Org/M-GGUF/Q4_K_M/m.gguf"});
    let body = json!({"config": config, "runnerCommand": true, "values": values, "engineId": o.number, "hostId": "box"});
    let (status, line) = asked(&app, "/api/llama-command-preview", &body);
    let tokens: Vec<&str> = line["tokens"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    assert!(line["ok"] == json!(true), "{status}: {line}");
    assert!(tokens.windows(2).any(|pair| pair == ["--kv", "q8_0"]), "{tokens:?}");
    assert!(tokens.windows(2).any(|pair| pair == ["--ctx", "8192"]), "{tokens:?}");
    assert!(!tokens.contains(&"--flash"), "negative: the switch not taken is not in the line: {tokens:?}");
}
