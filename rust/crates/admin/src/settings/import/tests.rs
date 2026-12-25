//! A settings file is taken whole or not at all, and what it does not bring back is said.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use super::*;
use crate::tests::{TestApp, TestFolder};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Every file under `folder` with what it holds: what a refused load may not change by a byte.
fn everything(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for one in std::fs::read_dir(next).unwrap() {
            let path = one.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let held = std::fs::read(&path).unwrap();
                found.insert(path, held);
            }
        }
    }
    found
}

fn part(content: Value) -> Value {
    json!({"kind": "json", "content": content})
}

fn launch() -> Value {
    json!({"kind": "text", "content": "CTX_SIZE=\"1\"\n"})
}

fn bundle(files: Value) -> Value {
    json!({"kind": SettingsBundle::KIND, "format": SettingsBundle::FORMAT, "files": files})
}

/// A caravan with settings of its own and one account.
fn caravan(name: &str) -> (TestFolder, Arc<App>) {
    let folder = TestFolder::new(name);
    let app = TestApp::over(&folder.path, &[]);
    app.auth.create_user("operator", "a test password", "admin", 1).unwrap();
    app.admin.saving(|doc| doc.insert("hfToken".to_string(), json!("hf_x")));
    app.admin.save().unwrap();
    (folder, app)
}

/// The parts of a file are written one after another. One that no file can take is told before the first of them.
#[test]
fn a_part_that_cannot_be_taken_refuses_the_file_before_anything_is_written() {
    let (folder, app) = caravan("settings-wrong-part");
    let before = everything(&folder.path);
    for (name, wrong) in [
        ("admin-state", part(json!([]))),
        ("admin-state", part(json!("hf_y"))),
        ("agent-proxies", part(json!([{"id": "c1"}]))),
        ("cloud-providers", part(json!(5))),
        ("model-catalog", part(json!(true))),
        ("controller-config", part(json!({"CTX_SIZE": "1"}))),
    ] {
        let mut files = json!({"controller-config": launch(), "admin-state": part(json!({"hfToken": "hf_y"}))});
        files[name] = wrong;
        let file = bundle(files);
        let desk = SettingsBundle::of(&app);
        for said in [desk.preview_import(&file), desk.apply(&file, "")] {
            let refused = said.unwrap_err().message;
            assert!(refused.contains(name), "the part is named, {name}: {refused}");
        }
        assert!(everything(&folder.path) == before, "{name}: something was written");
    }
}

/// The accounts and the cloud keys come last. A passphrase typed wrong, or accounts that are none, left the rest of the file loaded and said that nothing was.
#[test]
fn accounts_that_do_not_open_refuse_the_file_before_anything_is_written() {
    let (folder, app) = caravan("settings-wrong-passphrase");
    let desk = SettingsBundle::of(&app);
    let files = json!({"admin-state": part(json!({"hfToken": "hf_y"})), "provider-secrets": part(json!({"accounts": {}}))});
    let locked = SettingsBundle::encrypt_credentials(bundle(files), "the right words").unwrap();
    let database = |content: &str| {
        bundle(json!({"admin-state": part(json!({"hfToken": "hf_y"})), "auth-db": {"kind": "base64", "content": content}}))
    };
    let before = everything(&folder.path);
    for (file, passphrase, why) in [
        (locked.clone(), "other words", "wrong passphrase"),
        (database("no base64 %"), "", "is not base64"),
        (database(&Base64Std::encode(b"no database")), "", "not a SQLite file"),
    ] {
        let refused = desk.apply(&file, passphrase).unwrap_err().message;
        assert!(refused.contains(why), "{why}: {refused}");
        assert!(everything(&folder.path) == before, "{refused}: something was written");
    }
    let said = desk.apply(&locked, "the right words").unwrap();
    assert_eq!(said["written"], json!(["admin-state", "provider-secrets"]), "negative: the right words open it");
    assert_eq!(app.admin.read(|doc| doc["hfToken"].clone()), "hf_y");
}

/// A file made without secrets has a mark in the place of each. The caravan puts back those it holds; the others stay empty, and the answer names them
/// as the export did.
#[test]
fn a_secret_neither_the_file_nor_the_caravan_holds_is_named() {
    let (_folder, app) = caravan("settings-emptied");
    let desk = SettingsBundle::of(&app);
    let mark = SettingsBundle::REDACTED;
    let clients = |keys: [&str; 2]| part(json!({"routes": [{"id": "c1", "apiKey": keys[0]}, {"id": "c2", "apiKey": keys[1]}]}));
    let file = bundle(json!({"admin-state": part(json!({"hfToken": mark})), "agent-proxies": clients([mark, mark])}));
    desk.apply(&bundle(json!({"agent-proxies": clients(["key of c1", ""])})), "").unwrap();
    let left = json!(["agent-proxies.routes[c2].apiKey"]);
    assert_eq!(desk.preview_import(&file).unwrap()["emptied"], left, "before the load");
    assert_eq!(desk.apply(&file, "").unwrap()["emptied"], left, "and after it");
    assert_eq!(app.admin.read(|doc| doc["hfToken"].clone()), "hf_x", "what the caravan holds stays");
    let whole = bundle(json!({"admin-state": part(json!({"hfToken": mark})), "agent-proxies": clients([mark, "key of c2"])}));
    assert_eq!(desk.preview_import(&whole).unwrap().get("emptied"), None, "negative: nothing is lost, and nothing is said");
    app.admin.saving(|doc| doc.insert("hfToken".to_string(), json!("")));
    app.admin.save().unwrap();
    assert_eq!(desk.preview_import(&whole).unwrap()["emptied"], json!(["admin-state.hfToken"]));
}
