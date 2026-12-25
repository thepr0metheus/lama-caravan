//! Which engines a new assembly may not take (#223, #760). One rule, the same on every machine: a package added by link that no engine ID
//! names is not offered. Nobody set it up for assemblies, and the first one made from the form would give it an ID by itself
//! (`EngineIds::resolve_for_slot`), of a version nobody chose. Whether its version stands on the machine changes nothing.
//!
//! No other engine and no version is held back: what a person set up under an engine ID is offered, and a version that cannot start says
//! so at its start.
//!
//! The gate holds new assemblies back and nothing else: a running assembly is never stopped by it, and one saved keeps its start.

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

use super::engine_adds::EngineAdds;
use super::engine_ids::EngineIds;
use super::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AppError, Coerce, EnginePlan};
use serde_json::{Map, Value, json};

/// The gate.
pub struct EngineGate;

impl EngineGate {
    /// The engines that are not offered: engine → `{offered: false, version?}`, `version` the one its package pins, left out for a package
    /// that does not read. The program's own engine answers for its id, whatever package a link once brought under that name.
    fn held(doc: &Document, registry: &RunnerRegistry) -> Result<Map<String, Value>, AppError> {
        let linked = EngineAdds::linked(doc, registry)?;
        let named = EngineIds::named_engines(doc, registry)?;
        let nameless = linked.all().map(|package| &package.id).filter(|id| !named.contains(*id) && !registry.own(id));
        let gate = |id: &str| match linked.plan(id).map(EnginePlan::version) {
            Some(version) => json!({"offered": false, "version": version}),
            None => json!({"offered": false}),
        };
        Ok(nameless.map(|id| (id.clone(), gate(id))).collect())
    }

    /// Each machine of `hosts` with the engines it does not offer (`engineGate`), as the board reads them; where none is held back, a
    /// machine keeps the record it had. Where the engine IDs or the added engines do not read, every machine says so (`engineGateError`),
    /// and no engine is held back by a guess.
    pub fn annotate(doc: &Document, registry: &RunnerRegistry, hosts: &mut [Value]) {
        let (key, said) = match Self::held(doc, registry) {
            Ok(held) if held.is_empty() => return,
            Ok(held) => ("engineGate", Value::Object(held)),
            Err(error) => ("engineGateError", json!(error.message)),
        };
        hosts.iter_mut().for_each(|host| Coerce::put(host, key, said.clone()));
    }
}
