//! Tests for #692 step 2: the notes of an alias's values (`valueNotes`). One row is `{value, note}`; the rows keep their order; a number,
//! a file or a text row is a hint the value rules of its template must accept; a switch has its two values `on` and `off`; a list row
//! names a variant whose words live in `commands[E].choices`. Nothing is written for an alias without a note.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use crate::domain::aliases::Aliases;
use crate::tests::{HandClock, TestApp, TestFolder};
use rules::AppError;
use serde_json::{Value, json};

struct Desk {
    _folder: TestFolder,
    app: std::sync::Arc<crate::app::App>,
}

impl Desk {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        Self { _folder: folder, app }
    }

    fn put(&self, body: &Value) -> Result<Value, AppError> {
        self.app.admin.saving(|doc| Aliases::put(doc, &self.app.runners, &self.app.alias_ids, body))
    }

    fn preview(&self, body: &Value) -> Value {
        self.app.admin.read(|doc| Aliases::preview(doc, &self.app.runners, body)).unwrap()
    }

    fn stored(&self, id: &str) -> Value {
        self.app.admin.read(|doc| doc["paramEntries"][id].clone())
    }
}

fn number(notes: Value) -> Value {
    json!({"name": "Context window", "comment": "How many tokens a build keeps.", "group": "tabMemory",
           "template": {"type": "number", "integer": true, "min": 512, "max": 131072},
           "commands": {"E1": {"words": ["--ctx-size", "{v}"]}}, "valueNotes": notes})
}

fn refusal_key(error: &AppError) -> Option<&'static str> {
    error.said.as_ref().map(|said| said.key)
}

#[test]
fn a_number_keeps_its_rows_in_order_and_every_reader_sees_them() {
    let desk = Desk::new("value-notes-number");
    let rows = json!([{"value": "65536", "note": "slower"}, {"value": "8192", "note": "enough for chat"}]);
    let saved = desk.put(&number(rows.clone())).unwrap();
    assert_eq!(saved["alias"]["valueNotes"], rows);
    let id = saved["id"].as_str().unwrap();
    assert_eq!(desk.stored(id)["valueNotes"], rows);
    let list = desk.app.admin.read(|doc| Aliases::list(doc, &desk.app.runners)).unwrap();
    assert_eq!(list["aliases"][0]["valueNotes"], rows);
    assert_eq!(list["unread"], 0);
}

#[test]
fn an_alias_without_a_note_writes_no_field() {
    let desk = Desk::new("value-notes-none");
    for (name, notes) in [("Window one", json!([])), ("Window two", json!(null))] {
        let mut draft = number(notes);
        draft["name"] = json!(name);
        let saved = desk.put(&draft).unwrap();
        assert!(saved["alias"].get("valueNotes").is_none(), "{saved}");
        assert!(desk.stored(saved["id"].as_str().unwrap()).get("valueNotes").is_none());
    }
    let mut bare = number(json!([]));
    bare.as_object_mut().unwrap().remove("valueNotes");
    bare["name"] = json!("Another window");
    assert!(desk.put(&bare).unwrap()["alias"].get("valueNotes").is_none());
}

#[test]
fn a_save_without_the_field_keeps_the_notes_and_an_empty_list_clears_them() {
    let desk = Desk::new("value-notes-keep");
    let rows = json!([{"value": "8192", "note": "chat"}]);
    let saved = desk.put(&number(rows.clone())).unwrap();
    let id = saved["id"].as_str().unwrap();
    // A writer that does not know the field (an old client, an agent) leaves the words of the owner alone, as a `null` does.
    for absent in [None, Some(Value::Null)] {
        let mut again = number(json!([]));
        again["id"] = saved["id"].clone();
        again["comment"] = json!("Another comment.");
        match absent {
            None => {
                again.as_object_mut().unwrap().remove("valueNotes");
            }
            Some(null) => again["valueNotes"] = null,
        }
        let kept = desk.put(&again).unwrap();
        assert_eq!(kept["alias"]["valueNotes"], rows, "{kept}");
        assert_eq!(desk.stored(id)["valueNotes"], rows);
        // The preview says what the save will do.
        assert_eq!(desk.preview(&again)["ok"], json!(true));
    }
    // Only an explicit empty list clears them.
    let mut clear = number(json!([]));
    clear["id"] = saved["id"].clone();
    assert!(desk.put(&clear).unwrap()["alias"].get("valueNotes").is_none());
    assert!(desk.stored(id).get("valueNotes").is_none());
}

#[test]
fn notes_kept_by_a_save_without_the_field_must_still_pass_the_alias() {
    let desk = Desk::new("value-notes-keep-checked");
    let saved = desk.put(&number(json!([{"value": "8192", "note": "chat"}]))).unwrap();
    // The bounds move under a kept row: the save is refused with the key of the bound, not stored as a row nobody can read.
    let mut narrow = number(json!([]));
    narrow["id"] = saved["id"].clone();
    narrow["template"] = json!({"type": "number", "integer": true, "min": 512, "max": 4096});
    narrow.as_object_mut().unwrap().remove("valueNotes");
    let error = desk.put(&narrow).unwrap_err();
    assert_eq!(refusal_key(&error), Some("trainMaximum"), "{error:?}");
    // A new kind of value is not the old one: the rows of a number are not rows of a text, so nothing is kept.
    let mut other = narrow.clone();
    other["template"] = json!({"type": "text"});
    assert!(desk.put(&other).unwrap()["alias"].get("valueNotes").is_none());
}

#[test]
fn a_number_row_the_bounds_of_the_alias_refuse_is_a_keyed_400() {
    let desk = Desk::new("value-notes-number-refused");
    for (value, key) in [("100", "trainMinimum"), ("200000", "trainMaximum"), ("1.5", "bvNotInteger"), ("many", "bvNotNumber")] {
        let error = desk.put(&number(json!([{"value": value, "note": "x"}]))).unwrap_err();
        assert_eq!(error.status, 400, "{value}");
        assert_eq!(refusal_key(&error), Some(key), "{value}: {error:?}");
    }
    let preview = desk.preview(&number(json!([{"value": "100", "note": "x"}])));
    assert_eq!(preview["ok"], json!(false));
    assert_eq!(preview["refusal"]["key"], json!("trainMinimum"));
}

#[test]
fn a_file_row_must_end_as_the_alias_says_and_a_text_row_must_fit() {
    let desk = Desk::new("value-notes-file-text");
    let file = |name: &str, value: &str| {
        json!({"name": name, "comment": "A LoRA file.", "group": "tabMemory",
               "template": {"type": "file", "extensions": [".gguf"]},
               "commands": {"E1": {"words": ["--lora", "{v}"]}}, "valueNotes": [{"value": value, "note": "Russian"}]})
    };
    assert!(desk.put(&file("Adapter", "/lora/ru.gguf")).is_ok());
    let error = desk.put(&file("Adapter two", "/lora/ru.bin")).unwrap_err();
    assert_eq!((error.status, refusal_key(&error)), (400, Some("bvFileExtension")));

    let text = |name: &str, value: &str| {
        json!({"name": name, "comment": "A system prompt.", "group": "tabChat",
               "template": {"type": "text"},
               "commands": {"E1": {"words": ["--system-prompt", "{v}"]}}, "valueNotes": [{"value": value, "note": "short"}]})
    };
    assert!(desk.put(&text("Prompt", "Answer briefly.")).is_ok());
    let error = desk.put(&text("Prompt two", &"x".repeat(161))).unwrap_err();
    assert_eq!((error.status, refusal_key(&error)), (400, Some("bvTextLength")));
}

#[test]
fn a_switch_has_only_on_and_off_and_an_empty_row_says_nothing() {
    let desk = Desk::new("value-notes-switch");
    let switch = |name: &str, notes: Value| {
        json!({"name": name, "comment": "Chat template engine.", "group": "tabChat",
               "template": {"type": "boolean"},
               "commands": {"E1": {"on": ["--jinja"], "off": ["--no-jinja"]}}, "valueNotes": notes})
    };
    let saved = desk.put(&switch("Jinja", json!([{"value": "off", "note": "plain"}, {"value": "on", "note": "fast"}]))).unwrap();
    assert_eq!(saved["alias"]["valueNotes"], json!([{"value": "off", "note": "plain"}, {"value": "on", "note": "fast"}]));
    let error = desk.put(&switch("Jinja two", json!([{"value": "true", "note": "fast"}]))).unwrap_err();
    assert_eq!((error.status, refusal_key(&error)), (400, Some("bvNotSwitch")));
    let blank = desk.put(&switch("Jinja three", json!([{"value": "on", "note": ""}, {"value": "off", "note": "  "}]))).unwrap();
    assert!(blank["alias"].get("valueNotes").is_none(), "{blank}");
}

#[test]
fn a_list_note_belongs_to_the_value_and_stays_when_no_engine_id_names_the_variant() {
    let desk = Desk::new("value-notes-list");
    let list = |choices: Value, notes: Value| {
        json!({"name": "Split mode", "comment": "How to split a model.", "group": "tabMemory",
               "template": {"type": "list"},
               "commands": {"E1": {"words": ["--split-mode", "{v}"], "choices": choices}}, "valueNotes": notes})
    };
    let notes = json!([{"value": "layer", "note": "by layers"}, {"value": "row", "note": "by rows"}]);
    let saved = desk.put(&list(json!(["none", "layer", "row"]), notes.clone())).unwrap();
    assert_eq!(saved["alias"]["valueNotes"], notes);
    // `row` leaves the only ID that had it: its words stay, as they came, until a save leaves them out.
    let mut again = list(json!(["none", "layer"]), notes.clone());
    again["id"] = saved["id"].clone();
    assert_eq!(desk.put(&again).unwrap()["alias"]["valueNotes"], notes);
    // A variant with no words says nothing: it is not kept.
    again["valueNotes"] = json!([{"value": "none", "note": ""}, {"value": "layer", "note": "by layers"}]);
    assert_eq!(desk.put(&again).unwrap()["alias"]["valueNotes"], json!([{"value": "layer", "note": "by layers"}]));
}

#[test]
fn rows_the_server_cannot_read_one_way_are_refused_with_words() {
    let desk = Desk::new("value-notes-shape");
    let refused = |notes: Value, words: &str| {
        let error = desk.put(&number(notes)).unwrap_err();
        assert_eq!(error.status, 400, "{words}");
        assert!(error.message.contains(words), "{}: {}", words, error.message);
    };
    refused(json!("8192"), "valueNotes must be a list");
    refused(json!([8192]), "must be an object");
    refused(json!([{"value": 8192, "note": "x"}]), "value must be text");
    refused(json!([{"value": "8192", "note": 5}]), "note must be text");
    refused(json!([{"value": "8192", "note": "a"}, {"value": "8192", "note": "b"}]), "listed twice");
    refused(json!([{"value": "8192", "note": "x".repeat(401)}]), "note must be at most 400 characters");
    refused(json!([{"value": "8192", "note": "tab\there"}]), "control characters");
    refused(json!([{"value": "8192", "note": "x", "color": "red"}]), "unknown field");
    let many: Vec<Value> = (1000..1065).map(|n| json!({"value": n.to_string(), "note": "x"})).collect();
    refused(json!(many), "at most 64 rows");
}

#[test]
fn a_hint_with_no_words_is_a_row_with_an_empty_note() {
    let desk = Desk::new("value-notes-hint");
    let saved = desk.put(&number(json!([{"value": "8192"}, {"value": "4096", "note": null}]))).unwrap();
    assert_eq!(saved["alias"]["valueNotes"], json!([{"value": "8192", "note": ""}, {"value": "4096", "note": ""}]));
}

#[test]
fn a_note_with_new_lines_keeps_them_and_is_trimmed() {
    let desk = Desk::new("value-notes-lines");
    let saved = desk.put(&number(json!([{"value": "8192", "note": "  fast\r\nenough for chat \n"}]))).unwrap();
    assert_eq!(saved["alias"]["valueNotes"], json!([{"value": "8192", "note": "fast\nenough for chat"}]));
}

#[test]
fn a_stored_row_with_a_bad_note_list_is_unread_not_a_crash() {
    let desk = Desk::new("value-notes-unread");
    let saved = desk.put(&number(json!([{"value": "8192", "note": "chat"}]))).unwrap();
    let id = saved["id"].as_str().unwrap().to_string();
    desk.app
        .admin
        .saving(|doc| {
            doc["paramEntries"][&id]["valueNotes"] = json!("not a list");
            Ok::<_, AppError>(())
        })
        .unwrap();
    let (rows, unread) = desk.app.admin.read(|doc| Aliases::rows(doc, &desk.app.runners)).unwrap();
    assert_eq!((rows.len(), unread), (0, 1));
}

#[test]
fn the_reader_ignores_a_key_it_does_not_know_so_a_release_before_this_one_reads_the_row() {
    // 2.2.7 (`f9a8ea9d1`) has no `valueNotes`; its reader takes each key it knows by name and passes the rest. A row with a key from
    // later is read whole, and the first save of that alias by 2.2.7 writes it back without the key.
    let desk = Desk::new("value-notes-rollback");
    let saved = desk.put(&number(json!([]))).unwrap();
    let id = saved["id"].as_str().unwrap().to_string();
    desk.app
        .admin
        .saving(|doc| {
            doc["paramEntries"][&id]["fromALaterRelease"] = json!([{"value": "8192"}]);
            Ok::<_, AppError>(())
        })
        .unwrap();
    let (rows, unread) = desk.app.admin.read(|doc| Aliases::rows(doc, &desk.app.runners)).unwrap();
    assert_eq!((rows.len(), unread), (1, 0));
}
