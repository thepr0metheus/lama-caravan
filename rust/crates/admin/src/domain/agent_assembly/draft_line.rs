//! The engine ID an agent's draft runs on, read as the build window reads it (#721): an engine the caravan's code does not describe as a
//! runner is drafted on where its ID keeps its own start line (#719), and the start goes by that line. The draft keeps values where the
//! line keeps them (`OwnLine::values_kept`), says why the line refuses a start now in the window's words (`LineRefusal`), says a model
//! of a format the ID does not declare it reads, which the window does not offer (`format_reason`), and hands the start the ID — the
//! start reads the line by it.

use super::draft_model::DraftModel;
use crate::domain::engine_ids::{EngineIdRow, EngineIds, OwnLine};
use crate::domain::runner::RunnerRegistry;
use crate::store::agent_access::AgentCall;
use crate::store::base::Document;
use rules::AppError;
use serde_json::{Value, json};

/// The engine ID of one draft's engine, with its own line or none.
pub(super) struct DraftLine {
    /// The ID the draft runs on where it keeps its own start line.
    row: Option<EngineIdRow>,
    /// Whether the draft keeps alias values (`OwnLine::values_kept`).
    keeps_values: bool,
    /// Whether the registry describes the engine: an engine it does not stands as its line's start reads it (`standing`).
    known: bool,
}

impl DraftLine {
    /// The saved cell of the agent's draft `draft`; none for a new draft, or one with no cell yet.
    pub(super) fn slot<'d>(doc: &'d Document, call: &AgentCall<'_>, draft: Option<&str>) -> Result<Option<&'d Value>, AppError> {
        let row = draft.map(|id| super::AgentDrafts::owned(doc, id, call)).transpose()?.flatten();
        Ok(row.and_then(|row| row["cellId"].as_str()).and_then(|id| doc.get("topology")?.get("serverSlots")?.get(id)))
    }

    /// The ID a draft of `engine` runs on (`EngineIds::existing_for_engine`, the one its saved cell `slot` keeps first): 404 "Unknown
    /// engine" for an engine the registry does not describe and no ID of which keeps its own line.
    pub(super) fn of(doc: &Document, registry: &RunnerRegistry, slot: Option<&Value>, engine: &str) -> Result<Self, AppError> {
        let row = EngineIds::existing_for_engine(doc, registry, slot, engine)?.filter(|row| row.launch.is_some());
        let known = registry.knows(engine);
        if !known && row.is_none() {
            return Err(AppError::with_status("Unknown engine", 404));
        }
        let keeps_values = OwnLine::values_kept(row.as_ref(), registry.get(engine));
        Ok(Self { row, keeps_values, known })
    }

    /// Whether the draft keeps alias values.
    pub(super) fn keeps_values(&self) -> bool {
        self.keeps_values
    }

    /// Why the line refuses a start now, as the build window's card says it (`LineRefusal::word`); none where it may start.
    pub(super) fn reason(&self) -> Option<Value> {
        let refusal = self.row.as_ref()?.launch.as_ref()?.refusal()?;
        Some(json!({"code": "engine_line_refused", "engineId": self.row.as_ref()?.number, "refusal": refusal.word()}))
    }

    /// Why the ID does not take the draft's model (#721): the ID keeps its own line for an engine the registry does not describe and declares
    /// the weight formats its engine reads (#719 step 4), and the caravan's word for the format of the model's file (`WeightFormats::of_name`,
    /// the `format` of its row of the library) is none of them — the build window offers no such file (`OwnLine.formatWhy` of the page).
    /// None for an ID that declares none, for an engine the registry describes, and for a word of the engine's own, which is no file.
    pub(super) fn format_reason(&self, registry: &RunnerRegistry, model: &DraftModel) -> Option<Value> {
        let row = self.row.as_ref().filter(|row| !self.known && !row.weight_formats.is_empty())?;
        let DraftModel::Library { path, .. } = model else {
            return None;
        };
        let format = registry.weight_formats().of_name(path).map(str::to_string);
        if format.as_ref().is_some_and(|format| row.weight_formats.contains(format)) {
            return None;
        }
        Some(json!({"code": "engine_id_format", "engineId": row.number, "formats": row.weight_formats, "format": format}))
    }

    /// The engine on the machine for an engine the registry does not describe: not known whether its folder stands there — the line's
    /// start reads it (`AdapterAssets::engine_home`), and refuses nothing for an engine no package holds. None for an engine the registry
    /// describes: `EngineStanding` reads it.
    pub(super) fn standing(&self, engine: &str) -> Option<Value> {
        let row = self.row.as_ref().filter(|_| !self.known)?;
        Some(
            json!({"id": engine, "installed": "unknown", "version": row.version.exact(), "use": null, "reasons": [], "unknowns": []}),
        )
    }

    /// What a start of a draft that keeps no values is handed beside its config: the ID of its line, which the start reads the line by;
    /// nothing for a draft on its runner alone.
    pub(super) fn build(&self) -> Value {
        self.row.as_ref().map_or_else(|| json!({}), |row| json!({"engineId": row.number}))
    }
}
