//! Whether a new assembly may take an engine on a machine, by the trial of the version it would start on there (#223; the decision of
//! the session that runs the epic, 2026-11-30). The version is the one its assemblies start on (`EngineUse`: chosen for the machine,
//! else the one its package pins); its trial is the last one the controller keeps (`EngineTrials`).
//!
//! - A version whose trial failed is not offered: the form's runner tab and the machine's launch builder hold the engine back, in words.
//! - An engine an engine ID names is offered as an engine of the program's, until its version's trial fails (#760). A trial never starts an
//!   engine of an ID's own line (#719), so a pass would never come (#721; the owner's decisions of 2026-12-17, #717). And the strip of
//!   /engines moves the last assembly of a tried version to a new one: waiting for a pass, new assemblies would lose an engine its saved
//!   ones run on.
//! - A package added by link that no engine ID names is offered only once its version passed: nobody set it up for assemblies, and the
//!   first one made from the form would give it an ID by itself (`EngineIds::resolve_for_slot`).
//! - A version never tried — installed before the trial existed, or by a scout that runs none — stays offered and says it has no trial
//!   run yet: absence said, never hidden and never drawn as passed. A trial refused (no trial model, no room) says why, and offers.
//!
//! The gate holds new assemblies back and nothing else: a running assembly is never stopped by it, and one saved keeps its start.

#[cfg(test)]
mod tests;

use super::engine_choices::{EngineChoices, EnginePins};
use super::engine_ids::EngineIds;
use super::engine_trials::EngineTrials;
use super::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// The gate.
pub struct TrialGate;

impl TrialGate {
    /// The gate of each engine the machine `host_id` (its record `record`) starts a version of — the engines its list of installs names or
    /// a version is chosen for, with a version to start on: engine → `{offered, trial, version, why?}`, `trial` the last trial's state of
    /// that version there (`passed`, `failed`, `refused`), `untried` for none, `unreadable` for a record that does not read. An engine
    /// that starts on no version of its package has no gate.
    pub fn of_host(
        doc: &Document,
        pins: &EnginePins<'_>,
        registry: &RunnerRegistry,
        host_id: &str,
        record: &Value,
    ) -> Result<Value, AppError> {
        let uses = EngineChoices::uses(doc, pins, host_id, record)?;
        let named = EngineIds::named_engines(doc, registry)?;
        let mut gates = Map::new();
        for (engine, used) in Coerce::fields(&uses) {
            let Some(version) = used.get("version").and_then(Value::as_str) else { continue };
            let kept = EngineTrials::of(doc, host_id, &engine, version)?;
            let known = registry.knows(&engine) || named.contains(&engine);
            gates.insert(engine.clone(), Self::gate(kept.as_ref(), known, version));
        }
        Ok(Value::Object(gates))
    }

    /// The gate of one version by its kept trial (`kept`, none for none): an engine the caravan starts (`known`) — one of the program's,
    /// or one an engine ID names — is held back by a failed trial alone; any other by anything but a pass.
    fn gate(kept: Option<&Value>, known: bool, version: &str) -> Value {
        let verdict = kept.and_then(|kept| kept.get("verdict"));
        let said = |key: &str| verdict.and_then(|verdict| verdict.get(key)).and_then(Value::as_str).map(str::to_string);
        let trial = match (kept, said("state")) {
            (None, _) => "untried".to_string(),
            (Some(_), Some(state)) => state,
            (Some(_), None) => "unreadable".to_string(),
        };
        let why = said("why")
            .filter(|why| !why.is_empty())
            .or_else(|| kept.and_then(|kept| kept.get("unreadable")?.as_str().map(str::to_string)));
        let offered = if known { trial != "failed" } else { trial == "passed" };
        let mut gate = json!({"offered": offered, "trial": trial, "version": version});
        if let Some(why) = why {
            Coerce::put(&mut gate, "why", json!(why));
        }
        gate
    }

    /// Each machine of `hosts` with its gates (`engineGate`), as the board reads them; one that starts no version of a package has none. A
    /// machine whose gates cannot be read — its stored choices or trials do not read — says it in their place (`engineGateError`), and no
    /// engine of it is drawn as offered or not by a guess.
    pub fn annotate(doc: &Document, registry: &RunnerRegistry, hosts: &mut [Value]) {
        let pins = match EnginePins::of(doc, registry) {
            Ok(pins) => pins,
            Err(error) => {
                hosts.iter_mut().for_each(|host| Coerce::put(host, "engineGateError", json!(error.message)));
                return;
            }
        };
        for host in hosts.iter_mut() {
            let id = Coerce::text(host.get("id"));
            match Self::of_host(doc, &pins, registry, &id, host) {
                // A machine that starts no version of any package has no gate, and its record keeps the shape it had.
                Ok(gates) if gates.as_object().is_some_and(Map::is_empty) => {}
                Ok(gates) => Coerce::put(host, "engineGate", gates),
                Err(error) => Coerce::put(host, "engineGateError", json!(error.message)),
            }
        }
    }
}
