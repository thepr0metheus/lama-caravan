//! AA Coding Agents: the Coding Agent Index and its three components, read from the page's own
//! data. The site is a Next.js app; its server payload (`self.__next_f.push`) carries every row
//! whole — the agent, the model, the index score, the three evaluations and the mean cost per
//! task. This reader decodes the payload and takes the rows out of it by their braces, so a row
//! is parsed as JSON, never guessed at with a pattern over numbers.
//!
//! The index is a fraction of 1 on the page; the catalogue's scale is 0–100, so it is multiplied
//! here, once. Qwen lines and local models are NOT covered by this source — the page leaves their
//! cells empty and points at LiveBench / Terminal-Bench / SWE-bench / LMArena for them.

use super::quality::BenchMemory;
use super::sources::{PageFetch, Reading, SourceRow, Values};
use crate::app::App;
use regex::Regex;
use rules::Coerce;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The reader.
pub struct CodingAgents<'app> {
    app: &'app App,
}

impl<'app> CodingAgents<'app> {
    /// The evaluations carried: the page's dataset name → the catalogue key.
    const EVALS: [(&'static str, &'static str); 3] =
        [("frontiercode-v1.1-main", "frontiercode"), ("terminal-bench-v4", "terminal_bench"), ("swe-atlas-qna", "swe_atlas_qna")];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Read the leaderboard page.
    pub fn read(&self) -> Result<Reading, String> {
        let html = PageFetch::of(self.app).html("https://artificialanalysis.ai/agents/coding-agents")?;
        let payload = Self::payload(&html)?;
        Self::parse(&payload, &self.app.bench)
    }

    /// The decoded server payload: every `push([1,"…"])` string, joined as the app sees it.
    pub fn payload(html: &str) -> Result<String, String> {
        let run = Regex::new(r#"self\.__next_f\.push\(\[1,"(.*?)"\]\)\s*</script>"#).map_err(|error| error.to_string())?;
        let mut out = String::new();
        for caps in run.captures_iter(html) {
            let Some(said) = caps.get(1) else {
                continue;
            };
            let decoded: String =
                serde_json::from_str(&format!("\"{}\"", said.as_str())).map_err(|error| format!("payload: {error}"))?;
            out.push_str(&decoded);
        }
        if out.is_empty() {
            return Err("no server payload".to_string());
        }
        Ok(out)
    }

    /// The rows: the best index per model (the agent that reached it is noted), the components
    /// and the cost per task of that same run — one run's numbers, never mixed across runs.
    pub fn parse(payload: &str, memory: &BenchMemory) -> Result<Reading, String> {
        let mut best: BTreeMap<String, (f64, Map<String, Value>, String)> = BTreeMap::new();
        for row in Self::rows(payload) {
            let model =
                row.get("model").and_then(|said| said.get("release")).and_then(|said| said.get("slug")).and_then(Value::as_str);
            let Some(model) = model.filter(|said| !said.is_empty()) else {
                continue;
            };
            let Some(index) = Values::number(row.get("indexScore")) else {
                continue;
            };
            let slug = memory.page_slug(model);
            let better = best.get(&slug).is_none_or(|(held, _, _)| index > *held);
            if !better {
                continue;
            }
            let agent = Coerce::stripped(row.get("agentName"));
            let display = Coerce::stripped(row.get("display").and_then(|said| said.get("model")));
            let note = if display.is_empty() { agent.clone() } else { format!("{agent} · {display}") };
            let cost = Values::number(row.get("mean").and_then(|said| said.get("costUsd")));
            let mut values = Map::new();
            values.insert("aa_coding_agent".to_string(), Values::of(index * 100.0, "v2.0", "", cost, &note));
            for eval in row.get("evals").and_then(Value::as_array).into_iter().flatten() {
                let name = Coerce::stripped(eval.get("datasetIndexName"));
                let Some((_, key)) = Self::EVALS.iter().find(|(said, _)| *said == name) else {
                    continue;
                };
                if let Some(reward) = Values::number(eval.get("mean").and_then(|said| said.get("reward"))) {
                    let version = if *key == "terminal_bench" { "4.0 (AA run)" } else { "" };
                    values.insert(key.to_string(), Values::of(reward * 100.0, version, "", None, &note));
                }
            }
            best.insert(slug, (index, values, note));
        }
        if best.is_empty() {
            return Err("no coding agent rows".to_string());
        }
        let rows = best.into_iter().map(|(slug, (_, values, note))| SourceRow { name: note, slug, values }).collect();
        Ok(Reading { rows, snapshot: String::new() })
    }

    /// Every row object of the payload, parsed as JSON: a row starts at its id and `isDefault`,
    /// and ends where its braces balance. What does not parse is left out — an absence, not a guess.
    fn rows(payload: &str) -> Vec<Value> {
        let Ok(start) = Regex::new(r#"\{"id":"[0-9a-f]{16,}","isDefault":"#) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for found in start.find_iter(payload) {
            let slice = &payload[found.start()..];
            let Some(end) = Self::balanced(slice.as_bytes()) else {
                continue;
            };
            if let Ok(row) = serde_json::from_str::<Value>(&slice[..end]) {
                out.push(row);
            }
        }
        out
    }

    /// Where the object starting at the slice's first byte ends, strings and escapes respected;
    /// `None` when the braces never balance. Bytes, not chars: JSON's structural marks are ASCII,
    /// and a multi-byte letter's continuation bytes are never one of them.
    fn balanced(bytes: &[u8]) -> Option<usize> {
        let mut depth = 0i64;
        let mut in_string = false;
        let mut escaped = false;
        for (at, letter) in bytes.iter().enumerate() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if *letter == b'\\' {
                    escaped = true;
                } else if *letter == b'"' {
                    in_string = false;
                }
                continue;
            }
            match letter {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(at + 1);
                    }
                }
                _ => {}
            }
        }
        None
    }
}
