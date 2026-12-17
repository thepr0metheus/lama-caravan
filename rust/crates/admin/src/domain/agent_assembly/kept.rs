//! A kept assembly as an agent's grant names it (issue #289): its machine, its engine, its model and the cards its settings land on, by
//! the UUIDs of the machine's current report. The cards are the runner's own reading of the settings (`Runner::cards`), so a grant of
//! one card never covers an assembly that lands on another; settings that say no cards at all name no target, and nothing is started.

use super::engine::EngineStanding;
use super::fleet_view::FleetView;
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_choices::EnginePins;
use crate::domain::runner::RunnerRegistry;
use crate::store::agent_access::AgentCall;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// One kept assembly, read for an agent.
pub struct KeptAssembly {
    /// Its cell's ID.
    pub cell: String,
    /// Its machine's ID.
    pub host: String,
    /// Its settings as kept.
    pub config: BuildFields,
    /// `{hostId, engineId, modelId, gpuUuids}`: what a start of it takes, without its cell.
    pub placement: Map<String, Value>,
}

impl KeptAssembly {
    /// The assembly of cell `id`; refused as a target outside the grants where no such cell is kept, and in words where its settings
    /// name no cards the report has.
    pub fn of(view: &FleetView, registry: &RunnerRegistry, id: &str) -> Result<Self, AppError> {
        let slot = view.slot(id).ok_or_else(AgentCall::denied)?;
        let host = Coerce::stripped(slot.get("hostId"));
        let config = slot.get("config").map(BuildFields::of_value).unwrap_or_default(); // absent-ok: a slot with no config is a cell of no settings
        let runner = registry.for_config(&config);
        let model = runner.row().model_field.map_or_else(String::new, |field| Coerce::text(config.get_named(field)));
        let facts = view.host(&host);
        let boards = facts.boards();
        let cards = runner
            .cards(&config)
            .on(&boards)
            .ok_or_else(|| AppError::with_status(format!("the settings of {id} say no cards a grant could name"), 409))?;
        let listed = facts.cards();
        let mut uuids = Vec::new();
        for board in cards {
            let uuid = listed.iter().find(|card| card.get("index").and_then(Value::as_u64) == Some(u64::from(board)));
            let uuid = uuid
                .and_then(|card| card.get("uuid")?.as_str())
                .ok_or_else(|| AppError::with_status(format!("card {board} of {id} is not in its machine's report"), 409))?;
            uuids.push(json!(uuid));
        }
        let placement = Map::from_iter([
            ("hostId".to_string(), json!(host)),
            ("engineId".to_string(), json!(runner.row().id)),
            ("modelId".to_string(), json!(model)),
            ("gpuUuids".to_string(), Value::Array(uuids)),
        ]);
        Ok(Self { cell: id.to_string(), host, config: BuildFields::of_map(config.into_map()), placement })
    }

    /// The target of `assemblies.startAssigned`: the placement and the cell.
    pub fn assigned(&self) -> Value {
        let mut target = self.placement.clone();
        target.insert("cellId".to_string(), json!(self.cell));
        Value::Object(target)
    }

    /// The target of `assemblies.stop` and `assemblies.restart`: the machine and the cell.
    pub fn cell_target(&self) -> Value {
        json!({"hostId": self.host, "cellId": self.cell})
    }

    /// Why it cannot start now: its machine's report, its engine there, and a model of the library the library no longer holds.
    pub fn reasons(&self, doc: &Document, registry: &RunnerRegistry, view: &FleetView) -> Result<Vec<Value>, AppError> {
        let host = view.host(&self.host);
        let mut reasons = host.reasons();
        let pins = EnginePins::of(doc, registry)?;
        let engine = Coerce::text(self.placement.get("engineId"));
        let standing = EngineStanding::new(registry, &pins).of(doc, &host, &engine);
        reasons.extend(standing.get("reasons").and_then(Value::as_array).into_iter().flatten().cloned());
        let model = Coerce::text(self.placement.get("modelId"));
        // Only a model of the library's files is looked for there: a checkpoint's folder or a hub's name is the runner's to find.
        if registry.get(&engine).row().model_field == Some("MODEL_FILE") && view.model(&model).is_none() {
            reasons.push(json!({"code": "model_not_in_library"}));
        }
        Ok(reasons)
    }
}
