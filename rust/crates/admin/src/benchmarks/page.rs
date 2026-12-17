//! The benchmarks page's answer: the catalogue, the caravan's own models (local folders and the
//! cloud accounts' lists), and what the sources say of each — every number with its source,
//! version and snapshot. The answer reads only what is already kept: it never waits on the
//! network and never starts a read. `refresh` starts the reads, in a thread of their own; a
//! model no source names keeps empty cells, and the page says so — an absence, never a zero.

use super::Benchmarks;
use super::arena::Arena;
use super::catalog::BenchCatalog;
use super::coding::CodingAgents;
use super::livebench::LiveBench;
use super::osworld::OsWorld;
use super::quality::{OpenLeaderboard, QualityIndex};
use super::sources::{PageMemory, Reading, Values};
use super::swebench::SweBench;
use super::tau::TauBench;
use super::terminal::TerminalBench;
use crate::app::App;
use crate::cloud::catalog::ModelCatalog;
use crate::cloud::data::CloudData;
use crate::common::cloud_sources::CloudSources;
use crate::models::model_list::ModelList;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::sync::Arc;

/// The page.
pub struct BenchPage<'app> {
    app: &'app App,
}

/// One source's read: the whole of it, from fetch to parsed rows.
type Reader = fn(&App) -> Result<Reading, String>;

impl<'app> BenchPage<'app> {
    /// A reading older than this is read again on the next refresh.
    pub const SOURCE_TTL: f64 = 12.0 * 3600.0;
    /// The sources this page reads itself, in the order a refresh reads them.
    const READERS: [&'static str; 7] = ["livebench", "lmarena", "swebench", "tbench", "tau", "osworld", "aa-coding"];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn memory(&self) -> &'app PageMemory {
        &self.app.bench_page
    }

    /// The whole answer: catalogue, models with their values and links, source states, and the
    /// readings themselves — the charts and the source tabs draw the whole leaderboard, not only
    /// the caravan's corner of it.
    pub fn answer(&self) -> Value {
        let models: Vec<Value> = self.our_models().iter().map(|model| self.model_row(model)).collect();
        json!({"ok": true, "catalogue": BenchCatalog::json(), "models": models, "sources": self.sources_state(), "readings": self.readings_json()})
    }

    /// The readings as the page draws them: each source's rows with their values.
    fn readings_json(&self) -> Value {
        let held = self.memory().held();
        let mut out = Map::new();
        for id in Self::READERS {
            let Some(reading) = held.get(id).and_then(|state| state.reading.as_ref()) else {
                continue;
            };
            let rows: Vec<Value> =
                reading.rows.iter().map(|row| json!({"name": row.name, "slug": row.slug, "values": row.values})).collect();
            out.insert(id.to_string(), json!({"snapshot": reading.snapshot, "rows": rows}));
        }
        Value::Object(out)
    }

    /// The caravan's models: one row per local model folder (the /models page's own grouping),
    /// and one per cloud model the accounts' kept lists name. Only the text and vision models:
    /// an ASR or embedding model has no place in an LLM benchmark, and a row of empty cells
    /// would read as «measured, found nothing» rather than «not this kind of model».
    fn our_models(&self) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for row in ModelList::of(self.app).rows().iter() {
            if !matches!(Coerce::text(row.get("capability")).as_str(), "text" | "vision_likely") {
                continue;
            }
            let path = Coerce::text(row.get("path"));
            let Some(folder) = path.split('/').next().filter(|said| !said.is_empty()) else {
                continue;
            };
            if seen.iter().any(|said| said == folder) {
                continue;
            }
            seen.push(folder.to_string());
            // The format the library's row says (#435): every row of a file says it, GGUF's word or a package's.
            out.push(json!({"id": folder, "name": folder, "kind": "local", "format": row.get("format")}));
        }
        let data = CloudData::of(self.app).load();
        let catalog = ModelCatalog::of(self.app);
        for (id, account) in CloudSources::new(&data, None).accounts() {
            let Some(ids) = catalog.cached_model_ids(id) else {
                continue;
            };
            for model in ids {
                if seen.iter().any(|said| said == &model) {
                    continue;
                }
                seen.push(model.clone());
                let account_name = Coerce::stripped(account.get("name"));
                let account_name = if account_name.is_empty() { id.clone() } else { account_name };
                out.push(json!({"id": model, "name": model, "kind": "cloud", "account": account_name}));
            }
        }
        out
    }

    /// One model as the page shows it: its values from every reading and cache, and its links.
    fn model_row(&self, model: &Value) -> Value {
        let name = Coerce::text(model.get("name"));
        let slug = self.app.bench.page_slug(&name);
        let mut values = Map::new();
        // The /hf page's kept scores first (they judge a local model by its base model); the
        // live readings then overwrite what they also state — a fresh number wins over a kept one.
        let kept = Benchmarks::of(self.app).search(&name);
        if Coerce::truthy(kept.get("ok")) {
            let from = Coerce::text(kept.get("data_from"));
            for (key, score) in Coerce::fields(kept.get("scores").unwrap_or(&Value::Null)) {
                if BenchCatalog::of(&key).is_some()
                    && let Some(number) = Coerce::float(&score)
                {
                    let mut said = Values::of(number, "", "", None, &from);
                    Coerce::put(&mut said, "source", json!("hf-cache"));
                    values.insert(key, said);
                }
            }
        }
        let held = self.memory().held();
        for id in Self::READERS {
            let Some(reading) = held.get(id).and_then(|state| state.reading.as_ref()) else {
                continue;
            };
            if let Some(row) = reading.rows.iter().find(|row| row.slug == slug) {
                for (key, value) in &row.values {
                    let mut said = value.clone();
                    Coerce::put(&mut said, "source", json!(id));
                    values.insert(key.clone(), said);
                }
            }
        }
        drop(held);
        let aa = QualityIndex::of(self.app).scores(std::slice::from_ref(&name), false);
        if let Some(score) = aa.get("scores").and_then(|said| said.get(&name)).and_then(Coerce::float) {
            let mut said = Values::of(score, "v5", "", None, "");
            Coerce::put(&mut said, "source", json!("aa"));
            values.entry("aa_intelligence".to_string()).or_insert(said);
        }
        let mut out = Coerce::fields(model);
        out.insert("slug".to_string(), json!(slug));
        out.insert("values".to_string(), Value::Object(values));
        out.insert("links".to_string(), self.links(&slug, model));
        Value::Object(out)
    }

    /// Where a comparison of this model already exists: the popular resources, by its slug.
    fn links(&self, slug: &str, model: &Value) -> Value {
        let mut out = Map::new();
        out.insert("aa".to_string(), json!(format!("https://artificialanalysis.ai/models/{slug}")));
        out.insert("livebench".to_string(), json!("https://livebench.ai"));
        out.insert("lmarena".to_string(), json!("https://lmarena.ai/leaderboard"));
        out.insert("vals".to_string(), json!("https://www.vals.ai"));
        if Coerce::text(model.get("kind")) == "cloud" {
            out.insert("hf".to_string(), json!(format!("https://huggingface.co/models?search={slug}")));
        }
        Value::Object(out)
    }

    /// Each source's state as the page shows it.
    fn sources_state(&self) -> Value {
        let held = self.memory().held();
        let mut out = Map::new();
        for source in BenchCatalog::SOURCES {
            let state = held.get(source.id);
            let row = match state {
                Some(state) if !state.state.is_empty() => json!({
                    "state": state.state,
                    // absent-ok: a source with no reading yet has no rows to count.
                    "rows": state.reading.as_ref().map_or(0, |reading| reading.rows.len()),
                    "snapshot": state.reading.as_ref().map_or("", |reading| reading.snapshot.as_str()),
                    "error": state.error,
                    "ageHours": (state.loaded_at != 0.0).then(|| Coerce::rounded((self.app.now() - state.loaded_at) / 3600.0, 1)),
                }),
                // A reader nobody has asked yet is idle — the page kicks the refresh on that word.
                _ if Self::READERS.contains(&source.id) => {
                    json!({"state": "idle", "rows": 0, "snapshot": "", "error": "", "ageHours": null})
                }
                // The quality machinery's own sources are read by the /hf page's requests; here
                // they are caches, always available, never «loading».
                _ => json!({"state": "cache", "rows": 0, "snapshot": "", "error": "", "ageHours": null}),
            };
            out.insert(source.id.to_string(), row);
        }
        Value::Object(out)
    }

    /// The status answer: the same states, and a kick to the reads when they are idle or old.
    pub fn status(&self) -> Value {
        self.ensure();
        json!({"ok": true, "sources": self.sources_state()})
    }

    /// Starts the reads when they are idle or older than the TTL; a refresh under way is left alone.
    pub fn ensure(&self) {
        let stale = {
            let held = self.memory().held();
            Self::READERS.iter().any(|id| {
                held.get(*id).is_none_or(|state| {
                    state.state == "idle"
                        || state.state.is_empty()
                        || (state.state == "error" && self.app.now() - state.loaded_at > Self::SOURCE_TTL)
                        || (state.state == "ready" && self.app.now() - state.loaded_at > Self::SOURCE_TTL)
                })
            })
        };
        if stale {
            self.refresh();
        }
    }

    /// Starts one read of every source in a thread of its own. The states turn to `loading` here,
    /// synchronously, so a status asked right after sees them; the thread fills them as it reads.
    pub fn refresh(&self) -> Value {
        {
            let mut going = self.memory().refreshing.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if *going {
                return json!({"ok": true, "started": []});
            }
            *going = true;
        }
        {
            let mut held = self.memory().held();
            for id in Self::READERS {
                let state = held.entry(id.to_string()).or_default();
                state.state = "loading".to_string();
            }
        }
        let Some(app) = self.app.shared() else {
            *self.memory().refreshing.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = false;
            self.memory().held().values_mut().for_each(|state| state.state = "idle".to_string());
            return json!({"ok": false, "error": "the controller is ending"});
        };
        let started = std::thread::Builder::new().name("bench-page-read".to_string()).spawn(move || Self::load_all(app));
        if let Err(error) = started {
            *self.memory().refreshing.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = false;
            plumbing::Log::line(&format!("benchmarks page: the read did not start: {error}"));
            return json!({"ok": false, "error": error.to_string()});
        }
        json!({"ok": true, "started": Self::READERS})
    }

    /// The thread's work: every source in turn, then the AA index of the caravan's models. A
    /// failure is the source's own state; it never takes another source's reading away.
    fn load_all(app: Arc<App>) {
        let readers: [(&str, Reader); 7] = [
            ("livebench", |app| LiveBench::of(app).read()),
            ("lmarena", |app| Arena::of(app).read()),
            ("swebench", |app| SweBench::of(app).read()),
            ("tbench", |app| TerminalBench::of(app).read()),
            ("tau", |app| TauBench::of(app).read()),
            ("osworld", |app| OsWorld::of(app).read()),
            ("aa-coding", |app| CodingAgents::of(app).read()),
        ];
        for (id, read) in readers {
            let result = read(&app);
            let mut held = app.bench_page.held();
            let state = held.entry(id.to_string()).or_default();
            match result {
                Ok(reading) => {
                    state.reading = Some(reading);
                    state.loaded_at = app.now();
                    state.state = "ready".to_string();
                    state.error = String::new();
                }
                Err(words) => {
                    state.state = "error".to_string();
                    state.error = words;
                }
            }
        }
        let names: Vec<String> = BenchPage::of(&app).our_models().iter().map(|model| Coerce::text(model.get("name"))).collect();
        QualityIndex::of(&app).scores(&names, true);
        OpenLeaderboard::of(&app).ensure();
        *app.bench_page.refreshing.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = false;
    }
}
