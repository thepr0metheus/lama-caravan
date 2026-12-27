//! The fleet's cells as the board draws them.

use super::card_names::StartCards;
use crate::app::App;
use crate::common::window::Windows;
use crate::config::args::LlamaArgs;
use crate::config::builder::CellCommand;
use crate::domain::aliases::{BuildRoles, BuildValues};
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::RunnerRegistry;
use crate::fleet::build_line::BuildLine;
use crate::fleet::cell_assets::CellAssets;
use crate::fleet::cell_doorway::CellDoorway;
use crate::fleet::cell_talk::SavedLine;
use crate::fleet::cell_words::CellWords;
use crate::fleet::controller_machine::ControllerMachine;
use crate::fleet::deleted_runs::DeletedRuns;
use crate::fleet::launch_files::LaunchFiles;
use crate::fleet::machine_cells::SlotModel;
use crate::fleet::machine_runs::LastStops;
use crate::fleet::remote_cells::RemoteCells;
use crate::fleet::server_cells::{AssemblyRuns, RunEngine, ServerCells, VariantRun};
use crate::fleet::set_provenance::SetProvenance;
use crate::fleet::start_refusal::StartRefusal;
use crate::models::checkpoints::ModelCheckpoints;
use crate::models::locator::Locations;
use crate::models::model_list::ModelList;
use crate::models::watch::ModelWatch;
use crate::monitoring::MachineState;
use crate::paths::CONTROLLER_HOST_ID;
use crate::store::base::Document;
use crate::store::topology::Topology;
use os::Host;
use rules::{AliasRole, Coerce};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

mod slot_facts;

mod live;
mod outputs;
mod run_model;
use live::LiveRow;
pub use outputs::FleetCells;

/// What a parked cell's weights weigh on disk, for a while, and the memory the plan of its build calculates (`calc`, #712).
#[derive(Default)]
pub struct SlotSizeMemory {
    held: Mutex<BTreeMap<String, (i64, f64)>>,
    pub(crate) calc: crate::fleet::ram_plan::peak::calc::PeakCalcMemory,
}

impl SlotSizeMemory {
    /// How long a figure kept of a slot stands: five minutes, seconds. The one time of both memories — a size read off a disk and a plan's
    /// figure read off a machine's report move slowly, and a reading of the board must not work either out again.
    pub(crate) const LIFE_S: f64 = 300.0;
}

/// The cells of this controller's fleet.
pub struct TopologyServer<'app> {
    app: &'app App,
}

impl<'app> TopologyServer<'app> {
    const STARTUP_PHASES: [&'static str; 3] = ["resolving", "downloading", "loading"];

    /// The reading of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// A size, or none.
    pub fn positive_int(value: Option<&Value>) -> Option<i64> {
        value.filter(|said| !said.is_boolean() && !said.is_null()).and_then(Coerce::int).filter(|number| *number > 0)
    }

    /// A cell that does not run: no port — the scout leases one when it starts (Papyrus `caravan-scout-port-lease`).
    fn parked_row(&self, cell: &str, slot: &Value, client: &Value, reading: &ServerReading<'_>) -> Value {
        let host_id = Coerce::text(slot.get("hostId"));
        let config = Self::config_of(slot);
        let model_path = SlotModel::path(self.app, slot);
        let runner = self.app.runners.for_config(&config);
        let is_command = runner.row().command_path;
        let phase = if SlotModel::configured(self.app, slot) { "stopped" } else { "reserved" };
        let cells = CellCommand::of(self.app);
        let trained = self.trained_of(&cells, &model_path, reading.models_dir);
        let (boot_enabled, boot_supported) = Self::boot_fields(client, cell);
        let name = {
            let said = Coerce::text(client.get("name"));
            if said.is_empty() { host_id.clone() } else { said }
        };
        let ip = Coerce::stripped(client.get("ip"));
        json!({
            "id": format!("slot:{cell}"), "cellId": cell,
            "name": name, "port": null, "host": ip,
            "model": ModelCheckpoints::display_name(&model_path),
            "cellLabel": runner.artifact_label(&config, reading.quant_words),
            "cellMeta": self.cell_meta(None, &config, is_command),
            "modelPath": model_path,
            "modelStore": self.launch_in_library(&config, &model_path, reading.config, reading.locations),
            "launchFresh": LaunchFiles::new(&config, &model_path).fresh(reading.fresh_report, reading.models_dir),
            "mmproj": Coerce::text(config.get(Field::MMPROJ_FILE)),
            "specDraft": Coerce::text(config.get(Field::SPEC_DRAFT_MODEL_FILE)),
            // absent-ok: a build that names no draft type shows none.
            "specType": BuildRoles::of(runner.row(), &config).word(AliasRole::DraftType).unwrap_or_default(),
            "status": {"phase": phase}, "service": "", "gpuIndexes": [], "isRemote": true, "isController": false, "isSlot": true,
            "clientId": host_id, "clientIp": ip,
            "gpuName": reading.starts.name(cell, Some(slot), client), "modalities": null, "phase": phase,
            "downloadedBytes": 0, "totalBytes": 0, "downloadingFile": "",
            "ctxMax": self.slot_ctx_max(&config, trained), "ctxServed": null, "ctxTrained": trained,
            "modelSizeBytes": Self::file_of(&model_path, reading.models_dir, reading.locations, self.app),
            "promptTps": null, "genTps": null, "requestsProcessing": null, "vllmStats": null,
            "slotConfig": config,
            // The values of a build on values by alias ID, as kept (#651 step 5): the build form edits and saves them. Null for a build
            // on its fields.
            "slotValues": slot.get(BuildValues::KEY),
            // The engine ID the build is kept on (#650 step 4): the build form picks an ID, not an engine. Null where none is kept.
            "engineId": EngineIds::kept_number(slot),
            // The last set this cell was launched from (issue #205): the record's mark beside its config, null when none is kept.
            "setProvenance": SetProvenance::kept(Some(slot)),
            // The last refusal of its start (issue #346): null when none is kept.
            "startRefusal": StartRefusal::kept(Some(slot)),
            "cacheModels": Coerce::truthy(slot.get("cacheModels")),
            "commandHistory": ServerCells::commands_before(Some(slot)),
            "savedCommand": if is_command { self.saved_command(Some(slot), &config) } else { String::new() },
            "bootEnabled": boot_enabled, "bootSupported": boot_supported,
            "pid": null, "lastError": "", "crash": null,
            // When its last run ended, as this controller heard it (issue #158): the page says it of a stopped assembly, and the strip of its card
            // shows the same run (`LastStops`, #737).
            "lastStop": reading.runs.word(cell, slot),
        })
    }

    /// The whole answer: the machine of the controller, and every cell.
    pub fn state(&self) -> Value {
        // absent-ok: an unreadable config reads as the defaults here: what it would break is said on the page that shows it.
        let config = self.app.parse_config().unwrap_or_default();
        let gpu_read = MachineState::of(self.app).gpu_state();
        let raw_gpus = Coerce::list(gpu_read.get("gpus"));
        let gpu_error: String =
            if raw_gpus.is_empty() { Coerce::text(gpu_read.get("error")).chars().take(200).collect() } else { String::new() };
        let gpus: Vec<Value> = raw_gpus
            .iter()
            .enumerate()
            .map(|(at, gpu)| {
                let mut row = gpu.clone();
                if row.get("index").is_none() {
                    Coerce::put(&mut row, "index", json!(at));
                }
                row
            })
            .collect();
        json!({
            "id": CONTROLLER_HOST_ID,
            "hostname": ControllerMachine::name(&Host::name()),
            "ip": self.app.paths.topology_server_ip,
            "gpus": gpus,
            "gpuError": gpu_error,
            "llamaServers": self.fleet_servers(&config),
        })
    }

    /// Whether a cell of these fields runs a command.
    fn is_command(&self, config: &BuildFields) -> bool {
        self.app.runners.for_config(config).row().command_path
    }

    /// The fields the board keeps of a build.
    fn config_of(slot: &Value) -> BuildFields {
        slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value)
    }

    /// What a machine's cell says of itself as a row to draw; `None` for a cell with nothing to say yet, or a report that names no cell.
    fn live_row_of<'row>(client: &'row Value, node: &'row Value, slots: &'row Map<String, Value>) -> Option<LiveRow<'row>> {
        let mut phase = Coerce::text(node.get("phase"));
        let running = Coerce::truthy(node.get("running"));
        if phase.is_empty() && !Coerce::stripped(node.get("lastError")).is_empty() {
            phase = "error".to_string();
        }
        // A run of a check that fell is no word on the build, which stands as one that is stopped (#778).
        if VariantRun::marked(node).is_some() && AssemblyRuns::failed(node) {
            return None;
        }
        if !running && !Self::STARTUP_PHASES.contains(&phase.as_str()) && phase != "error" {
            return None;
        }
        let ip = Coerce::stripped(client.get("ip"));
        if ip.is_empty() {
            return None;
        }
        let cell = ServerCells::node_cell(node)?;
        // The port the scout leased this run, while it holds one; none is said as none.
        let port = node.get("port").filter(|port| Coerce::truthy(Some(*port))).cloned().unwrap_or(Value::Null);
        let slot = slots.get(&cell);
        let config = slot.and_then(|slot| slot.get("config")).map_or_else(Map::new, Coerce::fields);
        Some(LiveRow { client, node, slot, config: BuildFields::of_map(config), cell, port, ip, phase, running })
    }

    /// The cells of a machine's report; a report of before names one, or none.
    fn nodes_of(client: &Value) -> Vec<&Value> {
        match client.get("llamaNodes").and_then(Value::as_array).filter(|nodes| !nodes.is_empty()) {
            Some(nodes) => nodes.iter().collect(),
            None => client.get("llamaNode").filter(|node| Coerce::truthy(Some(*node))).into_iter().collect(),
        }
    }

    /// The cells the machines report that have a row to draw, but for the runs of deleted builds that have none, each by its machine and its cell (`gone`).
    fn live_rows<'row>(hosts: &'row Document, slots: &'row Document, gone: &BTreeSet<(String, String)>) -> Vec<LiveRow<'row>> {
        let nodes =
            hosts.iter().flat_map(|(host, client)| Self::nodes_of(client).into_iter().map(move |node| (host, client, node)));
        nodes
            .filter_map(|(host, client, node)| Some((host, Self::live_row_of(client, node, slots)?)))
            .filter(|(host, row)| !gone.contains(&((*host).clone(), row.cell.clone())))
            .map(|(_, row)| row)
            .collect()
    }

    /// The builds only the board keeps: those with no row of `live`.
    fn parked<'row>(slots: &'row Document, live: &[LiveRow<'_>]) -> impl Iterator<Item = (&'row String, &'row Value)> {
        let live: BTreeSet<String> = live.iter().map(|row| row.cell.clone()).collect();
        slots.iter().filter(move |(cell, _)| !live.contains(*cell))
    }

    /// Whether a build is kept on an engine ID.
    fn on_an_id(slot: &Value) -> bool {
        slot.get("engineId").and_then(Value::as_str).is_some_and(|id| !id.is_empty())
    }

    /// The fields of a build on an engine ID as they are shown and read, in the place of those it keeps.
    fn project_config(&self, doc: &Document, slot: &mut Value) {
        let config = EngineIds::slot_config(doc, &self.app.runners, slot).into_map();
        Coerce::put(slot, "config", Value::Object(config));
    }

    fn project_slots(&self, doc: &Document, slots: &mut Map<String, Value>) -> BTreeMap<String, Value> {
        // Compare the stored build before the engine projects its values into display-only fields.
        let running = Topology::hosts_in(doc)
            .into_iter()
            .flat_map(|hosts| hosts.values())
            .flat_map(AssemblyRuns::nodes)
            .filter(|(_, node)| AssemblyRuns::up(node))
            .map(|(cell, _)| cell)
            .collect::<std::collections::BTreeSet<_>>();
        let fields =
            (!running.is_empty()).then(|| crate::domain::assembly::AssemblyFields::read(&self.app.runners).ok()).flatten();
        let mut lines = BTreeMap::new();
        for (cell, slot) in slots {
            if running.contains(cell)
                && let Some(pending) = fields.as_ref().and_then(|fields| RunEngine::restart_pending(doc, fields, slot))
            {
                Coerce::put(slot, "restartPending", json!(pending));
            }
            if Self::on_an_id(slot) {
                if let Some(line) = SavedLine::of(self.app, doc, slot) {
                    lines.insert(cell.clone(), line.form());
                }
                self.project_config(doc, slot);
            }
        }
        lines
    }

    /// The cells the machines report, then the ones only the board keeps. A kept build on an engine ID with its own line (#721) says the
    /// line as the build window reads it (`ownLine`, `OwnLine::form`): whether its start is refused now and why, at every reading — the
    /// board withholds such a start and says why (the review of !1202, finding 4). The last refused start stays `startRefusal`, history.
    fn fleet_servers(&self, config: &BuildFields) -> Vec<Value> {
        let (hosts, slots, lines, starts, gone) = self.app.admin.change(|doc| {
            let (hosts, mut slots) = {
                let mut topology = Topology::of(doc);
                (topology.hosts().clone(), topology.slots().clone())
            };
            let lines = self.project_slots(doc, &mut slots);
            (hosts, slots, lines, StartCards::read(self.app, doc), DeletedRuns::without_a_row(self.app, doc))
        });
        let models_dir = self.app.models_dir_of(config);
        let locations = ModelList::locations(self.app, false);
        let fresh_report = ModelWatch::of(self.app).report();
        let reading = ServerReading {
            config,
            models_dir: &models_dir,
            locations: &locations,
            fresh_report: &fresh_report,
            quant_words: &ModelCheckpoints::FORMAT_HINTS,
            starts: &starts,
            runs: &LastStops::of(self.app),
            checked: &self.app.on_demand.wishes.as_saved(),
        };
        let live = Self::live_rows(&hosts, &slots, &gone);
        let mut servers = Vec::new();
        for row in &live {
            let mut said = self.live_row(row, &reading);
            let pending = row.slot.filter(|_| AssemblyRuns::up(row.node)).and_then(|slot| slot.get("restartPending"));
            Coerce::put(&mut said, "restartPending", json!(pending));
            servers.push(said);
        }
        let empty = json!({});
        for (cell, slot) in Self::parked(&slots, &live) {
            let host_id = Coerce::text(slot.get("hostId"));
            servers.push(self.parked_row(cell, slot, hosts.get(&host_id).unwrap_or(&empty), &reading));
        }
        for row in &mut servers {
            if let Some(line) = lines.get(&Coerce::text(row.get("cellId"))) {
                Coerce::put(row, "ownLine", line.clone());
            }
        }
        servers
    }

    /// Each row of `server_obj` with the cell it repeats, `sameAs`: another cell of its machine that keeps the same assembly (issue #110),
    /// by the controller's rule (`ServerCells::repeated_assemblies`), so the page marks such a copy and holds no rule of its own (issue
    /// #122); null for a cell that repeats none.
    pub fn mark_repeats(server_obj: &mut Value, repeats: &BTreeMap<String, String>) {
        for row in server_obj.get_mut("llamaServers").and_then(Value::as_array_mut).into_iter().flatten() {
            let said = repeats.get(&Coerce::text(row.get("cellId"))).map_or(Value::Null, |other| json!(other));
            Coerce::put(row, "sameAs", said);
        }
    }

    /// `(host, port)` → the window each running cell serves, keyed as a router output names it.
    pub fn served_windows(server_obj: &Value) -> BTreeMap<(String, i64), i64> {
        let mut found = BTreeMap::new();
        for row in server_obj.get("llamaServers").and_then(Value::as_array).into_iter().flatten().filter(|row| row.is_object()) {
            let (Some(port), Some(window)) = (Self::positive_int(row.get("port")), Self::positive_int(row.get("ctxServed")))
            else {
                continue;
            };
            let ip = Coerce::stripped(row.get("clientIp"));
            if !ip.is_empty() {
                found.insert((ip, port), window);
            }
        }
        found
    }

    /// A window a served cell's props state: one fact, in `Windows`.
    pub fn declared(entry: &Value) -> Option<i64> {
        Windows::declared(entry)
    }
}

/// What every row of the answer reads.
struct ServerReading<'read> {
    config: &'read BuildFields,
    models_dir: &'read Path,
    locations: &'read Locations,
    fresh_report: &'read Value,
    quant_words: &'read [&'read str],
    /// Where each kept build's start goes.
    starts: &'read StartCards<'read>,
    /// When each ran last.
    runs: &'read LastStops,
    /// Those a check of the nominations asks as they are saved (#778).
    checked: &'read BTreeSet<String>,
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::live::{LiveFacts, LiveHealth};
    use super::*;
    use crate::tests::{HandClock, TestApp, TestFolder};

    #[test]
    fn a_running_cell_s_row_says_nothing_of_an_address_of_its_own() {
        let folder = TestFolder::new("row-port");
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        // A machine that said no scout address: nothing reaches its cells, and the row does not guess.
        let client = json!({"id": "box", "ip": "127.0.0.1"});
        let node = json!({"port": 1, "phase": "running", "running": true, "firewall": {"state": "restricted"}});
        let slots = Map::new();
        let row = TopologyServer::live_row_of(&client, &node, &slots).unwrap();
        let facts = LiveFacts {
            is_command: false,
            slot_model: String::new(),
            model_path: String::new(),
            health: LiveHealth { body: None, phase: String::new(), word: None, unsaid: false },
            effective: "running".to_string(),
            note: "",
            modalities: None,
            crash: None,
            model_name: String::new(),
            meta: Map::new(),
            trained: None,
        };
        let cells = TopologyServer::of(&app);
        let progress = cells.live_progress(&row, &facts);
        for gone in ["reachable", "firewall"] {
            assert!(
                progress.get(gone).is_none(),
                "negative: a cell listens on its machine's loopback, whom its port lets in is no word of the board's: {gone}"
            );
        }
        clock.pass(20);
        let health = cells.live_health(&row, false, None);
        assert_eq!(health.word, None, "no way to the cell: its health is not known, and not drawn as down");
    }

    /// The facts of a running cell that say nothing more: what a row's second half is drawn with where the test asks one thing of it.
    fn running_facts() -> LiveFacts {
        LiveFacts {
            is_command: false,
            slot_model: String::new(),
            model_path: String::new(),
            health: LiveHealth { body: None, phase: String::new(), word: None, unsaid: false },
            effective: "running".to_string(),
            note: "",
            modalities: None,
            crash: None,
            model_name: String::new(),
            meta: Map::new(),
            trained: None,
        }
    }

    /// #651 step 5: a running cell's row carries the values of its build by alias ID, as kept; a build on its fields, and a cell no build
    /// keeps, say null.
    #[test]
    fn a_running_cell_carries_the_values_of_its_build() {
        let folder = TestFolder::new("row-values");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let client = json!({"id": "box", "ip": "127.0.0.1"});
        let node = json!({"id": "c22004", "port": 22004, "phase": "running", "running": true});
        let values = json!({"u-window": "16384"});
        let said = |kept: Option<Value>| {
            let slots: Map<String, Value> = kept.into_iter().map(|slot| ("c22004".to_string(), slot)).collect();
            let row = TopologyServer::live_row_of(&client, &node, &slots).unwrap();
            TopologyServer::of(&app).live_progress(&row, &running_facts())["slotValues"].clone()
        };
        let config = json!({"MODEL_FILE": "m.gguf"});
        assert_eq!(said(Some(json!({"hostId": "box", "config": config, BuildValues::KEY: values}))), values, "as kept");
        assert_eq!(said(Some(json!({"hostId": "box", "config": config}))), Value::Null, "negative: a build on its fields");
        assert_eq!(said(None), Value::Null, "negative: a cell no build keeps");
    }

    /// Issue #772: the record's `model` may be of the engine the build was on before, a file of llama.cpp beside the settings of vLLM. The
    /// card of a run names the model of the engine the build is on, as the card of a stopped one does.
    #[test]
    fn a_running_cell_names_the_model_of_its_engine_as_a_parked_one_does() {
        let folder = TestFolder::new("row-engine-model");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let node = json!({"id": "c22007", "port": 22007, "phase": "running", "running": true});
            topology.hosts().insert("box".to_string(), json!({"id": "box", "ip": "127.0.0.1", "llamaNodes": [node]}));
            let config = json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/Second", "MODEL_FILE": ""});
            for id in ["c22007", "c22008"] {
                topology.put_slot(id, json!({"hostId": "box", "model": "maker/first.gguf", "config": config}));
            }
        });
        let rows = TopologyServer::of(&app).state()["llamaServers"].clone();
        let said = |id: &str, word: &str| rows.as_array().unwrap().iter().find(|row| row["cellId"] == id).unwrap()[word].clone();
        assert_eq!((said("c22007", "id"), said("c22008", "id")), (json!("remote:c22007"), json!("slot:c22008")), "one runs");
        for word in ["model", "modelPath"] {
            assert_eq!(said("c22007", word), said("c22008", word), "{word}: {rows}");
        }
        assert_eq!(said("c22007", "modelPath"), json!("maker/Second"), "not the file of the engine before: {rows}");
    }

    /// Issue #772: the settings name no model and the record still names one, as a release of before left it. The form of the build shows no model and
    /// its start is refused: its row says the same, whether the build stands or its start failed. A typed command has no field of a model, and its record's
    /// word is its model.
    #[test]
    fn a_build_whose_settings_name_no_model_has_none_in_its_row() {
        let folder = TestFolder::new("row-no-model");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let typed = json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": "/srv/run --threads 8"});
        for (config, model, phase) in [
            (json!({"RUNNER": "vllm", "VLLM_MODEL": ""}), "", "reserved"),
            (json!({"RUNNER": "llama-server", "MODEL_FILE": ""}), "", "reserved"),
            (json!({"RUNNER": "llama-server", "CTX_SIZE": "8192"}), "", "reserved"),
            (typed, "first.gguf", "stopped"),
        ] {
            app.admin.saving(|doc| {
                let mut topology = Topology::of(doc);
                let node = json!({"id": "c22007", "port": 22007, "phase": "error", "running": false});
                topology.hosts().insert("box".to_string(), json!({"id": "box", "ip": "127.0.0.1", "llamaNodes": [node]}));
                for id in ["c22007", "c22008"] {
                    topology.put_slot(id, json!({"hostId": "box", "model": "maker/first.gguf", "config": config}));
                }
            });
            let rows = TopologyServer::of(&app).state()["llamaServers"].clone();
            let row = |id: &str| rows.as_array().unwrap().iter().find(|row| row["id"] == id).unwrap().clone();
            let path = if model.is_empty() { "" } else { "maker/first.gguf" };
            for id in ["slot:c22008", "remote:c22007"] {
                assert_eq!((&row(id)["model"], &row(id)["modelPath"]), (&json!(model), &json!(path)), "{id}: {config}");
            }
            assert_eq!(row("slot:c22008")["phase"], json!(phase), "{config}");
        }
    }

    /// Issue #772: of a start a machine names what was asked for, and of a command the first letters of its line. The row of a cell with a record names
    /// the model of that record until the cell runs, and where the machine's words may be a line. The page calls a build of no model by its own command,
    /// as it calls a parked one.
    #[test]
    fn a_cell_that_only_starts_names_the_model_of_its_record() {
        let folder = TestFolder::new("row-of-a-start");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let said = |running: bool, path: &str, config: &Value| {
            app.admin.saving(|doc| {
                let mut topology = Topology::of(doc);
                let phase = if running { "running" } else { "error" };
                let node = json!({"id": "c22007", "port": 22007, "phase": phase, "running": running, "modelPath": path});
                topology.hosts().insert("box".to_string(), json!({"id": "box", "ip": "127.0.0.1", "llamaNodes": [node]}));
                topology.put_slot("c22007", json!({"hostId": "box", "config": config}));
            });
            let rows = TopologyServer::of(&app).state()["llamaServers"].clone();
            let row = rows.as_array().unwrap().iter().find(|row| row["cellId"] == "c22007").unwrap();
            (row["model"].clone(), row["modelPath"].clone())
        };
        let vllm = json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/Second"});
        let own = json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": "/srv/run --threads 8"});
        let (line, file) = ("/srv/run --threads 8", "/srv/hf/maker/Second");
        for (running, path) in [(false, line), (false, file), (true, line)] {
            assert_eq!(said(running, path, &vllm), (json!("Second"), json!("maker/Second")), "runs: {running}, {path}");
            assert_eq!(said(running, path, &own), (json!(""), json!("")), "its record names no model, and neither does the row");
        }
        assert_eq!(said(true, file, &vllm), (json!("Second"), json!(file)), "negative: a run's file is the machine's to name");
    }

    /// Issue #772: a cell no record knows is called by what its machine names, and of a line no piece is cut out as out of a path.
    #[test]
    fn a_cell_no_record_knows_is_called_by_the_whole_of_a_line() {
        let folder = TestFolder::new("row-of-a-stranger");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        for (said, model) in [
            ("serve --pw ab/cd", "serve --pw ab/cd"),
            ("/opt/serve --pw ab/cd", "/opt/serve --pw ab/cd"),
            ("KEY=ab/cd", "KEY=ab/cd"),
            ("maker/Second", "Second"),
        ] {
            app.admin.saving(|doc| {
                let node = json!({"id": "c22007", "port": 22007, "phase": "error", "running": false, "modelPath": said});
                let host = json!({"id": "box", "ip": "127.0.0.1", "llamaNodes": [node]});
                Topology::of(doc).hosts().insert("box".to_string(), host);
            });
            let rows = TopologyServer::of(&app).state()["llamaServers"].clone();
            let row = rows.as_array().unwrap().iter().find(|row| row["cellId"] == "c22007").unwrap();
            assert_eq!((&row["model"], &row["modelPath"]), (&json!(model), &json!(said)), "{rows}");
        }
    }

    /// Issue #772: a row shows the line its build starts with and the lines of before. Each has dots in the place of a key, whether the build runs or not.
    #[test]
    fn the_lines_a_row_shows_have_dots_in_the_place_of_a_key() {
        let folder = TestFolder::new("row-lines");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let node = json!({"id": "c22007", "port": 22007, "phase": "running", "running": true});
            topology.hosts().insert("box".to_string(), json!({"id": "box", "ip": "127.0.0.1", "llamaNodes": [node]}));
            let config =
                json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": "HF_TOKEN=fake run --api-key fake --threads 8"});
            let before = json!([{"command": "run --api-key fake", "ts": 100}]);
            for id in ["c22007", "c22008"] {
                topology.put_slot(id, json!({"hostId": "box", "config": config, "commandHistory": before}));
            }
        });
        let rows = TopologyServer::of(&app).state()["llamaServers"].clone();
        let shown = ["remote:c22007", "slot:c22008"].map(|id| {
            let row = rows.as_array().unwrap().iter().find(|row| row["id"] == id).unwrap();
            (row["savedCommand"].clone(), row["commandHistory"][0]["shown"].clone())
        });
        let told = (json!("HF_TOKEN=•••• run --api-key •••• --threads 8"), json!("run --api-key ••••"));
        assert_eq!(shown, [told.clone(), told]);
    }

    /// Issue #516, the whole way: what a scout of 2.74 says a running cell maps of each of its model files reaches the machine's
    /// record through its list of kept fields (`HostReport::node`), and the cell's row of `/api/topology` says it, file by file. A
    /// scout before 2.74 says no list, and the row says null — not an empty list, which would read as a cell that maps nothing; the
    /// sums 2.72 and 2.73 said for the whole cell (#502) are not kept. The figures are the GPU machine's Qwen4 cell on 2026-12-06: its first
    /// part 1.3 GiB mapped and 0.1 GiB of it in memory, its second — the table of n-grams — 10.7 GiB mapped and none in memory.
    #[test]
    fn what_a_cell_maps_of_each_of_its_files_goes_from_its_scout_to_its_row() {
        let folder = TestFolder::new("row-mapped");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let client = json!({"id": "box", "ip": "127.0.0.1"});
        let facts = running_facts();
        let row_of = |node: Value| {
            let record =
                crate::fleet::reports::HostReport::of(&json!({"host": {"id": "box"}, "llamaNodes": [node]}), 100).unwrap();
            let kept = record["llamaNodes"][0].clone();
            let slots = Map::new();
            let row = TopologyServer::live_row_of(&client, &kept, &slots).unwrap();
            let progress = TopologyServer::of(&app).live_progress(&row, &facts);
            (kept, progress)
        };
        let gib = 1024_i64 * 1024 * 1024;
        let files = json!([
            {"path": "/mnt/nvme/m/Qwen4-00001-of-00002.gguf", "mappedBytes": gib + gib / 3, "residentBytes": gib / 10},
            {"path": "/mnt/nvme/m/Qwen4-00002-of-00002.gguf", "mappedBytes": 10 * gib + 7 * gib / 10, "residentBytes": 0},
        ]);
        let node = json!({"id": "cc052d78b", "port": 22004, "phase": "running", "running": true, "mappedFiles": files});
        let (kept, progress) = row_of(node);
        assert_eq!(kept["mappedFiles"], files, "the record keeps each file with its own figures");
        assert_eq!(progress["mappedFiles"], files, "and the cell's row says them");
        // Looked at, and maps none of its files: an empty list, which is a word of its own.
        let (kept, progress) = row_of(json!({"id": "cc052d78b", "running": true, "mappedFiles": []}));
        assert_eq!((&kept["mappedFiles"], &progress["mappedFiles"]), (&json!([]), &json!([])));
        // Negative: a scout before 2.74 says no list — 2.72's sums are none — one that could not look says null, and a word that is
        // no list is no list.
        for said in [
            json!({}),
            json!({"mappedFiles": null}),
            json!({"mappedFiles": "a lot"}),
            json!({"mappedFiles": {"path": "/mnt/nvme/m/a.gguf"}}),
            json!({"mappedBytes": 12 * gib, "residentFileBytes": gib / 10}),
        ] {
            let mut node = json!({"id": "cc052d78b", "port": 22004, "phase": "running", "running": true});
            node.as_object_mut().unwrap().extend(said.as_object().unwrap().clone());
            let (kept, progress) = row_of(node);
            assert_eq!((&kept["mappedFiles"], &progress["mappedFiles"]), (&Value::Null, &Value::Null), "{said}");
            for gone in ["mappedBytes", "residentFileBytes"] {
                assert!(kept.get(gone).is_none() && progress.get(gone).is_none(), "the sum over the cell is not kept: {gone}");
            }
        }
    }

    /// Issue #661, the whole way: what a scout of 2.76 says of Basalt's experts map — how many cells it has and how many of them lie in the
    /// file — reaches the machine's record and the cell's row of `/api/topology` as one object, `{total, onDisk}`. The figures are the
    /// recorded Basalt 0.6.0's (`tests/golden/basalt/metrics-0.6.0.json`: 640 cells, none in the file) and the desk's own measurement at
    /// 24 GiB (30 of 640). A scout that says neither, one that says one of the two, and a figure that is no count say null: «not measured»,
    /// never «none on the disk».
    #[test]
    fn what_basalt_says_of_its_experts_map_goes_from_its_scout_to_its_row() {
        let folder = TestFolder::new("row-expert-cells");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let client = json!({"id": "box", "ip": "127.0.0.1"});
        let facts = running_facts();
        let row_of = |said: Value| {
            let mut node = json!({"id": "cc052d78b", "port": 22004, "phase": "running", "running": true});
            node.as_object_mut().unwrap().extend(said.as_object().unwrap().clone());
            let record =
                crate::fleet::reports::HostReport::of(&json!({"host": {"id": "box"}, "llamaNodes": [node]}), 100).unwrap();
            let kept = record["llamaNodes"][0].clone();
            let slots = Map::new();
            let row = TopologyServer::live_row_of(&client, &kept, &slots).unwrap();
            let progress = TopologyServer::of(&app).live_progress(&row, &facts);
            (kept, progress)
        };
        for (said, told) in [
            (json!({"expertCells": 640, "expertCellsOnDisk": 0}), json!({"total": 640, "onDisk": 0})),
            (json!({"expertCells": 640, "expertCellsOnDisk": 30}), json!({"total": 640, "onDisk": 30})),
        ] {
            let (kept, progress) = row_of(said.clone());
            assert_eq!(kept["expertCells"], told, "the record keeps the pair: {said}");
            assert_eq!(progress["expertCells"], told, "and the cell's row says it: {said}");
            assert!(
                kept.get("expertCellsOnDisk").is_none() && progress.get("expertCellsOnDisk").is_none(),
                "the pair is one object, not two figures"
            );
        }
        for said in [
            json!({}),
            json!({"expertCells": 640}),
            json!({"expertCellsOnDisk": 30}),
            json!({"expertCells": 0, "expertCellsOnDisk": 0}),
            json!({"expertCells": 640, "expertCellsOnDisk": 641}),
            json!({"expertCells": 640, "expertCellsOnDisk": -1}),
            json!({"expertCells": 640.5, "expertCellsOnDisk": 3}),
            json!({"expertCells": "640", "expertCellsOnDisk": "30"}),
            json!({"expertCells": null, "expertCellsOnDisk": null}),
            json!({"expertCells": true, "expertCellsOnDisk": false}),
        ] {
            let (kept, progress) = row_of(said.clone());
            assert_eq!((&kept["expertCells"], &progress["expertCells"]), (&Value::Null, &Value::Null), "{said}");
        }
    }

    /// Issue #772, the whole way: a scout says that a process fell (`crashed`) up to two seconds before its watchdog says what comes next — the start it
    /// owes (`retryTry`), or that it leaves the cell down (`gaveUp`). The row says that moment by a word of its own, and only that moment. A start that
    /// came to no process crashed nowhere: nobody looks at it, and its row says no such word.
    #[test]
    fn a_fall_its_machine_has_not_looked_at_yet_is_said_apart() {
        let folder = TestFolder::new("row-just-fell");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let row_of = |said: Value| {
            let mut node = json!({"id": "cc052d78b", "running": false, "phase": "error", "lastError": "out of memory"});
            node.as_object_mut().unwrap().extend(said.as_object().unwrap().clone());
            let report = json!({"host": {"id": "box", "ip": "127.0.0.1"}, "llamaNodes": [node]});
            let mut record = crate::fleet::reports::HostReport::of(&report, 1000).unwrap();
            Coerce::put(&mut record, "ip", json!("127.0.0.1"));
            app.admin.change(|doc| doc["topology"] = json!({"hosts": {"box": record}}));
            TopologyServer::of(&app).fleet_servers(&BuildFields::new()).remove(0)
        };
        let note = |more: Value| {
            let mut note = json!({"count": 1, "reason": "out of memory", "failedInRow": 1});
            note.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            note
        };
        for (said, why) in [
            (json!({"crashed": true}), "the first fall: no note yet"),
            (json!({"crashed": true, "crash": note(json!({}))}), "the note is of the fall before, and its cell got ready since"),
        ] {
            let row = row_of(said);
            assert_eq!(
                (&row["cellId"], &row["phase"], &row["justFell"]),
                (&json!("cc052d78b"), &json!("error"), &json!(true)),
                "{why}"
            );
        }
        for (said, why) in [
            (json!({"crashed": true, "crash": note(json!({"retryTry": 2}))}), "it says which start it owes"),
            (json!({"crashed": true, "crash": note(json!({"gaveUp": true}))}), "it leaves the cell down"),
            (json!({}), "the start came to no process"),
            (json!({"crashed": false}), "it ended by itself"),
        ] {
            let row = row_of(said);
            assert_eq!((&row["cellId"], row.get("justFell")), (&json!("cc052d78b"), None), "negative: {why}");
        }
    }

    /// Issue #141: a command cell whose server says it loads its model stands «loading» on the page, and the switch keeps «starting…»;
    /// one whose server answers broken stays «broken».
    #[test]
    fn a_command_cell_whose_server_loads_is_on_its_way() {
        let client = json!({"id": "box", "ip": "127.0.0.1"});
        let node = json!({"id": "c7d71845e", "port": 22032, "phase": "running", "running": true, "listening": true});
        let slots = Map::new();
        let row = TopologyServer::live_row_of(&client, &node, &slots).unwrap();
        let health = |phase: &str| LiveHealth {
            body: None,
            phase: phase.to_string(),
            word: Some(phase.to_string()),
            unsaid: phase != "ok",
        };
        assert_eq!(TopologyServer::live_phase(&row, &health("loading"), true).0, "loading");
        assert_eq!(
            TopologyServer::live_phase(&row, &health("broken"), true).0,
            "broken",
            "negative: a broken answer stays broken"
        );
    }

    #[test]
    fn a_split_file_says_what_its_parts_share() {
        assert_eq!(TopologyServer::split_part("/a/m-00001-of-00003.gguf"), Some(("/a/m".to_string(), "00003".to_string())));
        assert_eq!(TopologyServer::split_part("/a/m.gguf"), None);
    }

    #[test]
    fn a_crash_note_is_read_for_its_card() {
        assert!(TopologyServer::crash_note(Some(&json!({"count": 0}))).is_none());
        let note = TopologyServer::crash_note(Some(&json!({"count": 2, "reason": "Out of memory", "gaveUp": true}))).unwrap();
        assert_eq!(note["kind"], "gpu-oom");
        assert_eq!(note["gaveUp"], true);
        assert!(TopologyServer::retry_note(Some(&note), "starting").is_none());
        let live = TopologyServer::crash_note(Some(&json!({"count": 1, "reason": "address already in use"}))).unwrap();
        let retry = TopologyServer::retry_note(Some(&live), "warming").unwrap();
        assert_eq!(retry["detail"], "address already in use");
        assert!(
            retry.get("kind").is_none(),
            "negative (issue #161): no bucket of a cause rides along — the page words the log's lines it is given, and a bucket here was one fixed sentence each"
        );
        assert!(TopologyServer::retry_note(Some(&live), "running").is_none());
        // Issue #162: the start the scout owes the cell rides the row, so the board can say «перезапуск… · попытка 2» instead of
        // «не запустилась». A note that owes nothing — the cell came back, or the scout left it alone — says nothing of a start.
        assert_eq!(
            TopologyServer::crash_note(Some(&json!({"count": 1, "reason": "r", "retryTry": 2}))).unwrap()["retryTry"],
            json!(2)
        );
        let given_up = TopologyServer::crash_note(Some(&json!({"count": 4, "reason": "r", "gaveUp": true}))).unwrap();
        assert!(given_up.get("retryTry").is_none(), "negative: nothing owed, nothing said");
        // Issue #755: its group refused to bring it back. That is no cause of the fall, and stands beside it.
        assert!(given_up.get("refused").is_none(), "negative: nobody refused it");
        let refused =
            json!({"error": "no place for it", "key": "onDemandStartAfterFall", "params": {"cell": "c1", "group": "g1"}});
        let note = json!({"count": 1, "reason": "CUDA error: out of memory", "gaveUp": true, "refused": refused});
        let said = TopologyServer::crash_note(Some(&note)).unwrap();
        assert_eq!((&said["reason"], &said["refused"]), (&json!("CUDA error: out of memory"), &refused));
        // Issue #772: so does why the start after the fall came to no process.
        assert!(said.get("startFailed").is_none(), "negative: no start of it failed");
        let note = json!({"count": 2, "reason": "CUDA error: out of memory", "startFailed": "no model file"});
        let said = TopologyServer::crash_note(Some(&note)).unwrap();
        assert_eq!((&said["reason"], &said["startFailed"]), (&json!("CUDA error: out of memory"), &json!("no model file")));
    }

    #[test]
    fn vllm_stats_are_said_only_by_a_scout_that_says_them() {
        assert_eq!(TopologyServer::vllm_stats(&json!({})), Value::Null);
        assert_eq!(TopologyServer::vllm_stats(&json!({"requestsProcessing": 2}))["requestsRunning"], 2);
    }

    /// Issue #139: a parked InferSSD assembly's window is its line's 32768, never the trained window that a field it does not read
    /// would ask for when left empty.
    #[test]
    fn a_slot_s_window_is_asked_by_its_runner_s_rule() {
        let folder = TestFolder::new("slot-window");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let cells = TopologyServer::of(&app);
        let window = |raw: Value| cells.slot_ctx_max(&BuildFields::of_value(&raw), Some(1_048_576));
        assert_eq!(window(json!({"RUNNER": "inferssd", "MODEL_FILE": "m/a/q/x.gguf"})), json!(32768), "its line's number");
        assert_eq!(window(json!({"RUNNER": "inferssd", "CTX_SIZE": ""})), json!(32768), "negative: not the trained window");
        assert_eq!(window(json!({"RUNNER": "llama-server", "CTX_SIZE": "5000"})), json!(1_048_576));
        assert_eq!(window(json!({"RUNNER":"llama-server", "CTX_SIZE":"8192","roleWords":{"context":"5000"}})), json!(5000));
        assert_eq!(
            window(json!({"RUNNER": "llama-server", "CTX_SIZE": ""})),
            json!(1_048_576),
            "llama.cpp's empty field: trained"
        );
        assert_eq!(window(json!({"RUNNER": "whisper", "CTX_SIZE": "4096"})), Value::Null, "negative: no token window for speech");
    }

    #[test]
    fn a_running_cell_s_window_is_keyed_by_where_it_stands() {
        let server = json!({"llamaServers": [{"port": 5, "ctxServed": 100, "clientIp": "a"}, {"port": 6, "clientIp": "b"}, 5]});
        assert_eq!(TopologyServer::served_windows(&server), [(("a".to_string(), 5), 100)].into());
    }

    /// Issue #158: a cell that does not run says when its last run ended, as this controller heard it; one it made and heard no run of says
    /// so, and any other says it does not know — no moment is made up for it.
    #[test]
    fn a_parked_cell_says_when_its_last_run_ended() {
        let folder = TestFolder::new("slot-last-stop");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let config = json!({"MODEL_FILE": "m.gguf"});
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let slot = |runs: Value| json!({"hostId": "box", "config": config, "runs": runs});
            topology.put_slot("c22007", slot(json!({"since": 900, "state": "stopped", "stoppedAt": 990})));
            topology.put_slot("c22008", slot(json!({"since": 900})));
            topology.put_slot("c22009", json!({"hostId": "box", "config": config}));
        });
        let rows = TopologyServer::of(&app).state()["llamaServers"].clone();
        let said = |id: &str| rows.as_array().unwrap().iter().find(|row| row["cellId"] == id).unwrap()["lastStop"].clone();
        assert_eq!(said("c22007"), json!({"state": "known", "at": 990}), "stopped then, as heard");
        assert_eq!(said("c22008"), json!({"state": "never"}), "made here, no run heard");
        assert_eq!(said("c22009"), json!({"state": "unknown"}), "negative: a slot older than the record says it does not know");
    }

    /// Issue #737: one that fell has a live row while its machine tells why, and says when its last run ended too; one that works has no stop.
    #[test]
    fn a_fallen_cell_says_when_its_last_run_ended() {
        let folder = TestFolder::new("live-last-stop");
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        for cell in ["c22007", "c22008"] {
            let slot = json!({"hostId": "box", "config": {"MODEL_FILE": "m.gguf"}, "runs": {"since": 900}});
            app.admin.saving(|doc| Topology::of(doc).put_slot(cell, slot));
        }
        let node = |cell: &str, pid: i64, uptime: i64| json!({"id": cell, "running": true, "phase": "running", "pid": pid, "uptimeSec": uptime});
        let fell = json!({"id": "c22007", "running": false, "phase": "error", "lastError": "no memory"});
        for nodes in [json!([node("c22007", 6, 20), node("c22008", 7, 60)]), json!([fell, node("c22008", 7, 70)])] {
            clock.pass(10);
            let report = json!({"host": {"id": "box", "ip": "10.0.0.2"}, "llamaNodes": nodes});
            crate::fleet::reports::FleetReads::of(&app).record(&report, false).unwrap();
        }
        let rows = TopologyServer::of(&app).state()["llamaServers"].clone();
        let row = |id: &str| rows.as_array().unwrap().iter().find(|row| row["cellId"] == id).unwrap().clone();
        assert_eq!(row("c22007")["phase"], json!("error"));
        assert_eq!(row("c22007")["lastStop"], json!({"state": "known", "at": 1020, "from": 990}));
        assert_eq!(
            row("c22008").get("lastStop"),
            None,
            "negative: what is known of a run before is no word on the one that goes on"
        );
    }

    /// Issue #205: the board's row carries the mark of the last set the cell was launched from, beside its config; a cell that
    /// keeps none says null — absence named, for the line above the meanings tells the two apart.
    #[test]
    fn a_parked_cell_carries_the_mark_of_its_last_set() {
        let folder = TestFolder::new("slot-set-provenance");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let config = json!({"MODEL_FILE": "m.gguf"});
        let mark = json!({"id": "cool", "name": "Cool set", "takenAt": 900});
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            topology.put_slot("c22007", json!({"hostId": "box", "config": config, "setProvenance": mark}));
            topology.put_slot("c22008", json!({"hostId": "box", "config": config}));
        });
        let rows = TopologyServer::of(&app).state()["llamaServers"].clone();
        let said = |id: &str| rows.as_array().unwrap().iter().find(|row| row["cellId"] == id).unwrap()["setProvenance"].clone();
        assert_eq!(said("c22007"), mark, "the mark as the record keeps it");
        assert_eq!(said("c22008"), Value::Null, "negative: no mark is null, not an empty object and not a guess");
    }

    /// #651 step 5: the board's row carries the values of a build on values by alias ID, as kept — the build form edits and saves them
    /// —; a build on its fields says null, not an empty object: it has no values, which is not values of none.
    #[test]
    fn a_parked_cell_carries_the_values_of_its_build() {
        let folder = TestFolder::new("slot-values");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let config = json!({"MODEL_FILE": "m.gguf"});
        let values = json!({"u-window": "16384", "jinja": true});
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            topology.put_slot("c22007", json!({"hostId": "box", "config": config, BuildValues::KEY: values}));
            topology.put_slot("c22008", json!({"hostId": "box", "config": config}));
            topology.put_slot("c22009", json!({"hostId": "box", "config": config, BuildValues::KEY: {}}));
        });
        let rows = TopologyServer::of(&app).state()["llamaServers"].clone();
        let said = |id: &str| rows.as_array().unwrap().iter().find(|row| row["cellId"] == id).unwrap()["slotValues"].clone();
        assert_eq!(said("c22007"), values, "the values as kept");
        assert_eq!(said("c22008"), Value::Null, "negative: a build on its fields has no values");
        assert_eq!(said("c22009"), json!({}), "a build on values of none says none");
    }
}
