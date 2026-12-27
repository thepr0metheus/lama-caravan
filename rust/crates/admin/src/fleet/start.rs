//! A cell started on a scout's machine.

use super::adapter_assets::AdapterAssets;
use super::model_cache::{ModelCache, ShelfNeed};
use super::on_demand::OnDemandGroups;
use super::reports::FleetReads;
use super::scout::{ScoutCall, Unmet};
use super::server_cells::{BuildSave, RecordModel, ServerCells, VariantRun};
use crate::app::App;
use crate::config::builder::{CellCommand, FoundFiles};
use crate::config::text::ConfigText;
use crate::domain::aliases::BuildValues;
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_ids::EngineIds;
use crate::domain::own_code::OwnCode;
use crate::domain::runner::RunnerRow;
use crate::models::checkpoints::ModelCheckpoints;
use crate::models::model_list::ModelList;
use crate::store::topology::Topology;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::path::Path;

mod line_part;
mod memory_part;
mod passes_part;
pub mod scout_version;
mod version_home;

pub use scout_version::ScoutVersion;

/// A cell config as it leaves for a scout, and as this controller locates the cell's models: the folder is this controller's own word.
pub(crate) struct ScoutCellConfig {
    sent: BuildFields,
    models_dir: String,
}

impl ScoutCellConfig {
    const KEY: &'static str = "LLAMA_MODELS_DIR";
    /// What a config sent to a scout never says: its port is the one the scout leases at the start.
    const LEASED: &'static str = "PORT";

    /// A restart compares the same fields that leave the controller.
    pub(crate) fn sends(key: &str) -> bool {
        key != Self::KEY && key != Self::LEASED
    }

    pub(crate) fn new(config: Option<&Value>, models_dir: &str) -> Self {
        let raw = config.map_or_else(Map::new, Coerce::fields);
        Self { sent: raw.into_iter().filter(|(key, _)| Self::sends(key)).collect(), models_dir: models_dir.to_string() }
    }

    pub(crate) fn located(&self, model_path: &str) -> BuildFields {
        let mut config = self.sent.clone();
        config.put_named(Self::KEY.to_string(), json!(self.models_dir));
        if !model_path.is_empty() {
            config.put(Field::MODEL_FILE, json!(model_path));
        }
        config
    }
}

/// The starts of this controller.
pub struct ScoutStart<'app> {
    app: &'app App,
    /// The group whose shelf this payload is asked of, when it is asked of a shelf and not sent to a start (issue #303). An assembly the
    /// operator is putting into a group is not in the document yet while the shelf is asked, and whether its files belong to the fast disk is
    /// read from the document; said here, that one rule — which starts keep their files on the shelf — stays in `work_disk` and is not
    /// guessed a second time by whoever asks.
    of_group: Option<String>,
    /// The machine a start is weighed on where that is not the one of the last report: after the stops a plan makes first (#753).
    machine: Option<&'app Value>,
}

impl<'app> ScoutStart<'app> {
    const START: &'static str = "/api/llama-node/start";
    /// How long a machine has to take a start: it answers before it copies or loads anything.
    const START_SECONDS: u64 = 10;

    /// The starts of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app, of_group: None, machine: None }
    }

    /// The same, weighed on `machine`: nobody sends such a start, a page asks whether it would go.
    pub(crate) fn on(app: &'app App, machine: &'app Value) -> Self {
        Self { machine: Some(machine), ..Self::of(app) }
    }

    /// The payload of a start of an assembly `group` is being asked to hold on its machine's shelf (issue #303): the same payload its first
    /// start will carry, with the one fact the document does not hold yet — that this assembly belongs to that group.
    pub fn of_group(app: &'app App, group: &str) -> Self {
        Self { of_group: Some(group.to_string()), ..Self::of(app) }
    }

    pub(crate) fn host_record(&self, body: &Value) -> Value {
        if let Some(machine) = self.machine {
            return machine.clone();
        }
        let id = Coerce::text(body.get("hostId"));
        self.app.admin.change(|doc| Topology::of(doc).hosts().get(&id).cloned()).unwrap_or_else(|| json!({}))
    }

    /// Marks a start whose files belong on the fast disk of the operator's choosing, and refuses it where nobody chose one. Two owners of
    /// such files, one rule: a runner whose engine writes them there at every start, and an assembly of an on-demand group, whose machine is
    /// the one its requests go to when the group's cards are switched — read there, and not over the network, while another of the group
    /// holds the cards (issue #303). The refusal says whose files these are. `runner`: the row of the runner whose line the start runs; none
    /// for an engine ID's own line, which is not its runner's — a group alone puts the files of such a start there (issue #756).
    fn work_disk(&self, body: &Value, id: &Value, payload: &mut Value, runner: Option<&RunnerRow>) -> Result<(), AppError> {
        let of_group = self
            .of_group
            .clone()
            .or_else(|| OnDemandGroups::of(self.app).held_on(&Coerce::text(Some(id))).map(|(_, group)| group));
        let Some(need) = (match (runner.filter(|row| row.work_folder), of_group.as_deref()) {
            (Some(row), _) => Some(ShelfNeed::Runner(row.id)),
            (None, Some(group)) => Some(ShelfNeed::Group(group)),
            (None, None) => None,
        }) else {
            return Ok(());
        };
        let host_id = Coerce::text(body.get("hostId"));
        self.app.admin.read(|doc| ModelCache::refuse_without_work(doc, &host_id, &need))?;
        // Its models are kept in that folder too, copied there whether the cache is on or off, and kept after the stop by the folder's own limit (the owner, 2026-11-03).
        Coerce::put(payload, "workFolder", json!(true));
        Ok(())
    }

    fn number_or(raw: Option<&Value>, otherwise: i64) -> Result<i64, AppError> {
        match raw.filter(|said| Coerce::truthy(Some(*said))) {
            None => Ok(otherwise),
            Some(said) => Coerce::int(said)
                .ok_or_else(|| AppError::with_status(format!("not a number: {}", Coerce::str_of(Some(said))), 500)),
        }
    }

    /// The scout that leases a cell's port at its start: one older does not know the names of cells, and would run a command
    /// with the port's placeholder in it.
    pub const LEASES_PORTS: [u32; 3] = [2, 46, 0];
    /// The scout with a door to its cells (`rules::CellDoor`): a cell listens on its machine's loopback since 2026-11-08, and one
    /// started by an older scout would answer nobody — not its health, not the Talk tab — while its scout had no way in.
    pub const OPENS_ITS_CELLS: [u32; 3] = [2, 48, 0];
    /// The scout that starts a `llama.cpp` cell, and a PrismML cell, on the version folder the start names (`engineHome`, issue #229): an
    /// older one runs what it ran before the package — llama.cpp's build of before (`llamaServerBin`), PrismML's runtime it downloads
    /// itself —, whatever the start says.
    pub const RUNS_VERSIONS: [u32; 3] = [2, 63, 0];
    /// The scout that syncs engine ID adapter files into `~/caravan-adapters/<engineId>/` with SHA-256 verification (#719).
    pub const ADAPTER_ASSETS: [u32; 3] = [2, 77, 0];

    /// The request that starts a cell on a scout's machine: sent by a start, and kept by the scout for a cell that starts with the machine.
    /// It names the cell, and the range its port is leased from; no port: the scout leases one (Papyrus `caravan-scout-port-lease`).
    pub fn payload(&self, body: &Value) -> Result<Value, AppError> {
        // The packages added by link read as the controller's data holds them now: the runner of a fork of llama.cpp is found below by
        // that reading (#322), never by one made before the person added the engine.
        self.app.admin.read(|doc| EngineAdds::linked(doc, &self.app.runners))?;
        let models_dir = self.app.models_dir().to_string_lossy().into_owned();
        let mut cell = ScoutCellConfig::new(body.get("config"), &models_dir);
        self.app.admin.read(|doc| EngineIds::align_start_config(doc, &self.app.runners, body, &mut cell.sent))?;
        let model_path = Coerce::stripped(body.get("modelPath"));
        let id = json!(ServerCells::asked_id(body)?);
        self.needs_scout(body, Self::LEASES_PORTS, "holds a port for every cell; a cell now gets one when it starts")?;
        self.needs_scout(body, Self::OPENS_ITS_CELLS, "has no door to its cells, which listen on its loopback now")?;
        let range = &self.app.paths.cell_ports;
        let mut payload = json!({
            "cellId": id,
            "ports": {"base": range.base, "upper": range.upper},
            "modelPath": model_path,
            "gpuLayers": ConfigText::gpu_layers_int(body.get("gpuLayers"), 999),
            "ctxSize": Self::number_or(body.get("ctxSize"), 4096)?,
            "cacheModels": Coerce::truthy(body.get("cacheModels")),
            "config": cell.sent,
        });
        // The engine ID and the values of the build go in the request too, which the scout keeps for a cell that starts with its machine:
        // a controller that lost its record of the cell keeps the build's own from the scout's report of it (`KeptCells::adopt`), not
        // one its fields would make again on its engine's first ID (the reader's Important 4 on !1149: a window of 16384 came back 8192).
        for key in ["engineId", BuildValues::KEY] {
            if let Some(kept) = body.get(key).filter(|kept| !kept.is_null()) {
                Coerce::put(&mut payload, key, kept.clone());
            }
        }
        let launch_row = AdapterAssets::of(self.app).launch_row(body)?;
        // Where its files lie is settled before the start goes by the ID's line or by its runner's: the first way once lacked this rule, and
        // an on-demand group refused every build on such an ID (#756).
        let runner = launch_row.is_none().then(|| self.app.runners.for_config(&cell.sent).row());
        self.work_disk(body, &id, &mut payload, runner)?;
        if let Some(launch_row) = launch_row {
            self.engine_id_launch_part(&mut payload, body, &launch_row, &cell, &model_path)?;
            return Ok(payload);
        }
        self.runner_payload(&mut payload, body, &cell, &model_path)?;
        Ok(payload)
    }

    fn runner_payload(
        &self,
        payload: &mut Value,
        body: &Value,
        cell: &ScoutCellConfig,
        model_path: &str,
    ) -> Result<(), AppError> {
        let runner = self.app.runners.for_config(&cell.sent);
        let row = runner.row();
        let weighed = self.weighed(body, &cell.sent)?;
        if let Some((major, minor, patch)) = row.min_scout {
            self.needs_scout(body, [major, minor, patch], &format!("cannot start a {} cell", row.id))?;
        }
        if row.llama_config {
            runner.preflight_start(&weighed, model_path)?;
        }
        if row.id == "prism" {
            let host = self.host_record(body);
            if !Coerce::truthy(host.get("prismRuntime").and_then(|runtime| runtime.get("supported"))) {
                return Err(AppError::new("This scout does not support PrismML yet — update caravan-scout and refresh the host"));
            }
        }
        let located = cell.located(if row.command_path { "" } else { model_path });
        let found = CellCommand::of(self.app).model_paths(&located, Some(&ModelList::locations(self.app, true)));
        let mut hints: Map<String, Value> =
            found.iter().filter_map(|(_, at)| at.hint().map(|hint| (at.rel.clone(), hint))).collect();
        self.trusts_its_code(row, &weighed, &found)?;
        if row.command_path {
            self.command_part(payload, body, &weighed, &found, &mut hints)?;
        } else {
            self.server_part(payload, body, &cell.sent, &weighed, &found, model_path)?;
        }
        Coerce::put(payload, "inPlace", Value::Object(Self::with_parts(runner, &cell.sent, hints)));
        Ok(())
    }

    /// Build `config` of start `body` as the start weighs and checks it: its fields, and where it stands on values the role words of its
    /// values laid on them (`EngineIds::project_values`), as every reader of a saved build reads it (`EngineIds::slot_config`). The cards of
    /// its tensor parallel are then the value its line says (#651 step 2), and so are its memory and the trust in its model's code: one
    /// reading for the line and for what the start reserves. The scout is handed the fields alone (`ScoutCellConfig::sent`).
    fn weighed(&self, body: &Value, config: &BuildFields) -> Result<BuildFields, AppError> {
        let mut weighed = config.clone();
        self.app.admin.read(|doc| EngineIds::project_values(doc, &self.app.runners, body, &mut weighed))?;
        Ok(weighed)
    }

    /// Refuses a start on a scout older than `need`, in words that say what it cannot do (`cannot`) and which scout it needs. A person reads on which machine
    /// it is and which one to put there; what it cannot do is for who asks the API (#787).
    fn needs_scout(&self, body: &Value, need: [u32; 3], cannot: &str) -> Result<(), AppError> {
        let have = Coerce::str_of(self.host_record(body).get("scoutVersion"));
        if !ScoutVersion::older(&have, &need) {
            return Ok(());
        }
        let need = need.map(|part| part.to_string()).join(".");
        let words = format!("this scout ({have}) {cannot} — it needs caravan-scout {need}: update the scout");
        Err(AppError::new(words).said("startScoutOld", [("host", self.machine_of(body)), ("have", have), ("need", need)]))
    }

    /// Refuses the start of a model that loads with its own Python code on a runner the cell does not let run it (issue #154, `OwnCode`). What
    /// the model's files say is read in the folder this controller finds it in — `config.json` and the tokenizer's and the processor's files
    /// answer together (`models::model_code`, issue #172); a folder it does not find, an HF repo id among them, is not known, and refuses
    /// nothing. A runner that carries no trust reads nothing.
    fn trusts_its_code(&self, row: &RunnerRow, config: &BuildFields, found: &FoundFiles) -> Result<(), AppError> {
        let (Some(_), Some(field)) = (OwnCode::field(row), row.model_field) else {
            return Ok(());
        };
        let needs = found.get(field).and_then(|at| ModelCheckpoints::of(self.app).checkpoint(Path::new(&at.path)).custom_code);
        OwnCode::check(row, config, needs, &config.word_named(field))
    }

    /// The hints of a start's files, with how many first parts the scout brings of a split the runner does not bring whole: an IST-DAS set's sixth part is the Engram, named apart, and
    /// Unsloth's metadata part is read alone (2026-11-03). A file the library gave no hint gets one that says only that.
    fn with_parts(
        runner: &dyn crate::domain::runner::Runner,
        config: &BuildFields,
        mut hints: Map<String, Value>,
    ) -> Map<String, Value> {
        for (field, value) in runner.model_file_values(config) {
            if let Some(count) = runner.parts_brought(&field, &value)
                && let Value::Object(hint) = hints.entry(value).or_insert_with(|| json!({}))
            {
                hint.insert("parts".to_string(), json!(count));
            }
        }
        hints
    }

    /// The body and the write guard use the placed slot. The caller keeps the saved build for restart comparisons.
    pub fn start(&self, body: &Value, slot: &Value) -> Result<Value, AppError> {
        let host_id = Coerce::stripped(body.get("hostId"));
        if host_id.is_empty() {
            return Err(AppError::new("hostId is required"));
        }
        let scout = ScoutCall::of_host(self.app, &host_id)?;
        let payload = self.payload(body)?;
        let id = Coerce::text(payload.get("cellId"));
        let (config, model) = (body.get("config"), RecordModel::said(payload.get("modelPath")));
        VariantRun::followed(self.app, &id);
        let result = scout.post(Self::START, &payload, Self::START_SECONDS)?;
        if Coerce::truthy(result.get("ok")) {
            VariantRun::over(self.app, &id);
            // The cell runs. The record keeps the build's decision, and writes nothing over a build changed or moved since the start
            // read it (`BuildSave::started`): the build's model then comes with its next start that keeps its record (the review's Minor D
            // on 8ce751052). A machine's report makes the record of a cell this controller does not keep, and writes nothing over one
            // it keeps (`KeptCells`).
            let save = BuildSave { config, model, started: Some(slot), ..BuildSave::asked(body) };
            drop(ServerCells::of(self.app).save_build(&host_id, &id, &save));
        }
        Ok(Self::started(&host_id, &id, &result))
    }

    /// What a machine said to a start of its cell, as the callers of a start read it.
    fn started(host_id: &str, id: &str, result: &Value) -> Value {
        json!({"ok": Coerce::truthy(result.get("ok")), "hostId": host_id, "cellId": id, "port": result.get("port"), "result": result})
    }

    /// A scout cell's autostart turned on or off.
    pub fn autostart(&self, body: &Value, enabled: bool) -> Result<Value, AppError> {
        let host_id = Coerce::stripped(body.get("hostId"));
        if host_id.is_empty() {
            return Err(AppError::new("hostId is required"));
        }
        let scout = ScoutCall::of_host(self.app, &host_id)?;
        let id = ServerCells::asked_id(body)?;
        let payload = if enabled { self.payload(body)? } else { Value::Null };
        let result =
            scout.post("/api/llama-node/autostart", &json!({"cellId": id, "enabled": enabled, "payload": payload}), 10)?;
        if let Some(kept) = result.get("autostart").filter(|kept| kept.is_array()) {
            self.app.admin.saving(|doc| {
                if let Some(host) = Topology::of(doc).hosts().get_mut(&host_id).filter(|host| host.is_object()) {
                    Coerce::put(host, "autostart", kept.clone());
                }
            });
        }
        Ok(json!({"ok": Coerce::truthy(result.get("ok")), "hostId": host_id, "cellId": id, "result": result}))
    }

    /// A stop forwarded to the machine's scout.
    pub fn stop(&self, body: &Value) -> Result<Value, AppError> {
        self.stop_heard(body).map_err(|unmet| unmet.refusal)
    }

    /// The same, and a failure says whether the machine is silent (`ScoutCall::post_heard`).
    pub fn stop_heard(&self, body: &Value) -> Result<Value, Unmet> {
        let host_id = Coerce::stripped(body.get("hostId"));
        if host_id.is_empty() {
            return Err(AppError::new("hostId is required").into());
        }
        let mut stop_body = json!({});
        let cell = body.get("cellId").and_then(rules::CellId::read);
        if let Some(id) = &cell {
            Coerce::put(&mut stop_body, "cellId", json!(id));
        }
        // A check of the nominations may ask for the next run while the machine answers (#778).
        let checked = cell.as_ref().and_then(|id| VariantRun::now(self.app, id));
        // A process has 15 s to end and what it left 10 more: a shorter wait said "unreachable" of a stop that went on.
        let result = ScoutCall::of_host(self.app, &host_id)?.post_heard("/api/llama-node/stop", &stop_body, 40)?;
        let stopped = Coerce::truthy(result.get("ok"));
        // What runs on its cards changed: the machine's word now, not its last report until its next beat (issue #459).
        if stopped {
            FleetReads::of(self.app).pull_after(&host_id, "the stop");
            cell.iter().zip(checked).for_each(|(id, run)| run.stopped(self.app, id));
        }
        Ok(json!({"ok": stopped, "hostId": host_id, "result": result}))
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::machine_runs::MachineRuns;
    use crate::fleet::server_cells::AssemblyRuns;
    use crate::tests::{HandClock, PinsHeld, StandIn, StuckDisk, TestApp, TestFolder};

    /// Issue #166: a llama.cpp with a part of its model in the machine's memory promised nothing, so the scout weighed nothing — two starts
    /// of one 70B each "fitted" in the same free memory, and the machine's own OOM killer took the scout with the second model still loading.
    /// The start of a llama cell carries the runner's promise now, as a command cell's has always done, and the scout holds the cell to it.
    /// Beside it travels what the start will hold of the machine beyond the promise (#189), so the scout sizes the scope by the same figures.
    #[test]
    fn a_llama_start_carries_what_its_runner_promises_of_the_memory() {
        let folder = TestFolder::new("start-ram-promise");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        // A model of 40 GiB, written as a sparse file: the promise is weighed against the model's own size. Its bytes are zeros,
        // so nothing here can weigh its cache or its buffers, and the need that travels with the promise says so.
        let whole = std::fs::File::create(app.models_dir().join("m/q.gguf")).unwrap();
        whole.set_len(40 * 1024 * 1024 * 1024).unwrap();
        let start = ScoutStart::of(&app);
        let machine = |free: &str| {
            app.admin.saving(|doc| {
                let record = json!({"name": "box", "gpus": [{"index": 0, "memoryFreeMiB": free}]});
                Topology::of(doc).hosts().insert("h".to_string(), PinsHeld::in_record(&app.runners, record));
            });
        };
        let promise = |device: &str, layers: &str| {
            let config = json!({"MODEL_FILE": "m/q.gguf", "DEVICE": device, "N_GPU_LAYERS": layers});
            let body = json!({"values": {}, "hostId": "h", "cellId": "c22100", "modelPath": "m/q.gguf", "config": config});
            start.payload(&body).map_or_else(|_| Value::Null, |payload| payload.get("ram").cloned().unwrap_or(Value::Null))
        };
        // A need of a model nobody weighed: the weights it promises, no draft, and the default conversation budget.
        let unwweighed = |mib: i64| json!({"weightsMiB": mib, "kvMiB": null, "buffersMiB": null, "draftMiB": 0, "cacheMiB": 8192, "totalMiB": null});
        machine("10240");
        // Auto, and the card holds 10 GiB of a 40 GiB model: the rest is the machine's memory to hold, and that is what is promised.
        let said = promise("CUDA0", "auto");
        assert_eq!(&said["reserveMiB"], &json!(30720), "what no card here can hold is what the scout refuses other starts by");
        assert_eq!(&said["who"], &json!("llama.cpp"));
        assert_eq!(&said["why"], &json!("what no card here can hold"));
        assert_eq!(&said["lower"], &json!("N_GPU_LAYERS"));
        assert_eq!(&said["need"], &unwweighed(30720), "#189: what it will hold, part by part, beside the promise");
        // `-ngl 0`: the server is told to put nothing on a card, so the model whole is the machine's memory.
        let said = promise("CUDA0", "0");
        assert_eq!(&said["reserveMiB"], &json!(40960));
        assert_eq!(&said["why"], &json!("the model whole, its config names no card"));
        assert_eq!(&said["need"], &unwweighed(40960));
        // With all weights on the cards there is still a RAM cache, but no promise of weights.
        machine("60000");
        for device in ["CUDA0", ""] {
            let ram = promise(device, "auto");
            assert!(ram.get("reserveMiB").is_none());
            assert_eq!(ram["need"]["cacheMiB"], 8192);
            assert!(ram["need"]["totalMiB"].is_null());
        }
    }

    #[test]
    fn a_split_the_runner_does_not_bring_whole_is_said_in_its_file_s_hint() {
        let folder = TestFolder::new("start-parts");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let set = "D/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";
        let meta = "U/unsloth/Q8_K_XL/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf";
        let config: Map<String, Value> = Coerce::fields(
            &json!({"RUNNER": "strata-ds", "MODEL_FILE": set, "STRATA_META_FILE": meta, "STRATA_ENGRAM_FILE": "D/e.gguf"}),
        );
        let library = json!({"path": "/lib/x", "library": "main", "size": 5});
        let hints = Coerce::fields(&json!({set: library.clone(), "D/e.gguf": library.clone()}));
        let said = ScoutStart::with_parts(app.runners.get("strata-ds"), &BuildFields::of_map(config.clone()), hints);
        assert_eq!(
            said[set],
            json!({"path": "/lib/x", "library": "main", "size": 5, "parts": 5}),
            "five of six: the sixth is the Engram"
        );
        assert_eq!(said[meta], json!({"parts": 1}), "a file of no hint gets one that says only that");
        assert_eq!(said["D/e.gguf"], library, "a file brought whole is not touched");
        let plain = Coerce::fields(&json!({"RUNNER": "strata", "MODEL_FILE": "Q/x-00001-of-00002.gguf"}));
        assert_eq!(
            ScoutStart::with_parts(app.runners.get("strata"), &BuildFields::of_map(plain.clone()), Map::new()),
            Map::new(),
            "another runner brings every part"
        );
    }

    #[test]
    fn a_checkpoint_named_by_its_place_comes_as_a_model_does_and_what_else_vllm_can_read_stays_as_written() {
        let folder = TestFolder::new("start-vllm");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("Qwen/nvidia/NVFP4")).unwrap();
        PinsHeld::on(&app, "h");
        let start = ScoutStart::of(&app);
        let payload = |model: &str| {
            start
                .payload(
                    &json!({"values": {}, "hostId": "h", "cellId": "c22100", "config": {"RUNNER": "vllm", "VLLM_MODEL": model}}),
                )
                .unwrap()
        };
        let serves = |payload: &Value, word: &str| {
            let command = Coerce::text(payload.get("command"));
            let line = Coerce::text(payload.get("shellLine"));
            assert!(command.contains(&format!("serve {word} --host")), "{command}");
            assert!(line.contains(&format!("serve {word} --host")), "{line}");
        };

        let placed = payload("Qwen/nvidia/NVFP4/");
        assert_eq!(placed["modelFiles"], json!(["Qwen/nvidia/NVFP4"]), "the scout brings it, or shows it");
        serves(&placed, &format!("{}Qwen/nvidia/NVFP4", crate::domain::runner::MODELS_ROOT));
        assert_eq!(placed["config"]["VLLM_MODEL"], "Qwen/nvidia/NVFP4/", "what is kept is what the operator picked");
        assert_eq!(placed["inPlace"]["Qwen/nvidia/NVFP4"]["dir"], true, "the scout hears it is a folder");

        // Issue #228: no such place — an HF repo id has the same shape — is refused before the scout is asked, and says where the model
        // comes from. vLLM fetched it by itself until 30.11.2026.
        let asked =
            json!({"hostId": "h", "cellId": "c22100", "config": {"RUNNER": "vllm", "VLLM_MODEL": "nvidia/Qwen3.6-27B-NVFP4"}});
        let refused = start.payload(&asked).err().unwrap().to_string();
        assert!(refused.contains("VLLM_MODEL nvidia/Qwen3.6-27B-NVFP4 is not in the library"), "{refused}");
        assert!(refused.contains("/hf page"), "{refused}");

        let path = payload("/mnt/elsewhere/ckpt");
        assert_eq!(path["modelFiles"], json!([]), "a path on the machine is the operator's");
        serves(&path, "/mnt/elsewhere/ckpt");

        let home = app.models_dir().to_string_lossy().into_owned();
        let own = payload(&format!("{home}/Qwen/nvidia/NVFP4"));
        assert_eq!(own["modelFiles"], json!([]), "a path written out stays one, as a cell made before says it");
        serves(&own, &format!("{home}/Qwen/nvidia/NVFP4"));
    }

    /// Issue #154: openbmb/MiniCPM-o-4_5-awq loads with its own Python code, and its start failed in the cell's log, vLLM's «contains custom
    /// code which must be executed». The start is refused before the scout is asked now, saying why and where to turn the trust on, and
    /// goes once the assembly trusts the code.
    #[test]
    fn a_model_of_its_own_code_starts_only_when_the_assembly_trusts_it() {
        let folder = TestFolder::new("start-own-code");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        let place = |name: &str, config: Option<Value>| {
            let at = app.models_dir().join(name);
            std::fs::create_dir_all(&at).unwrap();
            if let Some(config) = config {
                std::fs::write(at.join("config.json"), config.to_string()).unwrap();
            }
        };
        let auto_map = json!({"AutoConfig": "configuration_minicpmo.MiniCPMOConfig", "AutoModel": "modeling_minicpmo.MiniCPMO"});
        place("MiniCPM-o-4_5-awq/openbmb/AWQ", Some(json!({"model_type": "minicpmo", "auto_map": auto_map})));
        place("Qwen/nvidia/NVFP4", Some(json!({"model_type": "qwen3"})));
        place("Bare/x/BF16", None);
        PinsHeld::on(&app, "h");
        let start = ScoutStart::of(&app);
        let payload = |model: &str, trust: &str| {
            let config = json!({"RUNNER": "vllm", "VLLM_MODEL": model, "TRUST_REMOTE_CODE": trust});
            start.payload(
                &json!({"values": {"trust-model-code": trust=="1"}, "hostId": "h", "cellId": "c22100", "config": config}),
            )
        };
        let refused = payload("MiniCPM-o-4_5-awq/openbmb/AWQ", "").map_or_else(|error| error.message, |_| String::new());
        assert!(refused.starts_with("MiniCPM-o-4_5-awq/openbmb/AWQ loads with its own Python code"), "{refused}");
        assert!(
            refused.contains("turn on Trust model code (alias role trust-model-code)"),
            "and where the trust is turned on: {refused}"
        );
        let trusted = payload("MiniCPM-o-4_5-awq/openbmb/AWQ", "1").unwrap();
        assert!(Coerce::text(trusted.get("command")).ends_with(" --trust-remote-code"), "{}", trusted["command"]);
        assert!(payload("Qwen/nvidia/NVFP4", "").is_ok(), "negative: a model that names no code of its own starts as it did");
        assert!(payload("Bare/x/BF16", "").is_ok(), "negative: no config.json is not known, and refuses nothing");
        // An HF repo id is no place of the library: refused for that (#228), not for code the start cannot read.
        let repo = payload("openbmb/MiniCPM-o-4_5-awq", "").map_or_else(|error| error.message, |_| String::new());
        assert!(repo.contains("is not in the library") && !repo.contains("its own Python code"), "{repo}");
    }

    #[test]
    fn a_strata_cell_does_not_start_where_no_folder_is_chosen_for_its_files() {
        let folder = TestFolder::new("start-work");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let body = json!({"values": {}, "hostId": "h", "cellId": "c22009", "config": {"RUNNER": "strata", "MODEL_FILE": "q/q-IQ2_XS.gguf", "SPEC_DRAFT_MODEL_FILE": "mtp-q2_0.gguf"}});
        let with = |work: Value| {
            app.admin.saving(|doc| {
                let record = json!({"name": "box", "modelCache": {"keep": 1, "work": work}});
                Topology::of(doc).hosts().insert("h".to_string(), PinsHeld::in_record(&app.runners, record));
            });
            ScoutStart::of(&app).payload(&body).map_or_else(|error| error.message, |_| String::new())
        };
        let refused = with(json!({"dir": "/c", "chosen": false}));
        assert!(refused.contains("no folder is chosen for them on box"), "{refused}");
        app.admin.saving(|doc| {
            Topology::of(doc).aliases().insert("h".into(), json!("Studio"));
        });
        let named = with(json!({"dir": "/c", "chosen": false}));
        assert!(named.contains("no folder is chosen for them on Studio"), "{named}");
        let chosen = with(json!({"dir": "/mnt/hdd", "chosen": true}));
        assert!(
            !chosen.contains("no folder is chosen") && !chosen.contains("does not say where"),
            "chosen, the start goes on: {chosen}"
        );
        let payload = ScoutStart::of(&app).payload(&body).unwrap();
        assert_eq!(payload["workFolder"], true, "the scout keeps its models in that folder");
        std::fs::create_dir_all(app.models_dir().join("a/b/BF16")).unwrap();
        PinsHeld::on(&app, "nowhere");
        let vllm = ScoutStart::of(&app)
            .payload(&json!({"values": {}, "hostId": "nowhere", "cellId": "c22100", "config": {"RUNNER": "vllm", "VLLM_MODEL": "a/b/BF16"}}));
        assert!(vllm.is_ok(), "a runner that writes nothing of its own at a start needs no folder");
        assert_eq!(vllm.unwrap().get("workFolder"), None, "and its models stay the cache's");
    }

    /// Issue #546: a start of a Qwen4-35B-A3B build hands its scout every file Strata reads beside the build — its PLE table, its Loop
    /// file, its tokenizer —, each offered where the controller reads it, so that they come to the machine's fast disk beside the
    /// `.strata` file, where the launcher looks for them (#545). Its line says its family; it reserves on its card Strata's estimate of
    /// its window, and in the machine's memory its PLE table.
    #[test]
    fn a_qwen4_build_s_start_brings_the_files_of_its_folder_and_weighs_them_by_its_table() {
        let folder = TestFolder::new("start-qwen4");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        let wanted = compact_on_a_box(&app);
        let config = json!({"RUNNER": "strata", "MODEL_FILE": wanted[0], "STRATA_CONTEXT": "32768"});
        let start = ScoutStart::of(&app)
            .payload(
                &json!({"values": {"context": "32768","kv-cache":"int8"}, "hostId": "h", "cellId": "c22200", "config": config}),
            )
            .unwrap();
        assert_eq!(start["modelFiles"], json!(wanted), "the build first, then what Strata finds beside it");
        for rel in &wanted {
            assert_eq!(
                start["inPlace"][rel]["path"],
                json!(app.models_dir().join(rel)),
                "{rel}: offered where the controller reads it"
            );
        }
        let command = Coerce::text(start.get("command"));
        assert!(command.contains(&format!("{} --family qwen4 --kv int8 --context 32768", wanted[0])), "{command}");
        assert_eq!(
            start["vram"]["reserveMiB"], 14_847,
            "Strata's estimate of Compact at 32768 tokens, and its 16 requests (#580)"
        );
        assert_eq!(start["ram"]["reserveMiB"], 12_011, "its PLE table and Strata's own");
    }

    /// Issue #530: a start of a build with Loop says it to its launcher (`--loop on`), which hands Strata the Loop file the start brought
    /// beside the build, and reserves on its card Strata's estimate with that file. Loop at a Flash-Next pack is refused in words before
    /// its start: the launcher would refuse it only on the machine, after the pack came there.
    #[test]
    fn a_start_with_loop_says_it_to_the_launcher_and_a_flash_next_pack_with_it_is_refused() {
        let folder = TestFolder::new("start-qwen4-loop");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        let wanted = compact_on_a_box(&app);
        let start = |config: Value| {
            ScoutStart::of(&app).payload(&json!({"values": {"context": config["STRATA_CONTEXT"],"kv-cache":"int8", "loop": config["STRATA_LOOP"]=="1"}, "hostId": "h", "cellId": "c22200", "config": config}))
        };
        let looped =
            start(json!({"RUNNER": "strata", "MODEL_FILE": wanted[0], "STRATA_CONTEXT": "32768", "STRATA_LOOP": "1"})).unwrap();
        let command = Coerce::text(looped.get("command"));
        assert!(command.contains(&format!("{} --family qwen4 --kv int8 --context 32768 --loop on", wanted[0])), "{command}");
        assert_eq!(looped["vram"]["reserveMiB"], 13_374, "Strata's estimate of Compact at 32768 tokens with its Loop file");
        assert_eq!(looped["modelFiles"], json!(wanted), "the Loop file among the files the start brings");
        let pack = json!({"RUNNER": "strata", "MODEL_FILE": "q/q-IQ2_XS.gguf", "SPEC_DRAFT_MODEL_FILE": "mtp-q2_0.gguf", "STRATA_LOOP": "1"});
        assert_eq!(
            start(pack).map_or_else(|error| error.message, |_| String::new()),
            "q-IQ2_XS.gguf is a Flash-Next pack, and Strata runs Loop for a Qwen4-35B-A3B build alone: clear alias role loop"
        );
    }

    /// Issue #555: the form's plan (`POST /api/cell-ram-plan`) says the card a start of a Qwen4 build reserves, the start's own figure
    /// (`vram`): Strata's estimate of its window, with its Loop file where it asks Loop. The form had no answer of it, and its bar said
    /// the card unknown (#547): a person set the window and Loop blind and learned of a short card only from a refused start.
    #[test]
    fn the_form_s_plan_says_the_card_a_build_s_start_reserves_with_loop_and_without() {
        use crate::fleet::ram_plan::{CellRamPlan, PlannedCell};
        let folder = TestFolder::new("start-qwen4-form-card");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        let wanted = compact_on_a_box(&app);
        let build = |pairs: &[(&str, &str)]| {
            let mut config = json!({"RUNNER": "strata", "MODEL_FILE": wanted[0]});
            pairs.iter().for_each(|(field, value)| config[*field] = json!(value));
            config
        };
        let card = |config: Value| {
            let body = json!({"config":config, "values":{"context":config["STRATA_CONTEXT"], "loop": config["STRATA_LOOP"]=="1", "kv-cache":"int8"}});
            let weighed = app.admin.read(|doc| EngineIds::slot_config(doc, &app.runners, &body));
            let form = CellRamPlan::of(&app, &json!(weighed), "h", &PlannedCell::Named("c22200".to_string()));
            let start = ScoutStart::of(&app).payload(&json!({"values": {"context": config["STRATA_CONTEXT"],"kv-cache":"int8", "loop": config["STRATA_LOOP"]=="1"}, "hostId": "h", "cellId": "c22200", "config": config})).unwrap();
            assert_eq!(form["vram"], start["vram"], "the form says the figure its start reserves: {config}");
            form["vram"].clone()
        };
        let why =
            "Qwen4-35B-A3B Compact whole on its card with a window of 32768 tokens and 16 requests at once, by Strata's estimate";
        assert_eq!(
            card(build(&[("STRATA_CONTEXT", "32768")])),
            json!({"device": 0, "reserveMiB": 14_847, "who": "Strata", "why": why, "lower": "alias role context"})
        );
        assert_eq!(card(build(&[("STRATA_CONTEXT", "32768"), ("STRATA_LOOP", "1")]))["reserveMiB"], 13_374, "and its Loop file");
        assert_eq!(card(build(&[]))["reserveMiB"], 16_135, "an empty window is the build's own, 131072, and its 9 requests");
        assert_eq!(card(build(&[("ENV", "CUDA_VISIBLE_DEVICES=3")])), Value::Null, "negative: the machine has no card 3");
        let unnamed = CellRamPlan::of(&app, &build(&[]), "", &PlannedCell::Unnamed);
        assert_eq!(unnamed["vram"], Value::Null, "negative: a form that names no machine has no card to say");
        let wide = CellRamPlan::of(
            &app,
            &json!({"RUNNER":"strata", "MODEL_FILE":build(&[])["MODEL_FILE"], "roleWords":{"context":"1048576"}}),
            "h",
            &PlannedCell::Unnamed,
        );
        assert_eq!(wide["vram"], Value::Null, "negative: a window its table does not weigh is weighed by none");
    }

    /// Issue #580: the requests a build holds at once are one fact of its start. The figure of its card counts them, in the form's plan
    /// and in the start alike, and the start tells them to the launcher (`CARAVAN_STRATA_PARALLEL`), which writes them as Strata's
    /// `parallel`. Strata chose them at its start and the plan counted one: Compact at 32K held 16 on a 3090, whose card held 17 012 MiB
    /// where the plan said 13 234 (07.12). The count follows card 0, the card Strata reads, and Loop holds one.
    #[test]
    fn the_plan_and_the_start_read_a_build_s_requests_from_one_place() {
        use crate::fleet::ram_plan::{CellRamPlan, PlannedCell};
        let folder = TestFolder::new("start-qwen4-requests");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        let wanted = compact_on_a_box(&app);
        let on_card = |total_mib: i64, pairs: &[(&str, &str)]| {
            app.admin.saving(|doc| {
                let record = json!({"name": "box", "gpus": [{"index": 0, "memoryTotalMiB": total_mib, "memoryFreeMiB": total_mib}],
                    "cpu": {"ram": {"totalGb": 60.0, "usedGb": 8.0}}, "modelCache": {"keep": 1, "work": {"dir": "/mnt/nvme", "chosen": true}}});
                Topology::of(doc).hosts().insert("h".to_string(), PinsHeld::in_record(&app.runners, record));
            });
            let mut config = json!({"RUNNER": "strata", "MODEL_FILE": wanted[0], "STRATA_CONTEXT": "32768"});
            pairs.iter().for_each(|(field, value)| config[*field] = json!(value));
            let body = json!({"config":config, "values":{"context":config["STRATA_CONTEXT"], "loop": config["STRATA_LOOP"]=="1", "kv-cache":"int8"}});
            let weighed = app.admin.read(|doc| EngineIds::slot_config(doc, &app.runners, &body));
            let form = CellRamPlan::of(&app, &json!(weighed), "h", &PlannedCell::Named("c22200".to_string()));
            let start = ScoutStart::of(&app).payload(&json!({"values": {"context": config["STRATA_CONTEXT"],"kv-cache":"int8", "loop": config["STRATA_LOOP"]=="1"}, "hostId": "h", "cellId": "c22200", "config": config})).unwrap();
            assert_eq!(form["vram"], start["vram"], "the form says the figure its start reserves: {config}");
            (start["env"]["CARAVAN_STRATA_PARALLEL"].clone(), start["vram"]["reserveMiB"].clone())
        };
        assert_eq!(
            on_card(24_576, &[]),
            (json!("16"), json!(14_847)),
            "a 3090: 13 234 MiB of one request, 15 states of 107.52 more"
        );
        assert_eq!(on_card(16_384, &[]), (json!("10"), json!(14_202)), "a card of 16 GiB: 10 requests, 9 states more");
        assert_eq!(on_card(24_576, &[("STRATA_LOOP", "1")]), (json!("1"), json!(13_374)), "Loop: one request and its file");
    }

    /// A machine `h` of one card of 24 GiB, 60 GB of RAM and a chosen fast disk, and the build Compact in the library: its files,
    /// the `.strata` one first, then what Strata finds beside it (#546).
    pub(super) fn compact_on_a_box(app: &App) -> Vec<String> {
        let build = "Qwen4-35B-A3B-Strata/strata-engine/compact";
        let files = [
            "Qwen4-35B-A3B-Compact.strata",
            "Qwen4-35B-A3B-PLE-Q4.gguf",
            "Qwen4-35B-A3B-Loop.safetensors",
            "tokenizer/tokenizer.json",
            "tokenizer/tokenizer_config.json",
            "tokenizer/chat_template.jinja",
            "tokenizer/generation_config.json",
        ];
        let wanted: Vec<String> = files.iter().map(|name| format!("{build}/{name}")).collect();
        for rel in &wanted {
            let path = app.models_dir().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"fixture").unwrap();
        }
        app.admin.saving(|doc| {
            let record = json!({"name": "box", "gpus": [{"index": 0, "memoryTotalMiB": 24_576, "memoryFreeMiB": 24_000}],
                "cpu": {"ram": {"totalGb": 60.0, "usedGb": 8.0}}, "modelCache": {"keep": 1, "work": {"dir": "/mnt/nvme", "chosen": true}}});
            Topology::of(doc).hosts().insert("h".to_string(), PinsHeld::in_record(&app.runners, record));
        });
        wanted
    }

    /// The copies of an assembly are asked of a group's machine with the payload its first start will carry (issue #303), and the ask comes
    /// before the group is in the document. A llama.cpp cell keeps its files where the model cache keeps them, so the ask has to say itself
    /// that this assembly belongs to the group: said nothing, the machine answers for the shelf the assembly will not read from — the model
    /// cache, with its switch and its figures — and the copies of a group's assembly never come at all.
    #[test]
    fn the_ask_of_a_group_s_shelf_is_a_payload_that_lives_on_the_fast_disk() {
        let folder = TestFolder::new("start-of-group");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        std::fs::write(app.models_dir().join("m/q.gguf"), b"GGUF").unwrap();
        let body = json!({"values": {}, "hostId": "h", "cellId": "c22100", "modelPath": "m/q.gguf", "config": {"MODEL_FILE": "m/q.gguf"}});
        let machine = |work: Value| {
            app.admin.saving(|doc| {
                let record = json!({"name": "box", "modelCache": {"keep": 1, "work": work}});
                Topology::of(doc).hosts().insert("h".to_string(), PinsHeld::in_record(&app.runners, record));
            });
        };
        machine(json!({"dir": "/c", "chosen": false}));
        // A cell of no group asks nothing of the fast disk: its files come to the model cache, as they did before any of this existed.
        assert_eq!(ScoutStart::of(&app).payload(&body).unwrap().get("workFolder"), None, "negative: a cell of no group");
        let refused = ScoutStart::of_group(&app, "g7").payload(&body).map_or_else(|error| error.message, |_| String::new());
        assert!(
            refused.contains("an assembly of the on-demand group g7") && refused.contains("no folder is chosen for them on box"),
            "{refused}"
        );
        machine(json!({"dir": "/mnt/nvme", "chosen": true}));
        assert_eq!(
            ScoutStart::of_group(&app, "g7").payload(&body).unwrap()["workFolder"],
            true,
            "the shelf is asked with the payload of a start that reads from it"
        );
        assert_eq!(
            ScoutStart::of(&app).payload(&body).unwrap().get("workFolder"),
            None,
            "negative: chosen, and a cell of no group still asks nothing of it"
        );
    }

    /// The speculation switch of the cell form and of the new-cell wizard writes "none" when it is off (static/js/cell-plan.js
    /// CellDraft.OFF), and keeps the draft file: the start the controller sends a scout carries no draft then. It wrote an empty type
    /// until 2026-11-07, and an empty type with a file named launches the file by the file's own type.
    #[test]
    fn a_start_whose_speculation_is_switched_off_sends_no_draft() {
        let folder = TestFolder::new("start-draft-off");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        PinsHeld::on(&app, "h");
        let start = ScoutStart::of(&app);
        let args = |spec_type: &str| -> Vec<String> {
            let config = json!({"MODEL_FILE": "m/q.gguf", "SPEC_TYPE": spec_type, "SPEC_DRAFT_MODEL_FILE": "m/mtp-q.gguf"});
            let payload =
                start.payload(&json!({"values": {"draft-type": if spec_type=="none" { "none" } else { "draft-mtp" }}, "hostId": "h", "cellId": "c22100", "modelPath": "m/q.gguf", "config": config})).unwrap();
            Coerce::list(payload.get("args")).iter().map(|word| Coerce::text(Some(word))).collect()
        };
        let off = args("none");
        assert!(
            off.windows(2).any(|pair| pair == ["--spec-type", "none"]) && !off.iter().any(|word| word == "--model-draft"),
            "switched off: {off:?}"
        );
        let empty = args("");
        assert!(empty.windows(2).any(|pair| pair == ["--spec-type", "draft-mtp"]), "{empty:?}");
        assert!(empty.iter().any(|word| word == "--model-draft"), "an empty type with a file named loads it: {empty:?}");
    }

    #[test]
    fn a_start_names_its_cell_and_the_range_and_no_port() {
        let folder = TestFolder::new("start-lease");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        PinsHeld::on(&app, "h");
        let start = ScoutStart::of(&app);
        let body = json!({"values": {}, "hostId": "h", "cellId": "c3f9a02b1", "modelPath": "m/q.gguf", "config": {"MODEL_FILE": "m/q.gguf", "PORT": "22007"}});
        let scout = |version: &str| {
            let record = PinsHeld::in_record(&app.runners, json!({"scoutVersion": version}));
            app.admin.saving(|doc| Topology::of(doc).hosts().insert("h".to_string(), record));
        };
        let payload = start.payload(&body).unwrap();
        assert_eq!(payload["cellId"], "c3f9a02b1");
        assert_eq!(payload["ports"], json!({"base": app.paths.cell_ports.base, "upper": app.paths.cell_ports.upper}));
        assert_eq!(payload.get("port"), None, "negative: no port is sent — the scout leases one");
        assert_eq!(payload["config"].get("PORT"), None, "nor in the config");
        let args: Vec<String> = Coerce::list(payload.get("args")).iter().map(|word| Coerce::text(Some(word))).collect();
        assert!(args.windows(2).any(|pair| pair == ["--port", "{{PORT}}"]), "{args:?}");
        assert!(
            start.payload(&json!({"hostId": "h", "port": 22007, "config": {}})).is_err(),
            "negative: a start by port names no cell"
        );
        scout("2.45.0");
        let old = start.payload(&body).map_or_else(|error| error.message, |_| String::new());
        assert!(old.contains("update the scout"), "a scout that holds a port for every cell is told to update: {old}");
        scout("2.47.1");
        let old = start.payload(&body).map_or_else(|error| error.message, |_| String::new());
        assert!(
            old.contains("has no door to its cells") && old.contains("2.48.0"),
            "negative: a scout with no door would start a cell nobody reaches: {old}"
        );
        scout("2.63.0");
        assert!(
            start.payload(&body).is_ok(),
            "the scout that leases and opens its cells, and runs the version's server, starts it"
        );
        let args: Vec<String> =
            Coerce::list(start.payload(&body).unwrap().get("args")).iter().map(|word| Coerce::text(Some(word))).collect();
        assert!(args.windows(2).any(|pair| pair == ["--host", "127.0.0.1"]), "on its machine's loopback: {args:?}");
    }

    /// A start on a machine whose scout is too old for it is said by a key (#787): with the machine as the board calls it, the scout it has and the one it
    /// needs. Whatever the start needs the scout for, a person has one thing to do.
    #[test]
    fn a_start_on_an_old_scout_is_said_by_a_key() {
        let folder = TestFolder::new("start-old-scout");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        PinsHeld::on(&app, "a");
        let body = json!({"values": {}, "hostId": "h", "cellId": "c3f9a02b1", "modelPath": "m/q.gguf", "config": {"MODEL_FILE": "m/q.gguf"}});
        for (have, need) in [("2.45.0", "2.46.0"), ("2.47.1", "2.48.0"), ("2.62.0", "2.63.0")] {
            app.admin.saving(|doc| {
                let record = PinsHeld::in_record(&app.runners, json!({"name": "box", "scoutVersion": have}));
                Topology::of(doc).hosts().insert("h".to_string(), record);
            });
            let said = ScoutStart::of(&app).payload(&body).unwrap_err().answer();
            assert_eq!(said["key"], "startScoutOld", "{said}");
            assert_eq!(said["params"], json!({"host": "box", "have": have, "need": need}), "{said}");
        }
    }

    /// Issue #229: an engine installed from its package lies in a folder of its version, `~/engines/<id>/<version>`. The start names that
    /// folder to the launcher when the machine says the version the package installs stands there whole; otherwise no version is in use,
    /// and the start is refused in words (#424) — the launcher never runs the engine's home of before.
    #[test]
    fn a_start_runs_on_the_version_folder_its_machine_installed_from_the_package() {
        let folder = TestFolder::new("start-engine-home");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let plan = app.runners.plan("moonshine").expect("the moonshine package says a source").clone();
        let installed = |state: &str, version: &str| json!([{"engine": "moonshine", "version": version, "state": state, "path": format!("/home/u/engines/moonshine/{version}")}]);
        let line = |list: Value| {
            app.admin.saving(|doc| {
                Topology::of(doc).hosts().insert("h".to_string(), json!({"name": "box", "installedEngines": list}));
            });
            let body = json!({"hostId": "h", "cellId": "c3f9a02b1", "config": {"RUNNER": "moonshine", "MOONSHINE_MODEL": "en"}});
            ScoutStart::of(&app).payload(&body).map(|payload| Coerce::text(payload.get("shellLine")))
        };
        let export = format!("export {}=\"/home/u/engines/moonshine/{}\"", rules::EngineHome::ENV, plan.version());
        let said = line(installed("installed", plan.version())).unwrap();
        assert!(said.contains(&export), "{said}");
        assert!(said.find(&export) < said.find("exec "), "named before the launcher runs: {said}");
        for (list, why) in [
            (installed("failed", plan.version()), "an install that failed"),
            (installed("installed", "0.0.1"), "another version"),
            (json!([]), "nothing installed"),
            (Value::Null, "a scout that does not say what it installed"),
        ] {
            let refused = line(list).unwrap_err();
            assert_eq!(refused.status, 409, "negative: {why} is no version in use: {}", refused.message);
        }
    }

    /// Issue #306: a start runs on the version chosen for its machine where it stands there whole, is refused in words where it does
    /// not — never run on another version quietly —, and runs on the package's version, as before, where nothing is chosen.
    #[test]
    fn a_start_runs_on_the_version_chosen_for_its_machine_and_refuses_one_the_machine_lost() {
        let folder = TestFolder::new("start-engine-choice");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let pin = app.runners.plan("moonshine").expect("the moonshine package says a source").version().to_string();
        let row = |version: &str| json!({"engine": "moonshine", "version": version, "state": "installed", "path": format!("/home/u/engines/moonshine/{version}")});
        app.admin.saving(|doc| {
            Topology::of(doc)
                .hosts()
                .insert("h".to_string(), json!({"name": "box", "installedEngines": [row("0.1.5"), row(&pin)]}));
        });
        let body = json!({"hostId": "h", "cellId": "c3f9a02b1", "engineId": "E2", "config": {"RUNNER": "moonshine", "MOONSHINE_MODEL": "en"}});
        let line = |b: &Value| ScoutStart::of(&app).payload(b).map(|payload| Coerce::text(payload.get("shellLine")));
        let export = |version: &str| format!("export {}=\"/home/u/engines/moonshine/{version}\"", rules::EngineHome::ENV);
        let put_ids = |ver: Value| {
            app.admin.saving(|doc| {
                doc.insert(
                    "engineIds".to_string(),
                    json!({"next": 3, "ids": [
                        {"number": "E1", "name": null, "engine": "moonshine", "version": {"kind": "package"}, "place": 1},
                        {"number": "E2", "name": null, "engine": "moonshine", "version": ver, "place": 2}
                    ]}),
                )
            });
        };
        put_ids(json!({"kind": "package"}));
        assert!(line(&body).unwrap().contains(&export(&pin)), "package rule: the package's version, as before");
        put_ids(json!({"kind": "exact", "value": "0.1.5"}));
        let said = line(&body).unwrap();
        assert!(said.contains(&export("0.1.5")) && !said.contains(&export(&pin)), "the exact version of E2: {said}");
        put_ids(json!({"kind": "exact", "value": "0.1.4"}));
        let refused = line(&body).unwrap_err();
        assert_eq!(refused.status, 409, "{}", refused.message);
        for word in ["moonshine", "0.1.4", "box", "/engines"] {
            assert!(refused.message.contains(word), "the refusal names {word}: {}", refused.message);
        }
        app.admin.saving(|doc| Topology::of(doc).aliases().insert("h".to_string(), json!("Студия")));
        let own_line = json!({"command": "{home}/run --port {port}"});
        for (launch, whose) in [(Value::Null, "the engine's line"), (own_line, "the ID's own line")] {
            app.admin.saving(|doc| Coerce::put(&mut doc["engineIds"]["ids"][1], "launch", launch));
            let named = line(&body).unwrap_err().message;
            assert!(
                named.contains("moonshine 0.1.4 is not installed whole on Студия:"),
                "{whose}, by its name on the board (#736): {named}"
            );
        }
        app.admin.saving(|doc| Coerce::put(&mut doc["engineIds"]["ids"][1], "launch", Value::Null));
        let other = json!({"hostId": "h", "cellId": "c3f9a02b2", "engineId": "E1", "config": {"RUNNER": "moonshine", "MOONSHINE_MODEL": "en"}});
        assert!(line(&other).unwrap().contains(&export(&pin)), "negative: another engine ID's version moves nothing here");
    }

    /// Issue #424: an engine of a package starts only on a version of its package in use on its machine — the one chosen for it, else
    /// the one its package pins, installed there whole. With none in use the start is refused in words that name the engine, the
    /// package's version, the machine and /engines, before the scout is asked — the same for a command cell's line, llama.cpp's own
    /// server and PrismML's fork —, never sent to start on what the machine ran before the package. A machine whose scout says nothing of
    /// its installs is told to update it. A runner of no package, a typed command, has no version to run on, and starts as it did.
    #[test]
    fn a_start_with_no_version_of_its_package_in_use_is_refused_in_words() {
        let folder = TestFolder::new("start-only-on-a-version");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        std::fs::write(app.models_dir().join("m/q.gguf"), b"GGUF").unwrap();
        std::fs::write(app.models_dir().join("m/bonsai-PQ2_0.gguf"), b"GGUF").unwrap();
        let payload = |installed: Value, config: Value| {
            app.admin.saving(|doc| {
                let host = json!({"name": "box", "scoutVersion": "2.63.0", "prismRuntime": {"supported": true}, "installedEngines": installed});
                Topology::of(doc).hosts().insert("h".to_string(), host);
            });
            let model = Coerce::text(config.get("MODEL_FILE"));
            ScoutStart::of(&app)
                .payload(&json!({"values": {}, "hostId": "h", "cellId": "c3f9a02b1", "modelPath": model, "config": config}))
        };
        let at = |engine: &str, version: &str| json!([{"engine": engine, "version": version, "state": "installed", "path": format!("/home/u/engines/{engine}/{version}")}]);
        for (engine, config) in [
            ("moonshine", json!({"RUNNER": "moonshine", "MOONSHINE_MODEL": "en"})),
            ("llama-server", json!({"MODEL_FILE": "m/q.gguf"})),
            ("prism", json!({"RUNNER": "prism", "MODEL_FILE": "m/bonsai-PQ2_0.gguf"})),
        ] {
            let pin = app.runners.plan(engine).expect("the package says a source").version().to_string();
            for (installed, why) in [(json!([]), "nothing installed"), (at(engine, "0.0.1"), "another version, not chosen")] {
                let refused = payload(installed, config.clone()).unwrap_err();
                assert_eq!(refused.status, 409, "{engine}, {why}: {}", refused.message);
                for word in [engine, "runs only from a version of its package", pin.as_str(), "box", "/engines"] {
                    assert!(refused.message.contains(word), "{engine}, {why}: the refusal names {word}: {}", refused.message);
                }
            }
            let unsaid = payload(Value::Null, config.clone()).unwrap_err();
            assert_eq!(unsaid.status, 409, "{}", unsaid.message);
            assert!(
                unsaid.message.contains("update the scout") && unsaid.message.contains("box"),
                "{engine}: a scout that says nothing of its installs is told to update: {}",
                unsaid.message
            );
            assert!(payload(at(engine, &pin), config).is_ok(), "negative: {engine} on the version its package pins starts");
        }
        let typed =
            payload(json!([]), json!({"RUNNER": "custom", "COMMAND": "serve --port $PORT"})).map_err(|error| error.message);
        assert!(typed.is_ok(), "negative: a typed command is no package, and starts with no version: {typed:?}");
    }

    /// Issue #229: llama.cpp's own start (no command line: the scout runs its server with the arguments sent) names the folder of the
    /// version in use on its machine (`EngineUse`) the way a command cell's line does — the package's version, or the one chosen for the
    /// machine —, a chosen version the machine lost is refused in words, and a scout that would run its build of before instead is
    /// refused in words. Where no version is in use, the start is refused in words too (#424), whatever the scout.
    #[test]
    fn a_llama_start_names_the_folder_of_the_version_in_use_on_its_machine() {
        let folder = TestFolder::new("start-llama-home");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        std::fs::write(app.models_dir().join("m/q.gguf"), b"GGUF").unwrap();
        let pin = app.runners.plan("llama-server").expect("the llama.cpp package says a source").version().to_string();
        let row = |state: &str, version: &str| json!({"engine": "llama-server", "version": version, "state": state, "path": format!("/home/u/engines/llama-server/{version}")});
        let payload = |list: Value, scout: &str| {
            app.admin.saving(|doc| {
                let host = json!({"name": "box", "scoutVersion": scout, "installedEngines": list});
                Topology::of(doc).hosts().insert("h".to_string(), host);
            });
            let body = json!({"values": {}, "hostId": "h", "cellId": "c22100", "modelPath": "m/q.gguf", "config": {"MODEL_FILE": "m/q.gguf"}});
            ScoutStart::of(&app).payload(&body)
        };
        let said = payload(json!([row("installed", &pin)]), "2.63.0").unwrap();
        assert_eq!(
            said["engineHome"],
            json!(format!("/home/u/engines/llama-server/{pin}")),
            "the folder of the package's version"
        );
        assert!(said.get("args").is_some_and(Value::is_array), "the arguments go as they did: {said}");
        let old = payload(json!([row("installed", &pin)]), "2.62.0").unwrap_err().message;
        assert!(
            old.contains("what it ran before the package") && old.contains("2.63.0"),
            "negative: a scout that ignores the folder would start what it ran before: {old}"
        );
        app.admin.saving(|doc| {
            doc.insert(
                "engineIds".to_string(),
                json!({"next": 2, "ids": [
                    {"number": "E1", "name": null, "engine": "llama-server", "version": {"kind": "exact", "value": "b12854"}, "place": 1}
                ]}),
            )
        });
        let chosen = payload(json!([row("installed", &pin), row("installed", "b12854")]), "2.63.0").unwrap();
        assert_eq!(chosen["engineHome"], json!("/home/u/engines/llama-server/b12854"), "the exact version of the engine ID");
        let lost = payload(json!([row("installed", &pin)]), "2.63.0").unwrap_err();
        assert_eq!(lost.status, 409, "an exact version the machine lost: {}", lost.message);
        assert!(lost.message.contains("b12854") && lost.message.contains("/engines"), "{}", lost.message);
        app.admin.saving(|doc| {
            doc.insert(
                "engineIds".to_string(),
                json!({"next": 2, "ids": [
                    {"number": "E1", "name": null, "engine": "llama-server", "version": {"kind": "package"}, "place": 1}
                ]}),
            )
        });
        for (list, why) in [
            (json!([row("installing", &pin)]), "an install that runs"),
            (json!([row("installed", "b1")]), "another version, not chosen"),
            (json!([]), "nothing installed"),
            (Value::Null, "a scout that does not say what it installed"),
        ] {
            let refused = payload(list, "2.60.0").unwrap_err();
            assert!(
                refused.status == 409 && refused.message.contains("runs only from a version of its package"),
                "negative: {why} is no version in use, and no scout runs its build of before: {}",
                refused.message
            );
        }
    }

    /// Issue #229: PrismML's start names the folder of its version in use as llama.cpp's does, on a scout that runs it there; with none in
    /// use it is refused in words (#424), never sent to the runtime of before.
    #[test]
    fn a_prism_start_names_the_folder_of_its_version_in_use() {
        let folder = TestFolder::new("start-prism-home");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        std::fs::write(app.models_dir().join("m/bonsai-PQ2_0.gguf"), b"GGUF").unwrap();
        let pin = app.runners.plan("prism").expect("the PrismML package says a source").version().to_string();
        let home = format!("/home/u/engines/prism/{pin}");
        let payload = |list: Value| {
            app.admin.saving(|doc| {
                let host = json!({"name": "box", "scoutVersion": "2.63.0", "prismRuntime": {"supported": true}, "installedEngines": list});
                Topology::of(doc).hosts().insert("h".to_string(), host);
            });
            let config = json!({"RUNNER": "prism", "MODEL_FILE": "m/bonsai-PQ2_0.gguf"});
            let body =
                json!({"values": {}, "hostId": "h", "cellId": "c22100", "modelPath": "m/bonsai-PQ2_0.gguf", "config": config});
            ScoutStart::of(&app).payload(&body)
        };
        let said = payload(json!([{"engine": "prism", "version": pin, "state": "installed", "path": home}])).unwrap();
        assert_eq!(said["engineHome"], json!(home), "the folder of the package's version");
        let none = payload(json!([])).unwrap_err();
        assert_eq!(none.status, 409, "negative: none installed, refused in words: {}", none.message);
    }

    /// Issue #322: a fork of llama.cpp added by link starts as llama.cpp's own server does, from the folder of its version in use — the
    /// version its stored package pins — and a scout that runs no fork is refused in words, not answered «unknown native runner».
    #[test]
    fn a_fork_added_by_link_starts_from_the_folder_of_its_version() {
        let folder = TestFolder::new("start-fork-home");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        std::fs::write(app.models_dir().join("m/q.gguf"), b"GGUF").unwrap();
        app.admin.saving(|doc| {
            let link = json!({"url": "https://example.org/sierra-fork.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
            let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": crate::domain::runner::LINKED_FORK});
            let added = json!({"sierra-fork": entry});
            crate::domain::engine_adds::EngineAdds::linked(doc, &app.runners).unwrap();
            EngineIds::ensure_for_engine(doc, &app.runners, "sierra-fork").unwrap();
            doc.insert("addedEngines".to_string(), added);
        });
        let home = "/home/u/engines/sierra-fork/v1";
        let payload = |scout: &str, list: Value| {
            app.admin.saving(|doc| {
                let host = json!({"name": "box", "scoutVersion": scout, "installedEngines": list});
                Topology::of(doc).hosts().insert("h".to_string(), host);
            });
            let config = json!({"RUNNER": "sierra-fork", "MODEL_FILE": "m/q.gguf"});
            let body = json!({"values": {}, "hostId": "h", "cellId": "c22100", "modelPath": "m/q.gguf", "config": config});
            ScoutStart::of(&app).payload(&body)
        };
        let installed = json!([{"engine": "sierra-fork", "version": "v1", "state": "installed", "path": home}]);
        let said = payload("2.66.0", installed.clone()).unwrap();
        assert_eq!(said["engineHome"], json!(home), "the folder of the version its stored package pins");
        assert!(said.get("args").is_some_and(Value::is_array), "llama.cpp's arguments: {said}");
        let old = payload("2.65.0", installed).unwrap_err().message;
        assert!(
            old.contains("cannot start a sierra-fork cell") && old.contains("2.66.0"),
            "negative: an older scout, in words: {old}"
        );
        let none = payload("2.66.0", json!([])).unwrap_err();
        assert_eq!(none.status, 409, "{}", none.message);
        assert!(
            none.message.contains("runs only from a version of its package"),
            "negative: none installed, refused in words: {}",
            none.message
        );
    }

    /// Issue #758: where a build reads its pictures, on the line its start hands the scout. A fork added by link is told only what it does
    /// not do by itself (#324): it lays a projector on a card, and `--mmproj-offload` is a word its version may not know (ik_llama.cpp
    /// 4b410dc refuses it, t0002 the other one too) — so a card, said or not, is the file alone, and the memory of the machine, which the
    /// operator chose, is `--no-mmproj-offload`. A build with every layer in the memory sees no card, and nothing has to be said of the
    /// projector. llama.cpp's own server and PrismML's are told their place in either word, as before, an empty field the memory.
    #[test]
    fn a_fork_is_told_of_its_projector_only_what_it_does_not_do_by_itself() {
        let folder = TestFolder::new("start-fork-pictures");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        for name in ["m/q.gguf", "m/p.gguf"] {
            std::fs::write(app.models_dir().join(name), b"GGUF").unwrap();
        }
        crate::domain::runner::hold_fork(&app, "sierra-fork", &crate::domain::runner::seeing_fork());
        let pin = |engine: &str| app.runners.plan(engine).expect("its package says a source").version().to_string();
        let installed: Vec<Value> = [("sierra-fork", "v1".to_string()), ("prism", pin("prism")), ("llama-server", pin("llama-server"))]
            .iter()
            .map(|(engine, version)| json!({"engine": engine, "version": version, "state": "installed", "path": format!("/home/u/engines/{engine}/{version}")}))
            .collect();
        app.admin.saving(|doc| {
            let host = json!({"name": "box", "scoutVersion": "2.70.0", "installedEngines": installed, "prismRuntime": {"supported": true}});
            Topology::of(doc).hosts().insert("h".to_string(), host);
        });
        let line = |runner: &str, layers: &str, offload: Option<&str>, own: &str| {
            let mut config = json!({"RUNNER": runner, "MODEL_FILE": "m/q.gguf", "MMPROJ_FILE": "m/p.gguf", "N_GPU_LAYERS": layers, "EXTRA_ARGS": own});
            if let Some(word) = offload {
                config["OFFLOAD_MMPROJ"] = json!(word);
            }
            let body = json!({"values": {}, "hostId": "h", "cellId": "c22100", "modelPath": "m/q.gguf", "config": config});
            let args = ScoutStart::of(&app).payload(&body).unwrap()["args"].clone();
            args.as_array().unwrap().iter().map(|word| word.as_str().unwrap().to_string()).collect::<Vec<_>>().join(" ")
        };
        let head =
            |layers: &str| format!("--host 127.0.0.1 --port {{{{PORT}}}} --model {{{{MODEL_PATH}}}} --n-gpu-layers {layers}");
        let pictures = "--mmproj {{MMPROJ_PATH}}";
        for runner in ["llama-server", "prism"] {
            for (layers, offload, word) in [
                ("999", None, "--no-mmproj-offload"),
                ("999", Some(""), "--no-mmproj-offload"),
                ("999", Some("1"), "--mmproj-offload"),
                ("999", Some("0"), "--no-mmproj-offload"),
                ("0", None, "--no-mmproj-offload"),
                ("0", Some("1"), "--mmproj-offload"),
                ("0", Some("0"), "--no-mmproj-offload"),
            ] {
                assert_eq!(
                    line(runner, layers, offload, "-rtr"),
                    format!("{} --metrics {pictures} {word} --no-webui -rtr", head(layers)),
                    "{runner}, {layers} layers on the card, OFFLOAD_MMPROJ={offload:?}: as before"
                );
            }
        }
        for (layers, offload, word) in [
            ("999", None, ""),
            ("999", Some(""), ""),
            ("999", Some("1"), ""),
            ("999", Some("0"), " --no-mmproj-offload"),
            ("0", None, ""),
            ("0", Some("1"), ""),
            ("0", Some("0"), ""),
        ] {
            assert_eq!(
                line("sierra-fork", layers, offload, "-rtr"),
                format!("{} {pictures}{word} -rtr", head(layers)),
                "a fork, {layers} layers on the card, OFFLOAD_MMPROJ={offload:?}"
            );
        }
        assert_eq!(
            line("sierra-fork", "999", Some("1"), "--no-mmproj-offload"),
            format!("{} {pictures} --no-mmproj-offload", head("999")),
            "the build's own words come last, as they are"
        );
    }

    /// Issue #398: a package added by link that says its start line starts by that line — a cell of a command line, run from the folder
    /// of the version in use on its machine (the one its stored package pins), with the files its line names brought — and is refused in
    /// words where no version is in use, never sent to start from no folder at all.
    #[test]
    fn a_package_added_by_link_starts_by_its_line_from_the_folder_of_its_version() {
        let folder = TestFolder::new("start-linked-line");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        std::fs::write(app.models_dir().join("m/q.gguf"), b"GGUF").unwrap();
        app.admin.saving(|doc| {
            let link = json!({"url": "https://example.org/sierra-serve.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
            let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": crate::domain::runner::LINKED_SERVE});
            doc.insert("addedEngines".to_string(), json!({"sierra-serve": entry}));
        });
        let home = "/home/u/engines/sierra-serve/v1";
        let payload = |list: Value| {
            app.admin.saving(|doc| {
                Topology::of(doc).hosts().insert("h".to_string(), json!({"name": "box", "installedEngines": list}));
            });
            let config =
                json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "8192", "EXTRA_ARGS": "--verbose"});
            ScoutStart::of(&app).payload(&json!({"hostId": "h", "cellId": "c22100", "config": config}))
        };
        let said = payload(json!([{"engine": "sierra-serve", "version": "v1", "state": "installed", "path": home}])).unwrap();
        assert_eq!(said["cellKind"], "command", "a cell of a command line, not llama.cpp's start");
        let command = format!(
            "\"$CARAVAN_ENGINE_HOME\"/bin/serve --host 127.0.0.1 --port \"$PORT\" --model {}m/q.gguf --ctx 8192 --verbose",
            crate::domain::runner::MODELS_ROOT
        );
        assert_eq!(said["command"], json!(command));
        let line = Coerce::text(said.get("shellLine"));
        let named = format!("export {}=\"{home}\"", rules::EngineHome::ENV);
        assert!(line.contains(&named) && line.ends_with(&format!("exec {command}")), "{line}");
        assert!(line.find(&named) < line.find("export SERVE_LIB="), "the folder named before its variables read it: {line}");
        assert_eq!(said["modelFiles"], json!(["m/q.gguf"]), "the scout brings the model its line names");
        assert_eq!(said["healthPath"], "/health");
        let none = payload(json!([])).unwrap_err();
        assert_eq!(none.status, 409, "{}", none.message);
        assert!(none.message.contains("runs only from a version of its package"), "negative: none installed: {}", none.message);
    }

    #[test]
    fn whisper_offers_a_complete_library_folder_and_preserves_the_saved_size() {
        let folder = TestFolder::new("start-whisper-folder");
        let app = TestApp::over(&folder.path, &[]);
        PinsHeld::on(&app, "h");
        let body =
            json!({"hostId": "h", "cellId": "c3f9a02b1", "config": {"RUNNER": "whisper", "WHISPER_MODEL": "large-v3-turbo"}});
        let model = "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default";
        let folder = app.models_dir().join(model);
        let request = || ScoutStart::of(&app).payload(&body);
        assert_eq!(request().unwrap()["modelFiles"], json!([]), "the machine can still use its library");
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["config.json", "model.bin", "vocabulary.json"] {
            std::fs::write(folder.join(name), b"fixture").unwrap();
        }
        assert!(request().unwrap_err().message.contains("incomplete or conflicting"), "the tokenizer must be present");
        std::fs::write(folder.join("tokenizer.json"), b"fixture").unwrap();
        let start = request().unwrap();
        assert_eq!(start["modelFiles"], json!([model]));
        assert_eq!(start["inPlace"][model], json!({"path": folder, "dir": true}));
        assert_eq!(start["config"]["WHISPER_MODEL"], "large-v3-turbo");
        let line = Coerce::text(start.get("shellLine"));
        assert!(line.contains("export HF_HUB_OFFLINE=\"1\";") && line.ends_with(model), "{line}");
        assert!(line.contains("exec bash \"$HOME/run_whisper.sh\" \"$PORT\" large-v3-turbo "), "{line}");
    }

    /// Issue #228: a translate start hands the scout the library's folder of its repository when the controller holds it whole, and
    /// nothing while it does not — the cell then reads the folder in its machine's library, or says to download (#436: no cache of before
    /// stands in). A folder that is there and lacks a file is refused in words, before any scout is asked.
    #[test]
    fn translate_offers_a_whole_library_folder_and_refuses_one_that_lacks_a_file() {
        let folder = TestFolder::new("start-translate-folder");
        let app = TestApp::over(&folder.path, &[]);
        PinsHeld::on(&app, "h");
        let body = json!({"hostId": "h", "cellId": "c3f9a02b2", "config": {"RUNNER": "translate"}});
        let model = "nllb-200-distilled-600M/facebook/default";
        let folder = app.models_dir().join(model);
        let request = || ScoutStart::of(&app).payload(&body);
        let start = request().unwrap();
        assert_eq!(
            start["modelFiles"],
            json!([]),
            "no folder here: the cell reads the folder in its machine's library, which may hold it"
        );
        let line = Coerce::text(start.get("shellLine"));
        assert!(line.contains("export HF_HUB_OFFLINE=\"1\"; export TRANSFORMERS_OFFLINE=\"1\";"), "offline, always: {line}");
        assert!(line.ends_with(&format!("{model} eng_Latn rus_Cyrl")), "one folder, then two languages: {line}");
        assert!(!line.contains("facebook/nllb-200-distilled-600M"), "no separate repository argument: {line}");
        assert!(!line.contains("HUGGINGFACE_HUB_CACHE"), "negative: no cache of before is named (#436): {line}");
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["config.json", "tokenizer_config.json", "pytorch_model.bin"] {
            std::fs::write(folder.join(name), b"fixture").unwrap();
        }
        let refused = request().unwrap_err();
        assert_eq!(refused.status, 409);
        assert!(refused.message.contains("no tokenizer: tokenizer.json or sentencepiece.bpe.model"), "{}", refused.message);
        std::fs::write(folder.join("sentencepiece.bpe.model"), b"fixture").unwrap();
        let start = request().unwrap();
        assert_eq!(start["modelFiles"], json!([model]));
        assert_eq!(start["inPlace"][model], json!({"path": folder, "dir": true}));
        let directory =
            json!({"hostId": "h", "cellId": "c3f9a02b2", "config": {"RUNNER": "translate", "TRANSLATE_MODEL": "/data/nllb"}});
        assert_eq!(
            ScoutStart::of(&app).payload(&directory).unwrap()["modelFiles"],
            json!([]),
            "a directory of its own is no folder to bring"
        );
    }

    /// Issue #342: a Basalt start never tells the engine a budget of experts it refuses — `--resident-budget-gib 0`, which Basalt 0.5.5
    /// answers in its log with "needs N > 0", after the scout has started it. Experts the caravan did not weigh are told nothing, and the
    /// engine sizes them by its own rule; a ceiling the operator wrote that leaves them less than the least budget is refused here,
    /// before the scout is asked, in words that name what does not fit and what to do; a budget the operator named rides as it was.
    #[test]
    fn a_basalt_start_never_tells_the_engine_a_budget_of_experts_it_refuses() {
        let folder = TestFolder::new("start-basalt-budget");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| crate::tests::OwnerAliases::put(doc, &app.runners));
        std::fs::create_dir_all(app.models_dir().join("m")).unwrap();
        // The live pack of issue #203 (its table read on 2026-11-20): a case, not a source.
        let kv = json!({"general.architecture": "qwen4exp",
            "qwen4exp.block_count": 48, "qwen4exp.context_length": 262144, "qwen4exp.embedding_length": 2560,
            "qwen4exp.attention.head_count_kv": 2, "qwen4exp.attention.key_length": 256, "qwen4exp.attention.value_length": 256,
            "qwen4exp.full_attention_interval": 4, "qwen4exp.expert_count": 512});
        let sections = [
            ("dense", 1_485_688_320),
            ("dense.index", 93_449),
            ("experts", 50_292_326_400),
            ("experts.layout", 1_449),
            ("gguf", 58_924_268_544),
            ("mtp/dense", 116_099_072),
            ("mtp/experts", 707_788_800),
            ("mtp/draft_vocab", 425_196),
            ("hc8", 712_920_832),
            ("tokenizer/merged", 9_500_000),
        ];
        crate::tests::basalt_pack_at(&app.models_dir().join("m/pack.basalt"), &kv, &sections);
        let start = ScoutStart::of(&app);
        // A machine of 64 GiB that holds 8 (`ram`), and the fields of the start beside the pack's (`fields`).
        let asked = |ram: Value, fields: Value| {
            app.admin.saving(|doc| {
                let machine = json!({"name": "box", "gpus": [], "cpu": {"ram": ram}, "modelCache": {"work": {"chosen": true}}});
                Topology::of(doc).hosts().insert("h".to_string(), PinsHeld::in_record(&app.runners, machine));
            });
            let mut config = json!({"RUNNER": "basalt", "MODEL_FILE": "m/pack.basalt", "CTX_SIZE": "262144", "PARALLEL": "1"});
            for (field, value) in fields.as_object().into_iter().flatten() {
                config[field] = value.clone();
            }
            start.payload(&json!({"values": {"context":"262144", "parallel":config["PARALLEL"], "kv-cache":config["KV_CACHE_DTYPE"], "experts-in-ram-gib":config["BASALT_RESIDENT_GIB"]}, "hostId": "h", "cellId": "c22100", "modelPath": "m/pack.basalt", "config": config}))
        };
        let reported = json!({"totalGb": 64.0, "usedGb": 8.0});
        let told = |payload: &Value| payload["env"]["CARAVAN_RESIDENT_EXPERTS_MIB"].as_str().map(str::to_string);
        let weighed = asked(reported.clone(), json!({})).unwrap();
        let experts = told(&weighed).and_then(|said| said.parse::<i64>().ok()).expect("the weighed experts are told");
        assert!(experts >= 1024, "a weighed share of a GiB and more is told, as #327 tells it: {experts} MiB");
        assert!(
            weighed["command"].as_str().is_some_and(|line| !line.contains(" --resident-budget-gib ")),
            "{}",
            weighed["command"]
        );

        // Case 1: the caravan did not weigh the experts — two slots, a cache width the rule does not know, a machine that said nothing
        // of who lives in it. Nothing is told, and the line's `auto` leaves the engine its own rule.
        for (why, ram, fields) in [
            ("two slots", reported.clone(), json!({"PARALLEL": "2"})),
            ("a k8v4 cache", reported.clone(), json!({"KV_CACHE_DTYPE": "k8v4"})),
            ("a machine that said nothing of its residents", json!({"totalGb": 64.0}), json!({})),
        ] {
            let payload =
                asked(ram, fields).unwrap_or_else(|refused| panic!("{why}: the start goes on, not {}", refused.message));
            assert_eq!(told(&payload), None, "{why}: nothing weighed, nothing told — never a budget of nought");
            assert!(payload["command"].as_str().is_some_and(|line| !line.contains(" --resident-budget-gib ")), "{why}");
        }

        // Case 2: the operator's ceiling stands under the rest of the need — no expert would fit in RAM. Case 3: it leaves them less
        // than a GiB, which whole GiB down is nought. Both are refused before the scout, with the ceiling that would hold them.
        for ceiling in ["8", "12"] {
            let refused = asked(reported.clone(), json!({"MEMORY_CEILING_GB": ceiling})).unwrap_err();
            for word in [&format!("{ceiling} GiB"), "MEMORY_CEILING_GB", "at least 1 GiB", "13 GiB or more", "or clear it"] {
                assert!(refused.message.contains(word), "{ceiling} GiB: «{word}» in «{}»", refused.message);
            }
        }
        let held = asked(reported.clone(), json!({"MEMORY_CEILING_GB": "13"})).unwrap();
        let held = told(&held).and_then(|said| said.parse::<i64>().ok()).expect("13 GiB leaves a GiB of experts, and it is told");
        assert!(
            (1024..2048).contains(&held),
            "negative: the least ceiling the words name holds a budget the engine takes: {held}"
        );

        // The operator's budget: weighed as asked, where the rest of the need is not; a ceiling that leaves it under a GiB is a refusal.
        let named = asked(reported.clone(), json!({"PARALLEL": "2", "BASALT_RESIDENT_GIB": "30"})).unwrap();
        assert_eq!(told(&named).as_deref(), Some("30720"), "the operator's 30 GiB, told as the need weighed it");
        assert!(named["command"].as_str().is_some_and(|line| line.contains(" --resident-budget-gib 30 ")));
        let squeezed = asked(reported, json!({"BASALT_RESIDENT_GIB": "30", "MEMORY_CEILING_GB": "12"})).unwrap_err();
        assert!(
            squeezed.message.contains("13 GiB or more"),
            "the operator's budget under their own ceiling: {}",
            squeezed.message
        );
    }

    /// Issue #459: a stop its scout confirmed changes what runs on the machine's cards, and the controller reads the machine's state at
    /// once — the record says the run gone, and the moment it was stopped, before the machine's next beat. A stop the scout refused reads
    /// nothing; a state that names no controller is no report, and the record stays as it was until the machine's next one.
    #[test]
    fn a_stop_its_scout_confirmed_brings_the_machine_s_state_at_once() {
        let folder = TestFolder::new("start-stop-read");
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let cell = "c0a1b2c3d";
        ServerCells::of(&app).fixture_slot("box", cell, Some(&json!({"MODEL_FILE": "m.gguf"})), None, None).unwrap();
        let up = json!([{"id": cell, "running": true, "phase": "running", "pid": 7}]);
        let scout = |stop: Value, state: Value| {
            let row = |path: &str, body: &Value| {
                (
                    path.to_string(),
                    "200 OK".to_string(),
                    "Content-Type: application/json\r\n".to_string(),
                    body.to_string().into_bytes(),
                )
            };
            let scout = StandIn::table_whole(vec![
                row("/api/pairing", &json!({"hostId":"box"})),
                row("/api/llama-node/stop", &stop),
                row("/api/state", &state),
            ]);
            let report = json!({"host": {"id": "box", "name": "box"}, "agentUrl": scout.address(), "llamaNodes": up});
            FleetReads::of(&app).record(&report, false).unwrap();
            scout
        };
        let nodes = || app.admin.change(|doc| Topology::of(doc).hosts()["box"]["llamaNodes"].clone());
        let gone = json!({"host": {"id": "box", "name": "box"}, "controllerUrl": "http://controller.test", "llamaNodes": []});
        let stop = || ScoutStart::of(&app).stop(&json!({"hostId": "box", "cellId": cell})).unwrap();

        let refused = scout(json!({"ok": false, "error": "not killing it"}), gone.clone());
        assert_eq!(stop()["ok"], json!(false));
        assert_eq!(refused.targets(), ["/api/pairing", "/api/llama-node/stop"], "negative: a stop refused reads nothing more");
        assert_eq!(nodes()[0]["id"], json!(cell), "and the record names the run as before");

        let unnamed = scout(json!({"ok": true}), json!({"host": {"id": "box", "name": "box"}, "llamaNodes": []}));
        assert_eq!(stop()["ok"], json!(true));
        assert_eq!(unnamed.targets(), ["/api/pairing", "/api/llama-node/stop", "/api/state"]);
        assert_eq!(nodes()[0]["id"], json!(cell), "negative: a state that names no controller is no report");
        assert_eq!(FleetReads::of(&app).pull("box"), Err("its scout's state names no controller".to_string()));

        clock.pass(5);
        let confirmed = scout(json!({"ok": true}), gone);
        assert_eq!(stop(), json!({"ok": true, "hostId": "box", "result": {"ok": true}}), "the stop answers as it always did");
        assert_eq!(
            confirmed.targets(),
            ["/api/pairing", "/api/llama-node/stop", "/api/state"],
            "the stop, then the machine's state"
        );
        let named = nodes().as_array().unwrap().iter().filter(|node| node["id"] == cell).count();
        assert_eq!(named, 0, "the record says the run gone at once: {}", nodes());
        let slot = app.admin.change(|doc| Topology::of(doc).slot(cell));
        assert_eq!(AssemblyRuns::last_stop(&slot), json!({"state": "known", "at": 1_005}), "and when it was stopped");
    }

    /// Issue #737: the run a stop ended goes to the journal, and the stop does not wait for the journal's disk, in whose hands the thread of the
    /// journal stands: as it reads, so the machine's first report finds the journal unread, and as it writes.
    #[test]
    fn a_stop_does_not_wait_for_the_disk_of_the_journal() {
        for writes in [false, true] {
            let folder = TestFolder::new("start-stop-stuck-disk");
            let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
            let cell = "c0a1b2c3d";
            ServerCells::of(&app).fixture_slot("box", cell, Some(&json!({"MODEL_FILE": "m.gguf"})), None, None).unwrap();
            let row = |path: &str, body: &Value| {
                let fields = "Content-Type: application/json\r\n".to_string();
                (path.to_string(), "200 OK".to_string(), fields, body.to_string().into_bytes())
            };
            let gone = json!({"host": {"id": "box"}, "controllerUrl": "http://controller.test", "llamaNodes": []});
            let scout = StandIn::table_whole(vec![
                row("/api/pairing", &json!({"hostId": "box"})),
                row("/api/llama-node/stop", &json!({"ok": true})),
                row("/api/state", &gone),
            ]);
            let up = json!([{"id": cell, "running": true, "phase": "running", "pid": 7, "uptimeSec": 60}]);
            let report = json!({"host": {"id": "box", "name": "box"}, "agentUrl": scout.address(), "llamaNodes": up});
            let heard = || drop(FleetReads::of(&app).record(&report, false).unwrap());
            if writes {
                heard();
            }
            let disk = StuckDisk::after(usize::from(writes), &app.journal.runs.disk);
            std::thread::scope(|scope| {
                scope.spawn(|| MachineRuns::of(&app, app.now_whole()).work());
                disk.holds_somebody();
                if !writes {
                    heard();
                }
                assert_eq!(ScoutStart::of(&app).stop(&json!({"hostId": "box", "cellId": cell})).unwrap()["ok"], json!(true));
                let nodes = app.admin.change(|doc| Topology::of(doc).hosts()["box"]["llamaNodes"].clone());
                let named = nodes.as_array().unwrap().iter().filter(|node| node["id"] == cell).count();
                assert_eq!(named, 0, "the record says the run gone at once: {nodes}");
                assert!(disk.answers(), "the disk stood all the while, the journal read before: {writes}");
            });
        }
    }

    #[test]
    fn the_models_folder_stays_this_controller_s_own_word() {
        let cell = ScoutCellConfig::new(Some(&json!({"A": 1, "LLAMA_MODELS_DIR": "/there"})), "/here");
        assert!(!cell.sent.contains_key("LLAMA_MODELS_DIR"));
        let located = cell.located("m.gguf");
        assert_eq!(located["LLAMA_MODELS_DIR"], "/here");
        assert_eq!(located["MODEL_FILE"], "m.gguf");
    }
}
