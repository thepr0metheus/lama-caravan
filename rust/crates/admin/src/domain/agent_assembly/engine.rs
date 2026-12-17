//! Whether an engine stands on a machine for an agent's plan (issue #288): the version its assemblies start on there (`EngineUse`, the
//! reading a start makes). An engine of a package with no version in use there does not stand: its start is refused (#424), whatever
//! build of before the machine still holds. An engine no package holds has no version, and stands as the machine's scout last found it
//! (`buildFlags`: `read`, `absent` or `failed`). What nobody reported is said as not known — never as installed, never as missing.
//!
//! A help the scout found the file of and could not read (`failed`, issue #348) is no refusal: a plan's command comes from the dictionary's
//! carriers by the runner's builder and never from the help, so an unread help leaves it as it is. It is said in `unknowns` — what the plan
//! does not know and a start does not wait for — with the scout's words; the engine's own answer to the start is the check.

use super::fleet_view::HostFacts;
use crate::domain::engine_choices::{EnginePins, EngineUse};
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::Coerce;
use serde_json::{Value, json};

/// One engine on one machine.
pub struct EngineStanding<'a> {
    registry: &'a RunnerRegistry,
    pins: &'a EnginePins<'a>,
}

impl<'a> EngineStanding<'a> {
    /// The reading over this registry and the versions its packages pin.
    pub fn new(registry: &'a RunnerRegistry, pins: &'a EnginePins<'a>) -> Self {
        Self { registry, pins }
    }

    /// `{id, installed, version, use, reasons, unknowns}`: `installed` is `yes`, `no` or `unknown`; `version` the version a start runs on,
    /// null for an engine of no package; `use` the start's reading (`EngineUse::json`), null where none was made; `reasons` why a plan
    /// cannot use it; `unknowns` what a plan with it does not know and runs without.
    pub fn of(&self, doc: &Document, host: &HostFacts<'_>, engine: &str) -> Value {
        let said = |installed: &str, version: Option<&str>, used: Value, reasons: Vec<Value>| json!({"id": engine, "installed": installed, "version": version, "use": used, "reasons": reasons, "unknowns": []});
        if !self.registry.knows(engine) {
            return said("no", None, Value::Null, vec![json!({"code": "engine_unknown"})]);
        }
        let Some(record) = host.record() else {
            // absent-ok: a machine with no record knows nothing of its engines; the machine's own reason says why.
            return said("unknown", None, Value::Null, Vec::new());
        };
        let chosen = match EngineIds::host_exact_version(doc, self.registry, host.id(), Some(record), engine) {
            Ok(chosen) => chosen,
            Err(refused) => {
                return said(
                    "unknown",
                    None,
                    Value::Null,
                    vec![json!({"code": "engine_choice_unreadable", "message": refused.message})],
                );
            }
        };
        let used = EngineUse::of(record.get("installedEngines"), engine, self.pins.pin(engine), chosen.as_deref());
        match &used {
            EngineUse::Chosen { version, .. } | EngineUse::Pin { version, .. } => {
                said("yes", Some(version), used.json(), Vec::new())
            }
            EngineUse::Missing { version } => {
                said("no", None, used.json(), vec![json!({"code": "engine_version_missing", "version": version})])
            }
            EngineUse::None { .. } if !self.pins.packaged(engine) => self.found(record, engine, used.json(), said),
            // A start is refused (#424): its machine's scout says nothing of what it installed, or no version of the package stands there.
            EngineUse::None { listed: false, .. } => {
                said("unknown", None, used.json(), vec![json!({"code": "engine_install_unknown"})])
            }
            EngineUse::None { .. } => said("no", None, used.json(), vec![json!({"code": "engine_not_installed"})]),
        }
    }

    /// An engine no package holds — no version to run on —: what the machine's scout found of it.
    fn found(
        &self,
        record: &Value,
        engine: &str,
        used: Value,
        said: impl Fn(&str, Option<&str>, Value, Vec<Value>) -> Value,
    ) -> Value {
        let row = record.get("buildFlags").and_then(|flags| flags.get(engine));
        match row.and_then(|row| row.get("state")?.as_str()) {
            Some("read") => said("yes", None, used, Vec::new()),
            Some("absent") => said("no", None, used, vec![json!({"code": "engine_not_installed"})]),
            Some("failed") => {
                // The scout found the engine's file: whether it answers is not known, and its start is what says it.
                let mut standing = said("unknown", None, used, Vec::new());
                Coerce::put(&mut standing, "unknowns", json!([Self::help_unread(row)]));
                standing
            }
            // absent-ok: no row, or a state this controller does not know, says nothing of the engine's file: refused as not known.
            _ => said("unknown", None, used, vec![json!({"code": "engine_install_unknown"})]),
        }
    }

    /// `engine_help_unread` with the scout's own words of why, where it gave any.
    fn help_unread(row: Option<&Value>) -> Value {
        match row.and_then(|row| row.get("error")?.as_str()).filter(|words| !words.is_empty()) {
            Some(words) => json!({"code": "engine_help_unread", "message": words}),
            None => json!({"code": "engine_help_unread"}),
        }
    }

    /// What a plan with the engine `standing` said does not know and runs without.
    pub fn unknowns(standing: &Value) -> Vec<Value> {
        standing.get("unknowns").and_then(Value::as_array).cloned().unwrap_or_default() // absent-ok: `of` always says the list
    }
}
