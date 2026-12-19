//! Row-by-row conversion of legacy `paramEntries` records and construction of `all-experts-in-ram` during `AliasesMove` (#648 step 4).

use super::migrate::AliasesMove;
use super::ready::{AliasesLang, ReadyAliasRow, ReadyAliasesTable};
use super::{AliasCommand, AliasCommandRule, AliasIdMint, AliasRecord, AliasTemplate, Aliases, ValueNotes};
use crate::domain::engine_ids::EngineIdRow;
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AliasRole, AppError, Coerce};
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl AliasesMove {
    #[allow(clippy::too_many_arguments, reason = "internal batch row converter taking preloaded migration tables")]
    pub(super) fn stage_rows(
        doc: &Document,
        old_entries: &serde_json::Map<String, Value>,
        table: &ReadyAliasesTable,
        lang: AliasesLang,
        group_ids: &[String],
        fallback_group: &str,
        engine_ids: &[EngineIdRow],
        registry: &RunnerRegistry,
        mint: &AliasIdMint,
    ) -> Result<(Vec<AliasRecord>, Option<String>), AppError> {
        let mut staged: Vec<AliasRecord> = Vec::with_capacity(old_entries.len() + 1);
        let mut all_experts_inserted = old_entries.values().any(|v| {
            AliasRecord::is_new_shape(v)
                && v.get("role").and_then(Value::as_str).and_then(AliasRole::from_id) == Some(AliasRole::AllExpertsInRam)
        });
        let mut minted_all_id: Option<String> = None;
        for (idx, (id, raw)) in old_entries.iter().enumerate() {
            if AliasRecord::is_new_shape(raw) {
                if let Ok((existing_rows, _)) = Aliases::rows(doc, registry)
                    && let Some(found) = existing_rows.into_iter().find(|r| &r.id == id)
                {
                    staged.push(found);
                }
                continue;
            }
            let default_place = i64::try_from(idx + 1).unwrap_or(i64::MAX);
            let rec = Self::convert_row(id, raw, default_place, table, lang, group_ids, fallback_group, engine_ids, registry)?;
            let expert_group = (id == "expert-layers-in-ram").then(|| rec.group.clone());
            staged.push(rec);
            if let Some(grp) = expert_group
                && !all_experts_inserted
            {
                let (all_rec, new_id) =
                    Self::build_all_experts(doc, table, lang, &grp, default_place, engine_ids, registry, mint)?;
                staged.push(all_rec);
                minted_all_id = Some(new_id);
                all_experts_inserted = true;
            }
        }
        if !all_experts_inserted {
            let grp = if group_ids.iter().any(|g| g == "tabPlacement") { "tabPlacement" } else { fallback_group };
            let (all_rec, new_id) = Self::build_all_experts(doc, table, lang, grp, i64::MAX, engine_ids, registry, mint)?;
            staged.push(all_rec);
            minted_all_id = Some(new_id);
        }
        Ok((staged, minted_all_id))
    }

    #[allow(clippy::too_many_arguments, reason = "single internal row converter taking preloaded migration tables")]
    pub(super) fn convert_row(
        id: &str,
        raw: &Value,
        default_place: i64,
        table: &ReadyAliasesTable,
        lang: AliasesLang,
        group_ids: &[String],
        fallback_group: &str,
        engine_ids: &[EngineIdRow],
        registry: &RunnerRegistry,
    ) -> Result<AliasRecord, AppError> {
        let ready = table.by_key(id);
        let name = raw
            .get("label")
            .and_then(Value::as_str)
            .map(Coerce::strip)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| ready.map(|r| r.name(lang).to_string()))
            .unwrap_or_else(|| id.to_string());
        let comment = Self::build_comment(raw, ready, lang, &name);
        let group = raw
            .get("group")
            .and_then(Value::as_str)
            .filter(|g| group_ids.iter().any(|k| k == *g))
            .map(str::to_string)
            .or_else(|| ready.map(|r| r.group.clone()).filter(|g| group_ids.iter().any(|k| k == g)))
            .unwrap_or_else(|| fallback_group.to_string());
        let place = raw.get("place").and_then(Value::as_i64).unwrap_or(default_place);
        let role = ready.and_then(|r| r.role);
        let template = Self::convert_template(raw.get("kind"), ready, role);
        let mut commands = match ready {
            Some(r) => ReadyAliasesTable::commands_for_engine_ids(r, &template, engine_ids, registry)?,
            None => BTreeMap::new(),
        };
        Self::overlay_operator_carriers(raw.get("carriers"), ready, &template, engine_ids, registry, &mut commands);
        Ok(AliasRecord {
            id: id.to_string(),
            name,
            comment,
            group,
            place,
            role,
            template,
            commands,
            part: ready.and_then(|row| row.part.clone()),
            notes: ValueNotes::none(),
            was: None,
        })
    }

    fn build_comment(raw: &Value, ready: Option<&ReadyAliasRow>, lang: AliasesLang, fallback: &str) -> String {
        let base = raw
            .get("help")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| ready.map(|r| r.comment(lang).to_string()))
            .unwrap_or_else(|| fallback.to_string());
        let combined = match raw.get("comment").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            Some(note) => format!("{base}\n\n{note}"),
            None => base,
        };
        let cleaned: String =
            combined.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| *c == '\n' || !c.is_control()).collect();
        cleaned.chars().take(Aliases::COMMENT_MAX).collect()
    }

    fn convert_template(raw_kind: Option<&Value>, ready: Option<&ReadyAliasRow>, role: Option<AliasRole>) -> AliasTemplate {
        if let Some(r) = ready {
            if let AliasTemplate::Number { integer, unit, .. } = &r.template
                && let Some(k) = raw_kind
                && let (Some(min), Some(max)) = (k.get("min").and_then(Value::as_f64), k.get("max").and_then(Value::as_f64))
                && min <= max
            {
                let candidate = AliasTemplate::Number { integer: *integer, min: Some(min), max: Some(max), unit: unit.clone() };
                if role.is_none_or(|rl| Aliases::check_role_fit(rl, &candidate, &BTreeMap::new()).is_ok()) {
                    return candidate;
                }
            }
            return r.template.clone();
        }
        match raw_kind.and_then(|k| k.get("type")).and_then(Value::as_str) {
            Some("boolean") => AliasTemplate::Boolean,
            Some("integer") => AliasTemplate::Number {
                integer: true,
                min: raw_kind.and_then(|k| k.get("min")).and_then(Value::as_f64),
                max: raw_kind.and_then(|k| k.get("max")).and_then(Value::as_f64),
                unit: None,
            },
            Some("number") => AliasTemplate::Number {
                integer: false,
                min: raw_kind.and_then(|k| k.get("min")).and_then(Value::as_f64),
                max: raw_kind.and_then(|k| k.get("max")).and_then(Value::as_f64),
                unit: None,
            },
            _ => AliasTemplate::Text,
        }
    }

    fn overlay_operator_carriers(
        raw_carriers: Option<&Value>,
        ready: Option<&ReadyAliasRow>,
        template: &AliasTemplate,
        engine_ids: &[EngineIdRow],
        registry: &RunnerRegistry,
        commands: &mut BTreeMap<String, AliasCommand>,
    ) {
        let Some(carriers) = raw_carriers.and_then(Value::as_object) else {
            return;
        };
        for (target, carrier) in carriers {
            let matched: Vec<&EngineIdRow> =
                engine_ids.iter().filter(|r| &r.number == target || r.engine.as_deref() == Some(target.as_str())).collect();
            if carrier.is_null() {
                let is_registry_field = registry.knows(target)
                    && ready.is_some_and(|r| super::LegacyFields::pairs(registry.get(target).row()).any(|c| c.id == r.key));
                if !is_registry_field {
                    for row in matched {
                        commands.remove(&row.number);
                    }
                }
                continue;
            }
            let Some(args) = carrier.get("args").and_then(Value::as_array) else {
                continue;
            };
            for row in matched {
                let raw_cmd = match template {
                    AliasTemplate::Boolean => json!({"on": args, "off": []}),
                    AliasTemplate::List => {
                        let choices =
                            commands.get(&row.number).and_then(AliasCommand::choices).map(<[String]>::to_vec).unwrap_or_default(); // absent-ok: empty choices fail parse cleanly if unbound list
                        json!({"words": args, "choices": choices})
                    }
                    _ => json!({"words": args}),
                };
                if let Ok(parsed) = AliasCommandRule::parse(&raw_cmd, template, registry, &row.number, row.engine.as_deref()) {
                    commands.insert(row.number.clone(), parsed);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments, reason = "internal builder for the new all-experts-in-ram alias")]
    pub(super) fn build_all_experts(
        doc: &Document,
        table: &ReadyAliasesTable,
        lang: AliasesLang,
        group: &str,
        place: i64,
        engine_ids: &[EngineIdRow],
        registry: &RunnerRegistry,
        mint: &AliasIdMint,
    ) -> Result<(AliasRecord, String), AppError> {
        let row = table.by_key("all-experts-in-ram").ok_or_else(|| AppError::new("ready_aliases missing all-experts-in-ram"))?;
        let new_id = mint.next(doc)?;
        let commands = ReadyAliasesTable::commands_for_engine_ids(row, &row.template, engine_ids, registry)?;
        let rec = AliasRecord {
            id: new_id.clone(),
            name: row.name(lang).to_string(),
            comment: row.comment(lang).to_string(),
            group: group.to_string(),
            place,
            role: row.role,
            template: row.template.clone(),
            commands,
            part: None,
            notes: ValueNotes::none(),
            was: None,
        };
        Ok((rec, new_id))
    }
}
