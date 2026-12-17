//! A shelf's settings, and its log of what was started.

use crate::errors::AppError;
use crate::log::Thousands;
use crate::state::ScoutState;
use os::clock::Clock;
use rules::{Coerce, StorePath};
use serde_json::{Map, Value, json};
use std::sync::Arc;

/// The setting: how many of the last started models the cache keeps.
pub struct CacheKeep {
    state: Arc<ScoutState>,
}

impl CacheKeep {
    /// The setting in this state.
    pub fn new(state: Arc<ScoutState>) -> Self {
        Self { state }
    }

    const MIN: i64 = 1;
    const MAX: i64 = 5;
    const DEFAULT: i64 = 1;
    const KEY: &'static str = "cacheKeep";

    fn sound(raw: &Value) -> Option<i64> {
        raw.as_i64().filter(|count| (Self::MIN..=Self::MAX).contains(count))
    }

    /// How many: the operator's, or one until he says.
    pub fn value(&self) -> i64 {
        self.state.get(Self::KEY).as_ref().and_then(Self::sound).unwrap_or(Self::DEFAULT)
    }

    /// Keep `raw` models. A whole number from 1 to 5: a string, a bool, 0 and 6 are refused, not rounded into one.
    pub fn set(&self, raw: &Value) -> Result<i64, AppError> {
        let keep = Self::sound(raw)
            .ok_or_else(|| AppError::new(format!("keep must be a whole number from {} to {}", Self::MIN, Self::MAX)))?;
        self.state.change(|doc| doc.insert(Self::KEY.to_string(), json!(keep)));
        Ok(keep)
    }
}

/// The setting: how much a shelf's models may take in all, in bytes. The model cache's is `None` until the operator chooses — a size nobody chose is not made up for him; the SSD cache
/// has one from the start, the owner's 300 GB (shelf.rs).
pub struct CacheBudget {
    state: Arc<ScoutState>,
    key: &'static str,
    default: Option<i64>,
}

impl CacheBudget {
    /// The setting kept under `key` in this state, `default` until the operator chooses.
    pub fn new(state: Arc<ScoutState>, key: &'static str, default: Option<i64>) -> Self {
        Self { state, key, default }
    }

    /// A gibibyte at least: a smaller budget keeps no model a cell could run.
    const MIN: i64 = 1 << 30;
    /// A bound against a typo, not a rule. The rule over a budget is its disk's (#164, `Space::bound`), and this one holds
    /// only where the disk does not say a number of its own.
    const MAX: i64 = 1 << 50;

    /// A whole number of at least `MIN`: the shape of a number the operator may mean. The ceiling over it is not a question
    /// of shape and is asked apart (`CacheBudget::set`), so that the words of a refusal can name the ceiling that held.
    fn whole(raw: &Value) -> Option<i64> {
        raw.as_i64().filter(|bytes| *bytes >= Self::MIN)
    }

    /// A setting as this scout's state may hold one: a shape within the bound against a typo. A number above it is a broken
    /// `state.json`, not a budget, and reading it as one would let a typo rule a shelf.
    fn sound(raw: &Value) -> Option<i64> {
        Self::whole(raw).filter(|bytes| *bytes <= Self::MAX)
    }

    /// The budget the operator chose, else the shelf's own; `None` for a cache nobody chose one for.
    pub fn value(&self) -> Option<i64> {
        self.chosen().or(self.default)
    }

    /// The budget the operator chose, when he did.
    pub fn chosen(&self) -> Option<i64> {
        self.state.get(self.key).as_ref().and_then(Self::sound)
    }

    /// Keep at most `raw` bytes of models; `null` takes the operator's budget off, and the shelf's own rules again —
    /// `null` is never refused, whatever `max` says, since taking a limit off takes no space.
    /// `max` is the bound the shelf's disk can give it (#164), when the disk says one: a limit above it limits nothing, the
    /// shelf reaching the end of the disk before it reaches the limit, so the number is refused in words that say that
    /// bound. Where the disk says nothing, only `MAX` holds — a bound against a typo, not a rule — and the refusal says
    /// that too: a number nobody measured is not blamed on the disk that never spoke.
    pub fn set(&self, raw: &Value, max: Option<u64>) -> Result<Option<i64>, AppError> {
        if raw.is_null() {
            self.state.change(|doc| doc.remove(self.key));
            return Ok(self.default);
        }
        let bytes = Self::whole(raw).ok_or_else(|| {
            AppError::new(format!("budgetBytes must be a whole number of bytes of at least {} (1 GiB), or null", Self::MIN))
        })?;
        // Which ceiling holds: the shelf's disk, when it named one this side of the bound against a typo; that bound
        // otherwise. The words say which, since a number nobody measured is not blamed on the disk that never spoke.
        let (top, of_disk) = match max.and_then(|bound| i64::try_from(bound).ok()) {
            Some(disk) if disk <= Self::MAX => (disk, true),
            _ => (Self::MAX, false),
        };
        if bytes > top {
            let size = format!("{} ({:.1} GB)", Thousands::of(top), top as f64 / f64::from(1u32 << 30));
            return Err(AppError::new(if of_disk {
                format!(
                    "budgetBytes is more than this shelf's disk can give it: at most {size} — a limit above the disk limits nothing, since the disk ends first"
                )
            } else {
                format!(
                    "budgetBytes is more than a budget of this shelf may be: at most {size} — this shelf's disk did not say what it can give, so only the bound against a typo holds"
                )
            }));
        }
        self.state.change(|doc| doc.insert(self.key.to_string(), json!(bytes)));
        Ok(Some(bytes))
    }
}

/// What was started, newest first: for each model its files as the controller named them (the first is the model itself), the cell that started it, when, and whether the start got as far as a
/// running process.
pub struct ModelUses {
    state: Arc<ScoutState>,
    clock: Arc<dyn Clock>,
    key: &'static str,
}

impl ModelUses {
    /// The log kept under `key` in this state: each shelf keeps its own.
    pub fn new(state: Arc<ScoutState>, clock: Arc<dyn Clock>, key: &'static str) -> Self {
        Self { state, clock, key }
    }

    pub(super) const LIMIT: usize = 20;

    fn sound(entry: &Value) -> bool {
        let files = entry.get("files").and_then(Value::as_array);
        files
            .is_some_and(|files| !files.is_empty() && files.iter().all(|file| file.as_str().is_some_and(|name| !name.is_empty())))
    }

    fn sound_of(doc: &Map<String, Value>, key: &str) -> Vec<Value> {
        doc.get(key).and_then(Value::as_array).into_iter().flatten().filter(|entry| Self::sound(entry)).cloned().collect()
    }

    fn first_file(entry: &Value) -> Option<&str> {
        entry.get("files").and_then(|files| files.get(0)).and_then(Value::as_str)
    }

    /// The cell an entry was started by.
    pub fn cell_of(entry: &Value) -> Option<&str> {
        entry.get("cell").and_then(Value::as_str)
    }

    /// The entries that read, newest first.
    pub fn entries(&self) -> Vec<Value> {
        self.state.read(|doc| Self::sound_of(doc, self.key))
    }

    /// A start asks for these files. The entry stands at the front from this moment, not `ok` yet, except that a model which has run before keeps the word it earned: a start that fails does not
    /// unmake the model that worked.
    pub fn begin(&self, cell: &str, files: &[String]) {
        let names: Vec<&str> = files.iter().map(|file| Coerce::strip(file)).filter(|name| !name.is_empty()).collect();
        let Some(first) = names.first().copied() else {
            return;
        };
        let at = self.clock.epoch() as i64;
        self.state.change(|doc| {
            let current = Self::sound_of(doc, self.key);
            let previous = current.iter().find(|entry| Self::first_file(entry) == Some(first) && Coerce::truthy(entry.get("ok")));
            let ran = previous.is_some();
            let last = previous.and_then(|entry| entry.get("lastRun").or_else(|| entry.get("at")));
            let mut kept = vec![json!({"files":names,"cell":cell,"at":at,"ok":ran,"lastRun":last})];
            kept.extend(current.into_iter().filter(|entry| Self::first_file(entry) != Some(first)));
            kept.truncate(Self::LIMIT);
            doc.insert(self.key.to_string(), Value::Array(kept));
        });
    }

    /// The start of `cell` got as far as a running process: its newest entry is a model that ran.
    pub fn commit(&self, cell: &str) {
        self.state.change(|doc| {
            let mut entries = doc.get_mut(self.key).and_then(Value::as_array_mut);
            let list = entries.iter_mut().flat_map(|list| list.iter_mut());
            if let Some(Value::Object(entry)) =
                list.filter(|entry| Self::sound(entry)).find(|entry| Self::cell_of(entry) == Some(cell))
            {
                entry.insert("ok".to_string(), json!(true));
                entry.insert("lastRun".into(), json!(self.clock.epoch() as i64));
            }
        });
    }

    /// The files the log names at `from` in the library, named at `to` from now on (issue #216): a renamed copy keeps its model's place
    /// in what the shelf keeps, and a copy left at the old path keeps none and goes with the next trim. Two entries that come to name one
    /// model are one, the newer.
    pub fn follow(&self, from: &str, to: &str) {
        self.state.change(|doc| {
            let mut kept: Vec<Value> = Vec::new();
            for mut entry in Self::sound_of(doc, self.key) {
                if let Some(Value::Array(files)) = entry.get_mut("files") {
                    for file in files.iter_mut() {
                        if let Some(moved) = file.as_str().and_then(|name| StorePath::moved(name, from, to)) {
                            *file = json!(moved);
                        }
                    }
                }
                if !kept.iter().any(|newer| Self::first_file(newer) == Self::first_file(&entry)) {
                    kept.push(entry);
                }
            }
            doc.insert(self.key.to_string(), Value::Array(kept));
        });
    }

    /// The newest `count` models that ran.
    pub fn newest(&self, count: usize) -> Vec<Value> {
        self.entries().into_iter().filter(|entry| Coerce::truthy(entry.get("ok"))).take(count).collect()
    }
}
