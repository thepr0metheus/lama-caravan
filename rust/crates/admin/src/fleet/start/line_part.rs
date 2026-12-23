//! What a start runs: a command cell's line, or the words of `llama.cpp`'s own server and its forks (#229, #424, #651): the half of a
//! start that says what runs, apart from start.rs, which builds the request.

use super::{ScoutCellConfig, ScoutStart};
use crate::config::builder::{CellCommand, FoundFiles};
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::engine_ids::{EngineIdRow, OwnLine};
use crate::fleet::adapter_assets::AdapterAssets;
use crate::fleet::build_line::BuildLine;
use crate::fleet::launch::LaunchScript;
use crate::fleet::model_cache::ModelCache;
use crate::models::model_list::ModelList;
use crate::models::model_tables::ModelTables;
use rules::{AppError, Coerce, TrialPlan};
use serde_json::{Map, Value, json};

impl ScoutStart<'_> {
    /// The command half of a start. `weighed`: the build as the start weighs it (`ScoutStart::weighed`).
    pub(super) fn command_part(
        &self,
        payload: &mut Value,
        body: &Value,
        weighed: &BuildFields,
        found: &FoundFiles,
        hints: &mut Map<String, Value>,
    ) -> Result<(), AppError> {
        let config = payload.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        let runner = self.app.runners.for_config(&config);
        Coerce::put(payload, "cellKind", json!("command"));
        let cells = CellCommand::of(self.app);
        let mut files: Vec<String> = runner.model_file_values(&config).into_iter().map(|(_, value)| value).collect();
        // A place the library lacks is refused before the scout is asked (#228).
        files.extend(cells.library_model(&config, found)?);
        if let Some(model) = ModelTables::of(runner.row(), &config) {
            let root = self.app.models_dir();
            if let Some(folders) = model.offer(&root)? {
                // The folders a model of a package's table reads go whole to the scout (#228, #437): its own, and a companion's.
                hints.extend(folders.iter().map(|(place, folder)| (place.clone(), json!({"path": folder, "dir": true}))));
                files.extend(folders.into_iter().map(|(place, _)| place));
            } else if self.trying {
                // The chosen folder may have disappeared since the trial picked it. Only an ordinary cell starts without it: its line
                // reads the folder in the library of its machine, or refuses in words (#436: no cache of before stands in).
                return Err(AppError::new(format!(
                    "{} {}: library folder {} went away while planning the trial; a trial downloads none",
                    runner.row().id,
                    model.word(),
                    root.join(model.folder()).display(),
                )));
            }
        }
        Coerce::put(payload, "modelFiles", json!(files));
        let run = cells.run_config(&config, found);
        // The line of the build's values where it keeps them (#651 step 2), of its fields otherwise: the one line the board says too.
        let line = BuildLine::of(self.app);
        let command = match &self.trial {
            Some(trial) => line.command_line(&run, &trial.values, &trial.engine, &trial.aliases)?.text(),
            None => line.command(body, &run)?,
        };
        Coerce::put(payload, "command", json!(command));
        Coerce::put(payload, "healthPath", json!(OwnLine::health_path(None, runner, &config)));
        let host = self.host_record(body);
        // The version in use on the machine — the one chosen for it, else the one its package pins —, where the machine says it stands
        // whole: the start runs on it (issues #229, #306). A trial runs on the version it tries, which its scout fills in. A package's
        // start with none in use is refused in words (`line_home`, #424).
        let home = if self.trying { Some(TrialPlan::HOME_MARK.to_string()) } else { self.line_home(body, &host, runner)? };
        let line = LaunchScript::of(self.app).command_cell_shell_line_on(&run, home.as_deref(), &command)?;
        Coerce::put(payload, "shellLine", json!(line));
        if command.is_empty() {
            return Err(AppError::new("command is required for a command cell"));
        }
        let gpus = Coerce::list(host.get("gpus"));
        self.vram_part(payload, weighed, &gpus);
        self.ram_part(payload, weighed, found, &gpus, body)?;
        Ok(())
    }

    /// The half of a start that runs no command line, `llama.cpp`'s own server and Prism's fork: the arguments the scout runs the server
    /// with, its environment, what it promises of the machine's memory, and — for a runner of a package (#229) — the folder of the version
    /// in use on the machine (`EngineUse`: chosen for it, else the one its package pins, where the machine has it whole) as `engineHome`,
    /// which the scout runs the version's server from. A start with no version in use is refused in words as a command cell's is (#424),
    /// and a scout that would run its build of before in the version's place is refused in words. A trial names no folder: its scout fills
    /// the one it tries (`TrialPlan::HOME_MARK`). `weighed`: the build as the start weighs it (`ScoutStart::weighed`).
    pub(super) fn server_part(
        &self,
        payload: &mut Value,
        body: &Value,
        config: &BuildFields,
        weighed: &BuildFields,
        found: &FoundFiles,
        model_path: &str,
    ) -> Result<(), AppError> {
        let runner = self.app.runners.for_config(config);
        let host = self.host_record(body);
        // A machine whose cache is off reads its model from the library, whatever the controller's own place for it.
        let over_network = found.over_network() || ModelCache::reads_over_network(&host);
        let line = BuildLine::of(self.app);
        let args = match &self.trial {
            Some(trial) => {
                let header = found.get(Field::MODEL_FILE.name()).map_or_else(String::new, |at| at.path.clone());
                line.remote(config, &trial.values, &trial.engine, &trial.aliases, over_network, &header)?.argv()
            }
            None => line.scout_line(body, config, found, over_network)?,
        };
        Coerce::put(payload, "args", json!(args));
        let env: Map<String, Value> = runner.launch_env(config).into_iter().map(|(key, value)| (key, json!(value))).collect();
        Coerce::put(payload, "env", Value::Object(env));
        self.ram_part(payload, weighed, found, &Coerce::list(host.get("gpus")), body)?;
        if model_path.is_empty() {
            return Err(AppError::new("modelPath is required"));
        }
        if self.trying {
            return Ok(());
        }
        let row = runner.row();
        if let Some(folder) = self.version_folder(body, &host, row.id)? {
            let cannot = format!("would start {} on what it ran before the package, not on the version in use", row.id);
            self.needs_scout(body, Self::RUNS_VERSIONS, &cannot)?;
            Coerce::put(payload, "engineHome", json!(folder));
        }
        Ok(())
    }

    /// Custom launch half for an engine ID carrying `launch` (#719): verifies adapter review and minimum scout version,
    /// expands `launch.command`, sets `healthPath`, `CARAVAN_ENGINE_HOME`, `CARAVAN_ADAPTER_DIR`, and `adapterAssets`,
    /// and skips unmeasured RAM blocking on the first start.
    pub(super) fn engine_id_launch_part(
        &self,
        payload: &mut Value,
        body: &Value,
        row: &EngineIdRow,
        cell: &ScoutCellConfig,
        model_path: &str,
    ) -> Result<(), AppError> {
        let Some(launch) = row.launch.as_ref() else {
            return Err(AppError::with_status("engine id has no custom launch", 500));
        };
        let assets = AdapterAssets::of(self.app);
        let adapter_assets = AdapterAssets::payload_assets(row)?;
        if adapter_assets.is_some() {
            self.needs_scout(body, Self::ADAPTER_ASSETS, "cannot sync engine id adapter files")?;
        }
        let host = self.host_record(body);
        let host_id = Coerce::text(body.get("hostId"));
        let home = if self.trying { Some(TrialPlan::HOME_MARK.to_string()) } else { assets.engine_home(row, &host, &host_id)? };
        let (command, shell_line, env) = assets.build_start(row, launch, body, &cell.sent, model_path, home.as_deref())?;
        if command.is_empty() {
            return Err(AppError::new("launch.command expanded to an empty command"));
        }
        let located = cell.located(model_path);
        let found = CellCommand::of(self.app).model_paths(&located, Some(&ModelList::locations(self.app, true)));
        let hints: Map<String, Value> = found.iter().filter_map(|(_, at)| at.hint().map(|hint| (at.rel.clone(), hint))).collect();
        Coerce::put(payload, "cellKind", json!("command"));
        let model_files: Vec<String> = if model_path.is_empty() { Vec::new() } else { vec![model_path.to_string()] };
        Coerce::put(payload, "modelFiles", json!(model_files));
        Coerce::put(payload, "command", json!(command));
        Coerce::put(payload, "shellLine", json!(shell_line));
        let runner = self.app.runners.for_config(&cell.sent);
        Coerce::put(payload, "healthPath", json!(OwnLine::health_path(Some(row), runner, &cell.sent)));
        if !env.is_empty() {
            Coerce::put(payload, "env", Value::Object(env));
        }
        if let Some(adapter_payload) = adapter_assets {
            Coerce::put(payload, "adapterAssets", adapter_payload);
        }
        Coerce::put(payload, "inPlace", Value::Object(hints));
        Ok(())
    }
}
