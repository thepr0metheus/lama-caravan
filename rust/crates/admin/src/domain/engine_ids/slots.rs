//! Assembly and machine resolution over `EngineIds`: mapping saved slots, start bodies, and host-level engine checks to an engine ID
//! and its version rule.

use super::{EngineIdRow, EngineIdVersion, EngineIds, OwnLine};
use crate::domain::aliases::{AliasRoles, BuildValues};
use crate::domain::build_fields::{BuildFields, Field};
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_choices::EnginePins;
use crate::domain::installed_engines::InstalledEngines;
use crate::domain::runner::RunnerRegistry;
use crate::paths::HostIds;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

impl EngineIds {
    /// Resolve the `engineId` to store on a saved slot (`fixture_slot`), validating an explicit `asked` number or preserving/assigning one
    /// from `config`. Returns `Ok(None)` for an unconfigured reserved slot that names neither `engineId` nor `config`.
    pub fn resolve_for_slot(
        doc: &mut Document,
        registry: &RunnerRegistry,
        existing_slot: Option<&Value>,
        config: Option<&Map<String, Value>>,
        asked: Option<&Value>,
    ) -> Result<Option<EngineIdRow>, AppError> {
        if let Some(asked) = asked.filter(|v| !v.is_null()) {
            let number = asked
                .as_str()
                .map(Coerce::strip)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| AppError::new("engineId must be text"))?;
            let state = Self::state(doc, registry)?;
            let row = state
                .ids
                .iter()
                .find(|r| r.number == number)
                .cloned()
                .ok_or_else(|| AppError::with_status(format!("no engine id {number}"), 404))?;
            if row.engine.is_none() {
                return Err(AppError::with_status(
                    format!("engine id {number} has no engine: an assembly cannot run on it"),
                    409,
                ));
            }
            if !doc.contains_key(Self::KEY) {
                doc.insert(Self::KEY.to_string(), state.value());
            }
            return Ok(Some(row));
        }
        let Some(cfg) = config.filter(|c| !c.is_empty()) else {
            return Ok(None);
        };
        let engine = RunnerRegistry::runner_id(&BuildFields::of_map(cfg.clone()));
        if let Some(row) = Self::existing_for_engine(doc, registry, existing_slot, &engine)? {
            return Ok(Some(row));
        }
        let linked = EngineAdds::linked(doc, registry)?;
        if registry.knows(&engine) || linked.get(&engine).is_some() {
            return Self::ensure_for_engine(doc, registry, &engine).map(Some);
        }
        Ok(None)
    }

    /// The existing ID of a slot or the first configured ID of this engine. A preview never creates an ID.
    pub fn existing_for_engine(
        doc: &Document,
        registry: &RunnerRegistry,
        existing_slot: Option<&Value>,
        engine: &str,
    ) -> Result<Option<EngineIdRow>, AppError> {
        if let Some(prev) = existing_slot.and_then(|s| s.get("engineId")).and_then(Value::as_str)
            && let Some(row) = Self::find(doc, registry, prev)?
            && row.engine.as_deref() == Some(engine)
        {
            return Ok(Some(row));
        }
        Self::first_of_engine(doc, registry, engine)
    }

    /// The engine ID number a saved `slot` is kept on, as the board's row says it (#650 step 4: the build form picks an ID); null where
    /// the slot keeps none, which is not an ID of its own.
    pub fn kept_number(slot: &Value) -> Value {
        slot.get("engineId")
            .and_then(Value::as_str)
            .filter(|number| !number.is_empty())
            .map_or(Value::Null, |number| json!(number))
    }

    /// The number of the engine ID a build of `config` is kept on (#724: the ID is a part of its assembly): the one `named` — a saved
    /// slot's `engineId`, or the one a save or a question is asked of —, else the first ID of its engine, which a save keeps a build that
    /// names none on (`resolve_for_slot`); none where its engine has no ID. A question is no save: no ID is made for it.
    pub fn kept_on(
        doc: &Document,
        registry: &RunnerRegistry,
        named: Option<&Value>,
        config: &BuildFields,
    ) -> Result<Option<String>, AppError> {
        let said = Coerce::stripped(named);
        if !said.is_empty() {
            return Ok(Some(said));
        }
        Ok(Self::first_of_engine(doc, registry, &RunnerRegistry::runner_id(config))?.map(|row| row.number))
    }

    /// Effective `(engine, version, Option<EngineIdRow>)` of a saved `slot`. When `slot` carries `engineId`, that record is authoritative;
    /// a raw slot in unit tests without `engineId` falls back to its `config`.
    pub fn slot_target(
        doc: &Document,
        registry: &RunnerRegistry,
        slot: &Value,
    ) -> Result<(String, EngineIdVersion, Option<EngineIdRow>), AppError> {
        if let Some(number) = slot.get("engineId").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            let row = Self::find(doc, registry, number)?
                .ok_or_else(|| AppError::with_status(format!("engine id {number} does not exist"), 409))?;
            let engine = row.engine.clone().ok_or_else(|| {
                AppError::with_status(format!("engine id {number} has no engine: reassign it on /engines"), 409)
            })?;
            return Ok((engine, row.version.clone(), Some(row)));
        }
        let cfg = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        let engine = RunnerRegistry::runner_id(&cfg);
        if let Some(row) = Self::first_of_engine(doc, registry, &engine)? {
            return Ok((engine, row.version.clone(), Some(row)));
        }
        let pins = EnginePins::of(doc, registry)?;
        let version =
            if pins.packaged(&engine) && pins.pin(&engine).is_some() { EngineIdVersion::Package } else { EngineIdVersion::None };
        Ok((engine, version, None))
    }

    /// Whether the program knows which files a start of the build saved in `slot` reads: its engine is one the registry describes, whose row declares them,
    /// it is no command somebody typed, and its engine ID has no start line of its own. Such a line, as such a command, hands the model to a program of
    /// the operator's, and that one takes what it likes (#768). Not known either where the ID is gone or the list of them does not read: the next start
    /// may be any.
    pub fn reads_are_known(doc: &Document, registry: &RunnerRegistry, slot: &Value) -> bool {
        Self::slot_target(doc, registry, slot).is_ok_and(|(engine, _, row)| {
            let is_described = registry.knows(&engine) && !registry.get(&engine).row().free_form_command;
            is_described && row.is_none_or(|row| row.launch.is_none())
        })
    }

    /// Only a multi-card choice needs the split mode. A saved slot keeps it by alias ID,
    /// while a proposed config already carries its roles.
    pub(crate) fn placement_config(doc: &Document, registry: &RunnerRegistry, slot: &Value) -> BuildFields {
        let config = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        if config.word(Field::DEVICE).contains(',') && slot.get(BuildValues::KEY).is_some() {
            Self::slot_config(doc, registry, slot)
        } else {
            config
        }
    }

    /// Resolve a saved slot. Invalid values are refused at start. A reader sees no roles until they are fixed.
    pub fn slot_config(doc: &Document, registry: &RunnerRegistry, slot: &Value) -> BuildFields {
        let mut config = Self::slot_fields(doc, registry, slot);
        let _unread = Self::project_values(doc, registry, slot, &mut config);
        config
    }

    /// Only values and the selected engine ID can supply roles. Never trust a saved or supplied roleWords view.
    pub(crate) fn project_values(
        doc: &Document,
        registry: &RunnerRegistry,
        slot: &Value,
        config: &mut BuildFields,
    ) -> Result<(), AppError> {
        AliasRoles::unlay(config.as_map_mut());
        // Whether the build keeps values: the one answer of the save, the start and the build window (`OwnLine::values_kept`) — its
        // engine ID's own line's word where the ID has one (`{commands}`, #721), its runner's else. A build of an engine the registry has
        // no row of, on such a line, kept its values and showed no role of them (the review of !1202: an agent's assembly on it).
        let target = Self::slot_target(doc, registry, slot);
        if !OwnLine::values_kept(target.as_ref().ok().and_then(|(_, _, row)| row.as_ref()), registry.for_config(config)) {
            return Ok(());
        }
        let Some(values) = BuildValues::stored(slot)? else { return Ok(()) };
        let Some(row) = target?.2 else { return Ok(()) };
        AliasRoles::of(doc, registry)?.lay(config, &values, &row.number);
        Ok(())
    }

    /// `slot`'s `config` with `RUNNER` aligned to `slot.engineId`, as it is stored.
    fn slot_fields(doc: &Document, registry: &RunnerRegistry, slot: &Value) -> BuildFields {
        let mut config = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        let Some(number) = slot.get("engineId").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            return config;
        };
        let Ok(Some(row)) = Self::find(doc, registry, number) else {
            return config;
        };
        let Some(engine) = row.engine else {
            return config;
        };
        if RunnerRegistry::runner_id(&config) != engine {
            config.put(Field::RUNNER, json!(engine));
        }
        config
    }

    /// Where the build saved in `slot` says that it is ready, as its start told its machine: `OwnLine::health_path` of the engine ID the slot names.
    /// Empty where nothing names an address. Its group and its page's conversation (`CellTalk`) and the board ask the build itself there.
    pub fn health_path(doc: &Document, registry: &RunnerRegistry, slot: &Value) -> String {
        let row = Self::kept_number(slot).as_str().and_then(|number| Self::find(doc, registry, number).ok().flatten());
        let config = Self::slot_fields(doc, registry, slot);
        OwnLine::health_path(row.as_ref(), registry.for_config(&config), &config)
    }

    /// Resolve the version rule for a start request `body` (`ScoutStart`): explicit `body.engineId` wins, else a saved `slot` under
    /// `body.cellId` whose `engineId` matches `engine`, else `host_exact_version` on `host_id`.
    pub fn start_exact_version(
        doc: &Document,
        registry: &RunnerRegistry,
        body: &Value,
        host: &Value,
        engine: &str,
    ) -> Result<Option<String>, AppError> {
        if let Some(num) = body.get("engineId").and_then(Value::as_str).map(Coerce::strip).filter(|s| !s.is_empty()) {
            let row = Self::find(doc, registry, num)?
                .ok_or_else(|| AppError::with_status(format!("engine id {num} does not exist"), 409))?;
            if row.engine.is_none() {
                return Err(AppError::with_status(format!("engine id {num} has no engine: reassign it on /engines"), 409));
            }
            return Ok(row.version.exact().map(str::to_string));
        }
        if let Some(cell_id) = body.get("cellId").and_then(Value::as_str).filter(|s| !s.is_empty())
            && let Some(slot) = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(|s| s.get(cell_id))
            && slot.get("engineId").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
        {
            let (slot_engine, ver, _) = Self::slot_target(doc, registry, slot)?;
            if slot_engine == engine {
                return Ok(ver.exact().map(str::to_string));
            }
        }
        let host_id = Coerce::text(body.get("hostId"));
        Self::host_exact_version(doc, registry, &host_id, Some(host), engine)
    }

    /// Align `config`'s `RUNNER` to `body.engineId` when given explicitly on a start request.
    pub fn align_start_config(
        doc: &Document,
        registry: &RunnerRegistry,
        body: &Value,
        config: &mut BuildFields,
    ) -> Result<(), AppError> {
        let Some(num) = body.get("engineId").and_then(Value::as_str).map(Coerce::strip).filter(|s| !s.is_empty()) else {
            return Ok(());
        };
        let row = Self::find(doc, registry, num)?
            .ok_or_else(|| AppError::with_status(format!("engine id {num} does not exist"), 409))?;
        let engine = row
            .engine
            .ok_or_else(|| AppError::with_status(format!("engine id {num} has no engine: reassign it on /engines"), 409))?;
        if RunnerRegistry::runner_id(config) != engine {
            config.put(Field::RUNNER, json!(engine));
        }
        Ok(())
    }

    /// Exact version chosen for `(host_id, engine)` across `host_id`'s assemblies (or the first engine ID of `engine` when the host keeps
    /// no assembly of `engine` yet). Used by machine-wide readers (`standing`, `uses`, `EngineStanding`, `ParamAgent`).
    pub fn host_exact_version(
        doc: &Document,
        registry: &RunnerRegistry,
        host_id: &str,
        record: Option<&Value>,
        engine: &str,
    ) -> Result<Option<String>, AppError> {
        let state = Self::state(doc, registry)?;
        let host = HostIds::canonical(host_id);
        let slots = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(Value::as_object);
        let installed = record.and_then(|r| r.get("installedEngines"));
        let mut host_rows: Vec<&EngineIdRow> = Vec::new();
        for (_, slot) in slots.into_iter().flatten() {
            if !slot.is_object() || HostIds::canonical(&Coerce::text(slot.get("hostId"))) != host {
                continue;
            }
            if let Some(num) = slot.get("engineId").and_then(Value::as_str)
                && let Some(row) = state.ids.iter().find(|r| r.number == num && r.engine.as_deref() == Some(engine))
                && !host_rows.iter().any(|r| r.number == row.number)
            {
                host_rows.push(row);
            }
        }
        host_rows.sort_by_key(|r| (r.place, Self::number_index(&r.number).unwrap_or(u64::MAX)));
        if let Some(installed_list) = installed {
            for row in &host_rows {
                match &row.version {
                    EngineIdVersion::Exact(v) if InstalledEngines::folder(Some(installed_list), engine, v).is_some() => {
                        return Ok(Some(v.clone()));
                    }
                    EngineIdVersion::Package => return Ok(None),
                    _ => {}
                }
            }
        }
        if let Some(first) = host_rows.first() {
            return Ok(first.version.exact().map(str::to_string));
        }
        let first_global = state.ids.iter().find(|r| r.engine.as_deref() == Some(engine));
        Ok(first_global.and_then(|r| r.version.exact()).map(str::to_string))
    }

    pub(super) fn assemblies_of(doc: &Document, registry: &RunnerRegistry, number: &str) -> Vec<Value> {
        let slots = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(Value::as_object);
        let mut out = Vec::new();
        for (cell_id, slot) in slots.into_iter().flatten() {
            if slot.get("engineId").and_then(Value::as_str) != Some(number) {
                continue;
            }
            let name = Self::listed_name(registry, slot);
            out.push(json!({"cellId": cell_id, "hostId": Coerce::text(slot.get("hostId")), "name": name}));
        }
        out
    }

    /// What the page of the engine IDs calls the assembly `slot`: the name it was given, else its model's; none where it says neither.
    pub(crate) fn assembly_name(slot: &Value) -> Option<String> {
        Self::given_name(slot).or_else(|| slot.get("model").map(|value| Coerce::stripped(Some(value))).filter(|s| !s.is_empty()))
    }

    /// Holder lists refer to the saved settings, even before an old build has been saved anew.
    pub(crate) fn listed_name(registry: &RunnerRegistry, slot: &Value) -> Option<String> {
        Self::given_name(slot).or_else(|| {
            let model = crate::fleet::machine_cells::SlotModel::named(registry, slot);
            (!model.is_empty()).then_some(model)
        })
    }

    fn given_name(slot: &Value) -> Option<String> {
        let cfg = slot.get("config");
        let said =
            [slot.get("label"), cfg.and_then(|c| Field::MODEL_NAME.in_value(c)), cfg.and_then(|c| Field::ALIAS.in_value(c))];
        said.into_iter().flatten().map(|v| Coerce::stripped(Some(v))).find(|s| !s.is_empty())
    }

    /// The numbers the saved assemblies name, whether or not a row still holds them: such a number is not issued again.
    pub(super) fn named_by_assemblies(doc: &Document) -> Vec<String> {
        let slots = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(Value::as_object);
        slots
            .into_iter()
            .flatten()
            .filter_map(|(_, slot)| slot.get("engineId").and_then(Value::as_str))
            .map(str::to_string)
            .collect()
    }

    pub(super) fn commands_of(doc: &Document, number: &str) -> Vec<Value> {
        let entries = doc.get("paramEntries").and_then(Value::as_object);
        let mut out = Vec::new();
        for (id, entry) in entries.into_iter().flatten() {
            if entry.get("commands").and_then(Value::as_object).is_some_and(|cmds| cmds.contains_key(number)) {
                let name = entry.get("name").or_else(|| entry.get("label")).and_then(Value::as_str).unwrap_or(id.as_str());
                out.push(json!({"id": id, "name": name}));
            }
        }
        out
    }

    pub(super) fn sync_slot_runners(doc: &mut Document, saved: &EngineIdRow) {
        let Some(engine) = saved.engine.as_deref() else {
            return;
        };
        let Some(slots) = doc.get_mut("topology").and_then(|t| t.get_mut("serverSlots")).and_then(Value::as_object_mut) else {
            return;
        };
        for slot in slots.values_mut() {
            if slot.get("engineId").and_then(Value::as_str) != Some(saved.number.as_str()) {
                continue;
            }
            if let Some(mut cfg) = slot.get("config").filter(|config| config.is_object()).map(BuildFields::of_value)
                && RunnerRegistry::runner_id(&cfg) != engine
            {
                cfg.put(Field::RUNNER, json!(engine));
                slot["config"] = cfg.to_value();
            }
        }
    }
}
