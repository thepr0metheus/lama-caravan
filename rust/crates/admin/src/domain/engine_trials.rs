//! The trials of engines' versions on the machines (#223, docs/engine-packages.md «Пробный запуск»), as the controller keeps them:
//! `engineTrials` of its document, `{"<hostId>": {"<engine>": {"<version>": record}}}` — the last trial of each version on each machine.
//! A record is the verdict the machine's scout said (`rules::TrialVerdict`), what the package's memory rule makes of its figures, the
//! caravan's version and when it was kept. The scout's report carries the verdict of its last trial, so a trial is kept whether or not
//! a page followed it; one the controller refused before asking a machine (no trial model, no request for the job) is kept the same way.
//!
//! A record that no longer reads is said as unreadable, with why, for its version alone — never as a trial that passed, and never as no
//! trial: a version whose record is unreadable is not drawn as untried.

#[cfg(test)]
mod tests;

use super::runner::MemoryRule;
use crate::store::base::Document;
use rules::{AppError, Coerce, EngineFolder, TrialFigures, TrialState, TrialVerdict};
use serde_json::{Map, Value, json};

/// The kept trials.
pub struct EngineTrials;

impl EngineTrials {
    /// Their key in the document.
    const KEY: &'static str = "engineTrials";
    /// As many machines as a fleet holds, and as many engines as the catalog.
    const MOST: usize = 256;
    /// As many versions of one engine as one machine keeps.
    const VERSIONS: usize = 64;

    /// What the registry's memory rule (`rule`, none where no rule is known) makes of a trial's `figures`: a rule that
    /// weighs by the GGUF or by a fixed figure is kept as the rule, and so is one that takes what is free on its card (#410) — what such
    /// an engine took at the trial is what that card had free, not what the version needs: the least its start asks stands for it
    /// (`null` where the package names none) — and one that takes a share of its card (#411): what it took is that share of the trial's
    /// card, and its share stands for it; one that measures, or none, keeps the trial's figure — `null` where the trial weighed
    /// nothing, which is not weighed, and never 0.
    pub fn memory(rule: Option<MemoryRule>, figures: &TrialFigures) -> Value {
        match rule {
            Some(MemoryRule::Gguf) => json!({"rule": "gguf", "kept": "rule"}),
            Some(MemoryRule::Fixed(mib)) => json!({"rule": "fixed", "kept": "rule", "fixedMiB": mib}),
            Some(MemoryRule::Free { floor_mib, .. }) => json!({"rule": "free", "kept": "rule", "floorMiB": floor_mib}),
            Some(MemoryRule::Share(share)) => json!({"rule": "share", "kept": "rule", "share": share.share()}),
            Some(MemoryRule::Measure) | None => {
                let vram = figures.vram_mib.as_ref().map(|cards| cards.iter().map(|(_, mib)| mib).sum::<i64>());
                let kept = if vram.is_some() || figures.ram_mib.is_some() { "measured" } else { "unweighed" };
                json!({"rule": rule.map(MemoryRule::word), "kept": kept, "vramMiB": vram, "ramMiB": figures.ram_mib})
            }
        }
    }

    /// The record of `verdict`: the verdict, the memory its package's `rule` keeps, the caravan's version `caravan`, kept at `now`.
    pub fn record(verdict: &TrialVerdict, rule: Option<MemoryRule>, caravan: &str, now: i64) -> Value {
        json!({"verdict": verdict.json(), "memory": Self::memory(rule, &verdict.figures), "caravan": caravan, "keptAt": now})
    }

    /// The stored trials, held to their shape: machines to engines to versions to records, every name one that names a folder.
    fn stored(doc: &Document) -> Result<Map<String, Value>, AppError> {
        let Some(said) = doc.get(Self::KEY) else {
            return Ok(Map::new());
        };
        let machines = said.as_object().ok_or_else(|| Self::unreadable("not a table of machines"))?;
        if machines.len() > Self::MOST {
            return Err(Self::unreadable("more machines than a fleet holds"));
        }
        for (host, engines) in machines {
            let engines = engines.as_object().filter(|engines| engines.len() <= Self::MOST);
            let engines = engines.ok_or_else(|| Self::unreadable(&format!("{host}: not a table of engines")))?;
            for (engine, versions) in engines {
                let versions = versions.as_object().filter(|versions| versions.len() <= Self::VERSIONS);
                let named = versions.is_some_and(|versions| versions.keys().all(|version| EngineFolder::holds(version)));
                if host.is_empty() || !EngineFolder::holds(engine) || !named {
                    return Err(Self::unreadable(&format!("{host:?} {engine:?}: an engine or a version that names no folder")));
                }
            }
        }
        Ok(machines.clone())
    }

    fn unreadable(why: &str) -> AppError {
        AppError::with_status(format!("the stored trials of the engines are unreadable: {why}"), 500)
    }

    /// A record as a page reads it: as kept, or `{unreadable: why}` for one whose verdict no longer reads.
    fn shown(record: &Value) -> Value {
        match record.get("verdict").map(TrialVerdict::read) {
            Some(Ok(_)) => record.clone(),
            Some(Err(why)) => json!({"unreadable": why}),
            None => json!({"unreadable": "a record with no verdict"}),
        }
    }

    /// The trials kept for the machine `host_id`: engine → version → record (`shown`); none kept is an empty table.
    pub fn of_host(doc: &Document, host_id: &str) -> Result<Value, AppError> {
        let stored = Self::stored(doc)?;
        let engines = stored.get(host_id).and_then(Value::as_object).cloned().unwrap_or_default(); // absent-ok: a machine never tried.
        let shown = engines.into_iter().map(|(engine, versions)| {
            let versions = Coerce::fields(&versions).into_iter().map(|(version, record)| (version, Self::shown(&record)));
            (engine, Value::Object(versions.collect()))
        });
        Ok(Value::Object(shown.collect()))
    }

    /// The record of `engine`'s `version` on the machine `host_id`, as a page reads it; none where it was never tried there.
    pub fn of(doc: &Document, host_id: &str, engine: &str, version: &str) -> Result<Option<Value>, AppError> {
        let stored = Self::stored(doc)?;
        let record = stored.get(host_id).and_then(|engines| engines.get(engine)).and_then(|versions| versions.get(version));
        Ok(record.map(Self::shown))
    }

    /// The state of the trial of `engine`'s `version` on `host_id`: none where it was never tried, or its record does not read.
    pub fn state(doc: &Document, host_id: &str, engine: &str, version: &str) -> Result<Option<TrialState>, AppError> {
        let record = Self::of(doc, host_id, engine, version)?;
        let word = record.as_ref().and_then(|record| record.get("verdict")?.get("state")?.as_str().map(str::to_string));
        Ok(word.as_deref().and_then(TrialState::of))
    }

    /// Keeps `record`, the record of `verdict`, for the machine `host_id` over the one before — unless the one before is of the same trial
    /// (its `startedAt`), which a report says again every few seconds. Whether it kept.
    pub fn keep(doc: &mut Document, host_id: &str, verdict: &TrialVerdict, record: Value) -> Result<bool, AppError> {
        let mut stored = Self::stored(doc)?;
        let mut engines = stored.get(host_id).and_then(Value::as_object).cloned().unwrap_or_default(); // absent-ok: the machine's first.
        let mut versions = engines.get(&verdict.engine).and_then(Value::as_object).cloned().unwrap_or_default(); // absent-ok: the engine's first.
        let before = versions.get(&verdict.version).and_then(|kept| kept.get("verdict")).and_then(|kept| kept.get("startedAt"));
        if before.and_then(Value::as_i64) == Some(verdict.started_at) {
            return Ok(false);
        }
        if !versions.contains_key(&verdict.version) && versions.len() >= Self::VERSIONS {
            // The oldest kept goes: the table keeps the order the trials came in.
            if let Some(oldest) = versions.keys().next().cloned() {
                versions.shift_remove(&oldest);
            }
        }
        // The version tried last stands last: the oldest is the first to go.
        versions.shift_remove(&verdict.version);
        versions.insert(verdict.version.clone(), record);
        engines.insert(verdict.engine.clone(), Value::Object(versions));
        stored.insert(host_id.to_string(), Value::Object(engines));
        doc.insert(Self::KEY.to_string(), Value::Object(stored));
        Ok(true)
    }
}
