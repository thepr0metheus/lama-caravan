//! The cells stopped on this machine since their last start (issue #755). A stopped cell leaves the table and the registry, and so does one whose
//! start was lost with its scout — its files were still coming when the scout was restarted. By its absence alone nobody who waits for a cell can
//! tell the two apart: the first is somebody's will, the second wants its start again.

use crate::state::ScoutState;
use serde_json::{Map, Value, json};
use std::sync::Arc;

/// Their names in the order of the stops, kept in `state.json`: a scout restarted right after a stop still says it.
pub struct StoppedCells {
    state: Arc<ScoutState>,
}

impl StoppedCells {
    const KEY: &'static str = "stopped";
    /// How many are kept, the latest: a deleted cell is stopped too, and no start of it ever takes its name away.
    const KEPT: usize = 100;

    /// The list of this state.
    pub(super) fn new(state: Arc<ScoutState>) -> Self {
        Self { state }
    }

    /// The names.
    pub fn names(&self) -> Vec<String> {
        self.state.read(Self::read)
    }

    fn read(doc: &Map<String, Value>) -> Vec<String> {
        let said = doc.get(Self::KEY).and_then(Value::as_array).into_iter().flatten();
        said.filter_map(Value::as_str).map(str::to_string).collect()
    }

    /// The cell `id` was stopped: the last of them.
    pub(super) fn add(&self, id: &str) {
        self.without(id, |names| {
            names.push(id.to_string());
            names.drain(..names.len().saturating_sub(Self::KEPT));
        });
    }

    /// A start of the cell `id` was taken.
    pub(crate) fn remove(&self, id: &str) {
        if self.names().iter().any(|name| name == id) {
            self.without(id, |_| {});
        }
    }

    fn without(&self, id: &str, then: impl FnOnce(&mut Vec<String>)) {
        self.state.change(|doc| {
            let mut names = Self::read(doc);
            names.retain(|name| name != id);
            then(&mut names);
            doc.insert(Self::KEY.to_string(), json!(names));
        });
    }
}

#[cfg(test)]
mod tests;
