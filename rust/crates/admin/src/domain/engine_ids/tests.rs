//! Tests for Step 1 of issue #648: `engineIds` storage, CRUD, one-off migration from `engineCatalog` + `engineChoices`, two versions of
//! one engine starting side by side on one machine, missing-version and engineless refusals, the number a deleted row frees (#708), and golden snapshot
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
use crate::tests::{HandClock, ReviewMark, TestApp, TestFolder};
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
fn duplicate_name_and_used_removal_are_refused() {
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

    // Delete `first`, then create another: it takes `first`'s number (#708).
    app.admin.saving(|doc| EngineIds::remove(doc, &app.runners, &json!({"number": first}))).unwrap();
    let after = app
        .admin
        .saving(|doc| EngineIds::put(doc, &app.runners, &json!({"name": "probe", "engine": "llama-server"})))
        .unwrap()["engineId"]["number"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(after, first, "a deleted engineId number goes to the next new row");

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

fn numbers(app: &crate::app::App) -> Vec<String> {
    let mut rows: Vec<String> =
        app.admin.read(|doc| EngineIds::rows(doc, &app.runners)).unwrap().into_iter().map(|row| row.number).collect();
    rows.sort_by_key(|number| EngineIds::number_index(number));
    rows
}

fn put_row(app: &crate::app::App, engine: &str) -> String {
    let body = json!({"engine": engine});
    app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &body)).unwrap()["engineId"]["number"].as_str().unwrap().to_string()
}

fn remove_row(app: &crate::app::App, number: &str) {
    app.admin.saving(|doc| EngineIds::remove(doc, &app.runners, &json!({"number": number}))).unwrap();
}

/// What a caravan of 2.2.5 reads strictly (`stored_strict`): `next` above every stored number, or the whole table is unreadable.
fn assert_next_above_every_number(app: &crate::app::App) {
    let stored = app.admin.read(|doc| doc[EngineIds::KEY].clone());
    let next = stored["next"].as_u64().unwrap();
    for row in stored["ids"].as_array().unwrap() {
        let number = EngineIds::number_index(row["number"].as_str().unwrap()).unwrap();
        assert!(number < next, "{} is not below next ({next}): {stored}", row["number"]);
    }
    app.admin.read(EngineIds::stored_strict).unwrap().unwrap();
}

#[test]
fn a_new_row_takes_the_smallest_free_number_not_the_one_after_the_biggest() {
    let folder = TestFolder::new("engine-ids-reuse-smallest");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let all = numbers(&app);
    assert!(all.len() >= 4, "the seeded caravan has rows to make holes in: {all:?}");
    let biggest = all.last().unwrap().clone();
    let (low, middle, high) = (all[0].clone(), all[2].clone(), all[3].clone());

    // Holes made in an order unlike their order of number.
    for number in [&high, &low, &middle] {
        remove_row(&app, number);
    }
    assert_eq!(put_row(&app, "llama-server"), low);
    assert_eq!(put_row(&app, "llama-server"), middle);
    assert_eq!(put_row(&app, "llama-server"), high);
    // No hole left: the one after the biggest (negative: the smallest free number is not always a reuse).
    let after = put_row(&app, "llama-server");
    assert_eq!(EngineIds::number_index(&after), EngineIds::number_index(&biggest).map(|n| n + 1), "{after} after {biggest}");
    assert_next_above_every_number(&app);
}

#[test]
fn a_number_a_saved_assembly_names_is_not_issued_even_when_no_row_holds_it() {
    let folder = TestFolder::new("engine-ids-reuse-assembly");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let all = numbers(&app);
    let (named, other) = (all[1].clone(), all[0].clone());
    remove_row(&app, &named);
    remove_row(&app, &other);
    // A document an older caravan or a hand left: an assembly names a number no row holds.
    app.admin.saving(|doc| {
        doc.insert("topology".into(), json!({"serverSlots": {"c22001": {"id": "c22001", "hostId": "box", "engineId": named}}}));
    });
    assert_eq!(put_row(&app, "llama-server"), other, "the smaller free number goes first");
    let second = put_row(&app, "llama-server");
    assert_ne!(second, named, "the number a saved assembly names is not issued again");
    assert_ne!(second, other);
    assert_next_above_every_number(&app);
}

#[test]
fn a_row_that_comes_from_a_package_by_link_takes_the_freed_number_too() {
    let folder = TestFolder::new("engine-ids-reuse-ensure");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let prism = app.admin.read(|doc| EngineIds::first_of_engine(doc, &app.runners, "prism")).unwrap().unwrap().number;
    remove_row(&app, &prism);
    let got = app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &app.runners, "prism")).unwrap().number;
    assert_eq!(got, prism);
    assert_next_above_every_number(&app);
}

#[test]
fn a_reissued_number_has_none_of_the_commands_the_old_row_had() {
    use crate::domain::aliases::Aliases;
    let folder = TestFolder::new("engine-ids-reuse-commands");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let mut doc = app.admin.read(Clone::clone);
    let old = EngineIds::put(&mut doc, &app.runners, &json!({"engine": "vllm", "name": "old"})).unwrap()["engineId"]["number"]
        .as_str()
        .unwrap()
        .to_string();
    let draft = json!({"name": "Plain", "comment": "Base only", "group": "tabMemory",
        "template": {"type": "file", "extensions": [".gguf"]}, "commands": {&old: {"words": ["--old", "{v}"]}}});
    let alias = Aliases::put(&mut doc, &app.runners, &app.alias_ids, &draft).unwrap()["id"].as_str().unwrap().to_string();
    EngineIds::remove(&mut doc, &app.runners, &json!({"number": old})).unwrap();
    let again = EngineIds::put(&mut doc, &app.runners, &json!({"engine": "vllm", "name": "new"})).unwrap()["engineId"]["number"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(again, old);
    assert!(doc["paramEntries"][&alias]["commands"].get(&old).is_none(), "{}", doc["paramEntries"][&alias]);
}

#[test]
fn a_reissued_number_gets_a_row_without_the_weight_formats_of_the_row_that_left() {
    let folder = TestFolder::new("engine-ids-reuse-formats");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let body = json!({"engine": "llama-server", "weightFormats": ["strata"]});
    let first = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &body)).unwrap();
    let number = first["engineId"]["number"].as_str().unwrap().to_string();
    assert_eq!(first["engineId"]["weightFormats"], json!(["strata"]));
    remove_row(&app, &number);
    let again = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &json!({"engine": "llama-server"}))).unwrap();
    assert_eq!(again["engineId"]["number"], json!(number), "the freed number is the new row's");
    assert!(again["engineId"].get("weightFormats").is_none(), "no format of the row that left: {again}");
    let held = app.admin.read(|doc| EngineIds::find(doc, &app.runners, &number)).unwrap().unwrap();
    assert!(held.weight_formats.is_empty(), "{:?}", held.weight_formats);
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

// ── Issue #719: custom launch, versioned adapters, review/self-review, start gating & unmeasured first start ──

use super::{AdapterFile, AdapterStore, EngineIdLaunch};
use crate::domain::author::Author;
use crate::fleet::adapter_assets::AdapterAssets;
use crate::fleet::ram_plan::{CellRamPlan, PlannedCell};
use net::Sha256;

#[test]
fn old_admin_json_without_launch_reads_and_serializes_unchanged() {
    let reg = registry();
    let original = json!({
        "next": 3,
        "ids": [
            {"number": "E1", "name": null, "engine": "vllm", "version": {"kind": "package"}, "place": 1},
            {"number": "E2", "name": "fast", "engine": "llama-server", "version": {"kind": "exact", "value": "v1.1.0"}, "place": 2}
        ]
    });
    let mut doc = Document::new();
    doc.insert(EngineIds::KEY.into(), original.clone());
    let rows = EngineIds::rows(&doc, &reg).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.launch.is_none()));
    assert_eq!(rows[0].json().get("launch"), None, "launch key must be omitted when None");
    let listed = EngineIds::list(&doc, &reg).unwrap();
    assert!(listed["engineIds"][0].get("launch").is_none());
    assert!(listed["engineIds"][1].get("launch").is_none());
}

#[test]
fn custom_engine_outside_registry_requires_launch_and_exact_version() {
    let reg = registry();
    let mut doc = Document::new();
    // Without launch, unknown engine is 404.
    let err = EngineIds::put(&mut doc, &reg, &json!({"engine": "polystrata", "version": {"kind": "exact", "value": "v1"}}))
        .unwrap_err();
    assert_eq!(err.status, 404);
    // With launch but package/none version, refused with 400.
    for bad_ver in [json!({"kind": "package"}), json!({"kind": "none"})] {
        let err = EngineIds::put(
            &mut doc,
            &reg,
            &json!({
                "engine": "polystrata",
                "version": bad_ver,
                "launch": {"command": "{home}/run.sh --port {port}"}
            }),
        )
        .unwrap_err();
        assert_eq!(err.status, 400);
    }
    // Invalid folder name refused.
    let err = EngineIds::put(
        &mut doc,
        &reg,
        &json!({
            "engine": "../evil",
            "version": {"kind": "exact", "value": "v1"},
            "launch": {"command": "{home}/run.sh --port {port}"}
        }),
    )
    .unwrap_err();
    assert_eq!(err.status, 400);
    // Valid custom engine + exact version + launch succeeds.
    let out = EngineIds::put(
        &mut doc,
        &reg,
        &json!({
            "engine": "PolyStrata",
            "name": "polystrata-15",
            "version": {"kind": "exact", "value": "v0.2.20-poly.15"},
            "launch": {
                "command": "{adapter}/run.sh --home {home} --model {model} --host {host} --port {port} {commands}",
                "health": "/readyz"
            }
        }),
    )
    .unwrap();
    let eid = &out["engineId"];
    assert_eq!(eid["engine"], "PolyStrata");
    assert_eq!(eid["resolvedVersion"], "v0.2.20-poly.15");
    assert_eq!(eid["launch"]["health"], "/readyz");
    assert!(eid["launch"].get("adapter").is_none());
}

#[test]
fn launch_command_and_health_validation_rejects_bad_inputs_and_adapter_has_no_conflict_with_packages() {
    for bad_cmd in ["", "   ", "run\0x", "run\nnext", "run\rnext", "run {unknown}", "run {unclosed", "run stray}"] {
        assert!(EngineIdLaunch::validate_command(bad_cmd).is_err(), "expected refusal for {bad_cmd:?}");
    }
    let ok = EngineIdLaunch::validate_command(
        "env X=${FOO:-1} {adapter}/run.sh {home} {model} {host} {port} {name} {extra} {commands}",
    )
    .unwrap();
    assert!(ok.contains("{adapter}"));
    for bad_health in
        ["health", "//evil/health", "/health?x=1", "/health#top", "/bad space", "http://127.0.0.1/health", "/bad\nline"]
    {
        assert!(EngineIdLaunch::validate_health(bad_health).is_err(), "expected refusal for {bad_health:?}");
    }
    assert_eq!(EngineIdLaunch::validate_health("").unwrap(), "/health");
    assert_eq!(EngineIdLaunch::validate_health("/readyz").unwrap(), "/readyz");
    // Verify `{adapter}` never appears in built-in engine packages.
    for (_, text) in crate::domain::runner::PackageShelf::BUILT_IN {
        assert!(!text.contains("{adapter}"), "built-in engine.toml must not conflict with {{adapter}}");
    }
}

#[test]
fn adapter_files_validation_content_store_review_self_review_ban_revert_and_10_rev_cap() {
    let folder = TestFolder::new("engine-id-adapter-ops");
    let store = AdapterStore::of(&folder.path);
    let reg = registry();
    let mut doc = Document::new();
    let created = EngineIds::put(
        &mut doc,
        &reg,
        &json!({
            "engine": "polystrata",
            "version": {"kind": "exact", "value": "v1"},
            "launch": {"command": "{adapter}/run.sh --port {port}"}
        }),
    )
    .unwrap();
    let num = created["engineId"]["number"].as_str().unwrap().to_string();

    // Negative filename validation.
    for bad_name in ["", ".", "..", "../escape.sh", "sub/run.sh", "sub\\run.sh", "bad name.sh", "a$b.sh"] {
        assert!(!AdapterFile::valid_name(bad_name), "{bad_name:?} must be rejected");
        let err = EngineIds::adapter_save(
            &mut doc,
            &reg,
            &store,
            &json!({"number": num, "files": [{"name": bad_name, "content": "echo hi"}]}),
            &Author::Operator("owner"),
            100,
        )
        .unwrap_err();
        assert_eq!(err.status, 400);
    }
    // Negative size & file count limits.
    let too_big = "x".repeat(AdapterFile::MAX_BYTES + 1);
    assert_eq!(
        EngineIds::adapter_save(
            &mut doc,
            &reg,
            &store,
            &json!({"number": num, "files": [{"name": "big.py", "content": too_big}]}),
            &Author::Operator("owner"),
            100,
        )
        .unwrap_err()
        .status,
        400
    );
    let too_many: Vec<Value> = (0..17).map(|i| json!({"name": format!("f{i}.py"), "content": "pass"})).collect();
    assert_eq!(
        EngineIds::adapter_save(
            &mut doc,
            &reg,
            &store,
            &json!({"number": num, "files": too_many}),
            &Author::Operator("owner"),
            100
        )
        .unwrap_err()
        .status,
        400
    );

    // Save rev 1 authored by agent A1.
    let agent_a = Author::Agent { id: "agent-a", name: "AgentA" };
    let agent_b = Author::Agent { id: "agent-b", name: "AgentB" };
    let saved = EngineIds::adapter_save(
        &mut doc,
        &reg,
        &store,
        &json!({"number": num, "files": [{"name": "run.sh", "content": "#!/bin/sh\necho v1\n", "executable": true}]}),
        &agent_a,
        1000,
    )
    .unwrap();
    assert_eq!(saved["engineId"]["launch"]["adapter"]["current"], 1);
    assert_eq!(saved["engineId"]["launch"]["adapter"]["ready"], false);
    let sha1 = saved["engineId"]["launch"]["adapter"]["files"][0]["sha256"].as_str().unwrap().to_string();
    assert_eq!(sha1, Sha256::of(b"#!/bin/sh\necho v1\n"));
    assert!(store.root().join(&sha1).is_file(), "content-addressed blob written");

    // Updating launch command via put preserves existing adapter!
    let updated = EngineIds::put(
        &mut doc,
        &reg,
        &json!({"number": num, "launch": {"command": "{adapter}/run.sh --host {host} --port {port}", "health": "/readyz"}}),
    )
    .unwrap();
    assert_eq!(updated["engineId"]["launch"]["adapter"]["current"], 1, "put without adapter key preserves adapter");
    assert_eq!(updated["engineId"]["launch"]["health"], "/readyz");

    // Missing or invalid rev is rejected with 400 (I-1: rev is mandatory on review).
    for bad in [
        json!({"number": num}),
        json!({"number": num, "rev": null}),
        json!({"number": num, "rev": 0}),
        json!({"number": num, "rev": "1"}),
    ] {
        assert_eq!(EngineIds::adapter_review(&mut doc, &reg, &bad, &agent_b, 1004).unwrap_err().status, 400, "bad={bad}");
    }

    // Agent A self-review is strictly forbidden (403).
    let read = ReviewMark::of(&doc, &reg, &num);
    let self_err = EngineIds::adapter_review(&mut doc, &reg, &read, &agent_a, 1005).unwrap_err();
    assert_eq!(self_err.status, 403);

    // Agent B review succeeds!
    let reviewed = EngineIds::adapter_review(&mut doc, &reg, &read, &agent_b, 1010).unwrap();
    assert_eq!(reviewed["engineId"]["launch"]["adapter"]["ready"], true);
    assert_eq!(reviewed["engineId"]["launch"]["adapter"]["reviewedAt"], 1010);

    // Save rev 2..12 -> retains at most 10 revisions, and rev 12 is unreviewed.
    for r in 2..=12 {
        EngineIds::adapter_save(
            &mut doc,
            &reg,
            &store,
            &json!({"number": num, "files": [{"name": "run.sh", "content": format!("echo v{r}\n")}]}),
            &agent_a,
            1000 + r,
        )
        .unwrap();
    }
    let row = EngineIds::find(&doc, &reg, &num).unwrap().unwrap();
    let adapter = row.launch.as_ref().unwrap().adapter.as_ref().unwrap();
    assert_eq!(adapter.revisions.len(), 10, "retains at most 10 revisions");
    assert_eq!(adapter.current, 12);
    assert!(!adapter.ready());

    // Revert to rev 5, then review it (the active one, #714) -> ready becomes true again.
    let reverted = EngineIds::adapter_revert(&mut doc, &reg, &json!({"number": num, "rev": 5})).unwrap();
    assert_eq!(reverted["engineId"]["launch"]["adapter"]["current"], 5);
    assert_eq!(reverted["engineId"]["launch"]["adapter"]["ready"], false);
    let read = ReviewMark::of(&doc, &reg, &num);
    let reviewed = EngineIds::adapter_review(&mut doc, &reg, &read, &Author::Operator("owner"), 2000).unwrap();
    assert_eq!(reviewed["engineId"]["launch"]["adapter"]["ready"], true);

    // Read file content back and verify corruption detection in AdapterStore.
    let (rev_read, file_meta, bytes) = EngineIds::adapter_file(&doc, &reg, &store, &num, Some(5), "run.sh").unwrap();
    assert_eq!(rev_read, 5);
    assert_eq!(bytes, b"echo v5\n");
    std::fs::write(store.root().join(&file_meta.sha256), b"tampered").unwrap();
    assert_eq!(store.read(&file_meta.sha256).unwrap_err().status, 500, "tampered blob detected by sha256");
}

#[test]
fn start_blocks_unreviewed_adapter_checks_min_scout_and_allows_first_start_without_ram() {
    let folder = TestFolder::new("engine-id-launch-start");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(5000));
    let store = AdapterAssets::of(&app).store();
    let num = app.admin.saving(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), json!({"name": "Box", "scoutVersion": "2.76.0", "gpus": []}));
        let out = EngineIds::put(
            doc,
            &app.runners,
            &json!({
                "engine": "polystrata",
                "version": {"kind": "exact", "value": "v1.0"},
                "launch": {
                    "command": "{adapter}/run.sh --home {home} --host {host} --port {port}",
                    "health": "/readyz"
                }
            }),
        )
        .unwrap();
        let num = out["engineId"]["number"].as_str().unwrap().to_string();
        EngineIds::adapter_save(
            doc,
            &app.runners,
            &store,
            &json!({"number": num, "files": [{"name": "run.sh", "content": "#!/bin/sh\nexit 0\n", "executable": true}]}),
            &Author::Agent { id: "a1", name: "Writer" },
            5000,
        )
        .unwrap();
        num
    });

    let body = json!({"hostId": "box", "cellId": "c22199", "engineId": num, "config": {"RUNNER": "polystrata"}});
    // Unreviewed adapter is refused with 409 BEFORE contacting scout.
    let refused = ScoutStart::of(&app).payload(&body).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("переходник не готов"), "{}", refused.message);
    let kept_refused =
        ScoutStart::of(&app).check_kept_start("box", &json!({"engineId": num, "config": {"RUNNER": "polystrata"}})).unwrap_err();
    assert_eq!(kept_refused.status, 409);

    // Review by another agent -> old scout 2.76.0 is refused cleanly with min scout version error.
    app.admin.saving(|doc| {
        let read = ReviewMark::of(doc, &app.runners, &num);
        EngineIds::adapter_review(doc, &app.runners, &read, &Author::Agent { id: "a2", name: "Reviewer" }, 5001).unwrap();
    });
    let old_scout = ScoutStart::of(&app).payload(&body).unwrap_err();
    assert!(old_scout.message.contains("2.77.0"), "{}", old_scout.message);
    let kept_old =
        ScoutStart::of(&app).check_kept_start("box", &json!({"engineId": num, "config": {"RUNNER": "polystrata"}})).unwrap_err();
    for said in [old_scout.answer(), kept_old.answer()] {
        assert_eq!(said["key"], "startScoutOld", "a person reads it in the language of the page (#787): {said}");
        assert_eq!(said["params"], json!({"host": "Box", "have": "2.76.0", "need": "2.77.0"}));
    }

    // Upgrade scout to 2.77.0 -> payload succeeds with env, healthPath, adapterAssets, and NO blocking RAM reservation!
    app.admin.saving(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), json!({"name": "Box", "scoutVersion": "2.77.0", "gpus": []}));
    });
    let payload = ScoutStart::of(&app).payload(&body).unwrap();
    assert_eq!(payload["cellKind"], "command");
    assert_eq!(payload["healthPath"], "/readyz");
    assert_eq!(payload["env"]["CARAVAN_ENGINE_HOME"], "~/engines/polystrata/v1.0");
    assert_eq!(payload["env"]["CARAVAN_ADAPTER_DIR"], format!("~/caravan-adapters/{num}"));
    assert_eq!(payload["adapterAssets"]["engineId"], num);
    assert_eq!(payload["adapterAssets"]["rev"], 1);
    assert_eq!(payload["adapterAssets"]["files"][0]["name"], "run.sh");
    assert!(payload.get("ram").is_none(), "first start without memory measurements carries no blocking ram promise");

    // ram_plan does not block or misidentify custom engine as llama-server.
    let plan = CellRamPlan::scalar(&app, &json!({"RUNNER": "polystrata"}), "box", &PlannedCell::Unnamed, &num).unwrap();
    assert_eq!(plan["runner"], "polystrata");
    assert!(plan["ram"].is_null());
    assert_eq!(plan["needVsBound"]["said"], "needUnweighed");

    // CellOps::scout_start_body builds start body without requiring a model when command doesn't use {model}.
    let start_body = CellOps::of(&app)
        .scout_start_body("box", "c22199", &json!({"engineId": num, "config": {"RUNNER": "polystrata"}}), true)
        .unwrap();
    assert_eq!(start_body["engineId"], num);
}

#[test]
fn reviewing_a_stale_revision_marks_nothing_and_never_approves_the_newer_current_revision() {
    let folder = TestFolder::new("engine-id-stale-review");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(6000));
    let store = AdapterAssets::of(&app).store();
    let writer = Author::Agent { id: "a1", name: "Writer" };
    let reviewer = Author::Agent { id: "a2", name: "Reviewer" };
    let (num, stale) = app.admin.saving(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), json!({"name": "Box", "scoutVersion": "2.77.0", "gpus": []}));
        let out = EngineIds::put(
            doc,
            &app.runners,
            &json!({
                "engine": "polystrata",
                "version": {"kind": "exact", "value": "v1.0"},
                "launch": {"command": "{adapter}/run.sh --port {port}", "health": "/readyz"}
            }),
        )
        .unwrap();
        let num = out["engineId"]["number"].as_str().unwrap().to_string();
        // Writer saves v1, then saves v2 while reviewer was reading v1.
        EngineIds::adapter_save(
            doc,
            &app.runners,
            &store,
            &json!({"number": num, "files": [{"name": "run.sh", "content": "#!/bin/sh\necho v1\n", "executable": true}]}),
            &writer,
            6001,
        )
        .unwrap();
        let stale = ReviewMark::of(doc, &app.runners, &num);
        EngineIds::adapter_save(
            doc,
            &app.runners,
            &store,
            &json!({"number": num, "files": [{"name": "run.sh", "content": "#!/bin/sh\necho v2-unread\n", "executable": true}]}),
            &writer,
            6002,
        )
        .unwrap();
        (num, stale)
    });

    // Reviewer marks the v1 they read while v2 is active -> refused (#714): nothing is marked, and active v2 stays blocked.
    let refused = app.admin.saving(|doc| EngineIds::adapter_review(doc, &app.runners, &stale, &reviewer, 6003)).unwrap_err();
    assert_eq!(refused.status, 409, "{}", refused.message);
    let listed = app.admin.read(|doc| EngineIds::list(doc, &app.runners)).unwrap();
    let row = listed["engineIds"].as_array().unwrap().iter().find(|row| row["number"] == json!(num)).cloned().unwrap();
    let adapter = &row["launch"]["adapter"];
    assert_eq!(adapter["current"], 2);
    assert_eq!(adapter["ready"], false);
    let revs = adapter["revisions"].as_array().unwrap();
    assert!(revs.iter().all(|r| r["reviewed"] == false), "{adapter}");

    let body = json!({"hostId": "box", "cellId": "c22200", "engineId": num, "config": {"RUNNER": "polystrata"}});
    let refused = ScoutStart::of(&app).payload(&body).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("переходник не готов"), "{}", refused.message);
}

#[test]
fn engine_id_weight_formats_validate_persist_and_feed_registry() {
    let reg = registry();
    let mut doc = Document::new();

    // Create two independent engine IDs for the same engine: one with weightFormats, one without.
    let first = EngineIds::put(
        &mut doc,
        &reg,
        &json!({
            "engine": "polystrata",
            "version": {"kind": "exact", "value": "v1.0"},
            "launch": {"command": "{home}/polystrata --model {model} --port {port}"},
            "weightFormats": [" .Strata ", "strata", "MYEXT"]
        }),
    )
    .unwrap();
    let first_num = first["engineId"]["number"].as_str().unwrap().to_string();
    assert_eq!(first["engineId"]["weightFormats"], json!(["strata", "myext"]));
    assert!(reg.weight_formats().of_name("org/model.strata").is_some());
    assert!(reg.weight_formats().of_name("org/model.myext").is_some());

    // Second ID of the same engine without weightFormats omits the field in JSON and stays independent.
    let second = EngineIds::put(
        &mut doc,
        &reg,
        &json!({
            "engine": "polystrata",
            "version": {"kind": "exact", "value": "v2.0"},
            "launch": {"command": "{home}/polystrata --model {model} --port {port}"}
        }),
    )
    .unwrap();
    let second_num = second["engineId"]["number"].as_str().unwrap().to_string();
    assert!(second["engineId"].get("weightFormats").is_none(), "empty weightFormats is omitted in API JSON");

    // Engine ID without custom launch can also hold its own weightFormats.
    let plain = EngineIds::put(&mut doc, &reg, &json!({"engine": "ollama", "weightFormats": [".ninfer"]})).unwrap();
    let plain_num = plain["engineId"]["number"].as_str().unwrap().to_string();
    assert_eq!(plain["engineId"]["weightFormats"], json!(["ninfer"]));
    assert!(reg.weight_formats().of_name("org/model.ninfer").is_some());

    // Updating another field without sending weightFormats preserves the existing list.
    let renamed = EngineIds::put(&mut doc, &reg, &json!({"number": first_num, "name": "poly-1"})).unwrap();
    assert_eq!(renamed["engineId"]["weightFormats"], json!(["strata", "myext"]));

    // Setting weightFormats on second ID does not affect first ID.
    let updated_second = EngineIds::put(&mut doc, &reg, &json!({"number": second_num, "weightFormats": [".alt"]})).unwrap();
    assert_eq!(updated_second["engineId"]["weightFormats"], json!(["alt"]));
    let rows = EngineIds::rows(&doc, &reg).unwrap();
    assert_eq!(rows.iter().find(|r| r.number == first_num).unwrap().weight_formats, vec!["strata", "myext"]);
    assert_eq!(rows.iter().find(|r| r.number == second_num).unwrap().weight_formats, vec!["alt"]);

    // Invalid inputs return 400 and leave stored state untouched.
    for bad in [
        json!("strata"),
        json!([123]),
        json!([""]),
        json!(["."]),
        json!(["..strata"]),
        json!(["a/b"]),
        json!(["one two"]),
        json!(["a.b"]),
    ] {
        let err = EngineIds::put(&mut doc, &reg, &json!({"number": first_num, "weightFormats": bad})).unwrap_err();
        assert_eq!(err.status, 400, "bad input {bad} must return 400: {}", err.message);
    }
    let too_many: Vec<String> = (1..=21).map(|i| format!("f{i}")).collect();
    let err = EngineIds::put(&mut doc, &reg, &json!({"number": first_num, "weightFormats": too_many})).unwrap_err();
    assert_eq!(err.status, 400);

    // Clearing via [] or null removes the key from JSON and updates registry.
    let cleared = EngineIds::put(&mut doc, &reg, &json!({"number": first_num, "weightFormats": []})).unwrap();
    assert!(cleared["engineId"].get("weightFormats").is_none());
    assert!(reg.weight_formats().of_name("org/model.strata").is_none());
    assert!(reg.weight_formats().of_name("org/model.myext").is_none());
    assert!(reg.weight_formats().of_name("org/model.alt").is_some());

    let cleared_null = EngineIds::put(&mut doc, &reg, &json!({"number": second_num, "weightFormats": null})).unwrap();
    assert!(cleared_null["engineId"].get("weightFormats").is_none());
    assert!(reg.weight_formats().of_name("org/model.alt").is_none());

    // Removing an engine ID removes its formats from the registry.
    EngineIds::remove(&mut doc, &reg, &json!({"number": plain_num})).unwrap();
    assert!(reg.weight_formats().of_name("org/model.ninfer").is_none());
}

#[test]
fn engine_id_weight_formats_return_warnings_on_put_and_preview_without_refusal() {
    let reg = registry();
    let mut doc = Document::new();

    // Preview with meaningful endings returns warnings in the #722 shape without refusing.
    let preview_warned = EngineIds::preview(
        &doc,
        &reg,
        &json!({
            "engine": "ollama",
            "weightFormats": [".JSON", "gguf", "md", "py", "txt"]
        }),
    )
    .unwrap();
    let preview_warnings = preview_warned["warnings"].as_array().expect("preview warnings present");
    let preview_pairs: Vec<(&str, &str)> = preview_warnings
        .iter()
        .map(|w| {
            assert!(!w["says"].as_str().unwrap_or("").is_empty(), "warning must include says: {w}");
            (w["word"].as_str().unwrap(), w["code"].as_str().unwrap())
        })
        .collect();
    assert_eq!(preview_pairs, vec![("json", "beside"), ("gguf", "own"), ("md", "service"), ("py", "beside"), ("txt", "service")]);

    // Preview with a clean extension omits `warnings` completely.
    let preview_clean = EngineIds::preview(&doc, &reg, &json!({"engine": "ollama", "weightFormats": ["myext"]})).unwrap();
    assert!(preview_clean.get("warnings").is_none(), "clean preview must omit warnings key");

    // Put saves `json` and `gguf` (never refusing by word meaning) and carries warnings.
    let put_warned = EngineIds::put(&mut doc, &reg, &json!({"engine": "ollama", "weightFormats": [".json", "GGUF"]})).unwrap();
    assert_eq!(put_warned["engineId"]["weightFormats"], json!(["json", "gguf"]));
    let num = put_warned["engineId"]["number"].as_str().unwrap().to_string();
    let put_warnings = put_warned["warnings"].as_array().expect("put warnings present");
    let put_pairs: Vec<(&str, &str)> = put_warnings
        .iter()
        .map(|w| {
            assert!(!w["says"].as_str().unwrap_or("").is_empty(), "warning must include says: {w}");
            (w["word"].as_str().unwrap(), w["code"].as_str().unwrap())
        })
        .collect();
    assert_eq!(put_pairs, vec![("json", "beside"), ("gguf", "own")]);

    // Updating to a clean extension omits `warnings` completely.
    let put_clean = EngineIds::put(&mut doc, &reg, &json!({"number": num, "weightFormats": ["myext"]})).unwrap();
    assert_eq!(put_clean["engineId"]["weightFormats"], json!(["myext"]));
    assert!(put_clean.get("warnings").is_none(), "clean put must omit warnings key");

    // Clearing weightFormats also omits `warnings`.
    let put_empty = EngineIds::put(&mut doc, &reg, &json!({"number": num, "weightFormats": []})).unwrap();
    assert!(put_empty.get("warnings").is_none(), "empty weightFormats must omit warnings key");
}

#[test]
fn both_holder_lists_name_the_build_by_the_current_model() {
    use crate::domain::aliases::Aliases;
    let folder = TestFolder::new("holders-model");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    app.admin.saving(|doc| {
        let number=EngineIds::put(doc,&app.runners,&json!({"name":"sample","engine":"vllm"})).unwrap()["engineId"]["number"].clone();
        let slot=json!({"hostId":"box","engineId":number,"model":"old","config":{"RUNNER":"vllm","VLLM_MODEL":"Garden/Iris"},"values":{"an-alias":3}});
        Topology::of(doc).put_slot("c1",slot);
        let used=EngineIds::remove(doc,&app.runners,&json!({"number":number})).unwrap_err();
        assert!(used.message.contains("c1 (Garden/Iris)"), "{}",used.message);
        assert_eq!(Aliases::holders(doc,&app.runners,"an-alias",None).0, ["c1 (Garden/Iris)"]);
    });
}
