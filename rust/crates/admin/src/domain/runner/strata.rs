//! Strata: Qwen3.8-Flash-Next (177B, 24 576 experts, 10 per token) on one 32 GB card: its experts compressed to about 2 bits, the ones a token needs streamed to the card. `llama.cpp` does not know the model's architecture, so a file of it is this runner's kind. The model is two things from the library: the GGUF's first part and the MTP draft layer. What Strata makes from them, the launcher writes into the cell's scratch folder at every start.
//!
//! Strata's Qwen4-35B-A3B comes as builds of its own format, `.strata`, each read beside a PLE table, a Loop file and a tokenizer: the
//! runner carries the table of their files (`engines/strata/qwen4_files.json`, #529), by which the library and an agent's import know
//! them, and a start of a build reads it (#546): its line, the files the scout brings beside it, its card and its RAM (`qwen4`). A
//! build's start may ask Strata's Loop (#530), which a Flash-Next pack has none of.

#[path = "strata/migration/line.rs"]
mod line;
mod on_values;
mod qwen4;
mod requests;

use super::{BuildFields, FileSizes, PackageRefusal, Runner, RunnerDefaults, RunnerRow, TableAsset, VramReserve};
use crate::domain::aliases::{BuildRoles, CaravanValues, ServiceText, ZeroWindow};
use crate::domain::build_fields::Field;
use qwen4::{BuildStart, Loop, Qwen4Build, Qwen4Builds};
use regex::{Regex, RegexBuilder};
use rules::model_table::{ModelTable, TableModel};
use rules::{AliasRole, AppError, PyRepr, ShellWord};
use serde_json::{Value, json};
use std::path::Path;

/// One card and a Qwen3.8-Flash-Next pack or a Qwen4-35B-A3B `.strata` build (`engines/strata/engine.toml`, #229, #529, #546).
pub struct StrataRunner {
    row: RunnerRow,
    /// Table of Qwen4-35B-A3B builds (`engines/strata/qwen4_files.json`, #529); `None` on a test shelf with no files.
    builds: Option<Qwen4Builds>,
    native_pack: Regex,
    pack_quant: Regex,
    budget_pack: Regex,
    split_or_gguf: Regex,
}

impl StrataRunner {
    const ROOT: &'static str = super::MODELS_ROOT;
    /// What Strata's process and its tables take in memory over its weights, MiB.
    const RAM_OVERHEAD_MIB: i64 = 1024;
    /// Strata's own table of its packs: the GiB of experts that stay in RAM, by the quantization the pack's file name carries. A pack's first part says the same only where the file split puts every expert in it: a start that promised the first part's 42.8 GiB of Swift's IQ3_S loaded an engine that wanted 50, and it was killed for memory pressure four times (2026-10-18).
    const ARENA_GIB: [(&'static str, f64); 5] =
        [("Q2_0", 34.0), ("IQ2_XS", 35.5), ("IQ3_XXS", 42.9), ("IQ3_S", 50.3), ("IQ1_M", 23.4)];
    /// A budget pack keeps only a budget of its experts in RAM: Strata's table says such a pack needs 48 GB.
    const BUDGET_RAM_MIB: i64 = 48 * 1024;
    /// The table of the Qwen4-35B-A3B builds' files in its package's folder (#529), `engines/strata/qwen4_files.json`.
    pub(super) const BUILDS: &'static str = "qwen4_files.json";
    /// The ending of a Qwen4-35B-A3B build's file, Strata's own format (#546): the model field that names one names a build.
    const BUILD_ENDING: &'static str = ".strata";

    /// The runner, with its package's row. The patterns are this program's own text.
    pub fn new(row: RunnerRow) -> Result<Self, regex::Error> {
        let pattern = |text: &str| RegexBuilder::new(text).case_insensitive(true).build();
        Ok(Self {
            row,
            builds: None,
            // An IQ pack: its engine does not start one without the draft layer, and a Coder's IQ1_M met that after 54 GiB were copied (2026-10-17).
            native_pack: pattern(r"-IQ\d[A-Za-z0-9_]*(?:-\d{5}-of-\d{5})?\.gguf$")?,
            pack_quant: pattern(r"-(Q2_0|IQ\d_[A-Z]+)(?:-\d{5}-of-\d{5})?\.gguf$")?,
            budget_pack: pattern(r"-UD-[A-Za-z0-9_]+-\d{5}-of-\d{5}\.gguf$")?,
            split_or_gguf: pattern(r"-\d{5}-of-\d{5}\.gguf$|\.gguf$")?,
        })
    }

    /// The runner with the table of the Qwen4-35B-A3B builds' files its package's folder holds (`PackageShelf::held_table`, #529);
    /// refused by the package's file where the table does not say what a start of a build reads (#546).
    pub(crate) fn with_builds(self, builds: Option<TableAsset>) -> Result<Self, PackageRefusal> {
        Ok(Self { builds: builds.map(|builds| Qwen4Builds::read(builds, self.row.id)).transpose()?, ..self })
    }

    /// The Qwen4-35B-A3B build the model field names by its `.strata` file (#546); none for a Flash-Next pack, a GGUF. A `.strata`
    /// file of no build of the table is refused, and so is any where the runner carries no table: no line, file or memory is guessed.
    fn build(&self, config: &BuildFields) -> Result<Option<&Qwen4Build>, AppError> {
        let model = config.word(Field::MODEL_FILE);
        if !Qwen4Builds::named(&model) {
            return Ok(None);
        }
        let Some(builds) = &self.builds else {
            return Err(AppError::new(format!(
                "{model}: this Strata runner carries no table of .strata builds (engines/strata/{})",
                Self::BUILDS
            )));
        };
        let found = builds.of(&model).ok_or_else(|| {
            AppError::new(format!(
                "{model} is no {} build of Strata's table: its builds are {}",
                builds.name(),
                builds.paths().join(", ")
            ))
        })?;
        Ok(Some(found))
    }

    /// Read the context role through the same substitution as BuildLine::command_line, for either Strata runner.
    pub(super) fn command_window(runner: &dyn Runner, config: &BuildFields) -> Option<i64> {
        let context = BuildRoles::of(runner.row(), config).value(AliasRole::Context);
        CaravanValues::of(config, runner.zero_window(config, None), false).command_window(context)
    }

    /// The window used for validation and card sizing. Without a context command the card still uses the table's
    /// window, though the launcher takes its own default (#673).
    fn build_window(&self, config: &BuildFields, build: &Qwen4Build) -> Result<i64, AppError> {
        // absent-ok: an empty field asks for the build's own window, which `context` answers with it.
        let window = BuildRoles::of(&self.row, config).window(Some(build.own_window))?.unwrap_or(build.own_window);
        if window > build.widest() {
            return Err(AppError::new(format!(
                "{} takes a window of at most {} tokens on Strata, not {window}",
                build.label,
                build.widest()
            )));
        }
        Ok(window)
    }

    fn path(rel: &str) -> String {
        if rel.starts_with('/') || rel.starts_with('$') {
            return ShellWord::quote(rel);
        }
        format!("{}{}", Self::ROOT, ShellWord::quote(rel))
    }

    fn base_name(config: &BuildFields) -> String {
        let model = config.word(Field::MODEL_FILE);
        Path::new(&model).file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }

    /// The MiB of experts Strata's table says this pack keeps in RAM; 0 for a name the table does not know.
    fn arena_mib(&self, name: &str) -> i64 {
        let found = self.pack_quant.captures(name).and_then(|found| found.get(1)).map(|word| word.as_str().to_uppercase());
        let gib = found.and_then(|quant| Self::ARENA_GIB.iter().find(|(said, _)| *said == quant).map(|(_, gib)| *gib));
        // absent-ok: 0 says the table does not know it, as the caller reads it.
        gib.map_or(0, |gib| (gib * 1024.0).round_ties_even() as i64)
    }

    /// A start of `build` as its card's figure and its launcher take it (#580): its window, its Loop, the requests it holds on `gpus`.
    fn build_start<'a>(&'a self, config: &BuildFields, build: &'a Qwen4Build, gpus: &[Value]) -> Option<BuildStart<'a>> {
        let looped = Loop::asked(&BuildRoles::of(&self.row, config)).is_some();
        self.builds.as_ref()?.start(build, self.build_window(config, build).ok()?, looped, gpus)
    }

    /// The words every line of Strata begins with, as the shell reads them: its launcher, the port its scout leases at the start, and
    /// `model`, the model's place as the shell reads it. Strata DeepSeek's line begins with them too.
    pub(super) fn launcher(model: &str) -> String {
        format!("bash $HOME/run_strata.sh \"$PORT\" {model}")
    }
}

impl Runner for StrataRunner {
    fn passes(&self, config: &BuildFields, line: &str) -> Option<u32> {
        let setting = BuildRoles::of(self.row(), config).word(AliasRole::Loop).unwrap_or_else(|| config.word(Field::STRATA_LOOP));
        let [flag, _] = Loop::WORDS;
        super::LayerPasses::read(line, Some((flag, &setting)))
    }

    fn pass_choices(&self, file: &str, _line: &str) -> &'static [u32] {
        if self.builds.as_ref().and_then(|table| table.of(file)).is_some() { &[2] } else { &[] }
    }

    /// Its Loop is a switch, and weighs on its card as well (`vram_mib`): both read the build's value.
    fn passes_role(&self) -> Option<AliasRole> {
        Some(AliasRole::Loop)
    }

    /// Its builder splits `EXTRA_ARGS` into the line (`command_with`).
    fn takes_extra_args(&self) -> bool {
        true
    }

    /// Its builds start from the commands of their aliases (#651 step 4), around its service part (`service`).
    fn starts_from_commands(&self) -> bool {
        true
    }

    fn command_service(&self, config: &BuildFields) -> Result<ServiceText, AppError> {
        self.service(config)
    }

    fn zero_window(&self, config: &BuildFields, _model_window: Option<i64>) -> ZeroWindow {
        self.zero_window_of(config)
    }

    fn fields_as_read(&self, config: &BuildFields) -> BuildFields {
        self.fields_read(config)
    }

    fn unsaid_on_values(&self, config: &BuildFields) -> Vec<String> {
        self.unsaid(config)
    }

    fn row(&self) -> &RunnerRow {
        &self.row
    }

    /// The Qwen4-35B-A3B builds (#529): an agent's import fetches a build by its word, `compact` or `balanced`.
    fn weights_table(&self) -> Option<&'static str> {
        self.builds.as_ref().map(|builds| builds.asset.text)
    }

    /// The folders of the Qwen4-35B-A3B builds (#529): each one model of Strata, whatever it holds.
    fn library_table(&self) -> Option<&'static ModelTable> {
        self.builds.as_ref().map(|builds| builds.asset.models)
    }

    /// A Qwen4-35B-A3B build's `.strata` file (#546), which its model field names: the library lists the build by it (#554).
    fn field_file(&self, model: &TableModel) -> Option<String> {
        self.builds.as_ref()?.at(&model.place.folder).map(Qwen4Build::path)
    }

    /// The shape Strata's kernels are built for (#546): its default geometry, Flash-Next's, `embedding_length` 2560
    /// (`engine/cmake/strata_geometry.cmake:11`, `include/strata/core/geometry.hpp:24` at Strata's commit e654c315, v0.2.28); a model
    /// file of another shape is refused at load (`geometry.hpp:8`). Its `block_count` is no fact of the shape: an MTP block in the file
    /// is counted there too (`geometry.hpp:25`). Unsloth's GGUF of Qwen4-35B-A3B says `qwen4exp` as well, at 2048: llama.cpp's.
    fn gguf_shape(&self) -> &'static [(&'static str, i64)] {
        &[("embeddingLength", 2560)]
    }

    /// A build's files (#546): its `.strata` file, then each file Strata finds beside it in its folder, so that a start hands its scout
    /// all of them and the scout brings them beside the build. A Flash-Next pack's are its fields'.
    fn model_file_values(&self, config: &BuildFields) -> Vec<(String, String)> {
        match self.build(config) {
            Ok(Some(build)) => build.files("MODEL_FILE"),
            _ => self.row.files_of(config),
        }
    }

    fn artifact_label(&self, config: &BuildFields, _quant_words: &[&str]) -> String {
        let name = Self::base_name(config);
        let label = self.split_or_gguf.replace(&name, "").into_owned();
        if label.is_empty() { "Strata".to_string() } else { label }
    }

    fn command(&self, config: &BuildFields) -> Result<String, AppError> {
        self.command_with(config, None)
    }

    /// A Qwen4 build reports only the window its line requests, after the same size check as a start.
    /// A Flash-Next pack keeps its trained window where it asks for none.
    fn asked_window(&self, config: &BuildFields, trained: Option<i64>) -> Option<i64> {
        match self.build(config).ok()? {
            Some(build) => {
                self.build_window(config, build).ok()?;
                Self::command_window(self, config)
            }
            None => BuildRoles::of(&self.row, config).window(trained).ok().flatten(),
        }
    }

    fn prepare(&self, merged: &mut BuildFields, defaults: &RunnerDefaults) -> Result<String, AppError> {
        if !rules::Coerce::truthy(merged.get(Field::LLAMA_MODELS_DIR)) {
            merged.put(Field::LLAMA_MODELS_DIR, json!(defaults.models_dir));
        }
        self.command_with(merged, None)
    }

    fn preflight_start(&self, config: &BuildFields, model: &str) -> Result<(), AppError> {
        let pack = if model.is_empty() { self.model_ref(config) } else { model.to_string() };
        if pack.is_empty() {
            return Err(AppError::new("Strata cell has no model — configure it first"));
        }
        if self.native_pack.is_match(&pack) && config.word(Field::SPEC_DRAFT_MODEL_FILE).is_empty() {
            let name = Path::new(&pack).file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            return Err(AppError::new(format!(
                "{name} is an IQ pack: Strata does not start it without a draft layer, and this cell names none. Open the cell's settings and pick the model again: the form fills in the draft layer (mtp-q2_0.gguf) from the library. If the library holds none, it has to be added first"
            )));
        }
        Ok(())
    }

    /// A Qwen4-35B-A3B build keeps its weights whole on its card (#546): it reserves there Strata's estimate of its window, the figure
    /// of the least window of its table that holds it (`vram_mib`), with its Loop file where the start asks Loop (#530), and the state
    /// of each request it holds over the first (#580, `BuildStart::reservation`), on the card the start pins. A Flash-Next pack keeps its
    /// package's rule. A `.strata` file of no build, or a window its table does not weigh, reserves nothing: its line refuses it.
    fn vram_reservation(&self, config: &BuildFields, gpus: &[Value]) -> Option<Value> {
        let roles = BuildRoles::of(&self.row, config);
        let Some(build) = self.build(config).ok()? else {
            return self.row.memory.vram_reservation(
                &super::memory_inputs::MemoryInputs::of(&self.row, config),
                self.pinned_card(config, gpus)?,
                gpus,
            );
        };
        self.build_start(config, build, gpus)?.reservation(self.pinned_card(config, gpus)?, &roles.said_as(AliasRole::Context))
    }

    /// A Qwen4-35B-A3B build takes the figure of its table and leaves the rest of its card alone; a Flash-Next pack fills what is free.
    fn leaves_on_card(&self, config: &BuildFields) -> Option<f64> {
        let is_pack = matches!(self.build(config), Ok(None));
        is_pack.then(|| self.row.memory.leaves_on_card(&super::memory_inputs::MemoryInputs::of(&self.row, config))).flatten()
    }

    /// A build's requests (#580), told to its launcher: the count its card's figure counts (`BuildStart::env`). A Flash-Next pack tells
    /// none, and so does a build whose machine names no card 0: Strata counts them at its start by its own reading of the card.
    fn card_env(&self, config: &BuildFields, gpus: &[Value]) -> Vec<(String, String)> {
        let start = self.build(config).ok().flatten().and_then(|build| self.build_start(config, build, gpus));
        // absent-ok: no count to tell, as said above.
        start.map_or_else(Vec::new, |start| start.env())
    }

    fn reserved_flags(&self) -> &'static [&'static str] {
        super::STRATA_RESERVED_FLAGS
    }

    /// The weights of the pack stay in RAM, whole: the larger of the first part's size and what Strata's own table says the pack's experts are, plus the overhead. `None` when neither is known. A budget pack keeps only a budget of its experts in RAM.
    /// A Qwen4-35B-A3B build keeps its PLE table in RAM, the table's `ram.file`, plus the overhead; its weights are on its card (#546).
    fn ram_reservation(&self, config: &BuildFields, sizes: &FileSizes, _gpus: Option<&[Value]>, _meta: &Value) -> Option<Value> {
        if let Some(build) = self.build(config).ok()? {
            return Some(json!({
                "reserveMiB": build.ram_bytes.div_ceil(1 << 20) as i64 + Self::RAM_OVERHEAD_MIB,
                "who": "Strata",
                "why": format!("its PLE table stays in memory: {:.1} GiB, the build itself on its card", build.ram_bytes as f64 / (1u64 << 30) as f64),
                "lower": "nothing — stop another cell",
            }));
        }
        let name = Self::base_name(config);
        if self.budget_pack.is_match(&name) {
            return Some(json!({
                "reserveMiB": Self::BUDGET_RAM_MIB,
                "who": "Strata",
                "why": format!("a budget of its experts stays in memory and the rest is read from the disk: Strata asks {} GiB of RAM for this pack", Self::BUDGET_RAM_MIB / 1024),
                "lower": "nothing — stop another cell",
            }));
        }
        // absent-ok: a first part of no said size leaves the table's figure to speak.
        let size = sizes.get(Field::MODEL_FILE.name()).copied().unwrap_or(0);
        let first = if size > 0 { (size + (1 << 20) - 1) / (1 << 20) } else { 0 };
        let arena = self.arena_mib(&name);
        if first == 0 && arena == 0 {
            return None;
        }
        let why = if first >= arena {
            format!("its weights stay in memory: {:.1} GiB", size as f64 / (1u64 << 30) as f64)
        } else {
            format!("its experts stay in memory: {:.1} GiB (Strata's table for this pack)", arena as f64 / 1024.0)
        };
        Some(
            json!({"reserveMiB": first.max(arena) + Self::RAM_OVERHEAD_MIB, "who": "Strata", "why": why, "lower": "nothing — stop another cell"}),
        )
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::runner::{PackageShelf, RunnerDefaults, RunnerRegistry};

    const MODEL: (&str, &str) = ("MODEL_FILE", "Q/I/IQ2_XS/x-00001-of-00002.gguf");
    /// The Qwen4-35B-A3B builds of the table Strata's runner carries (#529), by their `.strata` files in the library.
    const COMPACT: &str = "Qwen4-35B-A3B-Strata/strata-engine/compact/Qwen4-35B-A3B-Compact.strata";
    const BALANCED: &str = "Qwen4-35B-A3B-Strata/strata-engine/balanced/Qwen4-35B-A3B-Balanced.strata";

    /// The registry the controller runs: Strata's runner with the table of its builds its package's folder holds.
    fn registry() -> RunnerRegistry {
        RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
    }

    #[test]
    fn nominations_use_the_same_build_table_and_setting_as_a_start() {
        let runners = registry();
        let runner = runners.get("strata");
        assert_eq!(runner.pass_choices(COMPACT, ""), &[2]);
        assert!(runner.pass_choices(MODEL.1, "").is_empty());
        assert!(runner.pass_choices("Qwen4-35B/unknown.gguf", "").is_empty());
        let enabled = config(&[("MODEL_FILE", COMPACT), ("STRATA_LOOP", "1")]);
        assert_eq!(runner.passes(&enabled, ""), Some(2));
        assert_eq!(runner.passes(&enabled, "--loop off"), Some(0));
        assert_eq!(runner.passes(&config(&[]), "--loop on"), Some(2));
        assert_eq!(runner.passes(&config(&[("STRATA_LOOP", "broken")]), ""), None);
    }

    fn config(pairs: &[(&str, &str)]) -> BuildFields {
        let fields = pairs.iter().map(|(key, value)| ((*key).to_string(), json!(value))).collect();
        crate::domain::aliases::BuildRoles::before(&row(), &fields)
    }

    fn row() -> RunnerRow {
        PackageShelf::built_in().unwrap().take("strata").unwrap()
    }

    /// Issue #229: the closed sets of a Strata cell's settings are its package's (`legacy field mapping`), the ones the form offers: an empty field
    /// is the first value, one outside the set is refused with the set, and a row that carries no set refuses the start by its package.
    #[test]
    fn the_closed_sets_of_its_settings_are_its_package_s() {
        let runner = StrataRunner::new(row()).unwrap();
        let line = runner.command(&config(&[MODEL])).unwrap();
        assert!(line.contains("--kv int8 --draft-vocab cyrillic"), "an empty field is the set's first value: {line}");
        let chosen = runner.command(&config(&[MODEL, ("STRATA_KV", "K8V4"), ("STRATA_DRAFT_VOCAB", "fr")])).unwrap();
        assert!(chosen.contains("--kv k8v4 --draft-vocab fr"), "{chosen}");
        let refused = runner.command(&config(&[MODEL, ("STRATA_KV", "f16")])).unwrap_err();
        assert_eq!(
            refused.message, "STRATA_KV must be one of int8, q4_0, k8v4, not 'f16'",
            "negative: a type the package does not offer"
        );
        let bare = StrataRunner::new(RunnerRow { id: "unknown", ..row() }).unwrap();
        let refused = bare.command(&config(&[MODEL])).unwrap_err();
        assert!(
            refused.message.starts_with("alias role kv-cache: the package unknown names no values of it"),
            "negative: no value is made up for a set the row does not carry: {}",
            refused.message
        );
    }

    #[test]
    fn both_strata_launchers_pass_zero_and_refuse_unlimited_before_the_scout() {
        let registry = registry();
        for (id, model) in [("strata", MODEL.1), ("strata", COMPACT), ("strata-ds", "m.gguf")] {
            let runner = registry.get(id);
            let mut settings = config(&[("MODEL_FILE", model)]);
            let plain = runner.command(&settings).unwrap();
            assert!(!plain.contains("--conversation-cache-mib"));
            for (field, suffix, budget) in [
                (json!(""), "", 8192.),
                (json!(0), " --conversation-cache-mib 0", 0.),
                (json!("6144"), " --conversation-cache-mib 6144", 6144.),
            ] {
                settings.insert("CACHE_RAM".into(), field);
                assert_eq!(runner.command(&settings).unwrap(), format!("{plain}{suffix}"));
                let need = rules::MemoryNeed::of_strata(
                    1024.,
                    &BuildRoles::of(runner.row(), &BuildRoles::before(runner.row(), &settings)).words(),
                );
                assert_eq!(need.cache_mib, Some(budget));
                assert!(!need.measured());
            }
            settings.insert("CACHE_RAM".into(), json!("-1"));
            assert!(runner.command(&settings).unwrap_err().message.contains("CACHE_RAM"));
        }
    }

    /// Issue #546: a Qwen4-35B-A3B build is known by its `.strata` file of the table #529, and its line tells the launcher its family
    /// (`--family qwen4`, the epic's agreement with #545) and the window Strata's estimate weighs its card by: an empty field is the
    /// window Strata gives a build of no window, said in the line, so that the window weighed is the window asked. A Flash-Next pack's
    /// line is what it was.
    #[test]
    fn a_qwen4_build_starts_as_its_family_with_the_window_it_is_weighed_by() {
        let registry = registry();
        let strata = registry.get("strata");
        let root = super::super::MODELS_ROOT;
        let line = |pairs: &[(&str, &str)]| strata.command(&config(pairs)).unwrap();
        assert_eq!(
            line(&[("MODEL_FILE", COMPACT)]),
            format!("bash $HOME/run_strata.sh \"$PORT\" {root}{COMPACT} --family qwen4 --context 131072 --kv int8")
        );
        let asked = [
            ("MODEL_FILE", BALANCED),
            ("STRATA_CONTEXT", "32768"),
            ("STRATA_KV", "q4_0"),
            ("MODEL_NAME", "qwen4 balanced"),
            ("EXTRA_ARGS", "--seed 7"),
        ];
        assert_eq!(
            line(&asked),
            format!(
                "bash $HOME/run_strata.sh \"$PORT\" {root}{BALANCED} --family qwen4 --context 32768 --kv q4_0 --name 'qwen4 balanced' -- --seed 7"
            ),
            "the window asked, the K/V type of its package's set, its name and the words of its own"
        );
        assert_eq!(
            line(&[MODEL, ("STRATA_CONTEXT", "65536")]),
            format!("bash $HOME/run_strata.sh \"$PORT\" {root}{} --context 65536 --kv int8 --draft-vocab cyrillic", MODEL.1),
            "negative: a Flash-Next pack is no build, and its line is what it was"
        );
        let asked = |pairs: &[(&str, &str)]| strata.asked_window(&config(pairs), None);
        assert_eq!(asked(&[("MODEL_FILE", COMPACT)]), Some(131_072), "the board says the window the line passes");
        assert_eq!(asked(&[("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "1048576")]), None, "negative: none for a refused one");
        assert_eq!(asked(&[MODEL]), None, "negative: a pack of no trained window said asks none");
    }

    /// Issue #546: what a build does not take is refused before its start, in words that say what to clear; and a `.strata` file the
    /// table names no build by — the picture encoder, a build outside the library's folder of it — is refused too: no line is guessed for
    /// it, nor its memory.
    #[test]
    fn a_build_is_refused_what_it_does_not_take_and_a_strata_file_of_no_build_is_refused() {
        let registry = registry();
        let strata = registry.get("strata");
        let refused = |pairs: &[(&str, &str)]| strata.command(&config(pairs)).unwrap_err().message;
        let vision = "Qwen4-35B-A3B-Strata/strata-engine/apart/Qwen4-35B-A3B-Vision.strata";
        let words = refused(&[("MODEL_FILE", vision)]);
        assert!(words.starts_with(&format!("{vision} is no Qwen4-35B-A3B build of Strata's table")), "{words}");
        assert!(words.contains(COMPACT) && words.contains(BALANCED), "and it names the builds there are: {words}");
        let elsewhere = refused(&[("MODEL_FILE", "/data/Qwen4-35B-A3B-Compact.strata")]);
        assert!(elsewhere.contains("is no Qwen4-35B-A3B build"), "a build is its folder of the library: {elsewhere}");
        assert_eq!(
            refused(&[("MODEL_FILE", COMPACT), ("SPEC_DRAFT_MODEL_FILE", "Q/I/mtp-q2_0.gguf")]),
            "Qwen4-35B-A3B Compact takes no draft layer in the caravan yet: clear SPEC_DRAFT_MODEL_FILE"
        );
        assert_eq!(
            refused(&[("MODEL_FILE", COMPACT), ("STRATA_VRAM_RESERVE_MIB", "2048")]),
            "Qwen4-35B-A3B Compact takes no VRAM reserve in the caravan yet: clear STRATA_VRAM_RESERVE_MIB"
        );
        assert_eq!(
            refused(&[("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "1048576")]),
            "Qwen4-35B-A3B Compact takes a window of at most 524288 tokens on Strata, not 1048576"
        );
        assert!(refused(&[("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "lots")]).contains("STRATA_CONTEXT must be a number"));
        let untabled = StrataRunner::new(row()).unwrap().command(&config(&[("MODEL_FILE", COMPACT)])).unwrap_err().message;
        assert!(
            untabled.contains("carries no table of .strata builds"),
            "negative: a runner of no table guesses none: {untabled}"
        );
    }

    /// Issue #546: a build keeps its weights whole on its card, and the package's rule — what is free, 6 GiB at least — let a start of
    /// Compact go to a card with less than the 13 GiB its 32K window asks. A build reserves Strata's own estimate of its window: the
    /// table's figure of the least window that holds the asked one (`qwen4_fit.py:112-126` at the commit the table names), and the
    /// state of each request Strata holds at the asked window over the first (#580). A Flash-Next pack keeps its package's rule.
    #[test]
    fn a_build_reserves_on_its_card_what_strata_s_estimate_of_its_window_says() {
        let registry = registry();
        let strata = registry.get("strata");
        let gpus = [json!({"index": 0, "memoryTotalMiB": 24_576, "memoryFreeMiB": 24_000})];
        let reserve = |pairs: &[(&str, &str)]| strata.vram_reservation(&config(pairs), &gpus);
        let why =
            "Qwen4-35B-A3B Compact whole on its card with a window of 32768 tokens and 16 requests at once, by Strata's estimate";
        assert_eq!(
            reserve(&[("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "32768")]),
            Some(json!({"device": 0, "reserveMiB": 14_847, "who": "Strata", "why": why, "lower": "STRATA_CONTEXT"}))
        );
        let mib = |pairs: &[(&str, &str)]| reserve(pairs).map(|said| said["reserveMiB"].clone());
        assert_eq!(
            mib(&[("MODEL_FILE", COMPACT)]),
            Some(json!(16_135)),
            "an empty window is the build's own, 131072: 15 274 MiB, and 8 states more for its 9 requests"
        );
        assert_eq!(
            mib(&[("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "40000")]),
            Some(json!(15_527)),
            "a window between two of the table's is weighed by the larger, 65536: 13 914 MiB, and 16 requests at 40000"
        );
        assert_eq!(
            mib(&[("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "4096")]),
            Some(json!(14_337)),
            "one under all, by 8192: 12 724 MiB, and 16 requests"
        );
        assert_eq!(
            mib(&[("MODEL_FILE", BALANCED), ("STRATA_CONTEXT", "524288")]),
            Some(json!(34_064)),
            "one request: Balanced leaves no room for a second at 524288"
        );
        assert_eq!(
            reserve(&[("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "1048576")]),
            None,
            "negative: a window no figure holds is refused by its line, and weighed by none"
        );
        assert_eq!(
            reserve(&[MODEL]),
            Some(
                json!({"device": 0, "reserveMiB": 6144, "who": "Strata", "why": "its smallest card is 6 GB", "lower": "STRATA_VRAM_RESERVE_MIB"})
            ),
            "negative: a Flash-Next pack takes what is free, by its package's rule"
        );
    }

    /// Issue #546: a start hands its scout the files its runner names (`model_file_values`), and a build's PLE table, Loop file and
    /// tokenizer are files Strata finds beside the build, in its folder (the epic's agreement on the folders). Unnamed, the scout brought
    /// the `.strata` file alone to its fast disk, and the launcher found nothing beside it (#545). A Flash-Next pack names its fields.
    #[test]
    fn a_build_names_every_file_strata_finds_beside_it_after_the_build() {
        let registry = registry();
        let strata = registry.get("strata");
        let named = strata.model_file_values(&config(&[("MODEL_FILE", COMPACT)]));
        let folder = "Qwen4-35B-A3B-Strata/strata-engine/compact";
        let beside = [
            "Qwen4-35B-A3B-PLE-Q4.gguf",
            "Qwen4-35B-A3B-Loop.safetensors",
            "tokenizer/tokenizer.json",
            "tokenizer/tokenizer_config.json",
            "tokenizer/chat_template.jinja",
            "tokenizer/generation_config.json",
        ];
        let wanted: Vec<String> =
            std::iter::once(COMPACT.to_string()).chain(beside.iter().map(|name| format!("{folder}/{name}"))).collect();
        assert_eq!(named.iter().map(|(_, path)| path.clone()).collect::<Vec<_>>(), wanted);
        assert_eq!(named.first().map(|(field, _)| field.as_str()), Some("MODEL_FILE"), "the build is the model field's");
        let fields: std::collections::BTreeSet<&String> = named.iter().map(|(field, _)| field).collect();
        assert_eq!(fields.len(), named.len(), "each file under a name of its own: a start finds each of them");
        let draft = ("SPEC_DRAFT_MODEL_FILE", "Q/I/mtp-q2_0.gguf");
        assert_eq!(
            strata.model_file_values(&config(&[MODEL, draft])),
            [("MODEL_FILE".to_string(), MODEL.1.to_string()), (draft.0.to_string(), draft.1.to_string())],
            "negative: a Flash-Next pack names its two fields"
        );
    }

    /// Issue #530: Loop is the field of its package's meaning `loop`, on where it says yes (`Flag::yes`). A Qwen4-35B-A3B build with it
    /// says `--loop on` to its launcher (the epic #527's agreement with #545), which hands Strata the Loop file beside the build. Off, the
    /// line is the build's line of #546: the launcher's Loop is off by default, as Strata's own (`DEFAULT_LOOP`, `qwen4_family.py:167`).
    #[test]
    fn a_qwen4_build_with_loop_says_loop_on_to_its_launcher() {
        let registry = registry();
        let strata = registry.get("strata");
        let root = super::super::MODELS_ROOT;
        let line = |pairs: &[(&str, &str)]| strata.command(&config(pairs)).unwrap();
        assert_eq!(
            line(&[("MODEL_FILE", COMPACT), ("STRATA_LOOP", "1")]),
            format!("bash $HOME/run_strata.sh \"$PORT\" {root}{COMPACT} --family qwen4 --context 131072 --kv int8 --loop on")
        );
        assert_eq!(
            line(&[("MODEL_FILE", BALANCED), ("STRATA_CONTEXT", "32768"), ("STRATA_LOOP", "on"), ("MODEL_NAME", "qwen4")]),
            format!(
                "bash $HOME/run_strata.sh \"$PORT\" {root}{BALANCED} --family qwen4 --context 32768 --kv int8 --loop on --name qwen4"
            ),
            "a yes the caravan reads as yes, before the build's name"
        );
        for off in ["", "0", "off"] {
            assert_eq!(
                line(&[("MODEL_FILE", COMPACT), ("STRATA_LOOP", off)]),
                format!("bash $HOME/run_strata.sh \"$PORT\" {root}{COMPACT} --family qwen4 --context 131072 --kv int8"),
                "negative: {off:?} is Loop off, and the line says nothing of it"
            );
        }
    }

    /// Issue #530: Strata compiles Loop into the program of Qwen4-35B-A3B alone, the `q4_lite` shape (`strata_geometry.cmake:36-43` at
    /// v0.2.28): Flash-Next's engine has none. The launcher refuses Loop of another family only on the machine, after the pack's 68 GB
    /// came to it; a Flash-Next pack with Loop is refused before its start, in words that say which field to clear.
    #[test]
    fn loop_at_a_flash_next_pack_is_refused_in_words_before_its_start() {
        let registry = registry();
        let strata = registry.get("strata");
        let refused = |pairs: &[(&str, &str)]| strata.command(&config(pairs)).err().map(|refusal| refusal.message);
        assert_eq!(
            refused(&[MODEL, ("STRATA_LOOP", "1")]).as_deref(),
            Some(
                "x-00001-of-00002.gguf is a Flash-Next pack, and Strata runs Loop for a Qwen4-35B-A3B build alone: clear STRATA_LOOP"
            )
        );
        assert_eq!(refused(&[MODEL, ("STRATA_LOOP", "0")]), None, "negative: Loop off starts the pack as before");
    }

    /// Issue #530: with Loop on, a build keeps its Loop file on its card as well: it reserves Strata's estimate of its window with Loop
    /// (`vram_need_gib(build, window, loop=True)`, `qwen4_fit.py:118-126` at v0.2.28, the table's `loop_on`), 140 MiB over Compact's
    /// figure without it. Weighed by that figure, a start would pass a card short of the file it loads.
    #[test]
    fn a_build_with_loop_reserves_strata_s_estimate_with_its_loop_file() {
        let registry = registry();
        let strata = registry.get("strata");
        let gpus = [json!({"index": 0, "memoryTotalMiB": 24_576, "memoryFreeMiB": 24_000})];
        let reserve = |pairs: &[(&str, &str)]| strata.vram_reservation(&config(pairs), &gpus);
        let why = "Qwen4-35B-A3B Compact and its Loop file whole on its card with a window of 32768 tokens, by Strata's estimate";
        assert_eq!(
            reserve(&[("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "32768"), ("STRATA_LOOP", "1")]),
            Some(json!({"device": 0, "reserveMiB": 13_374, "who": "Strata", "why": why, "lower": "STRATA_CONTEXT"}))
        );
        let mib = |pairs: &[(&str, &str)]| reserve(pairs).map(|said| said["reserveMiB"].clone());
        assert_eq!(mib(&[("MODEL_FILE", BALANCED), ("STRATA_CONTEXT", "524288"), ("STRATA_LOOP", "1")]), Some(json!(34_205)));
        assert_eq!(
            mib(&[("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "32768"), ("STRATA_LOOP", "0")]),
            Some(json!(14_847)),
            "negative: Loop off is weighed without its file, and with the 16 requests Strata holds then (#580)"
        );
    }

    /// Issue #580: a build without Loop holds as many requests at once as Strata gives it when nobody chose (`parallel_default`,
    /// `qwen4_family.py:325-332` at v0.2.28): Compact at 32K on a card of 24 GiB holds 16, and each keeps a state of its own — 2138.8 MiB
    /// for 16 against 449.5 MiB for one in the engine's log of 07.12. Weighed by one request, its card's figure stood under the figure
    /// with Loop, which holds one request and the Loop file.
    #[test]
    fn a_build_without_loop_reserves_the_requests_strata_holds_at_once() {
        let registry = registry();
        let strata = registry.get("strata");
        let gpus = [json!({"index": 0, "memoryTotalMiB": 24_576, "memoryFreeMiB": 24_000})];
        let mib =
            |pairs: &[(&str, &str)]| strata.vram_reservation(&config(pairs), &gpus).and_then(|said| said["reserveMiB"].as_i64());
        let compact = [("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "32768")];
        let looped = [("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "32768"), ("STRATA_LOOP", "1")];
        assert!(
            mib(&compact) > mib(&looped),
            "16 requests weigh more than one and the Loop file: {:?}",
            (mib(&compact), mib(&looped))
        );
        // One request's 13 234 MiB, and 15 more states of 0.105 GiB (107.52 MiB): 1 612.8 MiB, rounded up.
        assert_eq!(mib(&compact), Some(14_847));
        assert_eq!(mib(&looped), Some(13_374), "negative: with Loop it holds one request, as Strata gives it");
    }

    /// Issue #580: a start tells the launcher the requests its card's figure counts, by the same count: Strata's rule over card 0, the
    /// card Strata reads whatever card the start runs on, and one with Loop. A machine whose report names no card 0 has no count told and
    /// no figure weighed: Strata reads its card itself at its start. A Flash-Next pack tells none.
    #[test]
    fn a_build_tells_its_launcher_the_requests_its_card_counts() {
        let registry = registry();
        let strata = registry.get("strata");
        let told = |pairs: &[(&str, &str)], gpus: &[Value]| strata.card_env(&config(pairs), gpus);
        let card = |index: i64, total_mib: i64| json!({"index": index, "memoryTotalMiB": total_mib, "memoryFreeMiB": 2_000});
        let compact = [("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "32768")];
        let said = |count: &str| vec![("CARAVAN_STRATA_PARALLEL".to_string(), count.to_string())];
        assert_eq!(told(&compact, &[card(0, 24_576)]), said("16"));
        assert_eq!(told(&compact, &[card(0, 16_384)]), said("10"), "Strata's rule over a card of 16 GiB");
        let pinned = [("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "32768"), ("ENV", "CUDA_VISIBLE_DEVICES=1")];
        let two = [card(0, 16_384), card(1, 32_607)];
        assert_eq!(told(&pinned, &two), said("10"), "a start on card 1 holds what card 0 gives: Strata reads card 0");
        let reserved = strata.vram_reservation(&config(&pinned), &two).unwrap();
        assert_eq!(
            (reserved["device"].clone(), reserved["reserveMiB"].clone()),
            (json!(1), json!(14_202)),
            "on card 1, 10 requests"
        );
        let looped = [("MODEL_FILE", COMPACT), ("STRATA_CONTEXT", "32768"), ("STRATA_LOOP", "1")];
        assert_eq!(told(&looped, &[card(0, 24_576)]), said("1"), "Loop runs one request at a time");
        assert_eq!(told(&looped, &[card(1, 24_576)]), said("1"), "with Loop, whatever card");
        assert_eq!(told(&pinned, &[card(1, 32_607)]), [], "negative: no card 0 in the report, no count told");
        assert_eq!(strata.vram_reservation(&config(&pinned), &[card(1, 32_607)]), None, "negative: and no figure weighed");
        assert_eq!(told(&[MODEL], &[card(0, 24_576)]), [], "negative: a Flash-Next pack tells none");
    }

    /// Issue #530: a table of builds that says no figure of a build's card with Loop on is refused by its package, as one that says none
    /// without it (#546): no start of a build with Loop guesses its card.
    #[test]
    fn a_table_of_builds_that_says_no_figure_with_loop_is_refused() {
        let text = registry().get("strata").weights_table().unwrap();
        let mut table: Value = serde_json::from_str(text).unwrap();
        table["rows"][0]["vram_mib"][1].as_object_mut().unwrap().remove("loop_on");
        let without: &'static str = serde_json::to_string(&table).unwrap().leak();
        let read = |text: &'static str| StrataRunner::new(row()).unwrap().with_builds(Some(TableAsset::of(text).unwrap())).err();
        assert_eq!(
            read(without).map(|refusal| refusal.detail),
            Some("qwen4_files.json: compact: vram_mib must list rising windows with their MiB, Loop off and on".to_string())
        );
        assert!(read(text).is_none(), "negative: the table the package holds is read");
    }

    /// Issue #580: a table of builds that does not say Strata's rule of the requests, or the GiB of the experts of a build of its rows,
    /// is refused by its package: no start of a build guesses the requests it holds, nor the card they take.
    #[test]
    fn a_table_of_builds_that_says_no_rule_of_its_requests_is_refused() {
        let text = registry().get("strata").weights_table().unwrap();
        let read = |change: &dyn Fn(&mut Value)| {
            let mut table: Value = serde_json::from_str(text).unwrap();
            change(&mut table);
            let changed: &'static str = serde_json::to_string(&table).unwrap().leak();
            let runner = StrataRunner::new(row()).unwrap().with_builds(Some(TableAsset::of(changed).unwrap()));
            runner.err().map(|refusal| refusal.detail)
        };
        assert_eq!(
            read(&|table| drop(table.as_object_mut().unwrap().remove("slots"))),
            Some("qwen4_files.json: slots must say Strata's rule of the requests a build holds".to_string())
        );
        assert_eq!(
            read(&|table| drop(table["slots"]["experts_gib"].as_object_mut().unwrap().remove("Balanced"))),
            Some("qwen4_files.json: balanced: slots.experts_gib gives no GiB of Balanced".to_string())
        );
        assert_eq!(
            read(&|table| drop(table["rows"][0].as_object_mut().unwrap().remove("build"))),
            Some("qwen4_files.json: compact: build must name the build as Strata names it".to_string())
        );
        assert_eq!(read(&|_| ()), None, "negative: the table the package holds is read");
    }
}
