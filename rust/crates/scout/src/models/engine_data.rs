//! The engine's own data folders on this machine (issue #258): what an engine wrote outside the library — Strata's `Strata-data`
//! with its draft layer and packs — which the operator names, the scout weighs, and the caravan never touches.
//!
//! The work shelf (work.rs) is the same kind of fact with different rights: the operator chose that folder too, but the caravan
//! manages it — copies, moves, deletions at his word. These folders are the engine's own: the scout only says what lies in them
//! and how much it weighs, so the board can explain the disk the library's weight does not account for. Nothing here deletes,
//! moves or writes: a folder that is gone is named as gone, not weighed as zero.
//!
//! Where the data lies is the machine's knowledge, not the engine's rule: Strata keeps `Strata-data` beside its home, but a home
//! moves (the caravan installs engines under `~/engines`) and the data stays at the old place. So the operator names the folders,
//! one list per machine, kept in `state.json` as the work folder is.

use crate::errors::AppError;
use crate::models::fetcher::ModelFetcher;
use crate::models::files::{Resolved, Walk};
use crate::state::ScoutState;
use os::clock::Clock;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// The folders the operator named, and what they weigh.
pub struct EngineData {
    state: Arc<ScoutState>,
    clock: Arc<dyn Clock>,
    memo: Mutex<Option<(f64, Value)>>,
}

impl EngineData {
    /// Where the list lives in `state.json`.
    const KEY: &'static str = "engineDataDirs";
    /// How long the weighed figures are reused: the heartbeat and the controller's polls both ask.
    const MEMO_SECONDS: f64 = 20.0;

    /// The reader of this machine's engine data.
    pub fn new(state: &Arc<ScoutState>, clock: Arc<dyn Clock>) -> Self {
        Self { state: Arc::clone(state), clock, memo: Mutex::new(None) }
    }

    /// The folders the operator named, in the order he named them.
    pub fn dirs(&self) -> Vec<PathBuf> {
        // absent-ok: no key is the operator naming no folders — an empty list, not a made-up path.
        let raw = self.state.get(Self::KEY).and_then(|raw| raw.as_array().cloned()).unwrap_or_default();
        raw.iter().filter_map(|raw| raw.as_str()).filter(|path| path.starts_with('/')).map(PathBuf::from).collect()
    }

    /// Names the folders `raw` lists — an empty list forgets them. Each must be an absolute path outside the places the caravan
    /// already counts: a folder inside the model cache or the chosen work folder would be weighed twice, once as the caravan's
    /// own and once as the engine's. Nothing is made, moved or deleted: the folders are the engine's, the scout only looks.
    pub fn set(&self, raw: &Value, cache: &Path, work: Option<&Path>) -> Result<Value, AppError> {
        let asked = raw.as_array().ok_or_else(|| AppError::new("engine data folders must be a list of paths"))?;
        let cache = Resolved::of(cache);
        let work = work.map(Resolved::of);
        let mut dirs: Vec<PathBuf> = Vec::new();
        for item in asked {
            let text = item.as_str().ok_or_else(|| AppError::new("engine data folders must be a list of paths"))?;
            let path = ModelFetcher::expanded(text);
            if !path.is_absolute() {
                return Err(AppError::new(format!("an engine data folder must be an absolute path: {text}")));
            }
            let path = Resolved::of(&path);
            if path.starts_with(&cache) || cache.starts_with(&path) {
                return Err(AppError::new(format!(
                    "an engine data folder may not lie in the model cache's folder {} or hold it: the cache already counts what lies there",
                    cache.display()
                )));
            }
            if let Some(work) = work.as_ref()
                && (path.starts_with(work) || work.starts_with(&path))
            {
                return Err(AppError::new(format!(
                    "an engine data folder may not lie in the SSD cache's folder {} or hold it: the shelf already counts what lies there",
                    work.display()
                )));
            }
            if !dirs.contains(&path) {
                dirs.push(path);
            }
        }
        let said: Vec<String> = dirs.iter().map(|path| path.display().to_string()).collect();
        self.state.change(|doc| {
            if said.is_empty() {
                doc.remove(Self::KEY);
            } else {
                doc.insert(Self::KEY.to_string(), json!(said));
            }
        });
        self.forget_figures();
        Ok(json!({"dirs": said}))
    }

    /// What the board reads: each named folder with its weight and file count, a gone folder named as gone; the total over the
    /// folders that stand. The figures are reused for a few seconds; the list is read each time.
    pub fn facts(&self) -> Value {
        let now = self.clock.monotonic();
        let memo = self.memo.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some((_, figures)) = memo.filter(|(at, _)| now - at <= Self::MEMO_SECONDS) {
            return figures;
        }
        let figures = self.measure();
        *self.memo.lock().unwrap_or_else(PoisonError::into_inner) = Some((now, figures.clone()));
        figures
    }

    /// What was named changes the figures: the next report measures again.
    pub fn forget_figures(&self) {
        *self.memo.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    fn measure(&self) -> Value {
        let dirs = self.dirs();
        let (mut bytes, mut files) = (0u64, 0u64);
        let rows: Vec<Value> = dirs
            .iter()
            .map(|dir| {
                if !dir.is_dir() {
                    return json!({"dir": dir.display().to_string(), "exists": false});
                }
                let found = Walk::files_with_sizes(dir);
                let weight: u64 = found.iter().map(|(_, size)| size).sum();
                bytes += weight;
                files += found.len() as u64;
                json!({"dir": dir.display().to_string(), "exists": true, "bytes": weight, "files": found.len()})
            })
            .collect();
        if dirs.is_empty() { json!({"dirs": rows}) } else { json!({"dirs": rows, "bytes": bytes, "files": files}) }
    }
}
