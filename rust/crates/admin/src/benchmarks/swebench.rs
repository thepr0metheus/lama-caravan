//! SWE-bench: the official leaderboards. The site keeps every board's rows in one JSON document
//! inside its HTML (`<script id="leaderboard-data">`); this reader takes the Verified and the Full
//! boards from it. A row is an agent+model run: the page carries the best run per model, with the
//! agent named in the value's note, and the cost per instance where the run states one.

use super::quality::BenchMemory;
use super::sources::{PageFetch, Reading, SourceRow, Values};
use crate::app::App;
use regex::Regex;
use rules::Coerce;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The reader.
pub struct SweBench<'app> {
    app: &'app App,
}

impl<'app> SweBench<'app> {
    /// The boards carried, and the key each gives. The original 2294-task board is named `Test`
    /// in the document (the site's tab says «Full»); Verified is the human-filtered 500.
    const BOARDS: [(&'static str, &'static str); 2] = [("Verified", "swe_bench_verified"), ("Test", "swe_bench")];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Read the leaderboards' document.
    pub fn read(&self) -> Result<Reading, String> {
        let html = PageFetch::of(self.app).html("https://www.swebench.com/")?;
        let document = Self::document(&html)?;
        Self::parse(&document, &self.app.bench)
    }

    /// The JSON the page holds between its leaderboard-data markers.
    pub fn document(html: &str) -> Result<Value, String> {
        let run =
            Regex::new(r#"(?s)<script[^>]*id="leaderboard-data"[^>]*>(.*?)</script>"#).map_err(|error| error.to_string())?;
        let found = run.captures(html).and_then(|caps| caps.get(1)).ok_or("no leaderboard-data in the page")?;
        serde_json::from_str(found.as_str().trim()).map_err(|error| format!("leaderboard-data: {error}"))
    }

    /// The best run per model on each board carried.
    pub fn parse(document: &Value, memory: &BenchMemory) -> Result<Reading, String> {
        let boards = document.as_array().ok_or("leaderboard-data is no list")?;
        // model slug → key → the best value so far (a higher resolved wins; the agent is noted).
        let mut best: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        let mut snapshot = String::new();
        for board in boards.iter().filter(|board| board.is_object()) {
            let board_name = Coerce::stripped(board.get("name"));
            let Some((_, key)) = Self::BOARDS.iter().find(|(name, _)| *name == board_name) else {
                continue;
            };
            for row in board.get("results").and_then(Value::as_array).into_iter().flatten() {
                let Some(resolved) = Values::number(row.get("resolved")) else {
                    continue;
                };
                let model = Coerce::stripped(row.get("model_display"));
                let name = if model.is_empty() { Coerce::stripped(row.get("name")) } else { model };
                if name.is_empty() {
                    continue;
                }
                let slug = memory.page_slug(&name);
                let date = Coerce::stripped(row.get("date"));
                if date > snapshot {
                    snapshot.clone_from(&date);
                }
                let held = best.entry(slug.clone()).or_default();
                let better =
                    held.get(*key).and_then(|said| said.get("value")).and_then(Coerce::float).is_none_or(|said| resolved > said);
                if !better {
                    continue;
                }
                let agent = Coerce::stripped(row.get("agent"));
                let cost = Values::number(row.get("instance_cost"));
                held.insert(key.to_string(), Values::of(resolved, &board_name, &date, cost, &agent));
                names.entry(slug).or_insert(name);
            }
        }
        if best.is_empty() {
            return Err("no board rows".to_string());
        }
        let rows = best
            .into_iter()
            // absent-ok: a slug in `best` was put there with its name; the empty is no reading.
            .map(|(slug, values)| SourceRow { name: names.get(&slug).cloned().unwrap_or_default(), slug, values })
            .collect();
        Ok(Reading { rows, snapshot })
    }
}
