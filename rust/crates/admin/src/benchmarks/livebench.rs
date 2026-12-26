//! LiveBench 2.0: the leaderboard's own files. The site is a React app, but every release publishes
//! `data/<release>/table.csv` (the scores), `categories.json` (the categories and the overall
//! weights) and `cost.csv` (what a run cost). The releases are named in the app's bundle; this
//! reader finds them there, and falls back to the ones last seen when the bundle cannot be read.
//! The overall score is the weighted mean the categories file states — never a mean of our own.

use super::quality::BenchMemory;
use super::sources::{Csv, PageFetch, Reading, SourceRow, Values};
use crate::app::App;
use regex::Regex;
use rules::Coerce;
use serde_json::{Map, Value};

/// The reader.
pub struct LiveBench<'app> {
    app: &'app App,
}

impl<'app> LiveBench<'app> {
    /// The releases last seen in the bundle (2026-11-12); the fallback when it cannot be read.
    const KNOWN_RELEASES: [&'static str; 3] = ["20261106", "20261025", "20261014"];
    /// The categories whose scores the page carries, and the key each gives.
    const CARRIED: [(&'static str, &'static str); 5] = [
        ("reasoning", "livebench_reasoning"),
        ("browser", "livebench_browser"),
        ("research", "livebench_research"),
        ("long_agentic", "livebench_agentic"),
        ("coding", "livebench_coding"),
    ];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Read the newest release that answers.
    pub fn read(&self) -> Result<Reading, String> {
        let fetch = PageFetch::of(self.app);
        let releases = self.releases(&fetch);
        let mut last = "no release answered".to_string();
        for release in releases {
            let base = format!("https://livebench.ai/data/{release}");
            let table = match fetch.html(&format!("{base}/table.csv")) {
                Ok(text) if text.contains(',') => text,
                Ok(_) | Err(_) => {
                    last = format!("release {release}: no table");
                    continue;
                }
            };
            let categories = fetch.json(&format!("{base}/categories.json")).unwrap_or(Value::Null);
            let cost = fetch.html(&format!("{base}/cost.csv")).ok().filter(|text| text.contains(','));
            return Self::parse(&table, &categories, cost.as_deref(), &release, &self.app.bench);
        }
        Err(last)
    }

    /// The releases, newest first: the bundle's own list when it can be read, else the ones known.
    fn releases(&self, fetch: &PageFetch<'app>) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if let Ok(page) = fetch.html("https://livebench.ai/")
            && let Some(bundle) = Regex::new(r"static/js/main\.[a-z0-9]+\.js").ok().and_then(|run| run.find(&page))
            && let Ok(js) = fetch.html(&format!("https://livebench.ai/{}", bundle.as_str()))
            && let Ok(list) = Regex::new(r"\[(?:\s*\x2220\d{6}\x22\s*,?)+\]")
            && let Ok(date) = Regex::new(r"20\d{6}")
        {
            for one in list.find_iter(&js) {
                for said in date.find_iter(one.as_str()) {
                    let said = said.as_str().to_string();
                    if !found.contains(&said) {
                        found.push(said);
                    }
                }
            }
        }
        for known in Self::KNOWN_RELEASES {
            if !found.iter().any(|said| said == known) {
                found.push(known.to_string());
            }
        }
        found.sort();
        found.reverse();
        found
    }

    /// The scores, the overall the weights state, and the cost per task the cost file states.
    pub fn parse(
        table: &str,
        categories: &Value,
        cost: Option<&str>,
        release: &str,
        memory: &BenchMemory,
    ) -> Result<Reading, String> {
        let rows = Csv::rows(table);
        let Some(header) = rows.first() else {
            return Err("empty table".to_string());
        };
        if !header.iter().any(|said| said == "model") {
            return Err("no model column".to_string());
        }
        if Self::CARRIED.iter().all(|(column, _)| !header.iter().any(|name| name == column)) {
            return Err("missing LiveBench category".to_string());
        }
        if release.len() != 8 {
            return Err("release is no date".to_string());
        }
        let weights = Self::weights(categories, header);
        let costs = cost.map(Csv::rows);
        let mut out = Vec::new();
        for row in rows.iter().skip(1) {
            let Some(name) = Csv::field(header, row, "model").filter(|said| !said.is_empty()) else {
                continue;
            };
            let mut values = Map::new();
            for (column, key) in Self::CARRIED {
                if let Some(score) = Csv::field(header, row, column).and_then(|said| said.parse::<f64>().ok()) {
                    values.insert(key.to_string(), Values::of(score, "2.0", release, None, ""));
                }
            }
            if let Some(overall) = Self::overall(header, row, &weights) {
                let cost = costs.as_ref().and_then(|cost| Self::cost_per_task(cost, name));
                values.insert("livebench_overall".to_string(), Values::of(overall, "2.0", release, cost, ""));
            }
            if values.is_empty() {
                continue;
            }
            let slug = memory.page_slug(name);
            out.push(SourceRow { name: name.to_string(), slug, values });
        }
        if out.is_empty() {
            return Err("no model rows".to_string());
        }
        let snapshot = format!("{}-{}-{}", &release[0..4], &release[4..6], &release[6..8]);
        Ok(Reading { rows: out, snapshot })
    }

    /// The overall weights the categories file states: a category's weight, 1 when it says none.
    fn weights(categories: &Value, header: &[String]) -> Vec<(String, f64)> {
        let stated = categories.get("_overall_weights").and_then(Value::as_object);
        let mut out = Vec::new();
        for column in header.iter().filter(|said| *said != "model") {
            let label = categories
                .as_object()
                .into_iter()
                .flatten()
                .find(|(name, columns)| {
                    *name != "_overall_weights"
                        && columns.as_array().is_some_and(|list| list.iter().any(|said| said.as_str() == Some(column.as_str())))
                })
                .map(|(name, _)| name.clone());
            // absent-ok: a category the file gives no weight counts once, as the site's own mean does.
            let weight = label
                .as_ref()
                .and_then(|name| stated.and_then(|weights| weights.get(name)))
                .and_then(Coerce::float)
                .unwrap_or(1.0);
            out.push((column.clone(), weight));
        }
        out
    }

    /// The weighted mean of the row's category scores; `None` when the row holds no score.
    fn overall(header: &[String], row: &[String], weights: &[(String, f64)]) -> Option<f64> {
        let mut sum = 0.0;
        let mut weight = 0.0;
        for (column, w) in weights {
            if let Some(score) = Csv::field(header, row, column).and_then(|said| said.parse::<f64>().ok()) {
                sum += score * w;
                weight += w;
            }
        }
        (weight > 0.0).then(|| sum / weight)
    }

    /// What one task cost: the cost file's category costs over its task counts, for this model.
    fn cost_per_task(cost: &[Vec<String>], model: &str) -> Option<f64> {
        let header = cost.first()?;
        let row = cost.iter().skip(1).find(|row| Csv::field(header, row, "model") == Some(model))?;
        let mut total = 0.0;
        let mut tasks = 0.0;
        for (at, name) in header.iter().enumerate() {
            let Some(count) = name.strip_prefix("nq_") else {
                continue;
            };
            let spent = Csv::field(header, row, count).and_then(|said| said.parse::<f64>().ok());
            let n = row.get(at).and_then(|said| said.parse::<f64>().ok());
            if let (Some(spent), Some(n)) = (spent, n) {
                total += spent;
                tasks += n;
            }
        }
        (tasks > 0.0).then(|| total / tasks)
    }
}
