//! Portable launch sets, validated by meaning rather than by one engine's field names.

mod makers;
mod scoped;

pub use makers::MakerSets;
pub use scoped::ScopedSet;

pub(crate) use self::scoped::LaunchSchema;
use super::aliases::Aliases;
use super::param_entries::ParamEntries;
use super::param_groups::ParamGroups;
use super::runner::RunnerRegistry;
use super::runner_presets::RunnerPresets;
use crate::models::notes::ModelNotes;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// Shared owner sets and per-model maker sets.
pub struct LaunchSets;

impl LaunchSets {
    /// Validated values; an empty draft is never persisted as a saved set.
    pub fn values(values: &Value, dictionary: &[Value]) -> Result<(), AppError> {
        let values =
            values.as_object().filter(|v| !v.is_empty()).ok_or_else(|| AppError::new("values must be a non-empty object"))?;
        for (id, value) in values {
            let meaning = dictionary
                .iter()
                .find(|m| ParamEntries::at(m, "id") == id.as_str())
                .ok_or_else(|| AppError::new(format!("unknown parameter: {id}")))?;
            if !ParamEntries::valid(ParamEntries::at(meaning, "kind"), value) {
                return Err(AppError::new(format!("invalid value for {id}")));
            }
        }
        Ok(())
    }

    fn structure(row: &Value, dictionary: &[Value]) -> Result<(), AppError> {
        ParamEntries::id(ParamEntries::at(row, "id").as_str().unwrap_or(""))?;
        // Empty owner titles ask the UI for a label derived from the set's actual settings.
        // Missing/non-text titles are still malformed records; maker titles keep the existing contract.
        if !(ParamEntries::at(row, "source") == "owner" && row.get("name").and_then(Value::as_str) == Some("")) {
            ParamEntries::text(row, "name", 80)?;
        }
        if !matches!(ParamEntries::at(row, "source").as_str(), Some("owner" | "maker")) {
            return Err(AppError::new("source must be owner or maker"));
        }
        if ParamEntries::at(row, "source") == "maker" {
            ModelNotes::named(ParamEntries::at(row, "model").as_str().unwrap_or(""))?;
        }
        let values = ParamEntries::at(row, "values");
        Self::values(values, dictionary)?;
        if let Some(engine) = row.get("engine") {
            let engine = engine.as_str().ok_or_else(|| AppError::new("engine must be an engine ID"))?;
            ParamEntries::id(engine)?;
            if row["source"] != "owner" {
                return Err(AppError::new("only an owner set can name an engine"));
            }
        }
        Ok(())
    }

    fn validate(row: &Value, dictionary: &[Value]) -> Result<(), AppError> {
        Self::structure(row, dictionary)?;
        if let Some(engine) = row.get("engine").and_then(Value::as_str) {
            LaunchSchema::of(engine, dictionary).check(ParamEntries::at(row, "values"))?;
        }
        Ok(())
    }

    /// A saved set still needs a readable shape and the right engine. The draft checks permissions and every
    /// command on its selected ID, even if another ID prevents the general schema from offering this parameter.
    pub(crate) fn for_draft<'a>(doc: &'a Document, registry: &RunnerRegistry, id: &str) -> Result<&'a Value, AppError> {
        let (aliases, _) = Aliases::bindings(doc, registry)?;
        doc.get("launchSets")
            .and_then(|sets| sets.get(id))
            .filter(|row| Self::readable(id, row) && Self::structure(row, &aliases).is_ok())
            .ok_or_else(|| AppError::with_status("Unknown launch set", 404))
    }

    fn readable(id: &str, row: &Value) -> bool {
        ParamEntries::at(row, "id") == id
            && (ParamEntries::at(row, "source") != "maker"
                || (ParamEntries::at(row, "edited").is_boolean() && ParamEntries::at(row, "seed").is_object()))
    }

    /// The response names malformed stored rows rather than calling them empty sets. Aliases define the types of their values.
    pub fn list(doc: &Document, registry: &RunnerRegistry) -> Result<Value, AppError> {
        let (dictionary, mut unread) = Aliases::bindings(doc, registry)?;
        let mut sets = Vec::new();
        if let Some(section) = doc.get("launchSets") {
            if let Some(rows) = section.as_object() {
                for (id, row) in rows {
                    if Self::readable(id, row) && Self::validate(row, &dictionary).is_ok() {
                        sets.push(row.clone());
                    } else {
                        unread += 1;
                    }
                }
            } else {
                unread += 1;
            }
        }
        let marks = RunnerPresets::list(doc, registry);
        // Legacy rows that could not migrate stay in their original section and remain visible as unread.
        // absent-ok: no retired unread records means none failed to migrate.
        unread += ParamEntries::at(&marks, "unread").as_u64().map_or(0, |n| n as usize);
        // absent-ok: an absent migration record has no unread rows.
        unread += doc.get("runnerPresetsRetired").and_then(|r| r.get("unread")).and_then(Value::as_u64).map_or(0, |n| n as usize);
        // The maker's numbers now, on the ID a new llama.cpp build gets, and what of them no alias there takes (#651).
        let (maker_now, maker_engine_id, maker_skipped) = MakerSets::of(doc, registry)?.answer();
        Ok(
            json!({"paramFavorites": super::param_favorites::ParamFavorites::list(doc, registry), "groups": ParamGroups::list(doc)?, "sets": sets, "warnings": ParamEntries::at(&marks, "warnings"), "makerNow": maker_now, "makerEngineId": maker_engine_id, "makerSkipped": maker_skipped, "flags": {}, "fallback": ParamEntries::fallback(), "unread": unread}),
        )
    }

    /// The controller enforces maker confirmation independently of the UI.
    pub fn put(
        doc: &mut Document,
        registry: &RunnerRegistry,
        mut row: Value,
        confirm: &str,
        now: &str,
    ) -> Result<Value, AppError> {
        let (dictionary, _) = Aliases::bindings(doc, registry)?;
        let id = ParamEntries::at(&row, "id").as_str().unwrap_or("").to_string();
        let previous = doc.get("launchSets").and_then(|s| s.get(&id));
        if let Some(previous) = previous {
            if let Some(engine) = previous.get("engine").filter(|_| row.get("engine").is_none()) {
                Coerce::put(&mut row, "engine", engine.clone());
            }
            if previous.get("engine") != row.get("engine") {
                return Err(AppError::new("a saved set cannot change engine scope"));
            }
        }
        Self::validate(&row, &dictionary)?;
        let mut stored = json!({"id": ParamEntries::at(&row, "id"), "name": ParamEntries::at(&row, "name"), "source": ParamEntries::at(&row, "source"), "values": ParamEntries::at(&row, "values")});
        if ParamEntries::at(&row, "source") == "maker" {
            Coerce::put(&mut stored, "model", ParamEntries::at(&row, "model").clone());
        }
        if let Some(engine) = row.get("engine") {
            Coerce::put(&mut stored, "engine", engine.clone());
        }
        row = stored;
        if let Some(previous) = previous
            && (ParamEntries::at(previous, "source") != ParamEntries::at(&row, "source")
                || (ParamEntries::at(previous, "source") == "maker"
                    && ParamEntries::at(previous, "model") != ParamEntries::at(&row, "model")))
        {
            return Err(AppError::new("a saved set cannot change source or model"));
        }
        Self::maker(doc, registry, &mut row, &id, confirm, now)?;
        Coerce::put(&mut row, "changed", json!(now));
        ParamEntries::section(doc, "launchSets")?.insert(id, row.clone());
        Ok(row)
    }

    fn maker(
        doc: &Document,
        registry: &RunnerRegistry,
        row: &mut Value,
        id: &str,
        confirm: &str,
        now: &str,
    ) -> Result<(), AppError> {
        if ParamEntries::at(row, "source") == "maker" {
            let model = ParamEntries::at(row, "model").as_str().unwrap_or("");
            if confirm != model {
                return Err(AppError::new("enter the model folder to change its maker's values"));
            }
            if doc.get("launchSets").and_then(Value::as_object).into_iter().flatten().any(|(key, set)| {
                key != id && ParamEntries::at(set, "source") == "maker" && ParamEntries::at(set, "model") == model
            }) {
                return Err(AppError::new("a maker set already exists for this model"));
            }
            // absent-ok: a folder the maker's flags give no value on that ID has none, and any value the owner gives is an edit.
            let seed = MakerSets::of(doc, registry)?.values_of(model).cloned().unwrap_or_else(|| json!({}));
            let edited = row.get("values") != Some(&seed);
            Coerce::put(row, "seed", seed.clone());
            Coerce::put(row, "edited", json!(edited));
            Coerce::put(row, "editedAt", if edited { json!(now) } else { Value::Null });
        }
        Ok(())
    }

    /// Maker rows are reset to the checked source, not deleted and silently reseeded on restart.
    pub fn remove(doc: &mut Document, id: &str) -> Result<(), AppError> {
        ParamEntries::id(id)?;
        if doc.get("launchSets").and_then(|s| s.get(id)).is_some_and(|s| ParamEntries::at(s, "source") == "maker") {
            return Err(AppError::new("reset the maker's values instead of removing its set"));
        }
        if let Some(sets) = doc.get_mut("launchSets").and_then(Value::as_object_mut) {
            sets.shift_remove(id);
        }
        Ok(())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
#[path = "launch_sets_tests.rs"]
mod tests;
