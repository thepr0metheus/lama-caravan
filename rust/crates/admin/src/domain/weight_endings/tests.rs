#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::WeightEndings;
use crate::domain::at_start::ToldAtStart;
use crate::domain::author::Author;
use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
use crate::store::admin::AdminStore;
use crate::store::base::Document;
use rules::Coerce;
use serde_json::{Map, Value, json};

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
}

fn empty() -> Document {
    Map::new()
}

/// `POST /api/weight-endings/save` of a whole list, by the operator's own account.
fn save(doc: &mut Document, runners: &RunnerRegistry, endings: Value) -> Result<Value, rules::AppError> {
    WeightEndings::save(doc, runners, &json!({"endings": endings}), &Author::Operator("owner"), 1_780_000_000)
}

/// Issue #722: a word is read once, on the server, so the page and the agent's route cannot accept different things. Its one leading dot
/// and its spaces are off, its letters are small, a word said twice is one. Only the nonsense no rule can read is refused.
#[test]
fn a_word_is_read_once_and_only_nonsense_is_refused() {
    let runners = registry();
    let mut doc = empty();
    let got = save(&mut doc, &runners, json!([".Strata", " STRATA ", "pack", "pack"])).unwrap();
    assert_eq!(got["endings"], json!(["strata", "pack"]), "read once: the dot off, the letters small, a word twice is one");
    for nonsense in [
        "",
        ".",
        "..",
        "..strata",
        " ",
        "*",
        "a/b",
        "strata.txt",
        "strata file",
        "двоим",
        "waytoolongforanending",
        "12345678901234567",
    ] {
        let refused = save(&mut doc, &runners, json!([nonsense])).unwrap_err();
        assert_eq!(refused.status, 400, "negative: {nonsense:?} is no ending");
        assert_eq!(refused.said.as_ref().unwrap().key, "weightEndingsWord", "and the page says it by one key");
    }
    assert_eq!(save(&mut doc, &runners, Value::Null).unwrap_err().message, "endings must be a list of words");
    assert_eq!(save(&mut doc, &runners, json!("strata")).unwrap_err().message, "endings must be a list of words");
    assert_eq!(save(&mut doc, &runners, json!(["strata", 7])).unwrap_err().message, "each ending must be a word");
    let full: Vec<String> = (0..21).map(|number| format!("f{number}")).collect();
    let too_many = save(&mut doc, &runners, json!(full)).unwrap_err();
    assert_eq!(too_many.message, "at most 20 endings, 21 were sent");
    let said = too_many.said.as_ref().unwrap();
    assert_eq!(said.key, "weightEndingsMost", "and the page says the limit in the reader's language, not in English");
    assert_eq!(said.params["most"], "20", "the limit is a param of those words, not a word of them");
    assert_eq!(said.params["count"], "21", "and so is how many rows came");
    assert_eq!(got["endings"], json!(["strata", "pack"]), "negative: a refusal changed nothing");
}

/// Issue #722: what the owner decided — any ending is added, none is refused by what it means, and a word that already means something
/// is answered with a warning that says what begins to count as a model. The warning never keeps the list from being saved.
#[test]
fn a_word_that_already_means_something_is_saved_all_the_same_and_warned_of() {
    let runners = registry();
    let mut doc = empty();
    let asked = json!(["strata", "gguf", "safetensors", "basalt", "onnx", "md", "json", "tile"]);
    let got = save(&mut doc, &runners, asked).unwrap();
    assert_eq!(got["ok"], json!(true), "negative: a warning is no refusal");
    assert_eq!(
        got["endings"],
        json!(["strata", "gguf", "safetensors", "basalt", "onnx", "md", "json", "tile"]),
        "every word of the list is kept, the warned ones among them"
    );
    let warned = |word: &str| got["warnings"].as_array().unwrap().iter().find(|row| row["word"] == word);
    assert!(warned("strata").is_none(), "negative: an ending the caravan did not know needs no warning");
    assert!(warned("tile").is_none(), "negative: nor one nobody else declared");
    assert_eq!(warned("gguf").unwrap()["code"], json!("own"));
    assert_eq!(warned("safetensors").unwrap()["code"], json!("folder"));
    assert_eq!(
        warned("basalt").unwrap()["code"],
        "package",
        "a package declares it: the word going back leaves the format in the rule"
    );
    assert_eq!(warned("onnx").unwrap()["code"], "framework");
    assert_eq!(warned("md").unwrap()["code"], "service");
    assert_eq!(warned("json").unwrap()["code"], "beside");
    for row in got["warnings"].as_array().unwrap() {
        assert!(Coerce::truthy(row.get("says")), "every warning says its words: {row}");
    }
    assert_eq!(
        got["formats"],
        json!([".gguf", ".basalt", ".strata", ".onnx", ".md", ".json", ".tile"]),
        "the rule the caravan counts by now, its own first — `gguf` and `safetensors` stay in the field and add nothing to the rule"
    );
}

/// Issue #722: `gguf` and `safetensors` are safe to keep in the field, whatever the rule reads them as: GGUF is the library's own format
/// before any word is said, and a checkpoint's shards stay one model per folder, never one model a file.
#[test]
fn the_library_s_own_words_change_nothing_whatever_the_field_holds() {
    let runners = registry();
    let mut doc = empty();
    let before = runners.weight_formats();
    save(&mut doc, &runners, json!(["gguf", "safetensors"])).unwrap();
    let formats = runners.weight_formats();
    assert_eq!(formats, before, "negative: neither word adds an ending to the rule");
    assert_eq!(
        WeightEndings::answer(&doc, &runners)["endings"],
        json!(["gguf", "safetensors"]),
        "and both stay in the field, where the operator sees them and takes them back"
    );
    assert_eq!(formats.of_name("m/model.gguf"), Some("gguf"), "GGUF was the library's own before the field existed");
    assert_eq!(formats.of_name("m/model.safetensors"), None, "and a checkpoint's shard is no model of one file");
    assert_eq!(formats.endings(), [".gguf", ".basalt"], "negative: the two words changed nothing in what a walk looks for");
}

/// Issue #722: the list outlives a restart — the same file opened again gives the same rule — and an empty list is exactly the rule of
/// before: a word told to the registry and taken back leaves the registry as it was.
#[test]
fn the_list_outlives_the_restart_and_an_empty_list_is_the_rule_of_before() {
    let folder = crate::tests::TestFolder::new("weight-endings-restart");
    let path = folder.path.join("admin.json");
    let runners = registry();
    let first = AdminStore::open(path.clone(), 600, &runners, "20261217-120000");
    first.saving(|doc| save(doc, &runners, json!(["strata"]))).unwrap();
    WeightEndings::tell(&first.read(|doc| doc.clone()), &runners);
    assert_eq!(runners.weight_formats().of_name("m/Hy4.strata"), Some("strata"), "the controller running now counts it");
    first.save_if_touched();
    drop(first);
    let again = AdminStore::open(path.clone(), 600, &runners, "20261217-130000");
    let words = again.read(WeightEndings::stored);
    assert_eq!(words, ["strata"], "the same file, read again, keeps the word");
    let runners = registry();
    ToldAtStart::of(&again, &runners).read();
    assert_eq!(
        runners.weight_formats().of_name("m/Hy4.strata"),
        Some("strata"),
        "and the controller's start tells a new registry"
    );
    again.saving(|doc| save(doc, &runners, json!([]))).unwrap();
    ToldAtStart::of(&again, &runners).read();
    assert_eq!(runners.weight_formats().of_name("m/Hy4.strata"), None, "negative: the word back is out of the rule");
}

/// The person or the agent who saved the list is kept with it, in the one shape the caravan says who did a thing (#390), and the page
/// reads it without asking again.
#[test]
fn who_saved_the_list_and_when_is_kept_with_it() {
    let runners = registry();
    let mut doc = empty();
    let answer = WeightEndings::save(
        &mut doc,
        &runners,
        &json!({"endings": ["strata"]}),
        &Author::Agent { id: "a1", name: "Codex" },
        1_780_000_000,
    )
    .unwrap();
    assert_eq!(answer["changed"], json!({"kind": "agent", "agentId": "a1", "name": "Codex", "at": 1_780_000_000}));
    assert_eq!(
        WeightEndings::answer(&doc, &runners)["changed"],
        answer["changed"],
        "the same words on a look, not a second answer"
    );
    let before = empty();
    assert_eq!(
        WeightEndings::answer(&before, &runners)["changed"],
        Value::Null,
        "negative: a caravan that never saved the field has no one who did"
    );
    assert_eq!(WeightEndings::answer(&before, &runners)["endings"], json!([]), "and no words yet");
}

/// A section of a shape this code never writes gives no words: the field says the list is empty, as it did before the file was read,
/// rather than a page that cannot be drawn. A row that is no word goes on its own; the words beside it stay.
#[test]
fn a_section_of_another_shape_gives_no_words() {
    let runners = registry();
    for said in [json!("strata"), json!({"words": "strata"}), json!({"other": []})] {
        let mut doc = empty();
        doc.insert(WeightEndings::KEY.to_string(), said.clone());
        assert_eq!(WeightEndings::stored(&doc), Vec::<String>::new(), "negative: {said} gives no words");
    }
    let mut doc = empty();
    doc.insert(WeightEndings::KEY.to_string(), json!({"words": [7, "md"]}));
    assert_eq!(WeightEndings::stored(&doc), ["md"], "a row that is no word goes, the words beside it stay");
    WeightEndings::tell(&doc, &runners);
    assert_eq!(runners.weight_formats().of_name("m/README.md"), Some("md"), "and what is kept is what the rule counts by");
}
