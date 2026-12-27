//! Project only dated readings. The old page's hand-picked reference values are deliberately absent.
use super::attempt::Attempt;
use super::cards::Question;
use super::ours::OurModel;
use super::{
    Benchmarks, arena::Arena, kept::KeptReadings, kodus::Kodus, naming::Naming, quality::QualityIndex, refresh::BenchRefresh,
    sources::SourceState,
};
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

/// Visible participants with a measured, unmodified model.
struct Measured<'page> {
    /// The name each one's scores are looked up by.
    names: BTreeMap<&'page str, String>,
    /// Those whose model nobody knows yet, each with the card that has not come (#783).
    waiting: BTreeMap<&'page str, String>,
}

impl<'page> Measured<'page> {
    fn candidates(page: &'page Value) -> impl Iterator<Item = (&'page str, OurModel)> {
        page.get("participants").and_then(Value::as_object).into_iter().flatten().filter_map(|(id, p)| {
            if p.get("passes")?.as_u64() != Some(0)
                || p.get("builtIn") == Some(&Value::Bool(true))
                || p.get("hidden") == Some(&Value::Bool(true))
            {
                return None;
            }
            let file = p.get("file")?.as_str()?;
            if Naming::changed(file) {
                return None;
            }
            Some((id.as_str(), OurModel::participant(file)))
        })
    }

    fn of(page: &'page Value, naming: &Naming<'_>) -> Self {
        let mut out = Self { names: BTreeMap::new(), waiting: BTreeMap::new() };
        for (id, model) in Self::candidates(page) {
            let way = model.way(naming);
            if let Some(repo) = way.cards.iter().find(|repo| !naming.cards.contains_key(*repo)) {
                out.waiting.insert(id, repo.clone());
            } else if let Some(slug) = way.name.slug() {
                out.names.insert(id, slug.to_owned());
            }
        }
        out
    }

    /// What became of the card of each one that waits for it, and the time from which a look at the page has the first of those the hub was silent about
    /// asked for again. `questions` are those of the cards that never came; `verifying`: cards are being read, or are about to be.
    fn unidentified(&self, questions: &HashMap<String, Question>, verifying: bool, now: f64) -> Value {
        let mut participants = Map::new();
        let mut silent = Vec::new();
        for (id, repo) in &self.waiting {
            // absent-ok: a card nobody asked for yet has no question, and that is what `Question::default` says.
            let Question { last, out } = questions.get(repo).copied().unwrap_or_default();
            let word = if verifying && (out || last.due(now)) {
                "reading"
            } else if matches!(last, Attempt::Came(_)) {
                // The hub answered, and not with a card.
                "no_page"
            } else {
                silent.push(last.again(now));
                "no_answer"
            };
            participants.insert((*id).to_string(), json!(word));
        }
        json!({"participants": participants, "again": silent.into_iter().reduce(f64::min)})
    }

    fn numbers(&self) -> BTreeMap<&str, usize> {
        let mut assigned = BTreeMap::new();
        self.names
            .iter()
            .map(|(id, slug)| {
                let next = assigned.len() + 1;
                (*id, *assigned.entry(slug).or_insert(next))
            })
            .collect()
    }

    fn values(&self, source: &str, lookup: impl Fn(&str) -> Option<f64>) -> Map<String, Value> {
        self.names
            .iter()
            .filter_map(|(id, slug)| {
                let score = lookup(Naming::at_site(source, slug))?;
                Some((id.to_string(), json!(score)))
            })
            .collect()
    }

    fn analysis(&self, column: &Value, failed: bool, pending: bool) -> Value {
        let numbers = self.values(QualityIndex::ID, |slug| column.get("numbers")?.get(slug)?.as_f64());
        let error = if failed { Some("read_failed") } else { column.get("error").and_then(Value::as_str) };
        json!({"source":QualityIndex::ID,"at":column.get("at"),"error":error,"loading":pending,"numbers":numbers})
    }

    fn board(&self, source: &str, key: &str, state: Option<&SourceState>) -> Value {
        let reading = state.and_then(|s| s.reading.as_ref());
        let lookup = |slug: &str| reading?.rows.iter().find(|row| row.slug == slug)?.values.get(key)?.get("value")?.as_f64();
        let values = self.values(source, lookup);
        let error = state.filter(|s| !s.error.is_empty()).map(|_| "read_failed");
        let mut out =
            json!({"source":source,"at":state.and_then(|s|s.loaded_at),"error":error,"loading":state.is_some_and(|s|s.loading)});
        if source == Arena::ID {
            let mut numbers = Map::new();
            if let Some(base) = lookup("qwen4-35b-a3b") {
                for (id, rating) in &values {
                    if let Some(elo) = rating.as_f64() {
                        let percent = 100.0 / (1.0 + 10_f64.powf((base - elo) / 400.0));
                        numbers.insert(id.clone(), json!(Coerce::rounded(percent, 1)));
                    }
                }
            } else if error.is_none() && reading.is_some() {
                Coerce::put(&mut out, "error", json!("missing_baseline"));
            }
            Coerce::put(&mut out, "ratings", Value::Object(values));
            Coerce::put(&mut out, "numbers", Value::Object(numbers));
        } else {
            if error.is_none()
                && source == "livebench"
                && reading.is_some_and(|r| !r.rows.iter().any(|row| row.values.contains_key(key)))
            {
                Coerce::put(&mut out, "error", json!("missing_column"));
            }
            Coerce::put(&mut out, "numbers", Value::Object(values));
        }
        out
    }
}

impl Benchmarks<'_> {
    pub(crate) fn nominations(&self, page: &mut Value) {
        KeptReadings::of(self.app).recall();
        BenchRefresh::of(self.app).nominations(Measured::candidates(page).map(|(_, model)| model).collect());
        // The questions first, then whether a pass runs, then the cards. A pass that starts between the looks is seen to run, and a card that comes
        // between them is known: nobody is said to have got no answer while it is on its way.
        let questions = self.app.bench_page.cards.unsaid();
        let verifying = {
            let held = self.app.bench_page.held();
            held.cards_loading || held.pending_cards.is_some()
        };
        // Read the pending bit first: once it is clear, the published columns are visible.
        let pending = self.app.bench_page.held().states.get(QualityIndex::ID).is_some_and(|s| s.loading);
        let cards = self.app.bench_page.cards.said();
        let names = Measured::of(page, &Naming { memory: &self.app.bench, cards: &cards });
        let (columns, failed) = QualityIndex::of(self.app).columns();
        let mut sources = Map::new();
        let held = self.app.bench_page.held();
        for n in page.get("nominations").and_then(Value::as_object).into_iter().flat_map(|rows| rows.values()) {
            let Some(key) = n.get("source").and_then(Value::as_str) else { continue };
            let source = match key {
                "arena_webdev" => Arena::ID,
                "kodus" => Kodus::ID,
                s if s.starts_with("livebench_") => "livebench",
                _ => QualityIndex::ID,
            };
            let mut values = if source == QualityIndex::ID {
                names.analysis(columns.get(key).unwrap_or(&Value::Null), failed, pending)
            } else {
                names.board(source, key, held.states.get(source))
            };
            if verifying {
                Coerce::put(&mut values, "loading", json!(true));
            }
            sources.insert(key.to_string(), values);
        }
        drop(held);
        let unidentified = names.unidentified(&questions, verifying, self.app.now());
        Coerce::put(page, "models", json!(names.numbers()));
        Coerce::put(page, "sources", Value::Object(sources));
        Coerce::put(page, "unidentified", unidentified);
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
