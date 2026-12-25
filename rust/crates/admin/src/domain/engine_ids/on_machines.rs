//! Where an engine ID's version stands on each machine that runs assemblies (`onMachines`, #714): `{hostId, name, online, state}`,
//! the state in the words of `Standing`. An agent that installed a version waits for `installed` here, and the install window shows
//! each machine's word. `missingMachines`, the page's older field, is read from the same words: every machine whose version is not
//! installed whole.
//!
//! Whether a machine answers is counted from its last report and the moment of the reading (`HostRecord::liveness`), and a write's
//! answer has no moment: `onMachines` is said by the two lists a reader asks for (`GET /api/engine-ids`, `GET /api/agent/engine-ids`),
//! and a write's answer keeps `missingMachines` alone. The page reads the list again after each write.

use super::{EngineIdRow, EngineIds};
use crate::domain::engine_choices::EnginePins;
use crate::domain::host::HostRecord;
use crate::domain::installed_engines::{InstalledEngines, Standing};
use crate::domain::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AppError, Coerce, ScoutPlatform};
use serde_json::{Value, json};

/// The moment the machines are looked at, and how long a machine's last report stays its word (`CARAVAN_HOST_REPORT_TTL`).
#[derive(Debug, Clone, Copy)]
pub struct MachinesSeenAt {
    now: i64,
    ttl: i64,
}

impl MachinesSeenAt {
    /// At `now`, with reports fresh for `ttl` seconds.
    pub fn new(now: i64, ttl: i64) -> Self {
        Self { now, ttl }
    }

    fn online(self, record: &Value) -> bool {
        HostRecord::liveness(record, self.now, self.ttl).0 == "online"
    }
}

/// One machine, what the board calls it, and what its list says of the version.
struct OnMachine<'a> {
    host_id: &'a str,
    name: String,
    record: &'a Value,
    standing: Standing,
}

/// Every machine that runs assemblies, with what its list says of one engine's version.
pub struct OnMachines<'a> {
    machines: Vec<OnMachine<'a>>,
}

impl<'a> OnMachines<'a> {
    /// The machines of `doc` for `engine`'s `version`: none when the ID names no engine or no version, which no machine installs.
    pub fn of(doc: &'a Document, engine: Option<&str>, version: Option<&str>) -> Self {
        let (Some(engine), Some(version)) = (engine, version) else {
            return Self { machines: Vec::new() };
        };
        let hosts = doc.get("topology").and_then(|t| t.get("hosts")).and_then(Value::as_object);
        let machines = hosts
            .into_iter()
            .flatten()
            .filter(|(_, record)| Self::runs_assemblies(record))
            .map(|(host_id, record)| OnMachine {
                host_id,
                name: HostRecord::shown_name(doc, host_id),
                record,
                standing: InstalledEngines::standing(record.get("installedEngines"), engine, version),
            })
            .collect();
        Self { machines }
    }

    /// Whether the machine of `record` runs assemblies, by the kind its scout says (a Mac's reports alone); a scout that says no kind is
    /// of the kind before kinds were said. The words for an agent that installs an engine (#714) name such a machine alone.
    pub(super) fn runs_assemblies(record: &Value) -> bool {
        ScoutPlatform::read(&Coerce::text(record.get("scoutPlatform"))).unwrap_or(ScoutPlatform::UNSAID).runs_cells()
    }

    /// `missingMachines`: `{hostId, name}` of every machine whose version is not installed whole.
    pub fn missing(&self) -> Vec<Value> {
        self.machines
            .iter()
            .filter(|on| !matches!(on.standing, Standing::Installed(_)))
            .map(|on| json!({"hostId": on.host_id, "name": on.name}))
            .collect()
    }

    /// `onMachines` at `at`: each machine with whether it answers and its word. No path: where the version lies is the machine's.
    pub fn seen(&self, at: MachinesSeenAt) -> Vec<Value> {
        self.machines
            .iter()
            .map(|on| {
                json!({
                    "hostId": on.host_id,
                    "name": on.name,
                    "online": at.online(on.record),
                    "state": on.standing.word(),
                })
            })
            .collect()
    }
}

impl EngineIds {
    /// Answer for the readers' lists (`GET /api/engine-ids`, `GET /api/agent/engine-ids`): `list`, and each row's `onMachines` at `at`.
    pub fn list_seen(doc: &Document, registry: &RunnerRegistry, at: MachinesSeenAt) -> Result<Value, AppError> {
        let state = Self::state(doc, registry)?;
        let pins = EnginePins::of(doc, registry)?;
        let rows: Vec<Value> = state
            .ids
            .iter()
            .map(|row| {
                let mut out = Self::describe_row(doc, &pins, row);
                Coerce::put(&mut out, "onMachines", json!(Self::on_machines(doc, &pins, row).seen(at)));
                out
            })
            .collect();
        Ok(json!({"ok": true, "engineIds": rows}))
    }

    /// The machines of `row`'s engine and the version it resolves to now.
    pub(super) fn on_machines<'a>(doc: &'a Document, pins: &EnginePins<'_>, row: &EngineIdRow) -> OnMachines<'a> {
        let resolved = row.engine.as_deref().and_then(|engine| row.version.resolved(pins.pin(engine)));
        OnMachines::of(doc, row.engine.as_deref(), resolved)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
