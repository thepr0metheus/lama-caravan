//! The page's outside readings: one reader per source, each keeping what it read in memory with
//! its version and snapshot. A source that fails says so and keeps its last good reading; it never
//! answers a zero for a number it does not have. Nothing here writes to the disk: the readings are
//! the page's own, and a controller that starts fresh starts empty — an absence the page names.

use super::attempt::Attempt;
use super::cards::CardMemory;
use crate::app::App;
use crate::common::misc::TtlCache;
use plumbing::HttpError;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// One model as a source lists it, with the values it carries. Each value is
/// `{value, version?, snapshot?, cost?, note?}` — the version and snapshot travel WITH the number,
/// because two versions of one benchmark are not comparable and the page must say which it shows.
#[derive(Debug, Clone)]
pub struct SourceRow {
    /// The model's name as the source writes it.
    pub name: String,
    /// The name normalized for matching (dashes, no dots, no kind tail).
    pub slug: String,
    /// Benchmark key → the value with its version and snapshot.
    pub values: Map<String, Value>,
}

/// What one read of a source brought.
#[derive(Debug, Clone)]
pub struct Reading {
    /// The rows, best first where the source ranks them.
    pub rows: Vec<SourceRow>,
    /// The source's own snapshot of this reading (a release date, a publish date); "" when none.
    pub snapshot: String,
}

/// What a read brought when it did not bring the whole: a failure, with as much of a reading as there is all the same.
#[derive(Debug)]
pub struct Shortfall {
    /// What is missing and why, for the source's state.
    pub words: String,
    /// What the page shows meanwhile in the last good reading's place; `None` leaves that one where it is.
    pub rest: Option<Reading>,
}

impl From<String> for Shortfall {
    fn from(words: String) -> Self {
        Self { words, rest: None }
    }
}

/// One source as the page knows it.
#[derive(Default)]
pub struct SourceState {
    /// The last good reading; a failure does not take it away.
    pub reading: Option<Reading>,
    /// When the source last brought the whole of a reading; `None` when it never did.
    pub loaded_at: Option<f64>,
    /// What the last failure said; "" when none.
    pub error: String,
    /// The last time it was read.
    pub tried: Attempt,
    /// Whether it is being read, or waits for the reading that runs to come to it.
    pub loading: bool,
}

impl SourceState {
    /// The state's word: idle before the first read, loading while it is read, then ready with a
    /// reading or error with the last words of a failure — four states, not two.
    pub fn word(&self) -> &'static str {
        match self.tried {
            _ if self.loading => "loading",
            Attempt::Never => "idle",
            Attempt::Came(_) => "ready",
            Attempt::Failed(_) => "error",
        }
    }

    /// Puts down what a read brought, `now`.
    pub fn came(&mut self, came: Result<Reading, Shortfall>, now: f64) {
        self.loading = false;
        match came {
            Ok(reading) => {
                self.reading = Some(reading);
                self.loaded_at = Some(now);
                self.tried = Attempt::Came(now);
                self.error = String::new();
            }
            Err(Shortfall { words, rest }) => {
                self.reading = rest.or(self.reading.take());
                self.tried = Attempt::Failed(now);
                self.error = words;
            }
        }
    }
}

/// The sources' states, and whether a reading of them runs: one lock over both, so that a reading ends in the very breath in which no
/// source waits for it any more.
#[derive(Default)]
pub struct Sources {
    /// Per source, by its id; none of a source nobody has asked for yet.
    pub states: HashMap<String, SourceState>,
    /// Whether a reading runs.
    pub reading: bool,
}

/// What the page's readers keep. One owner (the App), one lock; the refresh thread and the
/// requests meet here and nowhere else.
pub struct PageMemory {
    sources: Mutex<Sources>,
    /// HTML pages, an hour each: the readers parse what the page holds.
    pub html_cache: TtlCache<String, String>,
    /// The cards the caravan's models are named by.
    pub cards: CardMemory,
}

impl Default for PageMemory {
    fn default() -> Self {
        Self::new()
    }
}

impl PageMemory {
    const URL_TTL: f64 = 3600.0;

    /// Empty.
    pub fn new() -> Self {
        Self { sources: Mutex::default(), html_cache: TtlCache::new(Self::URL_TTL), cards: CardMemory::default() }
    }

    /// The states, locked.
    pub fn held(&self) -> MutexGuard<'_, Sources> {
        self.sources.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The values a row carries: how a number is read, and how it is written with what makes it
/// comparable. A struct, not free functions: the page's one rule of what a value is, in one place.
pub struct Values;

impl Values {
    /// A field's number, when the field is there and is one; `None` is an absence, never a zero.
    pub fn number(value: Option<&Value>) -> Option<f64> {
        value.and_then(Coerce::float)
    }

    /// A value as the page carries it: the number, and what makes it comparable.
    pub fn of(number: f64, version: &str, snapshot: &str, cost: Option<f64>, note: &str) -> Value {
        let mut out = Map::new();
        out.insert("value".to_string(), json!(Coerce::rounded(number, 2)));
        if !version.is_empty() {
            out.insert("version".to_string(), json!(version));
        }
        if !snapshot.is_empty() {
            out.insert("snapshot".to_string(), json!(snapshot));
        }
        if let Some(cost) = cost {
            out.insert("cost".to_string(), json!(Coerce::rounded(cost, 4)));
        }
        if !note.is_empty() {
            out.insert("note".to_string(), json!(note));
        }
        Value::Object(out)
    }
}

/// The readers' shared fetches. JSON goes through the quality machinery's cache (one fact: a URL
/// is read once an hour); HTML has the page's own, because the quality readers keep theirs private.
pub struct PageFetch<'app> {
    app: &'app App,
}

impl<'app> PageFetch<'app> {
    const TIMEOUT: Duration = Duration::from_secs(30);
    const BROWSER: &'static str =
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36";

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// A JSON document, cached; `Err(words)` when it did not come or is no document.
    pub fn json(&self, url: &str) -> Result<Value, String> {
        self.json_within(url, Self::TIMEOUT).map_err(|error| error.to_string())
    }

    /// The same, asked for up to `tries` times, each of them `patience` long: for a server that leaves a question unanswered now and then. One
    /// that says it is asked too much is left alone: the next reading asks it.
    pub fn json_in_tries(&self, url: &str, tries: usize, patience: Duration) -> Result<Value, String> {
        let mut words = String::new();
        for _ in 0..tries {
            match self.json_within(url, patience) {
                Ok(raw) => return Ok(raw),
                Err(refused @ HttpError::Status(429, _)) => return Err(refused.to_string()),
                Err(why) => words = why.to_string(),
            }
        }
        Err(format!("{words} (asked {tries} times, {} s each)", patience.as_secs()))
    }

    fn json_within(&self, url: &str, patience: Duration) -> Result<Value, HttpError> {
        let raw = super::Benchmarks::of(self.app).asked(url, patience, "")?;
        if !raw.is_object() && !raw.is_array() {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "not a JSON document").into());
        }
        Ok(raw)
    }

    /// A JSON document asked with a POST body (the Terminal-Bench registry reads this way).
    pub fn json_post(&self, url: &str, body: &Value) -> Result<Value, String> {
        let fields =
            [("Content-Type", "application/json".to_string()), ("User-Agent", super::Benchmarks::USER_AGENT.to_string())];
        let sent = serde_json::to_vec(body).map_err(|error| error.to_string())?;
        let raw = self.app.http.json("POST", url, &fields, &sent, Self::TIMEOUT).map_err(|error| error.to_string())?;
        if !raw.is_object() && !raw.is_array() {
            return Err("not a JSON document".to_string());
        }
        Ok(raw)
    }

    /// A page's text, an hour in memory; `Err(words)` when it did not come.
    pub fn html(&self, url: &str) -> Result<String, String> {
        let memory = &self.app.bench_page;
        if let Some(hit) = memory.html_cache.get(&url.to_string(), self.app.now(), None) {
            return Ok(hit);
        }
        let fields = [("User-Agent", Self::BROWSER.to_string())];
        let fetched = self.app.http.following_with(url, &fields, Self::TIMEOUT);
        let raw = fetched.map_err(|error| error.to_string())?.text(64 << 20).map_err(|error| error.to_string())?;
        let text = String::from_utf8_lossy(&raw).into_owned();
        memory.html_cache.put(url.to_string(), text.clone(), self.app.now());
        Ok(text)
    }

    /// Bytes of a file (the OSWorld table is an xlsx); no cache — it is read once a refresh.
    pub fn bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        let fields = [("User-Agent", Self::BROWSER.to_string())];
        let fetched = self.app.http.following_with(url, &fields, Self::TIMEOUT);
        let raw = fetched.map_err(|error| error.to_string())?.text(64 << 20).map_err(|error| error.to_string())?;
        Ok(raw)
    }
}

/// A CSV as the sources publish it: the first line names the fields, quotes keep a comma whole.
pub struct Csv;

impl Csv {
    /// Every row's fields, the header first.
    pub fn rows(text: &str) -> Vec<Vec<String>> {
        text.lines().filter(|line| !line.trim().is_empty()).map(Self::line).collect()
    }

    /// One line's fields.
    fn line(line: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut field = String::new();
        let mut quoted = false;
        let mut letters = line.chars().peekable();
        while let Some(letter) = letters.next() {
            match letter {
                '"' if quoted && letters.peek() == Some(&'"') => {
                    field.push('"');
                    letters.next();
                }
                '"' => quoted = !quoted,
                ',' if !quoted => out.push(std::mem::take(&mut field)),
                _ => field.push(letter),
            }
        }
        out.push(field);
        out
    }

    /// A row's field by the header's name; `None` when the header names none such.
    pub fn field<'row>(header: &[String], row: &'row [String], name: &str) -> Option<&'row str> {
        let at = header.iter().position(|said| said == name)?;
        row.get(at).map(String::as_str)
    }
}
