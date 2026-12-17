//! Field-line comparison frozen on 2026-12-14 at 0bc5ae06277ee5a897f83858a6cf6088a83a2027.
//! Only the controller's local file and the migration read a script. No cell starts one.

use super::*;
use crate::config::args::ArgPaths;
use crate::config::builder::{AppHeaders, CellCommand, FoundFiles};
use crate::domain::build_fields::Field;
use crate::models::locator::Locations;
use crate::models::store_probe::MARKER_NAME;
use files::AtomicFile;
use rules::LlamaTree;
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;

impl LaunchScript<'_> {
    /// The only historical evidence a trial can ask for (#313, #315). A refusal or unreadable switch proves neither job.
    pub(crate) fn legacy_embedding(slot: &Value) -> Option<bool> {
        if slot.get("valuesRefused").is_some_and(|why| !why.is_null()) {
            return None;
        }
        match Field::ENABLE_EMBEDDINGS.in_value(slot.get("config")?) {
            None => Some(false),
            Some(Value::Bool(enabled)) => Some(*enabled),
            Some(raw) if raw.is_string() || raw.is_number() => match Coerce::stripped(Some(raw)).to_lowercase().as_str() {
                "1" | "true" | "on" | "yes" => Some(true),
                "" | "0" | "false" | "off" | "no" => Some(false),
                _ => None,
            },
            Some(_) => None,
        }
    }

    /// POST /api/config writes the whole controller file even when only the models folder changed.
    pub(crate) fn write_controller(&self, config: &BuildFields) -> Result<(), AppError> {
        let app = self.app;
        let script = self.before_script(config, None)?;
        let path = &app.paths.start_script;
        let written = AtomicFile::write(path, script.as_bytes())
            .and_then(|()| std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)));
        written.map_err(|error| AppError::with_status(format!("{}: {error}", path.display()), 500))?;
        Ok(())
    }

    /// A start script for a generic command cell.
    fn command_cell_laid(&self, config: &BuildFields) -> Result<(String, Option<OwnRun>), AppError> {
        let mut merged = ConfigText::merged(config);
        let port = Self::port_word(&merged)?;
        let runner = self.app.runners.for_config(&merged);
        let command = runner.prepare(&mut merged, &self.defaults())?;
        let laid = runner.own_on_fields(&merged, &command)?;
        let mut block = vec![ConfigText::BEGIN.to_string()];
        for key in Self::BLOCK_KEYS {
            let raw = Self::word(&merged, key);
            if matches!(key, "LLAMA_MODELS_DIR" | "WORKDIR") && !Coerce::strip(&raw).is_empty() {
                block.push(format!("{key}=\"{}\"", Self::shell_path_value(&raw)));
            } else {
                block.push(format!("{key}={}", ConfigText::quote_shell_value(&raw)));
            }
        }
        block.push(ConfigText::END.to_string());
        let mut lines = vec![
            "#!/usr/bin/env bash".to_string(),
            "set -euo pipefail".to_string(),
            String::new(),
            block.join("\n"),
            String::new(),
        ];
        lines.extend(Self::command_cell_before_exec(runner, &merged, &port)?);
        let boot = runner.bootstrap_lines();
        if !boot.is_empty() {
            lines.push(String::new());
            lines.extend(boot);
        }
        lines.push(String::new());
        lines.push(format!("{} — generated command cell; edit via the admin UI, not by hand", Self::COMMAND_BEGIN));
        lines.push(Self::command_cell_exec(&command));
        lines.push(Self::COMMAND_END.to_string());
        lines.push(String::new());
        Ok((lines.join("\n"), laid))
    }

    /// The same command cell as one `bash -lc` line: how a scout runs it, as a child process. Its port is the one the scout leases at
    /// the start: the line exports the placeholder, and the scout fills it (`LlamaArgs::LEASED_PORT`).
    pub fn before_shell_line(&self, config: &BuildFields) -> Result<String, AppError> {
        Self::shell_line_among(&self.app.runners, config, None)
    }

    /// The line of `config`, its line of fields run by its runner among `runners`: of the controller the line reads its runners alone,
    /// so a test holds it to a registry of its own.
    pub(super) fn shell_line_among(
        runners: &RunnerRegistry,
        config: &BuildFields,
        engine_home: Option<&str>,
    ) -> Result<String, AppError> {
        let merged = ConfigText::merged(config);
        let command = runners.for_config(&merged).command(&merged)?;
        Self::shell_line_running(runners, config, engine_home, &command)
    }

    /// The line of `config` that runs `command` after the start's exports, its folder and its runner's bootstrap.
    /// What the script checks before it starts: a library unmounted is said as that, not as a model gone.
    fn start_guards(found: &FoundFiles) -> Vec<String> {
        let (mut marks, mut files, mut seen) = (Vec::new(), Vec::new(), Vec::<String>::new());
        for (key, what) in [("MODEL_FILE", "Model"), ("MMPROJ_FILE", "MMProj"), ("SPEC_DRAFT_MODEL_FILE", "Spec draft")] {
            let Some(at) = found.get(key) else {
                continue;
            };
            if let Some(store) = at.store.as_ref().filter(|_| at.in_library())
                && !seen.contains(&store.root)
            {
                seen.push(store.root.clone());
                let mark = format!("{}/{MARKER_NAME}", store.root.trim_end_matches('/'));
                let name = if store.name.is_empty() { &store.id } else { &store.name };
                marks.push(format!(
                    "[ -f {} ] || {{ echo \"The library {name} is not mounted at {} — the model stays there\" >&2; exit 1; }}",
                    ShellWord::quote(&mark),
                    store.root
                ));
            }
            files.push(format!(
                "[ -f {} ] || {{ echo \"{what} not found: {}\" >&2; exit 1; }}",
                ShellWord::quote(&at.path),
                at.path
            ));
        }
        marks.extend(files);
        marks
    }

    /// A complete, self-contained start script.
    pub fn before_script(&self, config: &BuildFields, locations: Option<&Locations>) -> Result<String, AppError> {
        self.render_laid(config, locations).map(|(script, _)| script)
    }
    /// The original script and the position of the operator words.
    pub fn render_laid(&self, config: &BuildFields, locations: Option<&Locations>) -> Result<(String, Option<OwnRun>), AppError> {
        let mut merged = ConfigText::merged(config);
        let runner = self.app.runners.for_config(&merged);
        if runner.row().command_path {
            return self.command_cell_laid(&merged);
        }
        if Self::word(&merged, "LLAMA_MODELS_DIR").is_empty() {
            merged.put(Field::LLAMA_MODELS_DIR, json!(self.app.paths.default_models_dir.to_string_lossy()));
        }
        let block = ConfigText::build_block(&merged, &self.app.runners)?;
        let cells = CellCommand::of(self.app);
        let (command, laid) = self.local_laid(&merged, locations)?;
        let binary_ok = command.first().is_some_and(|binary| binary.contains(LlamaTree::SERVER_NAME));
        if command.len() < 2 || !binary_ok {
            return Err(AppError::with_status("generated launch command looks invalid", 500));
        }
        let guards = Self::start_guards(&cells.model_paths(&merged, locations));
        // absent-ok: a llama-config runner has a binary: it built `command` above.
        let binary = Self::shell_path_value(&runner.server_binary("$LLAMA_HOME").unwrap_or_default());
        let args: Vec<String> = command.iter().skip(1).map(|word| ShellWord::quote(word)).collect();
        let mut lines = vec![
            "#!/usr/bin/env bash".to_string(),
            "set -euo pipefail".to_string(),
            String::new(),
            // One engines root (issue #7): the old ~/llama.cpp while it is there, else ~/engines/llama.cpp.
            "LLAMA_HOME=\"$HOME/llama.cpp\"; [ -d \"$LLAMA_HOME\" ] || LLAMA_HOME=\"$HOME/engines/llama.cpp\"".to_string(),
            "export LD_LIBRARY_PATH=\"$LLAMA_HOME/build/bin:$LLAMA_HOME/build/lib:${LD_LIBRARY_PATH:-}\"".to_string(),
            "export PATH=\"$LLAMA_HOME/build/bin:$PATH\"".to_string(),
        ];
        lines.extend(Self::export_lines(&runner.launch_env(&merged)));
        lines.push(String::new());
        lines.push(block.trim_end_matches('\n').to_string());
        lines.push(String::new());
        lines.push(format!(
            "{} — generated from the config above by the admin UI; edit via the UI, not by hand",
            Self::COMMAND_BEGIN
        ));
        lines.extend(guards);
        lines.push(format!("exec \"{binary}\" {} \"$@\"", args.join(" ")));
        lines.push(Self::COMMAND_END.to_string());
        lines.push(String::new());
        Ok((lines.join("\n"), laid))
    }

    /// `[binary, *args]` for a server on this host, with all paths resolved to where they are.
    fn local_laid(&self, config: &BuildFields, locations: Option<&Locations>) -> Result<(Vec<String>, Option<OwnRun>), AppError> {
        let merged = ConfigText::merged(config);
        let runner = self.app.runners.for_config(&merged);
        if !runner.row().llama_config {
            let id = RunnerRegistry::runner_id(&merged);
            let id = if id.is_empty() { "unknown".to_string() } else { id };
            return Err(AppError::new(format!("the {id} runner builds its own command, not a {} line", LlamaTree::SERVER_NAME)));
        }
        let found = CellCommand::of(self.app).model_paths(&merged, locations);
        let (model, mmproj, spec) = (found.path("MODEL_FILE"), found.path("MMPROJ_FILE"), found.path("SPEC_DRAFT_MODEL_FILE"));
        let paths = ArgPaths {
            model: &model,
            mmproj: &mmproj,
            spec: &spec,
            local_paths: true,
            over_network: found.over_network(),
            header_path: "",
            port: "",
        };
        let headers = AppHeaders::of(self.app);
        let own = runner.own_switches();
        let (args, laid) = LlamaArgs::build_laid(&merged, &paths, &headers, &own);
        let home = self.app.paths.llama_home.to_string_lossy().into_owned();
        // absent-ok: a llama-config runner has a binary: `llama_config` was checked above.
        let binary = runner.server_binary(&home).unwrap_or_default();
        Ok((std::iter::once(binary).chain(args).collect(), laid.map(|run| OwnRun { start: run.start + 1, ..run })))
    }

    /// The argument list for a scout's machine: its paths are its own to fill in.
    #[cfg(test)]
    pub(crate) fn remote_args(&self, config: &BuildFields, over_network: bool, header_path: &str) -> Vec<String> {
        let paths = ArgPaths {
            model: CellCommand::MODEL_MARK,
            mmproj: CellCommand::PROJECTOR_MARK,
            spec: CellCommand::DRAFT_MARK,
            local_paths: false,
            over_network,
            header_path,
            port: LlamaArgs::LEASED_PORT,
        };
        let headers = AppHeaders::of(self.app);
        let own = self.app.runners.for_config(config).own_switches();
        LlamaArgs::build_with(config, &paths, &headers, &own)
    }
}
