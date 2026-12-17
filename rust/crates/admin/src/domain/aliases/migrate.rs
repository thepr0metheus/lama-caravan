//! One-time migration of legacy `paramEntries`, `paramGroups`, and `paramBindings` to the new alias format (`AliasesMove`, issue #648
//! step 4, plan #627 step B4), keeping a side-by-side backup `admin.json.bak-before-aliases-<stamp>` and materializing single-language
//! names and comments in `CARAVAN_ALIASES_LANG` (`ru` by default, or `en`).

use super::ready::{AliasesLang, ReadyAliasesTable};
use super::{AliasIdMint, AliasRecord, Aliases};
use crate::domain::engine_ids::EngineIds;
use crate::domain::param_groups::ParamGroups;
use crate::domain::runner::RunnerRegistry;
use crate::store::base::{Document, Store};
use plumbing::Log;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;

/// Startup one-off migration from seeded/legacy `paramEntries` to new-shape `AliasRecord`s.
pub struct AliasesMove;

impl AliasesMove {
    /// Migration mark written once legacy `paramEntries` have moved.
    pub const MARK: &'static str = "aliases-v2-2026-12";
    const LEGACY_SEED_MARK: &'static str = "params-all-custom-2026-11";
    const BACKUP_SUFFIX: &'static str = "bak-before-aliases";

    /// Whether `doc` holds legacy-shape `paramEntries` or `paramBindings` that need migrating. An empty new caravan returns `false`.
    pub fn pending(doc: &Document) -> bool {
        if doc.contains_key("paramBindings") {
            return true;
        }
        let Some(entries) = doc.get("paramEntries").and_then(Value::as_object) else {
            return false;
        };
        entries.values().any(|row| !AliasRecord::is_new_shape(row))
    }

    /// Keep `<name>.bak-before-aliases-<stamp>` beside `path` before rewriting an existing `admin.json`.
    pub fn keep_copy(path: &Path, stamp: &str) -> bool {
        Self::keep_copy_as(path, Self::BACKUP_SUFFIX, stamp)
    }

    /// Keep `<name>.<suffix>-<stamp>` beside `path`: the copy every move of `admin.json` that has a way back keeps before it writes. A copy
    /// of this stamp holds the file before a move already.
    pub fn keep_copy_as(path: &Path, suffix: &str, stamp: &str) -> bool {
        if !path.is_file() {
            return true;
        }
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let copy = path.with_file_name(format!("{name}.{suffix}-{stamp}"));
        if copy.is_file() {
            return true;
        }
        match std::fs::copy(path, &copy) {
            Ok(_) => true,
            Err(error) => {
                Log::line(&format!("store: aliases migration postponed: backup copy was not kept ({error})"));
                false
            }
        }
    }

    /// Run the migration on `store` when legacy `paramEntries` are present, keeping a backup copy first if `existed_on_disk`.
    pub fn apply_on_store(
        store: &Store,
        registry: &RunnerRegistry,
        stamp: &str,
        existed_on_disk: bool,
        lang: AliasesLang,
        mint: &AliasIdMint,
    ) -> bool {
        let (pending, has_legacy_marks) = store.read(|doc| {
            let legacy = doc.contains_key("paramsRetired")
                || doc
                    .get("migrations")
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.iter().any(|m| m.as_str() == Some(Self::LEGACY_SEED_MARK)));
            (Self::pending(doc), legacy)
        });
        if !pending {
            return has_legacy_marks && store.change(Self::retire_legacy_bookkeeping);
        }
        if existed_on_disk && !Self::keep_copy(store.path(), stamp) {
            return false;
        }
        match store.change(|doc| Self::migrate(doc, registry, lang, mint)) {
            Ok(changed) => {
                if changed {
                    Log::line("store: migrated parameter dictionary to single-language aliases and commands by engineId");
                }
                changed
            }
            Err(error) => {
                Log::line(&format!("store: aliases migration skipped: {}", error.message));
                false
            }
        }
    }

    fn retire_legacy_bookkeeping(doc: &mut Document) -> bool {
        let mut touched = doc.shift_remove("paramsRetired").is_some();
        if let Some(arr) = doc.get_mut("migrations").and_then(Value::as_array_mut) {
            let before = arr.len();
            arr.retain(|m| m.as_str() != Some(Self::LEGACY_SEED_MARK));
            touched |= arr.len() != before;
        }
        touched
    }

    /// Migrate `doc` in place using `lang` (`CARAVAN_ALIASES_LANG`) for untranslated ready names/comments and `mint` for new IDs.
    pub fn migrate(
        doc: &mut Document,
        registry: &RunnerRegistry,
        lang: AliasesLang,
        mint: &AliasIdMint,
    ) -> Result<bool, AppError> {
        if !Self::pending(doc) {
            return Ok(Self::retire_legacy_bookkeeping(doc));
        }
        let table = ReadyAliasesTable::get()?;
        let engine_ids = EngineIds::rows(doc, registry)?;
        let mut next = doc.clone();
        Self::fold_legacy_bindings(&mut next);
        Self::migrate_groups(&mut next, &table, lang);
        let group_ids = ParamGroups::ids(&next)?;
        let fallback_group = group_ids.first().cloned().unwrap_or_else(|| "tabContext".to_string());

        let old_entries = next.get("paramEntries").and_then(Value::as_object).cloned().unwrap_or_default(); // absent-ok: checked in pending()
        let (mut staged, minted_all_id) =
            Self::stage_rows(&next, &old_entries, &table, lang, &group_ids, &fallback_group, &engine_ids, registry, mint)?;

        Self::deduplicate_names(&mut staged, &table);
        Self::compact_group_places(&mut staged, &group_ids);

        let mut new_entries = Map::new();
        for rec in &staged {
            new_entries.insert(rec.id.clone(), rec.json());
        }
        next.insert("paramEntries".into(), Value::Object(new_entries));
        if let Some(ref all_id) = minted_all_id {
            Self::migrate_expert_all_values(&mut next, all_id);
        }
        Self::retire_legacy_bookkeeping(&mut next);
        Self::record_mark(&mut next);
        *doc = next;
        Ok(true)
    }

    fn fold_legacy_bindings(doc: &mut Document) {
        let Some(bindings) = doc.shift_remove("paramBindings").and_then(|v| v.as_object().cloned()) else {
            return;
        };
        for row in bindings.values() {
            let (Some(meaning), Some(runner), Some(args)) = (
                row.get("meaning").and_then(Value::as_str),
                row.get("runner").and_then(Value::as_str),
                row.get("args").filter(|v| v.is_array()),
            ) else {
                continue;
            };
            if let Some(carriers) = doc
                .get_mut("paramEntries")
                .and_then(Value::as_object_mut)
                .and_then(|e| e.get_mut(meaning))
                .and_then(|r| r.get_mut("carriers"))
                .and_then(Value::as_object_mut)
                && !carriers.contains_key(runner)
            {
                carriers.insert(runner.to_string(), json!({"args": args}));
            }
        }
    }

    fn migrate_groups(doc: &mut Document, table: &ReadyAliasesTable, lang: AliasesLang) {
        if !doc.contains_key("paramGroups") {
            let rows = ParamGroups::seed_rows();
            let groups: Map<String, Value> =
                rows.iter().filter_map(|r| Some((r.get("id")?.as_str()?.to_string(), r.clone()))).collect();
            let order: Vec<Value> = rows.iter().map(|r| r["id"].clone()).collect();
            doc.insert("paramGroups".into(), json!({"groups": groups, "order": order}));
        }
        if let Some(pg) = doc.get_mut("paramGroups").and_then(Value::as_object_mut) {
            if let Some(groups) = pg.get_mut("groups").and_then(Value::as_object_mut) {
                if !groups.contains_key("tabPlacement") {
                    let lbl = table.group_label("tabPlacement", lang).unwrap_or("Placement");
                    groups.insert("tabPlacement".into(), json!({"id": "tabPlacement", "label": lbl}));
                }
                for (gid, row) in groups.iter_mut() {
                    let Some(obj) = row.as_object_mut() else { continue };
                    let has_literal = obj.get("label").and_then(Value::as_str).is_some_and(|s| !Coerce::strip(s).is_empty());
                    if !has_literal {
                        let key = obj.get("labelKey").and_then(Value::as_str).unwrap_or(gid.as_str());
                        let translated = table.group_label(key, lang).unwrap_or(key).to_string();
                        obj.insert("label".into(), json!(translated));
                    }
                    obj.shift_remove("labelKey");
                }
            }
            if let Some(ord) = pg.get_mut("order").and_then(Value::as_array_mut)
                && !ord.iter().any(|v| v.as_str() == Some("tabPlacement"))
            {
                ord.push(json!("tabPlacement"));
            }
        }
    }

    fn deduplicate_names(staged: &mut [AliasRecord], table: &ReadyAliasesTable) {
        let mut assigned = BTreeSet::new();
        for rec in staged.iter() {
            if table.by_key(&rec.id).is_some() {
                assigned.insert(rec.name.to_lowercase());
            }
        }
        let mut ready_seen = BTreeSet::new();
        for rec in staged.iter_mut() {
            let is_ready = table.by_key(&rec.id).is_some();
            let low = rec.name.to_lowercase();
            let collides = if is_ready { !ready_seen.insert(low) } else { !assigned.insert(low) };
            if collides {
                let suffix = format!(" ({})", rec.id);
                let base_max = Aliases::NAME_MAX.saturating_sub(suffix.chars().count());
                let trimmed: String = rec.name.chars().take(base_max).collect();
                rec.name = format!("{trimmed}{suffix}");
                assigned.insert(rec.name.to_lowercase());
            }
        }
    }

    fn compact_group_places(staged: &mut [AliasRecord], group_ids: &[String]) {
        for gid in group_ids {
            let mut indices: Vec<usize> =
                staged.iter().enumerate().filter(|(_, r)| &r.group == gid).map(|(idx, _)| idx).collect();
            // absent-ok: idx comes from staged.iter().enumerate() directly above.
            indices.sort_by_key(|&idx| (staged.get(idx).map_or(0, |r| r.place), idx));
            for (pos, idx) in indices.into_iter().enumerate() {
                if let Some(rec) = staged.get_mut(idx) {
                    rec.place = i64::try_from(pos + 1).unwrap_or(i64::MAX);
                }
            }
        }
    }

    fn migrate_expert_all_values(doc: &mut Document, all_experts_id: &str) {
        for set in doc.get_mut("launchSets").and_then(Value::as_object_mut).into_iter().flat_map(|m| m.values_mut()) {
            if let Some(vals) = set.get_mut("values").and_then(Value::as_object_mut)
                && vals.get("expert-layers-in-ram") == Some(&json!("all"))
            {
                vals.shift_remove("expert-layers-in-ram");
                vals.insert(all_experts_id.to_string(), json!(true));
            }
        }
        let slots = doc.get_mut("topology").and_then(|t| t.get_mut("serverSlots")).and_then(Value::as_object_mut);
        for slot in slots.into_iter().flat_map(|m| m.values_mut()) {
            if let Some(vals) = slot.get_mut("values").and_then(Value::as_object_mut)
                && vals.get("expert-layers-in-ram") == Some(&json!("all"))
            {
                vals.shift_remove("expert-layers-in-ram");
                vals.insert(all_experts_id.to_string(), json!(true));
            }
        }
    }

    fn record_mark(doc: &mut Document) {
        let mut marks: Vec<String> = doc
            .get("migrations")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|m| *m != Self::LEGACY_SEED_MARK)
            .map(str::to_string)
            .collect();
        if !marks.iter().any(|m| m == Self::MARK) {
            marks.push(Self::MARK.to_string());
        }
        marks.sort();
        marks.dedup();
        doc.insert("migrations".into(), json!(marks));
    }
}
