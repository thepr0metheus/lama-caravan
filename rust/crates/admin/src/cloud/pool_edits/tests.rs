//! The reader door's bypass switch (issue #283): written only when the body names it as a boolean, so a cut cannot reset it.
use super::*;
use crate::tests::{TestApp, TestFolder};

/// A board whose cloud file names a reader the facts say takes pictures, as `pool_state`'s reading does.
fn board() -> (TestFolder, std::sync::Arc<crate::app::App>) {
    let folder = TestFolder::new("reader-bypass-door");
    let app = TestApp::over(&folder.path, &[]);
    app.cloud_file
        .write(&json!({
            "accounts": [{"id": "chatgpt-subscription", "accountType": "openai-subscription"}],
            "pools": [],
            "addedModels": {"chatgpt-subscription": ["gpt-6-luna"]},
        }))
        .unwrap();
    app.secrets_file.write(&json!({"chatgpt-subscription": "key"})).unwrap();
    (folder, app)
}

fn held(app: &crate::app::App) -> Value {
    app.cloud_file.read(&app.stamp()).map(|v| (*v).clone()).unwrap_or(json!({}))
}

#[test]
fn the_switch_is_written_only_when_the_body_names_it_as_a_boolean() {
    let (_folder, app) = board();
    let desk = PoolDesk::of(&app);
    // Toggling sends the switch beside the name (issue #283): both are written, so the name is kept while the reading stops.
    desk.set_reader(&json!({"reader": "gpt-6-luna", "readerBypass": false})).unwrap();
    assert_eq!(held(&app)["reader"], json!("gpt-6-luna"));
    assert_eq!(held(&app)["readerBypass"], json!(false));
    // Cutting the cable sends a name (or nothing) alone: a save that does not name the switch must not reset it.
    desk.set_reader(&json!({"reader": null})).unwrap();
    assert!(held(&app).get("reader").is_none(), "nothing named is written as nothing");
    assert_eq!(held(&app)["readerBypass"], json!(false), "the switch survives a cut it was not part of");
    // Turning it back on needs no re-naming: the name is still the one the operator gave.
    desk.set_reader(&json!({"reader": "gpt-6-luna", "readerBypass": true})).unwrap();
    assert_eq!(held(&app)["readerBypass"], json!(true));
    // Negative: a non-boolean is not the board's decision and is not written — the file keeps booleans only.
    desk.set_reader(&json!({"reader": "gpt-6-luna", "readerBypass": "false"})).unwrap();
    assert_eq!(held(&app)["readerBypass"], json!(true), "a string is not a switch");
}

// The row's place in a pool: before or after the one named, and the end when neither is said.

fn pool() -> Value {
    json!({"id": "p", "steps": [{"id": "r1"}, {"id": "r2"}, {"id": "r3"}]})
}
fn ids(pool: &Value) -> Vec<String> {
    pool["steps"].as_array().unwrap().iter().map(|r| Coerce::text(r.get("id"))).collect()
}

#[test]
fn a_row_lands_before_or_after_the_one_named() {
    let mut p = pool();
    PoolDesk::insert_row(&mut p, json!({"id": "new"}), Some(&json!({"row": "r2", "before": true})));
    assert_eq!(ids(&p), ["r1", "new", "r2", "r3"]);
    let mut p = pool();
    PoolDesk::insert_row(&mut p, json!({"id": "new"}), Some(&json!({"row": "r2", "before": false})));
    assert_eq!(ids(&p), ["r1", "r2", "new", "r3"]);
}

#[test]
fn without_a_place_or_with_a_gone_row_the_row_goes_to_the_end() {
    let mut p = pool();
    PoolDesk::insert_row(&mut p, json!({"id": "new"}), None);
    assert_eq!(ids(&p), ["r1", "r2", "r3", "new"]);
    let mut p = pool();
    PoolDesk::insert_row(&mut p, json!({"id": "new"}), Some(&json!({"row": "gone", "before": true})));
    assert_eq!(ids(&p), ["r1", "r2", "r3", "new"]);
}
