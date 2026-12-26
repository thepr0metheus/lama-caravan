//! Alias system roles (`contract/alias_roles.json`, issue #648 step 3): one-role-one-alias invariant, template/bounds fit, removal guard,
//! assembly/set holder discovery, and atomic role transfer (`POST /api/aliases/role/preview`, `POST /api/aliases/role`).

use super::{AliasCommand, AliasRecord, AliasTemplate, Aliases};
use crate::domain::param_entries::ParamEntries;
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AliasRole, AliasRoleTable, AliasRoleTemplate, AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Value counts and conflicts between a role's current holder and a candidate new holder.
struct TransferScan {
    valued_assemblies: Vec<String>,
    valued_sets: Vec<String>,
    conflict_assemblies: Vec<String>,
    conflict_sets: Vec<String>,
    incompatible: Vec<String>,
}

impl Aliases {
    /// Parse an optional `"role"` field (`null` or omitted -> `None`, string -> `Some(AliasRole)`).
    pub fn parse_role_field(raw: Option<&Value>) -> Result<Option<AliasRole>, AppError> {
        let Some(val) = raw.filter(|v| !v.is_null()) else {
            return Ok(None);
        };
        let text = val
            .as_str()
            .map(Coerce::strip)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::new("role must be a role id or null"))?;
        AliasRole::from_id(text).map(Some).ok_or_else(|| AppError::new(format!("unknown alias role: {text}")))
    }

    /// JSON list of all registered roles with their current holder alias ID (or `null`) and the template each requires (`contract/alias_roles.json`) for `GET /api/aliases`.
    pub fn roles_json(aliases: &[AliasRecord]) -> Vec<Value> {
        let table = AliasRoleTable::get();
        AliasRole::ALL
            .into_iter()
            .map(|role| {
                let holder = aliases.iter().find(|r| r.role == Some(role)).map(|r| r.id.as_str());
                json!({"id": role.id(), "holder": holder, "template": table.spec(role).template.json()})
            })
            .collect()
    }

    /// Check that `template` and `commands` fit `role`'s template kind, numeric outer bounds, and required list choices.
    pub fn check_role_fit(
        role: AliasRole,
        template: &AliasTemplate,
        commands: &BTreeMap<String, AliasCommand>,
    ) -> Result<(), AppError> {
        for (id, command) in commands {
            command.check_places(Some(role), id)?;
        }
        Self::stored_role_fit(role, template, commands)
    }

    // Preserve a readable dictionary even if an old alternative needs repair.
    pub(super) fn stored_role_fit(
        role: AliasRole,
        template: &AliasTemplate,
        commands: &BTreeMap<String, AliasCommand>,
    ) -> Result<(), AppError> {
        let table = AliasRoleTable::get();
        let spec = table.spec(role);
        let id = role.id();
        match (&spec.template, template) {
            (AliasRoleTemplate::Boolean, AliasTemplate::Boolean) | (AliasRoleTemplate::Text, AliasTemplate::Text) => Ok(()),
            (AliasRoleTemplate::Boolean, _) => Err(AppError::with_status(format!("role {id} requires boolean template"), 409)),
            (AliasRoleTemplate::Text, _) => Err(AppError::with_status(format!("role {id} requires text template"), 409)),
            (AliasRoleTemplate::List { required_choices }, AliasTemplate::List) => {
                for (eid, cmd) in commands {
                    let choices = cmd.choices().unwrap_or(&[]); // absent-ok: List commands always carry choices
                    for req in required_choices {
                        if !choices.iter().any(|c| c == req) {
                            return Err(AppError::with_status(
                                format!("role {id} requires choice {req:?} in {eid} list choices"),
                                409,
                            ));
                        }
                    }
                }
                Ok(())
            }
            (AliasRoleTemplate::List { .. }, _) => Err(AppError::with_status(format!("role {id} requires list template"), 409)),
            (
                AliasRoleTemplate::Number { integer: r_int, min: r_min, max: r_max },
                AliasTemplate::Number { integer: t_int, min: Some(t_min), max: Some(t_max), .. },
            ) if r_int == t_int && *t_min >= *r_min && *t_max <= *r_max => Ok(()),
            (AliasRoleTemplate::Number { integer, min, max }, _) => {
                let kind = if *integer { "integer number" } else { "number" };
                Err(AppError::with_status(format!("role {id} requires {kind} template within {min}..{max}"), 409))
            }
        }
    }

    /// Resolve and validate the `role` field during `put` or `preview`: free roles can be claimed, occupied roles 409 naming the holder,
    /// and an existing holder's role can only be changed or cleared through `/api/aliases/role`.
    pub(super) fn resolve_put_role(
        existing: &[AliasRecord],
        own_id: Option<&str>,
        prev_role: Option<AliasRole>,
        fields: &Map<String, Value>,
        template: &AliasTemplate,
        commands: &BTreeMap<String, AliasCommand>,
    ) -> Result<Option<AliasRole>, AppError> {
        let role = if !fields.contains_key("role") {
            prev_role
        } else {
            let asked = Self::parse_role_field(fields.get("role"))?;
            if let Some(held) = prev_role
                && asked != Some(held)
            {
                return Err(AppError::with_status(
                    format!("alias holds role {}; transfer or clear it via /api/aliases/role", held.id()),
                    409,
                ));
            }
            asked
        };
        if let Some(r) = role {
            if let Some(holder) = existing.iter().find(|rec| own_id != Some(rec.id.as_str()) && rec.role == Some(r)) {
                return Err(AppError::with_status(
                    format!("role {} is already held by alias {:?} ({})", r.id(), holder.name, holder.id),
                    409,
                ));
            }
            Self::check_role_fit(r, template, commands)?;
        }
        Ok(role)
    }

    /// Preview a role transition (`POST /api/aliases/role/preview` `{role, to}`), writing nothing.
    pub fn role_preview(doc: &Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let (role, to_id) = Self::parse_role_target(body)?;
        let (records, _) = Self::rows(doc, registry)?;
        let from = records.iter().find(|r| r.role == Some(role));
        let target = match to_id {
            None => None,
            Some(ref id) => {
                Some(records.iter().find(|r| &r.id == id).ok_or_else(|| AppError::with_status(format!("no alias {id}"), 404))?)
            }
        };
        let fit_err = target.and_then(|to_rec| Self::target_role_error(role, to_rec));
        let scan = Self::scan_role_values(doc, registry, from.map(|r| r.id.as_str()), target);
        let err = fit_err.clone().or_else(|| Self::scan_conflict_message(&scan));
        let template_ok = fit_err.is_none();
        Ok(json!({
            "ok": err.is_none(),
            "role": role.id(),
            "from": from.map(|r| json!({"id": r.id, "name": r.name})),
            "to": target.map(|r| json!({"id": r.id, "name": r.name})),
            "valuedAssemblies": scan.valued_assemblies,
            "valuedLaunchSets": scan.valued_sets,
            "conflictAssemblies": scan.conflict_assemblies,
            "conflictLaunchSets": scan.conflict_sets,
            "templateOk": template_ok,
            "error": err,
        }))
    }

    /// Execute a role transition (`POST /api/aliases/role` `{role, to, moveValues}`), moving values and role in one atomic write.
    pub fn transfer_role(doc: &mut Document, registry: &RunnerRegistry, body: &Value) -> Result<Value, AppError> {
        let (role, to_id) = Self::parse_role_target(body)?;
        let move_values = match body.get("moveValues").filter(|v| !v.is_null()) {
            None => false,
            Some(v) => v.as_bool().ok_or_else(|| AppError::new("moveValues must be a boolean"))?,
        };
        if to_id.is_none() && move_values {
            return Err(AppError::new("cannot move values when clearing a role (to is null)"));
        }
        let (records, _) = Self::rows(doc, registry)?;
        let from = records.iter().find(|r| r.role == Some(role)).cloned();
        let target = match to_id {
            None => None,
            Some(ref id) => Some(
                records
                    .iter()
                    .find(|r| &r.id == id)
                    .cloned()
                    .ok_or_else(|| AppError::with_status(format!("no alias {id}"), 404))?,
            ),
        };
        if let Some(ref to_rec) = target
            && let Some(why) = Self::target_role_error(role, to_rec)
        {
            return Err(AppError::with_status(why, 409));
        }
        let mut moved_assemblies = 0_usize;
        let mut moved_sets = 0_usize;
        if move_values
            && let (Some(from_rec), Some(to_rec)) = (&from, &target)
            && from_rec.id != to_rec.id
        {
            let scan = Self::scan_role_values(doc, registry, Some(from_rec.id.as_str()), Some(to_rec));
            if let Some(why) = Self::scan_conflict_message(&scan) {
                return Err(AppError::with_status(why, 409));
            }
            (moved_assemblies, moved_sets) = Self::move_holder_values(doc, &from_rec.id, &to_rec.id);
        }
        let entries = ParamEntries::section(doc, "paramEntries")?;
        if let Some(ref from_rec) = from
            && target.as_ref().map(|t| &t.id) != Some(&from_rec.id)
            && let Some(obj) = entries.get_mut(&from_rec.id).and_then(Value::as_object_mut)
        {
            obj.insert("role".into(), Value::Null);
        }
        if let Some(ref to_rec) = target
            && let Some(obj) = entries.get_mut(&to_rec.id).and_then(Value::as_object_mut)
        {
            obj.insert("role".into(), json!(role.id()));
        }
        Ok(json!({
            "ok": true,
            "role": role.id(),
            "from": from.map(|r| r.id),
            "to": target.map(|r| r.id),
            "movedAssemblies": moved_assemblies,
            "movedLaunchSets": moved_sets,
        }))
    }

    pub(super) fn parse_role_target(body: &Value) -> Result<(AliasRole, Option<String>), AppError> {
        let role_raw = body
            .get("role")
            .and_then(Value::as_str)
            .map(Coerce::strip)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::new("role is required"))?;
        let role = AliasRole::from_id(role_raw).ok_or_else(|| AppError::new(format!("unknown alias role: {role_raw}")))?;
        let to = match body.get("to").filter(|v| !v.is_null()) {
            None => None,
            Some(v) => Some(
                v.as_str()
                    .map(Coerce::strip)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| AppError::new("to must be an alias id or null"))?
                    .to_string(),
            ),
        };
        Ok((role, to))
    }

    fn target_role_error(role: AliasRole, target: &AliasRecord) -> Option<String> {
        if let Some(other) = target.role
            && other != role
        {
            return Some(format!("alias {:?} ({}) already holds role {}", target.name, target.id, other.id()));
        }
        Self::check_role_fit(role, &target.template, &target.commands).err().map(|e| e.message)
    }

    fn scan_role_values(
        doc: &Document,
        registry: &RunnerRegistry,
        from_id: Option<&str>,
        target: Option<&AliasRecord>,
    ) -> TransferScan {
        let mut scan = TransferScan {
            valued_assemblies: Vec::new(),
            valued_sets: Vec::new(),
            conflict_assemblies: Vec::new(),
            conflict_sets: Vec::new(),
            incompatible: Vec::new(),
        };
        let Some(old_id) = from_id else {
            return scan;
        };
        let to_choices = target.and_then(Self::union_list_choices);
        let slots = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(Value::as_object);
        for (cell_id, slot) in slots.into_iter().flatten() {
            let Some(vals) = slot.get("values").and_then(Value::as_object) else { continue };
            let Some(old_val) = vals.get(old_id).filter(|v| !v.is_null()) else { continue };
            let named = Self::slot_display_name(registry, cell_id, slot);
            scan.valued_assemblies.push(named.clone());
            if let Some(to_rec) = target
                && to_rec.id != old_id
            {
                if vals.get(&to_rec.id).is_some_and(|v| !v.is_null()) {
                    scan.conflict_assemblies.push(named);
                } else if let Err(why) = to_rec.template.check_value(old_val, to_choices.as_deref()) {
                    scan.incompatible.push(format!("assembly {named}: {why}"));
                }
            }
        }
        for (set_id, set) in doc.get("launchSets").and_then(Value::as_object).into_iter().flatten() {
            let Some(vals) = set.get("values").and_then(Value::as_object) else { continue };
            let Some(old_val) = vals.get(old_id).filter(|v| !v.is_null()) else { continue };
            let name = set.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(set_id.as_str()).to_string();
            scan.valued_sets.push(name.clone());
            if let Some(to_rec) = target
                && to_rec.id != old_id
            {
                if vals.get(&to_rec.id).is_some_and(|v| !v.is_null()) {
                    scan.conflict_sets.push(name);
                } else if let Err(why) = to_rec.template.check_value(old_val, to_choices.as_deref()) {
                    scan.incompatible.push(format!("launch set {name:?}: {why}"));
                }
            }
        }
        scan
    }

    fn union_list_choices(rec: &AliasRecord) -> Option<Vec<String>> {
        matches!(rec.template, AliasTemplate::List).then(|| {
            let mut all = Vec::new();
            for cmd in rec.commands.values() {
                for c in cmd.choices().into_iter().flatten() {
                    if !all.contains(c) {
                        all.push(c.clone());
                    }
                }
            }
            all
        })
    }

    fn scan_conflict_message(scan: &TransferScan) -> Option<String> {
        let mut parts = Vec::new();
        if !scan.conflict_assemblies.is_empty() {
            parts.push(format!("assemblies with values on both aliases: {}", scan.conflict_assemblies.join(", ")));
        }
        if !scan.conflict_sets.is_empty() {
            parts.push(format!("launch sets with values on both aliases: {}", scan.conflict_sets.join(", ")));
        }
        if !scan.incompatible.is_empty() {
            parts.push(format!("values outside target alias template: {}", scan.incompatible.join("; ")));
        }
        (!parts.is_empty()).then(|| parts.join("; "))
    }

    fn move_holder_values(doc: &mut Document, from_id: &str, to_id: &str) -> (usize, usize) {
        let mut moved_a = 0_usize;
        let slots = doc.get_mut("topology").and_then(|t| t.get_mut("serverSlots")).and_then(Value::as_object_mut);
        for (_, slot) in slots.into_iter().flatten() {
            if let Some(vals) = slot.get_mut("values").and_then(Value::as_object_mut)
                && let Some(val) = vals.shift_remove(from_id)
                && !val.is_null()
            {
                vals.insert(to_id.to_string(), val);
                moved_a += 1;
            }
        }
        let mut moved_s = 0_usize;
        for (_, set) in doc.get_mut("launchSets").and_then(Value::as_object_mut).into_iter().flatten() {
            if let Some(vals) = set.get_mut("values").and_then(Value::as_object_mut)
                && let Some(val) = vals.shift_remove(from_id)
                && !val.is_null()
            {
                vals.insert(to_id.to_string(), val);
                moved_s += 1;
            }
        }
        (moved_a, moved_s)
    }
}
