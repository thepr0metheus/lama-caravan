//! Tests of the key of one making of an engine ID's row (`rowId`, #714): a number given again is not the same row, an old row reads with
//! a key of its number, and a request that continues a row it no longer finds changes nothing.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use crate::app::App;
use crate::domain::engine_ids::EngineIds;
use crate::store::base::Document;
use crate::tests::{HandClock, TestApp, TestFolder};
use serde_json::{Value, json};

/// The row of `number` as `GET /api/engine-ids` lists it.
fn listed(app: &App, number: &str) -> Value {
    let list = app.admin.read(|doc| EngineIds::list(doc, &app.runners)).unwrap();
    list["engineIds"].as_array().unwrap().iter().find(|row| row["number"] == json!(number)).cloned().unwrap()
}

fn put(app: &App, body: &Value) -> Result<Value, (u16, String)> {
    app.admin.saving(|doc| EngineIds::put(doc, &app.runners, body)).map_err(|refused| (refused.status, refused.message))
}

fn made(app: &App, body: &Value) -> (String, String) {
    let answer = put(app, body).unwrap();
    let row = &answer["engineId"];
    (row["number"].as_str().unwrap().to_string(), row["rowId"].as_str().unwrap().to_string())
}

fn is_fresh_key(key: &str) -> bool {
    key.strip_prefix("r-")
        .is_some_and(|hex| hex.len() == 16 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

#[test]
fn a_number_given_again_is_a_row_with_another_key() {
    let folder = TestFolder::new("row-key-again");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let fields = json!({"engine": "vllm", "name": "again"});
    let (number, first) = made(&app, &fields);
    assert!(is_fresh_key(&first), "{first}");
    assert_eq!(listed(&app, &number)["rowId"], json!(first), "the list says the key the answer said");

    app.admin.saving(|doc| EngineIds::remove(doc, &app.runners, &json!({"number": number}))).unwrap();
    let (again, second) = made(&app, &fields);
    assert_eq!(again, number, "the freed number goes to the next row (#708)");
    assert!(is_fresh_key(&second), "{second}");
    assert_ne!(second, first, "negative: the same number and the same fields are still another row");
}

#[test]
fn an_edit_keeps_the_key_and_one_with_the_key_of_another_making_changes_nothing() {
    let folder = TestFolder::new("row-key-edit");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (number, key) = made(&app, &json!({"engine": "vllm", "name": "kept"}));

    let renamed = put(&app, &json!({"number": number, "rowId": key, "name": "renamed"})).unwrap();
    assert_eq!(renamed["engineId"]["rowId"], json!(key), "an edit keeps the key");
    assert_eq!(renamed["engineId"]["name"], json!("renamed"));
    put(&app, &json!({"number": number, "name": "without key"})).unwrap();
    assert_eq!(listed(&app, &number)["name"], json!("without key"), "an edit without the key works as before");

    let before = app.admin.read(|doc| doc[EngineIds::KEY].clone());
    let refused = put(&app, &json!({"number": number, "rowId": "r-0000000000000000", "name": "other"})).unwrap_err();
    assert_eq!(refused.0, 409, "{refused:?}");
    assert!(refused.1.contains(&number), "the refusal names the row: {refused:?}");
    assert_eq!(app.admin.read(|doc| doc[EngineIds::KEY].clone()), before, "nothing written");
    let wrong = put(&app, &json!({"number": number, "rowId": 7})).unwrap_err();
    assert_eq!(wrong.0, 400, "a key is a word: {wrong:?}");
}

#[test]
fn an_old_row_reads_with_the_key_of_its_number_and_keeps_its_stored_form() {
    let folder = TestFolder::new("row-key-legacy");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let stored = json!({"next": 35, "ids": [
        {"number": "E34", "name": null, "engine": "vllm", "version": {"kind": "package"}, "place": 1}
    ]});
    app.admin.saving(|doc| doc.insert(EngineIds::KEY.to_string(), stored.clone()));
    assert_eq!(listed(&app, "E34")["rowId"], json!("legacy-E34"));
    assert_eq!(listed(&app, "E34")["rowId"], json!("legacy-E34"), "a second reading says the same key");
    let rows = app.admin.read(|doc| EngineIds::rows(doc, &app.runners)).unwrap();
    assert_eq!(rows[0].row_id(), "legacy-E34");
    assert_eq!(rows[0].json().get("rowId"), None, "the key of an old row is read, never written");

    put(&app, &json!({"number": "E34", "rowId": "legacy-E34", "name": "named"})).unwrap();
    let kept = app.admin.read(|doc| doc[EngineIds::KEY]["ids"][0].clone());
    assert_eq!(kept.get("rowId"), None, "an edit of an old row does not make it a new one: {kept}");
    assert_eq!(listed(&app, "E34")["rowId"], json!("legacy-E34"));
}

#[test]
fn a_stored_key_that_is_no_key_makes_the_table_unreadable() {
    let mut doc = Document::new();
    doc.insert(
        EngineIds::KEY.to_string(),
        json!({"next": 2, "ids": [{"number": "E1", "name": null, "engine": "vllm", "version": {"kind": "package"}, "place": 1, "rowId": "legacy-E1"}]}),
    );
    let refused = EngineIds::stored_strict(&doc).err().unwrap();
    assert_eq!(refused.status, 500, "{}", refused.message);
    assert!(refused.message.contains("E1"), "{}", refused.message);
}
