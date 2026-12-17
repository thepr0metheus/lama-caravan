//! Terminal-Bench: the official registry's leaderboard API. The site asks a Supabase function
//! (`leaderboard-read`) with the benchmark's package and the leaderboard's name; this reader asks
//! the same, for 4.1 and 4.0 — two versions, kept apart: a 4.0 score is no 4.1 score. A row is an
//! agent+model run; the page carries the best run per model and version, the agent noted.

use super::quality::BenchMemory;
use super::sources::{PageFetch, Reading, SourceRow, Values};
use crate::app::App;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The reader.
pub struct TerminalBench<'app> {
    app: &'app App,
}

impl<'app> TerminalBench<'app> {
    const API: &'static str = "https://ofhuhcpkvzjlejydnvyd.supabase.co/functions/v1/leaderboard-read";
    /// The versions carried: (the registry's leaderboard name, the version as people write it).
    const VERSIONS: [(&'static str, &'static str); 2] = [("4-1-0", "4.1"), ("4-0-0", "4.0")];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Read both versions; a version that fails does not take the other away.
    pub fn read(&self) -> Result<Reading, String> {
        let fetch = PageFetch::of(self.app);
        let mut rows: Vec<SourceRow> = Vec::new();
        let mut snapshot = String::new();
        let mut errors: Vec<String> = Vec::new();
        for (name, version) in Self::VERSIONS {
            let body = json!({"package": "terminal-bench/terminal-bench", "name": name});
            match fetch.json_post(Self::API, &body).map_err(|error| format!("{version}: {error}")) {
                Ok(document) => match Self::parse(&document, version, &self.app.bench) {
                    Ok(reading) => {
                        if reading.snapshot > snapshot {
                            snapshot.clone_from(&reading.snapshot);
                        }
                        rows.extend(reading.rows);
                    }
                    Err(error) => errors.push(format!("{version}: {error}")),
                },
                Err(error) => errors.push(error),
            }
        }
        if rows.is_empty() {
            return Err(errors.join("; "));
        }
        Ok(Reading { rows, snapshot })
    }

    /// One version's rows: the best run per model, the cost per trial where the run states one.
    pub fn parse(document: &Value, version: &str, memory: &BenchMemory) -> Result<Reading, String> {
        let rows = document.get("rows").and_then(Value::as_array).ok_or("no rows")?;
        let mut best: Map<String, Value> = Map::new();
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        let mut snapshot = String::new();
        for row in rows.iter().filter(|row| row.is_object()) {
            let metrics = row.get("metrics");
            let Some(accuracy) = metrics.and_then(|said| said.get("accuracy")).and_then(Coerce::float) else {
                continue;
            };
            let metadata = row.get("metadata");
            let label = |field: &str| -> String {
                Coerce::stripped(metadata.and_then(|said| said.get(field)).and_then(|said| said.get("label")))
            };
            let model = label("model_display");
            if model.is_empty() {
                continue;
            }
            let slug = memory.page_slug(&model);
            let date = Coerce::stripped(metadata.and_then(|said| said.get("date")));
            if date > snapshot {
                snapshot.clone_from(&date);
            }
            let better =
                best.get(&slug).and_then(|said| said.get("value")).and_then(Coerce::float).is_none_or(|said| accuracy > said);
            if !better {
                continue;
            }
            let trials = Values::number(metrics.and_then(|said| said.get("n_trials"))).filter(|said| *said > 0.0);
            let cost = Values::number(metrics.and_then(|said| said.get("total_cost_usd")))
                .zip(trials)
                .map(|(total, trials)| total / trials);
            let note = label("agent_display");
            best.insert(slug.clone(), Values::of(accuracy, version, &date, cost, &note));
            names.entry(slug).or_insert(model);
        }
        if best.is_empty() {
            return Err("no model rows".to_string());
        }
        let rows = best
            .into_iter()
            .map(|(slug, value)| {
                let mut values = Map::new();
                values.insert("terminal_bench".to_string(), value);
                // absent-ok: a slug in `best` was put there with its name; the empty is no reading.
                SourceRow { name: names.get(&slug).cloned().unwrap_or_default(), slug, values }
            })
            .collect();
        Ok(Reading { rows, snapshot })
    }
}
