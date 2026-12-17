//! The packages' tables over a library on disk (#437), by the tables the catalog's packages declare: the folder each row names and whose it
//! is, the folders a start is offered, the words whole on the disk; and what the cases of `contract/nllb_folders.json` cannot say — links,
//! what lies on the disk, the refusal a start says. A cache of before stands in for nothing (#436).

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::domain::runner::{RunnerDefaults, TableAsset};
use crate::tests::TestFolder;
use std::collections::BTreeSet;
use std::os::unix::fs::symlink;

const REVISION: &str = "f8d333a098d19b4fd9a8b18f94170487ad3f821d";
const FILES: [&str; 4] = ["config.json", "tokenizer_config.json", "tokenizer.json", "pytorch_model.bin"];

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap()
}

fn config(said: Value) -> BuildFields {
    serde_json::from_value(said).unwrap()
}

fn put(folder: &Path, names: &[&str]) {
    std::fs::create_dir_all(folder).unwrap();
    for name in names {
        std::fs::write(folder.join(name), b"fixture").unwrap();
    }
}

/// The cache of before of `repo` under `root` (`translate/models--<author>--<name>`, before #228), whole, as the hub lays one: blobs, a
/// snapshot of links into them, refs/main naming it.
fn cached(root: &Path, repo: &str) -> PathBuf {
    let (author, name) = repo.split_once('/').unwrap();
    let cache = root.join(format!("translate/models--{author}--{name}"));
    put(&cache.join("blobs"), &FILES);
    let snapshot = cache.join("snapshots").join(REVISION);
    std::fs::create_dir_all(&snapshot).unwrap();
    for name in FILES {
        symlink(Path::new("../../blobs").join(name), snapshot.join(name)).unwrap();
    }
    std::fs::create_dir_all(cache.join("refs")).unwrap();
    std::fs::write(cache.join("refs/main"), REVISION).unwrap();
    snapshot
}

/// The translator's model a cell's field names as `repo`.
fn nllb(registry: &RunnerRegistry, repo: &str) -> TableSelection {
    ModelTables::of(registry.get("translate").row(), &config(json!({"TRANSLATE_MODEL": repo}))).unwrap()
}

#[test]
fn a_start_is_offered_a_whole_folder_nothing_for_none_and_a_refusal_for_one_it_cannot_read() {
    let folder = TestFolder::new("tables-offer");
    let root = &folder.path;
    let registry = registry();
    let model = nllb(&registry, "facebook/nllb-200-distilled-600M");
    cached(root, "facebook/nllb-200-distilled-600M");
    assert_eq!(
        model.offer(root).unwrap(),
        None,
        "nothing in the library's folder: the cell refuses, and a whole cache of before stands in for nothing (#436)"
    );
    put(&root.join(model.folder()), &FILES[..3]);
    let refused = model.offer(root).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(
        refused.message.contains("NLLB checkpoint ")
            && refused.message.ends_with(
                ": no weights: model.safetensors or pytorch_model.bin. Download facebook/nllb-200-distilled-600M again in /hf."
            ),
        "{}",
        refused.message
    );
    put(&root.join(model.folder()), &FILES[3..]);
    assert_eq!(model.offer(root).unwrap(), Some(vec![(model.folder().to_string(), root.join(model.folder()))]));
    let elsewhere = root.join("elsewhere");
    put(&elsewhere, &FILES);
    std::fs::remove_dir_all(root.join(model.folder())).unwrap();
    symlink(&elsewhere, root.join(model.folder())).unwrap();
    let refused = model.offer(root).unwrap_err();
    assert!(refused.message.contains("the folder is a link to another place"), "negative: {}", refused.message);
}

/// A folder of the library holds its files itself: a link in it is no file of its own, whether it points into a cache's blobs or anywhere
/// else, and a link to nothing is an empty file before it is a link.
#[test]
fn a_folder_holds_its_files_itself() {
    let folder = TestFolder::new("tables-links");
    let root = &folder.path;
    let registry = registry();
    let model = nllb(&registry, "facebook/nllb-200-distilled-600M");
    let check = |at: &Path| model.table.whole.check(&model.model.place, &DiskFolder::at(at));
    let snapshot = cached(root, "facebook/nllb-200-distilled-600M");
    assert_eq!(
        check(&snapshot),
        Err("config.json links outside its folder".to_string()),
        "negative: a cache's snapshot is no folder of the library, its links into its blobs no files of its own"
    );
    let library = root.join(model.folder());
    put(&library, &FILES);
    assert_eq!(check(&library), Ok(vec!["pytorch_model.bin".to_string()]));
    std::fs::remove_file(library.join("tokenizer.json")).unwrap();
    let outside = root.join("unrelated");
    std::fs::write(&outside, b"fixture").unwrap();
    symlink(&outside, library.join("tokenizer.json")).unwrap();
    assert_eq!(check(&library), Err("tokenizer.json links outside its folder".to_string()));
    std::fs::remove_file(library.join("tokenizer.json")).unwrap();
    symlink("gone", library.join("tokenizer.json")).unwrap();
    assert_eq!(check(&library), Err("empty tokenizer.json".to_string()), "a link to nothing");
}

#[test]
fn the_disk_holds_what_a_start_would_read_and_nothing_else() {
    let folder = TestFolder::new("tables-available");
    let root = &folder.path;
    let registry = registry();
    let translate = registry.get("translate").row();
    assert_eq!(ModelTables::available(translate, root), Vec::<String>::new(), "no library folder: none");
    put(&root.join(nllb(&registry, "facebook/nllb-200-3.3B").folder()), &FILES);
    put(&root.join(nllb(&registry, "facebook/nllb-200-1.3B").folder()), &FILES[..2]);
    cached(root, "someone/nllb-finetune");
    cached(root, "facebook/nllb-200-distilled-600M");
    assert_eq!(
        ModelTables::available(translate, root),
        ["facebook/nllb-200-3.3B"],
        "a whole folder of the table; negative: a folder short of its files, and whole caches of before, of a repository the table \
         lists and of one it does not (#436)"
    );
    let on_disk = ModelTables::new(&registry).on_disk(root);
    assert_eq!(on_disk["translate"], json!(["facebook/nllb-200-3.3B"]));
    let runners: BTreeSet<&str> = on_disk.keys().map(String::as_str).collect();
    assert_eq!(
        runners,
        BTreeSet::from(["moonshine", "translate", "voice-clone", "whisper"]),
        "each runner of a table, its words here or none"
    );
    assert_eq!((&on_disk["whisper"], &on_disk["moonshine"], &on_disk["voice-clone"]), (&json!([]), &json!([]), &json!([])));
}

/// Issue #228, #437: every folder of every table names its runner and its word back, the word a cell's field holds names the same folder
/// again — the one a start hands its scout — and the walk of the library is told the folder as a table's, of the kind `table` (#438: until
/// then the kind was its runner's id, a word of the same field as `safetensors` and `hf-cache`).
#[test]
fn a_folder_of_a_table_names_its_runner_and_word_and_the_word_names_the_folder_back() {
    let registry = registry();
    let tables = ModelTables::new(&registry);
    let told = tables.folders();
    let mut runners = BTreeSet::new();
    for runner in registry.all() {
        let row = runner.row();
        let (Some(asset), Some(field)) = (row.table, row.model_field) else { continue };
        for model in &asset.models.rows {
            let folder = &model.place.folder;
            let at = tables.at(folder).unwrap();
            assert_eq!((at.row.id, at.word()), (row.id, model.word.as_str()), "{folder}");
            assert_ne!(at.word(), folder, "{folder}: the field holds a word, never the path");
            let again = ModelTables::of(row, &config(json!({ field: model.word }))).unwrap();
            assert_eq!(again.folder(), folder, "{folder}: {field}={}", model.word);
            assert_eq!(told.kind(folder), Some("table"), "{folder}: the walk names it a table's");
        }
        runners.insert(row.id);
    }
    assert_eq!(runners, BTreeSet::from(["moonshine", "translate", "voice-clone", "whisper"]));
    let vocoder = tables.at("vocos-mel-24khz/charactr/default").unwrap();
    assert_eq!(
        (vocoder.row.id, vocoder.word(), vocoder.rule()),
        ("voice-clone", "f5", WholeRule::Files),
        "a companion's folder is its set's: the vocoder F5 speaks with (#518)"
    );
    assert_eq!(told.kind("vocos-mel-24khz/charactr/default"), Some("table"));
    let small = tables.at("faster-whisper-small/Systran/default").unwrap();
    assert_eq!((small.row.id, small.word(), small.rule()), ("whisper", "small", WholeRule::CTranslate2));
    let nllb = tables.at("nllb-200-distilled-600M/facebook/default").unwrap();
    assert_eq!((nllb.row.id, nllb.word()), ("translate", "facebook/nllb-200-distilled-600M"));
    let korean = tables.at("tiny-ko/moonshine-ai/quantized").unwrap();
    assert_eq!((korean.row.id, korean.word(), korean.rule()), ("moonshine", "ko", WholeRule::Files));
}

#[test]
fn a_cache_of_before_and_any_other_path_is_no_folder_of_a_table() {
    let registry = registry();
    let tables = ModelTables::new(&registry);
    for path in [
        "whisper/models--Systran--faster-whisper-small",
        "translate/models--facebook--nllb-200-distilled-600M",
        "faster-whisper-small/Systran",
        "faster-whisper-small/Systran/BF16",
        "nllb-200-3.3B/facebook/BF16",
        "tiny-ko/moonshine-ai",
        "Qwen3-8B/Qwen/BF16",
        "",
    ] {
        assert!(tables.at(path).is_none(), "negative: {path:?}");
        assert_eq!(tables.folders().kind(path), None, "negative: {path:?}");
    }
}

/// Finding 2 of #437: a recognizer of Moonshine is a folder of `.ort` files no format names, and the walk of the library saw no model in
/// it. Its package's table names it: the walk is told the folder as its runner's, and a start is offered it whole only with each file of
/// the size the table says.
#[test]
fn a_recognizer_s_folder_is_its_runner_s_and_whole_with_each_file_of_its_size() {
    let folder = TestFolder::new("tables-recognizer");
    let root = &folder.path;
    let registry = registry();
    let moonshine = registry.get("moonshine").row();
    let korean = ModelTables::of(moonshine, &config(json!({"MOONSHINE_MODEL": "ko"}))).unwrap();
    let at = root.join(korean.folder());
    std::fs::create_dir_all(&at).unwrap();
    for file in &korean.model.place.files {
        std::fs::File::create(at.join(&file.name)).unwrap().set_len(file.bytes.unwrap()).unwrap();
    }
    let names: Vec<String> = korean.model.place.files.iter().map(|file| file.name.clone()).collect();
    let told = ModelTables::new(&registry).folders();
    assert_eq!(ModelArtifacts::kind(korean.folder(), &names, &told), "table");
    assert_eq!(
        ModelArtifacts::kind(korean.folder(), &names, &TableFolders::none()),
        "",
        "negative: a walk told no table names no model there, as the walk of before did"
    );
    assert_eq!(korean.offer(root).unwrap(), Some(vec![(korean.folder().to_string(), at.clone())]));
    assert_eq!(ModelTables::available(moonshine, root), ["ko"]);
    std::fs::File::create(at.join("tokenizer.bin")).unwrap().set_len(1).unwrap();
    let refused = korean.offer(root).unwrap_err();
    assert_eq!(refused.status, 409);
    assert_eq!(
        refused.message,
        format!("moonshine ko: library folder {}: tokenizer.bin must be a file of 249974 bytes", at.display())
    );
    assert_eq!(ModelTables::available(moonshine, root), Vec::<String>::new(), "negative: a file short of its size");
}

/// Finding 1 of #437: a runner whose field takes a closed set of words (`models.choices`, the voice clone's engines) read no table, so the
/// folders its weights lie in — files in folders of their own, `F5TTS_v1_Base/…`, and a companion's — were no slot's, and the clean-up
/// offered them as unused. A table is read the same for any runner: the field's word names every folder a start reads (`add_slot`).
#[test]
fn a_runner_of_a_closed_set_reads_its_table_and_names_every_folder_a_start_reads() {
    const TABLE: &str = r#"{"name": "Clone", "word_names": "engine", "whole": "files", "default": "xtts", "rows": [
        {"word": "xtts", "label": "XTTS", "repo": "coqui/XTTS-v2", "variant": "default", "files": [{"name": "model.pth", "bytes": 4}]},
        {"word": "f5", "label": "F5", "repo": "SWivid/F5-TTS", "variant": "default",
         "files": [{"name": "F5TTS_v1_Base/model_1250000.safetensors", "bytes": 4}],
         "companions": [{"repo": "charactr/vocos-mel-24khz", "variant": "default", "files": [{"name": "pytorch_model.bin", "bytes": 4}]}]}
    ]}"#;
    let row = RunnerRow {
        id: "clone",
        model_field: Some("TTS_ENGINE"),
        model_choices: &["xtts", "f5"],
        table: Some(TableAsset::of(TABLE).unwrap()),
        ..RunnerRow::BASE
    };
    let f5 = ModelTables::of(&row, &config(json!({"TTS_ENGINE": "f5"}))).unwrap();
    assert_eq!(f5.places().collect::<Vec<_>>(), ["F5-TTS/SWivid/default", "vocos-mel-24khz/charactr/default"]);
    let xtts = ModelTables::of(&row, &config(json!({}))).unwrap();
    assert_eq!(xtts.folder(), "XTTS-v2/coqui/default", "an empty field: the default's");
    assert_eq!(ModelTables::word(&row, &config(json!({"TTS_ENGINE": "f5"}))).as_deref(), Some("f5"));
    let folder = TestFolder::new("tables-closed-set");
    let root = &folder.path;
    let lay = |rel: &str| {
        let at = root.join(rel);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, b"four").unwrap();
    };
    lay("F5-TTS/SWivid/default/F5TTS_v1_Base/model_1250000.safetensors");
    assert_eq!(f5.offer(root).unwrap(), None, "a companion missing: the cell reads its machine's own");
    lay("vocos-mel-24khz/charactr/default/pytorch_model.bin");
    let offered: Vec<String> = f5.offer(root).unwrap().unwrap().into_iter().map(|(rel, _)| rel).collect();
    assert_eq!(
        offered,
        ["F5-TTS/SWivid/default", "vocos-mel-24khz/charactr/default"],
        "a file in a folder of its own is read through"
    );
}

/// A Qwen4-35B-A3B build's folder of the library, as the table Strata's runner carries names it (#529).
const COMPACT: &str = "Qwen4-35B-A3B-Strata/strata-engine/compact";

/// Issue #529: the folder of a Qwen4-35B-A3B build is one model of Strata, whatever it holds — the build's `.strata` file, its PLE table
/// (a GGUF), its Loop file (a safetensors) and its tokenizer's folder —, by the table Strata's runner carries beside its package
/// (`engines/strata/qwen4_files.json`): its model field names a file, so the package declares no table of words, and the field reads
/// none. Told no table, the walk made the folder a safetensors checkpoint by its Loop file, a row the form offers vLLM and a trial takes.
/// The other `.strata` files of the repository — Ultra, the MTP draft, the picture encoder — make no model of their folder.
#[test]
fn a_qwen4_build_s_folder_is_one_model_of_strata_by_the_table_its_runner_carries() {
    let registry = registry();
    let tables = ModelTables::new(&registry);
    for (word, folder) in [("compact", COMPACT), ("balanced", "Qwen4-35B-A3B-Strata/strata-engine/balanced")] {
        let at = tables.at(folder).unwrap_or_else(|| panic!("{folder}: no table names it"));
        assert_eq!((at.row.id, at.word(), at.rule()), ("strata", word, WholeRule::Files), "{folder}");
        assert_eq!(tables.folders().kind(folder), Some("table"), "{folder}: the walk names it a table's");
    }
    let strata = registry.get("strata").row();
    assert!(strata.table.is_none(), "its model field still names a file: no table of words reads it");
    assert_eq!(
        ModelTables::word(strata, &config(json!({"MODEL_FILE": "compact"}))),
        None,
        "negative: a build's word is no value of the model field"
    );
    let folder = TestFolder::new("tables-qwen4");
    let root = &folder.path;
    let own = ["Qwen4-35B-A3B-Compact.strata", "Qwen4-35B-A3B-PLE-Q4.gguf", "Qwen4-35B-A3B-Loop.safetensors"];
    put(&root.join(COMPACT), &own);
    put(&root.join(COMPACT).join("tokenizer"), &["tokenizer.json", "tokenizer_config.json", "chat_template.jinja"]);
    let apart = ["Qwen4-35B-A3B-Ultra.strata", "Qwen4-35B-A3B-MTP.strata", "Qwen4-35B-A3B-Vision.strata"];
    put(&root.join("Qwen4-35B-A3B-Strata/strata-engine/apart"), &apart);
    assert_eq!(tables.dirs(root), [(COMPACT.to_string(), "table".to_string())]);
    let names: Vec<String> = own.iter().map(|name| (*name).to_string()).collect();
    assert_eq!(
        ModelArtifacts::kind(COMPACT, &names, &TableFolders::none()),
        "safetensors",
        "negative: told no table, its Loop file makes the folder a checkpoint"
    );
}
