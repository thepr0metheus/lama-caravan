//! What was started on this machine, kept in `state.json` under "cells" so the next scout start can find it again: one record per cell, by its name, with the port its run holds.

use crate::cells::logs::CellLogs;
use crate::cells::table::Cell;
use crate::process::HostProcesses;
use crate::runtimes::llama_servers::LlamaServers;
use crate::state::ScoutState;
use os::clock::Clock;
use rules::{Coerce, MemoryNeed};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;

/// What a start writes down.
#[derive(Debug, Default)]
pub struct NewRecord {
    /// "llama" or "command".
    pub kind: &'static str,
    /// The port its run holds: what a scout started after this one dials it at. `None` when nobody can say it.
    pub port: Option<i64>,
    /// The process.
    pub pid: i64,
    /// What its command line carries.
    pub marker: String,
    /// What it was started with.
    pub config: Map<String, Value>,
    /// Where it logs.
    pub log: String,
    /// Whether its models stay.
    pub cache_models: bool,
    /// Where it answers. Kept because re-adoption happens at the scout's start, long after the controller told where this cell answers: a vLLM cell replies on `/v1/models`, and probing `/health` would bury it.
    pub health_path: String,
    /// Whether the start named no address of its health: `/health` stands in for it then, and may answer nobody (`health_unsaid`).
    pub health_unsaid: bool,
    /// How it was launched, so that a crash after a scout's restart can be followed by the same launch.
    pub launch: Option<Value>,
    /// What its model is called at the machine's entry: kept, as a restart no longer has the request.
    pub name: String,
    /// The memory it promised to keep resident: kept, as a restart no longer has the request.
    pub ram_mib: i64,
    /// What its start will hold of the machine's memory, part by part: kept beside the promise, as the scope of a restart is sized
    /// by it (issue #189). Written only where it says more than the promise does; a record of no `ramNeed` is the promise alone.
    pub ram_need: MemoryNeed,
}

/// The records, under the state's one lock, saved at once.
pub struct CellRecords {
    state: Arc<ScoutState>,
    clock: Arc<dyn Clock>,
}

impl CellRecords {
    const KEY: &'static str = "cells";
    const MARKER_LETTERS: usize = 200;

    /// The records of this state.
    pub fn new(state: Arc<ScoutState>, clock: Arc<dyn Clock>) -> Self {
        Self { state, clock }
    }

    /// The record of the cell `id` in the state's document; none where it has none.
    fn record_in<'doc>(doc: &'doc mut Map<String, Value>, id: &str) -> Option<&'doc mut Map<String, Value>> {
        doc.get_mut(Self::KEY)?.get_mut(id)?.as_object_mut()
    }

    /// A move revokes only this process, including after adoption. The caller removes autostart in the same write.
    pub(super) fn revoke_restart(doc: &mut Map<String, Value>, id: &str) {
        if let Some(record) = Self::record_in(doc, id) {
            record.insert(Self::REVOKED.to_string(), Value::Bool(true));
        }
    }

    const REVOKED: &'static str = "restartRevoked";
    const HEALTH_UNSAID: &'static str = "healthUnsaid";
    /// The run whose server has not answered its health yet, `{pid, at}`: its process and the moment of its launch (#772). It outlives the
    /// scout that launched it, so that the next one goes on waiting for the answer. It names its process itself: a record pointed at another
    /// one says nothing of that one's load.
    const UNANSWERED: &'static str = "unanswered";

    /// When the run of `pid` was launched, where `record` says that it had not answered its health; none where it answered, where the word
    /// is of another process, and in a record of a scout that wrote no such word.
    pub(super) fn unanswered(record: &Map<String, Value>, pid: i64) -> Option<f64> {
        let said = record.get(Self::UNANSWERED)?;
        let launched = said.get("at").and_then(Value::as_f64)?;
        (said.get("pid").and_then(Value::as_i64) == Some(pid)).then_some(launched)
    }

    /// End only the load that was asked. A new run may have taken the old one's place while it answered.
    pub(super) fn answered(&self, id: &str, pid: i64) {
        if self.get(id).contains_key(Self::UNANSWERED) {
            self.state.change(|doc| {
                if let Some(record) = Self::record_in(doc, id)
                    && Self::unanswered(record, pid).is_some()
                {
                    record.remove(Self::UNANSWERED);
                }
            });
        }
    }

    /// `record` is of the run of `pid`, launched at `at`, whose first answer is waited for: of no run whose health has no address.
    fn waited_for(record: &mut Map<String, Value>, (pid, at): (i64, f64)) {
        if record.get(Self::HEALTH_UNSAID) != Some(&Value::Bool(true)) {
            record.insert(Self::UNANSWERED.to_string(), json!({"pid": pid, "at": at}));
        }
    }

    /// Whether the run of cell `id` was started with no address of its health: whether it is ready, nobody can say.
    pub(super) fn health_unsaid(&self, id: &str) -> bool {
        self.get(id).get(Self::HEALTH_UNSAID) == Some(&Value::Bool(true))
    }

    /// Keep an empty address distinct from an old record with no address. The former means check the port alone.
    pub(super) fn run_health(&self, id: &str, pid: i64) -> Option<String> {
        let record = self.get(id);
        if record.get("pid")?.as_i64()? != pid {
            return None;
        }
        if record.get(Self::HEALTH_UNSAID) == Some(&Value::Bool(true)) {
            return Some(String::new());
        }
        Some(Self::health_path(Some(record.get("healthPath")?)))
    }

    /// After adoption the record still belongs to the original run, even though the scout's memory is new.
    pub(super) fn restart_revoked(&self, id: &str) -> bool {
        self.state.read(|doc| {
            doc.get(Self::KEY).and_then(|cells| cells.get(id)).and_then(|record| record.get(Self::REVOKED))
                == Some(&Value::Bool(true))
        })
    }

    /// Only a newly launched process replaces the old run and its refusal. Editing settings does not change a live process.
    pub(crate) fn launched(&self, cell: &Cell, new: NewRecord) {
        let mut restart = cell.restart();
        restart.run += 1;
        restart.revoked = false;
        self.write(&cell.id, new, cell.process.own_run().filter(|(pid, _)| !cell.answered(*pid)));
    }

    /// The process of `cell` was launched again as it ran: the record says the process that runs now, and that it has not answered yet.
    /// It kept the one that fell until 2026-12-25, and a scout restarted in that load took the run for one that was up (#772).
    pub(super) fn relaunched(&self, cell: &Cell) {
        let Some((pid, at)) = cell.process.own_run() else {
            return;
        };
        self.state.change(|doc| {
            if let Some(record) = Self::record_in(doc, &cell.id) {
                record.insert("pid".to_string(), json!(pid));
                record.insert("startedAt".to_string(), json!(at as i64));
                Self::waited_for(record, (pid, at));
            }
        });
    }

    /// Writes one down.
    pub fn add(&self, id: &str, new: NewRecord) {
        self.write(id, new, None);
    }

    /// Writes one down, `unheard` its run with the moment of its launch while nobody heard it answer.
    fn write(&self, id: &str, new: NewRecord, unheard: Option<(i64, f64)>) {
        let mut record = Map::new();
        record.insert("id".to_string(), json!(id));
        record.insert("port".to_string(), json!(new.port));
        record.insert("kind".to_string(), json!(new.kind));
        record.insert("pid".to_string(), json!(new.pid));
        record.insert("marker".to_string(), json!(Coerce::first_letters(&new.marker, Self::MARKER_LETTERS)));
        let config: Map<String, Value> = new.config.into_iter().filter(|(key, _)| key != "cmd").collect();
        record.insert("cfg".to_string(), Value::Object(config));
        record.insert("log".to_string(), json!(new.log));
        record.insert("cacheModels".to_string(), json!(new.cache_models));
        record.insert(
            "healthPath".to_string(),
            json!(if new.health_path.is_empty() { "/health" } else { new.health_path.as_str() }),
        );
        if new.health_unsaid {
            record.insert(Self::HEALTH_UNSAID.to_string(), json!(true));
        }
        record.insert("startedAt".to_string(), json!(self.clock.epoch() as i64));
        if let Some(launch) = new.launch.filter(|launch| Coerce::truthy(Some(launch))) {
            record.insert("launch".to_string(), launch);
        }
        if !new.name.is_empty() {
            record.insert("name".to_string(), json!(new.name));
        }
        if new.ram_mib != 0 {
            record.insert("ramMiB".to_string(), json!(new.ram_mib));
        }
        // The need is written where it says more than the promise does: a record of none is the promise alone, which is the rule
        // of every record this release did not write (issue #189).
        if new.ram_need.keeps_parts() {
            record.insert("ramNeed".to_string(), new.ram_need.to_json());
        }
        if let Some(run) = unheard {
            Self::waited_for(&mut record, run);
        }
        self.state.change(|doc| {
            let cells = doc.entry(Self::KEY.to_string()).or_insert_with(|| json!({}));
            if let Value::Object(cells) = cells {
                cells.insert(id.to_string(), Value::Object(record));
            }
        });
    }

    /// Lets one go.
    pub fn forget(&self, id: &str) {
        if !self.get(id).is_empty() {
            self.state.change(|doc| doc.get_mut(Self::KEY).and_then(Value::as_object_mut).and_then(|cells| cells.remove(id)));
        }
    }

    /// All of them: (key, record).
    pub fn items(&self) -> Vec<(String, Value)> {
        self.state.read(|doc| {
            doc.get(Self::KEY)
                .and_then(Value::as_object)
                .map_or_else(Vec::new, |cells| cells.iter().map(|(key, record)| (key.clone(), record.clone())).collect())
        })
    }

    /// Where a run is asked its health, from what its start named (`healthPath`): an address typed without its «/» gets it, none is `/health`.
    pub(super) fn health_path(said: Option<&Value>) -> String {
        let said = if Coerce::truthy(said) { Coerce::stripped(said) } else { String::new() };
        match said.as_str() {
            "" => "/health".to_string(),
            path if path.starts_with('/') => said,
            path => format!("/{path}"),
        }
    }

    /// The port a record says its run holds; `None` for a record that says none.
    pub fn port_of(record: &Map<String, Value>) -> Option<i64> {
        record.get("port").and_then(Value::as_i64).filter(|port| *port > 0)
    }

    /// The ports the records of every other cell than `id` say their runs hold: what a lease leaves alone, a cell that may still run.
    pub fn ports_besides(&self, id: &str) -> BTreeSet<i64> {
        let records = self.items();
        let others = records.iter().filter(|(key, _)| key != id);
        others.filter_map(|(_, record)| record.as_object().and_then(Self::port_of)).collect()
    }

    /// The record of the cell `id`; empty when there is none.
    pub fn get(&self, id: &str) -> Map<String, Value> {
        self.state.read(|doc| {
            doc.get(Self::KEY)
                .and_then(|cells| cells.get(id))
                .and_then(Value::as_object)
                .cloned()
                // absent-ok: the empty record is how the callers read "none".
                .unwrap_or_default()
        })
    }

    /// The record's process was found again under another pid.
    pub fn repoint(&self, id: &str, pid: i64) {
        self.state.change(|doc| {
            if let Some(record) = Self::record_in(doc, id) {
                record.insert("pid".to_string(), json!(pid));
            }
        });
    }

    /// The record of a cell this scout started and has none of: what the machine says of its process, its command line, the port its mark says, when it started, the log it was given by name, and
    /// nothing more: the controller sends the rest with the next start.
    pub fn found(
        &self,
        id: &str,
        pid: i64,
        llama: &LlamaServers,
        logs: &CellLogs,
        processes: &HostProcesses,
    ) -> Map<String, Value> {
        let line = processes.command_line(pid);
        let llama = llama.runs(&line);
        let log = logs.named(if llama { CellLogs::LLAMA } else { CellLogs::COMMAND }, id);
        let port = processes.port_said(pid);
        let mut config = Map::new();
        config.insert("port".to_string(), json!(port));
        self.add(
            id,
            NewRecord {
                kind: if llama { "llama" } else { "command" },
                port,
                pid,
                marker: line,
                config,
                log: if log.exists() { log.display().to_string() } else { String::new() },
                ..NewRecord::default()
            },
        );
        let started = processes.started_at(pid);
        if started != 0 {
            self.state.change(|doc| {
                if let Some(record) = Self::record_in(doc, id) {
                    record.insert("startedAt".to_string(), json!(started));
                }
            });
        }
        self.get(id)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::{CellRecords, NewRecord};
    use crate::state::ScoutState;
    use crate::tests::{HandClock, TestFolder};
    use rules::MemoryNeed;
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn a_health_address_belongs_to_one_process() {
        let folder = TestFolder::new("records-health");
        let records =
            CellRecords::new(Arc::new(ScoutState::load(&folder.path.join("state.json"), 0)), HandClock::at(1_700_000_000));
        records.add("c1", NewRecord { kind: "command", pid: 41, health_path: "/original".to_string(), ..NewRecord::default() });
        assert_eq!(records.run_health("c1", 41).as_deref(), Some("/original"));
        assert_eq!(records.run_health("c1", 42), None);
    }

    /// A need whose parts are all weighed, the way a start of this release carries it.
    fn measured() -> MemoryNeed {
        MemoryNeed {
            weights_mib: 47104.,
            kv_mib: Some(10240.),
            buffers_mib: Some(1728.),
            draft_mib: Some(0.),
            experts_mib: Some(0.),
            placed: false,
            cache_mib: Some(0.),
        }
    }

    /// A health check started before a restart must not clear the new process's load (#772).
    #[test]
    fn only_the_process_asked_can_end_its_load() {
        let folder = TestFolder::new("records-answered");
        let records =
            CellRecords::new(Arc::new(ScoutState::load(&folder.path.join("state.json"), 0)), HandClock::at(1_700_000_000));
        let launched = |pid| records.write("c1", NewRecord { pid, ..NewRecord::default() }, Some((pid, 10.0)));
        launched(1);
        let answer = || records.answered("c1", 1);
        launched(2);
        answer();
        assert_eq!(CellRecords::unanswered(&records.get("c1"), 2), Some(10.0));
        records.answered("c1", 2);
        assert_eq!(CellRecords::unanswered(&records.get("c1"), 2), None);
    }

    /// Issue #189: the scope of a restart is sized by what the start will hold, so a record keeps the need beside the promise — and
    /// keeps no `ramNeed` at all when the need says nothing more, which is how every record of an older scout reads.
    #[test]
    fn a_record_keeps_the_need_that_says_more_than_its_promise_and_no_other() {
        let folder = TestFolder::new("records-need");
        let records =
            CellRecords::new(Arc::new(ScoutState::load(&folder.path.join("state.json"), 0)), HandClock::at(1_700_000_000));
        records.add("c1", NewRecord { kind: "llama", pid: 1, ram_mib: 47104, ..NewRecord::default() });
        let said = records.get("c1");
        assert_eq!(
            said.get("ramMiB"),
            Some(&json!(47104)),
            "the promise is kept as it was: the ledger refuses other starts by it"
        );
        assert!(
            !said.contains_key("ramNeed"),
            "negative: a need of weights alone is the promise again, and is not drawn as a figure"
        );

        records.add("c2", NewRecord { kind: "llama", pid: 2, ram_mib: 47104, ram_need: measured(), ..NewRecord::default() });
        let said = records.get("c2");
        assert_eq!(said["ramNeed"]["totalMiB"], 59072, "the parts the start carried, and their sum");
        assert_eq!(
            MemoryNeed::carried(said.get("ramNeed"), 47104.),
            measured(),
            "and a restart reads back the same need the start sent, so the scope is sized as it was at the first start"
        );
        assert_eq!(MemoryNeed::carried(None, 47104.).weights_mib, 47104.);
        assert!(
            !MemoryNeed::carried(None, 47104.).measured(),
            "a record of no need is the promise alone, as an older scout wrote it"
        );
    }
}
