//! The weight endings the operator adds (`weightEndings` in `admin.json`, issue #722): the words of the files the caravan is to count as
//! weights of one file, beside GGUF and the formats the engine packages declare. One list for the whole caravan — every library, every
//! machine, every page — and one place where it is kept: `RunnerRegistry::weight_formats` is told these words and gathers them with the
//! packages', so the page of downloads, the library walks, the child that looks inside a store and a scout all read the same rule (#169
//! is the price of keeping a second copy of a rule).
//!
//! The owner, 2026-12-17: any ending may be written, and the caravan does not refuse one by what it means. A word that already means
//! something — a weight the caravan already counts, an ending of another program, a paper a repository keeps beside its weights, a format
//! a package declares — is saved all the same and answered with a warning: files of that ending in every library and on every machine
//! begin to count as models, and the same field takes the word back. A refusal stays for the nonsense a rule cannot read: nothing, one
//! dot, a slash, a word too long or one made of characters that are not letters and digits.
//!
//! A word is read once, here: its leading dot is taken off, its letters are made small, a word said twice is one. The page and the agent's
//! route are answered by the same code, so neither can keep a list of what the other accepts.

use super::author::Author;
use super::runner::RunnerRegistry;
use crate::models::hf::HubBrowser;
use crate::store::base::Document;
use rules::{AppError, Coerce, WeightFormats};
use serde_json::{Value, json};

/// The operator's endings.
pub struct WeightEndings;

impl WeightEndings {
    /// The section of `admin.json`.
    pub const KEY: &'static str = "weightEndings";
    /// How many words the field holds: enough for the formats a fleet meets, few enough that the list is one screen.
    pub(crate) const MOST: usize = 20;
    /// How long one word is: `strata`, `msgpack`, `safetensors` — longer is a name, not an ending.
    const LONGEST: usize = 16;
    /// The endings every model's folder keeps beside its weights: a config, a script, a chat template. No rule of the caravan names these
    /// endings (`models::hf` hides its own papers by another list), and in every folder of every library they lie — so a word of one makes
    /// every config of the fleet a model.
    const KEPT_ASIDE: [&'static str; 6] = [".json", ".yaml", ".yml", ".toml", ".py", ".jinja"];

    /// Whether a file of the name `name` is one of those every model's folder keeps beside its weights: the name tells no model (#768).
    pub(crate) fn is_kept_aside(name: &str) -> bool {
        Self::KEPT_ASIDE.iter().any(|ending| name.ends_with(ending))
    }

    /// The words the document keeps, in the order they were saved. A section of a shape this code never writes, and rows that are no
    /// words, give nothing: the page then says the list is empty, as it did before the file was read (#722).
    pub fn stored(doc: &Document) -> Vec<String> {
        doc.get(Self::KEY)
            .and_then(Value::as_object)
            .and_then(|section| section.get("words"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(Coerce::strip)
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .take(Self::MOST)
            .collect()
    }

    /// The words the document keeps, told to the registry: called once when the controller starts and again after every save, the way the
    /// packages added by link are told (#322). The rule of an empty list is the rule of before #722.
    pub fn tell(doc: &Document, runners: &RunnerRegistry) {
        runners.spoken(Self::stored(doc));
    }

    /// What the field holds and what the rule counts by, for the page and for an agent's tool: the words, the warnings each of them
    /// carries, who saved them last, and the endings the caravan counts by now, its own first.
    pub fn answer(doc: &Document, runners: &RunnerRegistry) -> Value {
        let words = Self::stored(doc);
        json!({
            "ok": true,
            "endings": words.clone(),
            "warnings": Self::warnings(&words, runners),
            "changed": doc
                .get(Self::KEY)
                .and_then(Value::as_object)
                .and_then(|section| section.get("changed"))
                .cloned()
                // absent-ok: a caravan that never saved the field has no one who did.
                .unwrap_or(Value::Null),
            "formats": runners.weight_formats().endings(),
        })
    }

    /// Save the whole list (`POST /api/weight-endings/save`, and the agent's route under the same rule): the words of `endings`, each
    /// read by `word`, a word said twice kept once. The field is required: a body that names no list is refused, not taken for a wish to
    /// empty the field. The words are told to the registry here, so the answer cannot say one rule while the document keeps another; the
    /// libraries are looked at again by the route that saved (`routes::WeightEndingRoutes`). The warnings of every saved word are among
    /// the answer; a warning never keeps the list from being saved, and never asks to be agreed to.
    pub fn save(
        doc: &mut Document,
        runners: &RunnerRegistry,
        asked: &Value,
        author: &Author<'_>,
        at: i64,
    ) -> Result<Value, AppError> {
        let rows =
            asked.get("endings").and_then(Value::as_array).ok_or_else(|| AppError::new("endings must be a list of words"))?;
        // The limit and the number of rows travel as params, not as words of the sentence: the page says this refusal in the reader's
        // language (#722), and a limit changed here must not ask to rewrite six translations.
        if rows.len() > Self::MOST {
            return Err(AppError::new(format!("at most {} endings, {} were sent", Self::MOST, rows.len()))
                .said("weightEndingsMost", [("most", Self::MOST.to_string()), ("count", rows.len().to_string())]));
        }
        let mut words: Vec<String> = Vec::new();
        for row in rows {
            let word = Self::word(row.as_str().ok_or_else(|| AppError::new("each ending must be a word"))?)?;
            if !words.contains(&word) {
                words.push(word);
            }
        }
        doc.insert(Self::KEY.to_string(), json!({"words": words, "changed": author.at(json!(at))}));
        Self::tell(doc, runners);
        Ok(Self::answer(doc, runners))
    }

    /// One word as the rule reads it: its leading dot and its spaces off, its letters small. A refusal says what a word is in the one
    /// shape this file writes it, and carries the key the page says it by (#722).
    pub(crate) fn word(said: &str) -> Result<String, AppError> {
        let said = Coerce::strip(said);
        // One leading dot at most: a page writes `.strata`, a person writes `strata`, and `..strata` is not a word anyone meant.
        let bare = said.strip_prefix('.').unwrap_or(said).to_lowercase();
        if bare.is_empty()
            || bare.chars().count() > Self::LONGEST
            || !bare.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit())
        {
            return Err(AppError::new(format!(
                "an ending is one word of at most {} letters and digits, with no dot and no slash: {said:?}",
                Self::LONGEST
            ))
            .said("weightEndingsWord", [("ending", said)]));
        }
        Ok(bare)
    }

    /// The warnings of a saved list, word by word, in its order: `[]` for a word the caravan had no reason to know.
    pub(crate) fn warnings(words: &[String], runners: &RunnerRegistry) -> Vec<Value> {
        words
            .iter()
            .filter_map(|word| Self::meaning(word, runners).map(|(code, says)| json!({"word": word, "code": code, "says": says})))
            .collect()
    }

    /// What an ending already means, and the words to say it by: `None` for an ending the caravan did not know, which is the ordinary
    /// case and needs no warning. The first answer stands: of several meanings the one the rule itself already holds is the one the
    /// operator will miss when the word goes back.
    fn meaning(word: &str, runners: &RunnerRegistry) -> Option<(&'static str, &'static str)> {
        if word == WeightFormats::OWN {
            return Some(("own", "the library counts files of this ending as models already: the word changes nothing"));
        }
        if word == WeightFormats::FOLDER {
            return Some((
                "folder",
                "the library reads files of this ending as one model per folder, never file by file: the word changes nothing",
            ));
        }
        let dotted = format!(".{word}");
        if runners.package_formats().of_name(&format!("x.{word}")).is_some() {
            return Some((
                "package",
                "an engine's package declares this format already: taking the word away here leaves the format in the rule",
            ));
        }
        if HubBrowser::DUPLICATE_WEIGHTS.contains(&dotted.as_str()) {
            return Some((
                "framework",
                "files of this ending are weights another program writes: every one of them in every library begins to count as a model",
            ));
        }
        if HubBrowser::service(dotted.as_str()) {
            return Some((
                "service",
                "files of this ending are a repository's own papers, its README, its licence, its pictures: each becomes a model",
            ));
        }
        if Self::KEPT_ASIDE.contains(&dotted.as_str()) {
            return Some((
                "beside",
                "every model's folder keeps files of this ending beside its weights: a config, a script, a chat template",
            ));
        }
        None
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
