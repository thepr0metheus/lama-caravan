//! An agent's draft of an assembly, from the IDs of its model, its engine, its set of parameters and its placement (issue #288). The
//! plan checks each alias on the draft's engine ID. A package with its own line accepts only its declared fields.
//! The placement is written by the runner's fields and checked by its
//! own reading (`DraftPlacement`), and the machine, the engine and the model are read as a start reads them: the model by its engine's
//! field (`DraftModel`), a path of the library or a word of the engine's own. What cannot be planned now is named in `reasons`; a draft
//! outside the agent's grants is refused before anything of its target is read.

use super::draft_model::DraftModel;
use super::engine::EngineStanding;
use super::fleet_view::FleetView;
use super::placement::DraftPlacement;
use crate::domain::aliases::{AliasRoles, Aliases, BuildValue, BuildValues, OperatorFlags};
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::EngineIds;
use crate::domain::launch_sets::LaunchSets;
use crate::domain::param_entries::ParamEntries;
use crate::domain::runner::RunnerRegistry;
use crate::store::agent_access::{AgentCall, AgentRequest};
use crate::store::base::Document;
use rules::AppError;
use serde_json::{Map, Value, json};

/// A draft as an agent asks for it, its shape checked and its IDs bounded before any grant is read.
pub struct DraftAsk {
    id: Option<String>,
    revision: Option<u64>,
    target: Map<String, Value>,
    set: Option<String>,
    values: Map<String, Value>,
    fields: Option<BuildFields>,
    name: String,
}

/// The plan of one draft: what the agent asked, what it becomes, and why it cannot run now.
pub struct DraftPlan {
    /// What a saved draft keeps: the IDs, the set it was taken from and the values it settled on.
    pub content: Value,
    /// The config a start of it is built from; none where its placement could not be written.
    pub config: Option<BuildFields>,
    /// Slot selection and values sent unchanged to both attempts at saving the draft.
    pub build: Value,
    /// The same configuration with the role words used by the start, kept out of the wire config.
    pub weighed: Option<BuildFields>,
    /// The machine's ID, as the agent named it.
    pub host_id: String,
    /// The machine: its ID, its report's state and its memory.
    pub host: Value,
    /// The engine on that machine (`EngineStanding`).
    pub engine: Value,
    /// The model as an agent reads it (`DraftModel::brief`): the library's, or the engine's own word; `null` where the library holds no
    /// such model.
    pub model: Value,
    /// The model's file in MiB; none where the library does not weigh it.
    pub model_mib: Option<f64>,
    /// The chosen cards as the machine's report gives them.
    pub cards: Vec<Value>,
    /// The cards of the machine as its report gives them, for the runner's own reading of a card's memory.
    pub gpus: Vec<Value>,
    /// Why it cannot run now; empty when it can.
    pub reasons: Vec<Value>,
    /// What it does not know and runs without (`EngineStanding::unknowns`); empty when it knows all it reads.
    pub unknowns: Vec<Value>,
}

impl DraftAsk {
    const FIELDS: [&'static str; 10] =
        ["id", "revision", "hostId", "engineId", "modelId", "gpuUuids", "setId", "values", "fields", "name"];
    const ACTION: &'static str = "drafts.prepare";

    /// The route's exact shape: the four IDs of the placement, an optional set, values and name, and for a kept draft its ID and the
    /// revision the agent read.
    pub fn read(body: &Value) -> Result<Self, AppError> {
        let fields = body.as_object().ok_or_else(|| AppError::new("Expected an object"))?;
        if let Some(unknown) = fields.keys().find(|key| !Self::FIELDS.contains(&key.as_str())) {
            return Err(AppError::new(format!("unknown draft field: {unknown}")));
        }
        let placement = ["hostId", "engineId", "modelId", "gpuUuids"]
            .iter()
            .map(|key| (key.to_string(), body.get(*key).cloned().unwrap_or(Value::Null))) // absent-ok: a missing ID is refused by name below
            .collect::<Map<String, Value>>();
        let target = AgentRequest::read(&json!({"action": Self::ACTION, "target": placement}))?.target;
        let id = match body.get("id") {
            None => None,
            Some(said) => Some(Self::key(said, "id")?),
        };
        let set = match body.get("setId") {
            None | Some(Value::Null) => None,
            Some(said) => Some(Self::key(said, "setId")?),
        };
        let revision = match body.get("revision") {
            None => None,
            Some(said) => Some(
                said.as_u64()
                    .filter(|revision| *revision > 0)
                    .ok_or_else(|| AppError::new("revision must be a whole number from 1"))?,
            ),
        };
        let values = match body.get("values") {
            None => Map::new(),
            Some(said) => said.as_object().cloned().ok_or_else(|| AppError::new("values must be an object"))?,
        };
        let name = if body.get("name").is_some() { ParamEntries::text(body, "name", 80)? } else { String::new() };
        let fields = body
            .get("fields")
            .map(|value| {
                value.as_object().cloned().map(BuildFields::of_map).ok_or_else(|| AppError::new("fields must be an object"))
            })
            .transpose()?;
        Ok(Self { id, revision, target, set, values, fields, name })
    }

    fn key(said: &Value, field: &str) -> Result<String, AppError> {
        let id = AgentRequest::resource_id(said, field)?;
        ParamEntries::id(&id)?;
        Ok(id)
    }

    /// The draft's target as its grant names it: what the journal keeps of it, without values or names.
    pub fn target(&self) -> Value {
        Value::Object(self.target.clone())
    }

    /// The ID of a kept draft the agent named; none for a new one.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The revision the agent read of a kept draft; none for a new one.
    pub fn revision(&self) -> Option<u64> {
        self.revision
    }

    fn word(&self, key: &str) -> &str {
        self.target.get(key).and_then(Value::as_str).unwrap_or("") // absent-ok: `read` refused a target without each of these IDs
    }

    fn uuids(&self) -> Vec<String> {
        let listed = self.target.get("gpuUuids").and_then(Value::as_array).into_iter().flatten();
        listed.filter_map(Value::as_str).map(str::to_string).collect()
    }

    /// A kept draft as it was saved, asked again: its values are the ones it settled on, so the set it came from is not read again — a
    /// set changed since is no change of the draft (issue #289).
    pub fn of_kept(row: &Value) -> Result<Self, AppError> {
        let mut body = serde_json::Map::new();
        for key in ["id", "revision", "hostId", "engineId", "modelId", "gpuUuids", "values", "fields"] {
            if let Some(value) = row.get(key) {
                body.insert(key.to_string(), value.clone());
            }
        }
        if let Some(name) = row.get("name").and_then(Value::as_str).filter(|name| !name.is_empty()) {
            body.insert("name".to_string(), json!(name));
        }
        Self::read(&Value::Object(body))
    }

    /// The plan, under the agent's current `drafts.prepare` grants: refused when the grant does not cover the whole target, before
    /// anything of it is read.
    pub fn plan(
        &self,
        doc: &Document,
        registry: &RunnerRegistry,
        call: &AgentCall<'_>,
        view: &FleetView,
    ) -> Result<DraftPlan, AppError> {
        self.plan_as(Self::ACTION, doc, registry, call, view)
    }

    /// The plan under the grants of `action`: `drafts.prepare` to keep a draft, `assemblies.start` to start it.
    pub fn plan_as(
        &self,
        action: &'static str,
        doc: &Document,
        registry: &RunnerRegistry,
        call: &AgentCall<'_>,
        view: &FleetView,
    ) -> Result<DraftPlan, AppError> {
        call.require(action, &self.target())?;
        let engine = self.word("engineId");
        if !registry.knows(engine) {
            return Err(AppError::with_status("Unknown engine", 404));
        }
        let runner = registry.get(engine);
        let values = self.values(doc, registry)?;
        let mut config = self.own_fields(runner, &values)?;
        let named = DraftModel::read(runner.row(), self.word("modelId"))?;
        let host = view.host(self.word("hostId"));
        let mut reasons = host.reasons();
        let pins = EnginePins::of(doc, registry)?;
        let standing = EngineStanding::new(registry, &pins).of(doc, &host, engine);
        reasons.extend(standing.get("reasons").and_then(Value::as_array).into_iter().flatten().cloned());
        let unknowns = EngineStanding::unknowns(&standing);
        reasons.extend(named.reasons(view));
        config.put(Field::RUNNER, json!(engine));
        config.put_named(named.field().to_string(), json!(named.word()));
        let (config, cards) = self.placed(config, runner, &host, &mut reasons);
        let (build, weighed) = self.projection(doc, registry, call, &values, &config)?;
        if let Some(config) = &weighed
            && let Err(refused) = runner.preflight_start(config, named.word())
        {
            reasons.push(json!({"code": "engine_refuses", "message": refused.message}));
        }
        let mut content = json!({"hostId": self.word("hostId"), "engineId": engine, "modelId": self.word("modelId"),
            "gpuUuids": self.uuids(), "setId": self.set, "values": values, "name": self.name});
        if let Some(fields) = &self.fields {
            rules::Coerce::put(&mut content, "fields", json!(fields));
        }
        let model = named.brief(view);
        let model_mib = model.get("sizeMiB").and_then(Value::as_f64);
        let said = json!({"id": host.id(), "report": host.report(), "ram": host.ram()});
        let gpus = host.record().and_then(|record| record.get("gpus")?.as_array().cloned()).unwrap_or_default(); // absent-ok: a machine with no record reported no card
        let host_id = host.id().to_string();
        Ok(DraftPlan {
            content,
            config,
            build,
            weighed,
            host_id,
            host: said,
            engine: standing,
            model,
            model_mib,
            cards,
            gpus,
            reasons,
            unknowns,
        })
    }

    fn projection(
        &self,
        doc: &Document,
        registry: &RunnerRegistry,
        call: &AgentCall<'_>,
        values: &Map<String, Value>,
        config: &Option<BuildFields>,
    ) -> Result<(Value, Option<BuildFields>), AppError> {
        let mut weighed = config.clone();
        let build = if registry.get(self.word("engineId")).starts_from_commands() {
            self.commands(doc, registry, call, values, weighed.as_mut())?
        } else {
            json!({})
        };
        Ok((build, weighed))
    }

    fn own_fields(
        &self,
        runner: &dyn crate::domain::runner::Runner,
        values: &Map<String, Value>,
    ) -> Result<BuildFields, AppError> {
        if runner.starts_from_commands() {
            if self.fields.is_some() {
                return Err(AppError::new("This engine takes alias values. Remove fields and send values instead."));
            }
            return Ok(BuildFields::new());
        }
        if !values.is_empty() {
            return Err(AppError::new(format!(
                "{} starts by its own fields and cannot apply aliases {}. Remove setId and values and send the package fields instead.",
                runner.row().id,
                values.keys().cloned().collect::<Vec<_>>().join(", ")
            )));
        }
        let mut config = BuildFields::new();
        for (field, value) in self.fields.iter().flat_map(BuildFields::iter) {
            if !runner.row().start.is_some_and(|start| start.fields.contains(&field.as_str()))
                || DraftPlacement::FIELDS.contains(&field.as_str())
            {
                return Err(AppError::new(format!("{field} is not a draft field of this engine")));
            }
            let text = value
                .as_str()
                .filter(|text| !text.chars().any(char::is_control))
                .ok_or_else(|| AppError::new(format!("{field} must be plain text")))?;
            config.put_named(field.clone(), json!(text));
        }
        Ok(config)
    }

    /// Bind values only to commands on the ID this slot will keep. Placement belongs to the controller.
    fn commands(
        &self,
        doc: &Document,
        registry: &RunnerRegistry,
        call: &AgentCall<'_>,
        input: &Map<String, Value>,
        config: Option<&mut BuildFields>,
    ) -> Result<Value, AppError> {
        let engine = self.word("engineId");
        let draft = self.id().map(|id| super::AgentDrafts::owned(doc, id, call)).transpose()?.flatten();
        let slot = draft.and_then(|row| row["cellId"].as_str()).and_then(|id| doc.get("topology")?.get("serverSlots")?.get(id));
        let number = EngineIds::existing_for_engine(doc, registry, slot, engine)?
            .ok_or_else(|| AppError::new(format!("Configure an engine ID for {engine} before starting a draft")))?
            .number;
        let (aliases, _) = Aliases::rows(doc, registry)?;
        let mut missing = Vec::new();
        for id in input.keys() {
            let alias = aliases.iter().find(|alias| &alias.id == id).ok_or_else(AgentCall::denied)?;
            call.require("params.read", &json!({"groupId": alias.group}))?;
            OperatorFlags::check(&alias.json())?;
            if !alias.commands.contains_key(&number) {
                missing.push(id.as_str());
            }
            if alias.role == Some(rules::AliasRole::PrimaryGpu) {
                return Err(AppError::new("the draft placement decides the primary GPU"));
            }
        }
        if !missing.is_empty() {
            return Err(AppError::new(format!(
                "No command on {number} for {}. Send values without these aliases or add their commands on /params.",
                missing.join(", ")
            )));
        }
        let mut values = BuildValues::read(Some(&Value::Object(input.clone())))?;
        let roles = AliasRoles::held_by(aliases.iter().cloned());
        if let Some(config) = config {
            if let Some(main) =
                config.get_named(rules::LlamaRoleFields::MAIN_GPU).and_then(Value::as_str).filter(|main| !main.is_empty())
            {
                let holder = roles
                    .holder(rules::AliasRole::PrimaryGpu)
                    .filter(|alias| alias.commands.contains_key(&number))
                    .ok_or_else(|| AppError::new(format!("No primary-gpu command on {number}")))?;
                values.put(&holder.id, BuildValue::Word(main.to_string()));
            }
            roles.lay(config, &values, &number);
        }
        values.check(&aliases, &number).map_err(|_| {
            AppError::new(format!(
                "Invalid or conflicting values on {number} for {}. Check their types, choices and flags on /params.",
                values.aliases().collect::<Vec<_>>().join(", ")
            ))
        })?;
        Ok(json!({"engineId": number, "values": values.json()}))
    }

    /// The set's values under the agent's own, each held to the engine's schema as this agent may see it.
    fn values(&self, doc: &Document, registry: &RunnerRegistry) -> Result<Map<String, Value>, AppError> {
        let engine = self.word("engineId");
        let mut values = Map::new();
        if let Some(id) = &self.set {
            let set = LaunchSets::for_draft(doc, registry, id)?;
            if set.get("engine").and_then(Value::as_str).is_some_and(|owner| owner != engine) {
                return Err(AppError::new("the launch set belongs to another engine"));
            }
            values.extend(set["values"].as_object().into_iter().flatten().map(|(key, value)| (key.clone(), value.clone())));
        }
        values.extend(self.values.clone());
        Ok(values)
    }

    /// The config with its placement, and the chosen cards; no config where a card is not in the machine's report or the runner
    /// cannot be placed so, each said in `reasons`.
    fn placed(
        &self,
        mut config: BuildFields,
        runner: &dyn crate::domain::runner::Runner,
        host: &super::fleet_view::HostFacts<'_>,
        reasons: &mut Vec<Value>,
    ) -> (Option<BuildFields>, Vec<Value>) {
        let all = host.cards();
        let mut boards = Vec::new();
        let mut cards = Vec::new();
        for uuid in self.uuids() {
            match (host.board(&uuid), all.iter().find(|card| card["uuid"] == uuid.as_str())) {
                (Some(board), Some(card)) => {
                    boards.push(board);
                    cards.push(card.clone());
                }
                _ => reasons.push(json!({"code": "gpu_missing", "gpuUuid": uuid})),
            }
        }
        if cards.len() != self.uuids().len() || host.record().is_none() {
            return (None, cards);
        }
        let placement = DraftPlacement::new(runner, boards);
        match placement.fields() {
            Ok(fields) => config.extend(fields.into_map()),
            Err(code) => {
                reasons.push(json!({"code": code}));
                return (None, cards);
            }
        }
        if !placement.holds(&config, &host.boards()) {
            reasons.push(json!({"code": "placement_unread"}));
            return (None, cards);
        }
        (Some(config), cards)
    }
}
