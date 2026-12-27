//! The controller's half of the tables the browser's tests are held to: `contract/*.json`. The other half is the browser's own (`scripts/test_js_*.py` and the tests that name
//! a table), so the page and the program cannot part with neither going red.
// A test may stop where it found something wrong; clippy sees only `#[test]` bodies as tests, not their helpers.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use admin::common::draft::DraftFile;
use admin::common::freshness::ModelFreshness;
use admin::common::judges_mean::JudgesMean;
use admin::common::misc::SharedQueuePolicy;
use admin::common::model_jobs::ModelJobs;
use admin::common::window::Windows;
use admin::config::args::{ArgPaths, LlamaArgs, ModelHeaders};
use admin::config::draft_file::Speculation;
use admin::domain::aliases::BuildRoles;
use admin::domain::assembly::AssemblyFields;
use admin::domain::build_fields::BuildFields;
use admin::domain::model_architecture::ModelArchitecture;
use admin::domain::own_code::OwnCode;
use admin::domain::runner::{
    FolderRule, ModelGive, PackageShelf, PageName, PageSpec, RunCards, RunnerDefaults, RunnerRegistry, RunnerRow, StrataRunner,
};
use admin::fleet::cell_talk::TalkMode;
use admin::fleet::remote_cells::TokenRates;
use admin::models::defaults::ModelDefaults;
use admin::models::gguf_header::GgufHeader;
use admin::models::headers::ModelHeader;
use admin::models::hf::{CopyTraits, HubMemory, Namesakes};
use admin::models::listing::ModelListing;
use admin::models::model_code::ModelCode;
use admin::models::notes::ModelNotes;
use admin::models::verify::CheckpointLayout;
use admin::routes::AllRoutes;
use files::AtomicFile;
use rules::{AliasRole, AskedWindow, Coerce, DraftPart, KvCache, LlamaMemory, LlamaRoleFields, MachineOutput, Policy};
use serde_core::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError, TryLockError};

/// The tables' folder: beside `rust/`, or where `CARAVAN_CONTRACT_DIR` says for a copy of `rust/` that stands elsewhere.
fn folder() -> PathBuf {
    std::env::var_os("CARAVAN_CONTRACT_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../contract"), PathBuf::from)
}

/// A table as it stands. `scripts/check_rust_contract.py` finds the tables the program is held to by this call with the table's
/// name, so every test that holds the program to a table reads it here, a writer of the table too.
fn table(name: &str) -> Value {
    TableFile::named(name).read()
}

/// The rows of a sub-table: one with nothing in it holds nothing to anything.
fn rows<'a>(data: &'a Value, name: &str) -> &'a Vec<Value> {
    let rows = data[name].as_array().unwrap_or_else(|| panic!("{name}: not a list"));
    assert!(!rows.is_empty(), "{name}: no cases");
    rows
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_else(|| panic!("no text: {value}"))
}

fn config(value: &Value) -> BuildFields {
    BuildFields::of_map(value.as_object().unwrap_or_else(|| panic!("no config: {value}")).clone())
}

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults {
        models_dir: "/home/caravan/llama.cpp/models".to_string(),
        home: "/home/caravan".to_string(),
    })
    .unwrap()
}

/// Whether a run writes the program's words over the table: a change on purpose, and the file's diff in the merge request says what changed.
fn writing() -> bool {
    std::env::var_os("CARAVAN_CONTRACT_WRITE").is_some()
}

/// The writers' turn. A writer reads its table, puts its part in and writes the table back whole, and `runner_cards.json` has
/// several writers, each of its own part: at once, the one that wrote last put the other's part back as it had read it, and the run
/// passed (#559). The writers are this file's tests, threads of one process, so a lock of the process is their turn.
static WRITERS: Mutex<()> = Mutex::new(());

/// A table's file, `contract/<name>.json`: read by every test that holds the program to the table, rewritten by the tests that
/// write the program's words in (`writing`).
struct TableFile {
    path: PathBuf,
}

impl TableFile {
    fn named(name: &str) -> Self {
        Self { path: folder().join(format!("{name}.json")) }
    }

    fn read(&self) -> Value {
        let path = &self.path;
        serde_json::from_str(&fs::read_to_string(path).unwrap_or_else(|error| panic!("{path:?}: {error}"))).unwrap()
    }

    /// Writes the program's words in and gives the table as written. In the writers' turn the table is read as the writer before
    /// left it, `edit` puts this writer's part in, and the table is written back. The new file takes the old one's place whole
    /// (`AtomicFile`), so a test that reads the table meanwhile reads the old table or the new one. Written in place, the file
    /// was cut first, and a reader that came then read nothing: `EOF while parsing a value` (#559). `edit` writes no table
    /// itself: the turn is one writer's, and a writer that asked for it again in its own turn would never get it.
    fn rewrite(&self, edit: impl FnOnce(&mut Value)) -> Value {
        let path = &self.path;
        // A writer that failed in its turn wrote nothing: the next one takes the table as it is.
        let _turn = WRITERS.lock().unwrap_or_else(PoisonError::into_inner);
        let mut data = self.read();
        edit(&mut data);
        let mut out = Vec::new();
        let mut writer = serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(b" "));
        data.serialize(&mut writer).unwrap();
        out.push(b'\n');
        AtomicFile::write(path, &out).unwrap_or_else(|error| panic!("{path:?}: {error}"));
        data
    }
}

/// A table of the writing's own tests, in a folder of the test's own under the system's temporary one: never one of
/// `contract/`, which a run that writes the tables writes meanwhile.
fn scratch_table(test: &str, body: &str) -> TableFile {
    let folder = std::env::temp_dir().join(format!("caravan-contract-{test}-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let file = TableFile { path: folder.join("table.json") };
    fs::write(&file.path, body).unwrap();
    file
}

/// A test that reads a table while a writer writes it reads one table whole: the one it opened. Written in place, the table
/// gave such a reader the head of the old table and the tail of the new one, or nothing at all between the cut and the write
/// (#559).
#[test]
fn a_test_that_reads_a_table_as_it_is_written_reads_the_table_it_opened() {
    let before = json!({"said": "the table as the reader opened it"});
    let file = scratch_table("whole", &before.to_string());
    let mut reader = fs::File::open(&file.path).unwrap();
    let mut read = vec![0; 8];
    reader.read_exact(&mut read).unwrap();
    file.rewrite(|data| data["said"] = json!("the table a writer wrote meanwhile"));
    reader.read_to_end(&mut read).unwrap();
    let whole: Option<Value> = serde_json::from_slice(&read).ok();
    assert_eq!(whole, Some(before), "the reader read {:?}", String::from_utf8_lossy(&read));
    fs::remove_dir_all(file.path.parent().unwrap()).unwrap();
}

/// A writer puts its part in while the writers' turn is its own: no other writer takes the turn then. That the writer reads the
/// table in its turn too, two writers of one table at once show (the next test).
#[test]
fn a_writer_puts_its_part_into_the_table_in_the_writers_turn() {
    let file = scratch_table("turn", &json!({"free": "as read", "share": "as read"}).to_string());
    let written = file.rewrite(|data| {
        let waits = matches!(WRITERS.try_lock(), Err(TryLockError::WouldBlock));
        assert!(waits, "another writer may take the turn while this one puts its part in");
        data["free"] = json!("this writer's part");
    });
    assert_eq!(written, json!({"free": "this writer's part", "share": "as read"}));
    assert_eq!(file.read(), written, "the table on disk is the table as written");
    fs::remove_dir_all(file.path.parent().unwrap()).unwrap();
}

/// Two writers of one table, each of its own part, write it at once, round after round: every round of each stays in the table.
/// A writer that read the table out of its turn put the other's part back as it had read it, and the run passed (#559). With the
/// turn no two rounds overlap, and the test holds every time. Without it the test fails by chance: the more rounds, the likelier.
#[test]
fn two_writers_of_one_table_at_once_each_keep_their_part() {
    const ROUNDS: u64 = 200;
    let file = scratch_table("parts", &json!({"free": 0, "share": 0}).to_string());
    std::thread::scope(|threads| {
        for part in ["free", "share"] {
            let file = &file;
            threads.spawn(move || {
                for _ in 0..ROUNDS {
                    file.rewrite(|data| data[part] = json!(data[part].as_u64().unwrap() + 1));
                }
            });
        }
    });
    assert_eq!(file.read(), json!({"free": ROUNDS, "share": ROUNDS}), "a writer put the other's rounds back as it had read them");
    fs::remove_dir_all(file.path.parent().unwrap()).unwrap();
}

/// A table written back with nothing put in is the file it was, byte for byte: the writers write a table in the form the tables
/// are kept in, and a run that writes them changes a file only by the words it puts in.
#[test]
fn a_table_written_back_with_nothing_put_in_is_the_file_it_was() {
    let kept = fs::read_to_string(&TableFile::named("runner_cards").path).unwrap();
    let file = scratch_table("form", &kept);
    file.rewrite(|_| {});
    let written = fs::read_to_string(&file.path).unwrap();
    let first = kept.lines().zip(written.lines()).find(|(kept, written)| kept != written);
    assert!(written == kept, "written back: {} bytes for {}, the first other line {first:?}", written.len(), kept.len());
    fs::remove_dir_all(file.path.parent().unwrap()).unwrap();
}

/// The cards a start lands on, as the tables write them (`RunCards`).
fn said_cards(said: RunCards) -> Value {
    match said {
        RunCards::Named(cards) => json!(cards),
        RunCards::Every => json!("every"),
        RunCards::Processor => json!("processor"),
        RunCards::Unsaid => json!("unsaid"),
    }
}

#[test]
fn what_the_page_is_told_of_the_runners_and_the_talks() {
    let mut data = table("controller");
    if writing() {
        data = TableFile::named("controller").rewrite(|data| {
            data["runners"] = registry().registry_json();
            data["talkModes"] = TalkMode::all_json();
        });
    }
    assert_eq!(registry().registry_json(), data["runners"]);
    assert_eq!(TalkMode::all_json(), data["talkModes"]);
    assert_eq!(json!(PageSpec::PATTERN), data["pagePattern"]);
}

/// Where a model of a package's table lives (#228, #437): each row's folder of a repository is the one /hf downloads it into without a
/// quant (hf-downloads.js `destDir`, `DownloadFile::library_folder`), and the table a package declares (`models.table`) is a file its
/// folder hands the cell's server (`[assets] files`): the controller and the server read one file, no copy of it.
#[test]
fn a_table_s_folders_are_where_hf_downloads_and_its_file_is_handed_to_the_cell() {
    use admin::models::downloads::DownloadFile;
    use rules::model_table::ModelTable;
    let registry = registry();
    let assets = registry.assets();
    let mut declared = Vec::new();
    for runner in registry.all() {
        let (id, Some(name)) = (runner.row().id, runner.row().model_table) else { continue };
        let text =
            std::str::from_utf8(assets.file(name).unwrap_or_else(|| panic!("{id}: {name} is no file of its package"))).unwrap();
        let handed = assets.groups().find(|(group, _)| *group == id).map(|(_, files)| files.contains(&name));
        assert_eq!(handed, Some(true), "{id}: {name} is handed to the cell beside its server");
        let table = ModelTable::read(text).unwrap();
        for model in &table.rows {
            for place in model.places() {
                let Some(repo) = &place.repo else { continue };
                assert_eq!(place.folder, DownloadFile::library_folder(repo, "", &place.variant), "{id} {}", model.word);
            }
        }
        declared.push(id);
    }
    assert_eq!(
        declared,
        ["whisper", "moonshine", "translate", "voice-clone"],
        "the packages that declare a table, in the registry's order"
    );
}

/// Which of a repository's files of one name a copy on the disk is (#772): the page's copy of the rule (`HfCopies.origin`) runs the same table
/// (scripts/test_js_hf_catalog.py).
#[test]
fn which_of_the_files_of_one_name_a_copy_is() {
    let data = table("hf_namesakes");
    for case in rows(&data, "cases") {
        let files: Vec<&Value> = rows(case, "files").iter().collect();
        let copy = &case["copy"];
        let traits = CopyTraits {
            folder: text(&copy["folder"]).to_string(),
            size: copy["size"].as_i64().unwrap(),
            sha256: text(&copy["sha256"]).to_string(),
        };
        let origin = Namesakes::origin(&files, &traits);
        let paths: Vec<&str> = origin.files.iter().map(|file| text(&file["path"])).collect();
        assert_eq!((json!(paths), json!(origin.sure)), (case["is"].clone(), case["sure"].clone()), "{}", case["why"]);
    }
}

/// The folders that table says its files have for their own are the controller's words (`Namesakes::mark`): a case with a folder no listing says
/// would hold neither the page nor the controller to anything (#772).
#[test]
fn the_files_of_one_name_have_the_folders_their_table_says() {
    let (data, quants) = (table("hf_namesakes"), HubMemory::new().unwrap());
    for case in rows(&data, "cases") {
        let listed = |file: &Value| {
            let path = text(&file["path"]);
            let name = path.rsplit('/').next().unwrap();
            json!({"path": path, "name": name, "quant": quants.quant_of(name)})
        };
        let mut files: Vec<Value> = rows(case, "files").iter().map(listed).collect();
        Namesakes::mark(files.iter_mut());
        let said: Vec<Option<&Value>> = files.iter().map(|file| file.get(Namesakes::FIELD)).collect();
        let written: Vec<Option<&Value>> = rows(case, "files").iter().map(|file| file.get("variant")).collect();
        assert_eq!(said, written, "{}", case["why"]);
    }
}

/// What makes a folder one NLLB checkpoint, over real folders read by the controller's reader (`DiskFolder`, #437) by the translator's
/// table: the cases the rule itself runs in memory (the rules crate's contract test) and the cell's server runs too
/// (scripts/test_nllb_library.py).
#[test]
fn an_nllb_folder_is_read_by_the_cases_of_its_rule() {
    use admin::models::model_tables::DiskFolder;
    use rules::model_table::ModelTable;
    let registry = registry();
    let name = registry.get("translate").row().model_table.unwrap();
    let nllb = ModelTable::read(std::str::from_utf8(registry.assets().file(name).unwrap()).unwrap()).unwrap();
    let place = &nllb.pick("").unwrap().place;
    let data = table("nllb_folders");
    let scratch = std::env::temp_dir().join(format!("caravan-nllb-folders-{}", std::process::id()));
    for (at, case) in rows(&data, "folders").iter().enumerate() {
        let folder = scratch.join(at.to_string());
        fs::create_dir_all(&folder).unwrap();
        for (name, held) in case["files"].as_object().unwrap() {
            fs::write(folder.join(name), text(held)).unwrap();
        }
        let said = nllb.whole.check(place, &DiskFolder::at(&folder));
        let want = match &case["loads"] {
            Value::Null => Err(text(&case["why"]).to_string()),
            loads => Ok(loads.as_array().unwrap().iter().map(|name| text(name).to_string()).collect()),
        };
        assert_eq!(said, want, "{}", case["say"]);
    }
    fs::remove_dir_all(&scratch).unwrap();
}

/// What an engine package may say (docs/engine-packages.md): every case of the format's table, read by the program. The guard
/// (scripts/check_engine_packages.py) reads the same cases, refusing those of the `schema` layer and passing those of the `program` one,
/// so the two readers of one format cannot part.
#[test]
fn what_an_engine_package_may_say() {
    let data = table("engine_package");
    for case in rows(&data, "cases") {
        let (say, id) = (text(&case["say"]), text(&case["id"]));
        let read = PackageShelf::of(&[(id, text(&case["toml"]))]);
        match &case["refused"] {
            Value::Null => {
                let mut shelf = read.unwrap_or_else(|refusal| panic!("{say}: {refusal}"));
                assert_eq!(shelf.take(id).unwrap().id, id, "{say}");
            }
            refused => {
                let refusal = read.err().unwrap_or_else(|| panic!("{say}: read, and the case refuses it"));
                assert_eq!(json!({"at": refusal.at, "why": refusal.why.word()}), *refused, "{say}: {refusal}");
                assert!(
                    refusal.to_string().starts_with(&format!("engines/{id}/engine.toml: ")),
                    "{say}: the refusal names its file: {refusal}"
                );
            }
        }
    }
}

/// The full cases say, between them, every field of the format off its default: a reader that drops a field leaves it at the default
/// row's, and this sees it. Two, for a start line excludes a launcher's (`[start]`, `[launcher]`, #397): no one package says both. Each
/// case's `row` is the row it reads into, every field, nested ones too: a field read as something else than the package said (a
/// launcher's memory, a carrier's `main`, a group of a start line) differs from the default as well, and only the row itself shows it.
#[test]
fn the_full_packages_move_every_field_of_the_row_between_them() {
    let mut data = table("engine_package");
    let full: Vec<usize> =
        rows(&data, "cases").iter().enumerate().filter(|(_, case)| case["full"] == json!(true)).map(|(at, _)| at).collect();
    assert!(full.len() >= 2, "a full case of a start line and one of a launcher's: {full:?}");
    let read = |toml: &str| PackageShelf::of(&[("sample", toml)]).unwrap().take("sample").unwrap().every_field();
    let said: Vec<Value> = full.iter().map(|at| read(text(&data["cases"][*at]["toml"]))).collect();
    let base = RunnerRow::BASE.every_field();
    for (field, value) in base.as_object().unwrap() {
        assert!(said.iter().any(|row| row[field] != *value), "{field}: every full package leaves it at the default row's");
    }
    for (field, value) in base["talk"].as_object().unwrap() {
        assert!(said.iter().any(|row| row["talk"][field] != *value), "talk.{field}: every full package leaves it at the default");
    }
    // A start line's own fields, and a group's, each said off what the least start line says by leaving it out.
    let least = read(
        "format = 1\n\n[engine]\nid = \"sample\"\n\n[start]\ncommand = \"serve --port {port}\"\n\n[[start.args]]\nwords = [\"--x\"]\n",
    );
    let starts: Vec<&Value> = said.iter().map(|row| &row["start"]).filter(|start| !start.is_null()).collect();
    for (field, value) in least["start"].as_object().unwrap() {
        assert!(starts.iter().any(|start| start[field] != *value), "start.{field}: every full start line leaves it out");
    }
    let groups: Vec<&Value> = starts.iter().flat_map(|start| start["args"].as_array().into_iter().flatten()).collect();
    for (field, value) in least["start"]["args"][0].as_object().unwrap() {
        assert!(groups.iter().any(|group| group[field] != *value), "start.args.{field}: no group of a full start line says it");
    }
    // The line of a build still on its fields (`[start.fields_line]`, #651 step 3), beside a line of values: its head, and each field of
    // its groups, said by a full start line.
    let on_fields: Vec<&Value> = starts.iter().map(|start| &start["fields_line"]).filter(|line| !line.is_null()).collect();
    assert!(on_fields.iter().any(|line| line["command"].is_string()), "start.fields_line: every full start line leaves it out");
    let groups: Vec<&Value> = on_fields.iter().flat_map(|line| line["args"].as_array().into_iter().flatten()).collect();
    for (field, value) in least["start"]["args"][0].as_object().unwrap() {
        let said = groups.iter().any(|group| group[field] != *value);
        assert!(said, "start.fields_line.args.{field}: no group of a full line of a build on its fields says it");
    }
    if writing() {
        data = TableFile::named("engine_package").rewrite(|data| {
            for (at, row) in full.iter().zip(&said) {
                data["cases"][*at]["row"] = row.clone();
            }
        });
    }
    for (at, row) in full.iter().zip(&said) {
        assert_eq!(*row, data["cases"][*at]["row"], "the full case «{}» reads into its row", text(&data["cases"][*at]["say"]));
    }
}

/// The rules of a model's folder the format takes (`start.folder_rule`, and `launcher.folder_rule` before it, #397) are the ones the
/// program reads a package's word into (`FolderRule`), in the format's order: a word the guard took would otherwise be refused by the
/// program's reader, or one it reads go unchecked.
#[test]
fn the_format_takes_the_rules_of_a_model_s_folder_the_program_reads() {
    let data = table("engine_package");
    let words: Vec<&str> = FolderRule::ALL.iter().map(|rule| rule.word()).collect();
    for section in ["start", "launcher"] {
        let part = data["fields"].as_array().unwrap().iter().find(|field| field["name"] == section).unwrap();
        let rule = part["fields"].as_array().unwrap().iter().find(|field| field["name"] == "folder_rule").unwrap();
        assert_eq!(rule["choices"], json!(words), "{section}.folder_rule");
    }
}

/// The ways of talking the format takes (`talk.modes`) are the voice window's own: a copy of `TalkMode::ALL` held to it, so the guard
/// refuses what the program would.
#[test]
fn the_format_takes_the_ways_of_talking_the_voice_window_has() {
    let data = table("engine_package");
    let talk = data["fields"].as_array().unwrap().iter().find(|field| field["name"] == "talk").unwrap();
    let modes = talk["fields"].as_array().unwrap().iter().find(|field| field["name"] == "modes").unwrap();
    let ids: Vec<Value> = TalkMode::all_json().as_array().unwrap().iter().map(|mode| mode["id"].clone()).collect();
    assert_eq!(modes["choices"], json!(ids));
}

/// The ways a model is given that the format takes (`models.give`, #228) are the ones the program reads a package's word into
/// (`ModelGive`), in the format's order: a word the guard took would otherwise be refused by the program's reader, or one it reads go
/// unchecked.
#[test]
fn the_format_takes_the_ways_a_model_is_given_the_program_reads() {
    let data = table("engine_package");
    let models = data["fields"].as_array().unwrap().iter().find(|field| field["name"] == "models").unwrap();
    let give = models["fields"].as_array().unwrap().iter().find(|field| field["name"] == "give").unwrap();
    let words: Vec<&str> = ModelGive::ALL.iter().map(|way| way.word()).collect();
    assert_eq!(give["choices"], json!(words));
}

/// The threads a llama.cpp start computes with, as the page draws them too (issue #127): the operator's, else the place's — read off the
/// command the builder makes, each flag once.
#[test]
fn the_threads_a_start_computes_with() {
    let data = table("place_threads");
    for case in rows(&data, "cases") {
        let words = LlamaArgs::build(&config(&case["config"]), &ArgPaths { model: "/m.gguf", ..ArgPaths::default() }, &NoHeaders);
        let after = |flag: &str| {
            let at: Vec<usize> = words.iter().enumerate().filter(|(_, word)| *word == flag).map(|(at, _)| at).collect();
            assert!(at.len() <= 1, "{flag} said {} times: {words:?}", at.len());
            at.first().and_then(|at| words.get(at + 1)).cloned()
        };
        assert_eq!(
            json!({"threads": after("--threads"), "batch": after("--threads-batch")}),
            json!({"threads": case["threads"], "batch": case["batch"]}),
            "{}",
            text(&case["say"])
        );
    }
}

/// One assembly, as the page tells it too (issue #110): the engine ID it is kept on (#724), the engine, the model and the settings,
/// neither the name nor the place — of a build's values too, where the case gives some, and the value of the alias that holds a role of
/// the place is where it lies (the reader's Important 1 on !1149).
#[test]
fn what_makes_two_configs_one_assembly() {
    let data = table("assembly");
    let registry = registry();
    for case in rows(&data, "cases") {
        let holders =
            case.get("holders").and_then(Value::as_object).into_iter().flatten().map(|(role, alias)| {
                (AliasRole::from_id(role).unwrap_or_else(|| panic!("no role {role}")), text(alias).to_string())
            });
        let fields = AssemblyFields::read(&registry).unwrap().placing(holders);
        let side = |build: &str, values: &str, engine: &str| {
            let assembly = fields.assembly(&AssemblyFields::with_values(&config(&case[build]), case.get(values)));
            assembly.on(case.get(engine).map(text))
        };
        let same = side("a", "aValues", "aEngineId").same_as(&side("b", "bValues", "bEngineId"));
        assert_eq!(json!(same), case["same"], "{}", text(&case["say"]));
    }
}

/// The roles of the place are the roles an engine keeps in fields of the place group, of every engine the registry has: the table names
/// none an engine keeps elsewhere and misses none one keeps there (the reader's Important 1 on !1149).
#[test]
fn the_roles_of_the_place_are_those_kept_in_its_fields() {
    let data = table("assembly");
    let place: Vec<&str> = rows(&data["fields"], "place").iter().map(text).collect();
    let named: BTreeSet<String> = rows(&data, "placeRoles").iter().map(|role| text(role).to_string()).collect();
    let registry = registry();
    let (mut there, mut elsewhere) = (BTreeSet::new(), BTreeSet::new());
    for runner in registry.all() {
        for (role, fields) in BuildRoles::fields_by_role(runner.row()) {
            let fields = fields.as_array().unwrap_or_else(|| panic!("{role}: no fields"));
            if fields.iter().all(|field| place.contains(&text(field))) {
                there.insert(role);
            } else {
                elsewhere.insert(role);
            }
        }
    }
    assert_eq!(
        there.intersection(&elsewhere).count(),
        0,
        "a role one engine keeps in the place and another elsewhere: {there:?} {elsewhere:?}"
    );
    assert_eq!(named, there, "placeRoles of contract/assembly.json are the roles kept in fields of the place group");
}

#[test]
fn where_a_port_states_its_window() {
    let data = table("controller");
    let mut kinds = std::collections::BTreeSet::new();
    for (reaches, said) in data["windowPaths"].as_object().unwrap() {
        let reaches = if reaches == "other" { "" } else { reaches.as_str() };
        let paths: Vec<Value> =
            Windows::paths(reaches, &["m".to_string()]).into_iter().map(|(kind, path)| json!([kind, path])).collect();
        assert_eq!(json!(paths), *said, "{reaches}");
        kinds.extend(Windows::paths(reaches, &["m".to_string()]).into_iter().map(|(kind, _)| kind));
    }
    assert_eq!(json!(kinds), data["windowKinds"]);
}

#[test]
fn the_queue_s_settings_as_the_board_edits_them() {
    let data = table("controller");
    let queue = |raw: &Value| {
        let policy = Policy::read(Some(raw)).queue;
        json!({"queueYieldSec": policy.yield_sec, "queueLimitSec": policy.limit_sec, "clientTimeoutSec": policy.client_timeout_sec})
    };
    for row in rows(&data, "modelQueueFields") {
        let (key, fallback, least, most) = (text(&row[0]), &row[1], &row[2], &row[3]);
        assert_eq!(queue(&json!({}))[key], *fallback, "{key}: said nothing");
        assert_eq!(queue(&json!({key: least.as_i64().unwrap() - 1}))[key], *least, "{key}: below its least");
        assert_eq!(queue(&json!({key: most.as_i64().unwrap() + 1}))[key], *most, "{key}: above its most");
    }
    for row in rows(&data, "modelQueueCaps") {
        assert_eq!(
            queue(&json!({"queueYieldSec": row["queueYieldSec"], "queueLimitSec": row["queueLimitSec"]})),
            row["said"],
            "{row}"
        );
    }
    for row in rows(&data, "sharedQueueFields") {
        let (policy_key, key, fallback, most) = (text(&row[0]), text(&row[1]), &row[2], &row[3]);
        assert_eq!(SharedQueuePolicy::values(None)[key], *fallback, "{key}");
        assert_eq!(SharedQueuePolicy::values(Some(&json!({policy_key: 1_000_000})))[key], *most, "{key}");
    }
}

#[test]
fn the_name_of_a_model_s_queue() {
    let data = table("controller");
    for row in rows(&data, "routeGroups") {
        let mut output = row["upstream"].clone();
        output.as_object_mut().unwrap().insert("id".to_string(), json!("out"));
        assert_eq!(json!(MachineOutput::read(&output).unwrap().group()), row["group"], "{row}");
    }
}

#[test]
fn the_four_catalog_packages_supply_their_start_lines() {
    let registry = registry();
    for id in ["transcribe", "seamless", "voice-clone", "gr00t"] {
        let runner = registry.get(id);
        assert!(runner.row().start.is_some(), "{id}: the package supplies its start line");
        assert_eq!(runner.as_json()["start"]["builtInForm"], true, "{id}: the form keeps its existing inputs");
    }
    let voice = registry.get("voice-clone");
    let mut settings = config(&json!({"TTS_ENGINE": " CosyVoice "}));
    let defaults = RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() };
    assert_eq!(voice.prepare(&mut settings, &defaults).unwrap(), "bash $HOME/run_tts.sh \"$PORT\" cosyvoice");
    assert_eq!(settings.as_map()["TTS_ENGINE"], "cosyvoice", "the saved config records the engine that runs");
    assert_eq!(voice.model_ref(&BuildFields::new()), "xtts", "the first choice is the default");
    let bad = config(&json!({"TTS_ENGINE": "bark"}));
    assert!(voice.preflight_start(&bad, "").is_err(), "an engine outside the package's choices is refused");

    let transcribe = registry.get("transcribe");
    let settings = config(&json!({"MODEL_FILE": "/models/asr set/gigaam.gguf"}));
    assert_eq!(transcribe.command(&settings).unwrap(), "bash $HOME/run_transcribe.sh \"$PORT\" '/models/asr set/gigaam.gguf'");
    assert_eq!(transcribe.artifact_label(&settings, &[]), "gigaam");
    let settings = config(&json!({"MODEL_FILE": "$HOME/asr set/gigaam.gguf"}));
    assert_eq!(transcribe.command(&settings).unwrap(), "bash $HOME/run_transcribe.sh \"$PORT\" \"$HOME\"/'asr set/gigaam.gguf'");
    let seamless = registry.get("seamless");
    let settings = config(&json!({"MODEL_FILE": "/models/seamless", "SEAMLESS_TGT_LANG": "ENG"}));
    assert_eq!(
        seamless.command(&settings).unwrap(),
        "bash $HOME/run_seamless.sh \"$PORT\" /models/seamless ENG",
        "the server itself reads the target language in lowercase",
    );

    let robot = registry.get("gr00t");
    let checkpoint = "GR00T-N1.7-3B/nvidia/BF16";
    for settings in [json!({"MODEL_FILE": checkpoint}), json!({"MODEL_FILE": checkpoint, "GR00T_BACKBONE": " "})] {
        assert_eq!(
            robot.model_file_values(&config(&settings)),
            [("MODEL_FILE".into(), checkpoint.into()), ("GR00T_BACKBONE".into(), "Cosmos-Reason2-2B/nvidia/BF16".into()),],
            "the scout receives the backbone that the start line names",
        );
    }
    for steps in ["0", "65", "1.5"] {
        let settings = config(&json!({"MODEL_FILE": checkpoint, "GR00T_DENOISING_STEPS": steps}));
        let refusal = robot.command(&settings).unwrap_err();
        assert!(refusal.message.contains("action-steps (integer from 1 to 64)"), "steps {steps}: {refusal}");
    }
}

#[test]
fn the_line_a_cell_starts_with() {
    let mut data = table("runner_lines");
    let registry = registry();
    // The runner with its package's row, as the registry makes it: the trained window is its own question.
    let strata = StrataRunner::new(PackageShelf::built_in().unwrap().take("strata").unwrap()).unwrap();
    let line_of = |row: &Value| {
        let settings = config(&row["config"]);
        let line = match row.get("trained") {
            Some(trained) => strata.command_with(&settings, trained.as_i64()),
            None => registry.get(text(&row["runner"])).command(&settings),
        };
        json!(line.unwrap_or_else(|error| panic!("{row}: {}", error.message)))
    };
    if writing() {
        data = TableFile::named("runner_lines").rewrite(|data| {
            for row in data["lines"].as_array_mut().unwrap() {
                row["line"] = line_of(row);
            }
        });
    }
    for row in rows(&data, "lines") {
        assert_eq!(line_of(row), row["line"], "{row}");
    }
    for row in rows(&data, "refusals") {
        let refused = registry.get(text(&row["runner"])).command(&config(&row["config"])).unwrap_err();
        assert!(refused.message.contains(text(&row["refusal"])), "{row}: {}", refused.message);
    }
}

#[test]
fn the_card_a_start_lands_on_and_what_it_holds() {
    let mut data = table("runner_cards");
    let (registry, gpus) = (registry(), rows(&data, "gpus").clone());
    let strata = registry.get("strata");
    let vram = |row: &Value| {
        json!(strata.vram_reservation(&admin::domain::aliases::BuildRoles::before(strata.row(), &config(&row["config"])), &gpus))
    };
    let pinned = |row: &Value| json!(strata.pinned_card(&config(&row["config"]), &gpus));
    if writing() {
        data = TableFile::named("runner_cards").rewrite(|data| {
            for row in data["vram"].as_array_mut().unwrap() {
                row["said"] = vram(row);
            }
            for row in data["pinned"].as_array_mut().unwrap() {
                row["said"] = pinned(row);
            }
        });
    }
    for row in rows(&data, "vram") {
        assert_eq!(vram(row), row["said"], "{row}");
    }
    for row in rows(&data, "pinned") {
        assert_eq!(pinned(row), row["said"], "{row}");
    }
}

/// The runners that take what is free on their cards (#410): what a start of each reserves on its card, the cards it lands on, where an
/// on-demand group moves it, the card it pins and whether its settings place it, and what the page is told of its plan. Written when
/// their classes still said it, and held since: their packages' rule (`rule = "free"`, `devices.cards_by`) says the same, field for field.
#[test]
fn a_start_that_takes_what_is_free_reserves_and_lands_as_before() {
    let mut data = table("runner_cards");
    let (registry, gpus) = (registry(), rows(&data, "gpus").clone());
    let answer = |id: &str, settings: &Value| {
        let runner = registry.get(id);
        let fields = config(settings);
        let settings = admin::domain::aliases::BuildRoles::before(runner.row(), &fields);
        json!({
            "vram": runner.vram_reservation(&settings, &gpus),
            "cards": said_cards(runner.cards(&settings)),
            "onCard": runner.on_card(&fields, 1),
            "pinned": runner.pinned_card(&settings, &gpus),
            "placement": runner.check_placement(&settings).err().map(|refused| refused.message),
        })
    };
    let plan = |id: &str| {
        let row = registry.get(id).as_json();
        json!({"vramPlan": row["vramPlan"], "keepsRam": row["keepsRam"], "ramPlan": row.get("ramPlan")})
    };
    if writing() {
        data = TableFile::named("runner_cards").rewrite(|data| {
            for row in data["free"]["starts"].as_array_mut().unwrap() {
                row["said"] = answer(text(&row["runner"]), &row["config"]);
            }
            let ids: Vec<String> = data["free"]["plans"].as_object().unwrap().keys().cloned().collect();
            for id in ids {
                data["free"]["plans"][&id] = plan(&id);
            }
        });
    }
    for row in rows(&data["free"], "starts") {
        assert_eq!(answer(text(&row["runner"]), &row["config"]), row["said"], "{row}");
    }
    let plans = data["free"]["plans"].as_object().unwrap();
    assert_eq!(plans.len(), 3, "the three packages that take what is free");
    for (id, said) in plans {
        assert_eq!(plan(id), *said, "{id}");
    }
}

/// The runner that takes a share of each card it lands on (#411): what a start of vLLM reserves on its card and keeps in the machine's
/// memory, the cards it lands on, where an on-demand group moves it and whether its settings place it. Written when its class still
/// said it, and held since: its package's rule (`rule = "share"`, `ram = "offload"`, `devices.cards_by`) says the same, MiB for MiB.
#[test]
fn a_start_that_takes_a_share_of_its_cards_reserves_and_lands_as_before() {
    let mut data = table("runner_cards");
    let (registry, gpus) = (registry(), rows(&data["share"], "gpus").clone());
    let vllm = registry.get("vllm");
    let answer = |settings: &Value| {
        let settings = admin::domain::aliases::BuildRoles::before(vllm.row(), &config(settings));
        json!({
            "vram": vllm.vram_reservation(&settings, &gpus),
            "ram": vllm.ram_reservation(&settings, &BTreeMap::new(), Some(&gpus), &Value::Null),
            "cards": said_cards(vllm.cards(&settings)),
            "onCard": vllm.on_card(&settings, 1),
            "placement": vllm.check_placement(&settings).err().map(|refused| refused.message),
        })
    };
    if writing() {
        data = TableFile::named("runner_cards").rewrite(|data| {
            for row in data["share"]["starts"].as_array_mut().unwrap() {
                row["said"] = answer(&row["config"]);
            }
        });
    }
    for row in rows(&data["share"], "starts") {
        assert_eq!(answer(&row["config"]), row["said"], "{row}");
    }
    assert!(vllm.keeps_ram(), "its weights may stay in the machine's memory");
}

#[test]
fn what_a_model_s_header_tells_the_page() {
    let data = table("gguf_meta");
    let folder = std::env::temp_dir().join(format!("caravan-contract-gguf-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    for (name, row) in data.as_object().unwrap() {
        let hex = text(&row["hex"]).as_bytes();
        let bytes: Vec<u8> =
            hex.chunks(2).map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect();
        let path = folder.join(text(&row["file"]));
        fs::write(&path, bytes).unwrap();
        let meta = ModelHeader::runtime_meta(&GgufHeader::read(&path));
        if writing() {
            TableFile::named("gguf_meta").rewrite(|table| table[name]["meta"] = meta);
        } else {
            assert_eq!(meta, row["meta"], "{name}");
        }
    }
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn which_kind_of_draft_a_file_is() {
    let data = table("draft_file");
    for row in rows(&data, "cases") {
        let path = text(&row["path"]);
        let file = DraftFile::new(path);
        assert_eq!(
            (json!(file.sidecar_type()), json!(file.launch_type())),
            (row["sidecar"].clone(), row["launch"].clone()),
            "{row}"
        );
        if !path.is_empty() {
            let want = if text(&row["sidecar"]).is_empty() { "model" } else { "draft" };
            assert_eq!(ModelListing::gguf_kind(path, ""), Some(want), "{row}");
        }
    }
    assert_eq!(ModelListing::gguf_kind("g/q4/mmproj-F16.gguf", ""), Some("mmproj"));
    // The kinds no row is made of, each named by what it is: the library hides them, the /hf page shows them as companions (#169).
    assert_eq!(ModelListing::gguf_kind("vocabs/ggml-vocab-llama.gguf", ""), Some("vocab"));
    assert_eq!(ModelListing::gguf_kind("g/q4/tokenizer-LFM2.5-Audio-Q8_0.gguf", ""), Some("tokenizer"));
    assert_eq!(ModelListing::gguf_kind("g/q4/vocoder-LFM2.5-Audio-Q8_0.gguf", ""), Some("vocoder"));
}

/// A builder's reader that reads no model's header: what a command says of its draft does not hang on one.
struct NoHeaders;

impl ModelHeaders for NoHeaders {
    fn model_header(&self, _config: &BuildFields, _model_path: &str) -> Value {
        json!({})
    }
}

#[test]
fn what_a_start_says_of_speculation_and_its_draft() {
    let data = table("draft_load");
    let paths = ArgPaths {
        model: "/m.gguf",
        mmproj: "/p.gguf",
        spec: "/d.gguf",
        local_paths: true,
        over_network: false,
        header_path: "",
        port: "",
    };
    for row in rows(&data, "cases") {
        let settings = config(&row["config"]);
        let words = LlamaArgs::build(&settings, &paths, &NoHeaders);
        let after = |flag: &str| words.iter().position(|word| word == flag).and_then(|at| words.get(at + 1)).cloned();
        let start = json!({
            "loads": after("--model-draft").is_some(),
            "spec": after("--spec-type"),
            "layers": after("--gpu-layers-draft"),
            "nMax": after("--spec-draft-n-max"),
            "nMin": after("--spec-draft-n-min"),
            "cpuMoe": words.iter().any(|word| word == "--spec-draft-cpu-moe"),
        });
        assert_eq!(start, row["start"], "{}", row["why"]);
    }
}

#[test]
fn our_file_against_the_one_on_hugging_face() {
    let data = table("model_freshness");
    for row in rows(&data, "cases") {
        let local = Some(&row["local"]).filter(|local| !local.is_null());
        assert_eq!(json!(ModelFreshness::compare_file(local, Some(&row["remote"])).0), row["state"], "{}", row["why"]);
    }
}

#[test]
fn a_cell_starts_with_its_metrics_unless_it_says_off() {
    let data = table("metrics_default");
    for row in rows(&data, "cases") {
        let settings = if row["said"].is_null() { BuildFields::new() } else { config(&json!({"ENABLE_METRICS": row["said"]})) };
        assert_eq!(json!(LlamaArgs::metrics_on(&settings)), row["on"], "{row}");
    }
}

#[test]
fn where_a_checkpoint_lies() {
    let data = table("checkpoint_layout");
    for row in rows(&data, "cases") {
        let folder = CheckpointLayout::repo_folder(text(&row["repo"]));
        let file = CheckpointLayout::file_path(text(&row["path"]), text(&row["name"]));
        assert_eq!(json!(format!("{folder}/{}/{file}", text(&row["label"]))), row["lies"], "{}", row["why"]);
    }
}

#[test]
fn the_address_of_a_cell_s_page() {
    let data = table("cell_page");
    let spec = PageSpec { field: "PAGE_URL" };
    for row in rows(&data, "cases") {
        let said = spec.checked(Some(&row["said"]));
        match row["kept"].as_str() {
            Some(kept) => assert_eq!(said.unwrap_or_else(|error| panic!("{row}: {}", error.message)), kept, "{row}"),
            None => assert_eq!(said.unwrap_err().status, 400, "{row}"),
        }
        // The name a request for the page comes by (fleet/cell_page.rs): an address the save keeps has one, one it refuses has none.
        let name = PageName::of_address(text(&row["said"])).map(|name| name.to_string());
        assert_eq!(json!(name), row["name"], "the page's name: {row}");
    }
    let refused = spec.checked(Some(&json!(" http://personaplex.example.org "))).unwrap_err();
    assert_eq!(
        refused.message,
        "PAGE_URL must be the https address of the cell's page, https://name[:port][/path] — not 'http://personaplex.example.org'"
    );
    assert_eq!(spec.checked(None).unwrap(), "", "no address is no refusal: the cell simply has no link");
}

#[test]
fn what_a_model_does() {
    let data = table("model_jobs");
    assert_eq!(json!(ModelJobs::JOBS), data["jobs"]);
    // The cases of `artifacts` are the model picker's, and the picker decides in the browser alone (scripts/test_model_jobs.py, over
    // the rows this program sends): the program never asks what a row of it does (#363).
    // What a runner does is its package's word (`engine.jobs`, #363): the cases name the runner, and the registry says its jobs.
    let registry = registry();
    for row in rows(&data, "cells") {
        let runner_jobs = registry.package_jobs(text(&row["runner"]));
        assert_eq!(json!(ModelJobs::for_cell(&runner_jobs, row["kinds"].as_array().unwrap())), row["jobs"], "{}", row["why"]);
    }
    for row in rows(&data, "records") {
        let runner = ModelJobs::cell_runner_id(Some(&row["config"]));
        assert_eq!(json!(runner), row["runner"], "{}", row["why"]);
        let jobs = ModelJobs::cell_jobs(&registry.package_jobs(&runner), Some(&row["meta"]), Some(&row["config"]));
        assert_eq!(json!(jobs), row["jobs"], "{}", row["why"]);
    }
}

#[test]
fn the_model_a_path_lies_in() {
    let data = table("library_model");
    for row in rows(&data, "cases") {
        assert_eq!(json!(ModelNotes::model_of(text(&row["path"]), "/models")), row["model"], "{row}");
    }
}

#[test]
fn the_window_a_cell_asks_for() {
    let data = table("asked_window");
    for row in rows(&data, "cases") {
        // A field may hold a number, or nothing: the program reads it as its words.
        let field = row["field"].as_str().map_or_else(|| Coerce::str_of(Some(&row["field"])).replace("None", ""), str::to_string);
        assert_eq!(json!(AskedWindow::of(&field, Coerce::int(&row["trained"]))), row["asked"], "{}", row["say"]);
    }
}

#[test]
fn a_quantized_v_cache_needs_flash_attention() {
    let data = table("kv_cache");
    for row in rows(&data, "cases") {
        let roles = LlamaRoleFields::words(config(&row["config"]).as_map());
        assert_eq!(json!(KvCache::refused_type(&roles)), row["refused"], "{}", row["say"]);
        // The table names the V field of the role refused (#650 step 2: the rule names the role), as llama.cpp's line keeps it.
        let field = KvCache::refused_role(&roles).and_then(|role| LlamaRoleFields::of(role).last().copied());
        assert_eq!(json!(field.unwrap_or_default()), row["field"], "{}", row["say"]);
    }
}

#[test]
fn a_model_of_its_own_code_starts_only_when_the_assembly_trusts_it() {
    let data = table("model_code");
    let asked: Vec<&str> = ModelCode::FILES.iter().map(|file| file.name).collect();
    for row in rows(&data, "files") {
        let files = row["files"].as_object().unwrap_or_else(|| panic!("{}: no files", text(&row["say"])));
        for name in files.keys() {
            assert!(asked.contains(&name.as_str()), "{}: {name} is no file the reading asks by", text(&row["say"]));
        }
        assert_eq!(json!(ModelCode::table(files)), row["customCode"], "{}", row["say"]);
    }
    let runners = registry();
    for row in rows(&data, "start") {
        let engine = runners.get(text(&row["runner"])).row();
        let trusted = admin::domain::aliases::BuildRoles::before(engine, &config(&row["config"]));
        let refused = OwnCode::refused(engine, &trusted, row["customCode"].as_bool());
        assert_eq!(json!(refused), row["refused"], "{}", row["say"]);
    }
}

#[test]
fn a_file_name_says_its_quant() {
    let memory = HubMemory::new().unwrap();
    let data = table("hf_quant");
    // The dictionary is the rule (issue #217): every label a case expects is one the vocabulary can say — a base, or a known
    // prefix joined to a base. A case outside the vocabulary would pin a label the rule is forbidden to invent.
    let words = |key: &str| {
        data[key]
            .as_array()
            .unwrap_or_else(|| panic!("hf_quant: {key} is a list"))
            .iter()
            .map(|w| w.as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let bases = words("quants");
    let mut labels: Vec<String> = bases.clone();
    for prefix in words("prefixes") {
        labels.extend(bases.iter().map(|base| format!("{prefix}-{base}")));
    }
    for row in rows(&data, "cases") {
        let quant = row["quant"].as_str().unwrap();
        assert!(
            quant.is_empty() || labels.contains(&quant.to_string()),
            "{}: `{quant}` is no label the vocabulary knows",
            row["name"]
        );
        assert_eq!(json!(memory.quant_of(row["name"].as_str().unwrap())), row["quant"], "{}", row["name"]);
    }
}

#[test]
fn a_request_count_is_a_whole_number_from_zero() {
    let data = table("cell_counts");
    for row in rows(&data, "cases") {
        assert_eq!(json!(TokenRates::count(row.get("said"))), row["count"], "{}", row["js"]);
    }
}

#[test]
fn every_route_is_in_the_document_and_nothing_else_is() {
    let document: Value = serde_json::from_str(include_str!("../src/routes/openapi.json")).unwrap();
    let mut described = std::collections::BTreeSet::new();
    for (path, operations) in document["paths"].as_object().unwrap() {
        for method in operations.as_object().unwrap().keys() {
            described.insert((method.clone(), path.clone()));
        }
    }
    let table: std::collections::BTreeSet<(String, String)> =
        AllRoutes::table().unwrap().exact().into_iter().map(|(method, path)| (method.to_string(), path.to_string())).collect();
    let undescribed: Vec<_> = table.difference(&described).collect();
    assert!(undescribed.is_empty(), "routes the document does not describe: {undescribed:?}");
    let unanswered: Vec<_> = described.difference(&table).filter(|(_, path)| !path.contains('{')).collect();
    assert!(unanswered.is_empty(), "in the document, and no route answers them: {unanswered:?}");
}

/// Who may call each operation, as `/openapi.json` tells a client, is what the guard does (`RouteAccess`): an open route says no
/// security, a machine's the fleet token, and a session's route names the viewer exactly when a viewer may call it (issue #226: a new
/// route's roles were written by hand, and nothing held them to the one rule).
#[test]
fn the_document_says_who_may_call_each_route_as_the_guard_does() {
    use admin::web::access::{Access, RouteAccess};
    let document: Value = serde_json::from_str(include_str!("../src/routes/openapi.json")).unwrap();
    for (path, operations) in document["paths"].as_object().unwrap() {
        for (method, operation) in operations.as_object().unwrap() {
            let method = method.to_uppercase();
            let schemes: Vec<&str> = operation["security"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|item| item.as_object().unwrap().keys())
                .map(String::as_str)
                .collect();
            let roles: Vec<&str> = operation
                .get("x-caravan-roles")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let at = format!("{method} {path}");
            match RouteAccess::kind(&method, path) {
                Access::Public => assert!(schemes.is_empty(), "{at}: open, and the document asks for {schemes:?}"),
                Access::Machine => assert_eq!(schemes, ["fleetToken"], "{at}"),
                Access::Metrics => assert_eq!(schemes, ["fleetToken", "fleetBearer", "session"], "{at}"),
                Access::Agent => {
                    assert_eq!(schemes, ["agentToken"], "{at}");
                    assert!(roles.is_empty(), "{at}: there are no browser roles");
                }
                Access::Judge => {
                    assert_eq!(schemes, ["judgeKey"], "{at}");
                    assert!(roles.is_empty(), "{at}: a judge is no account");
                }
                Access::Admin => {
                    assert_eq!(schemes, ["session"], "{at}");
                    assert_eq!(roles, ["admin"], "{at}");
                }
                Access::Session => {
                    assert_eq!(schemes, ["session"], "{at}");
                    let viewer = RouteAccess::viewer_may(&method, path);
                    assert_eq!(roles, if viewer { vec!["admin", "viewer"] } else { vec!["admin"] }, "{at}");
                }
            }
        }
    }
}

/// Issue #290: an agent's adapter takes its tools from the document, so each route an agent token reaches names its tool and the actions a
/// grant must hold for it, and a route of any other access names none — a tool the adapter offered would be refused at every call.
#[test]
fn every_agent_route_names_its_tool_and_the_rights_it_needs() {
    use admin::store::agent_access::AgentRequest;
    let document: Value = serde_json::from_str(include_str!("../src/routes/openapi.json")).unwrap();
    let known: Vec<Value> = AgentRequest::choices().iter().map(|choice| choice["id"].clone()).collect();
    let mut names = std::collections::BTreeSet::new();
    for (path, operations) in document["paths"].as_object().unwrap() {
        for (method, operation) in operations.as_object().unwrap() {
            let at = format!("{method} {path}");
            let agent = operation["security"].as_array().unwrap().iter().any(|scheme| scheme.get("agentToken").is_some());
            let tool = operation.get("x-caravan-agent-tool").and_then(Value::as_str);
            let preview = operation.get("x-caravan-agent-preview-for").and_then(Value::as_str);
            assert_eq!(agent, tool.is_some() || preview.is_some(), "{at}: agent routes name their tool or its preview");
            if let Some(name) = preview {
                let write_path = path.strip_suffix("/preview").unwrap();
                assert_eq!(document["paths"][write_path][method]["x-caravan-agent-tool"], name);
                assert_eq!(
                    document["paths"][write_path][method]["x-caravan-agent-actions"],
                    operation["x-caravan-agent-actions"]
                );
            }
            let Some(tool) = tool else { continue };
            assert!(names.insert(tool.to_string()), "{at}: the tool {tool} is named twice");
            for action in operation["x-caravan-agent-actions"].as_array().unwrap() {
                assert!(known.contains(action), "{at}: {action} is no action a grant can name");
            }
        }
    }
    assert!(names.len() >= 15, "the agent's tools are read, not skipped: {names:?}");
}

#[test]
fn a_makers_number_is_read_back_out_of_the_sentence_that_said_it() {
    let data = table("model_defaults");
    assert_eq!(json!(ModelDefaults::FLAGS), data["flags"], "the flags a row has the right to hold");
    let folders: Vec<&str> = rows(&data, "rows").iter().map(|row| text(&row["model"])).collect();
    assert_eq!(ModelDefaults::folders().collect::<Vec<_>>(), folders, "the program names the table's folders, in its order");
    for row in rows(&data, "rows") {
        let model = text(&row["model"]);
        let said = text(&row["said"]);
        let stated = row["flags"].as_object().unwrap();
        assert!(!stated.is_empty(), "{model}: a row that states nothing is not a row");
        let program: serde_json::Map<String, Value> =
            ModelDefaults::advice(model).into_iter().map(|words| (words[0].clone(), json!(words[1]))).collect();
        assert_eq!(Value::Object(program), row["flags"], "{model}: the program states other numbers than the table");
        for (flag, value) in stated {
            let word = text(value);
            assert!(word.parse::<f64>().is_ok(), "{model}: {flag} — {word} is not a number");
            assert!(said.contains(word), "{model}: {flag} — {word} is not in the sentence it came from");
        }
    }
}

#[test]
fn ready_aliases_table_parses_and_every_command_and_role_fits() {
    use admin::domain::aliases::{AliasCommandRule, Aliases, AliasesLang, ReadyAliasesTable};
    let raw = table("ready_aliases");
    assert_eq!(raw["groups"].as_array().unwrap().len(), 12);
    assert_eq!(raw["aliases"].as_array().unwrap().len(), 98);
    let parsed = ReadyAliasesTable::get().unwrap();
    assert_eq!(parsed.groups().len(), 12);
    assert_eq!(parsed.aliases().len(), 98);
    let registry = registry();
    let mut roles_seen = std::collections::BTreeSet::new();
    for row in parsed.aliases() {
        assert!(!row.name(AliasesLang::En).is_empty() && !row.name(AliasesLang::Ru).is_empty());
        assert!(!row.comment(AliasesLang::En).is_empty() && !row.comment(AliasesLang::Ru).is_empty());
        let mut cmds = std::collections::BTreeMap::new();
        for (eng, cmd_raw) in &row.engine_commands {
            let cmd = AliasCommandRule::for_alias(cmd_raw, &row.template, row.part.as_ref(), &registry, eng, Some(eng.as_str()))
                .unwrap_or_else(|e| panic!("{} on {}: {}", row.key, eng, e.message));
            cmds.insert(eng.clone(), cmd);
        }
        if let Some(role) = row.role {
            assert!(roles_seen.insert(role), "duplicate role {:?} in ready_aliases.json", role);
            Aliases::check_role_fit(role, &row.template, &cmds)
                .unwrap_or_else(|e| panic!("{} role {:?}: {}", row.key, role, e.message));
        }
    }
    assert_eq!(roles_seen.len(), rules::AliasRole::ALL.len());
}

/// The values a build's fields say by alias, and the fields the build form writes for them (#650 step 4): the controller's one translation
/// (`FieldsToValues`) on the ready aliases with their dictionary IDs, over the table's made-up builds of four engine IDs, and its verdicts on
/// values against templates. The fields written for a build's values are read back as the same values, or the form would save what the
/// translation reads as another build. With them, the flags each engine ID keeps for the caravan (`reservedFlags` of `GET /api/aliases`),
/// by which the line under the rows tells the service part. And where an advice in llama.cpp's flags goes on an engine ID (`advice`,
/// `AdvicePlaces`, #651). `scripts/test_js_build_values.py` holds the page's reading, writing, check, line and advice to the same table.
/// And the role words of builds on values (`roles`, `AliasRoles::words_of`, #651 step 5), which `scripts/test_js_alias_roles.py` holds
/// the page's twin (`AliasRoles.laidOf`) to.
#[test]
fn the_values_a_build_s_fields_say_and_the_fields_the_form_writes_for_them() {
    use admin::domain::aliases::{
        AdvicePlaces, AliasCommandRule, AliasRecord, AliasRoles, AliasTemplate, AliasesLang, BuildValue, BuildValues,
        FieldsToValues, ReadyAliasesTable,
    };
    let registry = registry();
    let ready = ReadyAliasesTable::get().unwrap();
    let data = table("build_values");
    let ids: Vec<(String, String)> =
        rows(&data, "engineIds").iter().map(|row| (text(&row["number"]).to_string(), text(&row["engine"]).to_string())).collect();
    let aliases: Vec<AliasRecord> = ready
        .aliases()
        .iter()
        .map(|row| AliasRecord {
            id: row.key.clone(),
            name: row.name(AliasesLang::En).to_string(),
            comment: row.comment(AliasesLang::En).to_string(),
            group: row.group.clone(),
            place: row.place,
            role: row.role,
            template: row.template.clone(),
            commands: ids
                .iter()
                .filter_map(|(number, engine)| {
                    let raw = row.engine_commands.get(engine)?;
                    let command = AliasCommandRule::for_alias(
                        raw,
                        &row.template,
                        row.part.as_ref(),
                        &registry,
                        number,
                        Some(engine.as_str()),
                    )
                    .unwrap_or_else(|error| panic!("{} on {number}: {}", row.key, error.message));
                    Some((number.clone(), command))
                })
                .collect(),
            part: row.part.clone(),
            notes: admin::domain::aliases::ValueNotes::none(),
            was: None,
        })
        .collect();
    let engine_of = |number: &str| ids.iter().find(|(id, _)| id == number).map(|(_, engine)| engine.clone()).unwrap();
    let alias_fields: serde_json::Map<String, Value> = ids
        .iter()
        .map(|(number, engine)| {
            (number.clone(), Value::Object(FieldsToValues::new(&aliases, number, registry.get(engine).row()).fields_by_alias()))
        })
        .collect();
    let reserved: serde_json::Map<String, Value> = ids
        .iter()
        .map(|(number, engine)| (number.clone(), json!(AliasCommandRule::reserved_flags(&registry, Some(engine.as_str())))))
        .collect();
    let builds: Vec<Value> = rows(&data, "builds")
        .iter()
        .map(|build| {
            let number = text(&build["engineId"]);
            let engine = engine_of(number);
            let translate = FieldsToValues::new(&aliases, number, registry.get(&engine).row());
            let said = translate.translate(&config(&build["fields"]));
            // The fields the form writes for those values: every field of each alias the value's word, a switch "1" or "0".
            let mut written = BuildFields::new();
            for alias in said.values.aliases() {
                let word = match said.values.get(alias) {
                    Some(BuildValue::Word(word)) => word.clone(),
                    Some(BuildValue::Switch(on)) => (if *on { "1" } else { "0" }).to_string(),
                    Some(BuildValue::Placed(_)) => panic!("legacy fields cannot select a place"),
                    None => continue,
                };
                for field in alias_fields[number][alias].as_array().unwrap() {
                    written.put_named(text(field), json!(word));
                }
            }
            let again = translate.translate(&written);
            assert!(again.accepted(), "{}: the written fields are refused: {:?}", build["say"], again.refused);
            assert_eq!(again.values, said.values, "{}: the written fields say other values", build["say"]);
            json!({"say": build["say"], "engineId": number, "fields": build["fields"], "values": said.values.json(),
                   "refused": said.refused, "written": written})
        })
        .collect();
    let checks: Vec<Value> = rows(&data, "checks")
        .iter()
        .map(|row| {
            let template =
                AliasTemplate::read(Some(&row["template"])).unwrap_or_else(|error| panic!("{}: {}", row, error.message));
            let choices: Option<Vec<String>> =
                row["choices"].as_array().map(|list| list.iter().map(|word| text(word).to_string()).collect());
            let mut out = row.clone();
            out["ok"] = json!(template.check_value(&row["value"], choices.as_deref()).is_ok());
            out
        })
        .collect();
    // The one rule of advice (#651): each case's flags placed on the aliases of its engine ID, with a copy of alias `twice` under
    // another ID and name where the case asks for two aliases of one flag. `ModelAdvicePlaces` of the page answers the same cases.
    let advice: Vec<Value> = rows(&data, "advice")
        .iter()
        .map(|case| {
            let mut those = aliases.clone();
            if let Some(twice) = case["twice"].as_str() {
                let mut again = those.iter().find(|alias| alias.id == twice).unwrap().clone();
                again.id = format!("{twice}-again");
                again.name = format!("{} again", again.name);
                those.push(again);
            }
            let words: Vec<Vec<String>> = serde_json::from_value(case["advice"].clone()).unwrap();
            let places = AdvicePlaces::new(&those, text(&case["engineId"]), &words).json();
            let mut out = case.clone();
            out["placed"] = places["placed"].clone();
            out["unplaced"] = places["unplaced"].clone();
            out
        })
        .collect();
    // The role words of a build on values: each role whose holder has a command on the case's engine ID, in the holder's value. A case
    // may hand a role to another alias first (`hand`): the words follow the new holder.
    let roles: Vec<Value> = rows(&data, "roles")
        .iter()
        .map(|case| {
            let mut those = aliases.clone();
            if let Some(hand) = case.get("hand") {
                let role = rules::AliasRole::from_id(text(&hand["role"])).unwrap();
                for alias in &mut those {
                    if alias.role == Some(role) {
                        alias.role = None;
                    }
                    if alias.id == text(&hand["to"]) {
                        alias.role = Some(role);
                    }
                }
            }
            let values = BuildValues::read(Some(&case["values"])).unwrap();
            let mut out = case.clone();
            out["laid"] = AliasRoles::held_by(those).words_of(&values, text(&case["engineId"])).json();
            out
        })
        .collect();
    let groups: Vec<Value> =
        ready.groups().iter().map(|group| json!({"id": group.id, "label": group.name(AliasesLang::En)})).collect();
    let said = json!({
        "groups": groups,
        "aliases": aliases.iter().map(AliasRecord::json).collect::<Vec<_>>(),
        "aliasFields": alias_fields,
        "reservedFlags": reserved,
        "builds": builds,
        "checks": checks,
        "advice": advice,
        "roles": roles,
    });
    let parts = ["groups", "aliases", "aliasFields", "reservedFlags", "builds", "checks", "advice", "roles"];
    if writing() {
        TableFile::named("build_values").rewrite(|data| {
            for part in parts {
                data[part] = said[part].clone();
            }
        });
        return;
    }
    for part in parts {
        assert_eq!(
            data[part], said[part],
            "{part}: the controller says otherwise; `CARAVAN_CONTRACT_WRITE=1` writes its words in"
        );
    }
}

#[test]
fn the_likely_cause_an_incident_names() {
    use admin::monitoring::incidents::IncidentCause;
    let data = table("incident_cause");
    for row in rows(&data, "cases") {
        assert_eq!(IncidentCause::of(&row["item"], text(&row["kind"])), text(&row["cause"]), "{}", row["say"]);
    }
}

/// One part of the need against its figure in the table: a figure where the table says nothing, nothing where it says a figure,
/// and a number that is not the number — each named with the part, so a red run says which part of which cell went wrong.
fn a_part(got: Option<f64>, want: &Value, name: &str) -> String {
    let said = |mib: f64| {
        let figure = want.as_f64().unwrap_or(f64::NAN);
        if (mib - figure).abs() <= (figure.abs() * 1e-9).max(1e-9) {
            String::new()
        } else {
            format!("{name} {mib}, the table {figure}")
        }
    };
    match (got, want) {
        (Some(mib), Value::Number(_)) => said(mib),
        (None, Value::Null) => String::new(),
        (Some(mib), Value::Null) => format!("{name} {mib}, the table says nothing"),
        (None, _) => format!("{name} says nothing, the table {want}"),
        (_, want) => format!("{name}: the table says {want}, which is neither a figure nor nothing"),
    }
}

/// The draft such a start loads, as the memory need weighs it: nothing where it loads none, and a draft of no known weight where
/// the table's library has no row for its file. The words are the builder's own — `--gpu-layers-draft` of an empty field, and
/// `--spec-draft-cpu-moe` — so the table weighs what the start would load, not what a test makes of the fields.
fn the_draft(row: &Value, settings: &BuildFields) -> Option<DraftPart> {
    let roles = LlamaRoleFields::words(settings.as_map());
    if !Speculation::of(&roles, settings).loads_a_draft() {
        return None;
    }
    let said = row["draftRow"].as_object();
    let meta = said.and_then(|row| row.get("ggufMeta")).cloned().unwrap_or(Value::Null);
    let layers_on_cards = roles.word(AliasRole::DraftLayers).unwrap_or_default().to_string();
    Some(DraftPart {
        size_mib: said.and_then(|row| Coerce::float(row.get("sizeGb")?)).filter(|gib| *gib > 0.0).map(|gib| gib * 1024.0),
        layers: Coerce::float_or_zero(meta.get("blockCount")),
        expert_bytes: Coerce::float_or_zero(rules::PartSizes::read(&meta, AliasRole::ExpertLayersInRam)),
        expert_count: Coerce::float_or_zero(meta.get("expertCount")),
        gpu_layers: if layers_on_cards.is_empty() { Speculation::EVERY_LAYER.to_string() } else { layers_on_cards },
        cpu_moe: Speculation::draft_cpu_moe(&roles),
    })
}

/// What a llama.cpp start will hold of its machine's memory (issue #189): the cache of the window it asks for, the buffers of its
/// batches, its draft — the figures the controller sends in the start and the scout sizes the scope by, held to the browser's copy
/// (static/js/cell-plan.js LlamaMemory, scripts/test_js_llama_memory.py) by contract/llama_memory.json.
#[test]
fn what_a_start_will_hold_of_its_machines_memory() {
    let mut wrong: Vec<String> = Vec::new();
    for row in rows(&table("llama_memory"), "cases") {
        let settings = config(&row["config"]);
        let roles = LlamaRoleFields::words(settings.as_map());
        let parts = [
            a_part(LlamaMemory::kv_cache_mib(&row["meta"], &roles), &row["kvCacheMiB"], "cache"),
            a_part(LlamaMemory::buffers_mib(&row["meta"], &roles), &row["buffersMiB"], "buffers"),
            a_part(LlamaMemory::draft_mib(&the_draft(row, &settings)), &row["draftMiB"], "draft"),
        ];
        wrong.extend(parts.into_iter().filter(|said| !said.is_empty()).map(|said| format!("{}: {said}", text(&row["say"]))));
    }
    assert!(wrong.is_empty(), "{} rows of contract/llama_memory.json answered differently:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn expert_weights_the_engine_keeps_in_ram() {
    let mut data = table("llama_memory");
    if writing() {
        let mut moe = json!({"blockCount": 40, "expertCount": 128});
        rules::PartSizes::set(&mut moe, AliasRole::ExpertLayersInRam, Some(30_u64 << 30));
        let dense = json!({"blockCount": 40, "expertCount": 0});
        let cases = [
            ("all experts", &moe, json!({"CPU_MOE": "1", "FIT": "0"}), 0, 30720),
            ("eight blocks of forty, with 128 experts per block", &moe, json!({"N_CPU_MOE": "8", "FIT": "0"}), 0, 6144),
            ("CPU blocks and overridden blocks overlap", &moe, json!({"N_CPU_MOE": "8", "FIT": "0"}), 10, 7680),
            ("no overrides and all blocks on the GPU", &moe, json!({"N_CPU_MOE": "0", "CPU_MOE": "0"}), 0, 0),
            ("a dense model has no experts to move", &dense, json!({"CPU_MOE": "1", "FIT": "0"}), 0, 0),
        ];
        let expert_cases = json!(
            cases
                .into_iter()
                .map(|(say, meta, fields, host, expected)| {
                    let mib = LlamaMemory::expert_mib(meta, &LlamaRoleFields::words(config(&fields).as_map()), f64::from(host));
                    assert_eq!(mib, Some(f64::from(expected)), "{say}");
                    json!({"say": say, "meta": meta, "config": fields, "hostLayers": host, "expertMiB": expected})
                })
                .collect::<Vec<_>>()
        );
        data = TableFile::named("llama_memory").rewrite(|data| data["expertCases"] = expert_cases);
    }
    for row in rows(&data, "expertCases") {
        let roles = LlamaRoleFields::words(config(&row["config"]).as_map());
        let got = LlamaMemory::expert_mib(&row["meta"], &roles, row["hostLayers"].as_f64().unwrap());
        assert_eq!(got, row["expertMiB"].as_f64(), "{}", row["say"]);
    }
}

/// The engines that claim the architecture of a model of the library, the shape of its header with it (#484, #546): the page puts their
/// tabs first (`ModelArtifact.declaredBy`), and by them the program keeps a file with no window of its own a model
/// (`ModelListing::refuses_alone`) and knows the folders of a checkpoint. A speech header names no architecture to claim.
#[test]
fn the_engines_that_claim_the_architecture_of_a_model() {
    let data = table("model_artifact_kinds");
    let registry = registry();
    for case in rows(&data, "cases") {
        let header = &case["row"]["ggufMeta"];
        let gguf = header["architecture"].as_str().filter(|_| header.get("sttVariant").is_none());
        let said = gguf
            .map(|name| ModelArchitecture::Gguf(name, header))
            .or_else(|| case["row"]["arch"].as_str().map(ModelArchitecture::Safetensors));
        let claimants = said.map(|architecture| json!(registry.arch_claimants(architecture)));
        assert_eq!(claimants.as_ref(), case.get("claimants"), "{}: {}", case["name"], case["why"]);
    }
}

/// The form's file draft must survive the controller and still launch its base command.
#[test]
fn file_places_contract() {
    use admin::domain::aliases::{AliasCommandRule, AliasTemplate};
    let draft = table("alias_places");
    let template = AliasTemplate::read(draft.get("template")).unwrap();
    let raw = &draft["commands"]["E1"];
    let command = AliasCommandRule::parse(raw, &template, &registry(), "E1", Some("llama-server")).unwrap();
    assert_eq!(&command.json(), raw);
    assert_eq!(command.flags(), ["--aux"]);
    assert_eq!(command.render_words(&json!("path with spaces.gguf")).unwrap(), ["--aux", "path with spaces.gguf"]);
}

/// The draft edited by the client names the same pieces as the controller.
#[test]
fn alias_part_contract() {
    use admin::domain::aliases::{AliasCommandRule, AliasPart, AliasTemplate};
    let draft = table("alias_part");
    let template = AliasTemplate::read(draft.get("template")).unwrap();
    let part = AliasPart::read(draft.get("part"), &template).unwrap().unwrap();
    assert_eq!(part.json(), draft["part"]);
    assert!(part.includes("blk.0.ffn_up_exps.weight"));
    assert!(!part.includes("blk.0.ffn_up_shexp.weight"));
    let raw = &draft["commands"]["E1"];
    let command = AliasCommandRule::for_alias(raw, &template, Some(&part), &registry(), "E1", Some("llama-server")).unwrap();
    assert_eq!(&command.json(), raw);
    assert_eq!(command.render_words(&json!(3)).unwrap(), ["--n-cpu-moe", "3"]);
}

/// The order is the assembly's. Every gesture points to one destination.
#[test]
fn train_placement_contract() {
    use admin::domain::aliases::Destination;
    use admin::domain::on_demand::OnDemandGroup;
    let gestures = table("train_placement");
    assert_eq!(OnDemandGroup::cards_of(gestures["model"].get("cards")).unwrap(), [1, 0]);
    assert_eq!(OnDemandGroup::cards_of(gestures["single"].get("cards")).unwrap(), [1]);
    for key in ["part", "projector", "cpu"] {
        assert_eq!(Destination::read(&gestures[key]).unwrap(), Destination::Ram);
    }
    for (key, card) in [("file", 1), ("draft", 0)] {
        assert_eq!(Destination::read(&gestures[key]).unwrap(), Destination::Card(card));
    }
}

/// The gate of new assemblies (#223, #760) as the board reads it (`engineGate` of a machine of GET /api/topology), held to the build
/// window's test (scripts/test_js_machine_build.py) by contract/engine_gate.json: a package added by link is held back once no engine ID
/// names it, and nothing else is — not the engine of an ID that starts by its own line (#721), nor one with no line and no package. The
/// table keeps the first one's row of GET /api/aliases as well (`idRow`), which the window offers the ID by: the window's test reads the
/// machine, its gate and the ID as the controller says them.
#[test]
fn the_gate_of_new_assemblies_holds_a_package_by_link_no_engine_id_names() {
    use admin::domain::aliases::Aliases;
    use admin::domain::engine_gate::EngineGate;
    use admin::store::base::Document;
    let registry = registry();
    // The controller's data of a case: the table's machine, its engine IDs but those gone in the case, its package where a link added it.
    let doc_of = |data: &Value, added: bool, without: &[Value]| {
        let mut doc = Document::new();
        doc.insert("topology".into(), json!({"hosts": {"box": data["record"]}}));
        let mut ids = data["engineIds"].clone();
        ids["ids"].as_array_mut().unwrap().retain(|id| !without.contains(&id["number"]));
        doc.insert("engineIds".into(), ids);
        if added {
            doc.insert("addedEngines".into(), data["addedEngines"].clone());
        }
        doc
    };
    let gate_of = |data: &Value, case: &Value| {
        let doc = doc_of(data, case["added"].as_bool().unwrap(), case["without"].as_array().unwrap());
        let mut hosts = vec![data["record"].clone()];
        EngineGate::annotate(&doc, &registry, &mut hosts);
        hosts.remove(0)["engineGate"].clone()
    };
    let id_row = |data: &Value| {
        let listed = Aliases::list(&doc_of(data, false, &[]), &registry).unwrap();
        listed["engineIds"].as_array().unwrap().iter().find(|row| row["launch"].is_object()).cloned().unwrap()
    };
    let mut data = table("engine_gate");
    if writing() {
        data = TableFile::named("engine_gate").rewrite(|data| {
            let read: &Value = data;
            let gates: Vec<Value> = rows(read, "cases").iter().map(|case| gate_of(read, case)).collect();
            let row = id_row(read);
            data["idRow"] = row;
            for (case, gate) in data["cases"].as_array_mut().unwrap().iter_mut().zip(gates) {
                case["gate"] = gate;
            }
        });
    }
    assert_eq!(id_row(&data), data["idRow"], "the ID's row of GET /api/aliases");
    for case in rows(&data, "cases") {
        assert_eq!(gate_of(&data, case), case["gate"], "{}", text(&case["say"]));
    }
}

/// A mean of the judges' scores as a person reads it (#779). The controller puts the rows of /benchmarks in the order of these, and the page writes the means it
/// counts itself by the same rule (`NominationJudges.shown`, scripts/test_js_nomination_means.py): of two that are read alike the time decides.
#[test]
fn a_mean_of_the_judges_is_rounded_as_the_page_rounds_it() {
    for case in rows(&table("judges_mean"), "cases") {
        let shown = JudgesMean::shown(case["mean"].as_f64().unwrap());
        assert_eq!(Some(shown), case["shown"].as_f64(), "{}", text(&case["say"]));
    }
}
