#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use serde_json::json;

const WHISPER: &str = include_str!("../../../../../engines/whisper/whisper_models.json");
const NLLB: &str = include_str!("../../../../../engines/translate/nllb_models.json");
const MOONSHINE: &str = include_str!("../../../../../engines/moonshine/moonshine_models.json");
const VOICE_CLONE: &str = include_str!("../../../../../engines/voice-clone/tts_weights.json");

fn words(table: &ModelTable) -> Vec<&str> {
    table.rows.iter().map(|row| row.word.as_str()).collect()
}

/// The least table of each rule, as a test changes it.
fn least(rule: &str) -> Value {
    let row = json!({"word": "a", "label": "A", "repo": "o/a", "variant": "default", "files": [{"name": "w.bin"}]});
    let mut table = json!({"name": "Sample", "word_names": "size", "whole": rule, "default": "a", "rows": [row]});
    match rule {
        "ctranslate2" => {
            table["required"] = json!(["model.bin"]);
            table["vocabulary"] = json!(["vocabulary.txt"]);
        }
        "transformers" => {
            table["required"] = json!(["config.json"]);
            table["tokenizer"] = json!(["tokenizer.json"]);
            table["weights"] = json!({"model.safetensors": "safetensors"});
        }
        _ => {}
    }
    table
}

fn read(table: &Value) -> Result<ModelTable, String> {
    ModelTable::read(&table.to_string())
}

/// The four tables of the catalog read in the one format, each in the order its picker lists it, its default one of its words, and
/// each word's folder the library's `<model>/<author>/<variant>` (#228, #310, #437, #518).
#[test]
fn the_catalog_s_tables_read_in_the_order_their_pickers_list_them() {
    let whisper = ModelTable::read(WHISPER).unwrap();
    assert_eq!(words(&whisper), ["tiny", "base", "small", "medium", "large-v3", "large-v3-turbo", "distil-large-v3"]);
    assert_eq!((whisper.whole.rule, whisper.default.as_str()), (WholeRule::CTranslate2, "large-v3"));
    assert_eq!(whisper.pick("small").unwrap().place.folder, "faster-whisper-small/Systran/default");
    assert_eq!(
        whisper.pick("large-v3-turbo").unwrap().place.repo.as_deref(),
        Some("mobiuslabsgmbh/faster-whisper-large-v3-turbo")
    );
    let nllb = ModelTable::read(NLLB).unwrap();
    let repos = [
        "facebook/nllb-200-distilled-600M",
        "facebook/nllb-200-distilled-1.3B",
        "facebook/nllb-200-1.3B",
        "facebook/nllb-200-3.3B",
    ];
    assert_eq!(words(&nllb), repos);
    assert_eq!(nllb.pick("").unwrap().label, "600M distilled", "an empty field is the default");
    assert_eq!(nllb.unlisted_variant.as_deref(), Some("default"));
    let moonshine = ModelTable::read(MOONSHINE).unwrap();
    assert_eq!(words(&moonshine), ["en", "es", "zh", "ja", "ko", "vi", "uk", "ar"]);
    assert_eq!((moonshine.whole.rule, moonshine.default.as_str(), moonshine.any_case), (WholeRule::Files, "en", true));
    let korean = moonshine.pick("ko").unwrap();
    assert_eq!(korean.place.folder, "tiny-ko/moonshine-ai/quantized", "the folder the cell read before #437");
    assert_eq!(korean.place.files.len(), 3);
    assert_eq!(korean.document["path"], "tiny-ko/quantized/tiny-ko", "the package's own key, kept for its readers");
    assert_eq!(korean.place.files[0].document["source"], "moonshine-v0.1.6", "a file's source and checksum stay in its row");
    let voices = ModelTable::read(VOICE_CLONE).unwrap();
    assert_eq!(
        words(&voices),
        ["xtts", "cosyvoice", "f5"],
        "the voice clone's engines, as its package's choices list them (#518)"
    );
    assert_eq!((voices.whole.rule, voices.default.as_str()), (WholeRule::Files, "xtts"));
    let f5 = voices.pick("f5").unwrap();
    let places: Vec<&str> = f5.places().map(|place| place.folder.as_str()).collect();
    assert_eq!(places, ["F5-TTS/SWivid/default", "vocos-mel-24khz/charactr/default"], "its vocoder a companion folder");
    assert_eq!(
        f5.companions[0].revision.as_deref(),
        Some("0feb3fdd929bcd6649e0e7c5a688cf7dd012ef21"),
        "each place its own commit"
    );
    for table in [&whisper, &nllb, &moonshine, &voices] {
        assert!(!table.name.is_empty() && !table.word_names.is_empty(), "the words of a refusal");
    }
}

/// A word in its own case alone, but where the table takes any (Moonshine's `ES` is `es`); an empty field the default; a word of no row
/// nothing — a refusal names it (#437: the runner's lines of `contract/runner_lines.json`).
#[test]
fn a_field_s_word_names_its_row_in_the_case_the_table_says() {
    let whisper = ModelTable::read(WHISPER).unwrap();
    assert_eq!(whisper.pick("").unwrap().word, "large-v3");
    assert!(whisper.pick("SMALL").is_none(), "negative: a size in its own case alone");
    assert!(whisper.pick("distil-large-v3.5").is_none(), "negative: a size of no row");
    let moonshine = ModelTable::read(MOONSHINE).unwrap();
    assert_eq!(moonshine.pick("ES").unwrap().word, "es");
    assert!(moonshine.pick("unknown").is_none());
}

/// A repository no row lists lands where the table says (NLLB's `default`), named by its own spelling; a word that is no `author/name`
/// of the hub's spelling names no folder, and a table that takes none takes none (#228).
#[test]
fn a_repository_no_row_lists_has_its_folder_where_the_table_takes_one() {
    let nllb = ModelTable::read(NLLB).unwrap();
    let model = nllb.unlisted("someone/nllb-finetune.v2").unwrap();
    assert_eq!(
        (model.word.as_str(), model.place.folder.as_str()),
        ("someone/nllb-finetune.v2", "nllb-finetune.v2/someone/default")
    );
    assert_eq!(model.place.rule, WholeRule::Transformers, "held to the table's rule");
    for word in ["", "nllb", "a/b/c", "../x", "a/..", "a/.b", "/abs/dir", "a /b", "a/b c", "-a/b", "a/"] {
        assert!(nllb.unlisted(word).is_none(), "negative: {word:?} names no folder of the library");
    }
    assert!(
        ModelTable::read(WHISPER).unwrap().unlisted("Systran/faster-whisper-tiny-en").is_none(),
        "negative: whisper takes none"
    );
}

/// Issue #319: a picker of before stored a cell's NLLB model as a folder of the hub's cache; the repository is its first two parts,
/// and only under a folder of that cache — any other third part keeps the word what it was.
#[test]
fn a_folder_of_the_hub_s_cache_names_its_repository() {
    let snapshot = "facebook/nllb-200-distilled-600M/snapshots/a3e77be725cf30383f1faeb8d2f0b0ea98ac554e";
    assert_eq!(ModelTable::repo_in_cache_path(snapshot), Some("facebook/nllb-200-distilled-600M"));
    assert_eq!(
        ModelTable::repo_in_cache_path("facebook/nllb-200-distilled-600M/.no_exist/f8d3"),
        Some("facebook/nllb-200-distilled-600M")
    );
    for word in ["facebook/nllb-200-distilled-600M", "facebook/nllb/600M", "facebook", "", "a/b/snapshot/c"] {
        assert_eq!(ModelTable::repo_in_cache_path(word), None, "negative: {word:?}");
    }
}

/// What the format takes beside its own keys (#437, #518): a key of the package's own at the top, in a row and in a file's row — a
/// file's checksum and its dated source among them —, a file's path with folders in it, and a companion folder held to its files.
#[test]
fn a_table_keeps_the_package_s_own_keys_and_a_file_s_checksum_and_source() {
    let mut table = least("files");
    table["sources"] = json!({"hub": {"date": "2026-12-06"}});
    table["rows"][0]["files"] = json!([
        {"name": "F5TTS_v1_Base/model.safetensors", "bytes": 10, "checksum": {"algorithm": "sha256", "value": "ab"}, "source": "hub",
         "licence": "cc-by-nc-4.0"}
    ]);
    table["rows"][0]["engine"] = json!("f5");
    table["rows"][0]["companions"] =
        json!([{"model": "vocos", "author": "charactr", "variant": "default", "files": [{"name": "c.bin"}]}]);
    let said = read(&table).unwrap();
    let row = &said.rows[0];
    assert_eq!(row.place.files[0].name, "F5TTS_v1_Base/model.safetensors");
    assert_eq!(row.place.files[0].bytes, Some(10));
    assert_eq!(row.place.files[0].document["checksum"]["algorithm"], "sha256");
    assert_eq!(row.document["engine"], "f5");
    assert_eq!(said.document["sources"]["hub"]["date"], "2026-12-06");
    let places: Vec<(&str, WholeRule)> = row.places().map(|place| (place.folder.as_str(), place.rule)).collect();
    assert_eq!(places, [("a/o/default", WholeRule::Files), ("vocos/charactr/default", WholeRule::Files)]);
    // A checksum or a source the import cannot read is the import's refusal of the set, in its words (admin `SourceSum`): the format
    // takes the row as it is, and a start reads neither.
    table["rows"][0]["files"] = json!([{"name": "w", "checksum": {"algorithm": "md5"}, "source": ""}]);
    let kept = read(&table).unwrap();
    assert_eq!(kept.rows[0].place.files[0].document["checksum"], json!({"algorithm": "md5"}));
}

/// A place of a repository may pin the commit its files are read at (`revision`, #518), as the hub names a commit: 40 hex digits in small
/// letters. A place a row's model and author name has no repository to pin; any other word is refused; a place that says none reads as
/// before.
#[test]
fn a_place_of_a_repository_pins_the_commit_its_files_are_read_at_or_says_none() {
    let commit = "6c2b0d75eae4b7047358e3b6bd9325f857d43f77";
    assert_eq!(read(&least("files")).unwrap().rows[0].place.revision, None, "none said, none read");
    let mut table = least("files");
    table["rows"][0]["revision"] = json!(commit);
    table["rows"][0]["companions"] =
        json!([{"repo": "o/b", "variant": "default", "revision": "0".repeat(40), "files": [{"name": "c"}]}]);
    let said = read(&table).unwrap();
    assert_eq!(said.rows[0].place.revision.as_deref(), Some(commit));
    assert_eq!(said.rows[0].companions[0].revision.as_deref(), Some("0".repeat(40).as_str()), "a companion's own");
    for wrong in [json!("main"), json!(commit.to_uppercase()), json!(&commit[..39]), json!(format!("{commit}0")), json!(7)] {
        let mut table = least("files");
        table["rows"][0]["revision"] = wrong.clone();
        let refused = read(&table).unwrap_err();
        assert_eq!(refused, "a: revision must be a commit of the hub: 40 hex digits in small letters", "{wrong}");
    }
    let mut table = least("files");
    table["rows"][0] = json!({"word": "a", "label": "A", "model": "a", "author": "o", "variant": "default", "revision": commit,
        "files": [{"name": "w"}]});
    assert_eq!(read(&table).unwrap_err(), "a: revision pins a repository: a place of a model and an author names none");
}

/// What a model field's word names (#228, #319, #437): a row, in the case the table takes; where the table takes a repository no row
/// lists, a directory of the operator's own, a repository's folder of the hub's cache read as the repository, and a repository no row
/// lists; else a refusal in the table's own words — those `contract/runner_lines.json` pins for the runners' lines.
#[test]
fn a_field_s_word_is_a_row_a_repository_or_a_directory_or_refused_in_the_table_s_words() {
    let whisper = ModelTable::read(WHISPER).unwrap();
    let nllb = ModelTable::read(NLLB).unwrap();
    let moonshine = ModelTable::read(MOONSHINE).unwrap();
    let listed = |choice: Result<TableChoice<'_>, String>| match choice {
        Ok(TableChoice::Listed(model)) => model.word.clone(),
        other => panic!("not a row: {other:?}"),
    };
    assert_eq!(listed(whisper.choose("WHISPER_MODEL", "")), "large-v3");
    assert_eq!(listed(moonshine.choose("MOONSHINE_MODEL", "ES")), "es");
    let cache = "facebook/nllb-200-3.3B/snapshots/a3e77be725cf30383f1faeb8d2f0b0ea98ac554e";
    assert_eq!(listed(nllb.choose("TRANSLATE_MODEL", cache)), "facebook/nllb-200-3.3B", "#319");
    for said in ["/srv/nllb", "~/nllb", "./nllb"] {
        assert!(matches!(nllb.choose("TRANSLATE_MODEL", said), Ok(TableChoice::Directory(dir)) if dir == said), "{said}");
    }
    match nllb.choose("TRANSLATE_MODEL", "someone/nllb-finetune/snapshots/f8d3") {
        Ok(TableChoice::Unlisted(model)) => assert_eq!(model.place.folder, "nllb-finetune/someone/default"),
        other => panic!("not a repository's folder: {other:?}"),
    }
    let refusals = [
        (&whisper, "WHISPER_MODEL", "distil-large-v3.5", "Unsupported Whisper size: distil-large-v3.5"),
        (&whisper, "WHISPER_MODEL", "SMALL", "Unsupported Whisper size: SMALL"),
        (&whisper, "WHISPER_MODEL", "/srv/whisper", "Unsupported Whisper size: /srv/whisper"),
        (&moonshine, "MOONSHINE_MODEL", "unknown", "Unsupported Moonshine language: unknown"),
        (
            &nllb,
            "TRANSLATE_MODEL",
            "nllb-200-distilled-600M",
            "TRANSLATE_MODEL nllb-200-distilled-600M: neither a Hugging Face repository (author/name) nor a directory (/…, ~/…, ./…) — \
             write the repository, as facebook/nllb-200-distilled-600M",
        ),
    ];
    for (table, field, said, refusal) in refusals {
        assert_eq!(table.choose(field, said).err().as_deref(), Some(refusal), "negative: {said}");
    }
}

/// What the format refuses, each in words: a table that would call some folder whole, name a folder outside the library, or say one
/// thing of every row where each row says its own (#437).
#[test]
fn a_table_that_would_mislead_a_start_is_refused_in_words() {
    let cases: Vec<(&str, Value, &str)> = vec![
        ("an author at the top, for every row", json!({"author": "moonshine-ai"}), "author is a key of each row"),
        ("a commit at the top, for every row (#518)", json!({"revision": "0".repeat(40)}), "revision is a key of each row"),
        ("rows under another name", json!({"rows": null, "languages": {}}), "rows must be a nonempty list"),
        ("no rows", json!({"rows": []}), "rows must be a nonempty list"),
        ("a rule of no word", json!({"whole": "folder"}), "whole must be one of ctranslate2, transformers, files"),
        ("no name", json!({"name": ""}), "name must be nonempty text"),
        ("no word of what a word names", json!({"word_names": null}), "word_names must be nonempty text"),
        ("a default of no row", json!({"default": "b"}), "default \"b\" is no row's word"),
        ("a case of no answer", json!({"any_case": "yes"}), "any_case must be true or false"),
        ("an unlisted variant of no folder", json!({"unlisted_variant": "../up"}), "unlisted_variant must be one folder's name"),
    ];
    for (say, change, refusal) in cases {
        let mut table = least("files");
        for (key, value) in change.as_object().unwrap() {
            table[key] = value.clone();
        }
        let said = read(&table).err().unwrap_or_else(|| panic!("{say}: read"));
        assert!(said.starts_with(refusal), "{say}: {said}");
    }
    let rows: Vec<(&str, Value, &str)> = vec![
        ("a word twice in two cases", json!([{"word": "a"}, {"word": "A", "repo": "o/b"}]), "a word twice"),
        ("a folder twice", json!([{"word": "a"}, {"word": "b"}]), "a folder twice"),
        ("a repository and an author", json!([{"word": "a", "author": "o"}]), "a: a place says repo, or model and author"),
        ("a repository of one part", json!([{"word": "a", "repo": "a"}]), "a: repo must be author/name"),
        ("a folder outside the library", json!([{"word": "a", "variant": ".."}]), "a: a part of the folder is no folder's name"),
        ("no files for the files rule", json!([{"word": "a", "files": null}]), "a: files must list what the folder holds"),
        ("an empty list of files", json!([{"word": "a", "files": []}]), "a: files must be a nonempty list"),
        (
            "a file above its folder",
            json!([{"word": "a", "files": [{"name": "../w.bin"}]}]),
            "a: \"../w.bin\" is no path inside its folder",
        ),
        ("a file from the disk's root", json!([{"word": "a", "files": [{"name": "/w.bin"}]}]), "a: \"/w.bin\" is no path inside"),
        (
            "a file of no bytes",
            json!([{"word": "a", "files": [{"name": "w.bin", "bytes": 0}]}]),
            "a: w.bin: bytes must be a positive",
        ),
        ("a file twice", json!([{"word": "a", "files": [{"name": "w"}, {"name": "w"}]}]), "a: a file twice in one folder"),
        (
            "a companion of no files",
            json!([{"word": "a", "companions": [{"repo": "o/c", "variant": "v"}]}]),
            "a: a companion: files must",
        ),
    ];
    for (say, change, refusal) in rows {
        let mut table = least("files");
        let base = table["rows"][0].clone();
        table["rows"] = json!(
            change
                .as_array()
                .unwrap()
                .iter()
                .map(|row| {
                    let mut whole = base.clone();
                    for (key, value) in row.as_object().unwrap() {
                        if value.is_null() {
                            whole.as_object_mut().unwrap().remove(key);
                        } else {
                            whole[key] = value.clone();
                        }
                    }
                    whole
                })
                .collect::<Vec<_>>()
        );
        let said = read(&table).err().unwrap_or_else(|| panic!("{say}: read"));
        assert!(said.starts_with(refusal), "{say}: {said}");
    }
}

/// A rule with no list would call any folder whole: each rule's lists are said, nonempty.
#[test]
fn a_rule_without_its_lists_is_refused() {
    for (rule, key) in
        [("ctranslate2", "required"), ("ctranslate2", "vocabulary"), ("transformers", "tokenizer"), ("transformers", "weights")]
    {
        let mut table = least(rule);
        table.as_object_mut().unwrap().remove(key);
        assert_eq!(read(&table).err().unwrap(), format!("the rule {rule} reads {key}: a nonempty list"));
    }
    for rule in ["ctranslate2", "transformers", "files"] {
        assert!(read(&least(rule)).is_ok(), "the least table of {rule} reads");
    }
}
