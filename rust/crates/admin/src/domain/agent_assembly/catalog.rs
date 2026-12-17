//! What an agent may plan with, found by its own grants (issue #288): each machine it may read (`catalog.read`) with its memory and its
//! cards, the placements its `drafts.prepare` grants name there — the model and its source, the engine and whether it stands installed,
//! the cards and their free memory, and why a placement cannot run now —, the assemblies its other grants name, and its own drafts. A
//! machine, model or engine no grant names is not listed, and a machine asked for by ID outside the grants is refused.

use super::draft_model::DraftModel;
use super::drafts::AgentDrafts;
use super::engine::EngineStanding;
use super::fleet_view::{FleetView, HostFacts};
use super::placement::DraftPlacement;
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_choices::EnginePins;
use crate::domain::runner::RunnerRegistry;
use crate::store::agent_access::AgentCall;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// What the catalog is asked: one machine or every readable one, a text the placements must hold, and how many each machine lists.
pub struct CatalogAsk {
    /// The one machine asked for; none for every machine the grants let the agent read.
    pub host: Option<String>,
    /// Lower-case text a model's ID or name, or an engine's ID, must hold; empty for every placement.
    pub query: String,
    /// The most placements a machine lists.
    pub limit: usize,
}

/// The catalog of one agent.
pub struct AgentCatalog<'a> {
    doc: &'a Document,
    registry: &'a RunnerRegistry,
    call: &'a AgentCall<'a>,
    view: &'a FleetView,
}

impl<'a> AgentCatalog<'a> {
    /// The actions whose grants name an assembly the agent may act on.
    const ASSEMBLY_ACTIONS: [&'static str; 3] = ["assemblies.startAssigned", "assemblies.stop", "assemblies.restart"];

    /// The catalog over the controller's document, its runners, the agent's current grants and the fleet as the request read it.
    pub fn new(doc: &'a Document, registry: &'a RunnerRegistry, call: &'a AgentCall<'a>, view: &'a FleetView) -> Self {
        Self { doc, registry, call, view }
    }

    fn granted(&self, action: &str) -> impl Iterator<Item = &'a serde_json::Map<String, Value>> {
        let action = action.to_string();
        self.call
            .grants()
            .iter()
            .filter(move |grant| grant["action"] == action.as_str())
            .filter_map(|grant| grant["target"].as_object())
    }

    /// The answer: `{ok, hosts, models}`. Refused when the one machine asked for is outside the agent's `catalog.read` grants.
    pub fn answer(&self, ask: &CatalogAsk) -> Result<Value, AppError> {
        let readable: BTreeSet<String> =
            self.granted("catalog.read").filter_map(|target| target["hostId"].as_str().map(str::to_string)).collect();
        if let Some(host) = &ask.host {
            self.call.require("catalog.read", &json!({"hostId": host}))?;
        }
        let pins = EnginePins::of(self.doc, self.registry)?;
        let standing = EngineStanding::new(self.registry, &pins);
        let mut named = BTreeSet::new();
        let mut hosts = Vec::new();
        for id in readable.iter().filter(|id| ask.host.as_ref().is_none_or(|asked| asked == *id)) {
            let host = self.view.host(id);
            let placements = self.placements(&host, &standing, ask);
            let pairs = placements.iter().map(|row| (Coerce::text(row.get("modelId")), Coerce::text(row.get("engineId"))));
            named.extend(pairs);
            let engines: BTreeSet<&str> = placements.iter().filter_map(|row| row["engineId"].as_str()).collect();
            hosts.push(json!({
                "id": id, "name": host.record().map(|record| record["name"].clone()), "report": host.report(), "reasons": host.reasons(),
                "ram": host.ram(), "cards": host.cards(),
                "engines": engines.iter().map(|engine| standing.of(self.doc, &host, engine)).collect::<Vec<_>>(),
                "placements": placements, "assemblies": self.assemblies(&host), "drafts": AgentDrafts::mine(self.doc, self.call, id),
            }));
        }
        // One entry a model, as its engine's field takes it: the same ID under engines of two rules is two entries, never one guessed.
        let mut models: Vec<Value> = Vec::new();
        for (model, engine) in &named {
            let (entry, _) = DraftModel::listed(self.registry.get(engine).row(), model, self.view);
            if !models.contains(&entry) {
                models.push(entry);
            }
        }
        Ok(json!({"ok": true, "hosts": hosts, "models": models}))
    }

    /// The `drafts.prepare` grants on this machine that hold the asked text, each with what stands in its way now.
    fn placements(&self, host: &HostFacts<'_>, standing: &EngineStanding<'_>, ask: &CatalogAsk) -> Vec<Value> {
        self.granted("drafts.prepare")
            .filter(|target| target["hostId"] == host.id())
            .filter(|target| ask.query.is_empty() || self.holds(target, &ask.query))
            .take(ask.limit)
            .map(|target| self.placement(host, standing, target))
            .collect()
    }

    fn holds(&self, target: &serde_json::Map<String, Value>, query: &str) -> bool {
        let model = Coerce::text(target.get("modelId"));
        let name = self.view.model_brief(&model).get("name").map(|name| Coerce::text(Some(name))).unwrap_or_default(); // absent-ok: a model outside the library has no name to match
        [model, name, Coerce::text(target.get("engineId"))].iter().any(|word| word.to_lowercase().contains(query))
    }

    fn placement(&self, host: &HostFacts<'_>, standing: &EngineStanding<'_>, target: &serde_json::Map<String, Value>) -> Value {
        let engine = Coerce::text(target.get("engineId"));
        let model = Coerce::text(target.get("modelId"));
        let uuids: Vec<&str> =
            target.get("gpuUuids").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
        let mut reasons = host.reasons();
        let engine_said = standing.of(self.doc, host, &engine);
        reasons.extend(engine_said.get("reasons").and_then(Value::as_array).into_iter().flatten().cloned());
        reasons.extend(DraftModel::listed(self.registry.get(&engine).row(), &model, self.view).1);
        let boards: Vec<Option<u32>> = uuids.iter().map(|uuid| host.board(uuid)).collect();
        for (uuid, board) in uuids.iter().zip(&boards) {
            if board.is_none() && host.record().is_some() {
                reasons.push(json!({"code": "gpu_missing", "gpuUuid": uuid}));
            }
        }
        // A placement is weighed only over cards the report has: a missing card is its own reason, not a placement of fewer cards.
        let every: Option<Vec<u32>> = boards.iter().copied().collect();
        if self.registry.knows(&engine)
            && let Some(every) = every.filter(|_| host.record().is_some())
            && let Err(code) = DraftPlacement::new(self.registry.get(&engine), every).fields()
        {
            reasons.push(json!({"code": code}));
        }
        json!({"engineId": engine, "modelId": model, "gpuUuids": uuids, "processor": uuids.is_empty(),
            "installed": engine_said.get("installed"), "available": reasons.is_empty(), "reasons": reasons,
            "unknowns": EngineStanding::unknowns(&engine_said)})
    }

    /// The kept assemblies on this machine that the agent's grants name, with their engine, their model and whether they run.
    fn assemblies(&self, host: &HostFacts<'_>) -> Vec<Value> {
        let named: BTreeSet<String> = Self::ASSEMBLY_ACTIONS
            .iter()
            .flat_map(|action| self.granted(action))
            .filter(|target| target["hostId"] == host.id())
            .filter_map(|target| target["cellId"].as_str().map(str::to_string))
            .collect();
        named.into_iter().map(|id| self.assembly(host, &id)).collect()
    }

    fn assembly(&self, host: &HostFacts<'_>, id: &str) -> Value {
        let Some(slot) = self.view.cell(host.id(), id) else {
            return json!({"id": id, "found": false});
        };
        let config = slot.get("config").map(BuildFields::of_value).unwrap_or_default(); // absent-ok: a slot with no config runs no model
        let runner = self.registry.for_config(&config);
        let model = runner.row().model_field.map(|field| Coerce::text(config.get_named(field)));
        let node = host
            .record()
            .and_then(|record| record.get("llamaNodes")?.as_array())
            .into_iter()
            .flatten()
            .find(|node| node.get("id").and_then(Value::as_str) == Some(id));
        // A machine whose report is not fresh says nothing of what runs on it now.
        let state = match (host.report(), node) {
            ("online", Some(node)) if Coerce::truthy(node.get("running")) => json!("running"),
            ("online", Some(node)) => node.get("phase").cloned().unwrap_or_else(|| json!("stopped")), // absent-ok: a node of no phase stands
            ("online", None) => json!("stopped"),
            _ => Value::Null,
        };
        json!({"id": id, "found": true, "engineId": runner.row().id, "modelId": model, "state": state})
    }
}
