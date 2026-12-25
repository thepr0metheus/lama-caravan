//! What the owner keeps on each model, whatever its quants. Keyed by the model's folder: the first folder of its path.

use crate::domain::runner::RunnerRegistry;
use crate::store::topology::Topology;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// The comments on the models, one reading of the section that holds them.
pub struct ModelNotes<'section> {
    section: &'section mut Map<String, Value>,
    limit: usize,
}

impl<'section> ModelNotes<'section> {
    /// An owner note's limit, the model's comment and the engine's note alike (issue #52).
    pub const LIMIT: usize = 1000;
    const ROOT: &'static str = "(root)";
    const NAME_LIMIT: usize = 255;

    /// A reading of `section`.
    pub fn new(section: &'section mut Map<String, Value>, limit: usize) -> Self {
        Self { section, limit }
    }

    /// The model a path lies in, or "" when it names none.
    pub fn model_of(path: &str, models_root: &str) -> String {
        let path = Coerce::strip(path);
        let rest = if path.starts_with('/') {
            let root = models_root.trim_end_matches('/');
            let tail = path.strip_prefix(&format!("{root}/")).filter(|_| !root.is_empty());
            let Some(tail) = tail else {
                return String::new();
            };
            tail
        } else {
            path
        };
        let parts: Vec<&str> = rest.split('/').filter(|part| !part.is_empty()).collect();
        if parts.len() > 1 && !parts.contains(&"..") {
            parts.first().map_or_else(String::new, |first| (*first).to_string())
        } else {
            String::new()
        }
    }

    /// `model` as a folder of the list names it, or a refusal.
    pub fn named(model: &str) -> Result<String, AppError> {
        let model = Coerce::strip(model);
        let bad = model.is_empty()
            || model == Self::ROOT
            || model.chars().count() > Self::NAME_LIMIT
            || model.contains('/')
            || model.contains('\\')
            || model.chars().any(|letter| (letter as u32) < 32);
        if bad {
            return Err(AppError::new("model must be the name of a folder of the models list"));
        }
        Ok(model.to_string())
    }

    /// Every comment that has words, by model folder.
    pub fn all(&self) -> Map<String, Value> {
        self.section
            .iter()
            .filter_map(|(model, text)| text.as_str().map(|text| (model.clone(), Coerce::strip(text).to_string())))
            .filter(|(_, text)| !text.is_empty())
            .map(|(model, text)| (model, json!(text)))
            .collect()
    }

    /// Keeps `text` as the comment on `model`; no words take it away.
    pub fn set(&mut self, model: &str, text: &str) -> Result<String, AppError> {
        let model = Self::named(model)?;
        let text = Self::cleaned(text, self.limit)?;
        if text.is_empty() {
            self.section.shift_remove(&model);
        } else {
            self.section.insert(model, json!(text));
        }
        Ok(text)
    }

    /// An owner note's one reading rule: line ends normalised, edges stripped, bounded; "" is no note. Every store of an owner's text
    /// reads it here (issue #52: the engine's note joins the model's comment), so the two cannot drift apart.
    pub fn cleaned(text: &str, limit: usize) -> Result<String, AppError> {
        let normal = text.replace("\r\n", "\n").replace('\r', "\n");
        let text = Coerce::strip(&normal);
        let length = text.chars().count();
        if length > limit {
            return Err(AppError::new(format!("a comment is at most {} characters, this one has {length}", limit)));
        }
        Ok(text.to_string())
    }

    /// The comment of the model each cell runs, by the cell's key.
    pub fn for_cells(&self, refs: &[(String, String)], models_root: &str) -> Map<String, Value> {
        let notes = self.all();
        refs.iter()
            .filter_map(|(key, path)| notes.get(&Self::model_of(path, models_root)).map(|note| (key.clone(), note.clone())))
            .collect()
    }
}

/// The owner's texts on a model, one reading of its section each.
pub struct ModelFields;

impl ModelFields {
    /// Field, section, its limit, the answer's key.
    const TABLE: [(&'static str, &'static str, usize, &'static str); 3] = [
        ("note", "modelNotes", ModelNotes::LIMIT, "notes"),
        ("params", "modelParams", 4000, "params"),
        ("comment", "modelComments", ModelNotes::LIMIT, "comments"),
    ];

    /// A field's reading, or a refusal.
    pub fn of<'doc>(topology: &'doc mut Topology<'_>, field: &str) -> Result<ModelNotes<'doc>, AppError> {
        let Some((_, section, limit, _)) = Self::TABLE.iter().find(|(name, ..)| *name == field) else {
            return Err(AppError::new("field must be one of note, params, comment"));
        };
        Ok(ModelNotes::new(topology.named(section), *limit))
    }

    /// What the page reads.
    pub fn answer(topology: &mut Topology<'_>) -> Value {
        let mut out = Map::new();
        for (_, section, limit, key) in Self::TABLE {
            out.insert(key.to_string(), Value::Object(ModelNotes::new(topology.named(section), limit).all()));
        }
        let limits: Map<String, Value> =
            Self::TABLE.iter().map(|(field, _, limit, _)| ((*field).to_string(), json!(limit))).collect();
        out.insert("limits".to_string(), Value::Object(limits));
        Value::Object(out)
    }
}

/// The owner's like or dislike of each model, one for all its quants, and counted (issue #180, the owner,
/// 2026-11-23: "можно ставить несколько лайков и дизлайков и чтобы было бы видно «×2»"). A model carries how
/// many times its like was pressed minus how many times its dislike was, so the two kinds are ONE number and
/// not two tallies — his own examples: two presses of the like are `2`, one press of the dislike after them is
/// `1`, ten presses of the dislike are `-10` and two presses of the like after those are `-8`. The sign says
/// which kind stands on the model, its size how deep; a model with no presses has no key at all.
pub struct ModelRatings<'section> {
    section: &'section mut Map<String, Value>,
}

impl<'section> ModelRatings<'section> {
    /// The kinds a press comes in, and what one press does to the model's number.
    const PRESSES: [(&'static str, i64); 2] = [("like", 1), ("dislike", -1)];

    /// A reading of `section`.
    pub fn new(section: &'section mut Map<String, Value>) -> Self {
        Self { section }
    }

    /// Every mark, by model folder: how many more times the like was pressed than the dislike. Presses that balanced to
    /// nothing, and a value this caravan reads as no presses, are no mark, and none of them is sent to the board.
    pub fn all(&self) -> Map<String, Value> {
        self.section
            .iter()
            .filter_map(|(model, kept)| match Self::presses_of(Some(kept)) {
                0 => None,
                presses => Some((model.clone(), json!(presses))),
            })
            .collect()
    }

    /// One press of `kind` on `model`, and the mark it leaves. The presses are counted here and not guessed by
    /// the page that drew the button: two pages of one model, each pressing once a minute after reading the
    /// same map, are two presses, and a page answering with its own sum would lose one.
    pub fn press(&mut self, model: &str, kind: &str) -> Result<i64, AppError> {
        let model = ModelNotes::named(model)?;
        let Some(&(_, step)) = Self::PRESSES.iter().find(|(word, _)| *word == kind) else {
            return Err(AppError::new("rating must be like or dislike"));
        };
        let after = self.presses(&model) + step;
        if after == 0 {
            self.section.shift_remove(&model);
        } else {
            self.section.insert(model, json!(after));
        }
        Ok(after)
    }

    /// How many times the like was pressed more than the dislike, as this section keeps it.
    pub fn presses(&self, model: &str) -> i64 {
        Self::presses_of(self.section.get(model))
    }

    /// What the section holds for a model, read as presses (issue #180): a number is how often the model was pressed;
    /// the word `like` or `dislike` an older caravan left (the owner, 2026-10-31: one mark, no counting) is ONE press of
    /// its kind, so a mark made before the counting is neither lost nor doubled — and the press that comes after it
    /// replaces the word with the number it leaves. A value that is neither a number nor such a word is no presses:
    /// no mark, and no zero invented for it. Where nothing is kept, nothing was pressed.
    fn presses_of(kept: Option<&Value>) -> i64 {
        match kept {
            // absent-ok: a word this caravan never wrote is no presses, and no mark of its own
            Some(Value::String(word)) => Self::word_press(word),
            // absent-ok: a value that is no whole number — a text, a part of a number — is no presses
            Some(kept) => kept.as_i64().unwrap_or(0),
            None => 0,
        }
    }

    /// A word an older caravan kept as the presses it says: `like` one, `dislike` minus one.
    fn word_press(word: &str) -> i64 {
        // absent-ok: a word of no kind the caravan counts is no presses
        Self::PRESSES.iter().find(|(kind, _)| *kind == word).map_or(0, |&(_, step)| step)
    }
}

/// The engines the owner marked a model for, one set for all its quants (issue #23: "на каком движке я пометку делал, на каком её лучше
/// запускать"). The ids are the runner registry's own, so a mark names only an engine the caravan can start; the registry is read here,
/// never copied.
pub struct ModelEngines<'section, 'runners> {
    section: &'section mut Map<String, Value>,
    runners: &'runners RunnerRegistry,
}

impl<'section, 'runners> ModelEngines<'section, 'runners> {
    /// A reading of `section`, held to the ids of `runners`.
    pub fn new(section: &'section mut Map<String, Value>, runners: &'runners RunnerRegistry) -> Self {
        Self { section, runners }
    }

    /// Whether a stored value is a mark: a set of ids the registry names, none of them empty. A mark left naming a runner the registry
    /// no longer has is no mark, as a rating that is neither like nor dislike is none.
    fn kept(&self, value: &Value) -> bool {
        value.as_array().is_some_and(|list| {
            !list.is_empty() && list.iter().all(|id| id.as_str().is_some_and(|word| self.runners.knows(word)))
        })
    }

    /// Every mark, by model folder.
    pub fn all(&self) -> Map<String, Value> {
        self.section
            .iter()
            .filter(|(_, engines)| self.kept(engines))
            .map(|(model, engines)| (model.clone(), engines.clone()))
            .collect()
    }

    /// Keeps `engines` on `model`; an empty set takes it away. The ids are stripped and lower-cased as the registry reads them, deduped
    /// in the order given; an id the registry does not name refuses the whole set rather than keeping the part it knows. The count needs
    /// no limit of its own: deduped ids of the registry are at most one a runner.
    pub fn set(&mut self, model: &str, engines: Option<&Value>) -> Result<Value, AppError> {
        let model = ModelNotes::named(model)?;
        let list: &[Value] = match engines {
            Some(Value::Array(list)) => list,
            None | Some(Value::Null) => &[],
            Some(_) => return Err(AppError::new("engines must be a list of the registry's runner ids, or empty")),
        };
        let mut ids: Vec<String> = Vec::new();
        for id in list {
            let Some(word) = id.as_str() else {
                return Err(AppError::new("engines must be a list of the registry's runner ids, or empty"));
            };
            let word = Coerce::strip(word).to_lowercase();
            if !self.runners.knows(&word) {
                return Err(AppError::new(format!("engines must be runner ids of the registry; {word:?} is not one")));
            }
            if !ids.contains(&word) {
                ids.push(word);
            }
        }
        if ids.is_empty() {
            self.section.shift_remove(&model);
        } else {
            self.section.insert(model, json!(ids));
        }
        Ok(json!(ids))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_names_its_model() {
        assert_eq!(ModelNotes::model_of("Qwen/a/b.gguf", ""), "Qwen");
        assert_eq!(ModelNotes::model_of("b.gguf", ""), "");
        assert_eq!(ModelNotes::model_of("../a/b.gguf", ""), "");
        assert_eq!(ModelNotes::model_of("/m/Qwen/b.gguf", "/m/"), "Qwen");
        assert_eq!(ModelNotes::model_of("/x/Qwen/b.gguf", "/m"), "");
    }

    #[test]
    fn a_comment_is_kept_and_taken_away() {
        let mut section = Map::new();
        let mut notes = ModelNotes::new(&mut section, 5);
        assert_eq!(notes.set("m", " a\r\nb ").unwrap(), "a\nb");
        assert_eq!(notes.all().get("m"), Some(&json!("a\nb")));
        assert!(notes.set("m", "123456").unwrap_err().message.contains("this one has 6"));
        assert_eq!(notes.set("m", " ").unwrap(), "");
        assert!(notes.all().is_empty());
        assert!(notes.set("a/b", "x").is_err());
        assert!(notes.set("(root)", "x").is_err());
    }

    #[test]
    fn the_note_rule_is_one_for_every_owner_text() {
        assert_eq!(ModelNotes::cleaned(" a\r\nb\rc ", 10).unwrap(), "a\nb\nc");
        assert_eq!(ModelNotes::cleaned("   ", 10).unwrap(), "");
        assert!(ModelNotes::cleaned("123456", 5).unwrap_err().message.contains("this one has 6"));
    }

    #[test]
    fn a_mark_counts_the_presses() {
        let mut section = Map::new();
        let mut ratings = ModelRatings::new(&mut section);
        // The owner's own examples (issue #180).
        assert_eq!(ratings.press("m", "like").unwrap(), 1);
        assert_eq!(ratings.press("m", "like").unwrap(), 2);
        assert_eq!(ratings.press("m", "dislike").unwrap(), 1);
        assert_eq!(ratings.all(), Map::from_iter([("m".to_string(), json!(1))]));
        for _ in 0..10 {
            ratings.press("m", "dislike").unwrap();
        }
        assert_eq!(ratings.presses("m"), -9);
        ratings.press("m", "like").unwrap();
        assert_eq!(ratings.press("m", "like").unwrap(), -7);
        // Balancing to nothing is no mark: no key, not a zero standing for none.
        for _ in 0..6 {
            ratings.press("m", "like").unwrap();
        }
        assert_eq!(ratings.press("m", "like").unwrap(), 0);
        assert!(ratings.all().is_empty());
        assert!(!ratings.section.contains_key("m"));
        assert_eq!(ratings.press("m", "love").unwrap_err().message, "rating must be like or dislike");
        assert!(ratings.press("", "like").is_err());
    }

    /// A mark made before the counting (issue #180) is the word `like` or `dislike`, kept by the model's folder since
    /// 2026-10-31. It is read as ONE press of its kind: the owner's mark is neither lost nor doubled, and the next press
    /// writes the number it leaves in place of the word. No store pass is needed, so nothing is rewritten under a board
    /// that has not asked for anything.
    #[test]
    fn an_older_mark_of_a_word_reads_as_one_press() {
        let mut section = Map::from_iter([
            ("like-model".to_string(), json!("like")),
            ("dislike-model".to_string(), json!("dislike")),
            ("counted".to_string(), json!(-3)),
            ("balanced".to_string(), json!(0)),
            ("nonsense".to_string(), json!("love")),
            ("loose".to_string(), json!(null)),
            ("half".to_string(), json!(1.5)),
        ]);
        let mut ratings = ModelRatings::new(&mut section);
        assert_eq!(ratings.presses("like-model"), 1, "a word the older caravan wrote is one press of its kind");
        assert_eq!(ratings.presses("dislike-model"), -1);
        assert_eq!(ratings.presses("counted"), -3, "a number the presses left stands as it is");
        assert_eq!(ratings.presses("balanced"), 0, "presses that balanced are no mark");
        assert_eq!(ratings.presses("nonsense"), 0, "a word of no kind is no presses");
        assert_eq!(ratings.presses("half"), 0, "a part of a number is no presses");
        assert_eq!(ratings.presses("never-kept"), 0, "where nothing is kept, nothing was pressed");
        // The board is told the marks, not the words: what it reads since the counting is a number.
        assert_eq!(
            ratings.all(),
            Map::from_iter([
                ("like-model".to_string(), json!(1)),
                ("dislike-model".to_string(), json!(-1)),
                ("counted".to_string(), json!(-3)),
            ])
        );
        // The press after a word's mark moves the one number and replaces the word with it.
        assert_eq!(ratings.press("like-model", "dislike").unwrap(), 0);
        assert_eq!(ratings.presses("like-model"), 0, "balanced: the word is gone, and no mark stands");
        assert_eq!(ratings.press("dislike-model", "dislike").unwrap(), -2);
        assert_eq!(section["dislike-model"], json!(-2), "the word became the number the presses left");
    }

    fn registry() -> RunnerRegistry {
        RunnerRegistry::new(&crate::domain::runner::RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap()
    }

    #[test]
    fn engines_are_kept_as_a_set_of_the_registrys_ids() {
        let runners = registry();
        let mut section = Map::new();
        let mut engines = ModelEngines::new(&mut section, &runners);
        assert_eq!(engines.set("m", Some(&json!(["llama-server", "vllm"]))).unwrap(), json!(["llama-server", "vllm"]));
        assert_eq!(engines.all().get("m"), Some(&json!(["llama-server", "vllm"])));
        // The registry's own reading of an id: stripped and lower-cased, and a repeat is one mark, not two.
        assert_eq!(engines.set("m", Some(&json!([" VLLM ", "llama-server", "vllm"]))).unwrap(), json!(["vllm", "llama-server"]));
        assert_eq!(engines.all().get("m"), Some(&json!(["vllm", "llama-server"])));
        // Every runner of the registry at once: the count is bounded by the registry, not by a number of its own.
        let all: Vec<&str> = runners.all().map(|runner| runner.row().id).collect();
        assert_eq!(engines.set("m", Some(&json!(all))).unwrap(), json!(all));
        assert_eq!(engines.all().get("m").and_then(Value::as_array).map(Vec::len), Some(all.len()));
    }

    #[test]
    fn an_unknown_engine_refuses_the_whole_set() {
        let runners = registry();
        let mut section = Map::new();
        let mut engines = ModelEngines::new(&mut section, &runners);
        assert!(engines.set("m", Some(&json!(["llama-server", "nope"]))).is_err());
        assert!(engines.all().is_empty(), "a refused set keeps nothing, not the part it knew");
        assert!(engines.set("m", Some(&json!([1]))).is_err());
        assert!(engines.set("m", Some(&json!("llama-server"))).is_err());
        assert!(engines.set("a/b", Some(&json!(["vllm"]))).is_err());
        // A mark left naming a runner the registry no longer has is no mark.
        let mut stored = Map::new();
        stored.insert("gone".to_string(), json!(["llama-server", "a-runner-left"]));
        stored.insert("kept".to_string(), json!(["llama-server"]));
        let engines = ModelEngines::new(&mut stored, &runners);
        assert!(engines.all().get("gone").is_none());
        assert_eq!(engines.all().get("kept"), Some(&json!(["llama-server"])));
    }

    #[test]
    fn an_empty_set_of_engines_takes_the_mark_away() {
        let runners = registry();
        let mut section = Map::new();
        let mut engines = ModelEngines::new(&mut section, &runners);
        engines.set("m", Some(&json!(["vllm"]))).unwrap();
        assert_eq!(engines.set("m", Some(&json!([]))).unwrap(), json!([]));
        assert!(engines.all().is_empty());
        engines.set("m", Some(&json!(["vllm"]))).unwrap();
        assert_eq!(engines.set("m", None).unwrap(), json!([]));
        assert!(engines.all().is_empty());
    }
}
