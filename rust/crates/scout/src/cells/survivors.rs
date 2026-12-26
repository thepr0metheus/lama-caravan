//! What outlives a scout's restart: cells re-attached by their mark, their marker or their port, and the strays reaped.

use crate::cells::Cells;
use crate::cells::records::CellRecords;
use crate::cells::watchdog::{CrashNote, ProcessEnd};
use crate::log::Log;
use crate::process::HostProcesses;
use os::Signals;
use rules::{CellDoor, CellId, Coerce, MemoryNeed, ScopeSizing};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

impl Cells {
    /// Re-attaches the cells that survived the scout's restart, then reaps only the truly orphaned `llama-server` processes. For each record, in this order: the pid is alive and carries this scout's mark for the
    /// cell, or its command line still contains the marker: adopted, same pid, same uptime. When neither holds, whoever serves the port the record says is the cell. When nothing serves it yet, the process that
    /// carries the mark of it: a cell loading its model does not listen for a minute and more, and a scout restarted in that minute used to forget it (2026-10-14). Only a cell with no process at all is forgotten.
    pub fn adopt_survivors(&self) {
        let mut adopted = BTreeSet::new();
        for (key, record) in self.records.items() {
            let id = record.get("id").and_then(CellId::read).or_else(|| CellId::read(&Value::String(key.clone())));
            let recorded = record.get("pid").map_or(Some(0), |pid| Coerce::int_or_zero(Some(pid)));
            let (Some(id), Some(recorded)) = (id, recorded) else {
                continue;
            };
            // absent-ok: an object stands here by the way the records are written; an odd one holds no settings.
            let fields = record.as_object().cloned().unwrap_or_default();
            let Some(pid) = self.survivor_of(&id, CellRecords::port_of(&fields), recorded, &record) else {
                continue;
            };
            self.take_over(&id, pid, &fields);
            adopted.insert(pid);
        }
        self.reap_strays(&adopted);
    }

    /// The process of a record, or `None` when the record is let go of.
    fn survivor_of(&self, id: &str, port: Option<i64>, recorded: i64, record: &Value) -> Option<i64> {
        let marker = if Coerce::truthy(record.get("marker")) { Coerce::text(record.get("marker")) } else { String::new() };
        let line = if recorded > 1 { self.processes.command_line(recorded) } else { String::new() };
        if recorded > 1
            && (self.processes.cell_of(recorded).as_deref() == Some(id) || HostProcesses::marker_matches(&marker, &line))
        {
            return Some(recorded);
        }
        // The mark and the marker are both gone (an exec-chained wrapper rewrote argv) or the recorded pid was clobbered by a failed restart: whoever serves the cell's port right now IS the cell.
        let serving = port.map(|port| (port, self.processes.listener(port))).filter(|(_, listener)| *listener != 0);
        let pid = match serving {
            None => {
                let carrier = self.processes.carrier(id, recorded);
                if carrier == 0 {
                    self.ended_unseen(id, record);
                    self.records.forget(id);
                    Log::line(&format!("[llama-node] {id} is gone: no process serves it or carries its mark — forgetting it"));
                    return None;
                }
                Log::line(&format!(
                    "[llama-node] {id} does not listen yet, but pid {carrier} still runs it (it carries this scout's mark for the cell) — adopting it while it loads"
                ));
                carrier
            }
            Some((port, listener)) => {
                if self.processes.owned(listener) == Some(false) {
                    // Someone else serves the port now, a hand-run server. Ours is gone; theirs stays theirs.
                    Log::line(&format!(
                        "[llama-node] {id}: :{port} is served by pid {listener}, which no scout started — not adopting it"
                    ));
                    self.ended_unseen(id, record);
                    self.records.forget(id);
                    return None;
                }
                let path = CellRecords::health_path(record.get("healthPath"));
                if !self.healthy(port, Duration::from_secs(4), 3, &path) {
                    // Something owns the port but stayed quiet. On a loaded host that is a timeout, not a death: forgetting here stranded a live cell as "stopped" for good.
                    Log::line(&format!(
                        "[llama-node] {id}: :{port} holds the port but {path} stayed quiet — adopting anyway rather than forgetting it"
                    ));
                }
                listener
            }
        };
        if pid != recorded {
            self.records.repoint(id, pid);
        }
        Some(pid)
    }

    /// True if the server on `port` answers its health endpoint with 2xx. The path is not always `/health`: the controller computes it per cell. Retries because this runs at the scout's start, exactly when the
    /// host is busiest.
    fn healthy(&self, port: i64, timeout: Duration, attempts: u32, path: &str) -> bool {
        for attempt in 0..attempts {
            if let Ok(answer) = self.http.ask("GET", &format!("http://{}:{port}{path}", CellDoor::LISTEN), &[], &[], timeout) {
                return (200..300).contains(&answer.head.status);
            }
            if attempt + 1 < attempts {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        false
    }

    /// A recorded run of this boot whose process is gone when the scout starts again ended while no scout watched it: systemd-oomd ends the
    /// scout's service and the cell's scope alike, and the scout that came back forgot the cell — the board drew it ready to start, with no
    /// failure, no crash and nothing in its log (issue #153). It stands failed, with its log's last words, and stays down. A run of an earlier
    /// boot ended with the machine and goes as before, and so does any run of a machine that will not say when it booted: that is not known,
    /// and no failure is claimed. Asked before the record goes: its log is the record's.
    fn ended_unseen(&self, id: &str, record: &Value) {
        // absent-ok: a record of no start time is no run of this boot that anyone can tell.
        let started = Coerce::int_or_zero(record.get("startedAt")).unwrap_or(0);
        if self.processes.booted_at().is_none_or(|booted| started < booted) {
            return;
        }
        let log = self.log_file(id);
        let reason = ProcessEnd::unseen(&log.crash_reason());
        let cell = self.table.at(id);
        cell.facts().crash = Some(CrashNote::unseen(self.clock.epoch(), reason.clone(), log.tail()));
        self.table.say(id, &json!({"phase": "error", "error": reason}));
        Log::line(&format!("[llama-node] {id} ended while no scout watched it — it stands failed: {reason}"));
    }

    /// When the run of `pid` was launched, where it still loads: the scout before this one left it unheard (`CellRecords::unanswered`), and it
    /// does not answer its health now either. One that answers got ready while no scout looked: what that took nobody saw.
    fn still_loading(&self, id: &str, pid: i64, record: &Map<String, Value>) -> Option<f64> {
        let launched = CellRecords::unanswered(record, pid)?;
        let path = CellRecords::health_path(record.get("healthPath"));
        if CellRecords::port_of(record).is_some_and(|port| self.healthy(port, Duration::from_secs(1), 1, &path)) {
            self.records.answered(id, pid);
            return None;
        }
        Some(launched)
    }

    /// Holds a process this scout started and had lost track of as the cell `id`, on the port its record says, or its mark when the record says none: the start-up adoption, the reconcile pass and
    /// a start that finds its cell already running all end here. A run taken over while it loads goes on loading here, and is measured at its first answer (#772): drawn as one that was up, it would get
    /// requests it refuses.
    pub fn take_over(&self, id: &str, pid: i64, record: &Map<String, Value>) {
        let launched = self.still_loading(id, pid, record);
        let cell = self.table.at(id);
        self.table.hold(&cell, CellRecords::port_of(record).or_else(|| self.processes.port_said(pid)));
        let log = Coerce::truthy(record.get("log")).then(|| PathBuf::from(Coerce::text(record.get("log"))));
        // absent-ok: a record of no promise promised nothing.
        let ram = Coerce::int_or_zero(record.get("ramMiB")).unwrap_or(0);
        // absent-ok: a record of no need holds what its promise says, which is the rule of every record an older scout wrote.
        let need = MemoryNeed::carried(record.get("ramNeed"), ram as f64);
        let mut launch = record.get("launch").filter(|launch| Coerce::truthy(Some(*launch))).cloned();
        // A record written before 2.38.2 keeps the promise beside its launch, not in it: the relaunch reads it there.
        if let Some(Value::Object(fields)) = launch.as_mut().filter(|_| ram != 0) {
            fields.entry("ramMiB".to_string()).or_insert_with(|| json!(ram));
        }
        if let Some(Value::Object(fields)) = launch.as_mut().filter(|_| need.keeps_parts()) {
            fields.entry("ramNeed".to_string()).or_insert_with(|| need.to_json());
        }
        // The sizing that launch kept: its need as that start weighed it, and the ceiling its operator named for it (issue #192).
        // Read of the launch rather than of the record's own figures, because the launch is what drew the scope and its kept form
        // is what a restart repeats.
        // absent-ok: a record of no kept launch sizes by the record's promise and names no operator's figure — a start whose
        // launch was never kept named none, for the field of issue #192 did not exist yet.
        let sizing = launch.as_ref().map_or(ScopeSizing { need, named_high_mib: None }, ScopeSizing::repeated);
        // absent-ok: a record of no settings has none to show.
        let config = record.get("cfg").and_then(Value::as_object).cloned().unwrap_or_default();
        // absent-ok: `int(... or 0)`: a record of no start time is said started now by `adopt`.
        let started = Coerce::int_or_zero(record.get("startedAt")).unwrap_or(0);
        cell.process.adopt(pid, config, log, started, launch, launched);
        {
            let mut facts = cell.facts();
            facts.cache_models = Coerce::truthy(record.get("cacheModels"));
            facts.ram_mib = ram;
            facts.ram_sizing = sizing;
        }
        self.table.say(id, &json!({"phase": "running", "error": ""}));
        let load = if launched.is_some() { ", still loading" } else { "" };
        Log::line(&format!("[llama-node] adopted running cell {id} on {} (pid {pid}{load})", cell.called()));
    }

    /// The process a scout started for the cell `id` that no cell of this scout holds: found by its mark, listening or still loading. 0 when there is none, or when this scout's own cell of that name is held.
    pub fn survivor(&self, id: &str) -> i64 {
        if self.table.tracking(id) {
            return 0;
        }
        // absent-ok: a cell of no record has no pid to prefer.
        let recorded = Coerce::int_or_zero(self.records.get(id).get("pid")).unwrap_or(0);
        self.processes.carrier(id, recorded)
    }

    /// Holds the process `survivor` found. A record of the cell, if one is left, keeps what the start knew; without one the cell is written down from what the machine can say of the process.
    pub fn adopt_found(&self, id: &str, pid: i64) {
        let mut record = self.records.get(id);
        if record.is_empty() {
            record = self.records.found(id, pid, &self.llama, &self.logs, &self.processes);
        } else if Coerce::int_or_zero(record.get("pid")) != Some(pid) {
            self.records.repoint(id, pid);
            record.insert("pid".to_string(), json!(pid));
        }
        self.take_over(id, pid, &record);
    }

    /// Kills any `llama-server` left from a previous run. Whatever a scout started and nobody adopted is a genuine orphan holding the card and the port. Only a process a scout started: it used to be any process
    /// running the same binary, and on a machine the scout shares with the controller that is the controller's own cells.
    fn reap_strays(&self, keep: &BTreeSet<i64>) {
        // The build of before and the versions of the package alike (`LlamaServers::patterns`, #229).
        let own = i64::from(std::process::id());
        let mut pids: Vec<i64> = Vec::new();
        for pattern in self.llama.patterns() {
            let Ok(found) = self.commands.run(&["pgrep", "-f", &pattern], Duration::from_secs(5)) else {
                continue;
            };
            let more = found.stdout.split_whitespace().filter_map(|word| word.parse::<i64>().ok());
            for pid in more.filter(|pid| *pid != own && !keep.contains(pid) && self.processes.owned(*pid) == Some(true)) {
                if !pids.contains(&pid) {
                    pids.push(pid);
                }
            }
        }
        if pids.is_empty() {
            return;
        }
        Log::line(&format!("[llama-node] reaping {} stray llama-server(s): {pids:?}", pids.len()));
        for pid in &pids {
            // Gone already is what was asked.
            drop(Signals::terminate(*pid));
        }
        std::thread::sleep(Duration::from_secs(2));
        for pid in pids.iter().filter(|pid| Signals::alive(**pid)) {
            drop(Signals::kill(*pid));
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use crate::cells::{Cells, CellsParts};
    use crate::commands::{Commands, NoAnswer, Ran};
    use crate::config::ScoutConfig;
    use crate::http_client::HttpClient;
    use crate::machine::Machine;
    use crate::models::files::SplitGguf;
    use crate::paths::ScoutPaths;
    use crate::process::{HostProcesses, LogPatterns};
    use crate::state::ScoutState;
    use crate::tests::{HandClock, HandDisks, NoTools, StandIn, TestFolder};
    use os::clock::Clock;
    use serde_json::{Value, json};
    use std::sync::Arc;
    use std::time::Duration;

    const CELL: &str = "c7d71845e";
    const BOOTED: i64 = 1_700_000_000;

    /// A machine of the test's own that says it booted at `booted` (none: it does not say), whose state remembers one run of a cell started at
    /// `started` — Hermes loading its model, the log's last line — and that runs no process at all: the run's process is gone.
    fn machine(name: &str, booted: Option<i64>, started: i64) -> (TestFolder, Arc<Cells>) {
        machine_with(name, booted, started, Arc::new(NoTools), "")
    }

    /// The same machine with these tools on it, and with the controller at this address.
    fn machine_with(
        name: &str,
        booted: Option<i64>,
        started: i64,
        commands: Arc<dyn Commands>,
        controller: &str,
    ) -> (TestFolder, Arc<Cells>) {
        let folder = TestFolder::new(&format!("survivors-{name}"));
        std::fs::create_dir_all(folder.path.join("proc")).unwrap();
        if let Some(booted) = booted {
            std::fs::write(folder.path.join("proc").join("stat"), format!("cpu  1 2 3 4\nbtime {booted}\n")).unwrap();
        }
        let log = folder.path.join(format!("llama-server.{CELL}.log"));
        std::fs::write(&log, "main: loading model\nload_model: loading model 'Hermes-4-70B-Q4_K_M.gguf'\n").unwrap();
        let record = json!({"id": CELL, "port": 22011, "kind": "llama", "pid": 4_194_000, "marker": "/nowhere/llama-server",
                            "log": log, "startedAt": started});
        std::fs::write(folder.path.join("state.json"), json!({"cells": {CELL: record}}).to_string()).unwrap();
        let settings = json!({"modelsBasePath": folder.path.join("cache"), "controllerUrl": controller});
        std::fs::write(folder.path.join("config.json"), settings.to_string()).unwrap();
        let config = Arc::new(ScoutConfig::load(&folder.path.join("config.json")).unwrap());
        let clock: Arc<dyn Clock> = HandClock::at(1_700_003_600);
        let paths = ScoutPaths {
            root: folder.path.clone(),
            server_cells: folder.path.join("server-cells"),
            proc_root: folder.path.join("proc"),
            meminfo: folder.path.join("meminfo"),
            hwmon: std::path::PathBuf::from("/no/such/hwmon"),
            home: folder.path.clone(),
        };
        let cells = Cells::new(CellsParts {
            machine: Arc::new(Machine::new(Arc::clone(&config), Arc::clone(&commands), Arc::clone(&clock), &paths)),
            config,
            state: Arc::new(ScoutState::load(&folder.path.join("state.json"), 0)),
            commands,
            http: Arc::new(HttpClient::new()),
            clock,
            paths: Arc::new(paths),
            patterns: Arc::new(LogPatterns::new().unwrap()),
            splits: Arc::new(SplitGguf::new().unwrap()),
            disks: Arc::new(HandDisks::default()),
        });
        (folder, Arc::new(cells))
    }

    fn view(cells: &Cells) -> Option<Value> {
        cells.views().into_iter().find(|view| view["id"] == CELL)
    }

    /// Issue #153: Hermes died loading its model, the scout came back without it, and the board drew the assembly ready to start, with no
    /// failure, no crash and nothing in its log.
    #[test]
    fn a_run_of_this_boot_gone_when_the_scout_starts_again_stands_failed() {
        let (_folder, cells) = machine("unseen", Some(BOOTED), BOOTED + 600);
        cells.adopt_survivors();
        let view = view(&cells).unwrap();
        let said = view["lastError"].as_str().unwrap();
        assert_eq!(view["phase"], "error", "{view}");
        assert!(said.starts_with("its process was gone when the scout started again"), "{said}");
        assert!(said.ends_with("its last words: load_model: loading model 'Hermes-4-70B-Q4_K_M.gguf'"), "{said}");
        assert_eq!((view["crash"]["count"].clone(), view["crash"]["gaveUp"].clone()), (json!(1), json!(true)), "it stays down");
        assert!(view["crash"]["tail"].as_str().unwrap().contains("loading model"), "{view}");
        assert_eq!(view["port"], Value::Null, "negative: a run that ended holds no port");
        assert!(cells.records.get(CELL).is_empty(), "the record goes: there is no process to find again");
    }

    #[test]
    fn a_run_of_an_earlier_boot_ended_with_the_machine_and_goes_as_before() {
        let (_folder, cells) = machine("reboot", Some(BOOTED), BOOTED - 600);
        cells.adopt_survivors();
        assert_eq!(view(&cells), None, "negative: the machine went down, and no start failed");
        let (_folder, cells) = machine("no-boot", None, BOOTED + 600);
        cells.adopt_survivors();
        assert_eq!(view(&cells), None, "negative: a machine that does not say when it booted claims no failure");
    }

    /// A `pgrep` that finds one process of a run.
    struct Finds(i64);

    impl Commands for Finds {
        fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
            if argv.first() != Some(&"pgrep") {
                return Err(NoAnswer::NotFound);
            }
            Ok(Ran { code: Some(0), stdout: format!("{}\n", self.0), stderr: String::new() })
        }
    }

    /// One run the disk refused to write down is enough: its process is a stray to the next scout, which holds no cell and so knows of no model that
    /// is needed. It deleted every copy of the machine then. The library has these, and that is no reason for it either.
    #[test]
    fn a_scout_that_finds_strays_and_no_cell_of_its_own_ends_them_and_deletes_no_copy() {
        let mut stray = std::process::Command::new("sleep").arg("60").spawn().unwrap();
        let pid = i64::from(stray.id());
        let library = StandIn::serving(|_| StandIn::has(b"GGUF"));
        let (folder, cells) = machine_with("strays", None, BOOTED, Arc::new(Finds(pid)), library.address());
        let marks = folder.path.join("proc").join(pid.to_string());
        std::fs::create_dir_all(&marks).unwrap();
        std::fs::write(marks.join("environ"), format!("{}=c1\0", HostProcesses::CELL_ENV)).unwrap();
        let copies = ["org/a/a.gguf", "org/b/b.gguf"].map(|rel| folder.path.join("cache").join(rel));
        for copy in &copies {
            std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
            std::fs::write(copy, b"GGUF").unwrap();
            cells.models.downloaded.add(copy);
        }
        cells.adopt_survivors();
        assert!(!stray.wait().unwrap().success(), "nobody holds it: it is ended as before");
        assert_eq!(copies.each_ref().map(|copy| copy.exists()), [true, true], "a copy goes when room is needed, and not before");
        assert!(library.asked().is_empty(), "nobody asks about copies that are not to go");
        assert_eq!(
            cells.keeper.clear_unheld()["removed"],
            2,
            "negative: the library has them, and a person who clears the place takes them"
        );
    }
}
