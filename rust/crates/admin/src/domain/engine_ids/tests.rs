//! Tests for Step 1 of issue #648: `engineIds` storage, CRUD, one-off migration from `engineCatalog` + `engineChoices`, two versions of
//! one engine starting side by side on one machine, missing-version and engineless refusals, non-reused numbers, and golden snapshot
//! preservation.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::{EngineIdVersion, EngineIds, EngineIdsMove};
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
use crate::fleet::cell_ops::CellOps;
use crate::fleet::launch::LaunchScript;
use crate::fleet::server_cells::ServerCells;
use crate::fleet::start::ScoutStart;
use crate::store::admin::AdminStore;
use crate::store::base::Document;
use crate::store::topology::Topology;
use crate::tests::{HandClock, TestApp, TestFolder};
use rules::Coerce;
use serde_json::{Map, Value, json};

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/caravan".into() }).unwrap()
}

#[test]
fn the_engine_id_a_slot_is_kept_on_is_its_number_or_null() {
    assert_eq!(EngineIds::kept_number(&json!({"engineId": "E3", "config": {}})), json!("E3"));
    assert_eq!(EngineIds::kept_number(&json!({"engineId": "", "config": {}})), Value::Null, "an empty number is no ID");
    assert_eq!(EngineIds::kept_number(&json!({"engineId": 3})), Value::Null, "a number is a word, not a figure");
    assert_eq!(
        EngineIds::kept_number(&json!({"config": {"RUNNER": "llama-server"}})),
        Value::Null,
        "a slot that keeps none says none"
    );
}

#[test]
fn migration_preserves_every_golden_snapshot_build_line_and_splits_distinct_exact_versions() {
    let reg = registry();
    let golden_cells = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/golden/cells");
    let mut entries: Vec<_> = std::fs::read_dir(golden_cells).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    assert!(!entries.is_empty());
    let folder = TestFolder::new("engine-ids-golden-migration");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));

    let mut doc = Document::new();
    let mut slots = Map::new();
    let mut before_lines = Vec::new();
    let script = LaunchScript::of(&app);
    for (idx, path) in entries.iter().enumerate() {
        let cfg_val: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let cfg_map: BuildFields = BuildFields::of_value(&cfg_val);
        let before = script.before_script(&cfg_map, None).unwrap_or_else(|e| format!("__REFUSED__ {}", e.message));
        let cell_id = format!("c22{:03}", idx + 1);
        slots.insert(cell_id.clone(), json!({"id": cell_id, "hostId": "hotel", "config": cfg_val}));
        before_lines.push((cell_id, path.file_name().unwrap().to_string_lossy().into_owned(), before));
    }
    doc.insert("topology".into(), json!({"serverSlots": slots, "hosts": {}}));
    doc.insert(
        "engineChoices".into(),
        json!({
            "alpha": {"llama-server": "b12854"},
            "bravo": {"llama-server": "b12854"},
            "charlie": {"llama-server": "b12900"}
        }),
    );
    doc.insert(
        "engineCatalog".into(),
        json!({
            "groups": {"my-notes": {"id": "my-notes", "name": "My notes"}},
            "order": ["llama-server", "prism", "vllm", "my-notes"]
        }),
    );

    let note = EngineIdsMove::migrate(&mut doc, &reg).unwrap().unwrap();
    assert!(note.contains("llama-server@b12854") && note.contains("alpha+bravo"), "{note}");
    assert!(note.contains("llama-server@b12900") && note.contains("charlie"), "{note}");
    assert!(!doc.contains_key("engineChoices"), "engineChoices leaves admin.json after migration");

    let rows = EngineIds::rows(&doc, &reg).unwrap();
    let llama_rows: Vec<_> = rows.iter().filter(|r| r.engine.as_deref() == Some("llama-server")).collect();
    assert_eq!(llama_rows.len(), 3, "1 package + 2 distinct exact versions (two machines sharing b12854 share one ID)");
    assert_eq!(llama_rows[0].version, EngineIdVersion::Package);
    assert_eq!(llama_rows[1].version, EngineIdVersion::Exact("b12854".into()));
    assert_eq!(llama_rows[2].version, EngineIdVersion::Exact("b12900".into()));
    let custom_row = rows.iter().find(|r| r.engine.is_none()).expect("custom catalog group became engineless engineId");
    assert_eq!(custom_row.version, EngineIdVersion::None);

    // Every build in the golden snapshot renders the exact same launch line after migration.
    for (cell_id, name, before) in before_lines {
        let slot = &doc["topology"]["serverSlots"][&cell_id];
        assert!(slot["engineId"].as_str().is_some(), "slot {cell_id} ({name}) received an engineId");
        let cfg = EngineIds::slot_config(&doc, &app.runners, slot);
        let after = script.before_script(&cfg, None).unwrap_or_else(|e| format!("__REFUSED__ {}", e.message));
        assert_eq!(after, before, "build {name}");
    }
}

#[test]
fn backup_copy_is_kept_beside_admin_json_once_before_migration() {
    let folder = TestFolder::new("engine-ids-backup");
    let path = folder.path.join("admin.json");
    let before = json!({
        "engineChoices": {"box": {"moonshine": "0.1.5"}},
        "topology": {"serverSlots": {"c22001": {"id": "c22001", "hostId": "box", "config": {"RUNNER": "moonshine", "MOONSHINE_MODEL": "en"}}}}
    });
    std::fs::write(&path, before.to_string()).unwrap();
    let reg = registry();
    let store = AdminStore::open(path.clone(), 600, &reg, "20261211-080000");
    let copy_path = folder.path.join("admin.json.bak-before-engine-ids-20261211-080000");
    assert!(copy_path.is_file(), "backup copy must exist next to admin.json");
    let backup: Value = serde_json::from_slice(&std::fs::read(&copy_path).unwrap()).unwrap();
    assert_eq!(backup, before, "backup preserves untouched pre-migration admin.json including engineChoices");

    let slot_eid = store.read(|doc| doc["topology"]["serverSlots"]["c22001"]["engineId"].as_str().unwrap().to_string());
    let chosen = store.read(|doc| EngineIds::find(doc, &reg, &slot_eid).unwrap().unwrap());
    assert_eq!(chosen.engine.as_deref(), Some("moonshine"));
    assert_eq!(chosen.version, EngineIdVersion::Exact("0.1.5".into()));
    drop(store);

    let _second = AdminStore::open(path, 600, &reg, "20261211-090000");
    assert!(!folder.path.join("admin.json.bak-before-engine-ids-20261211-090000").exists(), "backup runs only once");
}

#[test]
fn two_assemblies_of_one_engine_on_one_machine_start_from_two_version_folders_and_missing_version_refuses() {
    let folder = TestFolder::new("engine-ids-two-versions");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
    std::fs::write(app.models_dir().join("m/a.gguf"), b"GGUF").unwrap();
    std::fs::write(app.models_dir().join("m/b.gguf"), b"GGUF").unwrap();

    let pin = app.runners.plan("llama-server").unwrap().version().to_string();
    let installed_row = |ver: &str| json!({"engine": "llama-server", "version": ver, "state": "installed", "path": format!("/home/u/engines/llama-server/{ver}")});
    app.admin.saving(|doc| {
        Topology::of(doc).hosts().insert(
            "box".into(),
            json!({
                "id": "box",
                "name": "Box",
                "scoutPlatform": "linux",
                "scoutVersion": "2.63.0",
                "installedEngines": [installed_row(&pin), installed_row("b12854")]
            }),
        );
    });

    let llama_pkg = app.admin.read(|doc| EngineIds::first_of_engine(doc, &app.runners, "llama-server").unwrap().unwrap().number);
    let created = app
        .admin
        .saving(|doc| {
            EngineIds::put(
                doc,
                &app.runners,
                &json!({"name": "trial", "engine": "llama-server", "version": {"kind": "exact", "value": "b12854"}}),
            )
        })
        .unwrap();
    let llama_exact = created["engineId"]["number"].as_str().unwrap().to_string();
    let missing_created = app
        .admin
        .saving(|doc| {
            EngineIds::put(
                doc,
                &app.runners,
                &json!({"name": "absent", "engine": "llama-server", "version": {"kind": "exact", "value": "b99999"}}),
            )
        })
        .unwrap();
    let llama_missing = missing_created["engineId"]["number"].as_str().unwrap().to_string();

    let cells = ServerCells::of(&app);
    let slot_a = cells
        .fixture_on_engine(
            "box",
            "c22001",
            Some(&json!({"MODEL_FILE": "m/a.gguf"})),
            None,
            Some(&json!("Main")),
            Some(&json!(llama_pkg)),
        )
        .unwrap();
    let slot_b = cells
        .fixture_on_engine(
            "box",
            "c22002",
            Some(&json!({"MODEL_FILE": "m/b.gguf"})),
            None,
            Some(&json!("Trial")),
            Some(&json!(llama_exact)),
        )
        .unwrap();
    let slot_c = cells
        .fixture_on_engine(
            "box",
            "c22003",
            Some(&json!({"MODEL_FILE": "m/b.gguf"})),
            None,
            Some(&json!("Missing")),
            Some(&json!(llama_missing)),
        )
        .unwrap();

    let ops = CellOps::of(&app);
    let start = ScoutStart::of(&app);
    let body_a = ops.scout_start_body("box", "c22001", &slot_a, true).unwrap();
    let body_b = ops.scout_start_body("box", "c22002", &slot_b, true).unwrap();
    let payload_a = start.payload(&body_a).unwrap();
    let payload_b = start.payload(&body_b).unwrap();
    assert_eq!(payload_a["engineHome"], json!(format!("/home/u/engines/llama-server/{pin}")));
    assert_eq!(payload_b["engineHome"], json!("/home/u/engines/llama-server/b12854"));

    // Machine does not have b99999 installed -> start is refused in words.
    let refused = start.check_kept_start("box", &slot_c).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(
        refused.message.contains("b99999")
            && refused.message.contains("Box")
            && refused.message.contains("install the version on the machine or reassign the engine id on /engines"),
        "{}",
        refused.message
    );
}

#[test]
fn deleted_number_is_never_reused_duplicate_name_and_used_removal_are_refused() {
    let folder = TestFolder::new("engine-ids-rules");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));

    let first = app
        .admin
        .saving(|doc| EngineIds::put(doc, &app.runners, &json!({"name": "probe", "engine": "llama-server"})))
        .unwrap()["engineId"]["number"]
        .as_str()
        .unwrap()
        .to_string();

    // Duplicate name is refused 409 naming the holder.
    let dup =
        app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &json!({"name": "PROBE", "engine": "prism"}))).unwrap_err();
    assert_eq!(dup.status, 409);
    assert!(dup.message.contains(&first), "{}", dup.message);

    // Delete `first`, then create another: the caravan must NOT reuse `first`'s number.
    app.admin.saving(|doc| EngineIds::remove(doc, &app.runners, &json!({"number": first}))).unwrap();
    let after = app
        .admin
        .saving(|doc| EngineIds::put(doc, &app.runners, &json!({"name": "probe", "engine": "llama-server"})))
        .unwrap()["engineId"]["number"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(after, first, "deleted engineId number must never be issued again");

    // Attach an assembly to `after`: removal must refuse with 409 naming the assembly.
    ServerCells::of(&app)
        .fixture_on_engine(
            "box",
            "c22010",
            Some(&json!({"MODEL_FILE": "m/a.gguf"})),
            None,
            Some(&json!("Coder 32B")),
            Some(&json!(after)),
        )
        .unwrap();
    let busy = app.admin.saving(|doc| EngineIds::remove(doc, &app.runners, &json!({"number": after}))).unwrap_err();
    assert_eq!(busy.status, 409);
    assert!(busy.message.contains("c22010") && busy.message.contains("Coder 32B"), "{}", busy.message);

    // Previewing a reassignment to another engine warns that commands were written for the old engine and lists the assembly.
    let preview =
        app.admin.read(|doc| EngineIds::preview(doc, &app.runners, &json!({"number": after, "engine": "prism"}))).unwrap();
    assert_eq!(preview["engineChanged"], json!(true));
    assert_eq!(preview["assemblies"].as_array().unwrap().len(), 1);
    assert!(Coerce::text(preview.get("warning")).contains("llama-server"), "{preview}");
}

/// A clean ID with a valid base command and a card flag that only the destination reserves.
struct PlaceTransfer {
    doc: Document,
    source: String,
    file: String,
    plain: String,
}

impl PlaceTransfer {
    fn new(app: &crate::app::App) -> Self {
        use crate::domain::aliases::Aliases;
        let mut doc = app.admin.read(Clone::clone);
        let id = EngineIds::put(&mut doc, &app.runners, &json!({"engine":"vllm","name":"source"})).unwrap();
        let source = id["engineId"]["number"].as_str().unwrap().to_string();
        let mut draft = json!({"name":"Plain","comment":"Base only","group":"tabMemory",
            "template":{"type":"file","extensions":[".gguf"]},"commands":{&source:{"words":["--old","{v}"]}}});
        let plain = Aliases::put(&mut doc, &app.runners, &app.alias_ids, &draft).unwrap()["id"].as_str().unwrap().to_string();
        draft["name"] = json!("Attachment");
        draft["commands"][&source] = json!({"words":["--aux","{v}"],
            "places":{"card":["--aux","{v}","--device","{card}"],"ram":[],"ssd":[]}});
        let file = Aliases::put(&mut doc, &app.runners, &app.alias_ids, &draft).unwrap()["id"].as_str().unwrap().to_string();
        doc.insert("topology".into(), json!({"serverSlots":{"slot":{"engineId":source,"config":{"RUNNER":"vllm"}}}}));
        Self { doc, source, file, plain }
    }

    fn refused(mut self, app: &crate::app::App, body: Value) {
        use crate::domain::aliases::Aliases;
        let before = self.doc.clone();
        let preview = EngineIds::preview(&self.doc, &app.runners, &body);
        let put = EngineIds::put(&mut self.doc, &app.runners, &body);
        let listed = Aliases::list(&self.doc, &app.runners).unwrap();
        assert_eq!(listed["unread"], 0, "lost an alias after {body}");
        let error = put.unwrap_err();
        assert_eq!(preview.unwrap_err(), error);
        assert_eq!(error.status, 400);
        for name in [self.source.as_str(), self.file.as_str(), "--device", "llama-server"] {
            assert!(error.message.contains(name), "missing {name} in {error}");
        }
        assert_eq!(self.doc, before, "no ID, counter, alias or assembly may change");
    }
}

#[test]
fn place_transfer_copy_checks_the_target_before_any_write() {
    let folder = TestFolder::new("place-transfer-copy");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let case = PlaceTransfer::new(&app);
    let body = json!({"engine":"llama-server","copyCommandsFrom":case.source});
    case.refused(&app, body);
}

#[test]
fn place_transfer_reassignment_checks_the_target_before_any_write() {
    let folder = TestFolder::new("place-transfer-change");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let case = PlaceTransfer::new(&app);
    let body = json!({"engine":"llama-server","number":case.source});
    case.refused(&app, body);
}

#[test]
fn place_transfer_preserves_compatible_commands_and_ignores_other_ids() {
    use crate::domain::aliases::Aliases;
    let folder = TestFolder::new("place-transfer-compatible");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let PlaceTransfer { mut doc, source, file, plain } = PlaceTransfer::new(&app);
    let body = json!({"engine":"vllm","copyCommandsFrom":source});
    EngineIds::preview(&doc, &app.runners, &body).unwrap();
    let saved = EngineIds::put(&mut doc, &app.runners, &body).unwrap();
    let copy = saved["engineId"]["number"].as_str().unwrap();
    for id in [&file, &plain] {
        let commands = &doc["paramEntries"][id]["commands"];
        assert_eq!(commands[copy], commands[&source]);
    }
    let original = doc["paramEntries"][&file]["commands"][&source].clone();
    doc["paramEntries"][&file]["commands"].as_object_mut().unwrap().remove(copy);
    for body in [json!({"engine":"llama-server","copyCommandsFrom":copy}), json!({"engine":"llama-server","number":copy})] {
        EngineIds::preview(&doc, &app.runners, &body).unwrap();
        let saved = EngineIds::put(&mut doc, &app.runners, &body).unwrap();
        let target = saved["engineId"]["number"].as_str().unwrap();
        assert_eq!(doc["paramEntries"][&plain]["commands"][target], json!({"words":["--old","{v}"]}));
        assert_eq!(doc["paramEntries"][&file]["commands"][&source], original);
        assert_eq!(Aliases::list(&doc, &app.runners).unwrap()["unread"], 0);
    }
}
