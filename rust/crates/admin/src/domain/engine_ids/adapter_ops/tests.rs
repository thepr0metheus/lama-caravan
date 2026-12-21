//! Tests of the review mark of an adapter (#714): it names the row's key, the active revision and that revision's files, and anything
//! else marks nothing; the author checked is the active revision's, after a revert too. And the rights of the owner's answer Б: any
//! agent with `engine_ids.write` changes any row, the key keeps it from a row made again or another row.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use crate::app::App;
use crate::domain::author::Author;
use crate::domain::engine_ids::EngineIds;
use crate::domain::engine_ids::offers::tests::{LINE, own_line, put};
use crate::fleet::adapter_assets::AdapterAssets;
use crate::tests::{HandClock, ReviewMark, TestApp, TestFolder};
use serde_json::{Value, json};

const WRITER: Author<'static> = Author::Agent { id: "a1", name: "Writer" };
const OTHER: Author<'static> = Author::Agent { id: "a3", name: "Other writer" };
const REVIEWER: Author<'static> = Author::Agent { id: "a2", name: "Reviewer" };

fn save(app: &App, number: &str, content: &str, author: &Author<'_>) -> Result<Value, (u16, String)> {
    let store = AdapterAssets::of(app).store();
    let file = json!({"name": "run.sh", "content": content, "executable": true});
    app.admin
        .saving(|doc| {
            EngineIds::adapter_save(doc, &app.runners, &store, &json!({"number": number, "files": [file]}), author, 5_000)
        })
        .map_err(|refused| (refused.status, refused.message))
}

fn mark(app: &App, body: &Value, reviewer: &Author<'_>) -> Result<Value, (u16, String)> {
    app.admin
        .saving(|doc| EngineIds::adapter_review(doc, &app.runners, body, reviewer, 5_001))
        .map_err(|refused| (refused.status, refused.message))
}

fn shown(app: &App, number: &str) -> Value {
    app.admin.read(|doc| ReviewMark::of(doc, &app.runners, number))
}

fn ready(app: &App, number: &str) -> bool {
    let row = app.admin.read(|doc| EngineIds::find(doc, &app.runners, number)).unwrap().unwrap();
    row.launch.unwrap().refusal().is_none()
}

fn without(body: &Value, field: &str) -> Value {
    let mut body = body.clone();
    body.as_object_mut().unwrap().remove(field);
    body
}

#[test]
fn a_mark_names_the_key_the_active_revision_and_its_files_or_marks_nothing() {
    let folder = TestFolder::new("review-mark");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5_000));
    let (number, _) = own_line(&app, LINE);
    save(&app, &number, "#!/bin/sh\necho one\n", &WRITER).unwrap();
    let first = shown(&app, &number);
    save(&app, &number, "#!/bin/sh\necho two\n", &WRITER).unwrap();
    let read = shown(&app, &number);
    assert_eq!(read["rev"], json!(2));

    for field in ["rowId", "files"] {
        let refused = mark(&app, &without(&read, field), &REVIEWER).unwrap_err();
        assert_eq!(refused.0, 400, "{field}: {refused:?}");
        assert!(refused.1.contains(field), "the refusal names the field: {refused:?}");
    }
    let old = mark(&app, &first, &REVIEWER).unwrap_err();
    assert_eq!(old.0, 409, "a revision that is not the active one: {old:?}");
    let mut other_files = read.clone();
    other_files["files"] = first["files"].clone();
    assert_eq!(mark(&app, &other_files, &REVIEWER).unwrap_err().0, 409, "the files of another revision");
    let mut extra = read.clone();
    extra["files"].as_array_mut().unwrap().push(json!({"name": "extra.sh", "sha256": "0".repeat(64)}));
    assert_eq!(mark(&app, &extra, &REVIEWER).unwrap_err().0, 409, "a file the revision does not have");
    let mut none = read.clone();
    none["files"] = json!([]);
    assert_eq!(mark(&app, &none, &REVIEWER).unwrap_err().0, 400, "a revision has files");
    assert!(!ready(&app, &number), "nothing marked: the start stays closed");

    let own = mark(&app, &read, &WRITER).unwrap_err();
    assert_eq!(own.0, 403, "its writer never marks it: {own:?}");
    let marked = mark(&app, &read, &REVIEWER).unwrap();
    assert_eq!(marked["engineId"]["launch"]["adapter"]["ready"], json!(true));
    assert!(ready(&app, &number));
}

#[test]
fn a_mark_of_a_row_that_was_made_again_is_refused() {
    let folder = TestFolder::new("review-mark-again");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5_000));
    let (number, _) = own_line(&app, LINE);
    save(&app, &number, "#!/bin/sh\necho one\n", &WRITER).unwrap();
    let old = shown(&app, &number);
    app.admin.saving(|doc| EngineIds::remove(doc, &app.runners, &json!({"number": number}))).unwrap();
    let (again, _) = own_line(&app, LINE);
    assert_eq!(again, number);
    save(&app, &number, "#!/bin/sh\necho other\n", &WRITER).unwrap();
    assert_eq!(shown(&app, &number)["rev"], json!(1), "the new row's revisions start at 1 again");
    let refused = mark(&app, &old, &REVIEWER).unwrap_err();
    assert_eq!(refused.0, 409, "{refused:?}");
    let mut same_files = old.clone();
    same_files["files"] = shown(&app, &number)["files"].clone();
    assert_eq!(mark(&app, &same_files, &REVIEWER).unwrap_err().0, 409, "the key alone refuses it");
    assert!(!ready(&app, &number));
}

#[test]
fn after_a_revert_the_author_checked_is_the_active_revisions_and_a_marked_revision_starts_again() {
    let folder = TestFolder::new("review-mark-revert");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5_000));
    let (number, key) = own_line(&app, LINE);
    save(&app, &number, "#!/bin/sh\necho by-x\n", &WRITER).unwrap();
    save(&app, &number, "#!/bin/sh\necho by-other\n", &OTHER).unwrap();
    mark(&app, &shown(&app, &number), &WRITER).unwrap();
    assert!(ready(&app, &number), "revision 2, by another writer, marked by the first");

    let revert = |rev: u64| {
        app.admin.saving(|doc| EngineIds::adapter_revert(doc, &app.runners, &json!({"number": number, "rowId": key, "rev": rev})))
    };
    revert(1).unwrap();
    assert!(!ready(&app, &number), "revision 1 was never marked");
    assert_eq!(mark(&app, &shown(&app, &number), &WRITER).unwrap_err().0, 403, "its writer: the active revision is theirs");
    mark(&app, &shown(&app, &number), &OTHER).unwrap();
    assert!(ready(&app, &number));
    revert(2).unwrap();
    assert!(ready(&app, &number), "a revision marked before starts again without a new mark");
}

#[test]
fn answer_b_any_writer_changes_any_row_and_the_key_keeps_it_on_the_one_it_names() {
    let folder = TestFolder::new("rights-answer-b");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5_000));
    let (first, first_key) = own_line(&app, LINE);
    let (second, second_key) = own_line(&app, LINE);
    save(&app, &first, "#!/bin/sh\necho x\n", &WRITER).unwrap();
    save(&app, &first, "#!/bin/sh\necho y\n", &OTHER).unwrap();
    let crossed = put(&app, &json!({"number": second, "rowId": first_key, "name": "crossed"})).unwrap_err();
    assert_eq!(crossed.0, 409, "the key of another row: {crossed:?}");
    let saved = save(&app, &second, "#!/bin/sh\necho z\n", &WRITER).unwrap();
    assert_eq!(saved["engineId"]["number"], json!(second), "a writer saves on any row");
    let store = AdapterAssets::of(&app).store();
    let file = json!({"name": "run.sh", "content": "#!/bin/sh\n", "executable": true});
    let refused = app.admin.saving(|doc| {
        let body = json!({"number": second, "rowId": first_key, "files": [file]});
        EngineIds::adapter_save(doc, &app.runners, &store, &body, &WRITER, 5_000)
    });
    assert_eq!(refused.unwrap_err().status, 409, "a revision for the row it names, not another");
    put(&app, &json!({"number": second, "rowId": second_key, "name": "kept"})).unwrap();
}

#[test]
fn an_agent_never_erases_a_line_and_its_adapter() {
    let folder = TestFolder::new("agent-launch-null");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5_000));
    let (number, key) = own_line(&app, LINE);
    save(&app, &number, "#!/bin/sh\necho x\n", &WRITER).unwrap();
    let before = app.admin.read(|doc| doc[EngineIds::KEY].clone());
    let erase = json!({"number": number, "rowId": key, "launch": null});
    let refused = app.admin.saving(|doc| EngineIds::put_as_agent(doc, &app.runners, &erase)).unwrap_err();
    assert_eq!(refused.status, 409, "{}", refused.message);
    assert_eq!(app.admin.read(|doc| doc[EngineIds::KEY].clone()), before, "the line and its adapter are in place");
    // The same line again carries the adapter over, as before.
    let same = json!({"number": number, "rowId": key, "launch": {"command": LINE}});
    let kept = app.admin.saving(|doc| EngineIds::put_as_agent(doc, &app.runners, &same)).unwrap();
    assert_eq!(kept["engineId"]["launch"]["adapter"]["current"], json!(1));
}
