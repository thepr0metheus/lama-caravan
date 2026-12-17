//! The line a trial of a version (#223) starts an engine with when a cell of it starts no command line: `llama.cpp`'s own server, which
//! the scout runs with the arguments its start sends (`args`, the scout's `SentArgs`) rather than through a line of the shell (#229). The
//! trial is made of the same start: the runner's server of the version's folder (`Runner::version_exec` of `TrialPlan::HOME_MARK`, which
//! the trial's scout fills with the folder it tries — llama.cpp's `build/bin/llama-server`, PrismML's release in its top folder), the
//! arguments as the start built them, and the model where a cell's line finds the library (`MODELS_ROOT`, which the trial's scout sets).
//! A runner whose server lies in no version folder is refused: the version tried would not be the one that runs.

#[cfg(test)]
mod tests;

use crate::config::builder::CellCommand;
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::{MODELS_ROOT, Runner};
use rules::{AppError, Coerce, ShellWord, TrialPlan, TrialStart};
use serde_json::Value;
use std::path::Path;

/// The trial's start of a server that runs no command line.
pub struct ServerTrialLine;

impl ServerTrialLine {
    /// The start a trial runs, of the start `payload` that a cell of `runner` with the config `config` would send its scout. Refused in
    /// words: a server outside the version's folder, a config that names no model, a start with no arguments or with no place for its
    /// model, and one that would load a projector or a draft beside it — a trial starts its model alone.
    pub fn of(runner: &dyn Runner, config: &BuildFields, payload: &Value) -> Result<TrialStart, AppError> {
        let row = runner.row();
        let refused = |why: &str| AppError::new(format!("{}: {why}", row.id));
        let server = runner
            .version_exec(TrialPlan::HOME_MARK)
            .ok_or_else(|| refused("its server lies in no folder of a version, and a trial starts nothing else"))?;
        let model = row.model_field.map(|field| config.word_named(field)).unwrap_or_default(); // absent-ok: refused below by its words.
        if model.is_empty() {
            return Err(refused("the trial's config names no model"));
        }
        let args: Vec<String> = Coerce::list(payload.get("args")).iter().map(|word| Coerce::text(Some(word))).collect();
        if !args.iter().any(|word| word == CellCommand::MODEL_MARK) {
            return Err(refused("its start's arguments have no place for the model"));
        }
        if args.iter().any(|word| word == CellCommand::PROJECTOR_MARK || word == CellCommand::DRAFT_MARK) {
            return Err(refused(
                "its start would load a projector or a draft beside the model, and a trial starts its model alone",
            ));
        }
        let line: Vec<String> = args
            .iter()
            .map(|word| {
                if word == CellCommand::MODEL_MARK {
                    format!("{MODELS_ROOT}{}", ShellWord::quote(&model))
                } else {
                    ShellWord::quote(word)
                }
            })
            .collect();
        let shown: Vec<&str> =
            args.iter().map(|word| if word == CellCommand::MODEL_MARK { model.as_str() } else { word.as_str() }).collect();
        // absent-ok: words of no last word name the row's id.
        let started = server.split_whitespace().last().unwrap_or_default();
        let name = Path::new(started).file_name().map_or_else(|| row.id.to_string(), |name| name.to_string_lossy().into_owned());
        let health = runner.health_path(config);
        let env = payload.get("env").and_then(Value::as_object).into_iter().flatten();
        Ok(TrialStart {
            shell_line: format!("{server} {}", line.join(" ")),
            command: format!("{name} {}", shown.join(" ")),
            env: env.map(|(key, value)| (key.clone(), Coerce::text(Some(value)))).collect(),
            health_path: if health.is_empty() { row.health.to_string() } else { health },
            files: vec![model],
            in_place: payload.get("inPlace").and_then(Value::as_object).cloned().unwrap_or_default(), // absent-ok: no file read in place.
            ram: payload.get("ram").and_then(Value::as_object).cloned(),
        })
    }
}
