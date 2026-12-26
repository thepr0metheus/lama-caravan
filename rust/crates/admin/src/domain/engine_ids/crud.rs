//! `/api/engine-ids` operations: list, preview reassignment impact, put (create, rename, reassign, copy commands), remove, and reorder.

use super::offers::{CommandOffers, CommandTarget};
use super::{EngineIdFormats, EngineIdLaunch, EngineIdRow, EngineIdVersion, EngineIds, EngineIdsState, OnMachines, RowKey};
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::engine_choices::EnginePins;
use crate::domain::runner::RunnerRegistry;
use crate::models::fits::ModelFits;
use crate::store::base::Document;
use rules::{AppError, Coerce, EngineFolder};
use serde_json::{Map, Value, json};

struct EngineIdDraft {
    existing: Option<EngineIdRow>,
    copy_from: Option<String>,
    name: Option<String>,
    engine: Option<String>,
    version: EngineIdVersion,
    launch: Option<EngineIdLaunch>,
    weight_formats: Vec<String>,
    offers: CommandOffers,
}

impl EngineIds {
    /// Answer for `GET /api/engine-ids`.
    pub fn list(doc: &Document, registry: &RunnerRegistry) -> Result<Value, AppError> {
        let state = Self::state(doc, registry)?;
        let pins = EnginePins::of(doc, registry)?;
        let rows: Vec<Value> = state.ids.iter().map(|row| Self::describe_row(doc, &pins, row)).collect();
        Ok(json!({"ok": true, "engineIds": rows}))
    }

    pub(super) fn describe_row(doc: &Document, pins: &EnginePins<'_>, row: &EngineIdRow) -> Value {
        let resolved = row.engine.as_deref().and_then(|eng| row.version.resolved(pins.pin(eng)));
        let assemblies = Self::assemblies_of(doc, pins.registry, &row.number);
        let commands = Self::commands_of(doc, &row.number);
        let missing = Self::on_machines(doc, pins, row).missing();
        let mut out = json!({
            "number": row.number,
            "rowId": row.row_id(),
            "name": row.name,
            "engine": row.engine,
            "version": row.version.json(),
            "resolvedVersion": resolved,
            "place": row.place,
            "assemblies": assemblies.len(),
            "commands": commands.len(),
            "missingMachines": missing,
        });
        if let Some(launch) = &row.launch {
            Coerce::put(&mut out, "launch", launch.view_json());
        }
        if !row.weight_formats.is_empty() {
            Coerce::put(&mut out, "weightFormats", json!(row.weight_formats));
        }
        Coerce::put(&mut out, CommandOffers::FIELD, row.offers.json());
        out
    }

    fn parse_draft(
        doc: &Document,
        registry: &RunnerRegistry,
        state: &EngineIdsState,
        body: &Value,
    ) -> Result<EngineIdDraft, AppError> {
        let fields = body.as_object().ok_or_else(|| AppError::new("body must be an object"))?;
        let existing = match fields.get("number").filter(|v| !v.is_null()) {
            None => None,
            Some(v) => {
                let num = v
                    .as_str()
                    .map(Coerce::strip)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| AppError::new("number must be text"))?;
                let found = state
                    .ids
                    .iter()
                    .find(|r| r.number == num)
                    .cloned()
                    .ok_or_else(|| AppError::with_status(format!("no engine id {num}"), 404))?;
                RowKey::check(&found, body, false)?;
                Some(found)
            }
        };
        let name = if fields.contains_key("name") {
            Self::clean_name(fields.get("name"))?
        } else {
            existing.as_ref().and_then(|r| r.name.clone())
        };
        if let Some(ref wanted) = name
            && let Some(holder) = state.ids.iter().find(|r| {
                existing.as_ref().map(|e| e.number.as_str()) != Some(r.number.as_str())
                    && r.name.as_ref().is_some_and(|n| n.to_lowercase() == wanted.to_lowercase())
            })
        {
            return Err(AppError::with_status(format!("engine id name {wanted:?} already belongs to {}", holder.number), 409));
        }
        let launch = Self::parse_launch(fields, existing.as_ref())?;
        let has_launch = launch.is_some();
        let engine = Self::parse_engine(doc, registry, fields, existing.as_ref(), has_launch)?;
        if has_launch && engine.is_none() {
            return Err(AppError::new("an engine id with custom launch must name an engine"));
        }
        let pins = EnginePins::of(doc, registry)?;
        let version = Self::parse_version(fields, existing.as_ref(), engine.as_deref(), &pins, has_launch)?;
        let copy_from = Self::parse_copy_from(doc, state, body, existing.is_some())?;
        let reassigned = existing.as_ref().filter(|row| row.engine != engine).map(|row| row.number.as_str());
        if let Some(source) = copy_from.as_deref().or(reassigned) {
            Self::check_target_commands(doc, registry, source, engine.as_deref())?;
        }
        let weight_formats = EngineIdFormats::parse_field(fields, existing.as_ref())?;
        let label = existing.as_ref().map_or(CommandTarget::NEW, |row| row.number.as_str());
        let target = CommandTarget { doc, registry, label, engine: engine.as_deref(), launch: launch.as_ref() };
        let kept = existing.as_ref().map_or_else(CommandOffers::none, |row| row.offers.clone());
        let offers = CommandOffers::offered(kept, fields.get(CommandOffers::FIELD), &target)?;
        Ok(EngineIdDraft { existing, copy_from, name, engine, version, launch, weight_formats, offers })
    }

    fn parse_launch(fields: &Map<String, Value>, existing: Option<&EngineIdRow>) -> Result<Option<EngineIdLaunch>, AppError> {
        if !fields.contains_key("launch") {
            return Ok(existing.and_then(|row| row.launch.clone()));
        }
        match fields.get("launch") {
            None | Some(Value::Null) => Ok(None),
            Some(said) => {
                let prev_adapter = existing.and_then(|row| row.launch.as_ref()).and_then(|l| l.adapter.clone());
                EngineIdLaunch::read_input(said, prev_adapter).map(Some)
            }
        }
    }

    fn parse_version(
        fields: &Map<String, Value>,
        existing: Option<&EngineIdRow>,
        engine: Option<&str>,
        pins: &EnginePins<'_>,
        has_launch: bool,
    ) -> Result<EngineIdVersion, AppError> {
        if fields.contains_key("version") || existing.map(|e| e.engine.as_deref()) != Some(engine) {
            EngineIdVersion::read_input(fields.get("version"), engine, pins, has_launch)
        } else if let Some(prev) = existing {
            if has_launch && engine.is_some_and(|eng| !pins.packaged(eng)) && prev.version.exact().is_none() {
                return Err(AppError::new("custom launch outside the catalog requires an exact version"));
            }
            Ok(prev.version.clone())
        } else {
            EngineIdVersion::read_input(None, engine, pins, has_launch)
        }
    }

    fn parse_engine(
        doc: &Document,
        registry: &RunnerRegistry,
        fields: &Map<String, Value>,
        existing: Option<&EngineIdRow>,
        has_launch: bool,
    ) -> Result<Option<String>, AppError> {
        if !fields.contains_key("engine") {
            let kept = existing.and_then(|r| r.engine.clone());
            if !has_launch && let Some(ref eng) = kept {
                let linked = EngineAdds::linked(doc, registry)?;
                if !registry.knows(eng) && linked.get(eng).is_none() {
                    return Err(AppError::new(format!("cannot remove custom launch while engine {eng} is outside the catalog")));
                }
            }
            return Ok(kept);
        }
        match fields.get("engine") {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(raw)) => {
                let trimmed = Coerce::strip(raw);
                if trimmed.is_empty() {
                    return Ok(None);
                }
                let linked = EngineAdds::linked(doc, registry)?;
                if registry.knows(trimmed) || linked.get(trimmed).is_some() {
                    EngineCatalog::id(trimmed)?;
                    return Ok(Some(trimmed.to_string()));
                }
                if has_launch {
                    if !EngineFolder::holds(trimmed) {
                        return Err(AppError::new(format!("engine {trimmed:?} names no folder")));
                    }
                    return Ok(Some(trimmed.to_string()));
                }
                EngineCatalog::id(trimmed)?;
                Err(AppError::with_status(format!("unknown engine {trimmed}"), 404))
            }
            Some(_) => Err(AppError::new("engine must be text or null")),
        }
    }

    /// Preview what a `put` would move (`POST /api/engine-ids/preview`), writing nothing.
    pub fn preview(doc: &Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let state = Self::state(doc, registry)?;
        let EngineIdDraft { existing, name, engine, version, weight_formats, .. } =
            Self::parse_draft(doc, registry, &state, body)?;
        let pins = EnginePins::of(doc, registry)?;
        let resolved = engine.as_deref().and_then(|eng| version.resolved(pins.pin(eng)));
        let missing = OnMachines::of(doc, engine.as_deref(), resolved).missing();
        let (number, assemblies, commands, engine_changed, version_changed, warning) = match existing {
            None => (Value::Null, Vec::new(), Vec::new(), false, false, None),
            Some(prev) => {
                let assemblies = Self::assemblies_of(doc, registry, &prev.number);
                let commands = Self::commands_of(doc, &prev.number);
                let eng_changed = prev.engine != engine;
                let ver_changed = prev.version != version;
                let warn = match (&prev.engine, eng_changed) {
                    (Some(old), true) => Some(format!("commands on {} were written for {old}", prev.number)),
                    _ => None,
                };
                (json!(prev.number), assemblies, commands, eng_changed, ver_changed, warn)
            }
        };
        let mut out = json!({
            "ok": true,
            "number": number,
            "name": name,
            "engine": engine,
            "version": version.json(),
            "resolvedVersion": resolved,
            "engineChanged": engine_changed,
            "versionChanged": version_changed,
            "warning": warning,
            "assemblies": assemblies,
            "commands": commands,
            "missingMachines": missing,
        });
        EngineIdFormats::attach_warnings(&mut out, &weight_formats, registry);
        Ok(out)
    }

    /// Create, rename, or reassign an engine ID (`POST /api/engine-ids/put`).
    pub fn put(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let mut state = Self::state(doc, registry)?;
        let new = body.get("number").is_none_or(Value::is_null);
        let given = if new { RowKey::of_new(body)? } else { None };
        // The same request again: its row is made, and this is its answer.
        if let Some(made) = given.as_ref().and_then(|key| state.ids.iter().find(|row| row.key == *key)) {
            return Self::answer(doc, registry, made);
        }
        if new && state.ids.len() >= Self::MOST {
            return Err(AppError::new("engine id list is full"));
        }
        let EngineIdDraft { existing, copy_from, name, engine, version, launch, weight_formats, offers } =
            Self::parse_draft(doc, registry, &state, body)?;
        let saved = match existing {
            Some(prev) => {
                let updated = EngineIdRow {
                    number: prev.number.clone(),
                    name,
                    engine,
                    version,
                    place: prev.place,
                    launch,
                    weight_formats,
                    key: prev.key.clone(),
                    offers,
                };
                if let Some(slot) = state.ids.iter_mut().find(|r| r.number == prev.number) {
                    *slot = updated.clone();
                }
                updated
            }
            None => {
                let place = state.ids.iter().map(|r| r.place).max().unwrap_or(0) + 1; // absent-ok: first row takes place 1
                let key = given.map_or_else(RowKey::fresh, Ok)?;
                let number = state.issue(doc);
                let created = EngineIdRow { number, name, engine, version, place, launch, weight_formats, key, offers };
                state.ids.push(created.clone());
                created
            }
        };
        doc.insert(Self::KEY.to_string(), state.value());
        Self::tell_formats(doc, registry);
        Self::sync_slot_runners(doc, &saved);
        if let Some(source) = copy_from {
            Self::copy_commands(doc, &source, &saved.number)?;
        }
        Self::answer(doc, registry, &saved)
    }

    /// The answer to a write: the list as it is now, and the row it was of.
    fn answer(doc: &Document, registry: &RunnerRegistry, saved: &EngineIdRow) -> Result<Value, AppError> {
        let mut out = Self::list(doc, registry)?;
        let pins = EnginePins::of(doc, registry)?;
        Coerce::put(&mut out, "engineId", Self::describe_row(doc, &pins, saved));
        EngineIdFormats::attach_warnings(&mut out, &saved.weight_formats, registry);
        Ok(out)
    }

    /// `put` of an agent (`POST /api/agent/engine-ids/put`, #714): as an operator's, but `"launch": null` on a row with an adapter is
    /// refused with 409 — a person erases a line and its adapter, on the page.
    pub fn put_as_agent(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let number = body.get("number").and_then(Value::as_str).map(Coerce::strip);
        if body.get("launch").is_some_and(Value::is_null)
            && let Some(number) = number
            && let Some(row) = Self::find(doc, registry, number)?
            && row.launch.as_ref().is_some_and(|launch| launch.adapter.is_some())
        {
            return Err(AppError::with_status(
                format!("the launch line of {number} and its adapter are erased only on the caravan's page, by a person"),
                409,
            ));
        }
        Self::put(doc, registry, body)
    }

    /// Remove an engine ID (`POST /api/engine-ids/remove`). Refused with 409 naming its assemblies while any assembly uses it. The marks
    /// of the models for its number go with it, the ones taken off too (#720).
    pub fn remove(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let number = body
            .get("number")
            .and_then(Value::as_str)
            .map(Coerce::strip)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::new("number is required"))?;
        let mut state = Self::state(doc, registry)?;
        if !state.ids.iter().any(|r| r.number == number) {
            return Err(AppError::with_status(format!("no engine id {number}"), 404));
        }
        let assemblies = Self::assemblies_of(doc, registry, number);
        if !assemblies.is_empty() {
            let names: Vec<String> = assemblies
                .iter()
                .map(|a| {
                    let cell = Coerce::text(a.get("cellId"));
                    match a.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                        Some(label) => format!("{cell} ({label})"),
                        None => cell,
                    }
                })
                .collect();
            return Err(AppError::with_status(format!("engine id {number} is used by assemblies: {}", names.join(", ")), 409));
        }
        state.ids.retain(|r| r.number != number);
        doc.insert(Self::KEY.to_string(), state.value());
        // In the same write: a number given again starts with no mark of a model (#720, #708).
        ModelFits::forget_gone(doc, registry)?;
        Self::tell_formats(doc, registry);
        if let Some(entries) = doc.get_mut("paramEntries").and_then(Value::as_object_mut) {
            for entry in entries.values_mut() {
                if let Some(cmds) = entry.get_mut("commands").and_then(Value::as_object_mut) {
                    cmds.shift_remove(number);
                }
            }
        }
        Self::list(doc, registry)
    }

    /// Reorder engine IDs (`POST /api/engine-ids/order`): requires a complete permutation of current `number`s.
    pub fn order(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let order = body.get("order").and_then(Value::as_array).ok_or_else(|| AppError::new("engine id order must be a list"))?;
        let mut state = Self::state(doc, registry)?;
        let mut seen = std::collections::HashSet::new();
        let valid = order.len() == state.ids.len()
            && order.iter().all(|v| v.as_str().is_some_and(|num| seen.insert(num) && state.ids.iter().any(|r| r.number == num)));
        if !valid {
            return Err(AppError::new("engine ids changed: reload before saving their order"));
        }
        for (idx, num_val) in order.iter().enumerate() {
            if let Some(num) = num_val.as_str()
                && let Some(row) = state.ids.iter_mut().find(|r| r.number == num)
            {
                row.place = i64::try_from(idx + 1).unwrap_or(i64::MAX);
            }
        }
        state.ids.sort_by_key(|r| r.place);
        doc.insert(Self::KEY.to_string(), state.value());
        Self::list(doc, registry)
    }
}
