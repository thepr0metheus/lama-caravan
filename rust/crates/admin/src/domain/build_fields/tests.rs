use super::*;
use crate::config::fields::ConfigFields;
use crate::store::topology::Topology;
use crate::tests::{TestApp, TestFolder};
use serde_json::json;

/// A value for each field, of the kinds `admin.json` holds: text, a number, `true`, an empty text, `null`, a list, an object.
fn said(at: usize) -> Value {
    match at % 7 {
        0 => json!(format!("text {at}")),
        1 => json!(at as i64 * 1000),
        2 => json!(true),
        3 => json!(""),
        4 => Value::Null,
        5 => json!([at, "x", {"deep": at}]),
        _ => json!({"k": at, "list": [1, 2.5, "3"]}),
    }
}

/// The config of a build that holds every field of `ConfigFields::ALL`, in the order of the list turned over, and three that no `Field` names
/// among them: the order is the file's, not the list's.
fn every_field_and_three_unknown() -> Value {
    let mut config = Map::new();
    for (at, name) in ConfigFields::ALL.iter().rev().enumerate() {
        if at == 40 || at == 80 || at == 120 {
            config.insert(format!("PACKAGE_FIELD_{at}"), json!({"a": [at, null], "b": "ü"}));
        }
        config.insert((*name).to_string(), said(at));
    }
    Value::Object(config)
}

/// #678 step 2: what a build keeps is what `admin.json` held — every field, one that no `Field` names, in the same order. The text after a
/// reading and a writing is the text before.
#[test]
fn a_build_with_every_field_and_an_unknown_one_is_read_and_written_as_it_was() {
    let original = every_field_and_three_unknown();
    let text = serde_json::to_string(&original).unwrap();
    let fields = BuildFields::of_value(&serde_json::from_str(&text).unwrap());
    assert_eq!(fields.len(), ConfigFields::ALL.len() + 3, "every field and the three");
    assert_eq!(serde_json::to_string(&fields.to_value()).unwrap(), text, "the same text, the order too");
    assert_eq!(fields.get(Field::CTX_SIZE), original.get("CTX_SIZE"));
    assert_eq!(fields.get_named("PACKAGE_FIELD_40"), original.get("PACKAGE_FIELD_40"), "an unknown field is kept");
    assert_eq!(fields.names().filter(|name| name.starts_with("PACKAGE_FIELD_")).count(), 3);
    assert_eq!(fields.clone().into_map(), Coerce::fields(&original));
    assert_eq!(BuildFields::of_value(&json!("not an object")).len(), 0, "negative: no object, no field");
}

/// The same through the file: a build saved to `admin.json` with all of them and read back by `BuildFields` is written again the same, byte
/// for byte — a controller of before reads the file this one writes.
#[test]
fn a_build_read_from_admin_json_and_saved_again_leaves_the_file_as_it_was() {
    let folder = TestFolder::new("build-fields-file");
    let app = TestApp::over(&folder.path, &[]);
    let config = every_field_and_three_unknown();
    app.admin
        .saving(|doc| Topology::of(doc).put_slot("c00000001", json!({"id": "c00000001", "hostId": "box", "config": config})));
    app.admin.save().unwrap();
    let file = std::fs::read(&app.paths.admin_state_file).unwrap();
    let slot = |app: &crate::app::App| {
        app.admin
            .read(|doc| doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(|s| s.get("c00000001")).cloned())
            .unwrap()
    };
    let fields = BuildFields::of_value(&slot(&app)["config"]);
    app.admin.saving(|doc| {
        Topology::of(doc).put_slot("c00000001", json!({"id": "c00000001", "hostId": "box", "config": fields.to_value()}))
    });
    app.admin.save().unwrap();
    let again = std::fs::read(&app.paths.admin_state_file).unwrap();
    assert_eq!(again, file, "the file after the read and the write is the file before");
    let written: Value = serde_json::from_slice(&again).unwrap();
    assert_eq!(written["topology"]["serverSlots"]["c00000001"]["config"], config, "and what it holds is what was put in");
}
