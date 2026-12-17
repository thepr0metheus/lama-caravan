#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::model_table::ModelTable;
use std::collections::BTreeMap;

const WHISPER: &str = include_str!("../../../../../engines/whisper/whisper_models.json");
const NLLB: &str = include_str!("../../../../../engines/translate/nllb_models.json");
const MOONSHINE: &str = include_str!("../../../../../engines/moonshine/moonshine_models.json");

/// A folder as a test writes it: each name with what lies there, its size and its text.
#[derive(Default)]
struct Folder(BTreeMap<String, (FoundFile, Option<u64>, Option<String>)>);

impl Folder {
    fn with(mut self, name: &str, found: FoundFile) -> Self {
        self.0.insert(name.to_string(), (found, Some(1), None));
        self
    }

    fn sized(mut self, name: &str, bytes: u64) -> Self {
        self.0.insert(name.to_string(), (FoundFile::Whole, Some(bytes), None));
        self
    }

    fn text(mut self, name: &str, text: &str) -> Self {
        self.0.insert(name.to_string(), (FoundFile::Whole, Some(1), Some(text.to_string())));
        self
    }

    fn whole(names: &[&str]) -> Self {
        names.iter().fold(Self::default(), |folder, name| folder.with(name, FoundFile::Whole))
    }
}

impl FolderLook for Folder {
    fn file(&self, name: &str) -> FoundFile {
        self.0.get(name).map_or(FoundFile::Absent, |(found, _, _)| *found)
    }

    fn bytes(&self, name: &str) -> Option<u64> {
        self.0.get(name).and_then(|(_, bytes, _)| *bytes)
    }

    fn text(&self, name: &str) -> Option<String> {
        self.0.get(name).and_then(|(_, _, text)| text.clone())
    }
}

fn check(table: &ModelTable, word: &str, folder: &Folder) -> Result<Vec<String>, String> {
    table.whole.check(&table.pick(word).unwrap().place, folder)
}

/// A faster-whisper folder is whole with every required file, exactly one vocabulary and each optional file it has whole; it loads them
/// in the table's order (#228: before #437 `rules::whisper_model`).
#[test]
fn a_ctranslate2_folder_is_whole_with_one_vocabulary() {
    let whisper = ModelTable::read(WHISPER).unwrap();
    let least = ["config.json", "model.bin", "tokenizer.json", "vocabulary.txt"];
    assert_eq!(check(&whisper, "small", &Folder::whole(&least)).unwrap(), least);
    let with_optional = Folder::whole(&least).with("preprocessor_config.json", FoundFile::Whole);
    assert_eq!(check(&whisper, "small", &with_optional).unwrap().last().unwrap(), "preprocessor_config.json");
    let cases: Vec<(&str, Folder, &str)> = vec![
        ("a required file missing", Folder::whole(&["config.json", "tokenizer.json", "vocabulary.txt"]), "missing model.bin"),
        ("a required file empty", Folder::whole(&least).with("model.bin", FoundFile::Empty), "empty model.bin"),
        ("a link outside", Folder::whole(&least).with("config.json", FoundFile::Foreign), "config.json links outside its folder"),
        (
            "no vocabulary",
            Folder::whole(&["config.json", "model.bin", "tokenizer.json"]),
            "no vocabulary: vocabulary.json or vocabulary.txt",
        ),
        (
            "two vocabularies",
            Folder::whole(&least).with("vocabulary.json", FoundFile::Whole),
            "one vocabulary, not vocabulary.json and vocabulary.txt",
        ),
        ("an empty vocabulary", Folder::whole(&least).with("vocabulary.txt", FoundFile::Empty), "empty vocabulary.txt"),
        (
            "an optional file empty",
            Folder::whole(&least).with("preprocessor_config.json", FoundFile::Empty),
            "empty preprocessor_config.json",
        ),
    ];
    for (say, folder, refusal) in cases {
        assert_eq!(check(&whisper, "small", &folder).err().as_deref(), Some(refusal), "negative: {say}");
    }
    assert_eq!(whisper.whole.format(&least.map(str::to_string)), Some("CTranslate2"));
}

/// A folder of listed files is whole with each file there, of its size where the table says one; a file of the wrong size is one the
/// download did not finish (#352, Moonshine's recognizers).
#[test]
fn a_folder_of_listed_files_is_whole_with_each_file_of_its_size() {
    let moonshine = ModelTable::read(MOONSHINE).unwrap();
    let korean = moonshine.pick("ko").unwrap();
    let sized = |skip: &str| {
        korean
            .place
            .files
            .iter()
            .filter(|file| file.name != skip)
            .fold(Folder::default(), |folder, file| folder.sized(&file.name, file.bytes.unwrap()))
    };
    let names: Vec<&str> = korean.place.files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(check(&moonshine, "ko", &sized("")).unwrap(), names);
    assert_eq!(check(&moonshine, "ko", &sized("tokenizer.bin")).err().unwrap(), "tokenizer.bin is missing");
    let short = sized("").sized("tokenizer.bin", 1);
    assert_eq!(check(&moonshine, "ko", &short).err().unwrap(), "tokenizer.bin must be a file of 249974 bytes");
    let empty = sized("").with("tokenizer.bin", FoundFile::Empty);
    assert_eq!(check(&moonshine, "ko", &empty).err().unwrap(), "tokenizer.bin must be a file of 249974 bytes");
    let linked = sized("").with("encoder_model.ort", FoundFile::Foreign);
    assert_eq!(check(&moonshine, "ko", &linked).err().unwrap(), "encoder_model.ort links outside its folder");
    assert_eq!(moonshine.whole.format(&[]), None, "the package names no format of its files");
}

/// A file the table lists without its size is whole with bytes in it; a folder in a file's path is read through.
#[test]
fn a_listed_file_without_its_size_is_whole_with_bytes_in_it() {
    let table = ModelTable::read(
        r#"{"name": "Sample", "word_names": "size", "whole": "files", "default": "a",
            "rows": [{"word": "a", "label": "A", "repo": "o/a", "variant": "default", "files": [{"name": "F5TTS_v1_Base/model.safetensors"}]}]}"#,
    )
    .unwrap();
    let place = &table.rows[0].place;
    let whole = Folder::default().with("F5TTS_v1_Base/model.safetensors", FoundFile::Whole);
    assert_eq!(table.whole.check(place, &whole).unwrap(), ["F5TTS_v1_Base/model.safetensors"]);
    let empty = Folder::default().with("F5TTS_v1_Base/model.safetensors", FoundFile::Empty);
    assert_eq!(table.whole.check(place, &empty).err().unwrap(), "empty F5TTS_v1_Base/model.safetensors");
}

/// The weights of a transformers checkpoint are the first file of the table's order transformers meets, a file before its index; the
/// format is the table's word of it (#228; the cases of `contract/nllb_folders.json` hold the rest).
#[test]
fn a_checkpoint_s_weights_are_the_first_file_transformers_meets() {
    let nllb = ModelTable::read(NLLB).unwrap();
    let base = Folder::whole(&["config.json", "tokenizer_config.json", "sentencepiece.bpe.model"]);
    let bin = base.with("pytorch_model.bin", FoundFile::Whole);
    let loads = check(&nllb, "", &bin).unwrap();
    assert_eq!(loads, ["pytorch_model.bin"]);
    assert_eq!(nllb.whole.format(&loads), Some("PyTorch"));
    let index =
        r#"{"weight_map": {"b": "model-00002.safetensors", "a": "model-00001.safetensors", "c": "model-00002.safetensors"}}"#;
    let sharded = Folder::whole(&["config.json", "tokenizer_config.json", "tokenizer.json", "model-00001.safetensors"])
        .text("model.safetensors.index.json", index)
        .with("model-00002.safetensors", FoundFile::Whole);
    let loads = check(&nllb, "", &sharded).unwrap();
    assert_eq!(loads, ["model.safetensors.index.json", "model-00001.safetensors", "model-00002.safetensors"]);
    assert_eq!(nllb.whole.format(&loads), Some("safetensors"));
    let short = Folder::whole(&[
        "config.json",
        "tokenizer_config.json",
        "tokenizer.json",
        "model-00001.safetensors",
        "pytorch_model.bin",
    ])
    .text("model.safetensors.index.json", index);
    assert_eq!(
        check(&nllb, "", &short).err().unwrap(),
        "missing model-00002.safetensors",
        "negative: a whole bin saves no index"
    );
    let blank =
        Folder::whole(&["config.json", "tokenizer_config.json", "tokenizer.json"]).text("model.safetensors.index.json", "{}");
    assert_eq!(check(&nllb, "", &blank).err().unwrap(), "model.safetensors.index.json names no shards");
    let none = Folder::whole(&["config.json", "tokenizer_config.json", "tokenizer.json"]);
    assert_eq!(check(&nllb, "", &none).err().unwrap(), "no weights: model.safetensors or pytorch_model.bin");
    let no_tokenizer = Folder::whole(&["config.json", "tokenizer_config.json", "model.safetensors"]);
    assert_eq!(check(&nllb, "", &no_tokenizer).err().unwrap(), "no tokenizer: tokenizer.json or sentencepiece.bpe.model");
}

/// What /hf takes of a repository the table lists: the names of the rule's lists and the names the folder loads, or the package's own
/// files of a place held to them — nothing else of the repository (#228, #437).
#[test]
fn a_folder_reads_the_names_its_rule_lists_and_what_it_loads() {
    let nllb = ModelTable::read(NLLB).unwrap();
    let place = &nllb.pick("").unwrap().place;
    let loads = ["model.safetensors".to_string()];
    for name in ["config.json", "sentencepiece.bpe.model", "special_tokens_map.json", "model.safetensors"] {
        assert!(nllb.whole.reads(place, name, &loads), "{name}");
    }
    for name in ["pytorch_model.bin", "flax_model.msgpack", "README.md"] {
        assert!(!nllb.whole.reads(place, name, &loads), "negative: {name}");
    }
    let moonshine = ModelTable::read(MOONSHINE).unwrap();
    let place = &moonshine.pick("en").unwrap().place;
    assert!(moonshine.whole.reads(place, &place.files[0].name, &[]));
    assert!(
        !moonshine.whole.reads(place, "config.json", &["config.json".to_string()]),
        "negative: a files place reads its files alone"
    );
}

/// The shards of an index: each file of its `weight_map` once, by name; none for a text that names no file or a file outside its folder.
#[test]
fn an_index_names_its_shards_inside_its_folder() {
    let index = r#"{"weight_map": {"x": "b.safetensors", "y": "a.safetensors", "z": "b.safetensors"}}"#;
    assert_eq!(WholeFolder::shards_of(index).unwrap(), ["a.safetensors", "b.safetensors"]);
    for text in [
        "not json",
        "{}",
        r#"{"weight_map": {}}"#,
        r#"{"weight_map": {"x": ""}}"#,
        r#"{"weight_map": {"x": "../a.bin"}}"#,
        r#"{"weight_map": {"x": "sub/a.bin"}}"#,
        r#"{"weight_map": {"x": ".."}}"#,
        r#"{"weight_map": {"x": 1}}"#,
    ] {
        assert_eq!(WholeFolder::shards_of(text), None, "negative: {text}");
    }
}
