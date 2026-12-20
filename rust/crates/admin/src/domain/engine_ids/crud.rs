//! `/api/engine-ids` operations: list, preview reassignment impact, put (create, rename, reassign, copy commands), remove, and reorder.

use super::{EngineIdFormats, EngineIdLaunch, EngineIdRow, EngineIdVersion, EngineIds, EngineIdsState};
use crate::domain::aliases::{AliasCommandRule, AliasTemplate};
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
        let assemblies = Self::assemblies_of(doc, &row.number);
        let commands = Self::commands_of(doc, &row.number);
        let missing = Self::missing_machines(doc, row.engine.as_deref(), resolved);
        let mut out = json!({
            "number": row.number,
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
        let copy_from = Self::parse_copy_from(state, body, existing.is_some())?;
        let reassigned = existing.as_ref().filter(|row| row.engine != engine).map(|row| row.number.as_str());
        if let Some(source) = copy_from.as_deref().or(reassigned) {
            Self::check_target_commands(doc, registry, source, engine.as_deref())?;
        }
        let weight_formats = EngineIdFormats::parse_field(fields, existing.as_ref())?;
        Ok(EngineIdDraft { existing, copy_from, name, engine, version, launch, weight_formats })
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

    /// Check the raw commands that would reach the target before touching the ID, its slots or any alias.
    /// Reading through the alias list would silently skip a row if even one of its commands failed to parse.
    fn check_target_commands(
        doc: &Document,
        registry: &RunnerRegistry,
        source: &str,
        engine: Option<&str>,
    ) -> Result<(), AppError> {
        let entries = doc.get("paramEntries").and_then(Value::as_object);
        for (id, entry) in entries.into_iter().flatten() {
            let Some(command) = entry.get("commands").and_then(|commands| commands.get(source)).filter(|cmd| !cmd.is_null())
            else {
                continue;
            };
            AliasTemplate::read(entry.get("template"))
                .and_then(|template| {
                    let part = crate::domain::aliases::AliasPart::read(entry.get("part"), &template)?;
                    let parsed = AliasCommandRule::for_alias(command, &template, part.as_ref(), registry, source, engine)?;
                    let role = crate::domain::aliases::Aliases::parse_role_field(entry.get("role"))?;
                    parsed.check_places(role, source)
                })
                .map_err(|error| AppError { message: format!("alias {id}: {error}"), ..error })?;
        }
        Ok(())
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
        let missing = Self::missing_machines(doc, engine.as_deref(), resolved);
        let (number, assemblies, commands, engine_changed, version_changed, warning) = match existing {
            None => (Value::Null, Vec::new(), Vec::new(), false, false, None),
            Some(prev) => {
                let assemblies = Self::assemblies_of(doc, &prev.number);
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
        if state.ids.len() >= Self::MOST && body.get("number").filter(|v| !v.is_null()).is_none() {
            return Err(AppError::new("engine id list is full"));
        }
        let EngineIdDraft { existing, copy_from, name, engine, version, launch, weight_formats } =
            Self::parse_draft(doc, registry, &state, body)?;
        let saved = match existing {
            Some(prev) => {
                let updated =
                    EngineIdRow { number: prev.number.clone(), name, engine, version, place: prev.place, launch, weight_formats };
                if let Some(slot) = state.ids.iter_mut().find(|r| r.number == prev.number) {
                    *slot = updated.clone();
                }
                updated
            }
            None => {
                let place = state.ids.iter().map(|r| r.place).max().unwrap_or(0) + 1; // absent-ok: first row takes place 1
                let created = EngineIdRow { number: state.issue(doc), name, engine, version, place, launch, weight_formats };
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
        let mut out = Self::list(doc, registry)?;
        let pins = EnginePins::of(doc, registry)?;
        Coerce::put(&mut out, "engineId", Self::describe_row(doc, &pins, &saved));
        EngineIdFormats::attach_warnings(&mut out, &saved.weight_formats, registry);
        Ok(out)
    }

    fn parse_copy_from(state: &EngineIdsState, body: &Value, is_edit: bool) -> Result<Option<String>, AppError> {
        let Some(raw) = body.get("copyCommandsFrom").filter(|v| !v.is_null()) else {
            return Ok(None);
        };
        let source = raw
            .as_str()
            .map(Coerce::strip)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::new("copyCommandsFrom must be an engine id number"))?;
        if is_edit {
            return Err(AppError::new("copyCommandsFrom is only for a new engine id"));
        }
        if !state.ids.iter().any(|r| r.number == source) {
            return Err(AppError::with_status(format!("no engine id {source}"), 404));
        }
        Ok(Some(source.to_string()))
    }

    fn copy_commands(doc: &mut Document, from: &str, to: &str) -> Result<(), AppError> {
        let Some(entries) = doc.get_mut("paramEntries").and_then(Value::as_object_mut) else {
            return Ok(());
        };
        for entry in entries.values_mut() {
            if let Some(cmds) = entry.get_mut("commands").and_then(Value::as_object_mut)
                && let Some(cmd) = cmds.get(from).cloned()
            {
                cmds.insert(to.to_string(), cmd);
            }
        }
        Ok(())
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
        let assemblies = Self::assemblies_of(doc, number);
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
