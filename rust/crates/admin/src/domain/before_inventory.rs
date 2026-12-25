//! The inventory of before on the controller's side (issue #422, plan #383 step B3): the homes of before a machine's scout says still stand
//! on it (`homesBefore`, scout 2.71.0, `rules::HomesBefore`), and the assemblies saved for the machine whose start names no version of
//! their package, and is refused in words (#424). The owner reads both on /engines (#430): installs the packages where an assembly has
//! none in use, and removes the homes. The code of before goes then (#425–#427) — this with it.

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

use super::engine_choices::{EnginePins, EngineUse};
use super::engine_ids::EngineIds;
use super::runner::RunnerRegistry;
use crate::paths::HostIds;
use crate::store::base::Document;
use rules::{AppError, Coerce, EngineFolder};
use serde_json::{Value, json};

/// The homes of before a machine's scout says stand on it, as the machine's record keeps them.
pub struct ReportedHomes;

impl ReportedHomes {
    /// As many as the table can name, twice over: a home under the user's home and its place under the engines' root.
    const MOST: usize = 64;
    /// A path longer than any home of the table comes near.
    const PATH_MOST: usize = 300;

    /// The record with the homes `payload` says (`homesBefore`): each `{engine, path}`, the engine a word that names a folder and the path
    /// whole from the machine's root — a word of a program on somebody's machine that lands on this controller's disk and on every
    /// drawing of the machine, so a row that does not read so is no home. No field at all from a scout that says none: one before 2.71.0
    /// does not look, which is not «none stands», and the record of every scout before keeps the shape it had.
    pub fn with(mut record: Value, payload: &Value) -> Value {
        let said = payload.get("homesBefore").and_then(Value::as_array);
        if let (Some(said), Some(fields)) = (said, record.as_object_mut()) {
            let homes: Vec<Value> = said.iter().take(Self::MOST).filter_map(Self::home).collect();
            fields.insert("homesBefore".to_string(), Value::Array(homes));
        }
        record
    }

    /// One home as the record keeps it, or none for a row that names no engine or no whole path.
    fn home(raw: &Value) -> Option<Value> {
        let engine = raw.get("engine").and_then(Value::as_str).filter(|word| EngineFolder::holds(word))?;
        let whole = |path: &&str| path.starts_with('/') && path.chars().count() <= Self::PATH_MOST;
        let path = raw.get("path").and_then(Value::as_str).filter(whole)?;
        Some(json!({"engine": engine, "path": path}))
    }
}

/// The saved assemblies of a machine that start on no version of their package.
pub struct VersionlessCells;

impl VersionlessCells {
    /// The assemblies saved for the machine `host_id` (its record `record`) that have something to serve — `configured`, the board's own
    /// reading of a slot — and whose start names no version of their package (`EngineUse::None`): no version is chosen for the machine
    /// and the one its package pins is not installed there whole, so the start is refused in words (#424). `[{cellId, engine}]`, in the
    /// order the assemblies were made. An assembly of a runner with no package to install from — a typed command, Ollama's — has no
    /// version to name and is none of them. Refused, as a start of them is, when the stored choices or
    /// the packages added by link do not read.
    pub fn of(
        doc: &Document,
        registry: &RunnerRegistry,
        host_id: &str,
        record: &Value,
        configured: impl Fn(&Value) -> bool,
    ) -> Result<Vec<Value>, AppError> {
        let pins = EnginePins::of(doc, registry)?;
        let _rows = EngineIds::rows(doc, registry)?;
        let installed = record.get("installedEngines");
        let machine = HostIds::canonical(host_id);
        let slots = doc.get("topology").and_then(|topology| topology.get("serverSlots")).and_then(Value::as_object);
        let saved = slots.into_iter().flatten().filter(|(_, slot)| {
            slot.is_object() && HostIds::canonical(&Coerce::text(slot.get("hostId"))) == machine && configured(slot)
        });
        let mut cells = Vec::new();
        for (cell, slot) in saved {
            let (engine, version_rule, _) = EngineIds::slot_target(doc, registry, slot)?;
            let Some(pin) = pins.pin(&engine) else { continue };
            if matches!(EngineUse::of(installed, &engine, Some(pin), version_rule.exact()), EngineUse::None { .. }) {
                cells.push(json!({"cellId": cell, "engine": engine}));
            }
        }
        Ok(cells)
    }
}
