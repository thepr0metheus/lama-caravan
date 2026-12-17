//! τ-bench (Sierra): the submissions the leaderboard publishes. A manifest names every submission;
//! each one's `submission.json` holds the model, the date and pass^1…pass^4 per domain. The page
//! carries pass^1 — the reliability of a single attempt — of the newest benchmark family the
//! submission reports (τ³ banking, then τ² telecom, then the original retail/airline), with the
//! domain named in the value's note: a pass^1 of one domain is no pass^1 of another.

use super::quality::BenchMemory;
use super::sources::{PageFetch, Reading, SourceRow, Values};
use crate::app::App;
use rules::Coerce;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The reader.
pub struct TauBench<'app> {
    app: &'app App,
}

impl<'app> TauBench<'app> {
    const BASE: &'static str = "https://sierra-tau-bench-public.s3.us-west-2.amazonaws.com/submissions";
    /// The domains in the order the newest family wins: (domain, the family's name).
    const DOMAINS: [(&'static str, &'static str); 4] =
        [("banking_knowledge", "τ³"), ("telecom", "τ²"), ("retail", "τ"), ("airline", "τ")];
    /// How many submissions one refresh reads: the newest per model, capped.
    const CAP: usize = 24;

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Read the manifest, then the newest submission of each model.
    pub fn read(&self) -> Result<Reading, String> {
        let fetch = PageFetch::of(self.app);
        let manifest = fetch.json(&format!("{}/manifest.json", Self::BASE))?;
        let names = manifest.get("submissions").and_then(Value::as_array).ok_or("no submissions in the manifest")?;
        let names: Vec<String> = names.iter().filter_map(Value::as_str).map(str::to_string).collect();
        let mut rows: Vec<SourceRow> = Vec::new();
        let mut snapshot = String::new();
        for name in Self::newest_per_model(&names).into_iter().take(Self::CAP) {
            let Ok(document) = fetch.json(&format!("{}/{name}/submission.json", Self::BASE)) else {
                continue;
            };
            if let Some(row) = Self::parse_submission(&document, &self.app.bench) {
                let date = Coerce::stripped(document.get("submission_date"));
                if date > snapshot {
                    snapshot.clone_from(&date);
                }
                rows.push(row);
            }
        }
        if rows.is_empty() {
            return Err("no submission answered".to_string());
        }
        Ok(Reading { rows, snapshot })
    }

    /// The newest submission of each model: the name is `model_org_date`, the date last.
    pub fn newest_per_model(names: &[String]) -> Vec<String> {
        let mut best: BTreeMap<String, (String, String)> = BTreeMap::new();
        for name in names {
            let mut parts = name.rsplitn(3, '_');
            let (Some(date), Some(_org), Some(model)) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            if date.len() != 10 {
                continue;
            }
            let held = best.get(model);
            if held.is_none_or(|(said, _)| said.as_str() < date) {
                best.insert(model.to_string(), (date.to_string(), name.clone()));
            }
        }
        let mut out: Vec<String> = best.into_values().map(|(_, name)| name).collect();
        out.sort();
        out
    }

    /// One submission as a row: pass^1 of the newest domain it reports, the domain noted.
    pub fn parse_submission(document: &Value, memory: &BenchMemory) -> Option<SourceRow> {
        let name = Coerce::stripped(document.get("model_name"));
        if name.is_empty() {
            return None;
        }
        let results = document.get("results")?;
        let date = Coerce::stripped(document.get("submission_date"));
        for (domain, family) in Self::DOMAINS {
            let Some(held) = results.get(domain).filter(|said| said.is_object()) else {
                continue;
            };
            let Some(pass) = Values::number(held.get("pass_1")) else {
                continue;
            };
            let cost = Values::number(held.get("cost"));
            let mut values = Map::new();
            values.insert("tau_bench".to_string(), Values::of(pass, family, &date, cost, domain));
            return Some(SourceRow { slug: memory.page_slug(&name), name, values });
        }
        None
    }
}
