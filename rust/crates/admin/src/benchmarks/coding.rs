//! AA Coding Agents: the Coding Agent Index and its three components, read from the page's own
//! data. The site is a Next.js app; its server payload (`self.__next_f.push`) carries every row
//! whole — the agent, the model, the index score, the three evaluations and the mean cost per
//! task (`aa_page.rs` takes them out of it).
//!
//! The index is a fraction of 1 on the page; the catalogue's scale is 0–100, so it is multiplied
//! here, once. Most of its pairs are with cloud models; a few models that also run at home are among
//! them (#776). A model with no pair here has empty cells.
//!
//! Each number bears the version the page itself calls its test by (#776). The rows do not say it:
//! Terminal-Bench 4.0 and 4.1 were both `terminal-bench-v4` there. The page's list of the index's
//! tests does, and a number whose test the list does not name stands with no version.

use super::aa_page::AaPage;
use super::quality::BenchMemory;
use super::sources::{PageFetch, Reading, SourceRow, Values};
use crate::app::App;
use plumbing::Log;
use regex::Regex;
use rules::Coerce;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The reader.
pub struct CodingAgents<'app> {
    app: &'app App,
}

impl<'app> CodingAgents<'app> {
    /// The evaluations carried: the page's dataset name, the catalogue key, and what stands after the version: the page's own run of
    /// Terminal-Bench is not the one Terminal-Bench publishes. An older version of a test has a dataset of its own, and is not carried
    /// under the newer one's key.
    const EVALS: [(&'static str, &'static str, &'static str); 3] = [
        ("frontiercode-v2.0", "frontiercode", ""),
        ("terminal-bench-v4", "terminal_bench", " (AA run)"),
        ("swe-atlas-qna", "swe_atlas_qna", ""),
    ];
    /// The index's own version, and the tests it is the average of. The site says it on its page of method (read 2026-12-25); this page
    /// names the tests alone, so an average of any others has no version here.
    const INDEX: (&'static str, [&'static str; 3]) = ("v2.1", ["FrontierCode-AA 2.0", "Terminal-Bench 4.1", "SWE-Atlas-QnA-AA"]);

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Read the leaderboard page.
    pub fn read(&self) -> Result<Reading, String> {
        let html = PageFetch::of(self.app).html("https://artificialanalysis.ai/agents/coding-agents")?;
        let payload = AaPage::payload(&html)?;
        for name in Self::strangers(&payload) {
            Log::line(&format!("benchmarks: AA Coding Agents has a test this caravan does not read: {name}"));
        }
        Self::parse(&payload, &self.app.bench)
    }

    /// What the page calls each test of the index, by the name its rows know the test by: read off the list that stands beside the chart.
    fn tests(payload: &str) -> HashMap<String, String> {
        let Ok(item) = Regex::new(r#""li","([^"]+)",\{"children":\[\["\$","span",null,\{[^{}]*"children":"([^"]+)"\}"#) else {
            return HashMap::new();
        };
        let named = item.captures_iter(payload).filter_map(|caps| Some((caps.get(1)?.as_str(), caps.get(2)?.as_str())));
        named.map(|(name, called)| (name.to_string(), called.to_string())).collect()
    }

    /// The version in a test's name: its last word, when that is a number; "" for a test called with none.
    fn version(called: &str) -> &str {
        let last = called.rsplit(' ').next().unwrap_or(called);
        if last.starts_with(|letter: char| letter.is_ascii_digit()) { last } else { "" }
    }

    /// The tests of one run, each by the name the rows know it by.
    fn evals(row: &Value) -> impl Iterator<Item = (String, &Value)> {
        let evals = row.get("evals").and_then(Value::as_array).into_iter().flatten();
        evals.map(|eval| (Coerce::stripped(eval.get("datasetIndexName")), eval))
    }

    /// The tests the page's rows have and this reader has no key for: their numbers are not shown, and are not lost without a word.
    pub(super) fn strangers(payload: &str) -> BTreeSet<String> {
        let rows = Self::rows(payload);
        let names = rows.iter().flat_map(Self::evals).map(|(name, _)| name);
        names.filter(|name| !Self::EVALS.iter().any(|(known, _, _)| known == name)).collect()
    }

    /// The index's version, when the run was averaged over the very tests that version is of; "" otherwise.
    fn index_version(row: &Value, tests: &HashMap<String, String>) -> &'static str {
        let (version, parts) = Self::INDEX;
        let called: Vec<&str> = Self::evals(row).map(|(name, _)| tests.get(&name).map_or("", String::as_str)).collect();
        if called.len() == parts.len() && parts.iter().all(|part| called.contains(part)) { version } else { "" }
    }

    /// One run's numbers: the index with the run's cost per task, and its components, each with the version the page calls its test by.
    fn values(row: &Value, index: f64, tests: &HashMap<String, String>, note: &str) -> Map<String, Value> {
        let cost = Values::number(row.get("mean").and_then(|said| said.get("costUsd")));
        let index = Values::of(index * 100.0, Self::index_version(row, tests), "", cost, note);
        let mut values = Map::from_iter([("aa_coding_agent".to_string(), index)]);
        for (name, eval) in Self::evals(row) {
            let Some((_, key, tail)) = Self::EVALS.iter().find(|(known, _, _)| *known == name) else {
                continue;
            };
            if let Some(reward) = Values::number(eval.get("mean").and_then(|said| said.get("reward"))) {
                let version = tests.get(&name).map_or("", |called| Self::version(called));
                let version = if version.is_empty() { String::new() } else { format!("{version}{tail}") };
                values.insert((*key).to_string(), Values::of(reward * 100.0, &version, "", None, note));
            }
        }
        values
    }

    /// The rows: the best index per model (the agent that reached it is noted), the components
    /// and the cost per task of that same run — one run's numbers, never mixed across runs. A run whose
    /// row names no model's release is left out: most of them are routers', several models' at once.
    pub fn parse(payload: &str, memory: &BenchMemory) -> Result<Reading, String> {
        let tests = Self::tests(payload);
        let mut best: BTreeMap<String, (f64, Map<String, Value>, String)> = BTreeMap::new();
        for row in Self::rows(payload) {
            let release = row.get("model").and_then(|said| said.get("release"));
            let model = Coerce::stripped(release.and_then(|said| said.get("shortName")));
            let Some(index) = Values::number(row.get("indexScore")).filter(|_| !model.is_empty()) else {
                continue;
            };
            let slug = memory.page_slug(&model);
            let better = best.get(&slug).is_none_or(|(held, _, _)| index > *held);
            if !better {
                continue;
            }
            let agent = Coerce::stripped(row.get("agentName"));
            let display = Coerce::stripped(row.get("display").and_then(|said| said.get("model")));
            let note = if display.is_empty() { agent.clone() } else { format!("{agent} · {display}") };
            best.insert(slug, (index, Self::values(&row, index, &tests, &note), note));
        }
        if best.is_empty() {
            return Err("no coding agent rows".to_string());
        }
        let rows = best.into_iter().map(|(slug, (_, values, note))| SourceRow { name: note, slug, values }).collect();
        Ok(Reading { rows, snapshot: String::new() })
    }

    /// Every row of the payload: a row starts at its id and `isDefault`.
    fn rows(payload: &str) -> Vec<Value> {
        let Ok(start) = Regex::new(r#"\{"id":"[0-9a-f]{16,}","isDefault":"#) else {
            return Vec::new();
        };
        AaPage::objects(payload, &start)
    }
}
