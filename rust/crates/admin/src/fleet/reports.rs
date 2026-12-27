//! What a scout says about its machine, and the machines as the board reads them: the reports.

use super::deleted_runs::DeletedRuns;
use super::launch_files::LaunchFiles;
use super::load_failures::LoadFailures;
use super::machine_models::MachineModels;
use super::machine_rows::MachineRows;
use super::machine_runs::MachineRuns;
use super::model_cache::ModelCacheFacts;
use super::on_demand::absence::CardGaps;
use super::remote_cells::RemoteCells;
use super::scout::ScoutCall;
use super::scout_follow::ScoutFollow;
use super::server_cells::{AssemblyRuns, KeptCells, PeakKeep, RunEngine, RunMeasure, ServerCells, VariantRun};
use crate::app::App;
use crate::domain::assembly::AssemblyFields;
use crate::domain::driver_outlook::DriverOutlook;
use crate::domain::engine::EngineReport;
use crate::domain::host::HostRecord;
use crate::domain::installed_engines::InstalledEngines;
use crate::fleet::machine_settings::MachineSettings;
use crate::models::fits::ModelFits;
use crate::models::model_list::ModelList;
use crate::proxies::config::ProxiesConfig;
use crate::store::admin::AdminStore;
use crate::store::topology::Topology;
use plumbing::log::Log;
use rules::{AppError, CellId, Coerce};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod cards_read;
mod expert_cells;
mod mapped_files;
mod record;
pub use cards_read::CardsRead;
use expert_cells::ExpertCells;
use mapped_files::MappedFiles;
pub use record::HostReport;
use record::ReportedModel;

mod proxy_meta;

/// The routers' outputs follow what a machine's cells do, with no board open (1.3.647).
pub struct CellsFollow;

impl CellsFollow {
    /// Each cell a report names: its name, the port its run holds ("" for none), whether it runs, its phase. A cell that starts again on
    /// another port changes the machine's outputs (`copyPorts`), so the port counts as well.
    fn phases(record: &Value) -> Vec<(String, String, bool, String)> {
        let single;
        let nodes: &[Value] = match record.get("llamaNodes").and_then(Value::as_array) {
            Some(nodes) => nodes,
            None => {
                single = [record.get("llamaNode").cloned().unwrap_or(Value::Null)];
                &single
            }
        };
        let mut said: Vec<(String, String, bool, String)> = nodes
            .iter()
            .filter(|node| node.is_object())
            .map(|node| {
                // absent-ok: a node that names no cell, by name or port, compares as one of none.
                let cell = ServerCells::node_cell(node).unwrap_or_default();
                let port = node
                    .get("port")
                    .filter(|port| Coerce::truthy(Some(*port)))
                    .map_or_else(String::new, |port| Coerce::str_of(Some(port)));
                (cell, port, Coerce::truthy(node.get("running")), Coerce::text(node.get("phase")))
            })
            .collect();
        said.sort();
        said
    }

    fn models(record: &Value) -> Option<Vec<ReportedModel>> {
        let models = record.get("entryModels")?.as_array()?;
        let mut said: Vec<ReportedModel> = models
            .iter()
            .filter(|model| model.is_object())
            .map(|model| {
                let copies = model.get("copies").and_then(Value::as_array).into_iter().flatten().filter(|copy| copy.is_object());
                let mut copies: Vec<(String, i64, String)> = copies
                    .map(|copy| {
                        // absent-ok: a copy that names no cell, or holds no port, compares as one of none.
                        let cell = ServerCells::node_cell(copy).unwrap_or_default();
                        (cell, Coerce::whole(copy.get("port")), Coerce::text(copy.get("state")))
                    })
                    .collect();
                copies.sort();
                (Coerce::text(model.get("id")), Coerce::text(model.get("state")), copies)
            })
            .collect();
        said.sort();
        Some(said)
    }

    /// A report replaced `previous`: whether what its cells do changed.
    pub fn changed(previous: &Value, report: &Value) -> bool {
        Self::phases(previous) != Self::phases(report) || Self::models(previous) != Self::models(report)
    }
}

/// What the board reads of the fleet.
pub struct FleetReads<'app> {
    app: &'app App,
}

impl<'app> FleetReads<'app> {
    /// How long a machine is waited for, in seconds, when it is asked what it says of itself.
    const STATE_TIMEOUT: u64 = 2;

    /// The reads of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// A heartbeat can be in flight for five seconds (scout Heartbeat::TIMEOUT) when a stop pulls a newer state (#772).
    /// Compare only times from that machine. After the flight window accept a clock set back, and never guess at equal or absent times.
    /// A record kept in the time ahead (an age below zero) says that the controller's own clock was set back: nothing is late by it.
    fn late(before: &Value, report: &Value, now: i64) -> bool {
        const FLIGHT: i64 = 5;
        let older = CardsRead::said_at(before).zip(CardsRead::said_at(report)).is_some_and(|(last, said)| said < last);
        older && HostRecord::liveness(before, now, FLIGHT).1.is_some_and(|age| (0..=FLIGHT).contains(&age))
    }

    /// Whether the controller holds this machine and, if its report is late, the newer answer to keep.
    fn prepare(&self, id: &str, report: &mut Value, now: i64) -> (bool, Option<Value>) {
        self.app.admin.read(|doc| {
            let Some(before) = doc.get("topology").and_then(|topology| topology.get("hosts")?.get(id)) else {
                return (false, None);
            };
            if Self::late(before, report, now) {
                return (true, Some(before.clone()));
            }
            // Say the same start before the journal reads it. A late report of a young run could name another run (#781).
            HostReport::steady(before, report);
            (true, None)
        })
    }

    fn measurement_fields(&self, id: &str) -> Option<AssemblyFields<'_>> {
        // The table is the program's own text: one that does not read is its defect, said with every report it costs a measurement.
        AssemblyFields::read(&self.app.runners)
            .inspect_err(|error| Log::line(&format!("[runs] {id}: no run measured: {}", error.message)))
            .ok()
    }

    /// Stores what a scout says about its machine; `None` for a machine this controller does not hold when `only_known`. In memory: the
    /// file takes the report with the writer's next pass only when it changed what the machine is — a machine first heard of, a cell
    /// that started, a setting — and never for its figures alone (`HostFigures`), which the next report brings again within seconds. A run
    /// it no longer names, or names first, goes to the record of runs (`MachineRuns`, #737) and is kept in its cell's slot as that record says it
    /// (`AssemblyRuns`, issue #158); what a run took to get ready is kept in the slot too (`RunMeasure`, issue #301); a start that failed loading
    /// its model file, and what lifts it, in the memory of the loads (`LoadFailures`, issue #155) — read against the library's rows as last
    /// listed and the version each engine runs as on the machine (#383).
    pub fn record(&self, payload: &Value, only_known: bool) -> Result<Option<Value>, AppError> {
        let received = self.app.now();
        let now = received.trunc() as i64;
        let mut report = HostReport::of(payload, now)?;
        let id = Coerce::text(report.get("id"));
        let (known, late) = self.prepare(&id, &mut report, now);
        if late.is_some() || (only_known && !known) {
            return Ok(late);
        }
        let rows = ModelList::of(self.app).last();
        let loads = LoadFailures::new(&self.app.runners, rows.as_deref().map(Vec::as_slice), now);
        // Before the document takes the report, and not under its lock: the record of runs has one of its own.
        let followed = MachineRuns::of(self.app, now).follow(&id, &report)?;
        let fields = self.measurement_fields(&id);
        let held = self.app.admin.change(|doc| {
            // The pull may have landed while the journal was being written. Check again before replacing the board.
            if let Some(newer) = Topology::of(doc).hosts().get(&id).filter(|old| Self::late(old, &report, now)) {
                return Err(Some(newer.clone()));
            }
            super::cell_outputs::CellOutputs::discard_late_copies(doc, &id, &mut report);
            let mut topology = Topology::of(doc);
            let hosts = topology.hosts();
            if only_known && !hosts.contains_key(&id) {
                return Err(None);
            }
            let previous = hosts.get(&id).cloned().unwrap_or_else(|| json!({}));
            if let Some(first) = previous.get("firstSeen").filter(|first| Coerce::truthy(Some(*first))) {
                Coerce::put(&mut report, "firstSeen", first.clone());
            }
            MachineRuns::say_starts(&mut report, &followed);
            // Which of the runs it names are a check's, with other passes than their builds' (#778). Nothing is kept of those as of the builds' own.
            VariantRun::follow(&mut topology, &id, (&previous, &mut report), (payload, now));
            let (before, own) = (VariantRun::apart(&previous), VariantRun::apart(&report));
            self.app.on_demand.heard(&id, &report, now);
            let stored = CardGaps::record(doc, &id, &report, payload, received);
            let mut topology = Topology::of(doc);
            topology.hosts().insert(id.clone(), stored);
            MachineSettings::remember(&mut topology, &id, &report);
            AssemblyRuns::follow(&mut topology, &id, (&before, &own), (now, self.app.paths.host_report_ttl), &followed.ended);
            // What each run goes on (#760), kept before whatever is kept of a run reads it.
            RunEngine::follow(doc, &self.app.runners, fields.as_ref(), &id, (&previous, &report), now);
            let mut topology = Topology::of(doc);
            // The runs that got ready first in this report, read before their measurement keeps them: the marks of their models (#720).
            let fresh = RunMeasure::fresh(&mut topology, &id, &own);
            if let Some(fields) = &fields {
                RunMeasure::follow(&mut topology, fields, &id, &own);
                PeakKeep::follow(&mut topology, fields, &id, &own);
            }
            // The memory of the loads reads the versions chosen for the machine and the engines added by link beside the topology.
            loads.follow(doc, &id, &before, &own);
            ModelFits::followed(doc, &self.app.runners, &fresh);
            Ok(previous)
        });
        let previous = match held {
            Ok(previous) => previous,
            Err(kept) => return Ok(kept),
        };
        self.told(&id, payload, &previous, &report);
        Ok(Some(report))
    }

    /// Whoever goes by a machine's report hears it, once the document holds it and its lock is gone.
    fn told(&self, id: &str, payload: &Value, previous: &Value, report: &Value) {
        if CellsFollow::changed(previous, report)
            && let Some(app) = self.app.shared()
        {
            crate::topology::RouterOutputs::follow_soon(&app);
        }
        if let Err(error) = MachineRows::of(self.app).heard(previous, report, &self.hosts()) {
            Log::line(&format!("[machine-rows] {id}: the pools' rows were not moved to its models: {}", error.message));
        }
        if let Err(error) = KeptCells::of(self.app).adopt_after(id, payload.get("autostartRequests"), Some(previous)) {
            Log::line(&format!("[cells] {id}: the cells its scout keeps were not read: {}", error.message));
        }
        ScoutFollow::heard(self.app, id, report);
        DeletedRuns::heard(self.app, id, report);
    }

    /// Fresh state pulled from each machine's scout between its heartbeats.
    pub fn refresh_from_scouts(app: &App) {
        let reads = FleetReads::of(app);
        let hosts: Vec<String> = app.admin.change(|doc| Topology::of(doc).hosts().keys().cloned().collect());
        for id in hosts {
            // A scout that does not answer, or sends something unreadable, waits for its next beat.
            drop(reads.pull(&id));
        }
    }

    /// The state of machine `host_id` pulled from its scout now and kept as its report, as the tick of a watched board pulls it: after a
    /// change its scout confirmed, the controller goes by the machine's word at once, not at its next beat a minute away (issue #459, a
    /// stop: `ScoutStart::stop`). Why it was not, in words: the record stays as it was, and the machine's next report says the rest.
    pub fn pull(&self, host_id: &str) -> Result<(), String> {
        ScoutCall::of_host(self.app, host_id).and_then(|call| self.said(&call)).map(drop).map_err(|why| why.message)
    }

    /// Keep only the report of the intended machine. Even a pre-header scout names itself in its state.
    pub(super) fn said(&self, call: &ScoutCall<'_>) -> Result<Value, AppError> {
        let state = call.state(Self::STATE_TIMEOUT)?;
        if !state.is_object() || Coerce::stripped(state.get("controllerUrl")).is_empty() {
            return Err(AppError::new("its scout's state names no controller"));
        }
        let said = HostReport::of_state(&state, call.agent_url(), self.app.now_whole());
        match self.record(&said, true)? {
            Some(_) => Ok(said),
            None => Err(AppError::new("its scout says a machine this controller does not hold")),
        }
    }

    /// The same where nothing hangs on it (`after`: «the stop», «the start»): that the machine did not answer is said in the journal.
    pub fn pull_after(&self, host_id: &str, after: &str) {
        if let Err(why) = self.pull(host_id) {
            Log::line(&format!("[reports] {host_id}: not read after {after}: {why} — its next report says it"));
        }
    }

    /// The operator's client records as the board reads them.
    pub fn clients(&self) -> Vec<Value> {
        let (clients, aliases, agent_aliases) = self.app.admin.change(|doc| {
            let store = AdminStore::topology(doc);
            let named = |store: &mut Map<String, Value>, key: &str| {
                // absent-ok: a section that is not a table holds nothing yet.
                store.entry(key.to_string()).or_insert_with(|| json!({})).as_object().cloned().unwrap_or_default()
            };
            let aliases = named(store, "clientAliases");
            let agents = named(store, "agentAliases");
            // absent-ok: a section that is not a table holds nothing yet.
            (store.get("clients").and_then(Value::as_object).cloned().unwrap_or_default(), aliases, agents)
        });
        let mut rows: Vec<Value> = Vec::new();
        for client in clients.values() {
            let mut row = client.clone();
            if Coerce::truthy(row.get("agents")) {
                let id = Coerce::str_of(row.get("id"));
                let agents: Vec<Value> = row
                    .get("agents")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|agent| agent.is_object())
                    .map(|agent| {
                        let mut shown = agent.clone();
                        let alias = agent_aliases
                            .get(&format!("{id}::{}", Coerce::str_of(agent.get("id"))))
                            .filter(|alias| Coerce::truthy(Some(*alias)));
                        if let Some(alias) = alias {
                            Coerce::put(&mut shown, "reportedName", agent.get("name").cloned().unwrap_or(Value::Null));
                            Coerce::put(&mut shown, "name", alias.clone());
                        }
                        shown
                    })
                    .collect();
                Coerce::put(&mut row, "agents", Value::Array(agents));
            }
            rows.push(HostRecord::aliased(row, &aliases));
        }
        rows.sort_by_key(|row| {
            let name = Coerce::text(row.get("name"));
            if name.is_empty() { Coerce::text(row.get("id")) } else { name }
        });
        rows
    }

    /// Machines with a scout as the board reads them.
    pub fn hosts(&self) -> Vec<Value> {
        let now = self.app.now_whole();
        let (hosts, aliases) = self.app.admin.read(Topology::hosts_and_aliases);
        let mut rows: Vec<Value> = hosts
            .values()
            .map(|host| {
                let mut row = HostRecord::aliased(host.clone(), &aliases);
                // Whether its scout answers; how long ago it last did is the page's to count from `lastSeen` (issue #85: an age moved the
                // board's picture every second).
                let (state, _) = HostRecord::liveness(&row, now, self.app.paths.host_report_ttl);
                Coerce::put(&mut row, "state", json!(state));
                row
            })
            .collect();
        rows.sort_by_key(HostRecord::board_order);
        rows
    }

    /// The machines as the bar of every page lists them, in the board's order.
    pub fn machines(&self) -> Vec<Value> {
        self.hosts().iter().map(HostRecord::brief).collect()
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    /// What the file says of the machine: what a restart starts from.
    fn on_disk(app: &App) -> Value {
        let doc: Value = serde_json::from_slice(&std::fs::read(app.admin.store().path()).unwrap()).unwrap();
        doc["topology"]["hosts"]["box"].clone()
    }

    /// A report of the machine `box`: the processor's load, the folder of its cache, the phase of its one cell.
    fn report(load: f64, dir: &str, phase: &str) -> Value {
        json!({
            "host": {"id": "box", "name": "Box"},
            "cpu": {"loadPct": load, "ncpu": 8},
            "gpus": [{"index": 0, "name": "RTX", "memoryTotalMiB": 24576, "memoryUsedMiB": load * 100.0, "temperatureC": 40.0 + load}],
            "temperatures": [{"sensor": "k10temp@0000:00:18.3", "part": "processor", "tempC": 50.0 + load}],
            "llamaNodes": [{"id": "c22004", "running": phase == "running", "phase": phase, "genTps": load}],
            "modelCache": {"keep": 1, "dir": dir, "dirChosen": true},
        })
    }

    /// #772: a heartbeat sent before the stop arrives after the state requested at its confirmation.
    #[test]
    fn a_late_heartbeat_cannot_restart_a_stopped_cell() {
        let folder = crate::tests::TestFolder::new("reports-stop");
        let clock = crate::tests::HandClock::at(1_000);
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], clock.clone());
        let reads = FleetReads::of(&app);
        let at = |phase: &str, when: i64| {
            let mut said = report(1.0, "/a", phase);
            said["time"] = json!(when);
            said["gpusReadAt"] = json!(when);
            said
        };
        let running = at("running", 500);
        reads.record(&running, false).unwrap();
        let stopped = HostReport::of_state(&at("idle", 503), "http://a:1", 1_000);
        let kept = reads.record(&stopped, true).unwrap().unwrap();
        clock.pass(3);
        assert_eq!(reads.record(&running, false).unwrap().unwrap(), kept);
        assert_eq!(app.admin.read(|doc| doc["topology"]["hosts"]["box"].clone()), kept);
        let phase = |said: Value| reads.record(&said, true).unwrap().unwrap()["llamaNodes"][0]["phase"].clone();
        assert_eq!(phase(at("running", 503)), "running", "a real start within the same second");
        assert_eq!(phase(at("idle", 504)), "idle");
        clock.pass(6);
        assert_eq!(phase(at("running", 100)), "running", "the scout clock moved back");
        assert_eq!(phase(report(1.0, "/a", "idle")), "idle", "an old scout reports no clock");
        assert_eq!(phase(at("running", 110)), "running");
        clock.put(-3_600);
        assert_eq!(
            phase(at("idle", 110 - 3_600 + 1)),
            "idle",
            "the clocks of the machine and of the controller moved back an hour"
        );
    }

    /// #772: a report is late only while it may have been on its way when the newer one was kept, five seconds at the most. A record kept in the time ahead says
    /// that the controller's clock was set back: with the machine's set back too each of its reports looks older, and the board stood still for that long.
    #[test]
    fn a_report_is_late_only_while_it_may_have_been_on_its_way() {
        for (age, last, said, late, why) in [
            (0, Some(503), Some(500), true, "the newer one was kept in this very second"),
            (5, Some(503), Some(500), true, "a heartbeat waits as long"),
            (6, Some(503), Some(500), false, "none waits longer: the machine's clock was set back"),
            (-1, Some(503), Some(500), false, "kept a second ahead: the controller's clock was set back"),
            (-3600, Some(4_100), Some(500), false, "both clocks were set back an hour"),
            (0, Some(500), Some(500), false, "the same second is no order"),
            (0, Some(500), Some(503), false, "a newer one"),
            (0, None, Some(500), false, "a scout of before, which said no moment"),
            (0, Some(503), None, false, "and one that says none now"),
        ] {
            let record = json!({"lastSeen": 10_000 - age, "time": last});
            assert_eq!(FleetReads::late(&record, &json!({"time": said}), 10_000), late, "{why}");
        }
        assert!(
            !FleetReads::late(&json!({"time": 503}), &json!({"time": 500}), 10_000),
            "a record of the file, not heard since the start"
        );
    }

    #[test]
    fn a_run_reports_its_own_health_address_even_when_it_has_none() {
        for path in ["/old", ""] {
            assert_eq!(HostReport::node(&json!({"healthPath": path}))["healthPath"], path);
        }
        assert!(HostReport::node(&json!({})).get("healthPath").is_none());
    }

    /// Issue #735: the board's read of the machines took the document as a change. Every reading then marked it changed, and its writer
    /// copied and printed the whole document, 1.4 MB on the NAS, every 5 s under the lock every request waits for.
    #[test]
    fn the_board_s_read_of_the_machines_changes_nothing() {
        let folder = crate::tests::TestFolder::new("reports-hosts-read");
        let app = crate::tests::TestApp::over(&folder.path, &[]);
        let reads = FleetReads::of(&app);
        reads.record(&json!({"host": {"id": "box", "name": "Box"}, "llamaNodes": []}), false).unwrap();
        app.admin.save().unwrap();
        assert!(!app.admin.waiting(), "negative: once saved, no change waits");
        let hosts = reads.hosts();
        assert_eq!(hosts.iter().map(|host| Coerce::text(host.get("name"))).collect::<Vec<_>>(), ["Box"], "the machine is read");
        assert!(!app.admin.waiting(), "and the read left the document as it was");
    }

    #[test]
    fn a_report_goes_to_the_file_only_when_it_changes_what_the_machine_is() {
        let folder = crate::tests::TestFolder::new("reports-what-it-is");
        let clock = crate::tests::HandClock::at(1_000);
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], clock.clone());
        let reads = FleetReads::of(&app);
        app.admin.save_if_touched();
        reads.record(&report(1.0, "/a", "idle"), false).unwrap();
        assert!(app.admin.waiting(), "a report changes the document in memory at once");
        // What a machine's first report starts in the background — the routers' outputs follow its cells — here and now: its first reading
        // of the document makes the sections it reads, once, and that is no figure.
        crate::topology::RouterOutputs::follow(&app);
        assert!(app.admin.save_if_touched(), "a machine first heard of goes to the file with the writer's next pass");
        let kept = on_disk(&app);
        assert_eq!((kept["name"].clone(), kept.get("lastSeen"), kept["cpu"].clone()), (json!("Box"), None, json!({"ncpu": 8})));
        let before = std::fs::read(app.admin.store().path()).unwrap();
        for load in [7.5, 93.0, 2.0] {
            clock.pass(10);
            reads.record(&report(load, "/a", "idle"), false).unwrap();
            assert!(!app.admin.save_if_touched(), "negative: a report of new figures alone writes nothing");
        }
        assert_eq!(std::fs::read(app.admin.store().path()).unwrap(), before, "the file is as it was");
        let live = app.admin.read(|doc| Value::Object(doc.clone())["topology"]["hosts"]["box"]["lastSeen"].clone());
        assert_eq!(live, json!(1_030), "and the figures are live in memory");
        clock.pass(10);
        reads.record(&report(2.0, "/a", "running"), false).unwrap();
        assert!(app.admin.save_if_touched(), "a cell that started changes what runs on the machine");
        assert_eq!(on_disk(&app)["llamaNodes"][0]["phase"], "running");
        clock.pass(10);
        reads.record(&report(3.0, "/b", "running"), false).unwrap();
        assert!(app.admin.save_if_touched(), "a change of the machine's settings");
        assert_eq!(on_disk(&app)["modelCache"]["dir"], "/b");
        let kept: Value = serde_json::from_slice(&std::fs::read(app.admin.store().path()).unwrap()).unwrap();
        assert_eq!(
            kept["topology"]["machineSettings"]["box"]["dir"], "/b",
            "and the copy kept to give back to a scout paired anew"
        );
    }

    #[test]
    fn a_machine_read_from_the_file_waits_for_its_report_and_keeps_what_it_is() {
        let folder = crate::tests::TestFolder::new("reports-restart");
        let clock = crate::tests::HandClock::at(1_000);
        let first = crate::tests::TestApp::with_clock(&folder.path, &[], clock.clone());
        FleetReads::of(&first).record(&report(5.0, "/a", "running"), false).unwrap();
        first.admin.save().unwrap();
        drop(first);
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], clock.clone());
        let reads = FleetReads::of(&app);
        let row = reads.hosts().into_iter().find(|row| row["id"] == "box").unwrap();
        assert_eq!((row["state"].clone(), row.get("lastSeen")), (json!("waiting"), None), "no report since the start");
        assert_eq!(HostRecord::brief(&row)["waiting"], true);
        assert_eq!(
            (row["cpu"].clone(), row["gpus"][0].get("memoryUsedMiB")),
            (json!({"ncpu": 8}), None),
            "negative: no figure stands for one"
        );
        assert_eq!((row["llamaNodes"][0]["phase"].clone(), row["modelCache"]["dir"].clone()), (json!("running"), json!("/a")));
        clock.pass(5);
        reads.record(&report(6.0, "/a", "running"), false).unwrap();
        let row = reads.hosts().into_iter().find(|row| row["id"] == "box").unwrap();
        assert_eq!((row["state"].clone(), row["cpu"]["loadPct"].clone()), (json!("online"), json!(6.0)), "its first report");
    }

    /// Issue #781: the first case is a report 59 s late, which a machine whose models hang may send.
    #[test]
    fn a_start_is_said_again_as_long_as_it_may_be_the_same() {
        let of = |pid: Value, start: i64| json!({"id": "c1", "pid": pid, "startedAt": start});
        for (was, is, apart, again, why) in [
            (json!(41), json!(41), 59, true, "the same process, less than a minute apart"),
            (json!(41), json!(41), -59, true, "or as much earlier: the report before was the late one"),
            (json!(41), json!(41), 60, false, "a minute apart: its number was given out again"),
            (json!(41), json!(41), -60, false, "a minute earlier: a clock was put right, no report was late"),
            (json!(41), json!(42), 1, false, "another process, however near its start"),
            (Value::Null, Value::Null, 2, true, "nobody names the process: the wobble of two clocks"),
            (Value::Null, Value::Null, 3, false, "nobody names the process, and past the wobble it is a restart"),
            (json!(0), json!(0), 3, false, "no process has the number 0"),
            (json!(41), Value::Null, 1, false, "one report names it and the other does not"),
        ] {
            let previous = json!({"llamaNodes": [of(was.clone(), 1_000)], "llamaNode": of(was, 1_000)});
            let start = 1_000 + apart;
            let mut report = json!({"llamaNodes": [of(is.clone(), start)], "llamaNode": of(is, start)});
            HostReport::steady(&previous, &mut report);
            let said = [&report["llamaNodes"][0], &report["llamaNode"]].map(|node| node["startedAt"].clone());
            let due = json!(if again { 1_000 } else { start });
            assert_eq!(said, [due.clone(), due], "{why}");
        }
    }

    #[test]
    fn a_pull_from_the_scouts_takes_only_a_machine_this_controller_holds() {
        // The start asks every scout at once (`refresh_from_scouts`, as the tick of a watched board does), and records what each says
        // with `only_known`.
        let folder = crate::tests::TestFolder::new("reports-only-known");
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(1_000));
        let reads = FleetReads::of(&app);
        assert!(reads.record(&report(1.0, "/a", "idle"), true).unwrap().is_none(), "negative: a machine not held is not taken");
        assert!(reads.hosts().is_empty());
        reads.record(&report(1.0, "/a", "idle"), false).unwrap();
        assert!(reads.record(&report(2.0, "/a", "idle"), true).unwrap().is_some(), "a machine held is");
    }

    /// Issue #772: of a command that only starts a machine names the first letters of its line in the place of a model.
    #[test]
    fn the_line_of_a_start_is_kept_without_its_keys() {
        let kept = |said: &str| {
            let report = json!({"host": {"id": "box"}, "llamaNodes": [{"id": "c1", "phase": "loading", "modelPath": said}]});
            HostReport::of(&report, 100).unwrap()["llamaNodes"][0]["modelPath"].clone()
        };
        assert_eq!(kept("HF_TOKEN=fake serve --api-key fake --port 1"), json!("HF_TOKEN=•••• serve --api-key •••• --port 1"));
        assert_eq!(kept("bash -c \"run --api-key fa"), json!("••••"), "cut in the middle, it is no line a shell would read");
        assert_eq!(kept("HF_TOKEN=fake"), json!("HF_TOKEN=••••"), "a line of one word");
        for path in ["maker/hf_long_name.gguf", "/srv/my models/a.gguf", ""] {
            assert_eq!(kept(path), json!(path), "negative: a file's path");
        }
    }

    #[test]
    fn a_report_is_cleaned_for_its_record() {
        let record = HostReport::of(
            &json!({
                "host": {"id": "box", "name": "Box", "ip": " 10.0.0.1 "},
                "gpus": [{"name": "RTX", "index": 0, "uuid": null}, {"index": 1}],
                "llamaNode": {"running": 1, "port": 5, "pids": [1, 2, "x"], "ctxMax": 0, "nCtx": 9,
                              "memory": {"chargeBytes": 45920743424_i64, "highBytes": "49392123904", "maxBytes": "max",
                                         "highEvents": 6642355, "stallMicros": 131265686, "oomKill": 7,
                                         "highSaid": "operator"}},
                "autostart": [5, "6", "x", 5],
                "agentUrl": "http://a:1",
            }),
            100,
        )
        .unwrap();
        assert_eq!(record["id"], "box");
        assert_eq!(record["ip"], "10.0.0.1");
        assert_eq!(record["gpus"], json!([{"index": "0", "name": "RTX"}]));
        assert_eq!(record["llamaNode"]["pids"], json!([2]));
        assert_eq!(record["llamaNode"]["ctxMax"], 9);
        assert_eq!(record["llamaNodes"][0]["port"], 5);
        // What the cell's scope says of memory is kept as figures the board weighs: a number, or none where the system says
        // none — `max` is no ceiling and no number — and nothing else the scout thought of adding (#183), except the one word
        // saying whose figure the soft ceiling is, which the board cannot draw from a number (#192).
        assert_eq!(
            record["llamaNode"]["memory"],
            json!({"chargeBytes": 45920743424_i64, "highBytes": 49392123904_i64, "maxBytes": null,
                   "highEvents": 6642355_i64, "stallMicros": 131265686_i64, "highSaid": "operator"}),
            "the charge and both ceilings, with the counters, and who wrote the soft one"
        );
        assert_eq!(record["autostart"], json!(["c5", "c6"]), "a scout of before said ports: they name the cells c<port>");
        assert_eq!(record["llamaNodes"][0]["id"], Value::Null, "and named no cell: its port does (ServerCells::node_cell)");
        assert_eq!(record["firstSeen"], 100);
        assert_eq!(record["entryModels"], Value::Null);
        assert_eq!(
            record.get("temperatures"),
            None,
            "a scout before 2.68.0 says no sensors: the record says none, not an empty list"
        );
        // A scout of 2.46 names its cells, and a cell that does not run holds no port.
        let named = HostReport::of(
            &json!({
                "host": {"id": "box"},
                "llamaNodes": [{"id": "c3f9a02b1", "running": true, "port": 22004}, {"id": "c22011", "port": null}, {"id": "C-1", "port": 7}],
                "autostart": ["c3f9a02b1", "c22011", "nobody's"],
            }),
            100,
        )
        .unwrap();
        let ids: Vec<&Value> = named["llamaNodes"].as_array().unwrap().iter().map(|node| &node["id"]).collect();
        assert_eq!(
            ids,
            [&json!("c3f9a02b1"), &json!("c22011"), &Value::Null],
            "negative: a word that is no cell's name is not kept as one"
        );
        assert_eq!(named["llamaNodes"][1]["port"], Value::Null);
        assert_eq!(named["autostart"], json!(["c22011", "c3f9a02b1"]));
    }

    #[test]
    fn a_machine_s_temperatures_are_kept_as_the_rule_reads_them() {
        let said = json!([
            {"sensor": "k10temp@0000:00:18.3", "part": "processor", "tempC": 70.6},
            {"sensor": "nvme@nvme0", "part": "disk", "tempC": 0},
            {"sensor": "fan@x", "part": "fan", "tempC": 40},
        ]);
        let record = HostReport::of(&json!({"host": {"id": "box"}, "temperatures": said}), 100).unwrap();
        assert_eq!(
            record["temperatures"],
            json!([{"sensor": "k10temp@0000:00:18.3", "part": "processor", "tempC": 70.6}, {"sensor": "nvme@nvme0", "part": "disk", "tempC": 0.0}]),
            "negative: a part the rule does not name is not kept; 0 °C is a reading, kept as said"
        );
        let mac = HostReport::of(&json!({"host": {"id": "mac"}, "temperatures": []}), 100).unwrap();
        assert_eq!(mac["temperatures"], json!([]), "a scout that read no sensor says so, and that stays");
        assert_eq!(
            mac.get("temperaturesUnread"),
            None,
            "a scout from before the word says no reason, and none is made up (#371)"
        );
        let why = |reason: Value, list: Value| {
            let record =
                HostReport::of(&json!({"host": {"id": "m"}, "temperatures": list, "temperaturesUnread": reason}), 100).unwrap();
            record.get("temperaturesUnread").cloned()
        };
        assert_eq!(
            why(json!("root-only"), json!([])),
            Some(json!("root-only")),
            "the scout's reason beside its empty list is kept"
        );
        assert_eq!(why(json!("cosmic-rays"), json!([])), None, "negative: a word the rule does not know is not kept");
        assert_eq!(why(json!("no-sensors"), said.clone()), None, "negative: a list that reads needs no reason");
        let state = json!({"host": {"id": "mac"}, "temperatures": [], "temperaturesUnread": "root-only"});
        let pulled = HostReport::of(&HostReport::of_state(&state, "http://a:1", 100), 100).unwrap();
        assert_eq!(pulled["temperaturesUnread"], "root-only", "a pull of the scout's state keeps the reason as its beat does");
        // A pull of the scout's state is stored as its beat is.
        let state = json!({"host": {"id": "box"}, "temperatures": [{"sensor": "gpu@0", "part": "card", "tempC": 52.0}]});
        let pulled = HostReport::of(&HostReport::of_state(&state, "http://a:1", 100), 100).unwrap();
        assert_eq!(pulled["temperatures"], json!([{"sensor": "gpu@0", "part": "card", "tempC": 52.0}]));
        let before = HostReport::of(&HostReport::of_state(&json!({"host": {"id": "old"}}), "http://a:1", 100), 100).unwrap();
        assert_eq!(before.get("temperatures"), None, "negative: an old scout's state says none");
    }

    #[test]
    fn disk_health_survives_both_reports_only_for_the_said_disk() {
        let drives = json!([{"name":"nvme0n1","model":"Test","serial":"DEMO-A","percent_used":17,
            "avail_spare":100,"spare_thresh":10,"media_errors":0,"num_err_log_entries":1,"unsafe_shutdowns":2,
            "hours":3,"temperature":317.0,"wctemp":355,"cctemp":358,"total_data_written":115735327232000_u64,
            "total_data_read":41647457792000_u64,"warnings":0},{"name":"nvme1n1","percent_used":28}]);
        let mut disk = json!({"device":"md127","mount":"/mnt/nvme","totalBytes":100,"freeBytes":20,"drives":drives});
        disk["drives"][1]["secret"] = json!("not a reading");
        disk["drives"][1]["hours"] = json!(-1);
        let state =
            json!({"host":{"id":"box"},"modelCache":{"keep":1,"disk":disk,"work":{"chosen":true,"dir":"/ssd","disk":disk}}});
        let folder = crate::tests::TestFolder::new("disk-health");
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(1000));
        for payload in [&state, &HostReport::of_state(&state, "http://a:1", 100)] {
            let record = HostReport::of(payload, 100).unwrap();
            assert_eq!(record["modelCache"]["disk"]["drives"], drives);
            assert_eq!(record["modelCache"]["work"]["disk"]["drives"], drives);
            let nodes = crate::topology::nodes::TopologyNodes::of(&app).rows(&json!({}), &[record]);
            assert_eq!(nodes[0]["modelCache"]["disk"]["drives"], drives);
        }
        disk.as_object_mut().unwrap().remove("drives");
        let old = HostReport::of(&json!({"host":{"id":"box"},"modelCache":{"keep":1,"disk":disk}}), 100).unwrap();
        assert_eq!(old["modelCache"]["disk"], disk);
    }

    #[test]
    fn a_cell_s_refusal_keeps_its_advice_and_a_runaway_one_is_still_bounded() {
        let words = format!(
            "model download failed: no room for {}.gguf (1/2): it takes 36.5 GB, more than the 10.0 GB the SSD cache may keep. Nothing was copied. Raise its limit on the machine's page (Disk → SSD cache), or stop a cell that uses it.",
            "q".repeat(60)
        );
        let kept = HostReport::node(&json!({"port": 5, "lastError": words}));
        assert_eq!(kept["lastError"], json!(words), "what to do comes after why, and stays");
        let long = HostReport::node(&json!({"port": 5, "lastError": "x".repeat(2000)}));
        assert_eq!(long["lastError"].as_str().map(|said| said.chars().count()), Some(500), "a log's tail is no refusal: bounded");
    }

    /// Issue #751: what holds a card is known only once it is loaded, so the group's rule asks which run still loads.
    #[test]
    fn a_run_that_loads_is_kept_as_one() {
        let run = |loading: Value| {
            HostReport::node(&json!({"id": "c3f9a02b1", "running": true, "phase": "running", "pid": 77, "loading": loading}))
        };
        assert_eq!(run(json!(true))["loading"], json!(true));
        for other in [json!(false), json!("yes"), Value::Null] {
            assert_eq!(
                run(other.clone()).get("loading"),
                None,
                "negative: {other} is no load, and the record keeps the shape it had"
            );
        }
    }

    /// Issue #751: when the machine read its cards, by its own clock, whichever way it said it — its beat, or its state asked by us. And beside it
    /// the moment of the report itself, by that clock (#755).
    #[test]
    fn the_moment_the_cards_were_read_survives_both_reports() {
        let said = json!({"host": {"id": "box"}, "gpusReadAt": 1_790_000_007_i64, "time": 1_790_000_008_i64});
        for payload in [&said, &HostReport::of_state(&said, "http://a:1", 100)] {
            let record = HostReport::of(payload, 100).unwrap();
            assert_eq!((&record["gpusReadAt"], &record["time"]), (&json!(1_790_000_007_i64), &json!(1_790_000_008_i64)));
        }
        let old = json!({"host": {"id": "box"}, "time": 1_790_000_008_i64});
        for payload in [&old, &HostReport::of_state(&old, "http://a:1", 100)] {
            let record = HostReport::of(payload, 100).unwrap();
            for moment in ["gpusReadAt", "time"] {
                assert_eq!(
                    record.get(moment),
                    None,
                    "negative: an old scout's word names no moment to weigh by, and its record none"
                );
            }
        }
    }

    #[test]
    fn a_suspect_build_is_said_only_when_it_is_one() {
        assert_eq!(HostReport::suspect(None), Value::Null);
        assert_eq!(HostReport::suspect(Some(&json!({"suspect": false}))), json!({"suspect": false}));
        let said = HostReport::suspect(Some(&json!({"suspect": true, "crashes15m": 3, "restoreCandidate": {"id": "a", "x": 1}})));
        assert_eq!(said["crashes15m"], 3);
        assert_eq!(said["restoreCandidate"], json!({"id": "a"}));
    }

    #[test]
    fn what_a_machine_s_cells_do_is_compared_without_order() {
        let a = json!({"llamaNodes": [{"port": 1, "running": true, "phase": "x"}, {"port": 2}], "entryModels": [{"id": "m", "state": "s", "copies": [{"port": 2, "state": "r"}]}]});
        let b = json!({"llamaNodes": [{"port": 2}, {"port": 1, "running": true, "phase": "x"}], "entryModels": [{"id": "m", "state": "s", "copies": [{"port": 2, "state": "r"}]}]});
        assert!(!CellsFollow::changed(&a, &b));
        let c = json!({"llamaNodes": [{"port": 2}, {"port": 1, "running": false, "phase": "x"}], "entryModels": [{"id": "m", "state": "s", "copies": [{"port": 2, "state": "r"}]}]});
        assert!(CellsFollow::changed(&a, &c));
        // A cell by its name: the same cell started again on another port changes what the machine's model reaches.
        let ran = |port: i64| json!({"llamaNodes": [{"id": "c3f9a02b1", "port": port, "running": true, "phase": "running"}], "entryModels": [{"id": "m", "state": "running", "copies": [{"id": "c3f9a02b1", "port": port, "state": "running"}]}]});
        assert!(!CellsFollow::changed(&ran(22001), &ran(22001)));
        assert!(CellsFollow::changed(&ran(22001), &ran(22002)), "negative: a new port of the same cell is a change");
    }

    #[test]
    fn a_port_said_twice_is_contested() {
        let assignments = json!({"h": {"assignments": [
            {"agentId": "a", "routes": [{"proxyId": "skynet:proxy:5", "role": "primary"}, {"proxyId": "skynet:proxy:6", "modelName": " m "}]},
            {"agentId": "b", "routes": [{"proxyId": "skynet:proxy:5"}, {"proxyId": "other:1"}]},
        ]}});
        let clients = json!({"h": {"name": "Host", "agents": [{"id": "a", "name": "A"}]}});
        let (meta, contested) = FleetReads::port_meta(assignments.as_object().unwrap(), clients.as_object().unwrap());
        assert_eq!(contested, [5].into());
        assert_eq!(meta[&6]["modelName"], "m");
        assert_eq!(meta[&6]["name"], "Host");
    }
}
