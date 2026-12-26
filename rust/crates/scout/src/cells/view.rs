//! A cell from outside: its process's status merged with its start's phase and progress, so that the admin sees downloading or loading before the server is up.

use crate::cells::Cells;
use crate::cells::table::Cell;
use crate::cells::watchdog::{ProcessEnd, Watchdog};
use crate::process::{HostProcesses, MappedFiles};
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// One look at the machine's process table for every cell, and none when no cell runs.
#[derive(Default)]
struct OneLook {
    table: Option<Option<BTreeMap<i64, Value>>>,
}

impl OneLook {
    fn table(&mut self, cells: &Cells) -> Option<&BTreeMap<i64, Value>> {
        self.table.get_or_insert_with(|| cells.machine.processes()).as_ref()
    }
}

impl Cells {
    /// The views of all the cells.
    pub fn views(&self) -> Vec<Value> {
        let mut look = OneLook::default();
        self.table.all().iter().map(|(_, cell)| Value::Object(self.view_with(cell, &mut look))).collect()
    }

    /// The view of one cell.
    pub fn view(&self, cell: &Cell) -> Map<String, Value> {
        self.view_with(cell, &mut OneLook::default())
    }

    /// Said into `views`, a report's: what the processes of each running cell hold of the machine's memory for themselves, bytes (`ownRamBytes`, issue
    /// #761); `null` where it is not known. An on-demand group reads it before it stops one model for another, so it is of the report's own moment,
    /// as its free memory is. In no other view: the kernel walks every page for it, 74 ms for 20 GiB, and a view is asked each second of a start.
    pub fn say_own_memory(&self, views: &mut [Value]) {
        for view in views.iter_mut().filter(|view| view.get("running") == Some(&Value::Bool(true))) {
            let started = view.get("pids").and_then(Value::as_array).into_iter().flatten();
            let tree: Vec<i64> = view.get("pid").into_iter().chain(started).filter_map(Value::as_i64).collect();
            Coerce::put(view, "ownRamBytes", json!(self.processes.own_memory(&tree)));
        }
    }

    /// What the controller reads of a cell: its own name (`id`) always, and the port its run holds while it holds one — `null`
    /// otherwise, said as none, never as a number of a cell that does not run.
    fn view_with(&self, cell: &Cell, look: &mut OneLook) -> Map<String, Value> {
        // Asked first: a server on its way out is waited for a second below, and its run may be gone by then.
        let loads = self.loading(cell);
        let mut view = self.status_of(cell, look);
        view.insert("id".to_string(), json!(cell.id));
        if view.get("running") == Some(&Value::Bool(true))
            && let Some(pid) = view.get("pid").and_then(Value::as_i64)
            && let Some(path) = self.records.run_health(&cell.id, pid)
        {
            view.insert("healthPath".to_string(), json!(path));
        }
        Self::with_ready(cell, &mut view);
        Self::with_peak(cell, &mut view);
        // Beside `running`, which stays the word a request is sent by (issue #751); no word at all of a run that does not load, nor of one that
        // ended or got ready since it was asked.
        if loads && view.get("running") == Some(&Value::Bool(true)) && !view.contains_key("ready") {
            view.insert("loading".to_string(), json!(true));
        }
        view
    }

    /// What the run took to get ready (`ReadyWatch`, issue #301), said of the running process it was measured on, once it was — no word
    /// at all before, nor of another run: the controller keeps the last one with the assembly.
    fn with_ready(cell: &Cell, view: &mut Map<String, Value>) {
        let running = view.get("running") == Some(&Value::Bool(true));
        let pid = view.get("pid").and_then(Value::as_i64).filter(|_| running);
        let ready = cell.facts().ready.clone().filter(|note| Some(note.pid) == pid);
        if let Some(note) = ready {
            view.insert("ready".to_string(), note.figures.json());
        }
    }

    /// The most the run held (`PeakWatch`, issue #712), said of the running process it was measured on, once anything of it was read —
    /// no word at all before, nor of another run: the controller keeps the largest of the runs with the assembly.
    fn with_peak(cell: &Cell, view: &mut Map<String, Value>) {
        let running = view.get("running") == Some(&Value::Bool(true));
        let pid = view.get("pid").and_then(Value::as_i64).filter(|_| running);
        let peak = cell.facts().peak.clone().filter(|note| Some(note.pid) == pid);
        if let Some(note) = peak {
            view.insert("peak".to_string(), note.figures.json());
        }
    }

    fn status_of(&self, cell: &Cell, look: &mut OneLook) -> Map<String, Value> {
        let port = cell.port();
        let mut status = cell.process.status();
        let (startup, crash) = {
            let facts = cell.facts();
            (facts.startup.clone(), facts.crash.as_ref().and_then(|note| note.public()))
        };
        if let Some(crash) = &crash {
            status.insert("crash".to_string(), crash.clone());
        }
        if status.get("running") == Some(&Value::Bool(true)) {
            return self.running_view(cell, status, &startup, look);
        }
        let said_port = || json!(port);
        // Crashed shortly after start (non-zero exit): an error, even if the startup worker already marked it "running".
        if Coerce::truthy(status.get("crashed")) {
            let reason = Self::crash_reason(&status, crash.as_ref());
            status.insert("phase".to_string(), json!("error"));
            status.insert("port".to_string(), said_port());
            status.insert("modelPath".to_string(), startup.get("modelPath").cloned().unwrap_or_else(|| json!("")));
            status.insert("lastError".to_string(), json!(reason));
            return status;
        }
        let phase = startup.get("phase").and_then(Value::as_str);
        match phase {
            Some("resolving" | "downloading" | "loading") => {
                status.insert("running".to_string(), json!(false));
                status.insert("phase".to_string(), json!(phase));
                status.insert("modelPath".to_string(), startup.get("modelPath").cloned().unwrap_or_else(|| json!("")));
                status.insert("port".to_string(), said_port());
                status.insert("downloadedBytes".to_string(), startup.get("downloadedBytes").cloned().unwrap_or_else(|| json!(0)));
                status.insert("totalBytes".to_string(), startup.get("totalBytes").cloned().unwrap_or_else(|| json!(0)));
                status
                    .insert("downloadingFile".to_string(), startup.get("downloadingFile").cloned().unwrap_or_else(|| json!("")));
                // How fast the copy goes, bytes a second over its last seconds; `null` while not measured.
                status.insert(
                    "downloadBytesPerSec".to_string(),
                    startup.get("downloadBytesPerSec").cloned().unwrap_or(Value::Null),
                );
                status.insert("startedAt".to_string(), startup.get("startedAt").cloned().unwrap_or(Value::Null));
            }
            Some("error") => {
                let fell = crash.as_ref().filter(|crash| crash.get("startFailed").is_some());
                let error = if fell.is_some() {
                    Some(json!(Self::crash_reason(&status, fell)))
                } else if Coerce::truthy(startup.get("error")) {
                    startup.get("error").cloned()
                } else {
                    status.get("lastError").cloned()
                };
                status.insert("port".to_string(), json!(port));
                status.insert("phase".to_string(), json!("error"));
                status.insert("lastError".to_string(), error.unwrap_or_else(|| json!("")));
            }
            _ => {
                status.insert("port".to_string(), json!(port));
            }
        }
        status
    }

    /// The card's words for a crash: what the cell died of, why the watchdog's last start of it made no process, where it made none (#772), and
    /// why the watchdog stopped trying, where it did: the controller refused it, or it fell too often.
    fn crash_reason(status: &Map<String, Value>, crash: Option<&Value>) -> String {
        let reason =
            if Coerce::truthy(status.get("lastError")) { Coerce::text(status.get("lastError")) } else { ProcessEnd::how(status) };
        let failed = crash.and_then(|crash| crash.get("startFailed")).map(|said| Coerce::text(Some(said)));
        // A note that says neither of these is of the fall before, for up to two seconds: the watchdog has not counted this one yet.
        let Some(crash) = crash.filter(|crash| Coerce::truthy(crash.get("gaveUp")) || failed.is_some()) else {
            return reason;
        };
        let count = Coerce::text(crash.get("count"));
        let why = if Coerce::truthy(crash.get("reason")) { Coerce::text(crash.get("reason")) } else { reason };
        if let Some(refused) = crash.get("refused") {
            format!("{why} — not restarting it: {}", Coerce::text(refused.get("error")))
        } else if let Some(failed) = failed {
            let over = if Coerce::truthy(crash.get("gaveUp")) { "not restarting it, " } else { "" };
            format!("{why} — {over}its last start failed: {failed}")
        } else if Coerce::truthy(crash.get("neverReady")) {
            format!("never ready in {count} starts — not restarting it: {why}")
        } else {
            format!("crashed {count} times in {} minutes — not restarting it: {why}", Watchdog::WINDOW_SEC / 60)
        }
    }

    /// What a running cell's processes — `tree`, its own first — read of its model and hold of it: what they have read, how fast and
    /// of how much, a loading cell's progress, said for every running cell and shown by the board while the cell loads; and what they
    /// map of each of its model files and how much of that is in memory (#502, file by file since #516), the rest of what they map
    /// living on the disk while it runs. `null` each where nothing could be looked at — no `/proc`, no file named — never a nought
    /// drawn as «reads nothing», nor an empty list drawn as «maps nothing».
    fn reading_of(&self, cell: &Cell, tree: &[i64], startup: &Map<String, Value>) -> Map<String, Value> {
        // absent-ok: a tree always starts with its own pid.
        let pid = tree.first().copied().unwrap_or(0);
        let now = self.table.monotonic();
        // A model read through the view by a map passes by the process's own counters: what the view gave it is the larger word.
        let asked = cell.facts().asked.clone();
        let given = self.models.view.given_of(&asked).and_then(|given| i64::try_from(given).ok());
        let read = self.processes.bytes_read(tree).max(given);
        let pace = cell.facts().reading.read(pid, read, now);
        let kept = cell.facts().mapped.fresh(pid, now);
        let mapped = kept.unwrap_or_else(|| {
            let folders = MappedFiles::folders_of(&cell.process.named_files());
            let said = (!folders.is_empty()).then(|| self.processes.mapped_files(tree, &folders)).flatten();
            cell.facts().mapped.keep(pid, now, said.clone());
            said
        });
        let mut out = Map::new();
        out.insert("readBytes".to_string(), json!(read));
        out.insert("readBytesPerSec".to_string(), json!(pace));
        out.insert("modelBytes".to_string(), startup.get("modelBytes").cloned().unwrap_or(Value::Null));
        out.insert("mappedFiles".to_string(), mapped.map_or(Value::Null, |said| said.json()));
        out
    }

    fn running_view(
        &self,
        cell: &Cell,
        status: Map<String, Value>,
        startup: &Map<String, Value>,
        look: &mut OneLook,
    ) -> Map<String, Value> {
        // The port the process runs on, as its own status says it; the lease's when the status names none.
        // absent-ok: a running cell holds a port; none reads as a port of nothing, which no probe answers.
        let port = status.get("port").and_then(Value::as_i64).filter(|port| *port != 0).or_else(|| cell.port()).unwrap_or(0);
        // absent-ok: a running process has a pid; none reads as no process under it.
        let pid = status.get("pid").and_then(Value::as_i64).unwrap_or(0);
        let started_at = status.get("startedAt").and_then(Value::as_i64);
        let metrics = self.probe.metrics(port);
        let pids = self.processes.descendants(pid);
        let mut tree = vec![pid];
        tree.extend(&pids);
        let mut view = status;
        view.insert("port".to_string(), json!(port));
        view.insert("phase".to_string(), json!("running"));
        view.extend(metrics);
        // The processes it started: the card's memory may be a child's, Strata's engine under its server.
        view.insert("pids".to_string(), json!(pids));
        view.extend(self.reading_of(cell, &tree, startup));
        // The memory its processes hold in RAM, their RSS in bytes. `null` when ps did not answer: "not told", never a zero.
        view.insert("ramBytes".to_string(), json!(HostProcesses::resident(pid, look.table(self))));
        // What the cell's own scope holds of the machine's memory, against the ceilings it was given — the soft one is the scout's
        // own rule at the start (`MemoryScope`), and above it the kernel takes the cell's pages back while it runs. `null` when the
        // cell stands in no scope of its own or the system accounts no memory there: no ceiling to be squeezed by, said as none
        // rather than drawn as one (#183: a cell over its ceiling ran twenty to fifty times slower for an evening, silently).
        let scope = self.processes.scope_of(pid).and_then(|scope| scope.memory());
        // Whose figure the soft ceiling is, said with the figures that came out of the scope: the card shows 46 GiB and now says
        // whether the operator wrote it or the scout sized it (issue #192).
        let high_said = cell.process.high_said();
        view.insert("memory".to_string(), scope.map_or(Value::Null, |said| said.json(high_said)));
        // Which of the files it holds changed on disk after it started: ⟳ on the card, restart to pick them up.
        // absent-ok: `changed_since(None)`: a start of no known time has changed nothing.
        view.insert("launchDiskNewer".to_string(), json!(cell.process.changed_since(started_at.unwrap_or(0))));
        // Whether its port answers here yet: vLLM installs and loads for minutes before it listens, and from the controller a silent port looks the same as a firewall. Not listening, the cell says its last
        // log lines: where the start is.
        if let Some(listening) = self.machine.listening_ports() {
            let is_listening = listening.contains(&port);
            view.insert("listening".to_string(), json!(is_listening));
            if !is_listening {
                view.insert("startingTail".to_string(), json!(cell.process.log().tail()));
            }
        }
        view
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use crate::cells::ledger::Promises;
    use crate::tests::{AtNextLook, NoTools, TestCells, TestFolder};
    use rules::ScopeSizing;
    use serde_json::{Map, json};
    use std::fs;
    use std::sync::Arc;

    /// The cell the test runs.
    const CELL: &str = "c0a1b2c3d";

    /// The reader's Important 1 on !1236: the run ended between the question whether it loads and the one whether it runs, which looks at the clock
    /// first. What does not run loads nothing.
    #[test]
    fn a_run_gone_between_the_two_questions_says_no_load() {
        let folder = TestFolder::new("view-gone-between");
        let clock = Arc::new(AtNextLook::default());
        let rig = TestCells::with(&folder, "http://127.0.0.1:9", Arc::new(NoTools), clock.clone());
        let cell = rig.cells.table.at(CELL);
        cell.process.start_command("exec sleep 30", Map::new(), None, &Map::new(), &ScopeSizing::default(), Promises::NONE);
        assert!(rig.cells.loading(&cell), "it runs, and its server has not answered");
        let run = Arc::clone(&cell);
        clock.set(move || drop(run.process.stop()));
        let view = rig.cells.view(&cell);
        assert_eq!((&view["running"], view.get("loading")), (&json!(false), None), "{view:?}");
    }

    /// Issue #516: a running cell says what its processes map of each of its model files and how much of each lies in memory —
    /// where it said one sum for the cell (#502, `mappedBytes` and `residentFileBytes`), which told no part of its model from
    /// another. Its model is in two parts, as the GPU machine's Qwen4 was (2026-12-06), in small numbers; a third file lies beside them and
    /// is not mapped. The run is a real process this test holds, adopted as a scout adopts a survivor, its `smaps` the test's own.
    #[test]
    fn a_running_cell_says_what_it_maps_of_each_of_its_files() {
        let folder = TestFolder::new("view-mapped");
        let rig = TestCells::of(&folder, "http://127.0.0.1:9");
        let models = folder.path.join("m");
        fs::create_dir_all(&models).unwrap();
        for name in ["Qwen4-00001-of-00002.gguf", "Qwen4-00002-of-00002.gguf", "mmproj.gguf"] {
            fs::write(models.join(name), b"GGUF").unwrap();
        }
        // The kernel names a mapped file by its real path: the test's folder may lie behind a link (`/var` of a Mac).
        let real = fs::canonicalize(&models).unwrap().display().to_string();
        let mut run = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let pid = i64::from(run.id());
        let smaps = format!(
            "\
7f0000000000-7f0004e20000 r--s 00000000 09:7f 1234 {real}/Qwen4-00001-of-00002.gguf
Size:              80000 kB
Rss:                 100 kB
7f1000000000-7f1100000000 r--s 00000000 09:7f 1235 {real}/Qwen4-00002-of-00002.gguf
Size:             409600 kB
Rss:                   0 kB
55d000000000-55d000400000 rw-p 00000000 00:00 0                          [heap]
Size:               4096 kB
Rss:                4096 kB
"
        );
        let own = folder.path.join("proc").join(pid.to_string());
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("smaps"), smaps).unwrap();
        let cell = rig.cells.table.at(CELL);
        let mut config = Map::new();
        config.insert("modelPath".to_string(), json!(models.join("Qwen4-00001-of-00002.gguf").display().to_string()));
        cell.process.adopt(pid, config, None, 900, None, None);
        let view = rig.cells.view(&cell);
        drop(run.kill());
        drop(run.wait());
        cell.process.stop();
        assert_eq!(view["running"], true, "the run is looked at while it runs: {view:?}");
        assert_eq!(
            view.get("mappedFiles"),
            Some(&json!([
                {"path": format!("{real}/Qwen4-00001-of-00002.gguf"), "mappedBytes": 80000 * 1024, "residentBytes": 100 * 1024},
                {"path": format!("{real}/Qwen4-00002-of-00002.gguf"), "mappedBytes": 409_600 * 1024, "residentBytes": 0},
            ])),
            "two files, two sets of figures; the projector it does not map and its heap are not said"
        );
        for gone in ["mappedBytes", "residentFileBytes"] {
            assert_eq!(view.get(gone), None, "negative: the sum over the cell is not said beside its files: {gone}");
        }
    }

    /// The same cell with no file named — a command that reads none — says no list: nothing was looked at, which is not «maps none».
    #[test]
    fn a_running_cell_of_no_named_file_says_no_list() {
        let folder = TestFolder::new("view-unmapped");
        let rig = TestCells::of(&folder, "http://127.0.0.1:9");
        let mut run = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let cell = rig.cells.table.at(CELL);
        cell.process.adopt(i64::from(run.id()), Map::new(), None, 900, None, None);
        let view = rig.cells.view(&cell);
        drop(run.kill());
        drop(run.wait());
        cell.process.stop();
        assert_eq!(view["running"], true, "the run is looked at while it runs: {view:?}");
        assert_eq!(view.get("mappedFiles"), Some(&serde_json::Value::Null), "said as not known, never an empty list");
    }
}
