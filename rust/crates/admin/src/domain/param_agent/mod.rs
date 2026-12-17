//! Binding evidence for the engine standing and the legacy dictionary.

mod engine;
mod search;
mod standing;

use self::engine::ParamEngine;
use super::aliases::Aliases;
use super::engine_catalog::EngineCatalog;
use super::engine_ids::EngineIds;
use super::param_entries::ParamEntries;
use super::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::AppError;
use serde_json::Value;

/// A read of the controller's dictionary and installed-engine reports.
pub struct ParamAgent<'a> {
    doc: &'a Document,
    registry: &'a RunnerRegistry,
    engines: Vec<Value>,
    aliases: Vec<Value>,
    unread: usize,
    now: i64,
    ttl: i64,
}

impl<'a> ParamAgent<'a> {
    /// The dictionary used by /params, with the placement of the scout reports kept beside it.
    pub fn of(doc: &'a Document, registry: &'a RunnerRegistry, now: i64, ttl: i64) -> Result<Self, AppError> {
        let (aliases, unread) = Aliases::bindings(doc, registry)?;
        let engines = EngineCatalog::rows(doc, registry)?;
        Ok(Self { doc, registry, engines, aliases, unread, now, ttl })
    }

    fn host(&self, id: Option<&str>) -> Result<Option<&Value>, AppError> {
        id.map(|id| {
            self.doc
                .get("topology")
                .and_then(|topology| topology.get("hosts"))
                .and_then(|hosts| hosts.get(id))
                .ok_or_else(|| AppError::with_status(format!("unknown machine {id}"), 404))
        })
        .transpose()
    }

    /// Engine `id` as the help of the machine `host_id` says it: its row, the machine's record, and the version chosen for it there.
    fn engine<'b>(&'b self, id: &'b str, host_id: Option<&str>) -> Result<ParamEngine<'b>, AppError> {
        let row = self
            .engines
            .iter()
            .find(|row| row["id"] == id)
            .ok_or_else(|| AppError::with_status(format!("unknown engine {id}"), 404))?;
        let host = self.host(host_id)?;
        let chosen = match host_id {
            Some(host_id) => EngineIds::host_exact_version(self.doc, self.registry, host_id, host, id)?,
            None => None,
        };
        Ok(ParamEngine { id, row, registry: self.registry, host, chosen, now: self.now, ttl: self.ttl })
    }

    fn flags(carrier: &Value) -> impl Iterator<Item = &str> {
        ["flags", "args"]
            .into_iter()
            .flat_map(move |key| carrier[key].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .filter(|word| word.starts_with('-'))
            .map(|word| word.split('=').next().unwrap_or(word))
    }

    fn carrier<'b>(row: &'b Value, engine: &str) -> &'b Value {
        ParamEntries::at(ParamEntries::at(row, "carriers"), engine)
    }
}
