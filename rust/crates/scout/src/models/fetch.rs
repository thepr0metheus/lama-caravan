//! What one fetch of a model's file is asked: for which start, with what of the whole copy before it, and what that start does with the copies it found here.

use super::fetcher::ModelFetcher;
use super::own_copy::OwnCopies;
use super::wanted::{Told, Wanted};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// Where one file sits in the whole copy of a start: the bytes of the plan's files before it, and the whole plan's bytes. The cell's bar counts
/// the whole volume it must bring (every part, the projector, the draft), not the file it is on (issue #262).
pub type Whole = (u64, u64);

/// What one fetch is asked.
#[derive(Debug, Clone, Default)]
pub struct Fetch {
    /// Whether its progress is the cell's.
    pub report: bool,
    /// The short name shown during the copy; its file's name when empty.
    pub label: String,
    /// Whether a copy here is good enough.
    pub use_cache: bool,
    /// The cell it is for.
    pub cell: String,
    /// Where the controller reads it.
    pub hint: Option<Value>,
    /// The whole copy of this start, by the path of each of its files: (bytes before it, whole bytes). A fetch of one file outside a start carries none.
    pub plan: Option<Arc<BTreeMap<String, Whole>>>,
    /// This file's own place in the whole copy, resolved from `plan` by the file's path.
    pub whole: Option<Whole>,
    /// Whether whoever asked still wants it.
    pub wanted: Wanted,
    /// What whoever asked is told of it.
    pub told: Told,
    /// What this start does with the whole copies it found here. A fetch of one file outside a start carries none, and asks for itself.
    pub(super) own: Option<Arc<OwnCopies>>,
}

impl Fetch {
    /// The short name of the part with the number `at` of the `count` a model has: the name the start gave for the first, or for the model.
    pub(super) fn label_of(&self, part: &str, at: usize, count: usize) -> String {
        match (at, count) {
            (0, _) if !self.label.is_empty() => self.label.clone(),
            (0, _) => ModelFetcher::name_of(Path::new(part)),
            _ => format!("{} ({}/{count})", ModelFetcher::name_of(Path::new(part)), at + 1),
        }
    }
}
