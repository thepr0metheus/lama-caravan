//! A start whose model file did not load, remembered for the next start of it (issue #155, part 2). The owner's MiniCPM-o-4_5 F16 is whole
//! by its header and still does not load with llama.cpp: nothing tells it before a start, and a start tells it once — its machine's report
//! names the cell failed, and the log's lines say why (fleet/load_errors.rs). What was heard is kept in the controller's store, by the
//! machine, the file and the engine: the version the engine ran as on that machine (`RunsAs`), the cause in the table's words and the
//! log's own line, the moment, and the file as the library listed it — its size and its date. The machine's page says it on the file's
//! quant card and on every saved assembly of the file with that engine before the next start (library-lack.js); a start of it asks once,
//! naming the error.
//!
//! It is lifted by itself, and only so: when the file is another (the library lists it with another size or date), when the engine runs
//! as another version on the machine (another is in use there, or none and another build of before), and when a run of the same file with
//! the same engine on the same machine loads it — its server says its window, which llama.cpp's server says only once its model is
//! loaded. Every engine whose cells are llama.cpp's is read (`covered`: llama.cpp's own server, PrismML's fork, a fork added by link),
//! for their loader writes the lines `LoadErrors` reads; an engine of other cells remembers nothing. A file never tried — or tried with
//! another engine, or on another machine — has no record: not checked, never "it loads".

use super::load_errors::LoadErrors;
use super::server_cells::{AssemblyRuns, PeakKeep, RunEngine};
use super::start::{ScoutStart, ScoutVersion};
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_choices::{EnginePins, EngineUse};
use crate::domain::engine_ids::{EngineIdRow, EngineIds};
use crate::domain::runner::{RunnerRegistry, RunnerRow};
use crate::paths::HostIds;
use crate::store::base::Document;
use crate::store::topology::Topology;
use plumbing::log::Log;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// What the starts of each engine run as on one machine: the key a failure of their load is kept by, and lifted by when it changes (#383,
/// B2). The version of the engine's package in use there — the one chosen for the machine, else the one its package pins, where the
/// machine reports it installed whole: `EngineUse`, as a start reads it (fleet/start/version_home.rs). Where no version is in use, and on
/// a scout older than `ScoutStart::RUNS_VERSIONS` — which runs what it ran before, whatever version the start names —, the line the
/// machine says of llama.cpp's build of before (`llamaBinaryVersion`), until #383's B7 takes the build of before away.
///
/// Not known, and said why: a version chosen for the machine that it lacks whole (nothing starts there until it is whole again or
/// another is chosen), an engine of no version whose machine says no build of it from before (PrismML's runtime of before names no build
/// it changes with), and stored choices or engines added by link that do not read. No failure is kept by what is not known, and none is
/// lifted by it.
struct RunsAs<'a> {
    /// The machine's record: the report it sent last.
    machine: &'a Value,
    /// The versions the packages pin, of the catalog and added by link; why not, where the engines added by link do not read.
    pins: Result<EnginePins<'a>, String>,
    /// Stored engine IDs, or why they do not read.
    ids: Result<Vec<EngineIdRow>, String>,
    /// Per-slot exact version of its engine ID on this host — of the one its last run began on, where the build was put on another since
    /// (`RunEngine`, #760) —, plus fallback per engine when no slot of that engine sits on this host.
    slot_exact: BTreeMap<String, Option<String>>,
    /// Per-engine exact version list across `host`'s slots (empty when the host has no slots of that engine).
    host_exact: BTreeMap<String, Vec<Option<String>>>,
}

impl<'a> RunsAs<'a> {
    fn of(doc: &Document, runners: &'a RunnerRegistry, machine: &'a Value) -> Self {
        let host = HostIds::canonical(&Coerce::text(machine.get("id")));
        let pins = EnginePins::of(doc, runners).map_err(|refused| refused.message);
        let ids = EngineIds::rows(doc, runners).map_err(|refused| refused.message);
        let mut slot_exact = BTreeMap::new();
        let mut host_exact: BTreeMap<String, Vec<Option<String>>> = BTreeMap::new();
        if let Ok(rows) = &ids {
            let slots = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(Value::as_object);
            for (cell, slot) in slots.into_iter().flatten() {
                if !slot.is_object() || HostIds::canonical(&Coerce::text(slot.get("hostId"))) != host {
                    continue;
                }
                let Some(cfg) = slot.get("config").map(BuildFields::of_value).filter(|c| !c.is_empty()) else {
                    continue;
                };
                let (eng, exact) = match slot.get("engineId").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    Some(num) => match rows.iter().find(|r| r.number == num) {
                        Some(r) => (
                            r.engine.clone().unwrap_or_else(|| RunnerRegistry::runner_id(&cfg)),
                            r.version.exact().map(str::to_string),
                        ),
                        None => (RunnerRegistry::runner_id(&cfg), None),
                    },
                    None => {
                        let eng = RunnerRegistry::runner_id(&cfg);
                        let exact = rows
                            .iter()
                            .find(|r| r.engine.as_deref() == Some(eng.as_str()))
                            .and_then(|r| r.version.exact().map(str::to_string));
                        (eng, exact)
                    }
                };
                let moved = RunEngine::number_of(slot) != PeakKeep::engine_of(slot);
                let began = RunEngine::kept(slot).filter(|_| moved).and_then(|run| run.version);
                slot_exact.insert(cell.clone(), began.or_else(|| exact.clone()));
                let list = host_exact.entry(eng).or_default();
                if !list.contains(&exact) {
                    list.push(exact);
                }
            }
        }
        Self { machine, pins, ids, slot_exact, host_exact }
    }

    fn key_with(&self, engine: &str, picked: Option<&str>) -> Result<String, String> {
        let pins = self.pins.as_ref().map_err(Clone::clone)?;
        let _ids = self.ids.as_ref().map_err(Clone::clone)?;
        if ScoutVersion::older(&Coerce::str_of(self.machine.get("scoutVersion")), &ScoutStart::RUNS_VERSIONS) {
            return self.before(engine);
        }
        match EngineUse::of(self.machine.get("installedEngines"), engine, pins.pin(engine), picked) {
            EngineUse::Chosen { version, .. } | EngineUse::Pin { version, .. } => Ok(version),
            EngineUse::Missing { version } => {
                Err(format!("{engine} {version}, the version chosen for it, is not installed there whole"))
            }
            EngineUse::None { .. } => self.before(engine),
        }
    }

    fn key_for_cell(&self, cell: &str, engine: &str) -> Result<String, String> {
        let ids = self.ids.as_ref().map_err(Clone::clone)?;
        let picked = match self.slot_exact.get(cell) {
            Some(exact) => exact.as_deref(),
            None => ids.iter().find(|r| r.engine.as_deref() == Some(engine)).and_then(|r| r.version.exact()),
        };
        self.key_with(engine, picked)
    }

    fn matches_version(&self, engine: &str, kept_version: Option<&str>) -> Option<bool> {
        let ids = self.ids.as_ref().ok()?;
        let choices: Vec<Option<&str>> = match self.host_exact.get(engine) {
            Some(list) if !list.is_empty() => list.iter().map(Option::as_deref).collect(),
            _ => vec![ids.iter().find(|r| r.engine.as_deref() == Some(engine)).and_then(|r| r.version.exact())],
        };
        let mut any_unknown = false;
        for picked in choices {
            match self.key_with(engine, picked) {
                Ok(now) if kept_version == Some(now.as_str()) => return Some(true),
                Ok(_) => {}
                Err(_) => any_unknown = true,
            }
        }
        if any_unknown { None } else { Some(false) }
    }

    /// The line the machine says of `engine`'s build of before: llama.cpp's own server alone has one, its `--version`.
    fn before(&self, engine: &str) -> Result<String, String> {
        let line =
            if engine == "llama-server" { Coerce::stripped(self.machine.get("llamaBinaryVersion")) } else { String::new() };
        if line.is_empty() {
            return Err(format!("no version of {engine} is in use there, and it says no build of it from before"));
        }
        Ok(line)
    }

    /// Whether the engines added by link read: a fork the registry does not find is gone only then.
    fn links_read(&self) -> bool {
        self.pins.is_ok()
    }
}

/// A run of a cell as far as its load matters: its machine, its cell, the library's file it loads, the engine it loads it with.
struct Run {
    host: String,
    cell: String,
    file: String,
    /// The engine, by its runner's id in the registry.
    runner: String,
}

/// The memory of the loads that failed, read with the registry, the library's rows as last listed and this controller's clock.
pub struct LoadFailures<'a> {
    runners: &'a RunnerRegistry,
    rows: Option<&'a [Value]>,
    now: i64,
}

impl<'a> LoadFailures<'a> {
    /// The section of the topology that keeps it: `{host: {file: {runner: {version, error, line, at, size, mtime}}}}`.
    const SECTION: &'static str = "loadFailures";

    /// `rows`: the library's rows (ModelList), none before its first listing — then a failure cannot be told by its file, and is not kept.
    pub fn new(runners: &'a RunnerRegistry, rows: Option<&'a [Value]>, now: i64) -> Self {
        Self { runners, rows, now }
    }

    /// The row of the runner `id`, where its cells are llama.cpp's (`llama_config`: llama.cpp's own server, PrismML's fork, a fork added
    /// by link, #322) — their loader writes the lines `LoadErrors` reads, and their server says its window only once its model is loaded.
    /// None for a runner of other cells, and for an id the registry does not know: its stand-in is no runner.
    fn covered(&self, id: &str) -> Option<RunnerRow> {
        let row = *self.runners.get(id).row();
        (self.runners.knows(id) && row.llama_config).then_some(row)
    }

    /// The library's row of `file`; none for a file it does not list, and before its first listing.
    fn row(&self, file: &str) -> Option<&Value> {
        self.rows?.iter().find(|row| row.get("path").and_then(Value::as_str) == Some(file))
    }

    /// Whether the library lists `record`'s file as it was when its load failed — its size and its date; `None` while it does not list it.
    fn same_file(&self, file: &str, record: &Value) -> Option<bool> {
        let row = self.row(file)?;
        Some(["size", "mtime"].iter().all(|key| Coerce::whole(row.get(*key)) == Coerce::whole(record.get(*key))))
    }

    /// What `record` was kept by: its `version`. A record kept before #383's B2 says it as `build` — the line of llama.cpp's build of
    /// before, which is still the key of a machine of no version — and is read so until B7 takes the build of before away.
    fn version_of(record: &Value) -> Option<&str> {
        record.get("version").and_then(Value::as_str).or_else(|| record.get("build").and_then(Value::as_str))
    }

    /// Whether the machine's starts of `runner` run as `record` was kept by; `None` while that is not known — not known is not another.
    fn same_version(runs: &RunsAs<'_>, runner: &str, record: &Value) -> Option<bool> {
        runs.matches_version(runner, Self::version_of(record))
    }

    /// The run of cell `cell` of machine `host`, read off its slot: the file of its engine's model field, when the engine is covered and the
    /// file is the library's (a path of its own, not one of a machine). None of a build put on another engine while its process runs
    /// (`RunEngine`, #760): the run says nothing of that engine.
    fn run_of(&self, doc: &Document, host: &str, cell: &str) -> Option<Run> {
        let slot = doc.get("topology")?.get("serverSlots")?.get(cell)?;
        if HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) != host {
            return None;
        }
        let config = EngineIds::slot_config(doc, self.runners, slot);
        if config.is_empty() {
            return None;
        }
        let row = self.covered(&RunnerRegistry::runner_id(&config))?;
        if RunEngine::kept(slot).is_some_and(|run| run.engine != row.id) {
            return None;
        }
        let file = config.word_named(row.model_field?);
        let run = Run { host: host.to_string(), cell: cell.to_string(), file, runner: row.id.to_string() };
        (!run.file.is_empty() && !run.file.starts_with('/')).then_some(run)
    }

    /// Whether a report says this node's model loaded: it runs, and its server said its window — llama.cpp's says it only once loaded.
    fn loaded(node: &Value) -> bool {
        Coerce::truthy(node.get("running"))
            && Coerce::text(node.get("phase")) == "running"
            && Coerce::positive(node.get("ctxMax")).is_some()
    }

    /// What a report of machine `host` changes in the memory of the controller's document `doc`: `previous` the record before it, `report`
    /// the new one. A failed start whose log names a cause of its file is remembered; a run that loaded lifts the record of its file and
    /// engine; then whatever the report, the versions chosen for the machine or the library say is another version or another file is
    /// lifted.
    pub fn follow(&self, doc: &mut Document, host: &str, previous: &Value, report: &Value) {
        let host = HostIds::canonical(host);
        let runs = RunsAs::of(doc, self.runners, report);
        let before: BTreeMap<String, &Value> = AssemblyRuns::nodes(previous).into_iter().collect();
        let node_runs: Vec<(Run, &Value)> = AssemblyRuns::nodes(report)
            .into_iter()
            .filter_map(|(cell, node)| self.run_of(doc, &host, &cell).map(|run| (run, node)))
            .collect();
        let mut topology = Topology::of(doc);
        for (run, node) in node_runs {
            if Self::loaded(node) {
                Self::lift(&mut topology, &run.host, &run.file, &run.runner, "it loaded");
            } else if AssemblyRuns::newly_failed(before.get(&run.cell).copied(), node) {
                self.remember(&mut topology, &run, node, &runs);
            }
        }
        self.lift_stale(&mut topology, &host, &runs);
    }

    /// The failure of `run` that `node` reports, kept when its log names a cause of the file, the version its engine runs as on the
    /// machine is known (`runs`) and the library lists the file; said in the controller's log either way, so a failure not kept says why.
    fn remember(&self, topology: &mut Topology, run: &Run, node: &Value, runs: &RunsAs<'_>) {
        let crash = node.get("crash");
        let texts =
            [crash.and_then(|crash| crash.get("tail")), node.get("lastError"), crash.and_then(|crash| crash.get("reason"))];
        let texts = texts.map(Coerce::text);
        let Some(error) = LoadErrors::of(&texts.each_ref().map(String::as_str)) else {
            return;
        };
        let (host, file, runner) = (&run.host, &run.file, &run.runner);
        let known = runs.key_for_cell(&run.cell, runner).and_then(|version| {
            let row = self.row(file).ok_or_else(|| "the library lists no such file".to_string())?;
            Ok((version, row))
        });
        let (version, row) = match known {
            Ok(known) => known,
            Err(why) => {
                Log::line(&format!(
                    "[load-failures] {host}: {} did not load {file}: {} — not remembered: {why}",
                    run.cell, error.cause
                ));
                return;
            }
        };
        let record = json!({
            "version": version, "error": error.cause, "line": error.line, "at": self.now,
            "size": Coerce::whole(row.get("size")), "mtime": Coerce::whole(row.get("mtime")),
        });
        let files = Self::kept(topology.named(Self::SECTION), host);
        Self::kept(files, file).insert(runner.clone(), record);
        Log::line(&format!(
            "[load-failures] {host}: {} did not load {file} with {runner} {version}: {} — remembered",
            run.cell, error.cause
        ));
    }

    /// The map under `key` of `map`, made one where it is none.
    fn kept<'map>(map: &'map mut Map<String, Value>, key: &str) -> &'map mut Map<String, Value> {
        let said = map.entry(key.to_string()).or_insert_with(|| json!({}));
        if !said.is_object() {
            *said = json!({});
        }
        match said {
            Value::Object(fields) => fields,
            _ => unreachable!("it was made an object above"),
        }
    }

    /// The record of `file` loaded by `runner` on `host` lifted, `why` said; what is left empty goes with it. A memory that keeps nothing
    /// is not made for it: a report of a running cell writes nothing.
    fn lift(topology: &mut Topology, host: &str, file: &str, runner: &str, why: &str) {
        let Some(section) = topology.raw().get_mut(Self::SECTION).and_then(Value::as_object_mut) else {
            return;
        };
        let Some(files) = section.get_mut(host).and_then(Value::as_object_mut) else {
            return;
        };
        let lifted = files.get_mut(file).and_then(Value::as_object_mut).and_then(|runners| runners.shift_remove(runner));
        if lifted.is_none() {
            return;
        }
        if files.get(file).and_then(Value::as_object).is_some_and(Map::is_empty) {
            files.shift_remove(file);
        }
        if files.is_empty() {
            section.shift_remove(host);
        }
        Log::line(&format!("[load-failures] {host}: {file} with {runner} — lifted: {why}"));
    }

    /// The records of machine `host`: (file, runner, record), in the order they were kept.
    fn records(doc: &Document, host: &str) -> Vec<(String, String, Value)> {
        let files = doc.get(Self::SECTION).and_then(|section| section.get(host)).and_then(Value::as_object);
        files
            .into_iter()
            .flatten()
            .flat_map(|(file, runners)| {
                runners.as_object().into_iter().flatten().map(|(runner, record)| (file.clone(), runner.clone(), record.clone()))
            })
            .collect()
    }

    /// The records of `host` its machine or the library says are of another version or another file, lifted; and a record of no engine
    /// whose cells are llama.cpp's, while the engines added by link read.
    fn lift_stale(&self, topology: &mut Topology, host: &str, runs: &RunsAs<'_>) {
        for (file, runner, record) in Self::records(topology.raw(), host) {
            if self.covered(&runner).is_none() {
                if runs.links_read() {
                    Self::lift(topology, host, &file, &runner, "no engine whose cells are llama.cpp's");
                }
                continue;
            }
            if Self::same_version(runs, &runner, &record) == Some(false) {
                Self::lift(topology, host, &file, &runner, "its machine runs another version of it");
            } else if self.same_file(&file, &record) == Some(false) {
                Self::lift(topology, host, &file, &runner, "the library holds another file");
            }
        }
    }

    /// The failures that stand on `machine` (its host record), as the page reads them: `{file, runner, version, error, line, at}` — the
    /// ones of what its engine runs as there now and of the file the library lists as it was; the engine is its runner's id, and the page
    /// names it by the runner's row. `doc` is the admin document, read and never changed.
    pub fn standing(&self, doc: &Document, machine: &Value) -> Vec<Value> {
        let host = HostIds::canonical(&Coerce::text(machine.get("id")));
        let topology = doc.get("topology").and_then(Value::as_object);
        let records = topology.map_or_else(Vec::new, |topology| Self::records(topology, &host));
        // A machine of no record reads no versions: every machine's row asks, with every read of the board.
        if records.is_empty() {
            return Vec::new();
        }
        let runs = RunsAs::of(doc, self.runners, machine);
        records
            .into_iter()
            .filter_map(|(file, runner, record)| {
                self.covered(&runner)?;
                let stands =
                    Self::same_version(&runs, &runner, &record) != Some(false) && self.same_file(&file, &record) == Some(true);
                stands.then(|| {
                    json!({"file": file, "runner": runner, "version": Self::version_of(&record), "error": record.get("error"),
                           "line": record.get("line"), "at": record.get("at")})
                })
            })
            .collect()
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::fleet::reports::FleetReads;
    use crate::fleet::server_cells::VariantRun;
    use crate::models::model_list::ModelList;
    use crate::tests::{HandClock, TestApp, TestFolder};
    use crate::topology::nodes::TopologyNodes;
    use std::sync::Arc;

    const FILE: &str = "MiniCPM-o-4_5-gguf/openbmb/F16/MiniCPM-o-4_5-F16.gguf";
    const CELL: &str = "c3f9a02b1";
    /// The line a machine says of llama.cpp's build of before.
    const BUILD: &str = "version: 9947 (abc1234)";
    /// A version of llama.cpp's package beside the one it pins.
    const OTHER: &str = "b12854";
    const LINE: &str =
        "llama_model_load: error loading model: done_getting_tensors: wrong number of tensors; expected 1105, got 1097";
    const QUIT: &str = "server_run_i: exiting due to model loading error";

    /// A controller whose library holds FILE and whose machine `box` keeps one assembly of it, CELL, on `runner`.
    fn stand(name: &str, runner: &str) -> (TestFolder, Arc<HandClock>, Arc<App>) {
        let folder = TestFolder::new(&format!("load-failures-{name}"));
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        library(&app, b"GGUF of the issue");
        let slot = json!({"id": CELL, "hostId": "box", "config": {"RUNNER": runner, "MODEL_FILE": FILE}});
        app.admin.saving(|doc| Topology::of(doc).put_slot(CELL, slot));
        (folder, clock, app)
    }

    /// FILE written with `bytes`, and the library listed anew.
    fn library(app: &App, bytes: &[u8]) {
        let path = app.models_dir().join(FILE);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        ModelList::of(app).rows();
    }

    /// A report of machine `host`: what it says of its engines (`says`: its installs, its build of before, its scout) and its cells.
    fn report(host: &str, says: &Value, nodes: &[Value]) -> Value {
        let mut report = json!({"host": {"id": host, "name": host}, "llamaNodes": nodes});
        for (key, said) in Coerce::fields(says) {
            Coerce::put(&mut report, &key, said);
        }
        report
    }

    /// A machine that says nothing of its installs — a version of no package in use — and the line of llama.cpp's build of before ("" for
    /// none).
    fn before(build: &str) -> Value {
        json!({"llamaBinaryVersion": build})
    }

    /// A machine that holds `versions` of `engine` whole, and says no build of before.
    fn holding(engine: &str, versions: &[&str]) -> Value {
        let row = |version: &&str| json!({"engine": engine, "version": version, "state": "installed", "path": format!("/home/u/engines/{engine}/{version}")});
        json!({"installedEngines": versions.iter().map(row).collect::<Vec<_>>()})
    }

    /// What a machine `says`, and `key` said as `value` besides.
    fn and(mut says: Value, key: &str, value: &str) -> Value {
        Coerce::put(&mut says, key, json!(value));
        says
    }

    /// The version the package of `engine` pins.
    fn pin(app: &App, engine: &str) -> String {
        app.runners.plan(engine).expect("the package says a source").version().to_string()
    }

    /// The versions chosen for the machines, as /engines keeps them.
    fn choose(app: &App, choices: Value) {
        app.admin.saving(|doc| {
            if let Some(ver) = choices.get("box").and_then(|b| b.get("llama-server")).and_then(Value::as_str) {
                doc.insert(
                    "engineIds".to_string(),
                    json!({"next": 2, "ids": [
                        {"number": "E1", "name": null, "engine": "llama-server", "version": {"kind": "exact", "value": ver}, "place": 1}
                    ]}),
                );
            } else {
                doc.insert("engineIds".to_string(), choices);
            }
        });
    }

    /// CELL failed, its crash note's log ending in `tail`.
    fn failed(tail: &str) -> Value {
        json!({"id": CELL, "running": false, "phase": "error", "lastError": QUIT,
               "crash": {"count": 1, "at": "2026-11-16T12:00:00+04:00", "reason": QUIT, "tail": tail}})
    }

    /// CELL runs: its model loaded once its server says its window.
    fn running(window: Option<i64>) -> Value {
        json!({"id": CELL, "running": true, "phase": "running", "ctxMax": window})
    }

    fn heard(app: &App, report: &Value) {
        FleetReads::of(app).record(report, false).unwrap();
    }

    /// What the card of `box` says of its loads: its standing failures, or none at all.
    fn said(app: &App) -> Option<Value> {
        let hosts = FleetReads::of(app).hosts();
        let rows = TopologyNodes::of(app).rows(&json!({}), &hosts);
        rows.into_iter().find(|row| row["id"] == "box").and_then(|row| row.get("loadFailures").cloned())
    }

    /// What the store keeps of the loads; null for no memory at all.
    fn kept(app: &App) -> Value {
        app.admin
            .read(|doc| doc.get("topology").and_then(|topology| topology.get("loadFailures")).cloned().unwrap_or(Value::Null))
    }

    /// What the store keeps the failure of FILE with `runner` on `box` by; none for no record.
    fn kept_by(app: &App, runner: &str) -> Option<Value> {
        let kept = kept(app);
        let record = kept.get("box").and_then(|files| files.get(FILE)).and_then(|runners| runners.get(runner));
        record.map(|record| record["version"].clone())
    }

    /// The failure of the issue, heard from a machine that `says` so of its engines: a start of CELL that began loading, then failed.
    fn issue(app: &App, clock: &HandClock, says: &Value) {
        heard(app, &report("box", says, &[running(None)]));
        clock.pass(5);
        let tail = format!("{LINE}\nllama_model_load_from_file_impl: failed to load model\n{QUIT}");
        heard(app, &report("box", says, &[failed(&tail)]));
    }

    /// #383, B2: the failure is kept by the version its engine runs as on the machine — the package's, here, on a machine that holds
    /// versions alone and says no build of before, which kept nothing before (finding 3 of the plan).
    #[test]
    fn a_start_that_did_not_load_its_file_is_remembered_by_the_version_in_use_and_said() {
        let (folder, clock, app) = stand("issue", "llama-server");
        let pin = pin(&app, "llama-server");
        assert_eq!(said(&app), None, "negative: a file never tried has no word on its load — not checked, never «it loads»");
        issue(&app, &clock, &holding("llama-server", &[&pin]));
        let word = json!([{"file": FILE, "runner": "llama-server", "version": pin, "error": "wrong number of tensors", "line": LINE,
                           "at": 1_005}]);
        assert_eq!(said(&app), Some(word.clone()), "the machine's card says it, for the page's quant card and assemblies");
        let record = &kept(&app)["box"][FILE]["llama-server"];
        assert_eq!(
            (record["size"].clone(), record["version"].clone()),
            (json!(17), json!(pin)),
            "the file as the library listed it"
        );
        assert!(record["mtime"].as_i64().is_some_and(|mtime| mtime > 0), "{record}");
        app.admin.save().unwrap();
        drop(app);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        ModelList::of(&app).rows();
        assert_eq!(said(&app), Some(word), "it outlives a restart of the controller: the store keeps it");
    }

    /// #383, B2: a record stands while its engine runs as the same version on the machine — a build of before rebuilt beside it is not
    /// that version — and goes with another version in use: one chosen for the machine, or none once the version is taken off it, its
    /// starts on the build of before again.
    #[test]
    fn another_version_in_use_lifts_it_and_a_build_of_before_rebuilt_does_not() {
        let (_folder, clock, app) = stand("version", "llama-server");
        let pin = pin(&app, "llama-server");
        let says = and(holding("llama-server", &[&pin, OTHER]), "llamaBinaryVersion", BUILD);
        issue(&app, &clock, &says);
        assert_eq!(kept_by(&app, "llama-server"), Some(json!(pin)), "the version in use, not the build of before beside it");
        clock.pass(5);
        heard(&app, &report("box", &and(says.clone(), "llamaBinaryVersion", "version: 9950 (def5678)"), &[]));
        assert!(said(&app).is_some(), "negative: a build of before rebuilt is not what the assembly runs on");
        choose(&app, json!({"box": {"llama-server": OTHER}}));
        assert_eq!(said(&app), None, "another version chosen for the machine: the card says nothing at once");
        assert!(kept_by(&app, "llama-server").is_some(), "the store lets it go with the machine's next report");
        clock.pass(5);
        heard(&app, &report("box", &says, &[]));
        assert_eq!(kept(&app), json!({}), "lifted by itself");
        let (_folder, clock, app) = stand("taken-off", "llama-server");
        issue(&app, &clock, &and(holding("llama-server", &[&pin]), "llamaBinaryVersion", BUILD));
        clock.pass(5);
        heard(&app, &report("box", &and(holding("llama-server", &[]), "llamaBinaryVersion", BUILD), &[]));
        assert_eq!((said(&app), kept(&app)), (None, json!({})), "the version taken off: the build of before runs, another one");
    }

    /// #760: a build is put on another engine ID while it loads, and the load fails: it is the version that loaded it that did not, and nothing
    /// is said of the one its next start takes.
    #[test]
    fn a_load_that_failed_on_the_version_before_says_nothing_of_the_one_its_build_was_put_on() {
        let (_folder, clock, app) = stand("moved", "llama-server");
        let says = holding("llama-server", &[OTHER, "b12900"]);
        let row = |number: &str, version: &str, place: i64| json!({"number": number, "name": null, "engine": "llama-server", "version": {"kind": "exact", "value": version}, "place": place});
        let on = |number: &str| {
            app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot(CELL).unwrap(), "engineId", json!(number)));
        };
        app.admin.saving(|doc| {
            doc.insert("engineIds".to_string(), json!({"next": 3, "ids": [row("E1", OTHER, 1), row("E2", "b12900", 2)]}));
        });
        on("E1");
        heard(&app, &report("box", &says, &[running(None)]));
        on("E2");
        clock.pass(5);
        heard(&app, &report("box", &says, &[failed(&format!("{LINE}\n{QUIT}"))]));
        assert_eq!((said(&app), kept_by(&app, "llama-server")), (None, None), "b12900 was never asked to load it");
        heard(&app, &report("box", &says, &[running(None)]));
        heard(&app, &report("box", &says, &[failed(&format!("{LINE}\n{QUIT}"))]));
        assert_eq!(kept_by(&app, "llama-server"), Some(json!("b12900")), "its own start that failed is its own");
    }

    /// #778: a run with the passes of a check, and not the build's own, says nothing of the build's file, neither by a load that failed nor by one that
    /// went well.
    #[test]
    fn a_run_with_a_check_s_passes_says_nothing_of_its_build_s_file() {
        let (_folder, clock, app) = stand("check", "llama-server");
        let says = holding("llama-server", &[&pin(&app, "llama-server")]);
        let asked = || {
            drop(VariantRun::asked(&app, CELL, crate::domain::runner::CheckRun::Passes(3), || Ok(json!({"ok": true}))).unwrap())
        };
        asked();
        issue(&app, &clock, &says);
        assert_eq!((said(&app), kept(&app)), (None, Value::Null), "the build is started as before");
        VariantRun::over(&app, CELL);
        clock.pass(5);
        heard(&app, &report("box", &says, &[running(None)]));
        clock.pass(5);
        heard(&app, &report("box", &says, &[failed(&format!("{LINE}\n{QUIT}"))]));
        assert!(said(&app).is_some(), "negative: its own start that failed is its own");
        clock.pass(5);
        heard(&app, &report("box", &says, &[]));
        asked();
        clock.pass(5);
        heard(&app, &report("box", &says, &[running(Some(4_096))]));
        assert!(said(&app).is_some(), "and is not lifted by a line the build is not saved with");
        VariantRun::over(&app, CELL);
        clock.pass(5);
        heard(&app, &report("box", &says, &[running(Some(4_096))]));
        assert_eq!(said(&app), None);
    }

    /// #760: a build put on another engine while its process runs says nothing of that engine, neither by a load that failed nor by one that went well.
    #[test]
    fn a_run_says_nothing_of_the_engine_its_build_was_put_on_since() {
        let (_folder, clock, app) = stand("other-engine", "llama-server");
        let (mine, theirs) = (pin(&app, "llama-server"), pin(&app, "prism"));
        let mut says = holding("llama-server", &[&mine]);
        let prism = holding("prism", &[&theirs])["installedEngines"][0].clone();
        says["installedEngines"].as_array_mut().unwrap().push(prism);
        let on = |engine: &str| app.admin.saving(|doc| doc["topology"]["serverSlots"][CELL]["config"]["RUNNER"] = json!(engine));
        let quit = || failed(&format!("{LINE}\n{QUIT}"));
        heard(&app, &report("box", &says, &[running(None)]));
        on("prism");
        clock.pass(5);
        heard(&app, &report("box", &says, &[quit()]));
        assert_eq!((kept_by(&app, "prism"), kept_by(&app, "llama-server")), (None, None), "prism was never asked to load it");
        heard(&app, &report("box", &says, &[running(None)]));
        heard(&app, &report("box", &says, &[quit()]));
        assert_eq!(kept_by(&app, "prism"), Some(json!(theirs)), "negative: its own start that failed");
        on("llama-server");
        heard(&app, &report("box", &says, &[running(None)]));
        on("prism");
        heard(&app, &report("box", &says, &[running(Some(8192))]));
        assert_eq!(kept_by(&app, "prism"), Some(json!(theirs)), "llama.cpp loaded the file, and prism did not");
    }

    /// A machine of no version keys the failure by the line of llama.cpp's build of before, until #383's B7: another line lifts it, and a
    /// line not said is not another.
    #[test]
    fn a_machine_of_no_version_keys_it_by_its_build_of_before() {
        let (_folder, clock, app) = stand("build", "llama-server");
        issue(&app, &clock, &before(BUILD));
        assert_eq!(said(&app).map(|word| word[0]["version"].clone()), Some(json!(BUILD)), "the line of its build of before");
        clock.pass(5);
        heard(&app, &report("box", &before(""), &[failed(&format!("{LINE}\n{QUIT}"))]));
        let error = said(&app).map(|word| word[0]["error"].clone());
        assert_eq!(error, Some(json!("wrong number of tensors")), "negative: a build not said is not another build");
        clock.pass(5);
        heard(&app, &report("box", &before("version: 9950 (def5678)"), &[]));
        assert_eq!((said(&app), kept(&app)), (None, json!({})), "the machine's build of before is another: lifted by itself");
    }

    /// What the engine runs as on the machine is not known — no version in use and no build of before said, a version chosen for the
    /// machine and not installed there whole, stored choices that do not read —: no failure is kept by it, and none is lifted by it.
    #[test]
    fn what_is_not_known_keeps_nothing_and_lifts_nothing() {
        let (_folder, _clock, app) = stand("no-build", "llama-server");
        heard(&app, &report("box", &before(""), &[failed(LINE)]));
        assert_eq!(kept(&app), Value::Null, "negative: a machine that says neither gives the record nothing to be lifted by");
        let (_folder, clock, app) = stand("lost", "llama-server");
        let pin = pin(&app, "llama-server");
        let says = holding("llama-server", &[&pin]);
        issue(&app, &clock, &says);
        choose(&app, json!({"box": {"llama-server": OTHER}}));
        clock.pass(5);
        let mut again = failed(&format!("{LINE}\n{QUIT}"));
        Coerce::put(&mut again["crash"], "count", json!(2));
        heard(&app, &report("box", &says, &[again]));
        let word = said(&app).map(|word| (word[0]["version"].clone(), word[0]["at"].clone()));
        assert_eq!(
            word,
            Some((json!(pin), json!(1_005))),
            "negative: a version chosen and lacking runs nothing — it keeps no new failure and lifts none"
        );
        choose(&app, json!(["box"]));
        clock.pass(5);
        heard(&app, &report("box", &holding("llama-server", &[]), &[]));
        assert_eq!(kept_by(&app, "llama-server"), Some(json!(pin)), "negative: stored choices that do not read lift nothing");
        assert!(said(&app).is_some(), "and the card still says it");
    }

    /// A scout older than 2.63.0 runs llama.cpp's build of before whatever version is in use (`ScoutStart::RUNS_VERSIONS`): its failure is
    /// that build's.
    #[test]
    fn a_scout_that_runs_no_version_keys_it_by_its_build_of_before() {
        let (_folder, clock, app) = stand("old-scout", "llama-server");
        let says = and(holding("llama-server", &[&pin(&app, "llama-server")]), "llamaBinaryVersion", BUILD);
        issue(&app, &clock, &and(says.clone(), "scoutVersion", "2.62.0"));
        assert_eq!(kept_by(&app, "llama-server"), Some(json!(BUILD)), "what it runs: the build of before");
        clock.pass(5);
        heard(&app, &report("box", &and(says, "scoutVersion", "2.63.0"), &[]));
        assert_eq!(kept(&app), json!({}), "its scout updated runs the version in use, another one: lifted");
    }

    /// #383, B2: every engine whose cells are llama.cpp's is read, each by the version it runs as — PrismML's fork and a fork added by link
    /// as llama.cpp's own server —, and an engine of other cells remembers nothing, whatever its log says.
    #[test]
    fn every_engine_whose_cells_are_llama_cpp_s_is_read_and_no_other() {
        let (_folder, clock, app) = stand("prism", "prism");
        let prism = pin(&app, "prism");
        issue(&app, &clock, &holding("prism", &[&prism]));
        let word = said(&app).map(|word| (word[0]["runner"].clone(), word[0]["version"].clone()));
        assert_eq!(word, Some((json!("prism"), json!(prism))), "PrismML's fork, by its version in use");
        let (_folder, clock, app) = stand("prism-before", "prism");
        issue(&app, &clock, &before(BUILD));
        assert_eq!(kept(&app), Value::Null, "negative: PrismML's runtime of before names no build, and llama.cpp's is not its");
        let (folder, clock, app) = stand("fork", "sierra-fork");
        let link = json!({"url": "https://example.org/sierra-fork.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
        let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link,
                           "package": crate::domain::runner::LINKED_FORK});
        app.admin.saving(|doc| doc.insert("addedEngines".to_string(), json!({"sierra-fork": entry})));
        issue(&app, &clock, &holding("sierra-fork", &["v1"]));
        assert_eq!(
            kept_by(&app, "sierra-fork"),
            Some(json!("v1")),
            "a fork added by link (#322), by the version its package pins"
        );
        app.admin.saving(|doc| doc.insert("addedEngines".to_string(), json!(["sierra-fork"])));
        app.admin.save().unwrap();
        drop(app);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        ModelList::of(&app).rows();
        heard(&app, &report("box", &holding("sierra-fork", &["v1"]), &[]));
        assert_eq!(
            kept_by(&app, "sierra-fork"),
            Some(json!("v1")),
            "negative: a fork the registry does not know while the engines added by link do not read is not known gone"
        );
        app.admin.saving(|doc| doc.shift_remove("addedEngines"));
        clock.pass(5);
        heard(&app, &report("box", &holding("sierra-fork", &["v1"]), &[]));
        assert_eq!(kept(&app), json!({}), "the engine taken away: no engine whose cells are llama.cpp's");
        let (_folder, clock, app) = stand("vllm", "vllm");
        issue(&app, &clock, &holding("vllm", &[&pin(&app, "vllm")]));
        assert_eq!(kept(&app), Value::Null, "negative: an engine of other cells remembers nothing, whatever its log says");
    }

    /// A record kept before #383's B2 said its key as `build`, the line of llama.cpp's build of before: it is read by it — it stands on
    /// that build, said as its version, and goes with a version in use.
    #[test]
    fn a_record_kept_before_the_version_key_is_read_by_its_build() {
        let (_folder, clock, app) = stand("kept-before", "llama-server");
        let row = ModelList::of(&app).rows().iter().find(|row| row["path"] == FILE).cloned().unwrap();
        let record = json!({"build": BUILD, "error": "wrong number of tensors", "line": LINE, "at": 900, "size": row["size"],
                            "mtime": row["mtime"]});
        app.admin.saving(|doc| {
            Topology::of(doc).named(LoadFailures::SECTION).insert("box".to_string(), json!({FILE: {"llama-server": record}}));
        });
        heard(&app, &report("box", &before(BUILD), &[]));
        assert_eq!(said(&app).map(|word| word[0]["version"].clone()), Some(json!(BUILD)), "it stands on that build");
        clock.pass(5);
        heard(&app, &report("box", &holding("llama-server", &[&pin(&app, "llama-server")]), &[]));
        assert_eq!(kept(&app), json!({}), "a version in use is another: lifted");
    }

    #[test]
    fn a_failure_that_is_not_the_file_s_is_not_remembered() {
        let memory = "llama_model_load: error loading model: unable to allocate CUDA0 buffer\nllama_model_load_from_file_impl: failed to load model";
        let (_folder, clock, app) = stand("memory", "llama-server");
        let says = holding("llama-server", &[&pin(&app, "llama-server")]);
        heard(&app, &report("box", &says, &[failed(memory)]));
        assert_eq!(
            (said(&app), kept(&app)),
            (None, Value::Null),
            "negative: memory was the start's — another place may load the file"
        );
        clock.pass(5);
        heard(&app, &report("box", &says, &[running(Some(8192))]));
        assert_eq!(kept(&app), Value::Null, "negative: a run that loaded makes no memory where none is kept");
        let (_folder, clock, app) = stand("unlisted", "llama-server");
        std::fs::remove_file(app.models_dir().join(FILE)).unwrap();
        clock.pass(5);
        assert!(ModelList::of(&app).rows().iter().all(|row| row["path"] != FILE));
        heard(&app, &report("box", &holding("llama-server", &[&pin(&app, "llama-server")]), &[failed(LINE)]));
        assert_eq!(kept(&app), Value::Null, "negative: a file the library does not list has no card to say it on");
    }

    #[test]
    fn another_file_lifts_it_and_a_file_not_listed_hides_it() {
        let (_folder, clock, app) = stand("file", "llama-server");
        let says = holding("llama-server", &[&pin(&app, "llama-server")]);
        issue(&app, &clock, &says);
        clock.pass(5);
        library(&app, b"GGUF downloaded again, whole");
        assert_eq!(said(&app), None, "the library lists another file: the card says nothing at once");
        assert!(kept(&app)["box"][FILE].is_object(), "the store lets it go with the machine's next report");
        heard(&app, &report("box", &says, &[]));
        assert_eq!(kept(&app), json!({}), "lifted by itself");
        let (_folder, clock, app) = stand("unlisted-later", "llama-server");
        issue(&app, &clock, &says);
        std::fs::remove_file(app.models_dir().join(FILE)).unwrap();
        clock.pass(5);
        ModelList::of(&app).rows();
        heard(&app, &report("box", &says, &[]));
        assert_eq!(said(&app), None, "a file the library does not list has no card");
        assert!(kept(&app)["box"][FILE].is_object(), "negative: not listed is not another file — it is kept");
    }

    #[test]
    fn a_run_that_loads_the_file_with_its_engine_lifts_it_and_no_other() {
        let (_folder, clock, app) = stand("loaded", "llama-server");
        let says = holding("llama-server", &[&pin(&app, "llama-server")]);
        issue(&app, &clock, &says);
        let far = json!({"id": "c4b4b4b4b", "hostId": "far", "config": {"MODEL_FILE": FILE}});
        let prism = json!({"id": "c5c5c5c5c", "hostId": "box", "config": {"RUNNER": "prism", "MODEL_FILE": FILE}});
        app.admin.saving(|doc| {
            Topology::of(doc).put_slot("c4b4b4b4b", far);
            Topology::of(doc).put_slot("c5c5c5c5c", prism);
        });
        let up = |id: &str| json!({"id": id, "running": true, "phase": "running", "ctxMax": 8192});
        clock.pass(5);
        heard(&app, &report("far", &says, &[up("c4b4b4b4b")]));
        heard(&app, &report("box", &says, &[up("c5c5c5c5c"), running(None)]));
        assert!(said(&app).is_some(), "negative: another machine, another engine and a run still loading lift nothing");
        clock.pass(5);
        heard(&app, &report("box", &says, &[running(Some(8192))]));
        assert_eq!((said(&app), kept(&app)), (None, json!({})), "its server said its window: the file loaded with that engine");
    }

    #[test]
    fn a_failure_after_a_failure_is_heard_and_one_said_twice_is_one() {
        let memory = "llama_model_load: error loading model: unable to allocate CUDA0 buffer";
        let (_folder, clock, app) = stand("again", "llama-server");
        let says = holding("llama-server", &[&pin(&app, "llama-server")]);
        heard(&app, &report("box", &says, &[failed(memory)]));
        clock.pass(60);
        let mut again = failed(&format!("{LINE}\n{QUIT}"));
        Coerce::put(&mut again["crash"], "count", json!(2));
        heard(&app, &report("box", &says, &[again.clone()]));
        let at = |app: &App| said(app).map(|word| word[0]["at"].clone());
        assert_eq!(at(&app), Some(json!(1_060)), "a start that failed again, heard between two reports");
        clock.pass(5);
        heard(&app, &report("box", &says, &[again]));
        assert_eq!(at(&app), Some(json!(1_060)), "negative: the same failure said again is not a new one");
    }
}
