//! What a cell's router output says of the model behind it, as the file may keep it the proxy does not read.

use super::model_jobs::ModelJobs;
use rules::{Coerce, MediaParts};
use serde_json::{Map, Value, json};

/// The facts.
pub struct ModelFacts;

impl ModelFacts {
    /// The board's copy is the vocabulary itself, not a list of the same words: what the board accepts for a cell is what
    /// the entry decides a request against, and the second list is where a word gets added to one side only.
    const INPUTS: [&'static str; 3] = MediaParts::WORDS;

    fn whole_size(value: Option<&Value>) -> Option<&Value> {
        value.filter(|value| value.as_i64().is_some_and(|size| size > 0))
    }

    /// From the board's reading of the cell, and what its runner does (`runner_jobs`: its package's words, `RunnerRegistry::package_jobs`).
    pub fn cell_facts(server: &Value, runner_jobs: &[&'static str]) -> Map<String, Value> {
        let config = server.get("slotConfig").filter(|config| config.is_object());
        let meta = server.get("cellMeta").filter(|meta| meta.is_object());
        let mut facts = Map::new();
        let jobs = ModelJobs::cell_jobs(runner_jobs, meta, config);
        if !jobs.is_empty() {
            facts.insert("jobs".to_string(), json!(jobs));
        }
        if jobs == ["llm"] {
            // Inputs are a promise the server made, not a default for a chat: a cell whose modalities are silent (the scout
            // said none, `/props` unreachable) names no inputs, so the entry reads it as unknown and leaves the picture to the
            // provider. Writing `["text"]` here turned that silence into a text-only promise and sent every picture through the
            // reader (issue #297). Only a modalities object the server actually said becomes an inputs list.
            if let Some(said) = server.get("modalities").filter(|said| said.is_object()) {
                let yes = |key: &str| Coerce::truthy(said.get(key));
                let mut inputs = vec!["text"];
                if yes("vision") {
                    inputs.push("image");
                }
                if yes("audio") {
                    inputs.push("audio");
                }
                facts.insert("inputs".to_string(), json!(inputs));
            }
        }
        if let Some(languages) =
            meta.and_then(|meta| meta.get("langs")).and_then(Value::as_array).filter(|languages| !languages.is_empty())
        {
            let words: Vec<String> =
                languages.iter().map(|word| Coerce::str_of(Some(word))).filter(|word| !Coerce::strip(word).is_empty()).collect();
            facts.insert("languages".to_string(), json!(words));
        }
        if let Some(size) = Self::whole_size(meta.and_then(|meta| meta.get("maxAudioMs"))) {
            facts.insert("maxAudioMs".to_string(), size.clone());
        }
        if let Some(size) = Self::whole_size(server.get("ctxServed")) {
            facts.insert("contextLength".to_string(), size.clone());
        }
        facts
    }

    /// A router output's facts as the file may keep them.
    pub fn clean_facts(raw: &Value) -> Map<String, Value> {
        let words = |key: &str| -> Vec<&str> {
            raw.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect()
        };
        let mut facts = Map::new();
        let said = words("jobs");
        let jobs: Vec<&str> = ModelJobs::JOBS.iter().copied().filter(|job| said.contains(job)).collect();
        if !jobs.is_empty() {
            facts.insert("jobs".to_string(), json!(jobs));
        }
        let said = words("inputs");
        let inputs: Vec<&str> = Self::INPUTS.iter().copied().filter(|input| said.contains(input)).collect();
        if !inputs.is_empty() {
            facts.insert("inputs".to_string(), json!(inputs));
        }
        let languages: Vec<&str> = words("languages")
            .into_iter()
            .map(Coerce::strip)
            .filter(|word| !word.is_empty())
            .map(|word| Coerce::first_letters(word, 32))
            .take(400)
            .collect();
        if !languages.is_empty() {
            facts.insert("languages".to_string(), json!(languages));
        }
        for key in ["maxAudioMs", "contextLength"] {
            if let Some(size) = Self::whole_size(raw.get(key)) {
                facts.insert(key.to_string(), size.clone());
            }
        }
        facts
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_says_what_it_does() {
        let facts = ModelFacts::cell_facts(
            &json!({"slotConfig": {"RUNNER": "vllm"}, "modalities": {"vision": true}, "ctxServed": 100, "cellMeta": {"langs": ["en", " "], "maxAudioMs": 5}}),
            &["llm"],
        );
        assert_eq!(
            Value::Object(facts),
            json!({"jobs": ["llm"], "inputs": ["text", "image"], "languages": ["en"], "maxAudioMs": 5, "contextLength": 100})
        );
    }

    #[test]
    fn a_silent_cell_names_no_inputs() {
        // Issue #297: modalities absent or null is silence, not a text-only promise. The facts keep the jobs and leave
        // inputs unsaid, so the entry reads the row as unknown rather than refusing its pictures or captioning them.
        for server in [
            json!({"slotConfig": {"RUNNER": "basalt"}, "ctxServed": 100}),
            json!({"slotConfig": {"RUNNER": "basalt"}, "ctxServed": 100, "modalities": null}),
        ] {
            let facts = ModelFacts::cell_facts(&server, &["llm"]);
            assert_eq!(Value::Object(facts), json!({"jobs": ["llm"], "contextLength": 100}), "{server}");
        }
        // A modalities object the server said still becomes a promise, vision false included: that is a stated «no», not silence.
        let facts = ModelFacts::cell_facts(&json!({"slotConfig": {"RUNNER": "vllm"}, "modalities": {"vision": false}}), &["llm"]);
        assert_eq!(Value::Object(facts), json!({"jobs": ["llm"], "inputs": ["text"]}));
    }

    #[test]
    fn a_file_keeps_only_what_reads() {
        let facts = ModelFacts::clean_facts(
            &json!({"jobs": ["tts", "llm", "x", 1], "inputs": ["audio", "text"], "languages": [" en ", 5, ""], "maxAudioMs": "9", "contextLength": 5}),
        );
        assert_eq!(
            Value::Object(facts),
            json!({"jobs": ["llm", "tts"], "inputs": ["text", "audio"], "languages": ["en"], "contextLength": 5})
        );
    }
}
