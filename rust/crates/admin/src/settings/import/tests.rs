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

/// What a file says of the last move of an engine's builds, and does not read (#772): loaded, it stopped the restarts of that engine, and /engines said an error
/// till another file came. A person hears the place and takes it out.
#[test]
fn a_last_move_that_does_not_read_refuses_the_file_before_anything_is_written() {
    let (folder, app) = caravan("settings-wrong-move");
    let desk = SettingsBundle::of(&app);
    let file =
        |record: Value| bundle(json!({"admin-state": part(json!({"hfToken": "hf_y", "engineMoves": {"sierra": record}}))}));
    let before = everything(&folder.path);
    for (key, broken) in [("last", json!({"at": "soon"})), ("last", json!([])), ("hidden", json!(7))] {
        let file = file(json!({key: broken}));
        for said in [desk.preview_import(&file), desk.apply(&file, "")] {
            let refused = said.unwrap_err().answer();
            let place = format!("engineMoves.sierra.{key}");
            assert_eq!((&refused["key"], &refused["params"]), (&json!("settingsMovesUnread"), &json!({"place": place})));
        }
        assert!(everything(&folder.path) == before, "{key}: something was written");
    }
    desk.apply(&file(json!({"last": null, "restarts": "of its day", "removal": 5})), "").unwrap();
    assert_eq!(
        app.admin.read(|doc| doc["hfToken"].clone()),
        "hf_y",
        "negative: what was under way on its day is not taken, and not read"
    );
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

/// Both refusals a person meets with a wrong file or a wrong password read in the language of the page (#772). The words stay for who asks the API.
#[test]
fn a_file_of_another_kind_and_a_wrong_passphrase_are_said_by_a_key() {
    let (_folder, app) = caravan("settings-said");
    let desk = SettingsBundle::of(&app);
    let foreign = json!({"kind": "something", "files": {}});
    let keys = bundle(json!({"provider-secrets": part(json!({"accounts": {}}))}));
    let locked = SettingsBundle::encrypt_credentials(keys, "the right words").unwrap();
    for (said, words, key) in [
        (desk.preview_import(&foreign), "this file is not a Lama Caravan settings export", "settingsForeignFile"),
        (desk.apply(&foreign, ""), "this file is not a Lama Caravan settings export", "settingsForeignFile"),
        (
            desk.apply(&locked, "other words"),
            "wrong passphrase for the credentials in this settings file",
            "settingsWrongPassword",
        ),
    ] {
        assert_eq!(said.unwrap_err().answer(), json!({"error": words, "key": key, "params": {}}));
    }
}

/// So do the rest of them (#787): a file of a format of another day, and one a part of which nobody can take. A person cannot mend a part, and hears that
/// nothing was loaded.
#[test]
fn a_file_of_another_format_and_a_damaged_one_are_said_by_a_key() {
    let (folder, app) = caravan("settings-said-damaged");
    let desk = SettingsBundle::of(&app);
    let before = everything(&folder.path);
    let of = |format: Value| json!({"kind": SettingsBundle::KIND, "format": format, "files": {}});
    let mut unsaid = of(json!(1));
    Coerce::take(&mut unsaid, "format");
    let reads = SettingsBundle::FORMAT;
    let other = |said: &str, shown: &str| {
        let words = format!("settings format {said} — this controller reads format {reads}");
        json!({"error": words, "key": "settingsOtherFormat", "params": {"format": shown, "reads": reads.to_string()}})
    };
    let damaged = |words: &str| json!({"error": words, "key": "settingsBrokenFile", "params": {}});
    let database =
        |content: String| bundle(json!({"controller-config": launch(), "auth-db": {"kind": "base64", "content": content}}));
    for (what, file, said) in [
        ("no file at all", json!("a text"), json!({"error": "not a settings file", "key": "settingsForeignFile", "params": {}})),
        ("a format to come", of(json!(9)), other("9", "9")),
        ("a format that is a text", of(json!("1")), other("'1'", "'1'")),
        ("no format", unsaid, other("None", "—")),
        ("an empty format", of(Value::Null), other("None", "—")),
        (
            "files that are a list",
            json!({"kind": SettingsBundle::KIND, "format": reads, "files": []}),
            damaged("settings file has no files section"),
        ),
        (
            "the second of its parts",
            bundle(json!({"controller-config": launch(), "admin-state": part(json!([]))})),
            damaged("admin-state in this settings file is not a JSON object"),
        ),
        (
            "accounts that are no code",
            database("no base64 %".to_string()),
            damaged("the accounts database in this settings file is not base64"),
        ),
        ("accounts that are no database", database(Base64Std::encode(b"no database")), damaged("not a SQLite file")),
    ] {
        assert_eq!(desk.apply(&file, "").unwrap_err().answer(), said, "{what}");
        // A look opens no accounts: whether they read is the load's to find out, before its first write.
        if !what.starts_with("accounts") {
            assert_eq!(desk.preview_import(&file).unwrap_err().answer(), said, "{what}: the look says it already");
        }
        assert!(everything(&folder.path) == before, "{what}: something was written");
    }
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

#[test]
fn old_router_fields_are_not_restored_by_a_settings_import() {
    let (_folder, app) = caravan("old-router-import");
    let desk = SettingsBundle::of(&app);
    let router = json!({"id":"r","name":"Garden","outputs":[{"id":"cb:p"}]});
    let mut old = router.clone();
    old["graph"] = json!({"nodes":[{"id":"n"}]});
    old["rules"] = json!({"default":"cb:p"});
    old["inputs"] = json!([]);
    let file = bundle(json!({"agent-proxies":part(json!({"routers":[old]}))}));
    desk.apply(&file, "").unwrap();
    assert_eq!(app.proxies.payload(Value::Null)["routers"], json!([router]));
    let preview = desk.preview_import(&file).unwrap();
    assert!(preview["changes"].as_array().unwrap().iter().any(|row| row["name"] == "agent-proxies" && row["action"] == "same"));
}

/// What goes on with the engines' builds is of now, not of the file's day (issue #772): today's restarts and removal of versions stay as they stand, and the
/// file's own are not brought. The last move and the hidden offer come with the file, as the builds they speak of do.
#[test]
fn a_file_brings_no_restart_and_no_removal_of_its_day_and_takes_none_of_now() {
    let (_folder, app) = caravan("settings-engine-moves");
    let desk = SettingsBundle::of(&app);
    let puts = |moves: &Value| {
        app.admin.saving(|doc| doc.insert("engineMoves".to_string(), moves.clone()));
        app.admin.save().unwrap();
    };
    let stands = || app.admin.read(|doc| doc.get("engineMoves").cloned());
    let (then, now) = (json!([{"phase": "starting"}]), json!([{"phase": "stopping"}]));
    // As the caravan keeps it: a last move that does not read refuses the file.
    let seen = json!({"number": "E2", "rowId": "r2", "version": "0.10.0"});
    let moved = |at: i64| json!({"at": at, "to": seen, "newest": "0.10.0", "builds": []});
    let of_its_day = |restarts: &Value| json!({"sierra": {"last": moved(1), "hidden": "0.9.0", "restarts": restarts}});
    let mut day = of_its_day(&then);
    day["sierra"]["removal"] = json!({"at": 1});
    day["tango"] = json!({"restarts": then});
    puts(&day);
    let (file, empty) = (desk.export(false).unwrap(), bundle(json!({"admin-state": part(json!({"hfToken": "hf_x"}))})));
    let today = json!({"sierra": {"last": moved(2), "restarts": now}, "uniform": {"removal": {"at": 2}, "hidden": "3.0"}});
    let mut both = of_its_day(&now);
    both["uniform"] = json!({"removal": {"at": 2}});
    for (file, today, left) in [
        (&file, &json!({}), Some(json!({"sierra": {"last": moved(1), "hidden": "0.9.0"}}))),
        (&file, &today, Some(both)),
        (&empty, &today, Some(json!({"sierra": {"restarts": now}, "uniform": {"removal": {"at": 2}}}))),
        (&empty, &json!({"sierra": {"last": moved(2)}}), None),
    ] {
        puts(today);
        desk.apply(file, "").unwrap();
        assert_eq!(stands(), left, "over {today}");
    }
    puts(&of_its_day(&then));
    let file = desk.export(false).unwrap();
    puts(&of_its_day(&now));
    let told = desk.preview_import(&file).unwrap();
    let admin = told["changes"].as_array().unwrap().iter().find(|row| row["name"] == "admin-state").unwrap();
    assert_eq!(admin["action"], "same", "a file that would change nothing else is said to change nothing");
}
