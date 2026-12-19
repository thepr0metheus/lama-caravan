//! `/api/aliases` write and preview operations: `preview`, `put` (create with server-minted `u-<uuid>` ID or update existing), `move_alias`
//! (drag-and-drop reorder within or across groups in one save), and `remove` (refused while referenced by assemblies or launch sets).

use super::{AliasIdMint, AliasPart, AliasRecord, AliasTemplate, Aliases, ValueNotes};
use crate::domain::engine_ids::EngineIds;
use crate::domain::param_entries::ParamEntries;
use crate::domain::param_favorites::ParamFavorites;
use crate::domain::param_groups::ParamGroups;
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

impl Aliases {
    /// Preview an alias draft (`POST /api/aliases/preview`), writing nothing: returns `{ok, errors, warnings, examples}`.
    pub fn preview(doc: &Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        Self::draft_preview(doc, registry, body).map(|(answer, _)| answer)
    }

    /// Pass the validated part out of the document lock before accessing a model.
    pub(crate) fn draft_preview(
        doc: &Document,
        registry: &RunnerRegistry,
        body: &Value,
    ) -> Result<(Value, Option<AliasPart>), AppError> {
        let fields = body.as_object().ok_or_else(|| AppError::new("body must be an object"))?;
        let (existing, _) = Self::rows(doc, registry)?;
        let (groups, engine_ids) = (ParamGroups::ids(doc)?, EngineIds::rows(doc, registry)?);
        let mut errors = Vec::new();
        let own_id = Self::preview_id(doc, fields.get("id"), &mut errors);
        Self::preview_identity(doc, fields, &existing, own_id.as_deref(), &mut errors);
        let group = fields.get("group").and_then(Value::as_str).map(Coerce::strip).unwrap_or("");
        if group.is_empty() || !groups.iter().any(|g| g == group) {
            errors.push("unknown parameter group".into());
        }
        let template = AliasTemplate::read(fields.get("template")).map_err(|e| errors.push(e.message)).ok();
        let prev_role = own_id.as_deref().and_then(|id| existing.iter().find(|r| r.id == id)).and_then(|r| r.role);
        let mut part = None;
        let mut refusal = None;
        let (warnings, examples) = match template {
            None => {
                if let Err(e) = Self::parse_role_field(fields.get("role")) {
                    errors.push(e.message);
                }
                (Vec::new(), Value::Object(Map::new()))
            }
            Some(ref tmpl) => match AliasPart::read(fields.get("part"), tmpl).and_then(|parsed| {
                part = parsed;
                let cmds = Self::parse_commands(fields.get("commands"), tmpl, part.as_ref(), &engine_ids, registry, false)?;
                let before = own_id.as_deref().and_then(|id| existing.iter().find(|r| r.id == id));
                ValueNotes::resolve(fields.get("valueNotes"), before.map(|r| (&r.template, &r.notes)), tmpl)?;
                Ok(cmds)
            }) {
                Ok(cmds) => {
                    if let Err(e) = Self::resolve_put_role(&existing, own_id.as_deref(), prev_role, fields, tmpl, &cmds) {
                        if e.said.is_some() {
                            refusal = Some(e.answer());
                        }
                        errors.push(e.message);
                    }
                    let warns = Self::duplicate_flag_warnings(&existing, own_id.as_deref(), &cmds);
                    let ex: Map<String, Value> = cmds.iter().map(|(eid, c)| (eid.clone(), c.preview_example(tmpl))).collect();
                    (warns, Value::Object(ex))
                }
                Err(e) => {
                    if e.said.is_some() {
                        refusal = Some(e.answer());
                    }
                    errors.push(e.message);
                    (Vec::new(), Value::Object(Map::new()))
                }
            },
        };
        let mut answer = json!({"ok": errors.is_empty(), "errors": errors, "warnings": warnings, "examples": examples});
        if let Some(reason) = refusal {
            Coerce::put(&mut answer, "refusal", reason);
        }
        Ok((answer, part))
    }

    fn preview_identity(
        doc: &Document,
        fields: &Map<String, Value>,
        existing: &[AliasRecord],
        own_id: Option<&str>,
        errors: &mut Vec<String>,
    ) {
        match Self::clean_name(fields.get("name")) {
            Ok(name) => {
                if let Some(holder) = Self::name_holder(doc, existing, own_id, &name) {
                    errors.push(format!("name {name:?} already belongs to alias {holder}"));
                }
            }
            Err(e) => errors.push(e.message),
        }
        if let Err(e) = Self::clean_comment(fields.get("comment")) {
            errors.push(e.message);
        }
    }

    fn preview_id(doc: &Document, raw: Option<&Value>, errors: &mut Vec<String>) -> Option<String> {
        let val = raw.filter(|v| !v.is_null())?;
        let Some(id) = val.as_str().map(Coerce::strip).filter(|s| !s.is_empty()) else {
            errors.push("id must be text".into());
            return None;
        };
        if !doc.get("paramEntries").and_then(Value::as_object).is_some_and(|e| e.contains_key(id)) {
            errors.push(format!("no alias {id}"));
        }
        Some(id.to_string())
    }

    /// Create or update an alias (`POST /api/aliases/put`): without `id`, mints a new `u-<uuid>` via `mint`; with an unknown `id`, refuses
    /// 404 `"no alias <id>"`; duplicate name across Caravan refuses 409 naming the holder ID.
    pub fn put(doc: &mut Document, registry: &RunnerRegistry, mint: &AliasIdMint, body: &Value) -> Result<Value, AppError> {
        let fields = body.as_object().ok_or_else(|| AppError::new("body must be an object"))?;
        let (existing, _) = Self::rows(doc, registry)?;
        let groups = ParamGroups::ids(doc)?;
        let engine_ids = EngineIds::rows(doc, registry)?;

        let (id, prev_place) = Self::put_id_and_place(doc, mint, fields.get("id"))?;

        let name = Self::clean_name(fields.get("name"))?;
        if let Some(holder) = Self::name_holder(doc, &existing, Some(id.as_str()), &name) {
            return Err(AppError::with_status(format!("name {name:?} already belongs to alias {holder}"), 409));
        }
        let comment = Self::clean_comment(fields.get("comment"))?;
        let group = fields
            .get("group")
            .and_then(Value::as_str)
            .map(Coerce::strip)
            .filter(|s| !s.is_empty() && groups.iter().any(|g| g == s))
            .ok_or_else(|| AppError::new("unknown parameter group"))?
            .to_string();
        let template = AliasTemplate::read(fields.get("template"))?;
        let part = AliasPart::read(fields.get("part"), &template)?;
        let commands = Self::parse_commands(fields.get("commands"), &template, part.as_ref(), &engine_ids, registry, false)?;
        let before = existing.iter().find(|r| r.id == id);
        let notes = ValueNotes::resolve(fields.get("valueNotes"), before.map(|r| (&r.template, &r.notes)), &template)?;
        let prev_role = before.and_then(|r| r.role);
        let role = Self::resolve_put_role(&existing, Some(id.as_str()), prev_role, fields, &template, &commands)?;
        Self::check_saved_sets_compatible(doc, &id, &template, &commands)?;

        let place = match fields.get("place").filter(|v| !v.is_null()) {
            Some(v) => v.as_i64().ok_or_else(|| AppError::new("place must be an integer"))?,
            None => prev_place.unwrap_or_else(|| Self::next_place_in_group(&existing, &group)),
        };

        let warnings = Self::duplicate_flag_warnings(&existing, Some(id.as_str()), &commands);
        let examples: Map<String, Value> = commands.iter().map(|(eid, c)| (eid.clone(), c.preview_example(&template))).collect();
        let record =
            AliasRecord { id: id.clone(), name, comment, group, place, role, template, part, commands, notes, was: None };
        let value = record.json();
        ParamEntries::section(doc, "paramEntries")?.insert(id.clone(), value.clone());
        Ok(json!({
            "ok": true,
            "id": id,
            "alias": value,
            "warnings": warnings,
            "examples": examples,
        }))
    }

    fn put_id_and_place(doc: &Document, mint: &AliasIdMint, raw: Option<&Value>) -> Result<(String, Option<i64>), AppError> {
        let Some(v) = raw.filter(|v| !v.is_null()) else {
            return Ok((mint.next(doc)?, None));
        };
        let asked = v.as_str().map(Coerce::strip).filter(|s| !s.is_empty()).ok_or_else(|| AppError::new("id must be text"))?;
        ParamEntries::id(asked)?;
        let stored_prev = doc
            .get("paramEntries")
            .and_then(Value::as_object)
            .and_then(|e| e.get(asked))
            .ok_or_else(|| AppError::with_status(format!("no alias {asked}"), 404))?;
        Ok((asked.to_string(), stored_prev.get("place").and_then(Value::as_i64)))
    }

    fn name_holder(doc: &Document, existing: &[AliasRecord], own_id: Option<&str>, wanted: &str) -> Option<String> {
        let lower = wanted.to_lowercase();
        if let Some(found) = existing.iter().find(|r| own_id != Some(r.id.as_str()) && r.name.to_lowercase() == lower) {
            return Some(found.id.clone());
        }
        let entries = doc.get("paramEntries").and_then(Value::as_object);
        for (key, row) in entries.into_iter().flatten() {
            if own_id == Some(key.as_str()) || AliasRecord::is_new_shape(row) {
                continue;
            }
            if row.get("label").and_then(Value::as_str).is_some_and(|l| l.to_lowercase() == lower) {
                return Some(key.clone());
            }
        }
        None
    }

    fn next_place_in_group(existing: &[AliasRecord], group: &str) -> i64 {
        existing.iter().filter(|r| r.group == group).map(|r| r.place).max().unwrap_or(0) + 1 // absent-ok: first alias in group takes place 1
    }

    fn check_saved_sets_compatible(
        doc: &Document,
        alias_id: &str,
        template: &AliasTemplate,
        commands: &std::collections::BTreeMap<String, super::AliasCommand>,
    ) -> Result<(), AppError> {
        let union_choices: Option<Vec<String>> = matches!(template, AliasTemplate::List).then(|| {
            let mut all = Vec::new();
            for cmd in commands.values() {
                for c in cmd.choices().into_iter().flatten() {
                    if !all.contains(c) {
                        all.push(c.clone());
                    }
                }
            }
            all
        });
        for (set_id, set) in doc.get("launchSets").and_then(Value::as_object).into_iter().flatten() {
            if let Some(val) = set.get("values").and_then(|v| v.get(alias_id))
                && let Err(why) = template.check_value(val, union_choices.as_deref())
            {
                let set_name = set.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(set_id.as_str());
                return Err(AppError::with_status(
                    format!("changed template would invalidate launch set {set_name:?}: {why}"),
                    409,
                ));
            }
        }
        Ok(())
    }

    /// Move an alias within or across groups (`POST /api/aliases/move` `{id, group, before}`), rewriting all `place` values of the target
    /// group (and compacting the old group when changed) in one save.
    pub fn move_alias(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let req_str = |k: &str| {
            body.get(k)
                .and_then(Value::as_str)
                .map(Coerce::strip)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| AppError::new(format!("{k} is required")))
        };
        let (id, target_group) = (req_str("id")?, req_str("group")?);
        if !ParamGroups::ids(doc)?.iter().any(|g| g == target_group) {
            return Err(AppError::new("unknown parameter group"));
        }
        let before = match body.get("before").filter(|v| !v.is_null()) {
            None => None,
            Some(v) => Some(
                v.as_str()
                    .map(Coerce::strip)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| AppError::new("before must be text or null"))?,
            ),
        };
        let (records, _) = Self::rows(doc, registry)?;
        let moving =
            records.iter().find(|r| r.id == id).cloned().ok_or_else(|| AppError::with_status(format!("no alias {id}"), 404))?;
        let mut target_ids: Vec<String> =
            records.iter().filter(|r| r.group == target_group && r.id != id).map(|r| r.id.clone()).collect();
        match before {
            None => target_ids.push(id.to_string()),
            Some(anchor) if anchor == id => target_ids.push(id.to_string()),
            Some(anchor) => {
                let pos = target_ids
                    .iter()
                    .position(|item| item == anchor)
                    .ok_or_else(|| AppError::with_status(format!("alias {anchor} is not in group {target_group}"), 404))?;
                target_ids.insert(pos, id.to_string());
            }
        }
        Self::write_group_places(doc, target_group, &target_ids)?;
        if moving.group != target_group {
            let left_ids: Vec<String> =
                records.iter().filter(|r| r.group == moving.group && r.id != id).map(|r| r.id.clone()).collect();
            Self::write_group_places(doc, &moving.group, &left_ids)?;
        }
        let (updated, _) = Self::rows(doc, registry)?;
        let group_rows: Vec<Value> = updated.iter().filter(|r| r.group == target_group).map(AliasRecord::json).collect();
        Ok(json!({"ok": true, "id": id, "group": target_group, "aliases": group_rows}))
    }

    fn write_group_places(doc: &mut Document, group: &str, ids: &[String]) -> Result<(), AppError> {
        let entries = ParamEntries::section(doc, "paramEntries")?;
        for (idx, item_id) in ids.iter().enumerate() {
            if let Some(obj) = entries.get_mut(item_id).and_then(Value::as_object_mut) {
                obj.insert("group".into(), json!(group));
                obj.insert("place".into(), json!(i64::try_from(idx + 1).unwrap_or(i64::MAX)));
            }
        }
        Ok(())
    }

    /// Remove an alias (`POST /api/aliases/remove` `{id}`), refusing with 409 naming any assemblies or launch sets that hold its value.
    pub fn remove(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let id = body
            .get("id")
            .and_then(Value::as_str)
            .map(Coerce::strip)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::new("id is required"))?;
        ParamEntries::id(id)?;
        let exists = doc.get("paramEntries").and_then(Value::as_object).is_some_and(|e| e.contains_key(id));
        if !exists {
            return Err(AppError::with_status(format!("no alias {id}"), 404));
        }
        let (records, _) = Self::rows(doc, registry)?;
        let rec = records.iter().find(|r| r.id == id);
        if let Some(r) = rec
            && let Some(held) = r.role
        {
            return Err(AppError::with_status(
                format!("alias {:?} ({id}) holds role {}; transfer or clear the role before removing", r.name, held.id()),
                409,
            ));
        }
        let (assemblies, sets) = Self::holders(doc, registry, id, rec);
        if !assemblies.is_empty() || !sets.is_empty() {
            let mut parts = Vec::new();
            if !assemblies.is_empty() {
                parts.push(format!("assemblies: {}", assemblies.join(", ")));
            }
            if !sets.is_empty() {
                parts.push(format!("launch sets: {}", sets.join(", ")));
            }
            return Err(AppError::with_status(format!("alias {id} is used in {}", parts.join("; ")), 409));
        }
        if let Some(entries) = doc.get_mut("paramEntries").and_then(Value::as_object_mut) {
            entries.shift_remove(id);
        }
        ParamFavorites::remove(doc, id);
        Ok(json!({"ok": true, "id": id}))
    }
}
