//! Assembly and launch-set value holder discovery for an alias (`Aliases::holders`, used by `POST /api/aliases/remove` and role transfer).

use super::{AliasCommandRule, AliasMeaning, AliasRecord, Aliases};
use crate::domain::build_fields::{BuildFields, Field};
use crate::domain::engine_ids::{EngineIdRow, EngineIds};
use crate::domain::param_entries::ParamEntries;
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::Coerce;
use serde_json::Value;

impl Aliases {
    pub(super) fn slot_display_name(cell_id: &str, slot: &Value) -> String {
        let cfg = slot.get("config");
        let label = [
            slot.get("label"),
            cfg.and_then(|c| Field::MODEL_NAME.in_value(c)),
            cfg.and_then(|c| Field::ALIAS.in_value(c)),
            slot.get("model"),
        ]
        .into_iter()
        .flatten()
        .map(|v| Coerce::stripped(Some(v)))
        .find(|s| !s.is_empty());
        match label {
            Some(l) => format!("{cell_id} ({l})"),
            None => cell_id.to_string(),
        }
    }

    /// Assemblies and launch sets that currently hold a value for `alias_id` (used to refuse `POST /api/aliases/remove`).
    pub fn holders(
        doc: &Document,
        registry: &RunnerRegistry,
        alias_id: &str,
        record: Option<&AliasRecord>,
    ) -> (Vec<String>, Vec<String>) {
        let mut assemblies = Vec::new();
        let meaning = AliasMeaning::in_doc(doc, alias_id);
        let engine_ids = EngineIds::rows(doc, registry).unwrap_or_default(); // absent-ok: fallback inspects raw slot fields when absent
        let slots = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(Value::as_object);
        for (cell_id, slot) in slots.into_iter().flatten() {
            if Self::slot_uses_alias(slot, (alias_id, meaning), record, &engine_ids, registry) {
                assemblies.push(Self::slot_display_name(cell_id, slot));
            }
        }
        let mut sets = Vec::new();
        for (set_id, set) in doc.get("launchSets").and_then(Value::as_object).into_iter().flatten() {
            if ParamEntries::at(set, "values").get(alias_id).is_some() {
                let name = set.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(set_id.as_str());
                sets.push(name.to_string());
            }
        }
        (assemblies, sets)
    }

    fn slot_uses_alias(
        slot: &Value,
        (alias_id, meaning): (&str, &str),
        record: Option<&AliasRecord>,
        engine_ids: &[EngineIdRow],
        registry: &RunnerRegistry,
    ) -> bool {
        if slot.get("values").and_then(Value::as_object).is_some_and(|vals| vals.get(alias_id).is_some_and(|v| !v.is_null())) {
            return true;
        }
        let Some(cfg) = slot.get("config").filter(|config| config.is_object()).map(BuildFields::of_value) else {
            return false;
        };
        let engine = RunnerRegistry::runner_id(&cfg);
        if let Some(carrier) = super::LegacyFields::pairs(registry.get(&engine).row()).find(|c| c.id == meaning)
            && carrier.fields.iter().all(|f| !Coerce::stripped(cfg.get_named(f)).is_empty())
        {
            return true;
        }
        let extra = Coerce::stripped(cfg.get(Field::EXTRA_ARGS));
        if extra.is_empty() {
            return false;
        }
        let Ok(tokens) = crate::config::shell::ShellSplit::split(&extra) else {
            return false;
        };
        let Some(rec) = record else {
            return false;
        };
        let slot_eid = slot
            .get("engineId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| engine_ids.iter().find(|r| r.engine.as_deref() == Some(engine.as_str())).map(|r| r.number.clone()));
        let Some(cmd) = slot_eid.and_then(|eid| rec.commands.get(&eid)) else {
            return false;
        };
        cmd.flags().iter().any(|flag| tokens.iter().any(|tok| AliasCommandRule::flag_of(tok) == Some(flag.as_str())))
    }
}
