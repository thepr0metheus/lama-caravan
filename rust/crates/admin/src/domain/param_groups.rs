//! Parameter groups are the operator's own: stored, named, ordered. The seed gives a new caravan the dictionary's groups;
//! after it, every group is editable and none is fixed. A group id is a data key; its label is literal text, or the i18n
//! key the seed left, so a default group keeps speaking every language until someone renames it.

use super::param_entries::ParamEntries;
use crate::store::base::Document;
use rules::AppError;
use serde_json::{Map, Value, json};

struct GroupState {
    groups: Map<String, Value>,
    order: Vec<Value>,
}

impl GroupState {
    fn value(self) -> Value {
        json!({"groups": self.groups, "order": self.order})
    }
}

/// The stored groups, with the seed as the fallback of a document that has not met them yet.
pub struct ParamGroups;

impl ParamGroups {
    const MAX_GROUPS: usize = 130;
    const MULTI_GPU: &'static str = "paramsGroupMultiGpu";
    const MODEL: &'static str = "paramsGroupModel";

    /// The dictionary's groups, in the order the seed gives them. Each id is also its label's i18n key.
    pub const SEED: [&'static str; 13] = [
        "tabBasics",
        "tabPerformance",
        "tabSpeculation",
        "tabMemory",
        "tabPlacement",
        "tabContext",
        "tabChat",
        "tabVision",
        "tabEmbeddings",
        "tabAccess",
        "tabToolsService",
        Self::MULTI_GPU,
        Self::MODEL,
    ];

    /// The seed rows: a label key, not literal text, so the default groups stay translated.
    pub fn seed_rows() -> Vec<Value> {
        Self::SEED.iter().map(|id| json!({"id": id, "labelKey": id})).collect()
    }

    fn stored(doc: &Document) -> Result<GroupState, AppError> {
        // A document that has not met the groups starts from the seed, so the first write keeps the default groups.
        let value = match doc.get("paramGroups") {
            Some(value) => value.clone(),
            None => {
                let rows = Self::seed_rows();
                let groups: Map<String, Value> = rows
                    .iter()
                    .map(|row| (ParamEntries::at(row, "id").as_str().unwrap_or("").to_string(), row.clone()))
                    .collect();
                let order: Vec<Value> = rows.iter().map(|row| row["id"].clone()).collect();
                json!({"groups": groups, "order": order})
            }
        };
        let stored = GroupState {
            groups: value
                .get("groups")
                .and_then(Value::as_object)
                .cloned()
                .ok_or_else(|| AppError::new("stored parameter groups are unreadable"))?,
            order: value
                .get("order")
                .and_then(Value::as_array)
                .cloned()
                .ok_or_else(|| AppError::new("stored parameter groups are unreadable"))?,
        };
        if value.as_object().is_none_or(|fields| fields.len() != 2) {
            return Err(AppError::new("stored parameter groups have an unknown shape"));
        }
        if stored.groups.len() > Self::MAX_GROUPS {
            return Err(AppError::new("parameter group catalog is too large"));
        }
        for (id, row) in &stored.groups {
            ParamEntries::id(id)?;
            if row.get("id").and_then(Value::as_str) != Some(id) {
                return Err(AppError::new("stored parameter group identity is unreadable"));
            }
            if row.get("labelKey").and_then(Value::as_str).is_none() {
                ParamEntries::text(row, "label", 80)?;
            }
        }
        let mut seen = std::collections::HashSet::new();
        for id in &stored.order {
            let id = id.as_str().ok_or_else(|| AppError::new("stored parameter group order is unreadable"))?;
            if !seen.insert(id) || !stored.groups.contains_key(id) {
                return Err(AppError::new("stored parameter group order is unreadable"));
            }
        }
        Ok(stored)
    }

    /// Every group in the operator's order; a document without the section reads the seed, not an empty list.
    pub fn list(doc: &Document) -> Result<Vec<Value>, AppError> {
        if !doc.contains_key("paramGroups") {
            return Ok(Self::seed_rows());
        }
        let stored = Self::stored(doc)?;
        let mut rows: Vec<Value> = stored.groups.values().cloned().collect();
        // A group the order does not name joins the end, without losing its place to a stale page.
        rows.sort_by_key(|row| stored.order.iter().position(|id| row.get("id") == Some(id)).unwrap_or(stored.order.len()));
        Ok(rows)
    }

    /// The ids a parameter may name as its group.
    pub fn ids(doc: &Document) -> Result<Vec<String>, AppError> {
        Ok(Self::list(doc)?.iter().filter_map(|row| row.get("id").and_then(Value::as_str).map(str::to_string)).collect())
    }

    /// A label the operator reads; the seed's key resolves in the browser, never here.
    pub fn label(row: &Value) -> String {
        row.get("label")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| row.get("labelKey").and_then(Value::as_str).unwrap_or("").to_string())
    }

    /// Add a translated group needed by a newly delivered alias. Keep the operator's labels and group order.
    pub fn catch_up(doc: &mut Document, id: &str) -> Result<(), AppError> {
        if !Self::SEED.contains(&id) {
            return Err(AppError::new("unknown seed group"));
        }
        let mut stored = Self::stored(doc)?;
        if !stored.groups.contains_key(id) {
            stored.groups.insert(id.into(), json!({"id": id, "labelKey": id}));
            stored.order.push(json!(id));
            doc.insert("paramGroups".into(), stored.value());
        }
        Ok(())
    }

    /// Add a group, or rename one. A new group needs a literal label; a rename keeps the group's identity and place.
    pub fn put(doc: &mut Document, row: &Value) -> Result<Value, AppError> {
        let id = row.get("id").and_then(Value::as_str).ok_or_else(|| AppError::new("group id required"))?;
        ParamEntries::id(id)?;
        let mut stored = Self::stored(doc)?;
        let existing = stored.groups.get(id).cloned();
        let label = match row.get("label").and_then(Value::as_str) {
            Some(_) => Some(ParamEntries::text(row, "label", 80)?),
            None if existing.is_some() => None,
            None => return Err(AppError::new("a new group needs a label")),
        };
        if let Some(label) = &label
            && stored.groups.iter().any(|(other, group)| other != id && Self::label(group).to_lowercase() == label.to_lowercase())
        {
            return Err(AppError::new("group label is already in the catalog"));
        }
        if existing.is_none()
            && stored.groups.len() + [Self::MULTI_GPU, Self::MODEL].iter().filter(|id| !stored.groups.contains_key(**id)).count()
                >= Self::MAX_GROUPS
        {
            return Err(AppError::new("parameter group catalog is full"));
        }
        let mut saved = existing.unwrap_or_else(|| json!({"id": id}));
        if let Some(label) = label {
            // A renamed group speaks with one voice: the literal label replaces the seed's key.
            saved.as_object_mut().ok_or_else(|| AppError::new("stored parameter group is unreadable"))?.shift_remove("labelKey");
            rules::Coerce::put(&mut saved, "label", json!(label));
        }
        stored.groups.insert(id.into(), saved);
        if !stored.order.iter().any(|word| word.as_str() == Some(id)) {
            stored.order.push(json!(id));
        }
        doc.insert("paramGroups".into(), stored.value());
        Self::answer(doc)
    }

    /// Remove a group no parameter names; the refusal says how many still do.
    pub fn remove(doc: &mut Document, id: &str) -> Result<Value, AppError> {
        ParamEntries::id(id)?;
        let used = doc
            .get("paramEntries")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(_, row)| ParamEntries::at(row, "group") == id)
            .count();
        if used > 0 {
            return Err(AppError::new(format!("group is used by {used} parameters; move them first")));
        }
        let mut stored = Self::stored(doc)?;
        stored.groups.shift_remove(id);
        stored.order.retain(|word| word.as_str() != Some(id));
        doc.insert("paramGroups".into(), stored.value());
        Self::answer(doc)
    }

    /// A complete permutation, so a stale page cannot silently erase another editor's new group.
    pub fn order(doc: &mut Document, ids: &Value) -> Result<Value, AppError> {
        let rows = Self::list(doc)?;
        let ids = ids.as_array().ok_or_else(|| AppError::new("group order must be a list"))?;
        let mut seen = std::collections::HashSet::new();
        if ids.len() != rows.len()
            || ids
                .iter()
                .any(|id| !id.as_str().is_some_and(|word| seen.insert(word)) || !rows.iter().any(|row| row.get("id") == Some(id)))
        {
            return Err(AppError::new("parameter groups changed: reload before saving their order"));
        }
        let mut stored = Self::stored(doc)?;
        stored.order = ids.clone();
        doc.insert("paramGroups".into(), stored.value());
        Self::answer(doc)
    }

    /// The endpoint answer: the groups in the operator's order.
    pub fn answer(doc: &Document) -> Result<Value, AppError> {
        Ok(json!({"ok": true, "groups": Self::list(doc)?}))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
#[path = "param_groups_tests.rs"]
mod tests;
