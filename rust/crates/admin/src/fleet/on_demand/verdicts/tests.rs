//! What the list says of a join where the machine's SSD cache has no folder for a group's files (issue #756): the refusal the add would
//! answer, heard before anything is asked. Until then the list said «may» there, of every engine's build, and the add refused.
use super::*;

/// The machine `hotel` says `cache` of its model disks from now on.
fn disks(app: &App, cache: &Value) {
    app.admin.change(|doc| doc["topology"]["hosts"]["hotel"]["modelCache"] = cache.clone());
}

/// The two ways a machine has no folder for a group's files, what the refusal says of each, and the key a page says it by: nobody chose one, and
/// its scout says nothing of one, which no page says in its own words yet (issue #763).
fn no_folder(group: &str) -> [(Value, String, Value); 2] {
    [
        (
            json!({"keep": 1, "work": {"dir": "/home/u/slow", "chosen": false}}),
            format!(
                "an assembly of the on-demand group {group} keeps its files on its machine's disk, and no folder is chosen for them on hotel"
            ),
            json!("onDemandJoinNoFolder"),
        ),
        (
            json!({"keep": 1}),
            format!("the scout of hotel does not say where an assembly of the on-demand group {group} would keep its files"),
            Value::Null,
        ),
    ]
}

/// The list's word of `cell` for the group `id`, read before the add: whether it may join, and the refusal.
fn listed(app: &App, id: &str, cell: &str) -> (Value, Value, Value) {
    let groups = desk(app).list("hotel").unwrap()["groups"].clone();
    let group = groups.as_array().unwrap().iter().find(|group| group["id"] == id).unwrap().clone();
    let row = group["admits"].as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap().clone();
    (row["may"].clone(), row["error"].clone(), row["key"].clone())
}

#[test]
fn where_a_machine_has_no_folder_the_list_refuses_in_the_words_of_the_add() {
    let (_folder, app) = controller("list-folder");
    available_model(&app, LLAMA);
    let id = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    let add = |cell: &str| desk(&app).add(&json!({"groupId": id, "cellId": cell}));
    let chosen = app.admin.read(|doc| doc["topology"]["hosts"]["hotel"]["modelCache"].clone());
    for (cache, words, key) in no_folder(&id) {
        disks(&app, &cache);
        for cell in [SECOND, LLAMA] {
            let listed = listed(&app, &id, cell);
            let refusal = add(cell).unwrap_err();
            assert_eq!((refusal.status, &listed), (409, &(json!(false), json!(refusal.message), key.clone())), "{cell}, {cache}");
            assert_eq!(refusal.said.map_or(Value::Null, |said| json!(said.key)), key, "{cell}, {cache}");
            assert!(refusal.message.starts_with(&words), "{}", refusal.message);
        }
    }
    disks(&app, &chosen);
    assert_eq!(listed(&app, &id, LLAMA), (json!(true), Value::Null, Value::Null), "negative: a folder is chosen");
    assert_eq!(cell_ids(&add(LLAMA).unwrap()), [PINNED, LLAMA], "and the add takes it");
}

/// The folder is asked for last, as the add asks it: whatever a rule of the group refuses is heard first — in the list, in the add, in the
/// add that switches the group on, and where a new group is made of several assemblies.
#[test]
fn a_rule_of_the_group_is_heard_before_the_folder() {
    let (_folder, app) = controller("list-folder-last");
    let split = "c0a1b2c3e";
    assembly(&app, "hotel", split, json!({"MODEL_FILE": "a/b.gguf"}));
    assembly(&app, "hotel", OTHER, json!({"MODEL_FILE": "a/other.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-other"}));
    report(&app, json!([running(OTHER, 41)]), json!([]));
    let id = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    for (cache, words, _) in no_folder(&id) {
        disks(&app, &cache);
        let add = desk(&app).add(&json!({"groupId": id, "cellId": split})).unwrap_err();
        assert_eq!(said(&add).0, "trainBoth", "{}", add.message);
        assert_eq!(listed(&app, &id, split), (json!(false), json!(add.message), json!("trainBoth")));
        let on = desk(&app).add(&json!({"groupId": id, "cellId": LLAMA, "switchOn": true})).unwrap_err();
        assert_eq!(said(&on).0, "onDemandCardsHeld", "an assembly outside the group holds its card: {}", on.message);
        let two = desk(&app).create(&json!({"hostId": "hotel", "cards": [0], "cellIds": [LLAMA, split]})).unwrap_err();
        assert_eq!(said(&two).0, "trainBoth", "the second of a new group: {}", two.message);
        let one = desk(&app).add(&json!({"groupId": id, "cellId": LLAMA})).unwrap_err();
        assert!(one.message.starts_with(&words), "negative: no rule against it, and the folder is heard: {}", one.message);
    }
}

/// What a group holds already asks for no folder: the settings of its assembly are saved as before.
#[test]
fn the_settings_of_a_groups_assembly_are_saved_where_no_folder_is_chosen() {
    let (_folder, app) = controller("list-folder-keeps");
    let id = made(&app, json!([1]), &[LLAMA])["id"].as_str().unwrap().to_string();
    for ((cache, _, _), window) in no_folder(&id).into_iter().zip(["131072", "65536"]) {
        disks(&app, &cache);
        let config = json!({"MODEL_FILE": "proton/Mini-GGUF/Q4/mini-Q4.gguf", "DEVICE": "CUDA1", "CTX_SIZE": window});
        let saved =
            crate::fleet::cell_ops::CellOps::of(&app).save_config(&json!({"values": {}, "cellId": LLAMA, "config": config}), "");
        assert!(saved.is_ok(), "{saved:?}");
        assert_eq!(app.admin.change(|doc| Topology::of(doc).slot(LLAMA))["config"]["CTX_SIZE"], json!(window));
    }
}

#[test]
fn a_missing_file_is_named_only_after_a_complete_library_reading() {
    use crate::models::stores::StoreRegistry;
    let (_folder, app) = controller("missing-library-file");
    let group = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    app.admin.saving(|doc| {
        doc.insert("modelStores".into(), json!([{"id":"library","path":"/unread","role":"library"}]));
    });
    assert_eq!(listed(&app, &group, LLAMA).0, true, "unknown is not missing");
    app.admin.saving(|doc| {
        doc.remove("modelStores");
    });
    let root = app.models_dir();
    std::fs::create_dir_all(&root).unwrap();
    let registry = StoreRegistry::of(&app);
    registry.statuses(true);
    assert!(registry.all_were_read());
    let (may, _, key) = listed(&app, &group, LLAMA);
    assert_eq!((may, key), (json!(false), json!("modelFileNotInLibrary")));
    available_model(&app, LLAMA);
    assert_eq!(listed(&app, &group, LLAMA).0, true);
}

/// Issue #793: the disk with the model files hangs, and the list that asked it opened when it came back. The list opens, and a file it has yet to answer about is
/// not said to be missing.
#[test]
fn the_list_opens_while_the_disk_with_the_model_files_hangs() {
    use crate::models::stores::StoreRegistry;
    let (_folder, app) = controller("hung-library");
    let group = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    std::fs::create_dir_all(app.models_dir()).unwrap();
    StoreRegistry::of(&app).statuses(true);
    let disk = app.on_demand.disk.missing.hangs("hotel", app.now());
    assert_eq!(listed(&app, &group, LLAMA), (json!(true), Value::Null, Value::Null));
    drop(disk);
    assert_eq!(listed(&app, &group, LLAMA).2, json!("modelFileNotInLibrary"), "it answers again");
}

#[test]
fn gap_p15_a_file_of_another_library_is_not_missing() {
    use crate::models::store_probe::MARKER_NAME;
    use crate::models::stores::StoreRegistry;
    let (folder, app) = controller("gap-other-library");
    let group = made(&app, json!([1]), &[PINNED])["id"].as_str().unwrap().to_string();
    std::fs::create_dir_all(app.models_dir()).unwrap();
    let file = app.admin.read(|doc| crate::fleet::machine_cells::SlotModel::path(&app, &doc["topology"]["serverSlots"][LLAMA]));
    let other = folder.path.join("second-library");
    std::fs::create_dir_all(other.join(&file).parent().unwrap()).unwrap();
    std::fs::write(other.join(&file), b"model").unwrap();
    std::fs::write(other.join(MARKER_NAME), json!({"id": "lib-two", "name": "second"}).to_string()).unwrap();
    app.admin.saving(|doc| {
        doc.insert("modelStores".into(), json!([{"id": "lib-two", "name": "second", "path": other, "role": "library"}]));
    });
    let registry = StoreRegistry::of(&app);
    registry.statuses(true);
    assert!(registry.all_were_read(), "{:?}", registry.statuses(false));
    assert!(registry.listed().contains_key(&file), "{:?}", registry.listed());
    let (may, error, key) = listed(&app, &group, LLAMA);
    assert_eq!((may, key), (json!(true), Value::Null), "{error}");
}
