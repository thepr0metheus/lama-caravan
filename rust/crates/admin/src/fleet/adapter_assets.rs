//! Controller-side launch expansion and adapter asset delivery for engine IDs with custom `launch` (issue #719).
//!
//! Keeps adapter asset lookup (`GET /api/cell-assets/engine-id`), pre-start review gating (`409` when unreviewed),
//! placeholder expansion (`{home}`, `{adapter}`, `{model}`, `{host}`, `{port}`, `{name}`, `{extra}`, `{commands}`),
//! and `shellLine` assembly in one cohesive place.

use crate::app::App;
use crate::config::args::LlamaArgs;
use crate::config::shell::ShellSplit;
use crate::domain::aliases::{AliasLine, BuildValues, CaravanValues, OwnPlace, ServicePart, ZeroWindow};
use crate::domain::build_fields::{BuildFields, Field};
use crate::domain::engine_choices::{EngineChoices, EnginePins, EngineUse};
use crate::domain::engine_ids::{AdapterFile, AdapterStore, EngineIdLaunch, EngineIdRow, EngineIds};
use crate::domain::installed_engines::InstalledEngines;
use crate::domain::runner::MODELS_ROOT;
use crate::fleet::build_line::BuildLine;
use crate::fleet::launch::LaunchScript;
use rules::{AppError, CellDoor, Coerce, EngineHome, EnvField, ShellWord};
use serde_json::{Map, Value, json};
use std::path::Path;

/// Adapter asset delivery and launch assembly for an `App`.
pub struct AdapterAssets<'app> {
    app: &'app App,
}

impl<'app> AdapterAssets<'app> {
    /// Environment variable pointing to the isolated adapter folder on the scout (`~/caravan-adapters/<engineId>`).
    pub const ADAPTER_ENV: &'static str = "CARAVAN_ADAPTER_DIR";
    /// Prefix under the scout's home directory where adapters live.
    pub const ADAPTER_ROOT_REL: &'static str = "caravan-adapters";
    /// Refusal message returned before contacting the scout when an adapter lacks review.
    pub const UNREVIEWED_MSG: &'static str = "переходник не готов: ждёт проверки другим агентом";

    /// Adapter assets bound to `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Content-addressed blob store on this controller's data disk.
    pub fn store(&self) -> AdapterStore {
        let root = self
            .app
            .paths
            .data_dir
            .clone()
            .or_else(|| self.app.paths.admin_state_file.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| self.app.paths.project_root.join("var")); // absent-ok: state file always has a parent directory
        AdapterStore::of(&root)
    }

    /// Fetch one adapter file's metadata and verified bytes for a scout or API request.
    pub fn bytes(&self, id: &str, rev: Option<u64>, name: &str) -> Result<(u64, AdapterFile, Vec<u8>), AppError> {
        let store = self.store();
        self.app.admin.read(|doc| EngineIds::adapter_file(doc, &self.app.runners, &store, id, rev, name))
    }

    /// Resolve the `EngineIdRow` that carries custom `launch` for a start request `body`, if any.
    pub fn launch_row(&self, body: &Value) -> Result<Option<EngineIdRow>, AppError> {
        self.app.admin.read(|doc| {
            if let Some(num) = body.get("engineId").and_then(Value::as_str).map(Coerce::strip).filter(|s| !s.is_empty()) {
                let row = EngineIds::find(doc, &self.app.runners, num)?
                    .ok_or_else(|| AppError::with_status(format!("engine id {num} does not exist"), 409))?;
                return Ok(row.launch.is_some().then_some(row));
            }
            if let Some(cell_id) = body.get("cellId").and_then(Value::as_str).filter(|s| !s.is_empty())
                && let Some(slot) = doc.get("topology").and_then(|t| t.get("serverSlots")).and_then(|s| s.get(cell_id))
                && slot.get("engineId").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
            {
                let (_, _, row) = EngineIds::slot_target(doc, &self.app.runners, slot)?;
                return Ok(row.filter(|r| r.launch.is_some()));
            }
            Ok(None)
        })
    }

    /// Validate adapter readiness and build the `adapterAssets` payload object for the scout, or `None` when no adapter is attached.
    pub fn payload_assets(row: &EngineIdRow) -> Result<Option<Value>, AppError> {
        let Some(adapter) = row.launch.as_ref().and_then(|l| l.adapter.as_ref()) else {
            return Ok(None);
        };
        let Some(active) = adapter.active() else {
            return Err(AppError::with_status(Self::UNREVIEWED_MSG, 409));
        };
        if active.review.is_none() {
            return Err(AppError::with_status(Self::UNREVIEWED_MSG, 409));
        }
        let files: Vec<Value> =
            active.files.iter().map(|f| json!({"name": f.name, "sha256": f.sha256, "executable": f.executable})).collect();
        Ok(Some(json!({
            "engineId": row.number,
            "rev": active.rev,
            "files": files,
        })))
    }

    /// Resolve `CARAVAN_ENGINE_HOME` for `row` on `host`: installed folder if reported, else `~/engines/<engine>/<version>`.
    pub fn engine_home(&self, row: &EngineIdRow, host: &Value, host_id: &str) -> Result<Option<String>, AppError> {
        let Some(engine) = row.engine.as_deref() else {
            return Ok(None);
        };
        let pins = self.app.admin.read(|doc| EnginePins::of(doc, &self.app.runners))?;
        let version = row.version.resolved(pins.pin(engine));
        if pins.packaged(engine) {
            let found = EngineUse::of(host.get("installedEngines"), engine, pins.pin(engine), row.version.exact());
            if let Some(refused) = found.refusal(engine, &EngineChoices::machine(host, host_id)) {
                return Err(refused);
            }
            return Ok(found.folder().map(str::to_string));
        }
        let Some(ver) = version else {
            return Ok(None);
        };
        if let Some(folder) = InstalledEngines::folder(host.get("installedEngines"), engine, ver) {
            return Ok(Some(folder));
        }
        Ok(Some(format!("~/engines/{engine}/{ver}")))
    }

    /// Relative path `~/caravan-adapters/<engineId>` for `CARAVAN_ADAPTER_DIR`.
    pub fn adapter_dir_word(engine_id: &str) -> String {
        format!("~/{}/{engine_id}", Self::ADAPTER_ROOT_REL)
    }

    /// Expand `launch.command` and build `(command, shellLine, envMap)` for a custom-launch engine ID.
    pub fn build_start(
        &self,
        row: &EngineIdRow,
        launch: &EngineIdLaunch,
        body: &Value,
        config: &BuildFields,
        model_path: &str,
        home: Option<&str>,
    ) -> Result<(String, String, Map<String, Value>), AppError> {
        if launch.uses_home() && home.is_none() {
            return Err(AppError::with_status(
                format!("launch command of {} uses {{home}}, but no version folder is resolved", row.number),
                409,
            ));
        }
        if launch.uses_adapter() && launch.adapter.is_none() {
            return Err(AppError::with_status(
                format!("launch command of {} uses {{adapter}}, but no adapter is attached", row.number),
                409,
            ));
        }
        let command = self.expand_command(row, launch, body, config, model_path)?;
        let adapter_dir = Self::adapter_dir_word(&row.number);
        let mut env = Map::new();
        if let Some(home_path) = home {
            env.insert(EngineHome::ENV.to_string(), json!(home_path));
        }
        if launch.adapter.is_some() || launch.uses_adapter() {
            env.insert(Self::ADAPTER_ENV.to_string(), json!(adapter_dir));
        }
        let shell_line = Self::shell_line(&command, config, home, launch.adapter.is_some().then_some(&row.number));
        Ok((command, shell_line, env))
    }

    fn expand_command(
        &self,
        row: &EngineIdRow,
        launch: &EngineIdLaunch,
        body: &Value,
        config: &BuildFields,
        model_path: &str,
    ) -> Result<String, AppError> {
        let model_word = if launch.uses_model() { Self::model_word(model_path)? } else { String::new() };
        let name_word = Self::name_word(body, config);
        let extra_word = Self::extra_word(config)?;
        let commands_word = if launch.uses_commands() { self.commands_word(row, body, config)? } else { String::new() };
        let mut out = String::with_capacity(launch.command.len() + 64);
        let mut rest = launch.command.as_str();
        while !rest.is_empty() {
            if let Some(after) = rest.strip_prefix("${") {
                if let Some((var, tail)) = after.split_once('}') {
                    out.push_str("${");
                    out.push_str(var);
                    out.push('}');
                    rest = tail;
                } else {
                    out.push_str(rest);
                    break;
                }
                continue;
            }
            if let Some(after) = rest.strip_prefix('{')
                && let Some((key, tail)) = after.split_once('}')
            {
                let piece = match key {
                    "home" => "\"$CARAVAN_ENGINE_HOME\"",
                    "adapter" => "\"$CARAVAN_ADAPTER_DIR\"",
                    "port" => "\"$PORT\"",
                    "host" => CellDoor::LISTEN,
                    "model" => model_word.as_str(),
                    "name" => name_word.as_str(),
                    "extra" => extra_word.as_str(),
                    "commands" => commands_word.as_str(),
                    _ => "",
                };
                out.push_str(piece);
                rest = tail;
                continue;
            }
            let mut chars = rest.chars();
            if let Some(ch) = chars.next() {
                out.push(ch);
            }
            rest = chars.as_str();
        }
        Ok(Coerce::strip(&out).to_string())
    }

    fn model_word(model_path: &str) -> Result<String, AppError> {
        let trimmed = Coerce::strip(model_path).trim_end_matches('/');
        if trimmed.is_empty() {
            return Err(AppError::new("modelPath is required for {model}"));
        }
        if let Some(rest) = trimmed.strip_prefix("$HOME/").or_else(|| trimmed.strip_prefix("${HOME}/")) {
            return Ok(format!("\"$HOME\"/{}", ShellWord::quote(rest)));
        }
        if trimmed.starts_with('/') {
            return Ok(ShellWord::quote(trimmed));
        }
        Ok(format!("{MODELS_ROOT}{}", ShellWord::quote(trimmed)))
    }

    fn name_word(body: &Value, config: &BuildFields) -> String {
        let model_name = config.word(Field::MODEL_NAME);
        let alias = config.word(Field::ALIAS);
        let cell_id = Coerce::stripped(body.get("cellId"));
        let chosen = if !model_name.is_empty() {
            model_name
        } else if !alias.is_empty() {
            alias
        } else {
            cell_id
        };
        if chosen.is_empty() { String::new() } else { ShellWord::quote(&chosen) }
    }

    fn extra_word(config: &BuildFields) -> Result<String, AppError> {
        let words = ShellSplit::split(&config.word(Field::EXTRA_ARGS)).map_err(AppError::new)?;
        Ok(words.iter().map(|w| ShellWord::quote(w)).collect::<Vec<_>>().join(" "))
    }

    fn commands_word(&self, row: &EngineIdRow, body: &Value, config: &BuildFields) -> Result<String, AppError> {
        let Some(values) = BuildValues::stored(body)? else {
            return Ok(String::new());
        };
        let aliases = BuildLine::of(self.app).aliases()?;
        let caravan = CaravanValues::of(config, ZeroWindow::Model(None), false);
        let service = ServicePart { head: Vec::new(), tail: Vec::new(), own: OwnPlace::Last(None) };
        let words = AliasLine::new(&aliases.records, &row.number, &values, &caravan).words(&service, &[])?;
        let quoted: Vec<String> = words.argv().iter().map(|w| ShellWord::quote(w)).collect();
        Ok(quoted.join(" "))
    }

    fn shell_line(command: &str, config: &BuildFields, home: Option<&str>, adapter_id: Option<&str>) -> String {
        let mut parts = vec!["set -euo pipefail".to_string(), format!("export PORT={}", LlamaArgs::LEASED_PORT)];
        let models_dir = LaunchScript::shell_path_value(&Coerce::text(config.get(Field::LLAMA_MODELS_DIR)));
        if !models_dir.is_empty() {
            parts.push(format!("export LLAMA_MODELS_DIR=\"{models_dir}\""));
        }
        if let Some(home_path) = home {
            let escaped = LaunchScript::shell_path_value(home_path);
            parts.push(format!("export {}=\"${{{}:-{escaped}}}\"", EngineHome::ENV, EngineHome::ENV));
        }
        if let Some(id) = adapter_id {
            let escaped = LaunchScript::shell_path_value(&Self::adapter_dir_word(id));
            parts.push(format!("export {}=\"${{{}:-{escaped}}}\"", Self::ADAPTER_ENV, Self::ADAPTER_ENV));
        }
        parts.extend(LaunchScript::export_lines(&EnvField::pairs(config.get(Field::ENV))));
        let workdir = LaunchScript::shell_path_value(&Coerce::text(config.get(Field::WORKDIR)));
        if !workdir.is_empty() {
            parts.push(format!("cd \"{workdir}\""));
        }
        parts.push(format!("exec {command}"));
        parts.join("; ")
    }
}
