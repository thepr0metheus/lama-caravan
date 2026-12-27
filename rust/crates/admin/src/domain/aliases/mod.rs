//! New-format aliases (`paramEntries` in `admin.json`, issue #648 step 2): single-language `name`, mandatory `comment`, `group`, `place`,
//! `template`, and `commands` keyed by engine ID (`E1`, `E2`, …), plus `/api/aliases*` endpoints.

mod advice_places;
pub mod agent;
pub mod command;
mod part;
pub use part::AliasPart;
pub(crate) use part::PartMask;
mod compare;
mod crud;
#[path = "migration/fields_to_values.rs"]
mod fields_to_values;
mod form_id;
mod holders;
mod id_mint;
#[path = "migration/ids.rs"]
mod ids;
#[path = "migration/legacy.rs"]
mod legacy;
pub(crate) use legacy::LegacyFields;
mod line;
#[path = "migration/line_check.rs"]
mod line_check;
pub mod migrate;
mod migrate_row;
mod placed;
pub mod ready;
mod role_values;
mod roles;
mod service_fields;
pub mod template;
mod value_notes;
mod values;
pub use placed::{Destination, PlacedValue};

pub use advice_places::{AdvicePlaces, Unplaced, UnplacedAdvice};
pub use command::{AliasCommand, AliasCommandRule, OperatorFlags};
pub use compare::{AliasFlags, Discrepancy, LauncherDefault, LineComparison, OldLaunch, OwnRun};
pub use fields_to_values::{FieldsToValues, Translation};
pub use id_mint::AliasIdMint;
pub use ids::{AliasIdsMove, AliasMeaning, Carry, IdsMoved};
pub use line::{
    AliasLine, CaravanValues, LaunchWords, LineSource, LineUnit, OwnPlace, OwnWords, ServicePart, ServiceText, ZeroWindow,
};
pub use line_check::{BuildLines, LineCheck};
pub use migrate::AliasesMove;
pub use ready::{AliasesLang, ReadyAliasesTable};
pub use role_values::{AliasRoles, BuildRoles, RoleRefusal, RoleWriter};
pub use service_fields::ServiceFields;
pub use template::AliasTemplate;
pub use value_notes::{ValueNote, ValueNotes};
pub use values::{BuildValue, BuildValues};
pub(crate) use values::{TurnedValue, ValueTurn};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod ids_tests;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod line_tests;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod role_tests;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

use super::engine_ids::{EngineIdRow, EngineIds};
use super::param_entries::ParamEntries;
use super::param_groups::ParamGroups;
use super::runner::RunnerRegistry;
use crate::store::base::Document;
use form_id::FormIdRow;
use rules::{AliasRole, AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Validated new-format alias record stored in `paramEntries[id]`.
#[derive(Debug, Clone, PartialEq)]
pub struct AliasRecord {
    /// Permanent identifier (`u-<uuid>` for new aliases, or preserved dictionary key).
    pub id: String,
    /// Single-language human name (1–80 chars, unique across Caravan).
    pub name: String,
    /// Mandatory description (1–4000 chars, no control chars except `\n`).
    pub comment: String,
    /// Group ID in `paramGroups`.
    pub group: String,
    /// Order position within `group`.
    pub place: i64,
    /// Optional system role held by this alias (`contract/alias_roles.json`).
    pub role: Option<AliasRole>,
    /// Value template and constraints.
    pub template: AliasTemplate,
    /// Which pieces of the selected file the alias names.
    pub part: Option<AliasPart>,
    /// Per-engine-ID commands (`"E1" -> AliasCommand`).
    pub commands: BTreeMap<String, AliasCommand>,
    /// What each value is for (#692): one note to a value for every engine ID. None for an alias nobody wrote a note for.
    pub notes: ValueNotes,
    /// The ID the alias was moved from (`aliasIdsMoved`, #651 step 7): none for an alias no move gave its ID. Read, never written back.
    pub was: Option<String>,
}

impl AliasRecord {
    /// Whether a JSON object in `paramEntries` uses the new alias record shape (`template` + `commands`).
    pub fn is_new_shape(row: &Value) -> bool {
        row.as_object().is_some_and(|obj| obj.contains_key("template") && obj.contains_key("commands"))
    }

    /// What the alias meant before IDs moved (`AliasMeaning`): the key the frozen table of field pairs knows it by.
    pub fn meaning(&self) -> &str {
        AliasMeaning::of(&self.id, self.role, self.was.as_deref())
    }

    /// Stored JSON representation of the alias record (no author mark, no `help`/`helpKey`/`helpField`).
    pub fn json(&self) -> Value {
        let cmds: Map<String, Value> = self.commands.iter().map(|(k, v)| (k.clone(), v.json())).collect();
        let mut row = json!({
            "id": self.id,
            "name": self.name,
            "comment": self.comment,
            "group": self.group,
            "place": self.place,
            "role": self.role.map(AliasRole::id),
            "template": self.template.json(),
            "commands": cmds,
        });
        if let Some(part) = &self.part {
            Coerce::put(&mut row, "part", part.json());
        }
        if !self.notes.is_none() {
            Coerce::put(&mut row, "valueNotes", self.notes.json());
        }
        row
    }
}

/// Reader, validator, and transitional projector for new-format aliases.
pub struct Aliases;

impl Aliases {
    pub(super) const NAME_MAX: usize = 80;
    pub(super) const COMMENT_MAX: usize = 4000;

    /// Validate and clean an alias `name` (1–80 chars, no control chars, trimmed).
    pub fn clean_name(raw: Option<&Value>) -> Result<String, AppError> {
        let text = raw.and_then(Value::as_str).ok_or_else(|| AppError::new("name is required"))?;
        if text.chars().any(char::is_control) {
            return Err(AppError::new("name cannot contain control characters"));
        }
        let trimmed = Coerce::strip(text);
        if trimmed.is_empty() || trimmed.chars().count() > Self::NAME_MAX {
            return Err(AppError::new(format!("name must be 1–{} characters", Self::NAME_MAX)));
        }
        Ok(trimmed.to_string())
    }

    /// Validate and clean a mandatory `comment` (1–4000 chars, `\r\n`/`\r` normalized to `\n`, no other control chars).
    pub fn clean_comment(raw: Option<&Value>) -> Result<String, AppError> {
        let text = raw.and_then(Value::as_str).ok_or_else(|| AppError::new("comment is required"))?;
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        if normalized.chars().any(|c| c != '\n' && c.is_control()) {
            return Err(AppError::new("comment cannot contain control characters other than newlines"));
        }
        let trimmed = normalized.trim();
        let count = trimmed.chars().count();
        if count == 0 {
            return Err(AppError::new("comment is required"));
        }
        if count > Self::COMMENT_MAX {
            return Err(AppError::new(format!("comment must be 1–{} characters", Self::COMMENT_MAX)));
        }
        Ok(trimmed.to_string())
    }

    /// Read and validate all new-format alias records from `doc["paramEntries"]`, ordered by `(group_order, place, id)`.
    pub fn rows(doc: &Document, registry: &RunnerRegistry) -> Result<(Vec<AliasRecord>, usize), AppError> {
        let groups = ParamGroups::ids(doc)?;
        let engine_ids = EngineIds::rows(doc, registry)?;
        let mut records = Vec::new();
        let mut seen_roles = BTreeSet::new();
        let mut unread = 0_usize;
        if let Some(section) = doc.get("paramEntries") {
            let Some(entries) = section.as_object() else {
                return Ok((Vec::new(), 1));
            };
            for (key, raw) in entries {
                if !AliasRecord::is_new_shape(raw) {
                    unread += 1;
                    continue;
                }
                match Self::read_stored_row(key, raw, &groups, &engine_ids, registry)
                    .map(|rec| AliasRecord { was: IdsMoved::was(doc, key).map(str::to_string), ..rec })
                {
                    Ok(rec) => {
                        if rec.role.is_some_and(|r| !seen_roles.insert(r)) {
                            unread += 1;
                        } else {
                            records.push(rec);
                        }
                    }
                    Err(_) => unread += 1,
                }
            }
        }
        records.sort_by_key(|rec| {
            let g_pos = groups.iter().position(|g| g == &rec.group).unwrap_or(groups.len()); // absent-ok: checked above
            (g_pos, rec.place, rec.id.clone())
        });
        Ok((records, unread))
    }

    fn read_stored_row(
        key: &str,
        raw: &Value,
        groups: &[String],
        engine_ids: &[EngineIdRow],
        registry: &RunnerRegistry,
    ) -> Result<AliasRecord, AppError> {
        ParamEntries::id(key)?;
        if raw.get("id").and_then(Value::as_str) != Some(key) {
            return Err(AppError::new("stored alias id mismatch"));
        }
        let name = Self::clean_name(raw.get("name"))?;
        let comment = Self::clean_comment(raw.get("comment"))?;
        let group = raw.get("group").and_then(Value::as_str).unwrap_or("").to_string();
        if !groups.iter().any(|g| g == &group) {
            return Err(AppError::new("unknown group"));
        }
        let place = raw.get("place").and_then(Value::as_i64).ok_or_else(|| AppError::new("place must be an integer"))?;
        let role = Self::parse_role_field(raw.get("role"))?;
        let template = AliasTemplate::read(raw.get("template"))?;
        let part = AliasPart::read(raw.get("part"), &template)?;
        let commands = Self::parse_commands(raw.get("commands"), &template, part.as_ref(), engine_ids, registry, true)?;
        let notes = ValueNotes::read(raw.get("valueNotes"), &template)?;
        if let Some(r) = role {
            Self::stored_role_fit(r, &template, &commands)?;
        }
        Ok(AliasRecord { id: key.to_string(), name, comment, group, place, role, template, part, commands, notes, was: None })
    }

    pub(super) fn parse_commands(
        raw: Option<&Value>,
        template: &AliasTemplate,
        part: Option<&AliasPart>,
        engine_ids: &[EngineIdRow],
        registry: &RunnerRegistry,
        allow_removed_engine_id: bool,
    ) -> Result<BTreeMap<String, AliasCommand>, AppError> {
        let Some(val) = raw else {
            return Ok(BTreeMap::new());
        };
        let obj = val.as_object().ok_or_else(|| AppError::new("commands must be an object"))?;
        let mut out = BTreeMap::new();
        for (eid, cmd_val) in obj {
            if cmd_val.is_null() {
                continue;
            }
            let row = match engine_ids.iter().find(|r| &r.number == eid) {
                Some(found) => Some(found),
                None if allow_removed_engine_id => None,
                None => return Err(AppError::with_status(format!("no engine id {eid}"), 404)),
            };
            let engine = row.and_then(|r| r.engine.as_deref());
            let cmd = AliasCommandRule::for_alias(cmd_val, template, part, registry, eid, engine)?;
            out.insert(eid.clone(), cmd);
        }
        Ok(out)
    }

    /// Answer for `GET /api/aliases`: groups in order, aliases by place, and engine IDs with what the build form reads of each
    /// (`FormIdRow`).
    pub fn list(doc: &Document, registry: &RunnerRegistry) -> Result<Value, AppError> {
        let groups = ParamGroups::list(doc)?;
        let (aliases, unread) = Self::rows(doc, registry)?;
        let mut eid_list = EngineIds::list(doc, registry)?;
        let id_rows = EngineIds::rows(doc, registry)?;
        if let Some(items) = eid_list.get_mut("engineIds").and_then(Value::as_array_mut) {
            for item in items {
                let number = Coerce::stripped(item.get("number"));
                FormIdRow::put(item, id_rows.iter().find(|row| row.number == number), registry);
            }
        }
        let roles = Self::roles_json(&aliases);
        Ok(json!({
            "ok": true,
            "groups": groups,
            "aliases": aliases.iter().map(AliasRecord::json).collect::<Vec<_>>(),
            "roles": roles,
            "engineIds": eid_list.get("engineIds").cloned().unwrap_or_else(|| json!([])),
            "unread": unread,
        }))
    }

    /// Duplicate-flag warnings when `commands` shares a flag on the same `engineId` with another existing alias (`own_id` excluded).
    pub fn duplicate_flag_warnings(
        existing: &[AliasRecord],
        own_id: Option<&str>,
        commands: &BTreeMap<String, AliasCommand>,
    ) -> Vec<Value> {
        let mut warnings = Vec::new();
        for (eid, cmd) in commands {
            for flag in cmd.declared_flags() {
                for other in existing {
                    if own_id == Some(other.id.as_str()) {
                        continue;
                    }
                    if other.commands.get(eid).is_some_and(|c| c.declared_flags().iter().any(|f| f == &flag)) {
                        warnings.push(json!({
                            "engineId": eid,
                            "flag": flag,
                            "aliasId": other.id,
                            "aliasName": other.name,
                            "message": format!("{eid}: flag {flag} is also used by alias {:?} ({})", other.name, other.id),
                        }));
                    }
                }
            }
        }
        warnings
    }

    /// Check that a set of alias IDs with values on `engine_id` do not write the same flag twice (refused on assembly/set save).
    pub fn check_value_flag_conflicts(
        existing: &[AliasRecord],
        engine_id: &str,
        valued_alias_ids: &[&str],
    ) -> Result<(), AppError> {
        let mut seen: BTreeMap<String, (&str, &str)> = BTreeMap::new();
        for alias in existing {
            if !valued_alias_ids.contains(&alias.id.as_str()) {
                continue;
            }
            let Some(cmd) = alias.commands.get(engine_id) else { continue };
            for flag in cmd.flags() {
                if let Some((prev_id, prev_name)) = seen.get(&flag)
                    && *prev_id != alias.id.as_str()
                {
                    return Err(AppError::with_status(
                        format!(
                            "aliases {prev_name:?} ({prev_id}) and {:?} ({}) both write {flag} on {engine_id}",
                            alias.name, alias.id
                        ),
                        409,
                    )
                    .said(
                        "trainFlags",
                        [("first", *prev_name), ("second", alias.name.as_str()), ("flag", flag.as_str()), ("id", engine_id)],
                    ));
                }
                seen.insert(flag, (&alias.id, &alias.name));
            }
        }
        Ok(())
    }

    /// Agent schemas and standing see a command only when all IDs of the engine agree.
    pub(crate) fn bindings(doc: &Document, registry: &RunnerRegistry) -> Result<(Vec<Value>, usize), AppError> {
        let (records, unread) = Self::rows(doc, registry)?;
        let mut engines: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for row in EngineIds::rows(doc, registry)? {
            if let Some(engine) = row.engine
                && registry.get(&engine).starts_from_commands()
            {
                engines.entry(engine).or_default().push(row.number);
            }
        }
        let mut out = Vec::with_capacity(records.len());
        for record in records {
            let mut carriers = Map::new();
            for (engine, ids) in &engines {
                let Some(command) = ids.first().and_then(|id| record.commands.get(id)) else { continue };
                if !ids.iter().all(|id| record.commands.get(id) == Some(command)) {
                    continue;
                }
                let args = match command {
                    AliasCommand::Words { words } | AliasCommand::Placed { words, .. } | AliasCommand::List { words, .. } => {
                        words
                    }
                    AliasCommand::Switch { on, .. } => on,
                };
                let mut binding = json!({"args":args,"flags":command.flags(),"source":"owner"});
                if let Some(choices) = command.choices() {
                    Coerce::put(&mut binding, "choices", json!(choices));
                }
                carriers.insert(engine.clone(), binding);
            }
            let mut row = record.json();
            Coerce::put(&mut row, "kind", record.template.agent_kind());
            Coerce::put(&mut row, "label", json!(record.name));
            Coerce::put(&mut row, "carriers", Value::Object(carriers));
            out.push(row);
        }
        Ok((out, unread))
    }
}
