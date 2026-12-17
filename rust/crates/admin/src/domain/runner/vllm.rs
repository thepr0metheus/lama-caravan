//! vLLM. Its artifact comes from its own `VLLM_MODEL` field, an HF repo id, a path on the machine or a place among the controller's models, so whatever sits in `MODEL_FILE` cannot disqualify it.
//! What a start takes of its cards and of the machine's memory, and the cards it lands on, are its package's rule (#411): the share
//! of each card (`rule = "share"`), the weights it keeps of each card in memory (`ram = "offload"`) and the cards its tensor parallel
//! counts (`devices.cards_by`), read by the runner's defaults as for any package that says them.
//!
//! Its builds start from the commands of their aliases (#651 step 2, plan #627 section 2): the line of a build on values is the service
//! part (`service_words`), the commands of the aliases the build gives a value by their groups and places, and its own words last
//! (`BuildLine::command_line`). vLLM reads its flags in any order: `FlexibleArgumentParser.parse_args` (`vllm/utils/argparse_utils.py`,
//! read at vLLM v0.30.0, `ced6857afa`, on 2026-12-13) writes each flag's `_` as `-`, warns of a flag said twice (:441), and hands the
//! words to Python's `argparse` (:448), which takes each option by its name wherever it stands and keeps the last word of a flag said
//! twice; the model is the first word after `serve` (:313), which the service part says. The line of fields (`command`) stays for a
//! build its fields cannot say as values, and for the comparison with the line of before, until #651 step 5 (B11) takes the fields away.

use super::{BuildFields, MODELS_ROOT, Runner, RunnerDefaults, RunnerRow};
use crate::domain::aliases::ServiceText;
use crate::domain::build_fields::Field;
use rules::{AppError, CellDoor, Coerce, Flag, PyRepr, ShellWord};
use serde_json::json;

/// The runner. Its row is its package's, `engines/vllm/engine.toml` (#229); its line (`vllm serve`) is built here until the format
/// reads a start line (#229): of a build on values from its service part and the commands of its aliases, of a build on fields from its
/// fields.
pub struct VllmRunner {
    row: RunnerRow,
}

mod migration;

impl VllmRunner {
    /// The runner of the row its package says.
    pub(super) fn new(row: RunnerRow) -> Self {
        Self { row }
    }

    /// The venv's shell word: the bootstrap resolves it once per start and every line after, the serve line included, reads that
    /// same word.
    const VENV: &'static str = "$VLLM_VENV";
    /// Which venv a start runs, resolved on the machine (#229, issue #7): the one of the version in use (`CARAVAN_ENGINE_HOME`, which the
    /// start exports where the machine holds that version whole, `EngineUse`), else the venv of before while it is there — `~/vllm-venv`,
    /// else `~/engines/vllm` as a venv — else a refusal in words. A start makes no venv any more: versions come from the package
    /// (engines/vllm), installed on /engines; the venv of before is kept as it stands until it is deleted.
    const VENV_RESOLVE: &'static str = "if [ -n \"${CARAVAN_ENGINE_HOME:-}\" ]; then VLLM_VENV=\"$CARAVAN_ENGINE_HOME/venv\"; elif [ -x \"$HOME/vllm-venv/bin/vllm\" ]; then VLLM_VENV=\"$HOME/vllm-venv\"; elif [ -x \"$HOME/engines/vllm/bin/vllm\" ]; then VLLM_VENV=\"$HOME/engines/vllm\"; else echo \"[caravan] no vLLM on this machine: no version of its package is in use here and no venv of before (~/vllm-venv): install vLLM's package on /engines\" >&2; exit 1; fi";

    /// The fields its line of fields says by a word of their own, lower-cased as that line writes them, with `auto` — vLLM's own choice —
    /// left out.
    const LOWERED: [&'static str; 3] = ["QUANTIZATION", "DTYPE", "KV_CACHE_DTYPE"];
    /// The fields of the line of fields, each with its flag, in the order that line says them: the window, the share of each card, the
    /// weights' format and type, the cards of its tensor parallel, the three a model's recipe asks for, and the weights that stay in RAM
    /// and come to the card for every pass (the owner's way to run a model larger than the card without the processor computing any of
    /// it). The switch of the model's own code comes after them, and the build's own words last.
    const FLAGS: [(&'static str, &'static str); 9] = [
        ("MAX_MODEL_LEN", "--max-model-len"),
        ("GPU_MEMORY_UTILIZATION", "--gpu-memory-utilization"),
        ("QUANTIZATION", "--quantization"),
        ("DTYPE", "--dtype"),
        ("TENSOR_PARALLEL", "--tensor-parallel-size"),
        ("MAX_NUM_SEQS", "--max-num-seqs"),
        ("KV_CACHE_DTYPE", "--kv-cache-dtype"),
        ("REASONING_PARSER", "--reasoning-parser"),
        ("CPU_OFFLOAD_GB", "--cpu-offload-gb"),
    ];
    const TRUST: &'static str = "TRUST_REMOTE_CODE";

    /// A field of its line of fields refused unless it has the shape, an empty one taken: refused by the field's name, not replaced — a
    /// cell started with another flag than the form shows is the wrong cell. A build on values is held to its aliases' templates instead
    /// (`BuildValues::check`, #651 step 2).
    fn check_shape(config: &BuildFields, field: &str, shape: fn(&str) -> bool, what: &str) -> Result<(), AppError> {
        let raw = config.word_named(field);
        if !raw.is_empty() && !shape(&raw) {
            return Err(AppError::new(format!("{field} must be {what}, not {}", PyRepr::of(&raw))));
        }
        Ok(())
    }

    /// The shapes the line of fields holds four fields to: the three a model's recipe asks for — only their SHAPE is checked: the sets
    /// are vLLM's and move with its versions — and the weights kept in RAM.
    fn check_shapes(config: &BuildFields) -> Result<(), AppError> {
        Self::check_shape(config, "MAX_NUM_SEQS", Self::is_seqs, "a number of sequences, 1 or more")?;
        Self::check_shape(config, "KV_CACHE_DTYPE", Self::is_dtype, "a data type such as fp8 (letters, digits, underscore)")?;
        Self::check_shape(config, "REASONING_PARSER", Self::is_name, "a parser's name such as qwen3 (letters, digits, . _ -)")?;
        Self::check_shape(config, "CPU_OFFLOAD_GB", Self::is_gib, "a number of GiB such as 12 or 7.5")
    }

    /// The fields as the line of fields reads them (#651 step 2, plan #627 «Особые случаи по движкам»): the words of `LOWERED`
    /// lower-cased, `auto` among them left out; a tensor parallel of `0` or `1` left out (one card is vLLM's own); weights kept in RAM
    /// only above 0 GiB; the switch of the model's own code said `1` where it is on and left out where it is not. Every other field as
    /// it stands. The line of fields reads these, and the move of a saved build writes them: the values they say give the line of
    /// before, and the rule is this one.
    fn read_as_line(config: &BuildFields) -> BuildFields {
        let mut read = config.clone();
        for field in Self::LOWERED {
            let said = config.word_named(field).to_lowercase();
            if said.is_empty() || said == "auto" {
                read.take_named(field);
            } else {
                read.put_named(field.to_string(), json!(said));
            }
        }
        if matches!(config.word(Field::TENSOR_PARALLEL).as_str(), "0" | "1") {
            read.take(Field::TENSOR_PARALLEL);
        }
        let offload = config.word(Field::CPU_OFFLOAD_GB);
        if !offload.is_empty() && !offload.parse::<f64>().is_ok_and(|gib| gib > 0.0) {
            read.take(Field::CPU_OFFLOAD_GB);
        }
        if Flag::yes(config.get_named(Self::TRUST)) {
            read.put_named(Self::TRUST.to_string(), json!("1"));
        } else {
            read.take_named(Self::TRUST);
        }
        read
    }

    /// `[1-9][0-9]{0,5}`.
    fn is_seqs(text: &str) -> bool {
        (1..=6).contains(&text.len()) && !text.starts_with('0') && text.chars().all(|letter| letter.is_ascii_digit())
    }

    /// `[A-Za-z0-9_]{1,40}`.
    fn is_dtype(text: &str) -> bool {
        (1..=40).contains(&text.len()) && text.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
    }

    /// `[A-Za-z0-9_.-]{1,64}`.
    fn is_name(text: &str) -> bool {
        (1..=64).contains(&text.len())
            && text.chars().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '.' | '-'))
    }

    /// `[0-9]{1,4}(\.[0-9]{1,2})?`.
    fn is_gib(text: &str) -> bool {
        let digits =
            |part: &str, most: usize| (1..=most).contains(&part.len()) && part.chars().all(|letter| letter.is_ascii_digit());
        match text.split_once('.') {
            Some((whole, part)) => digits(whole, 4) && digits(part, 2),
            None => digits(text, 4),
        }
    }

    /// The name it answers with: its operator's, else its alias, else its checkpoint's (the owner's check, 2026-11-01: a cell named by its operator answered under the alias the form
    /// took from another field, and a request by its name found no model).
    fn served_name(config: &BuildFields, model: &str) -> String {
        for field in ["MODEL_NAME", "ALIAS"] {
            let said = config.word_named(field);
            if !said.is_empty() {
                return said;
            }
        }
        model.rsplit('/').next().unwrap_or(model).to_lowercase()
    }

    /// The service part of both its lines (#651 step 2, plan #627 «Служебная часть»): `vllm serve` from the venv its start resolved
    /// (`VENV_RESOLVE`), its model as the shell reads it — a place among the controller's models from where the scout brought them, the
    /// rest as it is written —, the cell's loopback and the port its scout leases at the start, and the name it answers by at the entry
    /// (`served_name`). No alias command may write these (`reserved_flags`).
    fn service_words(config: &BuildFields) -> String {
        let model = config.word(Field::VLLM_MODEL);
        let word = model
            .strip_prefix(MODELS_ROOT)
            .map_or_else(|| ShellWord::quote(&model), |place| format!("{MODELS_ROOT}{}", ShellWord::quote(place)));
        let mut parts: Vec<String> = vec![
            format!("{}/bin/vllm", Self::VENV),
            "serve".to_string(),
            word,
            "--host".to_string(),
            CellDoor::LISTEN.to_string(),
            "--port".to_string(),
            "\"$PORT\"".to_string(),
        ];
        let served = Self::served_name(config, &model);
        if !served.is_empty() {
            parts.extend(["--served-model-name".to_string(), ShellWord::quote(&served)]);
        }
        parts.join(" ")
    }
}

impl Runner for VllmRunner {
    /// Its builder splits `EXTRA_ARGS` into the line (`command`).
    fn takes_extra_args(&self) -> bool {
        true
    }

    /// vLLM 0.30.0: api_key is list[str] (launchers/cli_args.py:297), with nargs="+" (engine/arg_utils.py:235,367).
    fn takes_multiple_api_keys(&self) -> bool {
        true
    }

    fn row(&self) -> &RunnerRow {
        &self.row
    }

    /// One line per step, so that the cell log tells where a start stopped. The venv is resolved first (`VENV_RESOLVE`); the venv of
    /// before alone gets the fixes it needed before the package, which a version of the package, pinned whole, does not: a start changes
    /// nothing in a version's venv.
    fn bootstrap_lines(&self) -> Vec<String> {
        let venv = Self::VENV;
        vec![
            "# the venv of the version in use (#229), else the venv of before while it is there (issue #7): a start installs no vLLM".to_string(),
            Self::VENV_RESOLVE.to_string(),
            "if [ -z \"${CARAVAN_ENGINE_HOME:-}\" ]; then".to_string(),
            // torch-inductor compiles kernels through ninja; venvs of before provisioned before this line existed lack it.
            format!("  [ -x {venv}/bin/ninja ] || {venv}/bin/pip install --quiet ninja"),
            // flashinfer-cubin stayed behind flashinfer when vLLM moved on (0.30.0, 2026-10-05), and FlashInfer refuses to start with the two apart: the pair that differs is removed.
            format!("  fi_py=$(ls -d {venv}/lib/python3*/site-packages/flashinfer_python-*.dist-info 2>/dev/null | head -n 1 | sed 's/.*flashinfer_python-//; s/[.]dist-info$//' || true)"),
            format!("  fi_cu=$(ls -d {venv}/lib/python3*/site-packages/flashinfer_cubin-*.dist-info 2>/dev/null | head -n 1 | sed 's/.*flashinfer_cubin-//; s/[.]dist-info$//' || true)"),
            "  if [ -n \"$fi_py\" ] && [ -n \"$fi_cu\" ] && [ \"$fi_py\" != \"$fi_cu\" ]; then".to_string(),
            "    echo \"[caravan] flashinfer-cubin $fi_cu does not match flashinfer $fi_py: removing it, FlashInfer fetches its own kernels\"".to_string(),
            format!("    {venv}/bin/pip uninstall --quiet -y flashinfer-cubin"),
            "  fi".to_string(),
            "fi".to_string(),
            // The unit calls venv binaries directly: subprocesses like ninja are found via PATH.
            format!("export PATH=\"{venv}/bin:$PATH\"").replace("$HOME", "${HOME}"),
            // torch-inductor spawns one cicc per core by default: about 4 GB PER WORKER on the 27B checkpoint, and the host ran out of memory.
            "export MAX_JOBS=4".to_string(),
            // Fragmentation on tight-VRAM launches: expandable segments reclaim the gaps.
            "export PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True".to_string(),
        ]
    }

    /// Safetensors artifacts live at `<Model>/<author>/<FORMAT>`, so the last segment names the quantization, not the model.
    fn artifact_label(&self, config: &BuildFields, quant_words: &[&str]) -> String {
        let model = config.word(Field::VLLM_MODEL);
        let parts: Vec<&str> = model.split('/').filter(|part| !part.is_empty()).collect();
        let Some(last) = parts.last() else {
            return "vLLM".to_string();
        };
        let upper = last.to_uppercase();
        match parts.len().checked_sub(3).and_then(|at| parts.get(at)) {
            Some(model) if quant_words.contains(&upper.as_str()) => format!("{model} {upper}"),
            _ => (*last).to_string(),
        }
    }

    fn named_by_place(&self, config: &BuildFields) -> Option<String> {
        let said = config.word(Field::VLLM_MODEL);
        let said = said.trim_end_matches('/');
        (!said.is_empty() && !said.starts_with(['/', '~', '$', '"'])).then(|| said.to_string())
    }

    /// The `vllm serve …` line of fields, no bootstrap, no exec: the service part, each field of `FLAGS` as the line reads it
    /// (`read_as_line`), the switch of the model's own code, and the build's own words. Transitional (#651 step 2): the line of a build on
    /// values is `BuildLine::command_line`.
    fn command(&self, config: &BuildFields) -> Result<String, AppError> {
        self.before_command(config)
    }

    /// Its builds start from the commands of their aliases (#651 step 2).
    fn starts_from_commands(&self) -> bool {
        true
    }

    /// Required limits and switches for a version trial, independent of owner aliases.
    fn trial_roles(&self) -> &'static [rules::AliasRole] {
        &[rules::AliasRole::Context, rules::AliasRole::Parallel]
    }

    /// The service part of its line (`service_words`), the head of its line of fields. A build that names no model says an empty model
    /// word there, as that line did, and its start refuses it before its scout is asked (`preflight_start`): the line block reads which
    /// words the model makes by emptying it (`CellCommand::token_owners`).
    fn command_service(&self, config: &BuildFields) -> Result<ServiceText, AppError> {
        Ok(ServiceText::before(Self::service_words(config)))
    }

    /// The fields as its line of fields reads them (`read_as_line`).
    fn fields_as_read(&self, config: &BuildFields) -> BuildFields {
        Self::read_as_line(config)
    }

    fn prepare(&self, merged: &mut BuildFields, _defaults: &RunnerDefaults) -> Result<String, AppError> {
        if !Coerce::truthy(merged.get(Field::VLLM_MODEL)) {
            return Err(AppError::new("VLLM_MODEL is required for a vLLM cell"));
        }
        self.command(merged)
    }

    fn preflight_start(&self, config: &BuildFields, _model: &str) -> Result<(), AppError> {
        if config.word(Field::VLLM_MODEL).is_empty() {
            return Err(AppError::new("vLLM cell has no model — configure it first"));
        }
        Ok(())
    }

    fn reserved_flags(&self) -> &'static [&'static str] {
        &["--host", "--port", "--model", "--served-model-name"]
    }
}

#[cfg(test)]
mod tests {
    use crate::domain::build_fields::BuildFields;
    use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
    use serde_json::json;

    fn registry() -> RunnerRegistry {
        RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
    }

    fn config(pairs: &[(&str, &str)]) -> BuildFields {
        pairs.iter().map(|(field, word)| ((*field).to_string(), json!(word))).collect()
    }

    /// #651 step 2 (plan #627 «Особые случаи по движкам»): the fields as its line of fields reads them — `auto` of the weights' format,
    /// their type and the cache's type left out and every other word of them lower-cased, a tensor parallel of nought or one card left
    /// out, weights in RAM only above nought, the trust said `1` or not at all, any other field as written. Read twice they read the
    /// same, and their line of fields is the line of the fields as written: the move and the save write them.
    #[test]
    fn its_fields_are_read_as_its_line_of_fields_reads_them() {
        let registry = registry();
        let runner = registry.get("vllm");
        let written = config(&[
            ("RUNNER", "vllm"),
            ("VLLM_MODEL", "org/model"),
            ("DTYPE", "AUTO"),
            ("QUANTIZATION", "AWQ"),
            ("KV_CACHE_DTYPE", ""),
            ("TENSOR_PARALLEL", "0"),
            ("CPU_OFFLOAD_GB", "0.0"),
            ("TRUST_REMOTE_CODE", "on"),
            ("MAX_NUM_SEQS", "8"),
        ]);
        let read = runner.fields_as_read(&written);
        let expected = [
            ("RUNNER", "vllm"),
            ("VLLM_MODEL", "org/model"),
            ("QUANTIZATION", "awq"),
            ("TRUST_REMOTE_CODE", "1"),
            ("MAX_NUM_SEQS", "8"),
        ];
        assert_eq!(read, config(&expected));
        assert_eq!(runner.fields_as_read(&read), read, "read twice, the same");
        assert_eq!(runner.command(&read).unwrap(), runner.command(&written).unwrap(), "one line of fields of both");
        for (field, word) in [("TENSOR_PARALLEL", "2"), ("CPU_OFFLOAD_GB", "7.5"), ("KV_CACHE_DTYPE", "fp8_e4m3")] {
            let said = config(&[("RUNNER", "vllm"), (field, word)]);
            assert_eq!(runner.fields_as_read(&said)[field], word, "negative: {field} = {word} is a word its line says");
        }
        let off = config(&[("RUNNER", "vllm"), ("TRUST_REMOTE_CODE", "no")]);
        assert_eq!(runner.fields_as_read(&off).get_named("TRUST_REMOTE_CODE"), None, "no trust is no word");
    }

    /// The service part of its line of values is the head of its line of fields: `vllm serve` from the venv, its model, the cell's
    /// loopback, the port its scout leases, its name at the entry. A build that names no model says an empty word there, as that line
    /// did, and its start refuses it.
    #[test]
    fn its_service_part_is_the_head_of_its_line_of_fields() {
        let registry = registry();
        let runner = registry.get("vllm");
        let build = config(&[("RUNNER", "vllm"), ("VLLM_MODEL", "org/Model"), ("MODEL_NAME", "my model")]);
        let said = runner.command_service(&build).unwrap();
        assert_eq!(
            said.head,
            "$VLLM_VENV/bin/vllm serve org/Model --host 127.0.0.1 --port \"$PORT\" --served-model-name 'my model'"
        );
        assert_eq!(said.tail, "", "nothing after the commands: its model stands before them");
        assert_eq!(runner.command(&build).unwrap(), said.head, "the line of fields of a build of no other field");
        let none = config(&[("RUNNER", "vllm")]);
        assert_eq!(runner.command_service(&none).unwrap().head, runner.command(&none).unwrap(), "no model, the same head");
        let refused = runner.preflight_start(&none, "").unwrap_err();
        assert_eq!(refused.message, "vLLM cell has no model — configure it first", "its start refuses it");
    }
}
