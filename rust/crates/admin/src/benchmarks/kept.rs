//! What the page read outside, kept on the disk (#783): the words of the models' cards and the last tables of LiveBench, LMArena and Kodus. A
//! controller that starts has the scores the one before it had. The index of Artificial Analysis has a file of its own (`quality.rs`).
//!
//! Each record bears the time it was read, and stands as long as it would in memory (`Attempt`). What did not come is not written. A file
//! that does not read costs the page its scores until they are read anew, and nothing else.

use super::attempt::Attempt;
use super::cards::Said;
use super::refresh::BenchRefresh;
use super::sources::{Reading, SourceRow, SourceState};
use crate::app::App;
use crate::models::hf::CardBase;
use files::AtomicFile;
use plumbing::Log;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

/// What a run of the controller knows of the file.
#[derive(Default)]
pub(super) struct KeptFile {
    /// The file was looked at: once a run, for the page's first answer.
    recalled: OnceLock<()>,
    /// Why the last write failed; `None` when it did not. Whoever writes holds it meanwhile, so that no older copy lands over a newer one. It is
    /// taken before the page's locks, never under one.
    failure: Mutex<Option<String>>,
}

/// The file.
pub(super) struct KeptReadings<'app> {
    app: &'app App,
}

impl<'app> KeptReadings<'app> {
    /// What its records mean. A file of another kind is not taken. Raise it when that changes. A reader that takes one more column of its site
    /// changes it too: a table kept without the column would say for twelve hours that the site has none.
    const KIND: u64 = 1;
    /// For how many days a card is kept that nobody asks for: the file does not grow with every model that ever was here.
    const UNASKED: f64 = 90.0;

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn path(&self) -> &'app Path {
        &self.app.paths.outside_marks_cache
    }

    /// Has what the file says known, at the first call of a run and before anything is read. Whoever asks for the page at that moment too
    /// waits for the same look.
    pub fn recall(&self) {
        self.app.bench_page.kept.recalled.get_or_init(|| {
            if let Err(words) = self.load() {
                Log::line(&format!("benchmarks page: no outside scores are taken from {}: {words}", self.path().display()));
            }
        });
    }

    /// Puts down what the file says, or tells why it says nothing.
    fn load(&self) -> Result<(), String> {
        let raw = std::fs::read(self.path()).map_err(|error| error.to_string())?;
        let kept: Value = serde_json::from_slice(&raw).map_err(|error| error.to_string())?;
        if kept.get("kind").and_then(Value::as_u64) != Some(Self::KIND) {
            return Err("it is of another kind".to_string());
        }
        let now = self.app.now();
        let cards = kept.get("cards").and_then(Value::as_object).into_iter().flatten();
        let cards = cards.filter_map(|(repo, record)| Some((repo.clone(), Self::card(record, now)?))).collect();
        let sources = kept.get("sources").and_then(Value::as_object);
        let state = |id: &'static str| Some((id.to_string(), self.source(sources?.get(id)?, now)?));
        let states: Vec<_> = BenchRefresh::ids().filter_map(state).collect();
        self.app.bench_page.cards.recall(cards);
        self.app.bench_page.held().states.extend(states);
        Ok(())
    }

    /// Writes what is known now, where the file does not say it already. For the threads that read, after each part they are done with.
    pub fn save(&self) {
        if let Some(line) = self.write() {
            Log::line(&line);
        }
    }

    /// The same; gives what the log is to say. A failure that lasts is said once.
    fn write(&self) -> Option<String> {
        let mut failure = self.app.bench_page.kept.failure.lock().unwrap_or_else(PoisonError::into_inner);
        let body = self.body()?;
        let same = std::fs::read(self.path()).is_ok_and(|kept| kept == body.as_bytes());
        let written = if same { Ok(()) } else { AtomicFile::write(self.path(), body.as_bytes()) };
        let words = written.err().map(|error| error.to_string());
        let before = std::mem::replace(&mut *failure, words.clone());
        let news = words.filter(|words| before.as_ref() != Some(words))?;
        Some(format!("benchmarks page: the outside scores are not kept in {}: {news}", self.path().display()))
    }

    /// The file's text; none while nothing came. The page's locks are held for a copy each.
    fn body(&self) -> Option<String> {
        let cards = self.app.bench_page.cards.dated();
        let states: Vec<_> = {
            let held = self.app.bench_page.held();
            let came = |id| held.states.get(id).and_then(|state| Some((id, state.loaded_at?, state.reading.clone()?)));
            BenchRefresh::ids().filter_map(came).collect()
        };
        if cards.is_empty() && states.is_empty() {
            return None;
        }
        let cards: Map<String, Value> = cards.into_iter().map(|(repo, said)| (repo, Self::card_record(&said))).collect();
        let sources: Map<String, Value> =
            states.into_iter().map(|(id, at, reading)| (id.to_string(), Self::source_record(at, &reading))).collect();
        Some(json!({"kind": Self::KIND, "cards": cards, "sources": sources}).to_string())
    }

    /// A card's record. The words are the file's own: a variant may be renamed, and the file outlives that.
    fn card_record(said: &Said) -> Value {
        let (says, of): (&str, Vec<&String>) = match &said.base {
            CardBase::Unsaid => ("unsaid", Vec::new()),
            CardBase::Packed(base) => ("packed", vec![base]),
            CardBase::Several => ("several", Vec::new()),
            CardBase::Changed(bases) => ("changed", bases.iter().collect()),
            CardBase::Pruned => ("pruned", Vec::new()),
        };
        json!({"at": said.at, "asked": said.asked, "says": says, "of": of})
    }

    /// The card of a record; none of one that does not read, says a word this controller does not know, or was not asked for in a long time.
    fn card(record: &Value, now: f64) -> Option<Said> {
        let time = |name: &str| record.get(name).and_then(Value::as_f64);
        let (at, asked) = (time("at")?, time("asked")?);
        let of: Option<Vec<String>> =
            record.get("of")?.as_array()?.iter().map(|base| base.as_str().map(str::to_string)).collect();
        let base = match (record.get("says")?.as_str()?, of?.as_slice()) {
            ("unsaid", []) => CardBase::Unsaid,
            ("packed", [base]) => CardBase::Packed(base.clone()),
            ("several", []) => CardBase::Several,
            ("changed", bases) => CardBase::Changed(bases.iter().cloned().collect()),
            ("pruned", []) => CardBase::Pruned,
            _ => return None,
        };
        let today = Said::day(now);
        (today - asked <= Self::UNASKED).then(|| Said { base, at: at.min(now), asked: asked.min(today) })
    }

    /// A table's record. A row's `slug` is not in it: it is what the rule of names makes of the name, and the rule may change.
    fn source_record(at: f64, reading: &Reading) -> Value {
        let rows: Vec<Value> = reading.rows.iter().map(|row| json!({"name": row.name, "values": row.values})).collect();
        json!({"at": at, "snapshot": reading.snapshot, "rows": rows})
    }

    /// The source of a record; none when one of its rows does not read: a table cut short would rank its models wrongly.
    fn source(&self, record: &Value, now: f64) -> Option<SourceState> {
        let at = record.get("at")?.as_f64()?.min(now);
        let snapshot = record.get("snapshot")?.as_str()?.to_string();
        let row = |row: &Value| {
            let (name, values) = (row.get("name")?.as_str()?, row.get("values")?.as_object()?);
            Some(SourceRow { name: name.to_string(), slug: self.app.bench.page_slug(name), values: values.clone() })
        };
        let rows: Vec<SourceRow> = record.get("rows")?.as_array()?.iter().map(row).collect::<Option<_>>()?;
        let reading = Some(Reading { rows, snapshot }).filter(|reading| !reading.rows.is_empty());
        reading.map(|reading| SourceState {
            reading: Some(reading),
            loaded_at: Some(at),
            tried: Attempt::Came(at),
            ..SourceState::default()
        })
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
