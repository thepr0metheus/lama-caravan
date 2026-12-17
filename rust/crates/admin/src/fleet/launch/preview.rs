//! What the line block shows of a start before it runs (`/api/llama-command-preview`): the words of its line, each with its source,
//! apart from launch.rs, which writes the start itself.

use super::LaunchScript;
use crate::config::args::LlamaArgs;
use crate::config::shell::ShellSplit;
use crate::config::shown::ShownLine;
use crate::config::text::ConfigText;
use crate::domain::aliases::{LaunchWords, LineSource};
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::{Runner, RunnerRegistry};
use crate::models::locator::Locations;
use rules::{AppError, LlamaTree};

/// The words of the preview of a build on values (`LaunchScript::values_preview`), each with its source and its alias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewWords {
    /// The words: the start's exports, the server's binary, the line.
    pub tokens: Vec<String>,
    /// The source of each word (`LineSource::word`).
    pub sources: Vec<&'static str>,
    /// The ID of the alias whose command said each word, none for any other word (`LineSource::alias`).
    pub aliases: Vec<Option<String>>,
}

impl LaunchScript<'_> {
    /// Preview the configured runner with the same exports as the start. Preserve the shell's spelling in the display text.
    pub(crate) fn preview(&self, config: &BuildFields, _locations: &Locations) -> Result<ShownLine, AppError> {
        let runner = self.app.runners.for_config(config);
        if runner.row().id.is_empty() {
            return Err(AppError::new(format!("unknown runner: {}", RunnerRegistry::runner_id(config))));
        }
        if runner.starts_from_commands() {
            return Err(AppError::new("alias commands require build values"));
        }
        if runner.row().free_form_command {
            return self.custom_preview(config, runner);
        }
        let mut tokens: Vec<_> = Self::engine_exports(runner, config)?
            .into_iter()
            .map(|line| line.trim_start_matches("export ").to_string())
            .collect();
        let line = runner.own_command(config)?;
        let before = tokens.len();
        tokens.extend(ShellSplit::split(&line).map_err(AppError::new)?);
        Ok(ShownLine::shell(tokens, before, line, self.app.runners.preview_key_list(runner)))
    }

    /// The preview of a build on values (#651): the exports of its start — every one for a full preview, its runner's own otherwise —,
    /// the server's binary of a llama.cpp-family build, and the line of its values (`BuildLine`); each word with its source and its alias,
    /// the exports and the binary the service part's. The line of a command names its program in its service part (#651 step 2).
    pub(crate) fn values_preview(&self, config: &BuildFields, line: &LaunchWords, full: bool) -> Result<PreviewWords, AppError> {
        let runner = self.app.runners.for_config(config);
        let mut tokens: Vec<String> = if full {
            Self::engine_exports(runner, config)?.into_iter().map(|line| line.trim_start_matches("export ").to_string()).collect()
        } else {
            let mut environment = runner.launch_env(config);
            environment.extend(runner.start_env(config)?);
            Self::env_words(&environment)
        };
        if runner.row().llama_config {
            let home = self.app.paths.llama_home.to_string_lossy().into_owned();
            let binary = runner.server_binary(&home).ok_or_else(|| {
                AppError::new(format!(
                    "the {} runner builds its own command, not a {} line",
                    runner.row().id,
                    LlamaTree::SERVER_NAME
                ))
            })?;
            tokens.push(binary);
        }
        let mut sources = vec![LineSource::Service.word(); tokens.len()];
        let mut aliases = vec![None; tokens.len()];
        for unit in line.units() {
            tokens.extend(unit.words.iter().cloned());
            sources.extend(unit.words.iter().map(|_| unit.source.word()));
            aliases.extend(unit.words.iter().map(|_| unit.source.alias().map(str::to_string)));
        }
        Ok(PreviewWords { tokens, sources, aliases })
    }

    /// The operator's custom command as the start script writes it. With no port on the form, the scout leases it at start.
    fn custom_preview(&self, config: &BuildFields, runner: &dyn Runner) -> Result<ShownLine, AppError> {
        let mut merged = ConfigText::merged(config);
        let port =
            if Self::word(&merged, "PORT").is_empty() { LlamaArgs::LEASED_PORT.to_string() } else { Self::port_word(&merged)? };
        let command = runner.prepare(&mut merged, &self.defaults())?;
        let lines = Self::command_cell_before_exec(runner, &merged, &port)?;
        let before = lines.len();
        let tokens = lines.into_iter().chain(ShellSplit::split(&command).map_err(AppError::new)?).collect();
        Ok(ShownLine::custom(tokens, before, command))
    }
}
