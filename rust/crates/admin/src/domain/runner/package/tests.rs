//! The catalog compiled in, held to its frozen rows field for field, and the shelf's refusals. The format's cases are
//! contract/engine_package.json, run by `rust/crates/admin/tests/contract.rs`.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::{LinkRules, PackageAssets, PackageRefusal, PackageShelf, TableAsset, Why};
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::{FolderRule, LINKED_FORK, OwnTextRefusal, Runner, RunnerDefaults, RunnerRegistry, RunnerRow};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};

/// The catalog's rows as they were in the program's code when they left it, every field: `CARAVAN_PACKAGE_ROWS_WRITE=1` writes the
/// catalog's words over them, a change on purpose, and the file's diff in the merge request says what changed.
fn frozen_file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/tables/engine_rows.json")
}

fn defaults() -> RunnerDefaults {
    RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }
}

/// Every package of the catalog, taken: id → row.
fn catalog_rows() -> Vec<(String, RunnerRow)> {
    let mut shelf = PackageShelf::built_in().unwrap();
    let ids: Vec<String> = shelf.ids().map(str::to_string).collect();
    ids.into_iter()
        .map(|id| {
            let row = shelf.take(&id).unwrap();
            (id, row)
        })
        .collect()
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_catalog_package_can_bundle_its_icon_outside_launch_assets() {
    let text = format!("{SAMPLE}icon = \"logo.svg\"\n");
    const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#;
    let packages = [("sample", text.as_str())];
    let shelf = PackageShelf::with_files(&packages, &[("sample", "logo.svg", SVG)]).unwrap();
    assert!(shelf.facts()["sample"].icon_image.is_some());
    assert!(shelf.assets().unwrap().file("logo.svg").is_none());
    let error = PackageShelf::with_files(&packages, &[("another", "logo.svg", SVG)]).err().unwrap();
    assert_eq!(error.at, "engine.icon");
}

/// What the tests of this crate read of the engines' packages once in a process and share (#759). A reading keeps what it read until the
/// process ends (forever.rs): 1.2 MiB of the whole catalog, nearly all of it the packages' tables of models. Each test that made a
/// registry read it again, and some 2600 of them held 3.8 GiB of the 4 the CI job has. The reading alone is shared: a registry takes its
/// rows off a shelf of its own, and what a test tells its registry (engines added by link, endings of weights) is that registry's alone.
///
/// Here, and not in the program: the program makes one registry, so a second reading is the tests' alone, and a static that is filled as
/// the program runs is what `check_rust_contract.py` keeps out of it (rule 3). `PackageShelf::built_in` and `TableAsset::of` ask here
/// themselves, so a test has no way past it that it could take by mistake.
pub(super) struct ReadOnce;

impl ReadOnce {
    /// The catalog's shelf, as `read` gives it to the test that asks first; the tests that ask meanwhile wait for it. Each has a whole
    /// shelf to take rows off, or the same refusal.
    pub(super) fn shelf(read: impl FnOnce() -> Result<PackageShelf, PackageRefusal>) -> Result<PackageShelf, PackageRefusal> {
        static SHELF: OnceLock<Result<PackageShelf, PackageRefusal>> = OnceLock::new();
        SHELF.get_or_init(read).clone()
    }

    /// The table of models `text` says, as its first `read` has it, or the words of why it does not read.
    pub(super) fn table(text: &'static str, read: impl FnOnce() -> Result<TableAsset, String>) -> Result<TableAsset, String> {
        static TABLES: Mutex<BTreeMap<&str, Result<TableAsset, String>>> = Mutex::new(BTreeMap::new());
        TABLES.lock().unwrap_or_else(PoisonError::into_inner).entry(text).or_insert_with(read).clone()
    }
}

const SAMPLE: &str = "format = 1\n\n[engine]\nid = \"sample\"\n";

/// Issue #529: a table of models a runner of the program reads beside its package's row — Strata's of the Qwen4 builds, whose model
/// field names a file and takes no table of words — is a file of the package's folder, read as `models.table` is: a shelf of the
/// catalog's folders reads it, and refuses it by the package's file where the folder lacks it or it does not read; a shelf of a test's,
/// which holds no files, has none.
#[cfg(not(feature = "half_two"))]
#[test]
fn a_table_a_runner_reads_beside_its_package_is_a_file_of_the_package_s_folder() {
    const TABLE: &[u8] = br#"{"name": "Sets", "word_names": "model", "whole": "files", "default": "a",
        "rows": [{"word": "a", "label": "A", "repo": "o/sets", "variant": "a", "files": [{"name": "a.bin", "bytes": 1}]}]}"#;
    let packages = [("sample", SAMPLE)];
    let shelf = PackageShelf::with_files(&packages, &[("sample", "sets.json", TABLE)]).unwrap();
    let held = shelf.held_table("sample", "sets.json").unwrap().unwrap();
    assert_eq!((held.models.name.as_str(), held.models.rows[0].place.folder.as_str()), ("Sets", "sets/o/a"));
    assert_eq!(held.text.as_bytes(), TABLE, "the file as its folder holds it, for an import");
    let missing = shelf.held_table("sample", "other.json").err().unwrap();
    assert_eq!(
        (missing.file.as_str(), missing.at.as_str(), missing.detail.as_str()),
        ("engines/sample/engine.toml", "assets.files", "other.json is missing from its package folder"),
        "negative: a folder that lacks it"
    );
    let unread = PackageShelf::with_files(&packages, &[("sample", "sets.json", b"{}")]).unwrap();
    let refused = unread.held_table("sample", "sets.json").err().unwrap();
    assert!(refused.detail.starts_with("sets.json: "), "negative: a table that does not read: {}", refused.detail);
    let test_shelf = PackageShelf::of(&packages).unwrap();
    assert!(test_shelf.held_table("sample", "sets.json").unwrap().is_none(), "a test's shelf holds no files");
}

/// Issue #759: what a package reads into stays until the process ends (forever.rs), and most tests of this crate make a registry of their
/// own. The second one keeps no copy: each of its rows is the first one's — a reading gives every word of a row a place of its own in
/// memory, the id among them —, and so is each table of models, the one Strata's runner reads beside its row too, and each name of a cell's
/// file. Two threads make the two at once, as two tests do.
#[cfg(not(feature = "half_two"))]
#[test]
fn a_second_registry_keeps_no_copy_of_the_words_and_tables_of_its_packages() {
    let registry = || RunnerRegistry::new(&defaults()).unwrap();
    let (first, second) = std::thread::scope(|threads| {
        let beside = threads.spawn(registry);
        (registry(), beside.join().unwrap())
    });
    let table = |runner: &dyn Runner| runner.library_table().map(std::ptr::from_ref);
    let copied: Vec<&str> = first
        .all()
        .zip(second.all())
        .filter(|(one, other)| !std::ptr::eq(one.row().id, other.row().id) || table(*one) != table(*other))
        .map(|(one, _)| one.row().id)
        .collect();
    assert_eq!(copied, Vec::<&str>::new(), "these packages were read again, and their words stand in memory twice");
    let files = |registry: &RunnerRegistry| -> Vec<*const str> {
        registry.assets().groups().flat_map(|(_, names)| names).map(|name| std::ptr::from_ref(*name)).collect()
    };
    assert_eq!(files(&first), files(&second), "the names of the cells' files were read again");
    let tables = first.all().filter(|runner| table(*runner).is_some()).count();
    assert!(tables > 1 && table(first.get("strata")).is_some(), "the rule holds something: {tables} tables, Strata's among them");
    let made_up = || PackageShelf::of(&[("sample", SAMPLE)]).unwrap().take("sample").unwrap().id;
    assert!(
        !std::ptr::eq(made_up(), made_up()),
        "negative: a package a test makes up is read each time, its words at new places"
    );
}

/// Issue #759: a text that does not read is refused each time it is asked about, in the same words: a reading that is shared shares its
/// refusal too.
#[cfg(not(feature = "half_two"))]
#[test]
fn a_table_that_does_not_read_is_refused_each_time() {
    let refusal = || TableAsset::of("[]").map(|table| table.text).unwrap_err();
    assert_eq!([refusal(), refusal()], ["a table of models is a JSON object"; 2]);
}

/// The row, the start and the browser must agree on the same reservation.
#[cfg(not(feature = "half_two"))]
#[test]
fn migrated_starts_keep_the_launcher_keys_and_cell_labels() {
    let registry = RunnerRegistry::new(&defaults()).unwrap();
    let model = serde_json::from_value(serde_json::json!({"MODEL_FILE": "model/owner/tag/file"})).unwrap();
    for (id, label) in [
        ("inferssd", "InferSSD"),
        ("personaplex", "PersonaPlex"),
        ("lfm-audio", "LFM2.5-Audio"),
        ("step-audio2", "Step-Audio 2"),
        ("qwen3-omni", "Qwen3-Omni"),
        ("qwen3-tts", "Qwen3-TTS"),
        ("minicpm-omni", "llama.cpp-omni"),
    ] {
        let runner = registry.get(id);
        let json = runner.as_json();
        assert!(json["start"].is_object(), "{id}: the package supplies its start line");
        assert!(json["launcher"].is_string() && json["launcherArgs"].is_array(), "{id}: retained launcher keys");
        assert_eq!(json["folderRule"], if id == "minicpm-omni" { "entry" } else { "picked" }, "{id}: retained folder rule");
        assert_eq!(runner.artifact_label(&model, &[]), "model", "{id}: use the picked model's label");
        assert_eq!(runner.artifact_label(&BuildFields::new(), &[]), label, "{id}: fall back to the engine's label");
    }
    assert_eq!(registry.get("inferssd").as_json()["launcherArgs"][1], "32768", "the form names the literal window");
    // Basalt's line of a build on its fields carries a group since #618, its conversation cache: a line of groups has no flat launcher
    // words (#399), and the explicit marker keeps its own panel (#400) — the browser's `CellConfig.packageStart` reads either. Its line
    // of values takes the commands of aliases (#651 step 3): the form edits a build on its fields, and the row says that line's fields.
    let basalt = registry.get("basalt");
    let json = basalt.as_json();
    assert!(json["start"].is_object(), "basalt: the package supplies its start line");
    assert_eq!(json["start"]["builtInForm"], true, "basalt: its own panel, by the marker");
    assert!(json.get("launcher").is_none(), "basalt: no launcher words of a line of groups");
    let fields =
        serde_json::json!(["CTX_SIZE", "PARALLEL", "KV_CACHE_DTYPE", "BASALT_VISION", "BASALT_RESIDENT_GIB", "CACHE_RAM"]);
    assert_eq!((&json["start"]["fields"], &json["start"]["extra"]), (&fields, &serde_json::json!(false)), "basalt: {json}");
    assert_eq!(basalt.artifact_label(&model, &[]), "model", "basalt: use the picked model's label");
    assert_eq!(basalt.artifact_label(&BuildFields::new(), &[]), "Basalt", "basalt: fall back to the engine's label");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn catalog_fixed_memory_is_kept_in_the_row_and_used_by_the_start() {
    let registry = RunnerRegistry::new(&defaults()).unwrap();
    let cards = [serde_json::json!({"index": 0})];
    let config = Map::new();
    for (id, mib) in [
        ("inferssd", 31744),
        ("qwen3-omni", 31744),
        ("step-audio2", 25600),
        ("personaplex", 20480),
        ("minicpm-omni", 12800),
        ("qwen3-tts", 9216),
        ("lfm-audio", 7168),
        ("gr00t", 7680),
    ] {
        let runner = registry.get(id);
        assert_eq!(
            runner.vram_reservation(&BuildFields::of_map(config.clone()), &cards).unwrap()["reserveMiB"],
            mib,
            "{id}: start"
        );
        assert_eq!(runner.as_json()["vramPlan"]["fixedMiB"], mib, "{id}: browser");
        assert_eq!(runner.row().every_field()["memory"]["fixed_mib"], mib, "{id}: row");
        assert_eq!(runner.vram_reservation(&BuildFields::of_map(config.clone()), &[]), None, "{id}: no card");
    }
}

#[cfg(not(feature = "half_two"))]
#[test]
fn catalog_ram_is_kept_in_the_row_and_used_by_the_runner() {
    let registry = RunnerRegistry::new(&defaults()).unwrap();
    let basalt = registry.get("basalt");
    assert!(basalt.keeps_ram());
    assert_eq!(basalt.row().every_field()["memory"]["ram"], "resident", "basalt: row");
    let inferssd = registry.get("inferssd");
    assert!(inferssd.keeps_ram());
    let row = inferssd.row().every_field();
    assert_eq!(row["memory"]["ram"], "free-less", "inferssd: row");
    assert_eq!(row["memory"]["ram_reserve_mib"], 512, "inferssd: row");
    assert_eq!(inferssd.ram_plan()["reserveMiB"], 512, "inferssd: browser");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn llama_settings_select_the_gguf_ram_rule_for_catalog_and_linked_runners() {
    let registry = RunnerRegistry::new(&defaults()).unwrap();
    registry.linked(vec![("sierra-fork".to_string(), LINKED_FORK.to_string())]);
    let config = Map::from_iter([("N_GPU_LAYERS".into(), Value::from("0"))]);
    let sizes = BTreeMap::from([("MODEL_FILE".into(), 2 << 30)]);
    for id in ["llama-server", "prism", "sierra-fork"] {
        let runner = registry.get(id);
        assert_eq!(runner.row().every_field()["memory"]["rule"], "gguf", "{id}: implied by cell.llama_config");
        assert_eq!(
            runner.ram_reservation(&BuildFields::of_map(config.clone()), &sizes, None, &Value::Null).unwrap()["reserveMiB"],
            2048,
            "{id}: CPU start"
        );
        assert_eq!(
            runner.ram_reservation(&BuildFields::of_map(config.clone()), &BTreeMap::new(), None, &Value::Null),
            None,
            "{id}: unweighed model"
        );
    }
}

#[cfg(not(feature = "half_two"))]
#[test]
fn the_catalog_s_rows_are_the_frozen_rows_field_for_field() {
    let rows: Map<String, Value> = catalog_rows().into_iter().map(|(id, row)| (id, row.every_field())).collect();
    assert!(!rows.is_empty(), "a catalog of nothing holds nothing to anything");
    if std::env::var_os("CARAVAN_PACKAGE_ROWS_WRITE").is_some() {
        std::fs::write(frozen_file(), serde_json::to_string_pretty(&rows).unwrap() + "\n").unwrap();
    }
    let frozen: Value = serde_json::from_str(&std::fs::read_to_string(frozen_file()).unwrap()).unwrap();
    assert_eq!(Value::Object(rows), frozen, "the catalog's rows, field for field, against tests/tables/engine_rows.json");
}

/// Issue #435: the formats of one weight file are the packages' words — the catalog's basalt declares its pack, a package added by link
/// one of its own. The program writes no ending but GGUF's: the same catalog with basalt's package declaring another ending has that
/// ending for a format, and leaves `.basalt` no format at all.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_formats_of_one_weight_file_are_the_packages_words() {
    let registry = RunnerRegistry::new(&defaults()).unwrap();
    assert_eq!(registry.weight_formats().declared(), ["basalt"], "the catalog: basalt's pack; GGUF is the library's own");
    let renamed: Vec<(&str, String)> = PackageShelf::BUILT_IN
        .iter()
        .map(|(id, text)| {
            (
                *id,
                if *id == "basalt" {
                    text.replace("formats = [\"basalt\"]", "formats = [\"pack\"]")
                } else {
                    (*text).to_string()
                },
            )
        })
        .collect();
    let texts: Vec<(&str, &str)> = renamed.iter().map(|(id, text)| (*id, text.as_str())).collect();
    let moved = RunnerRegistry::with(&defaults(), PackageShelf::of(&texts).unwrap()).unwrap();
    assert_eq!(moved.weight_formats().declared(), ["pack"], "the word, not a name of the program's: `.basalt` is no format now");
    let fork = LINKED_FORK.replace("formats = [\"gguf\"]", "formats = [\"gguf\", \"tile\"]");
    registry.linked(vec![("sierra-fork".to_string(), fork)]);
    assert_eq!(registry.weight_formats().declared(), ["basalt", "tile"], "the catalog's first, then those added by link");
    registry.linked(Vec::new());
    assert_eq!(registry.weight_formats().declared(), ["basalt"], "negative: the package taken away takes its format with it");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn the_registry_takes_every_package_of_the_catalog() {
    let registry = RunnerRegistry::new(&defaults()).unwrap();
    for (id, row) in catalog_rows() {
        assert_eq!(registry.get(&id).row().every_field(), row.every_field(), "{id}: the registry's row is the package's");
        assert!(registry.knows(&id), "{id}");
    }
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_runner_whose_package_the_catalog_lacks_is_refused_by_its_file() {
    let texts: Vec<(&str, &str)> = PackageShelf::BUILT_IN.iter().copied().filter(|(id, _)| *id != "seamless").collect();
    let refused = RunnerRegistry::with(&defaults(), PackageShelf::of(&texts).unwrap()).err().unwrap();
    let OwnTextRefusal::Package(refusal) = refused else { panic!("not a package's refusal: {refused}") };
    assert_eq!((refusal.file.as_str(), refusal.why), ("engines/seamless/engine.toml", Why::Missing), "{refusal}");
}

/// A speech tab of the editor is taken by the field its package's cells keep their model in (#437: before, by its kind of model).
#[cfg(not(feature = "half_two"))]
#[test]
fn the_catalog_refuses_a_missing_speech_tab_by_its_model_field() {
    let texts: Vec<(&str, &str)> = PackageShelf::BUILT_IN.iter().copied().filter(|(id, _)| *id != "moonshine").collect();
    let refused = RunnerRegistry::with(&defaults(), PackageShelf::of(&texts).unwrap()).err().unwrap();
    let OwnTextRefusal::Package(refusal) = refused else { panic!("not a package's refusal: {refused}") };
    assert_eq!((refusal.file.as_str(), refusal.at.as_str(), refusal.why), ("engines/", "models.model_field", Why::Missing));
    assert!(refusal.detail.contains("MOONSHINE_MODEL"), "{refusal}");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_package_no_runner_serves_is_refused_by_its_file() {
    let mut texts: Vec<(&str, &str)> = PackageShelf::BUILT_IN.to_vec();
    texts.push(("sample", SAMPLE));
    let refused = RunnerRegistry::with(&defaults(), PackageShelf::of(&texts).unwrap()).err().unwrap();
    let OwnTextRefusal::Package(refusal) = refused else { panic!("not a package's refusal: {refused}") };
    assert_eq!((refusal.file.as_str(), refusal.why), ("engines/sample/engine.toml", Why::Untaken), "{refusal}");
    assert!(
        RunnerRegistry::with(&defaults(), PackageShelf::of(PackageShelf::BUILT_IN).unwrap()).is_ok(),
        "negative: the catalog as it is"
    );
}

#[cfg(not(feature = "half_two"))]
#[test]
fn one_package_is_taken_once() {
    let mut shelf = PackageShelf::of(&[("sample", SAMPLE)]).unwrap();
    assert_eq!(shelf.take("sample").unwrap().id, "sample");
    let twice = shelf.take("sample").unwrap_err();
    assert_eq!((twice.file.as_str(), twice.why), ("engines/sample/engine.toml", Why::Twice));
    assert!(shelf.finish().is_ok(), "negative: a package taken is no package left");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_package_of_the_catalog_that_does_not_read_refuses_the_shelf_by_its_file_and_place() {
    let broken = "format = 1\n\n[engine]\nid = \"sample\"\n\n[server]\nheath = \"/health\"\n";
    let refusal = PackageShelf::of(&[("sample", broken)]).err().unwrap();
    assert_eq!(
        (refusal.file.as_str(), refusal.at.as_str(), refusal.why),
        ("engines/sample/engine.toml", "server.heath", Why::Unknown)
    );
    assert!(
        refusal.to_string().starts_with("engines/sample/engine.toml: server.heath: a field the format does not know"),
        "{refusal}"
    );
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_package_that_says_nothing_but_its_id_is_the_default_row() {
    let mut shelf = PackageShelf::of(&[("sample", SAMPLE)]).unwrap();
    let row = shelf.take("sample").unwrap();
    let mut base = RunnerRow::BASE.every_field();
    base["id"] = Value::from("sample");
    assert_eq!(row.every_field(), base, "what a package does not say is the default row's");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_package_that_says_a_source_has_a_plan_and_one_that_says_none_has_none() {
    let text = "format = 1\n\n[engine]\nid = \"sample\"\n\n[source.pip]\npackages = [\"sample==1.0\", \"helper==2\"]\n\n\
                [[install]]\nrun = \"venv/bin/sample --check\"\nsay = \"it answers\"\n\n[needs]\ntools = [\"git\"]\npython = \"3.10\"\n";
    let plans = PackageShelf::of(&[("sample", text)]).unwrap().plans();
    let plan = plans.get("sample").unwrap();
    let said = serde_json::json!({
        "engine": "sample",
        "source": {"pip": {"packages": ["sample==1.0", "helper==2"]}},
        "install": [{"run": "venv/bin/sample --check", "say": "it answers"}],
        "needs": {"tools": ["git"], "python": "3.10"},
    });
    assert_eq!(plan.json(), said, "the plan, under the package's names");
    assert_eq!(&rules::EnginePlan::read(&said).unwrap(), plan, "the plan reads back as the package said it");
    assert_eq!(plan.version(), "1.0", "the first package is the engine");
    assert!(PackageShelf::of(&[("sample", SAMPLE)]).unwrap().plans().is_empty(), "a package that says no source has no plan");
}

/// A step that downloads through its engine's signed feed says so (`fetches`, #544): to the package's guard and to a person. It runs as
/// any other step, so the plan does not carry the mark.
#[cfg(not(feature = "half_two"))]
#[test]
fn a_step_that_fetches_through_its_signed_feed_is_a_plain_step_of_the_plan() {
    let text = "format = 1\n\n[engine]\nid = \"sample\"\n\n[source.git]\nurl = \"https://example.org/e.git\"\ntag = \"v1\"\n\
                commit = \"0123456789abcdef0123456789abcdef01234567\"\n\n[[install]]\nrun = \"venv/bin/python -m sample.fetch\"\n\
                say = \"the program of the release, through its signed feed\"\nfetches = \"signed-feed\"\n";
    let plans = PackageShelf::of(&[("sample", text)]).unwrap().plans();
    let plan = plans.get("sample").unwrap();
    assert_eq!(
        plan.json()["install"],
        serde_json::json!([{"run": "venv/bin/python -m sample.fetch", "say": "the program of the release, through its signed feed"}]),
        "the step, without the mark"
    );
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as the package said it");
}

/// The first package of the catalog that says a source (#229, part 1): the installer is watched live through the controller on an engine
/// no machine has. What the controller sends for it is pinned here, so a change of it is a change on purpose.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_moonshine_package_installs_pip_packages_of_exact_versions_into_the_folder_of_its_version() {
    let plans = PackageShelf::built_in().unwrap().plans();
    let plan = plans.get("moonshine").expect("the moonshine package says a source");
    let rules::EngineSource::Pip { packages } = &plan.source else { panic!("not pip: {}", plan.source.kind()) };
    assert_eq!(packages, &["moonshine-voice==0.1.6"], "the engine alone, at one exact version");
    assert_eq!(plan.tag(), "moonshine@0.1.6", "the engine's version names its folder, ~/engines/moonshine/0.1.6");
    assert!(rules::EngineFolder::holds(plan.version()), "one folder under the engine's, nothing past it");
    assert_eq!(plan.needs.python.as_ref().map(rules::Release::text), Some("3.8"), "moonshine-voice's own floor");
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
}

/// Whisper's package (#229): faster-whisper and every package of the venv the machine ran it in before, at the versions there, the engine
/// first — it names the folder; NVIDIA's cuDNN and cuBLAS among them, where its launcher looks for them.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_whisper_package_installs_the_venv_of_before_at_its_versions_into_the_folder_of_its_version() {
    let plans = PackageShelf::built_in().unwrap().plans();
    let plan = plans.get("whisper").expect("the whisper package says a source");
    let rules::EngineSource::Pip { packages } = &plan.source else { panic!("not pip: {}", plan.source.kind()) };
    assert_eq!(packages.first().map(String::as_str), Some("faster-whisper==1.2.1"), "the engine first");
    assert_eq!(plan.tag(), "whisper@1.2.1", "the engine's version names its folder, ~/engines/whisper/1.2.1");
    for pin in ["ctranslate2==4.8.0", "nvidia-cudnn-cu12==9.24.0.43", "nvidia-cublas-cu12==12.9.2.10", "numpy==2.5.0"] {
        assert!(packages.iter().any(|said| said == pin), "{pin}: the version the machine's venv of before holds");
    }
    assert!(packages.iter().all(|said| said.contains("==")), "every package at one exact version: {packages:?}");
    assert!(!packages.iter().any(|said| said.starts_with("pip==")), "negative: pip is the venv's own");
    let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
    assert!(runs.iter().any(|run| run.contains("import faster_whisper, ctranslate2")), "the engine loads: {runs:?}");
    assert!(
        runs.iter().any(|run| run.contains("nvidia/cudnn/lib") && run.contains("nvidia/cublas/lib")),
        "the libraries stand where run_whisper.sh puts them on the library path: {runs:?}"
    );
    assert!(runs.iter().all(|run| !rules::PinForms::asks_root(run)), "no step asks for root");
    assert_eq!(plan.needs.python.as_ref().map(rules::Release::text), Some("3.12"), "numpy 2.5.0's floor");
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
}

/// transcribe.cpp's package (#229): the commit the machine's build of before stands at, which no tag names, by GitHub's archive of it and
/// its SHA-256; built in the folder of its version — the shared library first, then the binding beside it, and the two held to each other.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_transcribe_package_builds_the_archive_of_its_commit_and_its_binding_in_the_folder_of_its_version() {
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    let plan = plans.get("transcribe").expect("the transcribe package says a source");
    let rules::EngineSource::Archive { url, sha256, version } = &plan.source else {
        panic!("not an archive: {}", plan.source.kind())
    };
    assert_eq!(url, "https://github.com/handy-computer/transcribe.cpp/archive/b6a6acad4f42bacdab00519c3f5cd73ff03ce40d.tar.gz");
    assert_eq!(sha256, "4ce64d3da7c760601b2573979af8dae1a411969244fbb2a28b0abc7c107f54c3");
    assert_eq!(plan.tag(), "transcribe@b6a6aca", "its folder: ~/engines/transcribe/b6a6aca, the commit's short name");
    assert_eq!(version, "b6a6aca");
    let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
    let at =
        |needle: &str| runs.iter().position(|run| run.contains(needle)).unwrap_or_else(|| panic!("no step {needle}: {runs:?}"));
    assert!(
        runs[at("-B ../build")].contains("-DTRANSCRIBE_BUILD_SHARED=ON"),
        "the binding is a ctypes layer over a shared library"
    );
    assert!(runs[at("-B ../build")].starts_with("if command -v nvcc"), "CUDA where the scout finds nvcc, else the CPU");
    assert!(at("-B ../build") < at("--build build") && at("--build build") < at("--no-deps ./transcribe.cpp-*/bindings/python"));
    assert!(
        at("--no-deps ./transcribe.cpp-*/bindings/python") < at("import transcribe_cpp"),
        "the binding is loaded against the library built here, last: {runs:?}"
    );
    assert!(runs.iter().all(|run| !rules::PinForms::asks_root(run)), "no step asks for root");
    assert!(
        runs.iter().all(|run| !run.contains("git clone") && !run.contains("curl")),
        "negative: no step fetches: the source is the scout's to bring, by its sum"
    );
    let newer = &shelf.facts()["transcribe"].newer;
    assert_eq!(newer.len(), 1, "the newest release, offered beside the pin");
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
}

/// SeamlessM4T v2's and NLLB-200's packages (#229): the venv both cells ran in before their packages (~/seamless-venv), at its versions,
/// transformers first — it names the folders —, and torch at its CUDA 13.0 build from PyPI; each engine in a venv of its own now.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_seamless_and_translate_packages_install_the_venv_of_before_each_into_the_folder_of_its_version() {
    let plans = PackageShelf::built_in().unwrap().plans();
    let pins = |id: &str| {
        let plan = plans.get(id).unwrap_or_else(|| panic!("the {id} package says a source"));
        let rules::EngineSource::Pip { packages } = &plan.source else { panic!("{id}: not pip: {}", plan.source.kind()) };
        assert_eq!(plan.tag(), format!("{id}@5.15.0"), "{id}: transformers names its folder, ~/engines/{id}/5.15.0");
        assert!(plan.install.iter().all(|step| !rules::PinForms::asks_root(&step.run)), "{id}: no step asks for root");
        assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "{id}: the plan reads back as it is written");
        packages.clone()
    };
    let seamless = pins("seamless");
    assert_eq!(seamless.first().map(String::as_str), Some("transformers==5.15.0"), "the engine first");
    for pin in ["torch==2.13.0", "sentencepiece==0.2.2", "cuda-toolkit==13.0.3", "nvidia-cudnn-cu13==9.20.0.48", "numpy==2.5.2"] {
        assert!(seamless.iter().any(|said| said == pin), "{pin}: the version the venv of before holds");
    }
    assert!(seamless.iter().all(|said| said.contains("==") && !said.contains('+')), "exact versions, of PyPI: {seamless:?}");
    assert_eq!(pins("translate"), seamless, "the same venv of before: the same pins, in a folder of its own");
}

/// The voice clone's package (#229): CosyVoice's commit by GitHub's archive of it and its SHA-256, its submodule beside it by its own sum,
/// and the three engines of the runner each in a venv of its own, package for package as the machine's venvs of before hold them.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_voice_clone_package_installs_cosyvoice_s_commit_and_the_three_engines_venvs() {
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    let plan = plans.get("voice-clone").expect("the voice-clone package says a source");
    let rules::EngineSource::Archive { url, sha256, version } = &plan.source else {
        panic!("not an archive: {}", plan.source.kind())
    };
    assert_eq!(url, "https://github.com/QwenAudio/CosyVoice/archive/074ca6dc9e80a2f424f1f74b48bdd7d3fea531cc.tar.gz");
    assert_eq!(sha256, "10c587f0853db27667a64a0a2dc0788b1c782cdab223682691db78702082a550");
    assert_eq!((version.as_str(), plan.tag()), ("074ca6d", "voice-clone@074ca6d".to_string()), "the commit's short name");
    assert_eq!(
        plan.fetch.iter().map(|file| file.name.as_str()).collect::<Vec<_>>(),
        ["matcha-tts.tar.gz"],
        "its submodule, by its sum"
    );
    let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
    let at =
        |needle: &str| runs.iter().position(|run| run.contains(needle)).unwrap_or_else(|| panic!("no step {needle}: {runs:?}"));
    assert!(at("third_party/Matcha-TTS") < at("venv-cosyvoice/bin/python -m pip"), "the submodule in place before the engine");
    for (engine, pin) in [("cosyvoice", "torch==2.7.1+cu128"), ("xtts", "coqui-tts==0.27.5"), ("f5", "f5-tts==1.1.21")] {
        let step = runs[at(&format!("venv-{engine}/bin/python -m pip"))];
        assert!(step.contains(" --no-deps ") && step.contains(pin), "{engine}: the machine's venv, package for package: {pin}");
        assert!(at(&format!("python3 -m venv venv-{engine}")) < at(&format!("venv-{engine}/bin/python -m pip")), "{engine}");
    }
    assert!(
        runs[at("torch==2.7.1+cu128")].contains("--extra-index-url https://download.pytorch.org/whl/cu128"),
        "PyTorch's cu128 index"
    );
    assert!(runs.iter().all(|run| !rules::PinForms::asks_root(run)), "no step asks for root");
    assert!(runs.iter().all(|run| !run.contains("snapshot_download")), "negative: the package fetches no model");
    assert_eq!(
        shelf.facts()["voice-clone"].license.as_deref(),
        Some("Apache-2.0 AND MPL-2.0 AND MIT"),
        "the three engines' licences"
    );
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn the_registry_keeps_the_plans_of_the_catalog_by_the_engine() {
    let registry = RunnerRegistry::new(&defaults()).unwrap();
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    for id in shelf.ids() {
        assert_eq!(registry.plan(id), plans.get(id), "{id}: the registry's plan is the package's");
    }
    assert_eq!(registry.plan("no-such-engine"), None);
}

/// Basalt's package (#229): the newest release on the owner's word of 2026-11-22, 0.5.5, pinned by GitHub's digest of its archive,
/// into the folder of its version; its Python and its packages made beside the engine, Pillow 13.0.0 in place of the release's 12.3.0.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_basalt_package_installs_its_pinned_release_into_the_folder_of_its_version() {
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    let plan = plans.get("basalt").expect("the basalt package says a source");
    let rules::EngineSource::Archive { url, sha256, version } = &plan.source else {
        panic!("not an archive: {}", plan.source.kind())
    };
    assert_eq!(url, "https://github.com/jesdga95/basalt/releases/download/v0.5.5/basalt-v0.5.5-linux-x64.tar.gz");
    assert_eq!(sha256, "89da792322248de80d9866dea87f2869fe595ed8311008572405fd3cea5b9c08", "the release asset's digest");
    assert_eq!((version.as_str(), plan.tag()), ("0.5.5", "basalt@0.5.5".to_string()), "its folder: ~/engines/basalt/0.5.5");
    assert_eq!(plan.needs.python.as_ref().map(rules::Release::text), Some("3.11"), "Pillow 13.0.0 needs it");
    assert_eq!(plan.needs.cuda.as_ref().map(rules::Release::text), Some("13.0"), "the release is built with CUDA 13");
    let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
    assert_eq!(
        runs.first().copied(),
        Some("cd basalt-*-linux-x64 && python3 -m venv .venv"),
        "the venv where bin/basalt serve looks: in the archive's one top folder, whichever release it is (#306)"
    );
    assert!(
        runs.iter().all(|run| run.starts_with("cd basalt-*-linux-x64 && ") && !run.contains("basalt-v0.")),
        "negative: no step names the folder of one release, which the archive of another has not: {runs:?}"
    );
    let newer = &shelf.facts()["basalt"].newer;
    assert_eq!(
        newer.iter().map(|newer| (newer.version.as_str(), newer.date.as_str())).collect::<Vec<_>>(),
        [("0.6.0", "2026-11-28")],
        "the release published past the pin, offered beside it"
    );
    let (newer_url, newer_sum) = newer[0].archive.as_ref().expect("an archive's newer version names its archive");
    assert_eq!(newer_url, "https://github.com/jesdga95/basalt/releases/download/v0.6.0/basalt-v0.6.0-linux-x64.tar.gz");
    assert_eq!(newer_sum, "e80111049e09a9598959f0e51eb3096f06a4944ad5f1de6c90763b96478917fb", "the release asset's digest");
    assert!(
        runs.iter().any(|run| run.contains("import numpy, jinja2, regex, PIL, pypdf, psutil")),
        "pypdf, which 0.3.3 added, loads"
    );
    assert_eq!(shelf.facts()["basalt"].frozen, None, "negative: Basalt moves on with its releases");
    let pillow = runs.iter().position(|run| run.contains("pillow==13.0.0")).expect("a step puts Pillow 13.0.0 in");
    let pip = runs.iter().position(|run| run.contains("pip install")).expect("a step installs the server's packages");
    assert!(pillow < pip, "the vulnerable pin is replaced before anything is installed: {runs:?}");
    assert!(runs.iter().all(|run| !rules::PinForms::asks_root(run)), "no step asks for root");
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
}

/// A package's pins, when it installs from pip.
fn pip_pins<'a>(plans: &'a BTreeMap<String, rules::EnginePlan>, id: &str) -> &'a [String] {
    let plan = plans.get(id).unwrap_or_else(|| panic!("the {id} package says a source"));
    let rules::EngineSource::Pip { packages } = &plan.source else { panic!("{id}: not pip: {}", plan.source.kind()) };
    packages
}

/// What a package of vLLM-Omni's recipes pins of vLLM (#385): vLLM-Omni first, and vLLM with what it asks for at an exact version —
/// torch, torchvision, torchaudio and FlashInfer — at the versions of the package `vllm`, for one vLLM stands on a machine and moves in
/// all its packages at once. How many packages a package on vLLM pins is the guard's (scripts/check_engine_packages.py): it measures
/// them by the package `vllm`, and the number lives there alone.
fn vllm_omni_pins<'a>(plans: &'a BTreeMap<String, rules::EnginePlan>, id: &str) -> &'a [String] {
    let (packages, vllm) = (pip_pins(plans, id), pip_pins(plans, "vllm"));
    assert_eq!(
        packages.first().map(String::as_str),
        Some("vllm-omni==0.30.0"),
        "{id}: the engine first, its version names the folder"
    );
    for name in ["vllm", "torch", "torchvision", "torchaudio", "flashinfer-python"] {
        let line = vllm
            .iter()
            .find(|pin| pin.split("==").next() == Some(name))
            .unwrap_or_else(|| panic!("the vllm package pins {name}"));
        assert!(packages.contains(line), "{id}: {line}, as the vllm package pins it — one vLLM stands on a machine");
    }
    packages
}

/// Qwen3-Omni's package (#229), the pattern of the voice engines with a venv: vLLM-Omni and vLLM of one release, 0.30.0, and every
/// other package of the venv the machine holds at its exact version (#385), into the venv of the version's folder, which its launcher
/// (the one of vLLM-Omni's three recipes, in the package's folder) runs on.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_qwen3_omni_package_installs_vllm_omni_and_vllm_of_one_release_into_the_venv_of_its_version() {
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    let plan = plans.get("qwen3-omni").expect("the qwen3-omni package says a source");
    let packages = vllm_omni_pins(&plans, "qwen3-omni");
    assert!(
        !packages.iter().any(|pin| pin.starts_with("step-audio2==")),
        "negative: Step-Audio 2's own package is no pin of Qwen3-Omni's venv"
    );
    assert_eq!(plan.tag(), "qwen3-omni@0.30.0", "vLLM-Omni's version names its folder, ~/engines/qwen3-omni/0.30.0");
    assert_eq!(
        plan.needs.python.as_ref().map(rules::Release::text),
        Some("3.12"),
        "the pins are the venv's of Python 3.12, whose scipy 1.18.1 asks it: on vllm-omni's own floor, 3.10, pip would fail midway"
    );
    assert_eq!(plan.needs.cuda.as_ref().map(rules::Release::text), Some("13.0"), "torch 2.13.0's wheels carry CUDA 13.0");
    assert!(
        plan.install.iter().all(|step| step.run.starts_with("venv/bin/python ")),
        "the steps only look at the venv the scout made: {:?}",
        plan.install
    );
    assert!(plan.fetch.is_empty(), "negative: nothing beside the source");
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
    assert!(
        shelf.facts()["qwen3-omni"].newer.is_empty(),
        "negative: no version to move to — a pip package's newer version moves its first pin only, and vllm-omni of a newer release \
         beside vllm 0.30.0 is no release of either"
    );
    assert_eq!(
        shelf.assets().unwrap().groups().find(|(id, _)| *id == "qwen3-omni").map(|(_, names)| names.to_vec()),
        Some(vec!["run_vllm_omni.sh", "engine_home.sh"]),
        "the launcher of the three recipes rides with its package, beside the rule of an engine's home"
    );
}

/// The other two recipes of vLLM-Omni (#229), Step-Audio 2 and Qwen3-TTS: a package each, a venv each, of the release the machines run
/// with every package of it pinned (#385) — Step-Audio 2's with its own package for Token2Wav —, and no file of their own: their cells
/// run Qwen3-Omni's launcher by its name.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_step_audio2_and_qwen3_tts_packages_install_a_venv_each_and_run_qwen3_omni_s_launcher() {
    let shelf = PackageShelf::built_in().unwrap();
    let registry = RunnerRegistry::new(&defaults()).unwrap();
    let plans = shelf.plans();
    let assets = shelf.assets().unwrap();
    for (id, own, imports) in [
        ("step-audio2", Some("step-audio2==1.0.0"), "import vllm, vllm_omni, token2wav"),
        ("qwen3-tts", None, "import vllm, vllm_omni"),
    ] {
        let plan = plans.get(id).unwrap_or_else(|| panic!("the {id} package says a source"));
        let packages = vllm_omni_pins(&plans, id);
        assert_eq!(
            packages.iter().find(|pin| pin.starts_with("step-audio2==")).map(String::as_str),
            own,
            "{id}: Step-Audio 2's own package, for its Token2Wav stage, is a pin of its venv and of no other recipe's"
        );
        assert_eq!(
            plan.needs.python.as_ref().map(rules::Release::text),
            Some("3.12"),
            "{id}: the pins are the venv's of Python 3.12, whose scipy 1.18.1 asks it"
        );
        assert_eq!(plan.tag(), format!("{id}@0.30.0"), "{id}: ~/engines/{id}/0.30.0, a venv of its own");
        let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
        assert_eq!(runs, [format!("venv/bin/python -c '{imports}'")], "{id}: what the recipe loads, checked in its own Python");
        assert!(shelf.facts()[id].newer.is_empty(), "negative: {id} names no version past its pin, as Qwen3-Omni's does not");
        assert!(assets.groups().all(|(group, _)| group != id), "negative: {id} keeps no file of its own");
        assert_eq!(
            registry.get(id).as_json()["launcher"],
            "run_vllm_omni.sh",
            "{id}: its line names the launcher of Qwen3-Omni's package"
        );
        assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "{id}: the plan reads back as it is written");
    }
}

/// MiniCPM-o's package (#229): llama.cpp-omni at the tag the machines run, patched before it is configured, built for every card of
/// the machine, and the server asked for its usage, which touches no card.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_minicpm_omni_package_builds_its_patched_tag_for_every_card_of_the_machine() {
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    let plan = plans.get("minicpm-omni").expect("the minicpm-omni package says a source");
    let rules::EngineSource::Git { url, tag, commit } = &plan.source else { panic!("not git: {}", plan.source.kind()) };
    assert_eq!(
        (url.as_str(), tag.as_str(), commit.as_str()),
        ("https://github.com/tc-mb/llama.cpp-omni.git", "b280", "88bd37eb671f67cf8d747140ed100231756e0bc3"),
        "the tag the machines run, at its commit"
    );
    assert_eq!(plan.tag(), "minicpm-omni@b280", "~/engines/minicpm-omni/b280, the checkout");
    let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
    let [patch, configure, build, check] = runs.as_slice() else { panic!("four steps: {runs:?}") };
    assert!(patch.contains("tools/omni/omni.cpp") && patch.contains("!is_end_of_turn"), "the duplex patch first: {patch}");
    assert!(
        configure.contains("nvidia-smi --query-gpu=compute_cap") && configure.contains("build/.arch"),
        "every card's architecture, kept beside the build: {configure}"
    );
    for flag in ["-DLLAMA_OPENSSL=OFF", "-Xcicc -O1", "-DF_NOCACHE=-1", "--allow-shlib-undefined", "-DGGML_NATIVE=OFF"] {
        assert!(configure.contains(flag), "the configure keeps {flag} of the launcher of before: {configure}");
    }
    assert_eq!(*build, "cmake --build build --target llama-omni-server -j8");
    assert_eq!(*check, "build/bin/llama-omni-server --help > /dev/null");
    let tools: Vec<&str> = plan.needs.tools.iter().map(String::as_str).collect();
    assert_eq!(
        tools,
        ["cmake", "make", "g++", "nvcc", "nvidia-smi"],
        "what the machine's owner installs, said before the install"
    );
    assert!(plan.fetch.is_empty(), "negative: nothing beside the source");
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
    assert_eq!(
        shelf.assets().unwrap().groups().find(|(id, _)| *id == "minicpm-omni").map(|(_, names)| names.to_vec()),
        Some(vec!["run_minicpm_omni.sh", "engine_home.sh"]),
        "its launcher rides with its package, beside the rule of an engine's home"
    );
}

/// GR00T's package (#229): the commit the machines run, from GitHub's archive of it — no tag stands on it —, its own lock installed by
/// the uv it fetches beside it, in the archive's one top folder, where its launcher finds it.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_gr00t_package_installs_its_lock_in_the_archive_s_top_folder_with_the_uv_it_fetches() {
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    let plan = plans.get("gr00t").expect("the gr00t package says a source");
    let rules::EngineSource::Archive { url, sha256, version } = &plan.source else {
        panic!("not an archive: {}", plan.source.kind())
    };
    let commit = "d2b7e75b937e3ec9aa5dbc798f08b89692c49734";
    assert_eq!(
        url,
        &format!("https://github.com/NVIDIA/Isaac-GR00T/archive/{commit}.tar.gz"),
        "the archive of the pinned commit"
    );
    assert_eq!(sha256, "46672c91df2343b2f125f70e99d7596f4d7c25a8c501970ec89057806d0ca1ef");
    assert_eq!(version, "n1.7-release-19-gd2b7e75", "what git says of the commit names the folder");
    let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
    assert!(runs.first().is_some_and(|run| run.contains("ffmpeg -version")), "FFmpeg is asked before anything comes: {runs:?}");
    let sync = runs.iter().position(|run| run.contains(" sync --frozen")).expect("the project's own lock, as it is");
    assert!(runs[sync].starts_with("cd Isaac-GR00T-* && UV_PYTHON_DOWNLOADS=never "), "in the one top folder: {}", runs[sync]);
    assert!(runs[sync].contains("python3.12"), "on the machine's Python 3.12: {}", runs[sync]);
    let [uv] = plan.fetch.as_slice() else { panic!("one file beside the source: {:?}", plan.fetch) };
    assert!(runs.iter().skip(sync).any(|run| run.starts_with("rm ") && run.contains(&uv.name)), "uv goes once the lock is in");
    assert!(
        runs.last().is_some_and(|run| run.contains("torch.cuda.is_available()")),
        "the runtime's torch sees the cards: {runs:?}"
    );
    assert!(shelf.facts()["gr00t"].newer.is_empty(), "negative: no version past the pin: the authors' main is no release");
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
    assert_eq!(
        shelf.assets().unwrap().groups().find(|(id, _)| *id == "gr00t").map(|(_, names)| names.to_vec()),
        Some(vec!["run_gr00t.sh", "engine_home.sh", "cell_base.py", "gr00t_server.py"]),
        "its launcher and its cell server ride with its package, beside the shared files of cells/"
    );
}

/// A file the catalog fetches beside a source (`[[fetch]]`) under one name is one file in every package that names it: uv 0.13.0 is
/// fetched by LFM2.5-Audio's package and GR00T's, and two pins of it could part without a word.
#[cfg(not(feature = "half_two"))]
#[test]
fn a_file_fetched_under_one_name_is_one_file_across_the_catalog() {
    let mut seen: std::collections::BTreeMap<String, (String, String, String)> = std::collections::BTreeMap::new();
    let mut shared = 0;
    for (id, plan) in PackageShelf::built_in().unwrap().plans() {
        for file in &plan.fetch {
            let pin = (file.url.clone(), file.sha256.clone());
            match seen.get(&file.name) {
                Some((url, sum, by)) => {
                    assert_eq!((url, sum), (&pin.0, &pin.1), "{} of {id} and of {by}: one name, two pins", file.name);
                    shared += 1;
                }
                None => {
                    seen.insert(file.name.clone(), (pin.0, pin.1, id.clone()));
                }
            }
        }
    }
    assert!(shared >= 1, "the rule holds something: uv's archive is fetched by more than one package");
}

/// PersonaPlex's package (#229): the commit the machines run, from GitHub's archive of it — the repository has no tags —, patched
/// before anything is installed, then its own Python with the packages that were proven at exact versions and NVIDIA's Moshi without
/// its stale pins.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_personaplex_package_installs_its_pinned_commit_patched_into_the_venv_of_its_version() {
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    let plan = plans.get("personaplex").expect("the personaplex package says a source");
    let rules::EngineSource::Archive { url, sha256, version } = &plan.source else {
        panic!("not an archive: {}", plan.source.kind())
    };
    let commit = "3428dfd95309a7f3c84fd93259ded0f810d1ff91";
    assert_eq!(
        url,
        &format!("https://github.com/NVIDIA/personaplex/archive/{commit}.tar.gz"),
        "the archive of the pinned commit"
    );
    assert_eq!(sha256, "e02f1addf03d028b4fbb90f4483d559de753a580f60d8e741fec0e822dc189b7");
    assert!(commit.starts_with(version.as_str()), "the version names the commit: {version}");
    assert_eq!(plan.tag(), "personaplex@3428dfd", "~/engines/personaplex/3428dfd");
    let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
    let venv = runs.iter().position(|run| *run == "python3 -m venv venv").expect("its own Python");
    assert!(
        runs.iter().take(venv).filter(|run| run.contains("sed ")).count() == 2,
        "both patches before the venv, so no package is installed from a source that is not patched: {runs:?}"
    );
    let pins = runs.iter().find(|run| run.contains("--only-binary=:all:")).expect("the dependencies, binary wheels only");
    let words: Vec<&str> = pins.split(' ').filter(|word| word.contains("==")).collect();
    assert_eq!(words.first(), Some(&"torch==2.13.0"), "torch for Blackwell first: {pins}");
    assert_eq!(words.len(), 9, "every dependency at an exact version: {words:?}");
    assert!(
        runs.iter().any(|run| run.ends_with("--no-deps ./personaplex-*/moshi")),
        "NVIDIA's Moshi from the archive's one top folder, without its stale pins: {runs:?}"
    );
    assert!(!runs.iter().any(|run| run.contains("moshi.server")), "negative: no step imports the server, which would run it");
    assert_eq!(plan.needs.cuda.as_ref().map(rules::Release::text), Some("13.0"), "torch 2.13.0's wheels carry CUDA 13.0");
    assert!(plan.fetch.is_empty(), "negative: nothing beside the source");
    assert!(shelf.facts()["personaplex"].newer.is_empty(), "negative: no version past the pin: the authors' main is no release");
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
    assert_eq!(
        shelf.assets().unwrap().groups().find(|(id, _)| *id == "personaplex").map(|(_, names)| names.to_vec()),
        Some(vec!["run_personaplex.sh", "engine_home.sh"]),
        "its launcher rides with its package, beside the rule of an engine's home"
    );
}

/// LFM2.5-Audio's package (#229): the tag the machines run, pinned by the commit its annotated tag points to; the package's own lock
/// installed by the uv release it was installed with before, fetched beside the source by its SHA-256 and gone once the lock is in.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_lfm_audio_package_installs_its_lock_with_the_uv_it_fetches_beside_its_tag() {
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    let plan = plans.get("lfm-audio").expect("the lfm-audio package says a source");
    let rules::EngineSource::Git { url, tag, commit } = &plan.source else { panic!("not git: {}", plan.source.kind()) };
    assert_eq!(
        (url.as_str(), tag.as_str(), commit.as_str()),
        ("https://github.com/Liquid4All/liquid-audio.git", "v1.3.0", "19e65845923a7f136442c95137884ec61eb386aa"),
        "the tag the machines run, at the commit it peels to"
    );
    assert_eq!(plan.tag(), "lfm-audio@v1.3.0", "~/engines/lfm-audio/v1.3.0, the checkout");
    let [uv] = plan.fetch.as_slice() else { panic!("one file beside the source: {:?}", plan.fetch) };
    assert_eq!(uv.url, "https://github.com/astral-sh/uv/releases/download/0.13.0/uv-x86_64-unknown-linux-gnu.tar.gz");
    assert_eq!(uv.sha256, "1468ebd5a5541121837c5a2817b9972ba6090fa6caa3d142620850a47fb75154", "the uv GR00T's package pins too");
    let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
    let sync = runs.iter().position(|run| run.contains(" sync --frozen --no-dev")).expect("the package's own lock, as it is");
    assert!(runs[sync].contains("UV_PYTHON_DOWNLOADS=never"), "the machine's own Python, never one uv downloads: {}", runs[sync]);
    let gone = runs.iter().position(|run| run.starts_with("rm ") && run.contains(&uv.name)).expect("uv goes once the lock is in");
    assert!(sync < gone && gone < runs.len() - 1, "uv is removed after the sync and before the check: {runs:?}");
    assert!(
        runs.last().is_some_and(|run| run.starts_with(".venv/bin/python -c ")),
        "what the server imports is checked last: {runs:?}"
    );
    let licence = shelf.facts()["lfm-audio"].license.clone();
    assert_eq!(
        licence.as_deref(),
        Some("LicenseRef-LFM-Open-License-v1.0"),
        "Liquid AI's own licence, as its pyproject names it"
    );
    assert!(shelf.facts()["lfm-audio"].newer.is_empty(), "v1.3.0 is the newest tag");
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
    assert_eq!(
        shelf.assets().unwrap().groups().find(|(id, _)| *id == "lfm-audio").map(|(_, names)| names.to_vec()),
        Some(vec!["run_lfm_audio.sh", "engine_home.sh", "cell_base.py", "lfm_audio_server.py"]),
        "its launcher and its cell server ride with its package, beside the shared files of cells/"
    );
}

/// Strata's two packages (#229), each on the version the owner chose on 2026-11-22, into the folder of its version: Qwen's on the newest
/// Strata, v0.2.19 (StrataLaunch.KNOWS), whose Terminal is terminal/ of the checkout; DeepSeek's frozen on v0.2.13.1, the last Strata
/// that runs it, its Terminal the checkout itself. Qwen's compiles its engine after a look at the compiler, and answers no question by
/// itself; DeepSeek's takes the engine package the feeds keep frozen by its SHA-256, has Strata check and unpack it, and compiles nothing.
#[cfg(not(feature = "half_two"))]
#[test]
fn strata_s_packages_install_the_pinned_release_into_the_folders_of_their_versions() {
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    let pins = [
        ("strata", "v0.2.19", "c6f6427d9de9016fd92d13e29740f65625261df7", "python3 -m venv terminal/.venv"),
        ("strata-ds", "v0.2.13.1", "628f74955a56fcba092495b800dd02af75373a0f", "python3 -m venv .venv"),
    ];
    for (id, version, pinned, venv) in pins {
        let plan = plans.get(id).expect("each Strata package says a source");
        let rules::EngineSource::Git { url, tag, commit } = &plan.source else {
            panic!("{id}: not a repository: {}", plan.source.kind())
        };
        assert_eq!(url, "https://github.com/Niko1221/Strata.git", "{id}");
        assert_eq!((tag.as_str(), commit.as_str()), (version, pinned), "{id}: the tag at its pinned commit");
        assert_eq!(plan.tag(), format!("{id}@{version}"), "{id}: its folder, ~/engines/{id}/{version}");
        let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
        assert_eq!(runs.first().copied(), Some(venv), "{id}: the venv in Strata's Terminal, where run_strata.sh looks for it");
        assert!(runs.iter().all(|run| !rules::PinForms::asks_root(run)), "{id}: no step asks for root");
        assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "{id}: the plan reads back as it is written");
    }
    let qwen: Vec<&str> = plans["strata"].install.iter().map(|step| step.run.as_str()).collect();
    assert!(
        qwen.iter().all(|run| run.starts_with("cd terminal && ") || run.contains(" terminal/")),
        "every step works in Strata's Terminal, terminal/: {qwen:?}"
    );
    let look =
        qwen.iter().position(|run| run.contains("setup.CUDA_SM120_FIXED_BUILD")).expect("a step holds nvcc to Strata's rule");
    let build = qwen.iter().position(|run| run.contains("setup.build_engine(")).expect("a step compiles the engine");
    assert!(look < build, "the compiler is looked at before it compiles: {qwen:?}");
    assert!(
        qwen[look].contains("version < (13, 0)"),
        "negative: a toolkit before CUDA 13 is refused, not installed by Strata with sudo"
    );
    assert!(qwen[build].contains(", \"none\", False, "), "the build answers no question by itself, and builds no image encoder");
    // Strata compiles only Flash-Next's engine: the program of Qwen4 comes as its release's archive, which Strata's own function
    // takes through the signed feed of the tag installed (#544, the owner's choice A2 of #527).
    let fetch = qwen
        .iter()
        .position(|run| run.contains("shape_engine.ensure(\"q4_lite\""))
        .expect("a step takes strata-q4-lite, Strata's program of Qwen4");
    assert!(build < fetch, "the engine of Flash-Next is compiled first: {qwen:?}");
    let program = qwen[fetch];
    assert!(
        program.contains("tag=\"$(git describe --tags --exact-match)\""),
        "the step reads the tag of the checkout, so a version «Обновить…» installs takes its own release: {program}"
    );
    assert!(
        program.contains("f\"https://github.com/Niko1221/Strata/releases/download/{tag}\""),
        "the feed of the tag's own release, which Strata checks with its keys: {program}"
    );
    assert!(
        program.contains("components=pathlib.Path(\"../components\").resolve()"),
        "the program lands in <version folder>/components/, the folder the launch hands the server (#545): {program}"
    );
    assert!(
        program.contains("EXTRA_PROGRAMS"),
        "negative: a Strata before v0.2.26 knows no strata-q4-lite, and its install does not fail on it: {program}"
    );
    assert!(
        program.contains("if exe is None")
            && program.contains("engine_component.program_path(pathlib.Path(exe), \"strata-q4-lite\")")
            && program.contains("program.is_file()"),
        "negative: a fetch Strata refuses, or an archive without the program, fails the install: no version looks whole without it: \
         {program}"
    );
    let said = plans["strata"].install.iter().find(|step| step.run == program).and_then(|step| step.say.as_deref());
    assert!(
        said.is_some_and(|said| said.contains("signed feed") && said.contains("0.6 to 1.1 GB")),
        "a person reads before the install that the step downloads, through what and how much: {said:?}"
    );
    assert!(
        qwen.iter().all(|run| !run.contains("curl") && !run.contains("wget")),
        "negative: no step downloads by itself beside Strata's signed feed"
    );
    let deepseek: Vec<&str> = plans["strata-ds"].install.iter().map(|step| step.run.as_str()).collect();
    assert!(deepseek.iter().all(|run| !run.contains("build_engine")), "negative: DeepSeek's package compiles nothing");
    assert!(
        deepseek.iter().all(|run| !run.contains("curl")),
        "negative: no step fetches: the file is the package's to say (#225)"
    );
    let [file] = plans["strata-ds"].fetch.as_slice() else {
        panic!("the engine package of the release, one file beside the source: {:?}", plans["strata-ds"].fetch)
    };
    assert_eq!(
        (file.url.as_str(), file.sha256.as_str()),
        (
            "https://github.com/Niko1221/Strata/releases/download/v0.2.13/strata-dsv41-0.1.59-linux-x86_64-cuda-cuda13.tar.gz",
            "4440a62b6aaf51d740f8c37fcc0e7b28cf79ba37aaa199a214b98067c5bf36ad"
        ),
        "the engine 0.1.59 the feeds keep frozen on the release of 0.2.13, at its pinned SHA-256"
    );
    let unpack = deepseek.iter().find(|run| run.contains("setup.get_dsv41_engine(")).expect("Strata checks and unpacks it");
    assert!(unpack.contains(&format!("False, \"{}\")", file.name)), "Strata is handed the file fetched: {unpack}");
    assert!(unpack.ends_with(&format!("&& rm {}", file.name)), "the package goes once unpacked: {unpack}");
    assert!(plans["strata"].fetch.is_empty(), "negative: Qwen's package fetches nothing beside its source");
    let facts = shelf.facts();
    assert!(
        facts["strata-ds"].frozen.as_deref().is_some_and(|why| why.contains("0.2.13.1") && why.contains("0.2.14")),
        "DeepSeek's package says in words why it stays: {:?}",
        facts["strata-ds"].frozen
    );
    assert_eq!(facts["strata"].frozen, None, "negative: Qwen's moves on with Strata");
}

/// InferSSD's package (#229): the build the machines run since 2026-11-03, v0.1.1 at its pinned commit, into the folder of its version.
/// The folder is the checkout, and the steps make there what run_inferssd.sh runs: the venv, the CUDA build, the descriptor a cell's
/// launch reads.
#[cfg(not(feature = "half_two"))]
#[test]
fn the_inferssd_package_builds_its_pinned_tag_into_the_folder_of_its_version() {
    let shelf = PackageShelf::built_in().unwrap();
    let plans = shelf.plans();
    let plan = plans.get("inferssd").expect("the inferssd package says a source");
    let rules::EngineSource::Git { url, tag, commit } = &plan.source else { panic!("not a repository: {}", plan.source.kind()) };
    assert_eq!(url, "https://github.com/wici-ai/inferssd.git");
    assert_eq!(
        (tag.as_str(), commit.as_str()),
        ("v0.1.1", "d326616c257585fd8e9176de1fc36fcd823c09f7"),
        "the tag of the build the machines run, at its pinned commit"
    );
    assert_eq!(plan.tag(), "inferssd@v0.1.1", "its folder: ~/engines/inferssd/v0.1.1");
    let runs: Vec<&str> = plan.install.iter().map(|step| step.run.as_str()).collect();
    assert_eq!(runs.first().copied(), Some("python3 -m venv .venv"), "the venv run_inferssd.sh runs: .venv of the checkout");
    let at =
        |needle: &str| runs.iter().position(|run| run.contains(needle)).unwrap_or_else(|| panic!("no step {needle}: {runs:?}"));
    assert!(runs[at("pip install")].contains(" cmake==4.4.4 ninja==1.13.2 ./framework"), "the build's tools at exact versions");
    assert!(
        at("liburing.h") < at("--preset linux-cuda") && at("--preset linux-cuda") < at("--build build-linux-cuda"),
        "the headers looked at, then the build configured, then compiled: {runs:?}"
    );
    assert!(
        at("--build build-linux-cuda") < at("--output engine-resources.json"),
        "the descriptor run_inferssd.sh reads, written of the build: {runs:?}"
    );
    assert!(runs.iter().all(|run| !rules::PinForms::asks_root(run)), "no step asks for root");
    assert!(
        runs.iter().all(|run| !run.contains("git clone") && !run.contains("curl")),
        "negative: no step fetches: the source is the scout's to bring, at its commit"
    );
    assert_eq!(plan.needs.cuda.as_ref().map(rules::Release::text), Some("13.0"), "the CUDA its own CI compiles with");
    assert_eq!(&rules::EnginePlan::read(&plan.json()).unwrap(), plan, "the plan reads back as it is written");
    assert_eq!(shelf.facts()["inferssd"].frozen, None, "negative: it moves on, once its wrapper speaks the newer launch");
}

/// A file of a package's folder is one of its package's list, and one name is one file: a scout lays every cell's files in one `$HOME`.
#[cfg(not(feature = "half_two"))]
#[test]
fn a_file_of_a_package_s_folder_no_list_names_or_two_folders_hold_refuses_the_catalog() {
    let groups = vec![("one".to_string(), vec!["run_one.sh", "engine_home.sh"]), ("two".to_string(), vec!["run_two.sh"])];
    let fine = PackageAssets::of(groups.clone(), &[("one", "run_one.sh", b"a"), ("two", "run_two.sh", b"b")]).unwrap();
    assert_eq!(fine.file("run_one.sh"), Some(&b"a"[..]));
    assert_eq!(fine.file("engine_home.sh"), None, "a name of cells/ is no package's file");
    assert_eq!(fine.groups().count(), 2);
    let stray = PackageAssets::of(groups.clone(), &[("one", "notes.txt", b"x")]).unwrap_err();
    assert_eq!((stray.file.as_str(), stray.why), ("engines/one/engine.toml", Why::Asset), "{stray}");
    let elsewhere = PackageAssets::of(groups, &[("two", "run_one.sh", b"a")]).unwrap_err();
    assert_eq!(elsewhere.why, Why::Asset, "negative: a name of another package's list is no file of this folder's: {elsewhere}");
    let both = vec![("one".to_string(), vec!["run.sh"]), ("two".to_string(), vec!["run.sh"])];
    let twice = PackageAssets::of(both, &[("one", "run.sh", b"a"), ("two", "run.sh", b"b")]).unwrap_err();
    assert!(twice.detail.contains("two packages"), "{twice}");
    let catalog = PackageShelf::built_in().unwrap().assets().unwrap();
    assert!(catalog.file("run_basalt.sh").is_some() && catalog.file("basalt_launch.py").is_some(), "Basalt's own, compiled in");
}

/// The packages of the catalog that say nothing of what their engine does (`engine.jobs`): since #363 the package is the one word of it —
/// the program keeps no table of what a runner does —, and a catalog engine that said none would draw its cells with no job at all.
fn jobs_unsaid(shelf: &PackageShelf) -> Vec<String> {
    shelf.facts().into_iter().filter(|(_, facts)| facts.jobs.is_empty()).map(|(id, _)| id).collect()
}

#[cfg(not(feature = "half_two"))]
#[test]
fn every_package_of_the_catalog_says_what_its_engine_does() {
    assert!(jobs_unsaid(&PackageShelf::built_in().unwrap()).is_empty(), "the catalog");
    let planted: Vec<(String, String)> = PackageShelf::BUILT_IN
        .iter()
        .map(|(id, text)| {
            let text = if *id == "whisper" { text.replace("jobs = [\"asr\"]\n", "") } else { (*text).to_string() };
            ((*id).to_string(), text)
        })
        .collect();
    let planted: Vec<(&str, &str)> = planted.iter().map(|(id, text)| (id.as_str(), text.as_str())).collect();
    assert_eq!(jobs_unsaid(&PackageShelf::of(&planted).unwrap()), ["whisper"], "negative: a package that says no job");
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_package_s_own_words_are_said_in_the_reader_s_language_else_in_english() {
    let text = "format = 1\n\n[engine]\nid = \"sample\"\n\n[words.name]\nen = \"Sample\"\nru = \"Образец\"\n";
    let facts = PackageShelf::of(&[("sample", text)]).unwrap().facts().remove("sample").unwrap();
    assert_eq!(facts.name.in_language("ru"), Some("Образец"));
    assert_eq!(facts.name.in_language("de"), Some("Sample"), "a language it does not say: English");
    assert!(!facts.about.said() && facts.about.in_language("en").is_none(), "nothing said: nothing made up");
    assert_eq!(facts.name.json(), serde_json::json!({"en": "Sample", "ru": "Образец"}));
}

#[cfg(not(feature = "half_two"))]
#[test]
fn a_linked_package_can_say_its_benefits_limits_requirements_and_field_help() {
    let text = LINKED_FORK.replace(
        "[source.git]",
        "[words.benefits]\nen = \"Runs locally\"\nru = \"Работает локально\"\n\n\
         [words.minus]\nen = \"Text only\"\n\n\
         [words.needs]\nen = \"Needs one model\"\n\n\
         [words.fields.MODEL_FILE]\nen = \"The file to open\"\n\n[source.git]",
    );
    LinkRules::hold("sierra-fork", &text, None).unwrap();
    let registry = RunnerRegistry::new(&defaults()).unwrap();
    registry.linked(vec![("sierra-fork".to_string(), text)]);
    let rows = registry.registry_json();
    let row = rows.as_array().unwrap().iter().find(|row| row["id"] == "sierra-fork").unwrap();
    assert_eq!(row["words"]["benefits"]["ru"], "Работает локально");
    assert_eq!(row["words"]["minus"]["en"], "Text only");
    assert_eq!(row["words"]["needs"]["en"], "Needs one model");
    assert_eq!(row["words"]["fields"]["MODEL_FILE"]["en"], "The file to open");
}

/// A field that excludes others names fields beside it (`excludes` in the format's table, #229): the rule of `[frozen]` and `[[newer]]`
/// stands only where both are fields of one table. A table whose field excludes no such field, or itself, does not read: the program's
/// defect, said as such.
#[cfg(not(feature = "half_two"))]
#[test]
fn a_field_of_the_format_excludes_only_another_field_beside_it() {
    let table = |excludes: &str| {
        serde_json::json!({"format": 1, "fields": [
            {"name": "frozen", "type": "table", "excludes": [excludes], "fields": [{"name": "why", "type": "text", "step": "#229"}]},
            {"name": "newer", "type": "tables", "fields": [{"name": "version", "type": "word", "step": "#229"}]},
        ]})
    };
    assert!(super::schema::PackageSchema::of(&table("newer")).is_ok(), "a field beside it");
    let stray = super::schema::PackageSchema::of(&table("nower")).err().unwrap();
    assert_eq!(stray, "frozen: excludes nower, which is no other field beside it", "negative: no such field");
    let itself = super::schema::PackageSchema::of(&table("frozen")).err().unwrap();
    assert_eq!(itself, "frozen: excludes frozen, which is no other field beside it", "negative: itself");
}

/// A package of the engine's own (#224, #397) says where its server listens, in the head of its line, which always stands (`{host}`):
/// the caravan knows nothing of where an engine it has never seen listens. And it brings no files of its own (`[assets]`): the controller
/// hands a scout the catalog's files alone, so its start runs what its install laid in `{home}`.
#[cfg(not(feature = "half_two"))]
#[test]
fn a_package_added_by_link_says_where_its_server_listens_and_brings_no_files_of_its_own() {
    let with = |part: &str| LINKED_FORK.replace("[source.git]", &format!("{part}\n[source.git]"));
    let hold = |text: &str| LinkRules::hold("sierra-fork", text, None);
    let listens = with("[start]\ncommand = \"{home}/bin/serve --host {host} --port {port}\"\n");
    assert!(hold(&listens).is_ok(), "{:?}", hold(&listens));
    assert!(hold(LINKED_FORK).is_ok(), "a fork of llama.cpp with no start line of its own, as before");
    let silent = hold(&with("[start]\ncommand = \"{home}/bin/serve --port {port}\"\n")).unwrap_err();
    assert_eq!((silent.file.as_str(), silent.at.as_str(), silent.why), ("caravan-engine.toml", "start.command", Why::Start));
    assert!(silent.detail.contains("{host}"), "{silent}");
    let grouped =
        with("[start]\ncommand = \"{home}/bin/serve --port {port}\"\n\n[[start.args]]\nwords = [\"--host\", \"{host}\"]\n");
    assert_eq!(hold(&grouped).unwrap_err().at, "start.command", "the address stands in the head, which always stands");
    let files = hold(&with("[assets]\nfiles = [\"run_serve.sh\"]\n")).unwrap_err();
    assert_eq!((files.at.as_str(), files.why), ("assets", Why::Asset), "{files}");
    let catalog = "format = 1\n\n[engine]\nid = \"sample\"\n\n[start]\ncommand = \"serve --port {port}\"\n\n[assets]\nfiles = [\"run_x.sh\"]\n";
    assert!(
        PackageShelf::of(&[("sample", catalog)]).is_ok(),
        "negative: a package of the catalog brings its files and says its address itself"
    );
}

/// A start line read into the row (`[start]`, #397), every field as the package said it; the rule of the model's folder `picked`, where
/// it says none. Its one reader builds the line from the row (`StartLine`, #398).
#[cfg(not(feature = "half_two"))]
#[test]
fn a_package_s_start_line_is_read_into_its_row_as_it_says_it() {
    let text = "format = 1\n\n[engine]\nid = \"sample\"\n\n[models]\nmodel_field = \"TTS_ENGINE\"\nchoices = [\"xtts\", \"f5\"]\n\n\
                [start]\ncommand = \"bash $HOME/run_tts.sh {port} {TTS_ENGINE}\"\n\n[[start.args]]\nwords = [\"--\", \"{extra}\"]\n\n\
                [start.env]\nTTS_HOME = \"{home}\"\n";
    let row = PackageShelf::of(&[("sample", text)]).unwrap().take("sample").unwrap();
    assert_eq!(row.model_choices, ["xtts", "f5"], "the closed set, in the package's order: the first is the empty field's");
    let start = row.start.expect("the package says a start line");
    assert_eq!(start.command, "bash $HOME/run_tts.sh {port} {TTS_ENGINE}");
    assert_eq!(start.args.iter().map(|group| group.words).collect::<Vec<_>>(), [["--", "{extra}"]]);
    assert_eq!((start.args[0].unless, start.args[0].when), (&[][..], None), "a group that says neither stands at any value");
    assert_eq!(start.env, [("TTS_HOME", "{home}")]);
    assert_eq!(start.folder_rule, FolderRule::Picked, "no rule said: {{model}} is the picked file itself");
    let none = PackageShelf::of(&[("sample", SAMPLE)]).unwrap().take("sample").unwrap();
    assert!(none.start.is_none() && none.model_choices.is_empty(), "negative: nothing said, nothing made up");
}

/// A frozen package (`[frozen]`, #229) says in its words why it stays on its version: the facts carry them, for the page of engines.
#[cfg(not(feature = "half_two"))]
#[test]
fn a_frozen_package_s_words_are_its_facts_and_a_package_that_moves_on_has_none() {
    let source =
        format!("[source.archive]\nurl = \"https://example.org/s-2.tar.gz\"\nsha256 = \"{}\"\nversion = \"2\"\n", "0".repeat(64));
    let frozen = format!(
        "format = 1\n\n[engine]\nid = \"sample\"\n\n{source}\n[frozen]\nwhy = \"the last release that runs the model\"\n"
    );
    let facts = PackageShelf::of(&[("sample", frozen.as_str())]).unwrap().facts().remove("sample").unwrap();
    assert_eq!(facts.frozen.as_deref(), Some("the last release that runs the model"));
    let moving = format!("format = 1\n\n[engine]\nid = \"sample\"\n\n{source}");
    let facts = PackageShelf::of(&[("sample", moving.as_str())]).unwrap().facts().remove("sample").unwrap();
    assert_eq!(facts.frozen, None, "negative: nothing said, nothing made up");
}
