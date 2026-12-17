//! Field pairs frozen on 2026-12-14 at 0558c37715e140ed448a8053ce0fbd5a34da8a82.
//! Only for translating pre-alias data. Retire with the comparison of old builds.

use super::ready::ReadyAliasesTable;
use crate::domain::param_entries::ParamEntries;
use crate::domain::runner::{RunnerRegistry, RunnerRow};
use serde_json::{Map, Value, json};

/// One pre-alias binding. No command is built from this table.
pub(super) struct Pair {
    pub(super) id: &'static str,
    pub(super) fields: Vec<&'static str>,
}

/// Compatibility operations for old presets and favorites.
pub(crate) struct LegacyFields;

impl LegacyFields {
    /// Frozen engine, alias and field columns from admin/tests/tables/engine_rows.json at 0558c3771.
    /// check_launch_migration pins their exact order and content. Retire the file with this module.
    pub(super) fn pairs(row: &RunnerRow) -> impl Iterator<Item = Pair> {
        let engine = row.id;
        include_str!("../../../../../../../contract/migration/legacy_0558c3771.tsv").lines().filter_map(move |line| {
            let mut columns = line.split('\t');
            if columns.next()? != engine {
                return None;
            }
            Some(Pair { id: columns.next()?, fields: columns.collect() })
        })
    }

    /// Types used only to compare historical package lines.
    pub(crate) fn comparison_kinds(row: &RunnerRow) -> Result<Vec<(&'static str, &'static str, Value)>, String> {
        let table = ReadyAliasesTable::get().map_err(|e| e.message)?;
        let mut result = Vec::new();
        for pair in Self::pairs(row) {
            if let Some(alias) = table.by_key(pair.id) {
                for field in pair.fields {
                    result.push((field, pair.id, alias.template.agent_kind()));
                }
            }
        }
        Ok(result)
    }

    /// Aliases represented by a legacy star, preserving registry order.
    pub(crate) fn favorites<'a>(registry: &'a RunnerRegistry, field: &'a str) -> impl Iterator<Item = &'static str> + 'a {
        registry.all().flat_map(move |runner| {
            Self::pairs(runner.row()).filter(move |pair| pair.fields.contains(&field)).map(|pair| pair.id)
        })
    }

    /// Old clients use the first spelling when they have not saved one.
    pub(crate) fn favorite_field(registry: &RunnerRegistry, id: &str) -> Option<&'static str> {
        registry.all().flat_map(|runner| Self::pairs(runner.row())).find(|pair| pair.id == id)?.fields.first().copied()
    }

    /// Only a completely covered preset can become a set. Keep the original in runnerPresetsRetired either way.
    pub(crate) fn preset(row: &RunnerRow, fields: &Value, table: &ReadyAliasesTable) -> Option<Map<String, Value>> {
        let mut values = Map::new();
        let mut covered = 0;
        for pair in Self::pairs(row) {
            let Some(alias) = table.by_key(pair.id) else { continue };
            let mut kind = alias.template.agent_kind();
            if pair.fields.contains(&"CPU_MOE") {
                kind.as_object_mut()?.insert("alternative".into(), json!({"field":"CPU_MOE","value":"all"}));
            }
            if let Some(value) = Self::value_in_fields(&kind, &pair.fields, fields) {
                covered += pair.fields.iter().filter(|f| fields.get(**f).is_some()).count();
                values.insert(pair.id.to_string(), value);
            }
        }
        (!values.is_empty() && covered == fields.as_object()?.len()).then_some(values)
    }
    fn alternative<'a>(kind: &'a Value, fields: &[&str]) -> Option<&'a Value> {
        let alternative = kind.get("alternative")?;
        fields.contains(&alternative.get("field")?.as_str()?).then_some(alternative)
    }

    fn value_in_fields(kind: &Value, fields: &[&str], config: &Value) -> Option<Value> {
        let choice = Self::alternative(kind, fields);
        let selected = choice.and_then(|choice| choice["field"].as_str());
        let regular: Vec<&str> = fields.iter().copied().filter(|field| Some(*field) != selected).collect();
        let said = regular.first().and_then(|field| config.get(*field));
        if let Some(choice) = choice
            && rules::Flag::yes(selected.and_then(|field| config.get(field)))
        {
            // Zero moves nothing. A positive count together with the switch has no single meaning.
            return regular
                .iter()
                .all(|field| config.get(*field).is_none_or(|value| matches!(ParamEntries::word(value).as_str(), "" | "0")))
                .then(|| choice["value"].clone());
        }
        let raw = said?;
        if regular.iter().any(|field| config.get(*field).is_none_or(|value| ParamEntries::word(value) != ParamEntries::word(raw)))
        {
            return None;
        }
        let value = if let Some(raw) = raw.as_str() {
            match kind["type"].as_str() {
                Some("boolean") => match raw {
                    "1" => json!(true),
                    "0" => json!(false),
                    _ => Value::Null,
                },
                Some("number" | "integer") => serde_json::from_str(raw).unwrap_or(Value::Null),
                _ => json!(raw),
            }
        } else {
            raw.clone()
        };
        // The alternative can only be read from its switch, never from a numeric field.
        (ParamEntries::valid(kind, &value) && kind.pointer("/alternative/value") != Some(&value)).then_some(value)
    }
}
