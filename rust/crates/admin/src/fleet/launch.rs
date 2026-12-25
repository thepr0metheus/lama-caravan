//! The start script of a cell, and the same cell as one line a scout runs.

use crate::app::App;
use crate::config::args::LlamaArgs;
use crate::config::text::ConfigText;
use crate::domain::aliases::OwnRun;
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::runner::{HubCache, Runner, RunnerDefaults, RunnerRegistry};
use rules::{AppError, Coerce, EnvField, ShellWord};
use serde_json::json;

mod migration;
mod preview;

pub use preview::PreviewWords;

/// The start script of this controller's cells.
pub struct LaunchScript<'app> {
    app: &'app App,
}

impl<'app> LaunchScript<'app> {
    const COMMAND_BEGIN: &'static str = "# BEGIN LLAMA COMMAND";
    const COMMAND_END: &'static str = "# END LLAMA COMMAND";
    const BLOCK_KEYS: [&'static str; 36] = [
        "RUNNER",
        "CELL_KIND",
        "PORT",
        "HEALTH_PATH",
        "WORKDIR",
        "COMMAND",
        "VLLM_MODEL",
        "MAX_MODEL_LEN",
        "GPU_MEMORY_UTILIZATION",
        "QUANTIZATION",
        "DTYPE",
        "TENSOR_PARALLEL",
        "TRUST_REMOTE_CODE",
        "MAX_NUM_SEQS",
        "KV_CACHE_DTYPE",
        "CPU_OFFLOAD_GB",
        "REASONING_PARSER",
        "WHISPER_MODEL",
        "MOONSHINE_MODEL",
        "SEAMLESS_TGT_LANG",
        "TRANSLATE_MODEL",
        "TRANSLATE_SRC_LANG",
        "TRANSLATE_TGT_LANG",
        "STRATA_CONTEXT",
        "STRATA_KV",
        "STRATA_DRAFT_VOCAB",
        "STRATA_VRAM_RESERVE_MIB",
        "GR00T_BACKBONE",
        "GR00T_EMBODIMENT",
        "GR00T_DENOISING_STEPS",
        "TTS_ENGINE",
        "PAGE_URL",
        "MODEL_FILE",
        "SPEC_DRAFT_MODEL_FILE",
        "LLAMA_MODELS_DIR",
        "ALIAS",
    ];

    /// The script of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn defaults(&self) -> RunnerDefaults {
        RunnerDefaults {
            models_dir: self.app.paths.default_models_dir.to_string_lossy().into_owned(),
            home: self.app.env.home().to_string_lossy().into_owned(),
        }
    }

    fn word(config: &BuildFields, key: &str) -> String {
        Coerce::text(config.get_named(key))
    }

    fn port_word(merged: &BuildFields) -> Result<String, AppError> {
        let port = Self::word(merged, "PORT");
        if port.is_empty() || !port.chars().all(|digit| digit.is_ascii_digit()) {
            return Err(AppError::new("PORT must be a number"));
        }
        Ok(port)
    }

    /// A configured path as it must appear inside double quotes in a start line.
    pub fn shell_path_value(raw: &str) -> String {
        let value = Coerce::strip(raw);
        let value = if value == "~" {
            "$HOME".to_string()
        } else if let Some(rest) = value.strip_prefix("~/") {
            format!("$HOME/{rest}")
        } else {
            value.to_string()
        };
        value.replace('\\', "\\\\").replace('"', "\\\"")
    }

    /// `export KEY="VALUE"` for each pair: the one way a start line exports anything.
    pub fn export_lines(pairs: &[(String, String)]) -> Vec<String> {
        pairs
            .iter()
            .map(|(key, value)| format!("export {key}=\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\"")))
            .collect()
    }

    /// `KEY="VALUE"` for each pair.
    pub fn env_words(pairs: &[(String, String)]) -> Vec<String> {
        Self::export_lines(pairs).into_iter().map(|line| line.trim_start_matches("export ").to_string()).collect()
    }

    fn env_exports(merged: &BuildFields) -> Vec<String> {
        Self::export_lines(&EnvField::pairs(merged.get(Field::ENV)))
    }

    /// What a cell of `runner` exports before its command, in this order (#398): its runner's environment (the cards it sees), the
    /// variables of its package's start line (`[start.env]`), the cell's own ENV, and the switches off the network (`HubCache`, #228) for
    /// every engine whose package says how it takes its model. The operator's ENV comes after the package's variables and beats them; the
    /// switches come last, so that no ENV of a cell puts an engine on the network: the engine never downloads. Refused where a variable of
    /// the package's line takes a value of the cell it cannot hold.
    fn engine_exports(runner: &dyn Runner, merged: &BuildFields) -> Result<Vec<String>, AppError> {
        let mut lines = Self::export_lines(&runner.launch_env(merged));
        lines.extend(Self::export_lines(&runner.start_env(merged)?));
        lines.extend(Self::env_exports(merged));
        lines.extend(Self::export_lines(&HubCache::env(runner.row())));
        Ok(lines)
    }

    /// The operator's part of a command script before `exec`, shared by the script and its preview.
    fn command_cell_before_exec(runner: &dyn Runner, merged: &BuildFields, port: &str) -> Result<Vec<String>, AppError> {
        let mut lines = vec![format!("export PORT={port}")];
        lines.extend(Self::engine_exports(runner, merged)?);
        let workdir = Self::shell_path_value(&Self::word(merged, "WORKDIR"));
        if !workdir.is_empty() {
            lines.push(format!("cd \"{workdir}\""));
        }
        Ok(lines)
    }

    fn command_cell_exec(command: &str) -> String {
        format!("exec {command}")
    }

    /// Script lines as the statements of one `;`-joined line.
    fn one_line_statements(lines: &[String]) -> Vec<String> {
        let mut statements: Vec<String> = Vec::new();
        for raw in lines {
            let line = Coerce::strip(raw);
            // A comment-only line cannot live in a `; `-joined one-liner: the # would swallow every statement after it.
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let opens = statements.last().is_some_and(|last| {
                let word = last.rsplit([' ', '\t', ';']).next().unwrap_or(last);
                matches!(word, "then" | "do" | "else")
            });
            match statements.last_mut().filter(|_| opens) {
                Some(last) => {
                    last.push(' ');
                    last.push_str(line);
                }
                None => statements.push(line.to_string()),
            }
        }
        statements
    }

    /// The same line running `command`, the line its start built (`BuildLine::command`: the line of the build's values where it keeps
    /// them, #651 step 2), on the version folder `engine_home` of the engine's package when the machine has it installed (issue #229): the
    /// line names it to the launcher (`rules::EngineHome::ENV`), which puts it before the engine's home of before.
    pub fn command_cell_shell_line_on(
        &self,
        config: &BuildFields,
        engine_home: Option<&str>,
        command: &str,
    ) -> Result<String, AppError> {
        Self::shell_line_running(&self.app.runners, config, engine_home, command)
    }

    fn shell_line_running(
        runners: &RunnerRegistry,
        config: &BuildFields,
        engine_home: Option<&str>,
        command: &str,
    ) -> Result<String, AppError> {
        let merged = ConfigText::merged(config);
        let runner = runners.for_config(&merged);
        if command.is_empty() {
            return Err(AppError::new("command is required for a command cell"));
        }
        let mut parts = vec!["set -euo pipefail".to_string(), format!("export PORT={}", LlamaArgs::LEASED_PORT)];
        let models_dir = Self::shell_path_value(&Self::word(&merged, "LLAMA_MODELS_DIR"));
        if !models_dir.is_empty() {
            parts.push(format!("export LLAMA_MODELS_DIR=\"{models_dir}\""));
        }
        if let Some(home) = engine_home {
            parts.extend(Self::export_lines(&[(rules::EngineHome::ENV.to_string(), home.to_string())]));
        }
        parts.extend(Self::engine_exports(runner, &merged)?);
        let workdir = Self::shell_path_value(&Self::word(&merged, "WORKDIR"));
        if !workdir.is_empty() {
            parts.push(format!("cd \"{workdir}\""));
        }
        parts.extend(Self::one_line_statements(&runner.bootstrap_lines()));
        parts.push(format!("exec {command}"));
        Ok(parts.join("; "))
    }

    /// A name a backup's file can carry.
    pub fn sanitize_snapshot_name(name: &str) -> String {
        let mut out = String::new();
        let mut in_run = false;
        for letter in Coerce::strip(name).chars() {
            if letter.is_alphanumeric() || matches!(letter, '_' | '.' | '-') {
                out.push(letter);
                in_run = false;
            } else if !in_run {
                out.push('-');
                in_run = true;
            }
        }
        out.trim_matches(['-', '.']).chars().take(60).collect()
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use serde_json::Value;
    use std::process::Command;

    fn defaults() -> RunnerDefaults {
        RunnerDefaults { models_dir: "/srv/controller/models".to_string(), home: "/home/u".to_string() }
    }

    fn config(fields: Value) -> BuildFields {
        serde_json::from_value(fields).unwrap()
    }

    #[test]
    fn a_padded_pin_keeps_its_export_and_reserves_the_same_card_as_a_plain_pin() {
        let registry = RunnerRegistry::new(&defaults()).unwrap();
        let gpus = [json!({"index": 0, "memoryTotalMiB": 8192}), json!({"index": 1, "memoryTotalMiB": 16384})];
        for id in ["strata", "vllm"] {
            let runner = registry.get(id);
            for index in [0, 1] {
                let settings = |word: &str| config(json!({"RUNNER": id, "ENV": format!("CUDA_VISIBLE_DEVICES={word}")}));
                let padded = settings(&format!("0{index}"));
                let plain = settings(&index.to_string());
                let exports = LaunchScript::engine_exports(runner, &padded).unwrap();
                assert!(exports.contains(&format!("export CUDA_VISIBLE_DEVICES=\"0{index}\"")), "{id}: {exports:?}");
                let reserve = runner.vram_reservation(&padded, &gpus).unwrap();
                assert_eq!(reserve["device"], index, "{id}");
                assert_eq!(Some(reserve), runner.vram_reservation(&plain, &gpus), "{id}");
                assert_eq!(runner.cards(&padded), runner.cards(&plain), "{id}");
            }
        }
    }

    /// Every engine whose package says how it takes its model ends its exports with the switches off the network, after its cell's ENV,
    /// which cannot turn them back on (#228); an engine that says nothing is given none by the caravan. No line is pointed at a hub's
    /// cache: the library reads none since #436.
    #[test]
    fn every_engine_that_says_its_way_is_kept_offline_whatever_its_env_says() {
        let offline: Vec<String> = HubCache::OFFLINE.iter().map(|name| format!("export {name}=\"1\"")).collect();
        let places = ["HF_HOME", "HF_HUB_CACHE", "HUGGINGFACE_HUB_CACHE", "TRANSFORMERS_CACHE"];
        let registry = RunnerRegistry::new(&defaults()).unwrap();
        let mut kept = 0;
        for runner in registry.all() {
            let row = runner.row();
            let asked = config(json!({"RUNNER": row.id, "ENV": "HF_HUB_OFFLINE=0,TRANSFORMERS_OFFLINE=0"}));
            let exports = LaunchScript::engine_exports(runner, &ConfigText::merged(&asked)).unwrap();
            let placed = exports.iter().find(|line| places.iter().any(|name| line.starts_with(&format!("export {name}="))));
            assert!(placed.is_none(), "{}: no hub cache is named: {placed:?}", row.id);
            if row.give.is_some() {
                assert!(exports.ends_with(&offline), "{}: offline last, whatever its ENV says: {exports:?}", row.id);
                kept += 1;
            } else {
                assert!(HubCache::env(row).is_empty(), "negative: {} says nothing of its model", row.id);
            }
        }
        assert!(kept >= 18, "the catalog's engines of a package, each kept offline: {kept}");
    }

    /// Issue #398: one order of the start's variables for every engine — the runner's own (the cards it sees), the variables of its
    /// package's start line, the cell's ENV, the hub's switches —, so the operator's ENV beats the package's defaults and no ENV turns the
    /// hub back on. The line names the version's folder before them, which the package's variables and its line read.
    #[test]
    fn a_package_s_variables_stand_after_the_runner_s_and_before_the_cell_s_env_and_the_hub_s() {
        let registry = RunnerRegistry::new(&defaults()).unwrap();
        registry.linked(vec![("sierra-serve".to_string(), crate::domain::runner::LINKED_SERVE.to_string())]);
        let asked =
            config(json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf", "ENV": "SERVE_LIB=/mine,HF_HUB_OFFLINE=0"}));
        let line = LaunchScript::shell_line_among(&registry, &asked, Some("/srv/engines/sierra-serve/v1")).unwrap();
        let at = |said: &str| line.find(said).unwrap_or_else(|| panic!("{said}: {line}"));
        let order = [
            "export CARAVAN_ENGINE_HOME=\"/srv/engines/sierra-serve/v1\"",
            "export CUDA_DEVICE_ORDER=\"PCI_BUS_ID\"",
            "export SERVE_LIB=\"$CARAVAN_ENGINE_HOME/lib\"",
            "export SERVE_LIB=\"/mine\"",
            "export HF_HUB_OFFLINE=\"1\"",
            "exec \"$CARAVAN_ENGINE_HOME\"/bin/serve --host 127.0.0.1 --port \"$PORT\"",
        ];
        for pair in order.windows(2) {
            assert!(at(pair[0]) < at(pair[1]), "{} before {}: {line}", pair[0], pair[1]);
        }
        let exports: Vec<&str> = line.split("; ").filter(|part| part.starts_with("export ")).collect();
        let script = format!("{}; printf '%s|' \"$SERVE_LIB\" \"$HF_HUB_OFFLINE\"", exports.join("; "));
        let said = Command::new("/bin/sh").env_clear().arg("-c").arg(script).output().unwrap().stdout;
        assert_eq!(
            String::from_utf8(said).unwrap(),
            "/mine|1|",
            "the operator's ENV over the package's; the hub off over the ENV"
        );
        let plain = config(json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf"}));
        let line = LaunchScript::shell_line_among(&registry, &plain, Some("/v")).unwrap();
        assert!(line.contains("export SERVE_LIB=\"$CARAVAN_ENGINE_HOME/lib\"; export HF_HUB_OFFLINE"), "{line}");
    }

    #[test]
    fn a_path_goes_into_double_quotes_with_home_said_as_home() {
        assert_eq!(LaunchScript::shell_path_value(" ~/a b "), "$HOME/a b");
        assert_eq!(LaunchScript::shell_path_value("~"), "$HOME");
        assert_eq!(LaunchScript::shell_path_value(r#"/a"b\c"#), r#"/a\"b\\c"#);
        assert_eq!(LaunchScript::shell_path_value(""), "");
    }

    #[test]
    fn statements_join_after_a_word_that_opens_a_block() {
        let lines: Vec<String> = ["if x; then", "  y", "", "fi", "z"].iter().map(ToString::to_string).collect();
        assert_eq!(LaunchScript::one_line_statements(&lines), ["if x; then y", "fi", "z"]);
    }

    #[test]
    fn a_comment_line_does_not_swallow_the_one_liner() {
        // In a `; `-joined line a # comments out everything after it: the engines-root comment of the
        // vllm bootstrap (issue #7) would have dropped the resolve line and the exec with it, in silence.
        let lines: Vec<String> = ["# a comment", "A=1", "  # another", "exec run"].iter().map(ToString::to_string).collect();
        assert_eq!(LaunchScript::one_line_statements(&lines), ["A=1", "exec run"]);
    }

    #[test]
    fn a_snapshot_name_is_plain() {
        assert_eq!(LaunchScript::sanitize_snapshot_name(" a b/c "), "a-b-c");
        assert_eq!(LaunchScript::sanitize_snapshot_name("..x.."), "x");
        assert_eq!(LaunchScript::sanitize_snapshot_name(&"y".repeat(99)).len(), 60);
    }

    #[test]
    fn env_is_exported_with_its_quotes_escaped() {
        let pairs = vec![("A".to_string(), "b\"c".to_string())];
        assert_eq!(LaunchScript::export_lines(&pairs), ["export A=\"b\\\"c\""]);
        assert_eq!(LaunchScript::env_words(&pairs), ["A=\"b\\\"c\""]);
    }
}
