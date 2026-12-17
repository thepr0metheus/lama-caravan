//! The engines added to the caravan (#224, epic #220): the set the controller keeps under `addedEngines` of its document — who added each
//! engine, when, from where (its entry of the catalog, a link, or it stood on the caravan before the set was kept), the licences agreed
//! to, and for a package added by link its text and the link it was read from. An engine of the program or of the catalog that is not in
//! the set stands «in the catalog, not added yet»; a package added by link is in the set or nowhere. Only an added engine is installed on
//! a machine and has its column on /params.
//!
//! Strict as the catalog is (`EngineCatalog::stored`): an entry that does not read refuses the set, named — never read as an engine that
//! is not added.

mod add;
#[cfg(test)]
mod tests;

use super::engine_catalog::EngineCatalog;
use super::runner::{LinkedPackages, RunnerRegistry};
use crate::domain::build_fields::BuildFields;
use crate::store::admin::AdminStore;
use crate::store::base::Document;
use crate::store::topology::Topology;
use plumbing::Log;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::sync::Arc;

/// The set, as the document keeps it.
pub struct EngineAdds;

impl EngineAdds {
    /// Its key in the document.
    const KEY: &'static str = "addedEngines";
    /// The one-off that made the set: every engine with a saved assembly or an install was there before, and stays (decision of 22.11).
    pub const MIGRATION: &'static str = "engines-added-2026-11";
    /// How an engine came into the set: its entry of the catalog, a link, or it stood on the caravan before the set was kept.
    const FROM: [&'static str; 3] = ["catalog", "link", "before"];
    /// As many as the catalog holds groups.
    const MOST: usize = 128;
    /// The longest package text kept: a description, not a repository.
    pub const PACKAGE_BYTES: usize = 64 * 1024;

    /// The stored set, every entry held to its shape.
    fn stored(doc: &Document) -> Result<Map<String, Value>, AppError> {
        let Some(said) = doc.get(Self::KEY) else {
            return Ok(Map::new());
        };
        let set = said.as_object().ok_or_else(|| Self::unreadable("not a table of engines"))?;
        if set.len() > Self::MOST {
            return Err(Self::unreadable("more engines than the catalog holds"));
        }
        for (id, entry) in set {
            EngineCatalog::id(id).map_err(|_| Self::unreadable(&format!("{id:?} is no engine's id")))?;
            Self::reads(entry).map_err(|why| Self::unreadable(&format!("{id}: {why}")))?;
        }
        Ok(set.clone())
    }

    fn unreadable(why: &str) -> AppError {
        AppError::with_status(format!("the stored added engines are unreadable: {why}"), 500)
    }

    /// Whether an entry is as the set writes it.
    fn reads(entry: &Value) -> Result<(), &'static str> {
        let from = entry.get("from").and_then(Value::as_str).filter(|from| Self::FROM.contains(from)).ok_or("no origin")?;
        let text_or_none = |value: Option<&Value>| matches!(value, Some(Value::String(_) | Value::Null));
        if !text_or_none(entry.get("by")) || entry.get("at").and_then(Value::as_i64).is_none() {
            return Err("no adder or no moment");
        }
        let agreed = entry.get("agreed").and_then(Value::as_array).ok_or("no list of the licences agreed to")?;
        let consent_reads = |consent: &Value| {
            consent.get("spdx").and_then(Value::as_str).is_some()
                && text_or_none(consent.get("version"))
                && consent.get("by").and_then(Value::as_str).is_some()
                && consent.get("at").and_then(Value::as_i64).is_some()
        };
        if !agreed.iter().all(consent_reads) {
            return Err("a licence agreed to by nobody, at no moment");
        }
        let link_reads =
            |link: &Value| ["url", "tag", "commit"].iter().all(|key| link.get(*key).and_then(Value::as_str).is_some());
        if entry.get("link").is_some_and(|link| !link_reads(link)) {
            return Err("a link that names no repository, tag or commit");
        }
        let package =
            entry.get("package").map(|text| text.as_str().filter(|text| !text.is_empty() && text.len() <= Self::PACKAGE_BYTES));
        match (from == "link", package, entry.get("link").is_some()) {
            (true, Some(Some(_)), true) | (false, None, _) => Ok(()),
            _ => Err("a package where none was added by link, or a link package without its text or its link"),
        }
    }

    /// An entry as a page reads it: all but the package's text, which the page reads from the package's own row.
    fn shown(entry: &Value) -> Value {
        let mut shown = entry.clone();
        if let Some(fields) = shown.as_object_mut() {
            fields.shift_remove("package");
            fields.shift_remove("packageIcon");
        }
        shown
    }

    /// Engine `id` as the catalog's row says it: its entry when it is added, `false` when it is not.
    pub(crate) fn said(set: &Map<String, Value>, id: &str) -> Value {
        set.get(id).map_or(Value::Bool(false), Self::shown)
    }

    /// The set, for the catalog's rows: a reading of its own, so a row and an install never read two sets.
    pub(crate) fn set(doc: &Document) -> Result<Map<String, Value>, AppError> {
        Self::stored(doc)
    }

    /// The text of the package engine `id` was added by link with; none for an engine added otherwise, or not added.
    pub fn package_text(doc: &Document, id: &str) -> Result<Option<String>, AppError> {
        Ok(Self::stored(doc)?.get(id).and_then(|entry| entry.get("package")).and_then(Value::as_str).map(str::to_string))
    }

    /// Whether engine `id` is added.
    pub fn is_added(doc: &Document, id: &str) -> Result<bool, AppError> {
        Ok(Self::stored(doc)?.contains_key(id))
    }

    /// The packages added by link, as the registry reads them once for the texts the set holds now (`RunnerRegistry::linked`).
    pub fn linked(doc: &Document, registry: &RunnerRegistry) -> Result<Arc<LinkedPackages>, AppError> {
        Ok(Self::linked_of(&Self::stored(doc)?, registry))
    }

    /// The same, of a set read already.
    pub(crate) fn linked_of(set: &Map<String, Value>, registry: &RunnerRegistry) -> Arc<LinkedPackages> {
        let texts =
            set.iter().filter_map(|(id, entry)| Some((id.clone(), entry.get("package")?.as_str()?.to_string()))).collect();
        registry.linked(texts)
    }

    /// Whether the licence `spdx` of engine `id` at `version` is agreed to: an install of a licensed engine waits for it.
    pub fn agreed(doc: &Document, id: &str, spdx: &str, version: Option<&str>) -> Result<bool, AppError> {
        let set = Self::stored(doc)?;
        let consents = set.get(id).and_then(|entry| entry.get("agreed")).and_then(Value::as_array);
        Ok(consents.into_iter().flatten().any(|consent| {
            consent.get("spdx").and_then(Value::as_str) == Some(spdx) && consent.get("version").and_then(Value::as_str) == version
        }))
    }

    /// The machines that report a version of engine `id` installed, in any state of its install, each with its versions: `box (v1, v2)`.
    fn installed_on(doc: &mut Document, id: &str) -> Vec<String> {
        let hosts = Topology::of(doc).hosts().clone();
        hosts
            .iter()
            .filter_map(|(host_id, record)| {
                let rows = record.get("installedEngines").and_then(Value::as_array)?;
                let versions: Vec<String> = rows
                    .iter()
                    .filter(|row| row.get("engine").and_then(Value::as_str) == Some(id))
                    .map(|row| Coerce::text(row.get("version")))
                    .collect();
                let name = Coerce::text(record.get("name"));
                let name = if name.is_empty() { host_id.clone() } else { name };
                (!versions.is_empty()).then(|| format!("{name} ({})", versions.join(", ")))
            })
            .collect()
    }

    /// The one-off at a start: made in the document, saved at once — it adds what the board shows as added —, and said in the log.
    pub fn at_start(admin: &AdminStore, registry: &RunnerRegistry, now: i64) {
        let Some(engines) = admin.saving(|doc| Self::migrate(doc, registry, now)) else {
            return;
        };
        if let Err(error) = admin.save() {
            Log::line(&format!("added engines not saved: {error}"));
        }
        let words = if engines.is_empty() { "none".to_string() } else { engines.join(", ") };
        Log::line(&format!(
            "engines: the caravan keeps the engines added to it now; those with an assembly or an install: {words}"
        ));
    }

    /// Whether the document met the one-off that made the set.
    fn migrated(doc: &Document) -> bool {
        let marks = doc.get("migrations").and_then(Value::as_array);
        marks.is_some_and(|marks| marks.iter().any(|mark| mark.as_str() == Some(Self::MIGRATION)))
    }

    /// The one-off that made the set (decision of 22.11: nothing goes): every engine of the registry that a saved assembly runs on, or a
    /// machine reports installed, was on the caravan before, and is added — `from: before`, nobody's, no licence agreed to yet. An
    /// engine next to the cells (Ollama, LM Studio) is the user's own and no member of the set. The engines it added; `None` when it ran
    /// before, or when the set does not read: that is said where the set is read, and the one-off waits for a set it can add to.
    pub fn migrate(doc: &mut Document, registry: &RunnerRegistry, now: i64) -> Option<Vec<String>> {
        if Self::migrated(doc) {
            return None;
        }
        let mut set = Self::stored(doc).ok()?;
        let mut found: Vec<String> = Topology::of(doc)
            .slots()
            .values()
            .filter_map(|slot| slot.get("config").map(BuildFields::of_value))
            .map(|config| RunnerRegistry::runner_id(&config))
            .collect();
        let hosts = Topology::of(doc).hosts().clone();
        let rows = hosts.values().filter_map(|record| record.get("installedEngines").and_then(Value::as_array)).flatten();
        found.extend(rows.filter_map(|row| row.get("engine").and_then(Value::as_str)).map(str::to_string));
        found.sort();
        found.dedup();
        found.retain(|id| registry.knows(id) && !registry.get(id).row().engine_cell && !set.contains_key(id));
        for id in &found {
            set.insert(id.clone(), json!({"from": "before", "by": Value::Null, "at": now, "agreed": []}));
        }
        if !set.is_empty() {
            doc.insert(Self::KEY.to_string(), Value::Object(set));
        }
        let mut marks: Vec<String> = doc
            .get("migrations")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        marks.push(Self::MIGRATION.to_string());
        marks.sort();
        marks.dedup();
        doc.insert("migrations".to_string(), json!(marks));
        Some(found)
    }
}
