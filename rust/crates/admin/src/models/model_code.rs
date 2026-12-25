//! Whether a checkpoint loads with its own Python code, read from every file `transformers` looks in for `auto_map` (issue #172).
//!
//! Issue #154 started asking this question of one file: a model's `config.json` names the classes of its own code under `auto_map`, and vLLM
//! refuses such a model — «contains custom code which must be executed to correctly load the model» — unless the assembly trusts it
//! (`domain::own_code`). That was true of the models found that day and wrong of the ones found since: the classes are named wherever the
//! model's author put them, and `transformers` reads `auto_map` from the tokenizer's config and from the processor's files as well as from the
//! model's own. openbmb/MiniCPM-o-4_5 names `AutoProcessor` in `preprocessor_config.json`: the caravan said «no code of its own», the start
//! went ahead, and vLLM refused it the way #154 described — the reason visible only in the cell's log.
//!
//! So the question is asked of all of them, and answered three ways, the third said out loud: the model needs its own code; it names none; or
//! nobody knows. The last is not the second, and a start is never refused on a guess (`domain::own_code::OwnCode::refused`).
//!
//! What the files of a folder answered is kept by what they looked like together, so a folder is read once, and a change in any of them — a
//! model updated under the same name, a download that has not brought the tokenizer's file yet — is seen. `contract/model_code.json` is the
//! table of cases: the reading here runs by it, and so does the start's rule, which is why the two never disagree.

use super::checkpoints::ModelCheckpoints;
use crate::app::App;
use plumbing::Log;
use rules::Coerce;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

/// One file `transformers` reads `auto_map` from.
pub struct Looked {
    /// Its name in the checkpoint's folder.
    pub name: &'static str,
    /// Whether a checkpoint has it at all: every model of `transformers` has a `config.json`, while the tokenizer's and the processor's files
    /// belong to a model that has a tokenizer or a processor.
    pub required: bool,
}

/// What one file that could name the model's own code answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Said {
    /// Not there.
    Absent,
    /// Read, and its `auto_map` names classes of the model's own code.
    Names,
    /// Read, and its `auto_map` names none.
    Quiet,
    /// There and not read: no bytes to be had, bigger than a config is ever, or no JSON. Not known.
    Unread,
}

impl Said {
    /// What this file says of the model's need of its own code: `Some(true)` it names classes, `Some(false)` it was read and names none, none
    /// that it is not known. An optional file that is not there has nothing to name and says none; a file a model cannot do without is missing,
    /// and a model whose `config.json` has not arrived is a model nobody has looked at — not known, as it was before #172.
    fn need(self, required: bool) -> Option<bool> {
        match self {
            Said::Names => Some(true),
            Said::Quiet => Some(false),
            // absent-ok: an optional file that is not there is a known nothing: transformers looks in the files that are there.
            Said::Absent => (!required).then_some(false),
            Said::Unread => None,
        }
    }
}

/// What the files of a folder looked like: name, time and size of each of `ModelCode::FILES` that is there. A folder looks the same only as long
/// as every one of them does, so a file rewritten or arrived or gone is another look.
type Look = Vec<(String, i64, i64)>;

/// What the files of one folder answered, kept by what they looked like.
#[derive(Default)]
pub struct ModelCodeMemory {
    /// By the folder's path: the look its files gave the last time they were read, and the verdict they came to.
    held: Mutex<HashMap<String, (Look, Option<bool>)>>,
}

/// The question a checkpoint asks its files: does the model load with Python code of its own?
pub struct ModelCode<'app> {
    app: &'app App,
}

impl<'app> ModelCode<'app> {
    /// The files `transformers` reads `auto_map` from, in the order they are asked. The processor of a multimodal model is named in either of
    /// its two files, so both are asked (issue #172).
    pub const FILES: [Looked; 4] = [
        Looked { name: "config.json", required: true },
        Looked { name: "tokenizer_config.json", required: false },
        Looked { name: "preprocessor_config.json", required: false },
        Looked { name: "processor_config.json", required: false },
    ];
    /// What a row of the table of cases writes for a file that is there and was not read.
    pub const UNREAD: &'static str = "unread";

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// What the folder's files say of the model's own code: `Some(true)` — one of them names classes of it; `Some(false)` — every file that
    /// could name them was read and none of them did; none — a file that could name them is there and was not read, or is missing where every
    /// checkpoint has one. The last is not the second: `domain::own_code` refuses nothing on it.
    pub fn need(&self, directory: &Path) -> Option<bool> {
        let look = Self::looked(directory);
        let key = directory.to_string_lossy().into_owned();
        let mut held = self.app.model_code.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, said)) = held.get(&key).filter(|(at, _)| *at == look) {
            return *said;
        }
        let said = Self::ask(Self::FILES.iter().map(|file| Self::read(directory, file).need(file.required)));
        held.insert(key, (look, said));
        said
    }

    /// The same question of the table of cases (`contract/model_code.json`): an entry that is a JSON object is a file that was read and holds
    /// that document, `UNREAD` is a file that is there and was not read, and a name with no entry is a file that is not there.
    pub fn table(files: &Map<String, Value>) -> Option<bool> {
        Self::ask(Self::FILES.iter().map(|file| Self::of_table(files.get(file.name)).need(file.required)))
    }

    /// The verdict over what the files answered: a file that names classes ends the question; a file that was not read keeps it open; and once
    /// every file that could name them has answered, they answer together.
    fn ask(answers: impl Iterator<Item = Option<bool>>) -> Option<bool> {
        let mut unknown = false;
        for one in answers {
            match one {
                Some(true) => return Some(true),
                Some(false) => {}
                None => unknown = true,
            }
        }
        (!unknown).then_some(false)
    }

    /// A row's entry as what the file answered. Only the `auto_map` at the top of a document is read, where `transformers` reads it: a nested
    /// config names nothing to the loader.
    fn of_table(entry: Option<&Value>) -> Said {
        match entry {
            Some(Value::Object(doc)) => {
                if Coerce::truthy(doc.get("auto_map")) {
                    Said::Names
                } else {
                    Said::Quiet
                }
            }
            Some(Value::String(word)) if word == Self::UNREAD => Said::Unread,
            // absent-ok: the table names no such file: the folder has none.
            _ => Said::Absent,
        }
    }

    /// What each of the files looks like now, by name, time and size: the memory's word for «the same folder as last time». A file that is not
    /// there gives no look, so its arriving or leaving changes it.
    fn looked(directory: &Path) -> Look {
        Self::FILES
            .iter()
            .filter_map(|file| {
                let meta = std::fs::metadata(directory.join(file.name)).ok()?;
                Some((file.name.to_string(), meta.mtime(), meta.size() as i64))
            })
            .collect()
    }

    /// Of one file: what it said, that it is there and gives no answer, or that it is not there. A file that cannot be looked at for a reason
    /// other than its absence gives no answer either — a share that will not answer is no evidence of nothing.
    fn read(directory: &Path, file: &Looked) -> Said {
        let at = directory.join(file.name);
        let meta = match std::fs::metadata(&at) {
            Ok(meta) => meta,
            Err(error) if error.kind() == ErrorKind::NotFound => return Said::Absent,
            Err(error) => return Self::no_answer(&at, &error.to_string()),
        };
        if meta.size() as i64 > ModelCheckpoints::CONFIG_MOST_BYTES {
            return Self::no_answer(&at, "bigger than a config is ever");
        }
        match std::fs::read(&at).ok().and_then(|raw| serde_json::from_str::<Value>(&String::from_utf8_lossy(&raw)).ok()) {
            Some(Value::Object(doc)) => {
                if Coerce::truthy(doc.get("auto_map")) {
                    Said::Names
                } else {
                    Said::Quiet
                }
            }
            // absent-ok: a file that gives no document says nothing of its own: what is known of it is that it was not read.
            _ => Self::no_answer(&at, "no JSON"),
        }
    }

    /// A file the folder gave no answer from, said in the log: nobody is told «it names no code» about a model whose files this process could
    /// not read.
    fn no_answer(at: &Path, why: &str) -> Said {
        Log::line(&format!("model code: {} not read ({why})", at.display()));
        Said::Unread
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{TestApp, TestFolder};
    use serde_json::json;

    /// A folder of the test's, holding these files as these bytes.
    fn folder(name: &str, files: &[(&str, &str)]) -> TestFolder {
        let root = TestFolder::new(name);
        for (file, text) in files {
            std::fs::write(root.path.join(file), text).unwrap();
        }
        root
    }

    /// The rule read by the table's words, so a row of `contract/model_code.json` says the same as a folder of the same files.
    fn verdict(files: Value) -> Option<bool> {
        ModelCode::table(files.as_object().unwrap())
    }

    const QUEN: &str = r#"{"model_type": "qwen3"}"#;
    const MINICPMO: &str = r#"{"model_type": "minicpmo"}"#;
    const TOKENIZER: &str = r#"{"auto_map": {"AutoTokenizer": "tokenization_minicpmo_fast.MiniCPMTokenizer"}}"#;
    const PROCESSOR: &str = r#"{"auto_map": {"AutoProcessor": "processing_minicpmo.MiniCPMProcessor"}}"#;

    #[test]
    fn the_own_code_is_named_by_the_file_that_names_it_and_not_by_the_rest() {
        assert_eq!(
            verdict(json!({"config.json": {"model_type": "qwen3"}})),
            Some(false),
            "a config.json that names none: the engine's own code"
        );
        assert_eq!(
            verdict(
                json!({"config.json": {"model_type": "minicpmo"}, "tokenizer_config.json": {"auto_map": {"AutoTokenizer": "x.Y"}}})
            ),
            Some(true),
            "the tokenizer's file names classes the config does not: that is the model's own code, which is what #172 was blind to"
        );
        assert_eq!(
            verdict(json!({"preprocessor_config.json": {"auto_map": {"AutoProcessor": "x.Y"}}, "config.json": {"auto_map": {}}})),
            Some(true),
            "...and so does the processor's file, which is how MiniCPM-o-4_5 escaped #154's check"
        );
        assert_eq!(
            verdict(json!({"processor_config.json": {"auto_map": {"AutoProcessor": "x.Y"}}})),
            Some(true),
            "in either of the two"
        );
        assert_eq!(
            verdict(json!({})),
            None,
            "a folder with no config.json is a model nobody has looked at, whatever else it holds"
        );
        assert_eq!(
            verdict(json!({"config.json": {}})),
            Some(false),
            "an empty config.json and none of the others: every file that could name code was looked at, and none is there"
        );
    }

    #[test]
    fn a_file_that_gives_no_answer_keeps_the_question_open() {
        let open = json!({"config.json": {"model_type": "qwen3"}, "tokenizer_config.json": ModelCode::UNREAD});
        assert_eq!(
            verdict(open),
            None,
            "the config names none and the tokenizer's file is there unread: not known, and nothing is refused on it"
        );
        assert_eq!(
            verdict(json!({"config.json": {"auto_map": {"AutoConfig": "x.Y"}}, "processor_config.json": ModelCode::UNREAD})),
            Some(true),
            "a file that named classes answers before an unread one can keep the question open"
        );
        assert_eq!(
            verdict(json!({"tokenizer_config.json": ModelCode::UNREAD})),
            None,
            "a folder with no config.json is a model nobody has looked at, unreadable or not"
        );
        assert_eq!(verdict(json!({"config.json": {"auto_map": null}})), Some(false), "an auto_map of null names no code");
        assert_eq!(
            verdict(json!({"config.json": {"text_config": {"auto_map": {"AutoConfig": "x.Y"}}}})),
            Some(false),
            "only the auto_map at the top of the file is read, where transformers reads it"
        );
    }

    #[test]
    fn a_folder_is_read_once_and_a_file_changed_under_it_is_seen() {
        let root = folder("model-code-cache", &[("config.json", QUEN), ("tokenizer_config.json", QUEN)]);
        let app = TestApp::over(&root.path, &[]);
        let code = ModelCode::of(&app);
        let at = root.path.as_path();
        assert_eq!(code.need(at), Some(false), "neither file names classes");
        std::fs::write(root.path.join("tokenizer_config.json"), TOKENIZER).unwrap();
        assert_eq!(code.need(at), Some(true), "the same folder, its tokenizer's file changed under it: read again");
        std::fs::write(root.path.join("preprocessor_config.json"), "{not json").unwrap();
        assert_eq!(code.need(at), Some(true), "a question already answered is not reopened by a third file giving no answer");
        std::fs::remove_file(root.path.join("tokenizer_config.json")).unwrap();
        std::fs::write(root.path.join("preprocessor_config.json"), PROCESSOR).unwrap();
        assert_eq!(
            code.need(at),
            Some(true),
            "and a file that names code in the last of the four is heard whatever the others said"
        );
        std::fs::remove_file(root.path.join("preprocessor_config.json")).unwrap();
        assert_eq!(code.need(at), Some(false), "a file that left the folder is seen too: nothing names code now");
        std::fs::remove_file(root.path.join("config.json")).unwrap();
        assert_eq!(code.need(at), None, "and a folder left without its config.json is a model nobody has looked at");
    }

    #[test]
    fn a_file_of_no_document_is_not_read_as_naming_nothing() {
        let root = folder("model-code-unread", &[("config.json", QUEN), ("tokenizer_config.json", "[1, 2]")]);
        let app = TestApp::over(&root.path, &[]);
        assert_eq!(
            ModelCode::of(&app).need(root.path.as_path()),
            None,
            "a tokenizer's file that is no JSON says nothing of its own, and the config's quiet is not an answer to the whole question"
        );
    }

    #[test]
    fn the_files_are_the_checkpoints_own_and_are_asked_in_one_order() {
        let root = folder("model-code-files", &[("config.json", MINICPMO)]);
        std::fs::create_dir_all(root.path.join("snapshots")).unwrap();
        std::fs::write(root.path.join("snapshots/tokenizer_config.json"), TOKENIZER).unwrap();
        let app = TestApp::over(&root.path, &[]);
        assert_eq!(
            ModelCode::of(&app).need(root.path.as_path()),
            Some(false),
            "a file of a subfolder is not this checkpoint's tokenizer's file"
        );
        let names: Vec<&str> = ModelCode::FILES.iter().map(|file| file.name).collect();
        assert_eq!(names, ["config.json", "tokenizer_config.json", "preprocessor_config.json", "processor_config.json"]);
        assert_eq!(
            ModelCode::FILES.first().map(|file| file.required),
            Some(true),
            "every model of transformers has a config.json"
        );
        assert!(
            ModelCode::FILES.iter().skip(1).all(|file| !file.required),
            "a model of a language alone has no tokenizer's nor processor's file, so its absence says none and keeps nothing open"
        );
    }
}
