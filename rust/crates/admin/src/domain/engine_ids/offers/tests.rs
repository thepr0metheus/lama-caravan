//! Tests of an agent's offers of commands for an engine ID's aliases (`commandOffers`, #714): checked by the dictionary's rule before
//! anything is written, one offer to an alias, a word a person gave on an alias never asked again, kept by a `put` that does not name them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use crate::app::App;
use crate::domain::aliases::Aliases;
use crate::domain::engine_ids::EngineIds;
use crate::tests::{HandClock, TestApp, TestFolder};
use serde_json::{Value, json};

/// PolyStrata's line on the live caravan (#721): the commands of the aliases reach the engine through `{commands}`.
pub(crate) const LINE: &str = "bash {adapter}/run.sh {home} --host {host} --port {port} --model {model} -- {commands} {extra}";

pub(crate) fn alias(app: &App, name: &str, template: Value) -> String {
    let draft = json!({"name": name, "comment": "Offered by a test.", "group": "tabMemory", "template": template});
    app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &draft)).unwrap()["id"].as_str().unwrap().to_string()
}

pub(crate) fn put(app: &App, body: &Value) -> Result<Value, (u16, String)> {
    app.admin.saving(|doc| EngineIds::put(doc, &app.runners, body)).map_err(|refused| (refused.status, refused.message))
}

/// An engine ID of PolyStrata's kind, with `line`: its number and key.
pub(crate) fn own_line(app: &App, line: &str) -> (String, String) {
    let body =
        json!({"engine": "polystrata", "version": {"kind": "exact", "value": "v0.2.20-poly.15"}, "launch": {"command": line}});
    let made = put(app, &body).unwrap();
    (made["engineId"]["number"].as_str().unwrap().to_string(), made["engineId"]["rowId"].as_str().unwrap().to_string())
}

fn stored_row(app: &App, number: &str) -> Value {
    app.admin.read(|doc| {
        doc[EngineIds::KEY]["ids"].as_array().unwrap().iter().find(|row| row["number"] == json!(number)).cloned().unwrap()
    })
}

struct Four {
    kv: String,
    flash: String,
    ctx: String,
    mmproj: String,
}

impl Four {
    fn new(app: &App) -> Self {
        Self {
            kv: alias(app, "KV type", json!({"type": "list"})),
            flash: alias(app, "Flash", json!({"type": "boolean"})),
            ctx: alias(app, "Context", json!({"type": "number", "integer": true, "min": 1, "max": 1_048_576})),
            mmproj: alias(app, "Projector", json!({"type": "file", "extensions": [".gguf"]})),
        }
    }

    fn offers(&self) -> Value {
        json!([
            {"alias": self.kv, "command": {"words": ["--kv", "{v}"], "choices": ["fp16", "q8_0", "int8"]}},
            {"alias": self.flash, "command": {"on": ["--flash"]}},
            {"alias": self.ctx, "command": {"words": ["--ctx", "{v}"]}},
            {"alias": self.mmproj, "command": {"words": ["--mmproj", "{v}"], "places": {"card": [], "ram": ["--mmproj", "{v}"], "ssd": []}}},
        ])
    }
}

#[test]
fn every_template_offered_is_kept_waiting_and_reads_back_the_same() {
    let folder = TestFolder::new("offers-kept");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (number, key) = own_line(&app, LINE);
    let four = Four::new(&app);
    let none = json!({"alias": alias(&app, "Seed", json!({"type": "number", "integer": true, "min": 0, "max": 9})), "none": "no such flag"});
    let mut offers = four.offers();
    offers.as_array_mut().unwrap().push(none);
    let answer = put(&app, &json!({"number": number, "rowId": key, "commandOffers": offers})).unwrap();
    let listed = answer["engineId"]["commandOffers"].as_array().unwrap().clone();
    assert_eq!(listed.len(), 5);
    assert!(listed.iter().all(|offer| offer["state"] == json!("waiting")), "{listed:?}");
    assert_eq!(listed[1]["command"], json!({"on": ["--flash"], "off": []}), "kept in the dictionary's own form");
    assert_eq!(listed[4]["none"], json!("no such flag"));
    assert_eq!(stored_row(&app, &number)["commandOffers"], json!(listed), "the row keeps them, and a restart reads them back");
    let rows = app.admin.read(|doc| EngineIds::rows(doc, &app.runners)).unwrap();
    let row = rows.iter().find(|row| row.number == number).unwrap();
    assert_eq!(row.json()["commandOffers"], json!(listed));

    // A put that does not name them keeps them, as it keeps the line.
    put(&app, &json!({"number": number, "rowId": key, "name": "renamed"})).unwrap();
    assert_eq!(stored_row(&app, &number)["commandOffers"], json!(listed));
    // A list changes the offer of each alias it names, in its place; the offers it does not name still wait (the review of !1205, 2).
    put(&app, &json!({"number": number, "rowId": key, "commandOffers": [{"alias": four.ctx, "command": {"words": ["--context", "{v}"]}}]})).unwrap();
    let kept = stored_row(&app, &number)["commandOffers"].clone();
    let mut changed = listed.clone();
    changed[2] = json!({"alias": four.ctx, "command": {"words": ["--context", "{v}"]}, "state": "waiting"});
    assert_eq!(kept, json!(changed));
    // `[]` names none and changes none; `null` is no list, and an agent never drops an offer: a person declines it.
    put(&app, &json!({"number": number, "rowId": key, "commandOffers": []})).unwrap();
    assert_eq!(stored_row(&app, &number)["commandOffers"], kept);
    let dropped = put(&app, &json!({"number": number, "rowId": key, "commandOffers": null})).unwrap_err();
    assert_eq!(dropped.0, 400, "{dropped:?}");
    assert_eq!(stored_row(&app, &number)["commandOffers"], kept, "nothing written");
}

/// `count` aliases of one template, the first made as a person makes one and the rest written beside it at once, under IDs
/// `alias` never gives.
fn many_aliases(app: &App, count: usize) -> Vec<String> {
    let first = alias(app, "Seed 0", json!({"type": "number", "integer": true, "min": 0, "max": 9}));
    let rest: Vec<String> = app.admin.saving(|doc| {
        let entry = doc["paramEntries"][&first].clone();
        let entries = doc["paramEntries"].as_object_mut().unwrap();
        (1..count)
            .map(|n| {
                let id = format!("u-00000000-0000-4000-9000-{n:012}");
                let mut copy = entry.clone();
                copy["id"] = json!(id);
                copy["name"] = json!(format!("Seed {n}"));
                entries.insert(id.clone(), copy);
                id
            })
            .collect()
    });
    std::iter::once(first).chain(rest).collect()
}

#[test]
fn a_row_keeps_at_most_512_offers_and_one_more_is_refused_before_anything_is_written() {
    let folder = TestFolder::new("offers-most");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (number, key) = own_line(&app, LINE);
    let aliases = many_aliases(&app, 513);
    let offers =
        |aliases: &[String]| -> Value { aliases.iter().map(|alias| json!({"alias": alias, "none": "no such flag"})).collect() };
    let offered = |aliases: &[String]| put(&app, &json!({"number": number, "rowId": key, "commandOffers": offers(aliases)}));
    let reads = || app.admin.read(|doc| EngineIds::list(doc, &app.runners)).map(|_| ()).map_err(|refused| refused.status);
    // One offer a person declined, then 512 new beside it: 513 in the row (the review of !1205, 1).
    offered(&aliases[..1]).unwrap();
    app.admin.saving(|doc| EngineIds::offers_decline(doc, &app.runners, &json!({"number": number, "rowId": key}))).unwrap();
    let before = stored_row(&app, &number);
    let over = offered(&aliases[1..]).unwrap_err();
    assert_eq!(over.0, 400, "{over:?}");
    assert!(over.1.contains("512"), "{over:?}");
    assert_eq!(stored_row(&app, &number), before, "nothing written");
    assert_eq!(reads(), Ok(()), "the whole table reads");
    // 511 new: 512 in the row, the most a row keeps.
    let most = offered(&aliases[1..512]).unwrap();
    assert_eq!(most["engineId"]["commandOffers"].as_array().unwrap().len(), 512);
    // One more, alone in its put: 513 again.
    let before = stored_row(&app, &number);
    let one_more = offered(&aliases[512..]).unwrap_err();
    assert_eq!(one_more.0, 400, "{one_more:?}");
    assert_eq!(stored_row(&app, &number), before, "nothing written");
    assert_eq!(reads(), Ok(()), "the whole table reads");
}

#[test]
fn a_row_without_offers_says_none() {
    let folder = TestFolder::new("offers-none");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (number, _) = own_line(&app, LINE);
    assert_eq!(stored_row(&app, &number).get("commandOffers"), None, "an old caravan reads the row as it wrote it");
    let listed = app.admin.read(|doc| EngineIds::list(doc, &app.runners)).unwrap();
    let row = listed["engineIds"].as_array().unwrap().iter().find(|row| row["number"] == json!(number)).cloned().unwrap();
    assert_eq!(row["commandOffers"], json!([]));
}

#[test]
fn an_offer_the_dictionary_would_refuse_is_refused_by_its_alias_and_nothing_is_written() {
    let folder = TestFolder::new("offers-refused");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (number, key) = own_line(&app, LINE);
    let four = Four::new(&app);
    let before = stored_row(&app, &number);
    let refused = |offers: Value| put(&app, &json!({"number": number, "rowId": key, "commandOffers": offers})).unwrap_err();

    let no_choices = refused(json!([{"alias": four.kv, "command": {"words": ["--kv", "{v}"]}}]));
    assert_eq!(no_choices.0, 400, "{no_choices:?}");
    assert!(no_choices.1.contains(&four.kv), "the refusal names the alias: {no_choices:?}");
    let twice =
        refused(json!([{"alias": four.ctx, "command": {"words": ["--ctx", "{v}"]}}, {"alias": four.ctx, "none": "again"}]));
    assert_eq!(twice.0, 400, "{twice:?}");
    assert!(twice.1.contains(&four.ctx), "{twice:?}");
    let unknown = refused(json!([{"alias": "u-00000000-0000-4000-8000-0000000000ff", "none": "no flag"}]));
    assert_eq!(unknown.0, 404, "{unknown:?}");
    let operator = refused(json!([{"alias": four.ctx, "command": {"words": ["--lora", "{v}"]}}]));
    assert_eq!(operator.0, 403, "a flag the operator keeps: {operator:?}");
    let long = refused(json!([{"alias": four.ctx, "none": "x".repeat(201)}]));
    assert_eq!(long.0, 400, "{long:?}");
    let both = refused(json!([{"alias": four.ctx, "none": "x", "command": {"words": ["--ctx", "{v}"]}}]));
    assert_eq!(both.0, 400, "{both:?}");
    let not_list = refused(json!({"alias": four.ctx}));
    assert_eq!(not_list.0, 400, "{not_list:?}");
    assert_eq!(stored_row(&app, &number), before, "nothing written");
}

#[test]
fn a_line_without_its_commands_place_takes_no_offers() {
    let folder = TestFolder::new("offers-no-place");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (number, key) = own_line(&app, "bash {adapter}/run.sh --port {port} --model {model}");
    let ctx = alias(&app, "Context", json!({"type": "number", "integer": true, "min": 1, "max": 9}));
    let refused =
        put(&app, &json!({"number": number, "rowId": key, "commandOffers": [{"alias": ctx, "none": "x"}]})).unwrap_err();
    assert_eq!(refused.0, 400);
    assert!(refused.1.contains("{commands}"), "{refused:?}");
    // Negative: the same offer goes once the line has the place.
    put(
        &app,
        &json!({"number": number, "rowId": key, "launch": {"command": LINE}, "commandOffers": [{"alias": ctx, "none": "x"}]}),
    )
    .unwrap();
}

#[test]
fn an_alias_a_person_gave_a_word_on_is_not_offered_again() {
    let folder = TestFolder::new("offers-decided");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (number, key) = own_line(&app, LINE);
    let four = Four::new(&app);
    put(&app, &json!({"number": number, "rowId": key, "commandOffers": four.offers()})).unwrap();
    // As `take` and `decline` leave them: one taken, one declined.
    app.admin.saving(|doc| {
        let rows = doc[EngineIds::KEY]["ids"].as_array_mut().unwrap();
        let row = rows.iter_mut().find(|row| row["number"] == json!(number)).unwrap();
        row["commandOffers"][0]["state"] = json!("taken");
        row["commandOffers"][1]["state"] = json!("declined");
    });
    let before = stored_row(&app, &number);
    for decided in [&four.kv, &four.flash] {
        let again = put(&app, &json!({"number": number, "rowId": key, "commandOffers": [{"alias": decided, "none": "again"}]}))
            .unwrap_err();
        assert_eq!(again.0, 409, "{again:?}");
        assert!(again.1.contains(decided.as_str()), "{again:?}");
    }
    assert_eq!(stored_row(&app, &number), before, "nothing written");
    // A waiting one may be offered again; the decided ones stay as they are, and so does the waiting one not named.
    put(&app, &json!({"number": number, "rowId": key, "commandOffers": [{"alias": four.ctx, "none": "changed"}]})).unwrap();
    let states: Vec<(String, String)> = stored_row(&app, &number)["commandOffers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|offer| (offer["alias"].as_str().unwrap().to_string(), offer["state"].as_str().unwrap().to_string()))
        .collect();
    assert_eq!(
        states,
        [
            (four.kv.clone(), "taken".to_string()),
            (four.flash.clone(), "declined".to_string()),
            (four.ctx.clone(), "waiting".to_string()),
            (four.mmproj.clone(), "waiting".to_string())
        ]
    );
    assert_eq!(stored_row(&app, &number)["commandOffers"][2]["none"], json!("changed"));
}
