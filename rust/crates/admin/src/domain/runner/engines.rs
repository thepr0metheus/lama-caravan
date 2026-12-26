//! The voice-clone cell, a cell of a typed command, and a cell whose model runs inside an engine next to it.

use super::launcher::LauncherRunners;
use super::{
    BuildFields, PackageRefusal, PackageRunner, PackageShelf, Runner, RunnerDefaults, RunnerRegistry, RunnerRow, TalkSpec,
};
use crate::config::shown::ShownLine;
use crate::domain::build_fields::Field;
use rules::{AppError, Coerce, PyRepr, ShellWord};
use serde_json::json;

/// An arbitrary command line: nothing about `MODEL_FILE` can rule it out.
pub struct CustomRunner;

impl CustomRunner {
    const ROW: RunnerRow = RunnerRow {
        id: RunnerRegistry::OWN_COMMAND,
        icon: "\u{1f6e0}\u{fe0f}",
        label_key: "runnerCustom",
        benefits_key: "runnerCustomBenefits",
        minus_key: "runnerCustomMinus",
        free_form_command: true,
        auto_device: true,
        ..RunnerRow::BASE
    };

    /// `^\s*exec\s+`, taken off.
    fn without_exec(line: &str) -> &str {
        let line = line.trim_start();
        match line.strip_prefix("exec") {
            Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
            _ => line,
        }
    }

    /// `^(?:exec\s+)?(?:env\s+\S+=\S*\s+)*`, taken off.
    fn without_prefix(command: &str) -> &str {
        let mut rest = Self::without_exec(command);
        while let Some(after) = rest.strip_prefix("env").filter(|after| after.starts_with(char::is_whitespace)) {
            let after = after.trim_start();
            let Some((word, tail)) = after.split_once(char::is_whitespace) else {
                break;
            };
            if !word.contains('=') || word.starts_with('=') {
                break;
            }
            rest = tail.trim_start();
        }
        rest
    }
}

impl Runner for CustomRunner {
    fn row(&self) -> &RunnerRow {
        &Self::ROW
    }

    /// A custom cell has only the command, so the boilerplate goes, the interpreter, the home prefix, the `$PORT`, and what identifies it stays: `bash ~/run_tts.sh $PORT cosyvoice` reads as `run_tts.sh cosyvoice`.
    /// Its keys are hidden as in every other shown line (#772).
    fn artifact_label(&self, config: &BuildFields, _quant_words: &[&str]) -> String {
        let command = ShownLine::text(&config.word(Field::COMMAND));
        if command.is_empty() {
            return String::new();
        }
        let mut rest = Self::without_prefix(&command);
        for shell in ["bash", "sh", "python3", "python"] {
            if let Some(after) = rest.strip_prefix(shell).filter(|after| after.starts_with(char::is_whitespace)) {
                rest = after.trim_start();
                break;
            }
        }
        let line = rest.replace("$HOME/", "").replace("~/", "");
        let mut parts: Vec<&str> =
            line.split_whitespace().filter(|part| !matches!(*part, "\"$PORT\"" | "$PORT" | "'$PORT'")).collect();
        if let Some(first) = parts.first_mut() {
            *first = first.rsplit('/').next().unwrap_or(first);
        }
        Coerce::first_letters(&parts.join(" "), 40).to_string()
    }

    fn preflight_start(&self, config: &BuildFields, _model: &str) -> Result<(), AppError> {
        if config.word(Field::COMMAND).is_empty() {
            return Err(AppError::new("command cell has no command — configure it first"));
        }
        Ok(())
    }

    /// Forgiving: a leading `exec ` goes: the launch adds its own. The config block and the exec line stay in sync.
    fn prepare(&self, merged: &mut BuildFields, _defaults: &RunnerDefaults) -> Result<String, AppError> {
        let said =
            if Coerce::truthy(merged.get(Field::COMMAND)) { Coerce::text(merged.get(Field::COMMAND)) } else { String::new() };
        let command = Coerce::strip(Self::without_exec(&said)).to_string();
        if command.is_empty() {
            return Err(AppError::new("COMMAND is required for a command cell"));
        }
        merged.put(Field::COMMAND, json!(command));
        Ok(command)
    }
}

/// A cell whose model runs inside an engine next to it (Ollama, LM Studio). The engine listens on 127.0.0.1 only; the cell's own port is the way in, which loads the model when the cell starts and unloads it when it stops. The config names the model as the engine does and the engine's loopback port, both written when the cell is reserved in that engine.
pub struct EngineCell {
    row: RunnerRow,
    default_port: i64,
}

impl EngineCell {
    const FAMILY: RunnerRow = RunnerRow {
        artifacts: &["engine-model"],
        health: "/health",
        default_health_path: "/health",
        model_field: Some("ENGINE_MODEL"),
        shared_picker: "ignored",
        editor_tab: false,
        engine_cell: true,
        talk: TalkSpec { modes: &["text-chat"], ..TalkSpec::NONE },
        ..RunnerRow::BASE
    };

    fn engine_port(&self, config: &BuildFields) -> Result<i64, AppError> {
        let said = config.word(Field::ENGINE_PORT);
        let port = if said.is_empty() {
            self.default_port
        } else {
            said.parse().map_err(|_| {
                AppError::new(format!("ENGINE_PORT is not a port: {}", PyRepr::of(&Coerce::text(config.get(Field::ENGINE_PORT)))))
            })?
        };
        if !(1..65536).contains(&port) {
            return Err(AppError::new(format!("ENGINE_PORT is not a port: {port}")));
        }
        Ok(port)
    }
}

impl Runner for EngineCell {
    fn row(&self) -> &RunnerRow {
        &self.row
    }

    /// The `run_engine.sh` line: a scout brings a cell's files into `$HOME` by the launcher its command names, and a bare `python3 …server.py` names none.
    fn command(&self, config: &BuildFields) -> Result<String, AppError> {
        let model = self.model_ref(config);
        if model.is_empty() {
            return Err(AppError::new(format!("ENGINE_MODEL is required for a {} cell", self.row.id)));
        }
        Ok(format!(
            "bash $HOME/run_engine.sh \"$PORT\" {} {} {}",
            self.row.id,
            self.engine_port(config)?,
            ShellWord::quote(&model)
        ))
    }

    fn prepare(&self, merged: &mut BuildFields, _defaults: &RunnerDefaults) -> Result<String, AppError> {
        self.command(merged)
    }

    fn preflight_start(&self, config: &BuildFields, _model: &str) -> Result<(), AppError> {
        if self.model_ref(config).is_empty() {
            return Err(AppError::new(format!("{} cell has no model — reserve it with one", self.row.id)));
        }
        Ok(())
    }

    fn artifact_label(&self, config: &BuildFields, _quant_words: &[&str]) -> String {
        self.model_ref(config)
    }
}

/// These, in the registry's order.
pub struct OtherRunners;

impl OtherRunners {
    /// Each one: the voice clone and MiniCPM-o with the rows of their packages, taken from `shelf` (#229).
    pub fn all(shelf: &mut PackageShelf) -> Result<Vec<Box<dyn Runner>>, PackageRefusal> {
        Ok(vec![
            Box::new(PackageRunner::in_tab(shelf, "voice-clone")?),
            LauncherRunners::after_voice_clone(shelf)?,
            Box::new(CustomRunner),
            Box::new(EngineCell {
                row: RunnerRow { id: "ollama", icon: "\u{1f7e0}", label_key: "runnerOllama", ..EngineCell::FAMILY },
                default_port: 11434,
            }),
            Box::new(EngineCell {
                row: RunnerRow { id: "lmstudio", icon: "\u{1f7e3}", label_key: "runnerLmStudio", ..EngineCell::FAMILY },
                default_port: 1234,
            }),
        ])
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_own_command_is_labelled_by_its_first_letters_and_none_of_them_is_a_key_s() {
        for (command, label) in [
            ("bash ~/run_tts.sh $PORT cosyvoice", "run_tts.sh cosyvoice"),
            ("exec env A=1 /opt/bin/serve --port $PORT --speed 2", "serve --port --speed 2"),
            ("serve --api-key fake --speed 2", "serve --api-key •••• --speed 2"),
            ("HF_TOKEN=fake serve", "HF_TOKEN=•••• serve"),
            ("serve 'fake", "••••"),
            ("", ""),
        ] {
            let config = BuildFields::of_value(&json!({"RUNNER": "custom", "COMMAND": command}));
            assert_eq!(CustomRunner.artifact_label(&config, &[]), label, "{command}");
        }
    }
}
