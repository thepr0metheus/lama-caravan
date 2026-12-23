//! A generic command cell (`CELL_KIND="command"`): checked on the request, launched in the background, as a llama cell is. Runs an arbitrary managed process in the same single-process cell. SECURITY: this executes a controller-supplied shell
//! command on this host; only the trusted admin can reach this endpoint. Until 2.31 all of it ran on the request, the download too: the controller waits 10 s for the answer, so a model of any size answered "timed out".

use crate::cells::Cells;
use crate::cells::logs::CellLogs;
use crate::cells::records::NewRecord;
use crate::cells::table::Cell;
use crate::errors::AppError;
use crate::log::Log;
use crate::models::cache_off::LibraryFinder;
use crate::models::{CacheKeeper, ModelFetcher};
use crate::starts::StartRequest;
use crate::starts::assets::{AdapterAssetsSpec, CellAssets};
use crate::starts::models_root::ModelsRoot;
use rules::{Coerce, EngineHome, ModelName, ScopeSizing};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The start on the request.
pub(super) struct CommandStart {
    start: StartRequest,
}

impl CommandStart {
    /// Answers the request.
    pub(super) fn run(start: StartRequest) -> Result<Value, AppError> {
        Self { start }.answer()
    }

    /// The command and its start line. The controller sends the whole start line: shell flags, exports, workdir, exec. This scout used to rebuild it, and the mirror had already lost `set -euo pipefail`: one config, two behaviours. Refusing beats guessing.
    fn lines(&self) -> Result<(String, String), AppError> {
        let said = StartRequest::word_of(&self.start.payload, "command");
        let said = if said.is_empty() { StartRequest::word_of(&self.start.config, "COMMAND") } else { said };
        let command = Self::without_exec(&said).to_string();
        if command.is_empty() {
            return Err(AppError::new("command is required for a command cell"));
        }
        let shell_line = StartRequest::word_of(&self.start.payload, "shellLine");
        if shell_line.is_empty() {
            return Err(AppError::new(
                "controller sent no shellLine for this command cell — it is older than this agent (needs lama-caravan v1.3.115+)",
            ));
        }
        Ok((command, shell_line))
    }

    /// Why this start cannot go: the cell is busy, or the machine holds too little of its cards or of its memory for what the start
    /// asks, or the need of it stands above the bound the machine draws around one more of its cells. All four are said before a
    /// port is leased, so a refusal leaves the cell holding nothing.
    fn refusal(&self, cell: &Arc<Cell>) -> Option<Value> {
        let start = &self.start;
        start
            .busy(cell)
            .or_else(|| start.short_of_vram(&cell.id))
            .or_else(|| start.short_of_ram(&cell.id))
            .or_else(|| start.above_bound(cell))
    }

    fn answer(mut self) -> Result<Value, AppError> {
        // Every refusal that needs no port comes before the lease: a refusal leaves the cell holding nothing.
        self.lines()?;
        let files = self.model_files()?;
        let adapter_assets = AdapterAssetsSpec::parse(self.start.payload.get("adapterAssets"))?;
        self.start.process_env()?;
        let id = self.start.cell_id()?;
        let cell = self.start.cells.table.at(&id);
        if let Some(refusal) = self.refusal(&cell) {
            return Ok(refusal);
        }
        let (models, keeper) = self.start.shelf()?;
        let (models, keeper) = (Arc::clone(models), Arc::clone(keeper));
        let port = self.start.lease_port(&cell)?;
        let (command, shell_line) = self.lines()?;
        let environment = self.start.process_env()?;
        let ram_mib = self.start.promised_ram();
        let sizing = self.start.scope_sizing();
        let start = &self.start;
        let model_path = StartRequest::word_of(&start.payload, "modelPath");
        let name = ModelName::of(Some(&Value::Object(start.config.clone())), &model_path, &id);
        let cache_models = start.cache_models();
        {
            let mut facts = cell.facts();
            facts.ram_mib = ram_mib;
            facts.ram_sizing = sizing;
            facts.name.clone_from(&name);
            facts.cache_models = cache_models;
        }
        start.cells.asks(&cell, &files, &keeper);
        let shown = files.first().cloned().unwrap_or_else(|| Coerce::first_letters(&command, 80).to_string());
        start.begins(&cell, &shown);
        let said = StartRequest::word_of(&start.payload, "healthPath");
        let health_unsaid = said.is_empty();
        let health_path = if health_unsaid { "/health".to_string() } else { Coerce::text(start.payload.get("healthPath")) };
        let launch = CommandLaunch {
            cells: Arc::clone(&start.cells),
            models,
            keeper,
            id: id.clone(),
            port,
            cell,
            command,
            shell_line,
            files,
            cache_models,
            hints: start.hints(),
            environment,
            name,
            health_path,
            health_unsaid,
            ram_mib,
            sizing,
            adapter_assets,
        };
        start.in_background(&id, move || launch.run());
        Ok(json!({"ok": true, "status": "starting", "phase": "resolving", "cellId": id, "port": port}))
    }

    /// `re.sub(r"^\s*exec\s+", "", line).strip()`.
    fn without_exec(line: &str) -> &str {
        let stripped = Coerce::strip(line);
        match stripped.strip_prefix("exec") {
            Some(rest) if rest.starts_with(char::is_whitespace) => Coerce::strip(rest),
            _ => stripped,
        }
    }

    /// The model files the command reads: the start's own answer (`StartRequest::files`), which is the same list the shelf is asked to
    /// hold for an assembly of an on-demand group before its first start (issue #303).
    fn model_files(&self) -> Result<Vec<String>, AppError> {
        self.start.command_files()
    }
}

/// The slow half of a command cell's start, off the request thread: the model files, the launcher's files from the controller, the cell's scratch folder, the process and its record, or nothing, when the cell was stopped meanwhile.
struct CommandLaunch {
    cells: Arc<Cells>,
    /// The shelf its models are kept on, and its keeper.
    models: Arc<ModelFetcher>,
    keeper: Arc<CacheKeeper>,
    /// The cell's own name.
    id: String,
    /// The port its run was leased.
    port: i64,
    /// The cell the request made: the cancel token. Taken on the request: a stop in between would otherwise be met by a fresh cell and missed.
    cell: Arc<Cell>,
    command: String,
    shell_line: String,
    files: Vec<String>,
    cache_models: bool,
    hints: Option<Value>,
    environment: Map<String, Value>,
    name: String,
    health_path: String,
    /// The start named no address of its health: `/health` stands in.
    health_unsaid: bool,
    ram_mib: i64,
    /// What the scope above this launch is sized by, as the request said it: the need and the operator's ceiling (issue #192).
    sizing: ScopeSizing,
    /// Optional per-engine-ID adapter files to sync into isolated `~/caravan-adapters/<engineId>/` (#719).
    adapter_assets: Option<AdapterAssetsSpec>,
}

impl CommandLaunch {
    fn holds(&self) -> bool {
        self.cells.table.holds(&self.id, &self.cell)
    }

    /// A start that failed says why, and gives its port back: no run of it holds the port.
    fn say_failed(&self, words: &str) {
        self.cells.table.say(&self.id, &json!({"phase": "error", "error": words}));
        self.cells.table.release(&self.cell);
    }

    /// Each model file where this machine reads it: in place, in the cache, or downloaded now. Without the download the failure was quiet: the cell came up on its port and said "model file not found" only in its own log.
    /// The progress is the WHOLE volume the start brings, as a llama cell's is (issue #262): a Strata cell is a command cell, and its bar used to
    /// say each file's own size, falling back at every part's turn.
    fn fetch(&self) -> Result<Vec<String>, AppError> {
        self.models.fetch_all(&self.files, self.cache_models, &self.id, self.hints.as_ref())
    }

    /// The controller owns the cell servers: its current copy is picked up before the launcher this command names runs. Never fatal.
    fn sync_assets(&self) {
        let assets = CellAssets {
            controller: self.cells.config.text("controllerUrl"),
            fields: self.models.token_fields(),
            home: self.cells.paths.home.clone(),
            http: &self.cells.http,
        };
        let synced = assets.sync(&self.command);
        if !synced.is_empty() {
            let words: Vec<String> = synced.iter().map(|(name, word)| format!("{name}={}", Coerce::text(Some(word)))).collect();
            Log::line(&format!("[llama-node] cell-assets {} — {}", self.id, words.join(", ")));
        }
    }

    /// What the cell makes from its model: on its models' shelf and kept with them, so that a start of the same model uses what the last one made; emptied at the start when they are not kept.
    fn scratch(&self) -> std::io::Result<String> {
        if !self.cache_models {
            self.models.clear_scratch(&self.id);
        }
        let scratch = self.models.scratch(&self.id);
        std::fs::create_dir_all(&scratch)?;
        Ok(scratch.display().to_string())
    }

    /// Synchronize optional engine ID adapter files; fails hard on download/hash errors without silent fallback (#719).
    fn sync_adapter(&self) -> Result<Option<PathBuf>, AppError> {
        let Some(spec) = self.adapter_assets.as_ref() else {
            return Ok(None);
        };
        let assets = CellAssets {
            controller: self.cells.config.text("controllerUrl"),
            fields: self.models.token_fields(),
            home: self.cells.paths.home.clone(),
            http: &self.cells.http,
        };
        assets.sync_adapter(spec).map(Some)
    }

    /// Expand a leading `~/` against this scout's own home directory so test and service homes stay isolated.
    fn expand_home(&self, raw: &str) -> String {
        if raw == "~" {
            self.cells.paths.home.display().to_string()
        } else if let Some(rest) = raw.strip_prefix("~/") {
            self.cells.paths.home.join(rest).display().to_string()
        } else {
            raw.to_string()
        }
    }

    /// What the process starts with beside the scout's own environment: the controller's, where its line finds the models, said by this
    /// scout (`ModelsRoot`: the folder its file came to, or for a start of no file the library of this machine), and its scratch folder.
    /// Nothing of the hub: a line says its own switches off the network, and so do whisper's and NLLB's launchers and servers whatever
    /// line started them — until #436 this scout added them to those two launchers, for a line saved before #228 that read a hub cache.
    fn environment_of(&self, held: &[String], scratch: String, adapter_dir: Option<&Path>) -> Map<String, Value> {
        let mut environment = self.environment.clone();
        for key in [EngineHome::ENV, "CARAVAN_ADAPTER_DIR"] {
            if let Some(val) = environment.get(key).and_then(Value::as_str).map(str::to_string) {
                environment.insert(key.to_string(), json!(self.expand_home(&val)));
            }
        }
        if let Some(dir) = adapter_dir {
            environment.insert("CARAVAN_ADAPTER_DIR".to_string(), json!(dir.display().to_string()));
        }
        let library = self.models.off.library();
        let root = ModelsRoot::of(&self.files, held.first().map(String::as_str), library.as_deref(), LibraryFinder::carries_mark);
        if let Some(words) = root.said(&self.id) {
            Log::line(&words);
        }
        if let Some(word) = root.word() {
            environment.insert(ModelsRoot::VARIABLE.to_string(), json!(word));
        }
        environment.insert(StartRequest::SCRATCH_ENV.to_string(), json!(scratch));
        environment
    }

    fn run(&self) {
        let (port, id) = (self.port, self.id.clone());
        if !self.holds() {
            Log::line(&format!("[llama-node] {id} start cancelled — the cell was stopped before it began"));
            return;
        }
        let held = match self.fetch() {
            Ok(held) => held,
            Err(error) => {
                if self.holds() {
                    self.say_failed(&error.message);
                }
                return;
            }
        };
        if !self.holds() {
            Log::line(&format!("[llama-node] {id} start cancelled — the cell was stopped mid-download"));
            return;
        }
        let model_abs = held.first().cloned().unwrap_or_default(); // absent-ok: a command of no model files reads none.
        let mut runtime = Map::new();
        runtime.insert("modelPath".to_string(), json!(model_abs));
        runtime.insert("port".to_string(), json!(port));
        runtime.insert("cellKind".to_string(), json!("command"));
        runtime.insert("command".to_string(), json!(self.command));
        if let Some((_, rest)) = held.split_first().filter(|(_, rest)| !rest.is_empty()) {
            runtime.insert("files".to_string(), json!(rest));
        }
        let weight = self.cells.table.splits().bytes_of(&held);
        let now = self.cells.clock.epoch() as i64;
        let shown = Coerce::first_letters(&self.command, 80);
        self.cells.table.say(&id, &json!({"phase": "loading", "modelPath": shown, "downloadedBytes": 0, "totalBytes": 0, "error": "", "startedAt": now, "modelBytes": weight}));
        let log_path = self.cells.logs.path(CellLogs::COMMAND, &id);
        self.sync_assets();
        let adapter_dir = match self.sync_adapter() {
            Ok(dir) => dir,
            Err(error) => {
                self.say_failed(&error.message);
                return;
            }
        };
        let scratch = match self.scratch() {
            Ok(scratch) => scratch,
            Err(error) => {
                self.say_failed(&error.to_string());
                return;
            }
        };
        let environment = self.environment_of(&held, scratch, adapter_dir.as_deref());
        let result = self.cell.process.start_command(
            &self.shell_line,
            runtime.clone(),
            Some(log_path.clone()),
            &environment,
            &self.sizing,
            self.cells.promises_of_others(&self.id),
        );
        self.settle(runtime, &result, &log_path);
    }

    fn settle(&self, runtime: Map<String, Value>, result: &Value, log_path: &Path) {
        let (port, id) = (self.port, self.id.as_str());
        let ok = result.get("ok") == Some(&Value::Bool(true));
        if ok && !self.holds() {
            Log::line(&format!("[llama-node] {id} stopped during startup — terminating the fresh process"));
            self.cell.process.stop();
            return;
        }
        if !ok {
            let said =
                if Coerce::truthy(result.get("error")) { Coerce::text(result.get("error")) } else { "start failed".to_string() };
            self.say_failed(&said);
            return;
        }
        self.cells.table.say(id, &json!({"phase": "running", "error": ""}));
        // A marker for re-adoption: the exec'd command line with $PORT expanded (the shell resolves it before exec, so ps shows the resolved form).
        let line = self.command.replace("$PORT", &port.to_string()).replace("~/", "");
        let record = NewRecord {
            kind: "command",
            port: Some(port),
            // absent-ok: `result.get("pid") or 0`: a start that says no pid is found by its marker.
            pid: result.get("pid").and_then(Value::as_i64).unwrap_or(0),
            marker: Coerce::first_letters(&line, 120).to_string(),
            config: runtime,
            log: log_path.display().to_string(),
            cache_models: self.cache_models,
            health_path: self.health_path.clone(),
            health_unsaid: self.health_unsaid,
            launch: self.cell.process.launch_spec(),
            name: self.name.clone(),
            ram_mib: self.ram_mib,
            ram_need: self.sizing.need,
        };
        self.cells.records.launched(&self.cell, record);
        if self.cache_models {
            self.keeper.commit(id);
        }
    }
}

#[cfg(test)]
mod tests;
