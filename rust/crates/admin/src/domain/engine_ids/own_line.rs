//! An engine ID that starts by its own line (#719) as the build window reads it (#721).
//!
//! The controller starts a build on such an ID by the ID's line (`ScoutStart::engine_id_launch_part`), whether or not the caravan's
//! code describes its engine as a runner. The build window offers the ID by what this says of it: whether a start on the line is
//! refused now and why (`LineRefusal`), the build field the model file goes in, and whether its builds keep alias values. The start
//! reads the same facts from here, so the window never offers what the start refuses, nor refuses what the start takes.

use super::{EngineIdLaunch, EngineIdRow, LineRefusal};
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::Runner;
use serde_json::{Value, json};

/// The start line of an engine ID with the runner the controller picks for the ID's engine (`RunnerRegistry::get`: the stand-in row of
/// an engine the caravan's code does not describe).
pub struct OwnLine<'a> {
    launch: &'a EngineIdLaunch,
    runner: &'a dyn Runner,
}

impl<'a> OwnLine<'a> {
    /// The line of `row` with `runner`; none for an ID that starts by its runner alone.
    pub fn of(row: &'a EngineIdRow, runner: &'a dyn Runner) -> Option<Self> {
        row.launch.as_ref().map(|launch| Self { launch, runner })
    }

    /// The runner the line starts with.
    pub fn runner(&self) -> &dyn Runner {
        self.runner
    }

    /// Whether a build on the line keeps alias values: its runner starts from them, or the line names `{commands}`.
    pub fn keeps_values(&self) -> bool {
        self.runner.starts_from_commands() || self.launch.uses_commands()
    }

    /// Whether a build of `runner` on engine ID `row` keeps alias values: its line's word where the ID has its own line (`keeps_values`),
    /// its runner's else. The save, the start, the build window's form and an agent's draft read this one answer.
    pub fn values_kept(row: Option<&'a EngineIdRow>, runner: &'a dyn Runner) -> bool {
        match row.and_then(|row| Self::of(row, runner)) {
            Some(line) => line.keeps_values(),
            None => runner.starts_from_commands(),
        }
    }

    /// Where a build of `runner` with the settings `config` on engine ID `row` says that it is ready: where the ID's own line says it, whatever its
    /// engine's says, else by its runner (`Runner::health_path`). One fact for its start, which tells it to the machine, and for whoever asks the
    /// build itself (`EngineIds::health_path`): a reader that knew only the runner took such a build for ready once its port listened (#755).
    pub fn health_path(row: Option<&EngineIdRow>, runner: &dyn Runner, config: &BuildFields) -> String {
        row.and_then(|row| row.launch.as_ref()).map_or_else(|| runner.health_path(config), |launch| launch.health.clone())
    }

    /// Whether the line takes the build's own words (`{extra}`).
    pub fn takes_own_words(&self) -> bool {
        self.launch.uses_extra()
    }

    /// What the build window reads of the line (`ownLine` of the ID's row of `GET /api/aliases`, and of a kept build's row of the board,
    /// `GET /api/topology`): why a start on it is refused now (`LineRefusal::word`, null when it may start), the build field its model file
    /// goes in, which the start reads it from, and the fields its runner keeps each role in (`RunnerRow::role_fields`, a registry row's
    /// rule), by which a plan of the machine's map places a build on the line (the review of !1202, finding 1).
    pub fn form(&self) -> Value {
        json!({
            "refusal": self.launch.refusal().map(LineRefusal::word),
            "modelField": self.runner.row().model_field,
            "roleFields": self.runner.row().role_fields(),
        })
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
