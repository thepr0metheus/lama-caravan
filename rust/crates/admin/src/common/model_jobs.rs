//! What a model DOES, as opposed to what launches it. The commonest row said nothing at all: an LLM was whatever carried no speech badge. The jobs are one vocabulary, in one order.
//!
//! What a cell does is decided here and in the browser alike (static/js/model-jobs.js), against one table of cases. What a row of the
//! model picker does is the browser's alone (`jobsForArtifact`, from the jobs and the architectures the packages say): the program never
//! asks it, and the twin it kept here was called by its tests only (#363).

use crate::domain::runner::RunnerRegistry;
use rules::{AliasRole, Coerce, LlamaRoleFields};
use serde_json::Value;

/// The vocabulary and the rules that read it.
pub struct ModelJobs;

impl ModelJobs {
    /// Every job there is, in the order they are drawn.
    pub const JOBS: [&'static str; 8] =
        ["llm", "embed", "asr", "tts", "translate", "speech-translate", "voice-chat", "robot-policy"];

    const KIND_ALIASES: [(&'static str, &'static str); 12] = [
        ("stt", "asr"),
        ("asr", "asr"),
        ("tts", "tts"),
        ("translate", "translate"),
        ("speech-translate", "speech-translate"),
        ("llm", "llm"),
        ("embed", "embed"),
        ("vlm", "llm"),
        ("embedding", "embed"),
        ("voice-chat", "voice-chat"),
        ("robot-policy", "robot-policy"),
        ("vla", "robot-policy"),
    ];

    const OFF: [&'static str; 5] = ["", "0", "no", "false", "off"];

    /// The vocabulary's order, not the caller's: two cells reporting the same pair of jobs draw the same pair of chips in the same places.
    fn ordered(found: &[&str]) -> Vec<&'static str> {
        Self::JOBS.iter().copied().filter(|job| found.contains(job)).collect()
    }

    /// The jobs of `words` that the vocabulary has, in its order: what a package's `engine.jobs` says, as the vocabulary words it.
    pub fn of_words(words: &[String]) -> Vec<&'static str> {
        Self::JOBS.iter().copied().filter(|job| words.iter().any(|word| word == job)).collect()
    }

    /// The canonical jobs behind whatever a cell reported in `kinds`.
    pub fn from_kinds(kinds: &[Value]) -> Vec<&'static str> {
        let mut found = Vec::new();
        for raw in kinds {
            let word = if Coerce::truthy(Some(raw)) { Coerce::stripped(Some(raw)).to_lowercase() } else { String::new() };
            let head = word.split('.').next().unwrap_or_default();
            if let Some((_, job)) = Self::KIND_ALIASES.iter().find(|(alias, _)| *alias == head) {
                found.push(*job);
            }
        }
        Self::ordered(&found)
    }

    /// What a RUNNING cell does: what it said of itself, else what its runner does — `runner_jobs`, the words its package says
    /// (`engine.jobs`, `RunnerRegistry::package_jobs`, #363). A runner of no package (a typed command) does nothing the vocabulary
    /// names until its cell says so.
    pub fn for_cell(runner_jobs: &[&'static str], kinds: &[Value]) -> Vec<&'static str> {
        let live = Self::from_kinds(kinds);
        if !live.is_empty() {
            return live;
        }
        Self::ordered(runner_jobs)
    }

    /// The runner that launches a cell.
    pub fn cell_runner_id(config: Option<&Value>) -> String {
        let field = |name: &str| config.and_then(|config| config.get(name)).filter(|said| Coerce::truthy(Some(*said)));
        let runner = Coerce::stripped(field("RUNNER")).to_lowercase();
        if !runner.is_empty() {
            return runner;
        }
        if Coerce::text(field("CELL_KIND")).to_lowercase() == "command" {
            "custom".to_string()
        } else {
            RunnerRegistry::DEFAULT.to_string()
        }
    }

    /// What a cell DOES, from its record: its embeddings switch first, then what it says of itself, then what its runner does
    /// (`runner_jobs`, its package's words). A record that holds no settings names no runner of its own, and its runner's jobs are not
    /// its jobs.
    pub fn cell_jobs(runner_jobs: &[&'static str], cell_meta: Option<&Value>, config: Option<&Value>) -> Vec<&'static str> {
        let config = config.filter(|config| config.is_object());
        // The role `embedding-mode`, as llama.cpp's line keeps it: no other engine carries it.
        let roles = config.and_then(Value::as_object).map(LlamaRoleFields::words);
        let embeddings = roles.as_ref().and_then(|roles| roles.word(AliasRole::EmbeddingMode));
        if embeddings.is_some_and(|said| !Self::OFF.contains(&said.to_lowercase().as_str())) {
            return vec!["embed"];
        }
        let kinds = cell_meta.and_then(|meta| meta.get("kinds")).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let empty = config.and_then(Value::as_object).is_none_or(serde_json::Map::is_empty);
        Self::for_cell(if empty { &[] } else { runner_jobs }, kinds)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_a_cell_says_of_itself_comes_first() {
        assert_eq!(ModelJobs::for_cell(&["llm"], &[json!("stt.whisper")]), ["asr"]);
        assert_eq!(ModelJobs::for_cell(&["tts", "asr"], &[]), ["asr", "tts"], "the runner's words, in the vocabulary's order");
        assert!(ModelJobs::for_cell(&[], &[]).is_empty(), "negative: a runner whose package says nothing does no job");
        assert_eq!(ModelJobs::cell_jobs(&["llm"], None, Some(&json!({"ENABLE_EMBEDDINGS": "1"}))), ["embed"]);
        assert_eq!(
            ModelJobs::cell_jobs(&["llm"], None, Some(&json!({}))),
            Vec::<&str>::new(),
            "negative: no settings, no runner"
        );
        assert_eq!(ModelJobs::cell_jobs(&["llm"], None, Some(&json!({"RUNNER": "x"}))), ["llm"]);
    }

    #[test]
    fn the_runner_of_a_cell_is_named() {
        assert_eq!(ModelJobs::cell_runner_id(Some(&json!({"RUNNER": " VLLM "}))), "vllm");
        assert_eq!(ModelJobs::cell_runner_id(Some(&json!({"CELL_KIND": "Command"}))), "custom");
        assert_eq!(ModelJobs::cell_runner_id(None), "llama-server");
    }
}
