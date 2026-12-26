//! The benchmarks page's answer: the catalogue, the caravan's own models (local folders and the
//! cloud accounts' lists), and what the sources say of each — every number with its source,
//! version and snapshot. The answer reads only what is already kept: it never waits on the
//! network and never starts a read. `refresh` and `status` have the reads started, in a thread of
//! their own (`refresh.rs`); a model no source names keeps empty cells, and the page says so — an
//! absence, never a zero.

use super::Benchmarks;
use super::catalog::BenchCatalog;
use super::naming::{BenchName, Naming};
use super::ours::{OurModel, OurModels};
use super::quality::QualityIndex;
use super::refresh::BenchRefresh;
use super::shelf::KeptScores;
use super::sources::{PageMemory, SourceState, Values};
use super::tables::BenchTables;
use crate::app::App;
use rules::Coerce;
use serde_json::{Map, Value, json};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
pub(super) mod tests;

/// The page.
pub struct BenchPage<'app> {
    app: &'app App,
}

/// What the values of every row are taken from, read once for the whole answer.
struct Known<'page> {
    naming: Naming<'page>,
    kept: KeptScores,
    index: Map<String, Value>,
}

impl<'app> BenchPage<'app> {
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
        // The states before the rest: a source read to its end meanwhile is still said to be reading, and the page looks again. The other way
        // round a page with nothing to wait for would lack its numbers.
        let sources = self.sources_state();
        let cards = self.memory().cards.said();
        let known = Known {
            naming: Naming { memory: &self.app.bench, cards: &cards },
            kept: Benchmarks::of(self.app).kept(),
            index: QualityIndex::of(self.app).known(),
        };
        let models: Vec<Value> = OurModels::of(self.app).list().iter().map(|model| self.model_row(model, &known)).collect();
        json!({"ok": true, "catalogue": BenchCatalog::json(), "models": models, "sources": sources, "readings": self.readings_json()})
    }

    /// The readings as the page draws them: each source's rows with their values.
    fn readings_json(&self) -> Value {
        let held = self.memory().held();
        let mut out = Map::new();
        for id in BenchRefresh::ids() {
            let Some(reading) = held.states.get(id).and_then(|state| state.reading.as_ref()) else {
                continue;
            };
            let rows: Vec<Value> =
                reading.rows.iter().map(|row| json!({"name": row.name, "slug": row.slug, "values": row.values})).collect();
            out.insert(id.to_string(), json!({"snapshot": reading.snapshot, "rows": rows}));
        }
        Value::Object(out)
    }

    /// One model as the page shows it: its values from every reading and cache, and its links, all of them looked up by the one name. `slug`
    /// is that name, by which the page marks the sources' own rows; null when nobody measured the model.
    fn model_row(&self, model: &OurModel, known: &Known<'_>) -> Value {
        let name = model.bench_name(&known.naming);
        let mut out = model.said.clone();
        out.insert("slug".to_string(), json!(name.slug()));
        out.insert("values".to_string(), Value::Object(self.values(&name, known)));
        out.insert("links".to_string(), Self::links(&name, model.is_cloud()));
        Value::Object(out)
    }

    /// The scores of the model `name` is of; none when nobody measured it. They are put down from the oldest to the freshest, each over what
    /// stands there: the number written here of a reference model, those the /hf page kept (it judges a local model by its base model), the
    /// readings of the sources, and the index as the site's list last said it.
    fn values(&self, name: &BenchName, known: &Known<'_>) -> Map<String, Value> {
        let mut values = Map::new();
        let Some(slug) = name.slug() else {
            return values;
        };
        let of_index = |score: f64| {
            let mut said = Values::of(score, "v5", "", None, "");
            Coerce::put(&mut said, "source", json!(QualityIndex::ID));
            ("aa_intelligence".to_string(), said)
        };
        values.extend(BenchTables::reference(slug).map(of_index));
        if let Some((from, scores)) = known.kept.of(name, &self.app.bench) {
            for (key, score) in scores {
                if BenchCatalog::of(key).is_some()
                    && let Some(number) = Coerce::float(score)
                {
                    let mut said = Values::of(number, "", "", None, from);
                    Coerce::put(&mut said, "source", json!("hf-cache"));
                    values.insert(key.clone(), said);
                }
            }
        }
        let held = self.memory().held();
        for id in BenchRefresh::ids() {
            let Some(reading) = held.states.get(id).and_then(|state| state.reading.as_ref()) else {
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
        values.extend(known.index.get(slug).and_then(Coerce::float).map(of_index));
        values
    }

    /// Where a comparison of this model already exists: the popular resources, by its name. A model nobody measured is on none of them.
    fn links(name: &BenchName, cloud: bool) -> Value {
        let mut out = Map::new();
        let Some(slug) = name.slug() else {
            return Value::Object(out);
        };
        out.insert("aa".to_string(), json!(format!("https://artificialanalysis.ai/models/{slug}")));
        out.insert("livebench".to_string(), json!("https://livebench.ai"));
        out.insert("lmarena".to_string(), json!("https://lmarena.ai/leaderboard"));
        out.insert("vals".to_string(), json!("https://www.vals.ai"));
        if cloud {
            out.insert("hf".to_string(), json!(format!("https://huggingface.co/models?search={slug}")));
        }
        Value::Object(out)
    }

    /// Each source's state as the page shows it. The quality machinery's own sources are read by the
    /// /hf page's requests; here they are caches, always available, never «loading». The index is one of
    /// them, and says why its list did not come the last time: its numbers are those of before then.
    fn sources_state(&self) -> Value {
        let unread = SourceState::default();
        let index = QualityIndex::of(self.app).failure();
        let (held, now) = (self.memory().held(), self.app.now());
        let mut out = Map::new();
        for source in BenchCatalog::SOURCES {
            let own = BenchRefresh::ids().any(|id| id == source.id);
            let state = held.states.get(source.id).unwrap_or(&unread);
            let row = json!({
                "state": if own { state.word() } else { "cache" },
                // absent-ok: a source with no reading yet has no rows to count.
                "rows": state.reading.as_ref().map_or(0, |reading| reading.rows.len()),
                "snapshot": state.reading.as_ref().map_or("", |reading| reading.snapshot.as_str()),
                "error": if source.id == QualityIndex::ID { &index } else { &state.error },
                "ageHours": state.loaded_at.map(|at| Coerce::rounded((now - at) / 3600.0, 1)),
            });
            out.insert(source.id.to_string(), row);
        }
        Value::Object(out)
    }

    /// The status answer: the states, once what is due is being read.
    pub fn status(&self) -> Value {
        BenchRefresh::of(self.app).due();
        json!({"ok": true, "sources": self.sources_state()})
    }

    /// Has every source read; `started` names those that did not wait for it already.
    pub fn refresh(&self) -> Value {
        match BenchRefresh::of(self.app).all() {
            Ok(started) => json!({"ok": true, "started": started}),
            Err(words) => json!({"ok": false, "error": words}),
        }
    }
}
