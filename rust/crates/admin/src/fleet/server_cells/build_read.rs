//! A build as somebody read it, for one that is slow with what it read: a start keeps its record when the build runs, a machine answers about the files
//! of a build a minute after it was asked. What was done by that reading is no word on what was saved since.

use super::save::{BuildBefore, CheckedCommands};
use crate::app::App;
use crate::domain::aliases::BuildValues;
use crate::store::base::Document;
use serde_json::Value;

/// A build of the document, with what its line is laid from beside it: which files it reads follows from these.
pub(crate) struct BuildRead {
    slot: Value,
    commands: Option<CheckedCommands>,
}

impl BuildRead {
    /// The build `slot` as `doc` keeps it.
    pub(crate) fn of(app: &App, doc: &Document, slot: &Value) -> Self {
        Self { slot: slot.clone(), commands: CheckedCommands::of(doc, &app.runners, slot).ok() }
    }

    /// The build as it was read.
    pub(crate) fn slot(&self) -> &Value {
        &self.slot
    }

    /// Whether the files it reads may be others by `doc`, which keeps it as `now`: the build was saved anew, or its engine ID, or an alias of its line.
    /// The machine it stands on says nothing of them.
    pub(crate) fn outdated(&self, app: &App, doc: &Document, now: Option<&Value>) -> bool {
        now.is_none_or(|now| Self::saved_anew(&self.slot, now))
            || CheckedCommands::of(doc, &app.runners, &self.slot).ok() != self.commands
    }

    /// Whether the document keeps another build than `read` now, `now`: it was saved anew, went to another machine, or is kept no more.
    pub(super) fn changed(read: &Value, now: Option<&Value>) -> bool {
        now.is_none_or(|now| now.get("hostId") != read.get("hostId") || Self::saved_anew(read, now))
    }

    /// Whether its fields, its engine ID, its values or its model are not what they were.
    fn saved_anew(read: &Value, now: &Value) -> bool {
        BuildBefore::of(now) != BuildBefore::of(read)
            || [BuildValues::KEY, "model"].into_iter().any(|key| now.get(key) != read.get(key))
    }
}
