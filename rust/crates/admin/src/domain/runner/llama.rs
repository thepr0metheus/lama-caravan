//! `llama.cpp`'s own server, PrismML's fork of it, and a fork added by link (#322).

use super::{BuildFields, FileSizes, LazyTable, LlamaLayers, RunCards, Runner, RunnerRow};
use crate::config::args::OwnSwitches;
use crate::domain::aliases::{BuildRoles, RoleWriter};
use crate::domain::build_fields::{CompanionCards, Field};
use rules::{AliasRole, AppError, Coerce, CudaCards, KvCache, LlamaTree, PrismTree};
use serde_json::{Value, json};

/// What `llama.cpp` keeps in the machine's memory: the one rule both its own server and Prism's fork are weighed by. A start with a part of
/// its model there is a promise like any other runner's, and the scout holds the machine to it: two starts of one 70B each "fitted" in the
/// free memory, the machine swapped, and its own OOM killer took the scout with the second model still loading (issue #166, after #153).
pub struct LlamaRam;

impl LlamaRam {
    /// The bytes of a MiB.
    pub(super) const MIB: f64 = 1024.0 * 1024.0;

    /// What a start of this config promises to hold in the machine's memory, in the shape of `Runner::ram_reservation`; `None` when nothing
    /// is certain — no weights found, or a plan that puts every layer on cards with room for them.
    ///
    /// Two readings, and the bigger wins. What the plan says: `N_GPU_LAYERS` out of the block count the model's own header gives, plus the
    /// experts `--cpu-moe` and `--n-cpu-moe` keep in memory whatever layer they are in. And what cannot lie on the cards: `llama.cpp` fits
    /// the split by itself when `N_GPU_LAYERS` says auto, and then only the cards' free memory says what stays off them. `gpus` are the
    /// cards of the machine it starts on, `None` where no report was had.
    ///
    /// What the server grows beside its weights — its KV cache and its own buffers, and a draft model — is no part of this promise:
    /// the promise is what its weights ask, and the ledger that refuses other starts is a promise about weights. Those parts are
    /// weighed beside it, in the need the same start carries (`rules::MemoryNeed`, issue #189), and it is by the need that the scope
    /// the cell runs under is sized. `MMPROJ_FILE` is weighed by neither rule: it is small against the model.
    ///
    /// The model is weighed whole: every part of a model in parts (`wholeBytes` of `ModelHeader::of_whole`, #502), where the file of
    /// `MODEL_FILE` is only its first. What llama.cpp reads from the disk and keeps out of memory (`LazyTable`) is weighed by neither
    /// reading: it lies on no card and in no memory, and the start that maps it reads its rows from the disk as it works.
    pub fn promise(
        row: &RunnerRow,
        config: &BuildFields,
        sizes: &FileSizes,
        gpus: Option<&[Value]>,
        meta: &Value,
    ) -> Option<Value> {
        // absent-ok: a model this controller has not found has no weights to weigh: nothing is promised.
        let file = sizes.get(Field::MODEL_FILE.name()).copied().unwrap_or(0).max(0) as f64 / Self::MIB;
        let whole = file.max(Coerce::float_or_zero(meta.get("wholeBytes")) / Self::MIB);
        if whole <= 0.0 {
            return None;
        }
        let roles = BuildRoles::of(row, config).words();
        let lazy = LazyTable::mib(row, config, meta).min(whole);
        let weights = whole - lazy;
        let cards = CudaCards::of(config.as_map());
        if cards.is_cpu() {
            let why = Self::cpu_why(lazy);
            return Some(Self::of(weights, &why, "MODEL_FILE"));
        }
        let mut parts = Vec::new();
        let layers = LlamaLayers::of(config, &roles, meta);
        let mut mib = layers.planned(meta, weights, &mut parts);
        if let Some(free) = Self::free_mib(gpus, &cards) {
            // What cannot lie on the cards stays in memory whatever the plan says: with `N_GPU_LAYERS` on auto the server itself picks the split.
            let rest = (weights - free).max(0.0);
            if rest > mib {
                mib = rest;
                parts.push("what no card here can hold".to_string());
            }
        }
        if mib < 1.0 {
            // absent-ok: a plan with every layer on cards that have room for them keeps no weights in memory: nothing to promise, no scale to draw.
            return None;
        }
        Some(Self::of(mib, &parts.join(" + "), "N_GPU_LAYERS"))
    }

    /// What a start on the processor says of its weights: the model whole, less what llama.cpp reads from the disk.
    fn cpu_why(lazy: f64) -> String {
        if lazy > 0.0 {
            format!(
                "the model whole, its config names no card, but for the {:.1} GiB llama.cpp reads from the disk",
                lazy / 1024.0
            )
        } else {
            "the model whole, its config names no card".to_string()
        }
    }

    /// The promise a start carries.
    fn of(mib: f64, why: &str, lower: &str) -> Value {
        json!({"reserveMiB": mib.trunc() as i64, "who": "llama.cpp", "why": why, "lower": lower})
    }

    /// The MiB free on the cards this process sees; `None` where the machine said nothing, or said no card of no free memory.
    fn free_mib(gpus: Option<&[Value]>, cards: &CudaCards) -> Option<f64> {
        cards.seen(gpus?).iter().try_fold(0.0, |sum, gpu| Some(sum + gpu.get("memoryFreeMiB").and_then(Coerce::float)?))
    }
}

/// `llama.cpp`'s own server: the default, and the only one not on the command path: it has a launch renderer of its own. Its row is its
/// package's, `engines/llama-server/engine.toml` (#229); its arguments (`LlamaArgs`) and what it keeps in memory (`LlamaRam`) are built here
/// until the format reads a start line (#229) and a memory rule (#223).
pub struct LlamaServerRunner {
    row: RunnerRow,
}

impl LlamaServerRunner {
    /// The runner of the row its package says.
    pub(super) fn new(row: RunnerRow) -> Self {
        Self { row }
    }

    /// Whether the header of the model `file` takes another count of its loop, by the name such models go by.
    fn loops_any_number(file: &str) -> bool {
        file.to_ascii_lowercase().contains("varloop")
    }

    /// The cards the process may see. CPU mode hides them all: a CUDA build of `llama.cpp` still initializes the backend at `-ngl 0`, and ABORTS with "out of memory" when the card is full. A cell on the GPU hides the cards it did not pick, for the same reason.
    fn seen_cards(config: &BuildFields) -> Vec<(String, String)> {
        let mut env = vec![CudaCards::order()];
        let cards = CudaCards::of(config.as_map());
        let extra = (!cards.is_cpu()).then(|| CompanionCards::visible(config)).flatten();
        let visible = extra.map(|ids| ids.iter().map(u32::to_string).collect::<Vec<_>>().join(","));
        if let Some(seen) = visible.or_else(|| cards.visible()) {
            env.push(("CUDA_VISIBLE_DEVICES".to_string(), seen));
        }
        env
    }

    /// The config of a start on card `card` (issue #317): `DEVICE` names it, and the main card too where the settings say one — on one
    /// card the main card is that card (the role `primary-gpu`). None at `-ngl 0`: a start on the processor is on no card to move.
    fn moved(row: &RunnerRow, config: &BuildFields, card: u32) -> Option<BuildFields> {
        if CudaCards::of(config.as_map()).is_cpu() {
            return None;
        }
        let mut moved = config.clone();
        moved.put(Field::DEVICE, json!(format!("CUDA{card}")));
        if BuildRoles::of(row, config).word(AliasRole::PrimaryGpu).is_some() {
            // The main card is said, so the build has a place for it: the write cannot be refused.
            RoleWriter::of(row, &mut moved).set(AliasRole::PrimaryGpu, Some(&card.to_string())).ok()?;
        }
        Some(moved)
    }

    /// The cards a start lands on (issue #301): none at `-ngl 0`; the cards `DEVICE` names; every card the process sees where it names
    /// none — `llama.cpp` splits a model over all of them; unsaid where `DEVICE` says something that is no list of CUDA cards.
    fn placed(config: &BuildFields) -> RunCards {
        if CudaCards::of(config.as_map()).is_cpu() {
            return RunCards::Processor;
        }
        let device = config.word(Field::DEVICE);
        if device.is_empty() {
            return RunCards::Every;
        }
        // absent-ok: a build with no role values uses the server's default split.
        let roles = rules::RoleWords::laid(config.as_map()).unwrap_or_default();
        CompanionCards::model(config, &roles)
            .map_or(RunCards::Unsaid, |cards| RunCards::Named(CompanionCards::with_draft(config, cards)))
    }
}

impl Runner for LlamaServerRunner {
    fn pass_choices(&self, file: &str, line: &str) -> &'static [u32] {
        if Self::loops_any_number(file) { super::LayerPasses::VARIABLE } else { super::LayerPasses::choices(line) }
    }

    fn pass_words(&self, file: &str, architecture: &str, passes: u32) -> Option<String> {
        (Self::loops_any_number(file) && !architecture.is_empty()).then(|| super::LayerPasses::key_words(architecture, passes))
    }

    fn split_modes(&self, version: Option<&str>) -> &'static [&'static str] {
        if matches!(version, Some("v1.1.0" | "v1.1.1" | "b12854")) { &["layer", "row", "tensor"] } else { &[] }
    }

    fn row(&self) -> &RunnerRow {
        &self.row
    }

    fn server_binary(&self, llama_home: &str) -> Option<String> {
        Some(LlamaTree::server(llama_home))
    }

    /// What a start of llama.cpp's own server cannot run with, refused before the scout is asked. A file is not refused by the words of
    /// its name (#720): a model of PrismML's tensor types tried here fails its load, and the memory of the failed loads says so (#155).
    fn preflight_start(&self, config: &BuildFields, _model: &str) -> Result<(), AppError> {
        let roles = BuildRoles::of(self.row(), config);
        let words = roles.words();
        if words.on(AliasRole::AllExpertsInRam) && words.number(AliasRole::ExpertLayersInRam).is_some_and(|layers| layers > 0.) {
            return Err(AppError::new(format!(
                "{} and {} both place experts in RAM. Choose all experts or a layer count.",
                roles.said_as(AliasRole::AllExpertsInRam),
                roles.said_as(AliasRole::ExpertLayersInRam)
            )));
        }
        // A cell saved with a quantized V cache and flash attention off crashed four times and gave up, with the last line of the log on its card: the refusal names the cause instead.
        KvCache::check(&words)
    }

    fn launch_env(&self, config: &BuildFields) -> Vec<(String, String)> {
        self.cards_env(config)
    }

    fn cards_env(&self, config: &BuildFields) -> Vec<(String, String)> {
        Self::seen_cards(config)
    }

    fn cards(&self, config: &BuildFields) -> RunCards {
        Self::placed(config)
    }

    fn on_card(&self, config: &BuildFields, card: u32) -> Option<BuildFields> {
        Self::moved(self.row(), config, card)
    }
}

/// PrismML's fork, with its own binary and matching ggml libraries. Its row is its package's, engines/prism (#229): llama.cpp's arguments,
/// files and talk under its own name. Its expert placement carrier remains the numeric layer count.
pub struct PrismRunner {
    /// The controller's home: the path is a preview: the scout records the immutable installed release path.
    home: String,
    row: RunnerRow,
}

impl PrismRunner {
    /// The fork of the controller's `home`, of the row its package says.
    pub(super) fn new(home: String, row: RunnerRow) -> Self {
        Self { home, row }
    }

    fn folder(&self) -> String {
        format!("{}/.local/share/caravan/prismml/current", self.home.trim_end_matches('/'))
    }
}

impl Runner for PrismRunner {
    fn split_modes(&self, version: Option<&str>) -> &'static [&'static str] {
        if matches!(version.and_then(|v| v.strip_prefix(self.row.id)), Some("-b10743-adfffbe" | "-b12232-f702476")) {
            &["layer", "row", "tensor"]
        } else {
            &[]
        }
    }

    fn row(&self) -> &RunnerRow {
        &self.row
    }

    /// Preview only: the scout records the immutable installed release path.
    fn server_binary(&self, _llama_home: &str) -> Option<String> {
        Some(format!("{}/{}", self.folder(), PrismTree::SERVER))
    }

    fn preflight_start(&self, config: &BuildFields, model: &str) -> Result<(), AppError> {
        if model.is_empty() && self.model_ref(config).is_empty() {
            return Err(AppError::new("PrismML cell has no model — configure it first"));
        }
        KvCache::check(&BuildRoles::of(self.row(), config).words())
    }

    /// The same server as `llama.cpp`'s own, placed by the same fields.
    fn cards(&self, config: &BuildFields) -> RunCards {
        LlamaServerRunner::placed(config)
    }

    fn on_card(&self, config: &BuildFields, card: u32) -> Option<BuildFields> {
        LlamaServerRunner::moved(self.row(), config, card)
    }

    fn cards_env(&self, config: &BuildFields) -> Vec<(String, String)> {
        LlamaServerRunner::seen_cards(config)
    }

    fn launch_env(&self, config: &BuildFields) -> Vec<(String, String)> {
        let mut env = self.cards_env(config);
        let folder = self.folder();
        env.push(("LD_LIBRARY_PATH".to_string(), folder.clone()));
        env.push(("DYLD_LIBRARY_PATH".to_string(), folder));
        env
    }
}

/// A fork of `llama.cpp` added by link (#322): a package no runner of the program serves, whose cells are configured as llama.cpp's
/// (`cell.llama_config`) and whose version folder is a llama.cpp tree — its server at `build/bin/llama-server`, where `cmake` builds it in
/// a fork that keeps the layout (`LlamaTree`). Its row is its package's; its arguments, the cards it lands on and the memory it keeps are
/// llama.cpp's own (`LlamaServerRunner`, `LlamaRam`). It runs only from a version of its package: no build of before exists for it, and a
/// scout that knows only llama.cpp's and PrismML's servers is refused by the row's floor (`RUNS_FORKS`).
pub struct LlamaForkRunner {
    row: RunnerRow,
}

impl LlamaForkRunner {
    /// The scout that runs a fork's server from the version folder a start names: an older one answers «unknown native runner».
    pub const RUNS_FORKS: (u32, u32, u32) = (2, 66, 0);

    /// The fork of `row`, its package's, held to the scout that runs it — or to a later one, where its package asks for one —, and started
    /// as llama.cpp's own server is: by its arguments, on no command line, whatever the package left unsaid of that.
    pub fn new(mut row: RunnerRow) -> Self {
        row.min_scout = Some(row.min_scout.map_or(Self::RUNS_FORKS, |said| said.max(Self::RUNS_FORKS)));
        row.command_path = false;
        Self { row }
    }
}

impl RunnerRow {
    /// This fork logs the diverging parts of the prompt and cache even without verbose flags.
    pub(super) fn prints_prompts(id: &str) -> bool {
        Self::ik_fork(&id.trim().to_ascii_lowercase())
    }

    fn ik_fork(id: &str) -> bool {
        matches!(id, "ik_llama.cpp" | "ik-llama" | "ik_llama_cpp" | "ik-llama-cpp")
    }
}

impl Runner for LlamaForkRunner {
    fn split_modes(&self, version: Option<&str>) -> &'static [&'static str] {
        if version == Some("t0002") && RunnerRow::ik_fork(self.row.id) { &["layer", "row"] } else { &[] }
    }

    fn row(&self) -> &RunnerRow {
        &self.row
    }

    /// The server as a preview names it: of the version folder the start exports, which the start decides.
    fn server_binary(&self, _llama_home: &str) -> Option<String> {
        Some(LlamaTree::server("$CARAVAN_ENGINE_HOME"))
    }

    /// A linked fork may not support the native runners’ implicit switches (#324).
    fn own_switches(&self) -> OwnSwitches {
        OwnSwitches::Named(Vec::new())
    }

    fn preflight_start(&self, config: &BuildFields, model: &str) -> Result<(), AppError> {
        if model.is_empty() && self.model_ref(config).is_empty() {
            return Err(AppError::new(format!("{} cell has no model — configure it first", self.row.id)));
        }
        KvCache::check(&BuildRoles::of(self.row(), config).words())
    }

    fn launch_env(&self, config: &BuildFields) -> Vec<(String, String)> {
        self.cards_env(config)
    }

    fn cards_env(&self, config: &BuildFields) -> Vec<(String, String)> {
        LlamaServerRunner::seen_cards(config)
    }

    fn cards(&self, config: &BuildFields) -> RunCards {
        LlamaServerRunner::placed(config)
    }

    fn on_card(&self, config: &BuildFields, card: u32) -> Option<BuildFields> {
        LlamaServerRunner::moved(self.row(), config, card)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A model of 40 GiB.
    const GIB: i64 = 1024;

    #[test]
    fn nomination_logs_classify_every_logging_option_in_the_help() {
        use crate::domain::runner::CheckLog;
        let help = include_str!("../../../../../../contract/llama-server-help.txt");
        let harmless = [
            "--log-disable",
            "--log-jsonl",
            "--no-log-jsonl",
            "--log-colors",
            "--log-prefix",
            "--no-log-prefix",
            "--log-timestamps",
            "--no-log-timestamps",
        ];
        let mut flags = Vec::new();
        for line in help.lines() {
            if line.starts_with('-') {
                flags = line.split_whitespace().take_while(|w| w.starts_with('-')).map(|w| w.trim_end_matches(',')).collect();
            }
            if line
                .to_ascii_lowercase()
                .split(|c: char| !c.is_ascii_alphabetic())
                .any(|w| matches!(w, "log" | "logging" | "logs"))
            {
                for flag in &flags {
                    assert!(harmless.contains(flag) || CheckLog::read(flag, false) != CheckLog::Ordinary, "{flag}");
                }
            }
        }
    }

    #[test]
    fn nomination_logs_follow_the_effective_command_and_the_fork() {
        use crate::domain::runner::CheckLog;
        let registry = registry();
        let ordinary = registry.get("example-runner");
        assert_eq!(registry.get("ik-llama-cpp").check_log("ik-llama-cpp", "serve"), CheckLog::Quiet);
        assert_eq!(registry.get("ik-llama").check_log("ik-llama", "serve"), CheckLog::Quiet, "a custom launch without a package");
        for word in [
            "-v",
            "-lv 5",
            "--verbosity=5",
            "--log-verbose",
            "--verbose",
            "--log-verbosity 3",
            "--log-verbosity=4",
            "--enable-log-requests",
            "--enable-log-outputs",
        ] {
            assert_eq!(ordinary.check_log("example-runner", &format!("serve {word}")), CheckLog::Quiet, "{word}");
        }
        for line in ["serve --name 'mentions --verbose'", "serve --log-format json", "--verbose-prompted", ""] {
            assert_eq!(ordinary.check_log("example-runner", line), CheckLog::Ordinary, "{line}");
        }
        for word in [
            "--log-prompts-dir=/tmp/a",
            "--log-file /tmp/a",
            "--log-file='a b'",
            "--logfile=x",
            "--log_dir x",
            "-ld x",
            "--logdir x",
            "--log-path x",
        ] {
            assert_eq!(ordinary.check_log("example-runner", &format!("serve --verbose {word}")), CheckLog::OwnFile, "{word}");
        }
        let env = json!({"ENV":"DEVICE=0,LLAMA_ARG_LOG_VERBOSITY = 5"});
        let file = json!({"ENV":"LLAMA_ARG_LOG_FILE=/tmp/example\nLLAMA_ARG_LOG_VERBOSITY=5"});
        assert_eq!(CheckLog::Ordinary.with_env(&BuildFields::of_value(&env)), CheckLog::Quiet);
        assert_eq!(CheckLog::Quiet.with_env(&BuildFields::of_value(&file)), CheckLog::OwnFile);
        assert_eq!(CheckLog::OwnFile.with_env(&BuildFields::of_value(&env)), CheckLog::OwnFile);
        let fork = LlamaForkRunner::new(RunnerRow { id: "ik-llama", ..RunnerRow::BASE });
        assert_eq!(fork.check_log("ik-llama", "--log-disable"), CheckLog::Quiet);
        assert_eq!(fork.check_log("ik-llama", "--log-file=x"), CheckLog::OwnFile);
        assert_eq!(LlamaForkRunner::new(RunnerRow::BASE).check_log("example-runner", ""), CheckLog::Ordinary);
    }

    #[test]
    fn nominations_take_passes_from_the_launch_line() {
        let runners = registry();
        let custom = runners.get("example-runner");
        for (line, expected) in [
            ("--loop-passes 3", Some(3)),
            ("--loop-passes 1", Some(0)),
            ("--override-kv x.loop.count=int:1", Some(0)),
            ("--loop-passes '4'", Some(4)),
            ("--loop-passes '4", None),
            ("--value 'x --loop-passes 4 y'", Some(0)),
            ("--override-kv x.loop.count=int:4", Some(4)),
            ("--loop-passes bad", None),
            ("--loop-passes", None),
            ("--loop-passes 2 --loop-passes 4", Some(4)),
            ("", Some(0)),
        ] {
            assert_eq!(custom.passes(&BuildFields::new(), line), expected);
        }
        assert!(custom.pass_choices("Blue", "").is_empty());
        assert_eq!(custom.pass_choices("Blue", "--loop-passes=2"), &[2, 3, 4]);
        assert_eq!(custom.pass_choices("Blue", "--override-kv x.loop.count=int:2"), &[2, 3, 4, 5, 6]);
        assert_eq!(runners.get("llama-server").pass_choices("Blue-VarLoop", ""), &[2, 3, 4, 5, 6]);
    }

    fn config(pairs: &[(&str, &str)]) -> BuildFields {
        let fields = pairs.iter().map(|(key, value)| ((*key).to_string(), json!(value))).collect();
        crate::domain::aliases::BuildRoles::before(registry().get("llama-server").row(), &fields)
    }

    /// The caravan's engines, as a start reads them.
    fn registry() -> crate::domain::runner::RunnerRegistry {
        let defaults = crate::domain::runner::RunnerDefaults { models_dir: "/m".into(), home: "/h".into() };
        crate::domain::runner::RunnerRegistry::new(&defaults).unwrap()
    }

    #[test]
    fn an_unsplit_model_holds_the_main_card_and_keeps_the_same_device_list() {
        let registry = registry();
        let runner = registry.get("llama-server");
        let read = |mode: &str, main: &str| {
            let mut fields = BuildFields::new();
            fields.put(Field::DEVICE, json!("CUDA3,CUDA1"));
            fields.put_named(rules::RoleWords::KEY, json!({"gpu-split-mode":mode,"primary-gpu":main}));
            fields
        };
        let split = read("row", "1");
        for (mode, main, cards) in [
            ("none", "", vec![3]),
            ("none", "1", vec![1]),
            ("none", "3", vec![3]),
            ("row", "1", vec![3, 1]),
            ("layer", "3", vec![3, 1]),
            ("", "", vec![3, 1]),
        ] {
            let fields = read(mode, main);
            assert_eq!(runner.cards(&fields), RunCards::Named(cards), "{mode} {main}");
            assert_eq!(runner.launch_env(&fields), runner.launch_env(&split));
        }
        let mut companion = read("none", "1");
        companion.put(CompanionCards::KEY, json!({"draft":3}));
        assert_eq!(runner.cards(&companion), RunCards::Named(vec![1, 3]));
    }

    /// What llama.cpp's start of `config` leaves on the disk of `meta`'s table (`LazyTable::mib`).
    fn lazy(config: &BuildFields, meta: &Value) -> f64 {
        LazyTable::mib(registry().get("llama-server").row(), config, meta)
    }

    fn sizes(gib: i64) -> FileSizes {
        [("MODEL_FILE".to_string(), gib * GIB * 1024 * 1024)].into_iter().collect()
    }

    fn card(index: i64, free: &str) -> Value {
        json!({"index": index, "memoryFreeMiB": free})
    }

    /// Asks the rule of a model of `gib` GiB and answers the part `name` of what it promised, "" where it promised nothing.
    fn part(config: &BuildFields, sizes: &FileSizes, gpus: Option<&[Value]>, meta: &Value, name: &str) -> String {
        let said = LlamaRam::promise(registry().get("llama-server").row(), config, sizes, gpus, meta);
        Coerce::text(said.as_ref().and_then(|said| said.get(name)))
    }

    /// The MiB a start promises, or "" when the rule promises nothing.
    fn promised(config: BuildFields, meta: Value, gpus: Option<&[Value]>, gib: i64) -> String {
        part(&config, &sizes(gib), gpus, &meta, "reserveMiB")
    }

    #[test]
    fn a_model_the_machine_has_no_card_for_is_promised_whole() {
        // `-ngl 0`: nothing goes to a card, so every byte of it is the machine's memory to hold (issue #166: the start of Hermes-4-70B
        // with ~25 GiB in RAM was weighed as nothing, and systemd-oomd killed the scout with the second one still loading).
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "0")]), json!({}), None, 40), "40960");
        assert_eq!(
            part(&config(&[("N_GPU_LAYERS", "0")]), &sizes(40), None, &json!({}), "why"),
            "the model whole, its config names no card",
            "the refusal says which part, in the field the operator can change"
        );
    }

    #[test]
    fn the_layers_the_server_leaves_on_the_host_are_promised_by_their_share() {
        // 20 of 40 blocks stay here: llama.cpp loads them through the page cache, and a model that stays is read as resident.
        assert_eq!(
            promised(config(&[("N_GPU_LAYERS", "20")]), json!({"blockCount": 40}), Some(&[card(0, "200000")]), 40),
            "20480"
        );
        // Asked without a machine, a fixed `-ngl` needs no report of one: the figure is the runner's, never a guess of the page (issue #144),
        // and it is the number a start carries.
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "20")]), json!({"blockCount": 40}), None, 40), "20480");
        // A split of the cards: CUDA1 alone, and its free memory alone is what the model may lie on.
        assert_eq!(
            promised(
                config(&[("N_GPU_LAYERS", "auto"), ("DEVICE", "CUDA1")]),
                json!({}),
                Some(&[card(0, "200000"), card(1, "20000")]),
                40
            ),
            "20960",
            "the card the cell does not pick is not its room"
        );
    }

    #[test]
    fn what_cannot_lie_on_the_cards_is_promised_whatever_the_plan_says() {
        // `N_GPU_LAYERS` on auto is the server's own fit: only the cards' free memory says what stays off them.
        let gpus = [card(0, "20000")];
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "auto")]), json!({"blockCount": 40}), Some(&gpus), 40), "20960");
        assert_eq!(promised(config(&[]), json!({}), Some(&gpus), 40), "20960", "the field left empty is auto as well");
        // Two cards the cell sees: their room adds up, and what the model is bigger than it stays here.
        assert_eq!(
            promised(config(&[("N_GPU_LAYERS", "auto")]), json!({}), Some(&[card(0, "20000"), card(1, "20000")]), 40),
            "960",
            "960 MiB more than the two cards have: that much is the machine's memory to hold"
        );
        assert_eq!(
            promised(config(&[("N_GPU_LAYERS", "auto")]), json!({}), Some(&[card(0, "30000"), card(1, "30000")]), 40),
            "",
            "room on both cards for the whole model: the fit leaves nothing here, and no scale is drawn of nothing"
        );
    }

    #[test]
    fn residual_full_count_fallback_needs_all_blocks_and_no_measurement() {
        let blind = json!({"blockCount":48, "expertCount":128});
        let configured = |count| config(&[("N_GPU_LAYERS", "999"), ("N_CPU_MOE", count)]);
        for count in ["-1", "0", "47"] {
            assert_eq!(promised(configured(count), blind.clone(), None, 12), "");
        }
        assert_eq!(promised(configured("48"), json!({}), None, 12), "");
        assert_eq!(promised(configured("48"), json!({"blockCount":48,"expertCount":0}), None, 12), "");
        assert_eq!(promised(configured("48"), json!({"blockCount":48,"partSizes":{"expert-layers-in-ram":0}}), None, 12), "");
        for count in ["48", "49"] {
            assert_eq!(promised(configured(count), blind.clone(), None, 12), "12288");
        }
    }

    #[test]
    fn experts_the_server_keeps_on_the_host_are_promised_whatever_layer_they_sit_in() {
        // 30 GiB of the model is expert weights, distributed across 40 blocks.
        let meta = json!({"blockCount": 40, "partSizes":{"expert-layers-in-ram":30i64 * 1024 * 1024 * 1024}, "expertCount": 128});
        let gpus = [card(0, "200000")];
        // Half the dense weights and the experts of the first 32 of 40 blocks: 5 GiB + 24 GiB.
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "20"), ("N_CPU_MOE", "32")]), meta.clone(), Some(&gpus), 40), "29696");
        // `--cpu-moe`: every expert here, whatever layer it sits in.
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "20"), ("CPU_MOE", "1")]), meta.clone(), Some(&gpus), 40), "35840");
        // A MoE the header never counted the experts of: this field alone says what it is, and most of it lives on the host.
        let blind = json!({"blockCount": 40});
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "20"), ("CPU_MOE", "1")]), blind, Some(&gpus), 40), "40960");
        // Negative: a switch the operator turned off is off — "0" is no consent, whatever a non-empty word might read as.
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "20"), ("CPU_MOE", "0")]), meta.clone(), Some(&gpus), 40), "20480");
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "20"), ("N_CPU_MOE", "0")]), meta, Some(&gpus), 40), "20480");
    }

    #[test]
    fn a_start_the_rule_cannot_weigh_promises_nothing() {
        // Every layer on cards with room for them: the server keeps no weights in the machine's memory, and a promise of 0 would
        // draw a scale of 0 on the form.
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "40")]), json!({"blockCount": 40}), Some(&[card(0, "200000")]), 40), "");
        // Auto, and cards with room: nothing is certain, and a guessed promise is worse than none.
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "auto")]), json!({"blockCount": 40}), Some(&[card(0, "200000")]), 40), "");
        // No weights found: nothing to weigh.
        assert_eq!(
            LlamaRam::promise(
                registry().get("llama-server").row(),
                &config(&[("N_GPU_LAYERS", "0")]),
                &BTreeMap::new(),
                None,
                &json!({})
            )
            .map(|said| said.to_string()),
            None
        );
        // A card that says no free memory is no room known either way.
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "auto")]), json!({"blockCount": 40}), Some(&[card(0, "[N/A]")]), 40), "");
    }

    /// Issue #229: PrismML's package copies llama.cpp's arguments — its files, talk, server, cell and every meaning of /params — because the
    /// format has no field for a fork that reads another package's: the copy is held to llama.cpp's here, field for field, but for the
    /// fork's own name and words, its expert carrier, and the three meanings of where parts of a model lie, whose flags its pinned release
    /// does not know (#503).
    #[test]
    fn prism_s_row_differs_by_identity_and_its_numeric_expert_carrier() {
        let defaults = crate::domain::runner::RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() };
        let registry = crate::domain::runner::RunnerRegistry::new(&defaults).unwrap();
        let fields = |id: &str| {
            let mut said = registry.get(id).row().every_field();
            for name in ["id", "icon", "label_key", "benefits_key", "minus_key"] {
                said.as_object_mut().unwrap().remove(name);
            }
            let table = crate::domain::aliases::ready::ReadyAliasesTable::get().unwrap();
            for role in ["all-experts-in-ram", "lazy-mode", "moe-cache-mib", "moe-cache-cpu-share"] {
                assert_eq!(table.by_key(role).unwrap().engine_commands.contains_key(id), id == "llama-server", "{role}");
            }
            said
        };
        assert_eq!(fields("prism"), fields("llama-server"), "engines/prism/engine.toml reads llama.cpp's arguments");
        assert_eq!(registry.get("prism").row().label_key, "runnerPrism");
    }

    /// Issue #502: what llama.cpp leaves on the disk is its table of n-grams, read lazily by `auto` only over 4 GiB, and only from a map.
    #[test]
    fn llama_cpp_leaves_on_the_disk_a_big_table_of_an_architecture_that_reads_it_lazily_from_a_map() {
        let gib = 1024.0 * 1024.0 * 1024.0;
        let meta = |table: f64| json!({"architecture": "gemma4", "partSizes":{"lazy-mode":table * gib}});
        assert_eq!(lazy(&config(&[]), &meta(5.0)), 5120.0, "over 4 GiB, mapped by the server's own auto");
        assert_eq!(lazy(&config(&[("LOAD_MODE", "mmap")]), &meta(5.0)), 5120.0);
        assert_eq!(lazy(&config(&[]), &meta(3.0)), 0.0, "negative: `auto` keeps a smaller table in memory");
        assert_eq!(lazy(&config(&[("EXTRA_ARGS", "--lazy-mode on")]), &meta(3.0)), 3072.0, "unless it is told `on`");
        for mode in ["none", "dio", "mlock", "mmap+mlock"] {
            assert_eq!(lazy(&config(&[("LOAD_MODE", mode)]), &meta(5.0)), 0.0, "negative: {mode} reads it whole");
        }
        let other = json!({"architecture": "llama", "partSizes":{"lazy-mode":5.0 * gib}});
        assert_eq!(lazy(&config(&[]), &other), 0.0, "negative: an architecture that does not read it lazily");
        assert_eq!(lazy(&config(&[]), &json!({"architecture": "gemma4"})), 0.0, "negative: no table, nothing on the disk");
    }

    /// Issue #503: the word of `--lazy-mode` is the start line's. The builder says the field `LAZY_MODE` first (its pairs) and the cell's
    /// own words after it, and the server keeps the last of two: the field alone turns reading from the disk on and off, and a word of
    /// EXTRA_ARGS leads where both speak, as it leads in the line. The rule reads the word the line writes, for every case below.
    #[test]
    fn the_field_says_the_lazy_mode_and_the_cells_own_words_after_it_lead() {
        struct NoHeaders;
        impl crate::config::args::ModelHeaders for NoHeaders {
            fn model_header(&self, _config: &BuildFields, _path: &str) -> Value {
                json!({})
            }
        }
        let gib = 1024.0 * 1024.0 * 1024.0;
        let meta = |table: f64| json!({"architecture": "qwen4exp", "partSizes":{"lazy-mode":table * gib}});
        let small = config(&[("LAZY_MODE", "on")]);
        assert_eq!(lazy(&small, &meta(3.0)), 3072.0, "the field leaves on the disk what `auto` keeps in memory");
        let big = config(&[("LAZY_MODE", "off")]);
        assert_eq!(lazy(&big, &meta(5.0)), 0.0, "negative: the field keeps in memory what `auto` leaves on the disk");
        assert_eq!(lazy(&config(&[("LAZY_MODE", "auto")]), &meta(5.0)), 5120.0, "the server's own word, said");
        let led = config(&[("LAZY_MODE", "off"), ("EXTRA_ARGS", "--lazy-mode on")]);
        assert_eq!(lazy(&led, &meta(3.0)), 3072.0, "the field turns it off, the cell's own words turn it on, and they lead");
        let spelled = config(&[("LAZY_MODE", "on"), ("EXTRA_ARGS", "-lzm=off")]);
        assert_eq!(lazy(&spelled, &meta(5.0)), 0.0, "in the short spelling too");
        // The promise follows the word: a model of 30 GiB with a table of 10 GiB on a card with 24 GiB free fits the card once the table
        // stays on the disk, and the field that keeps the table in memory brings back the 6 GiB no card here can hold.
        let card = [card(0, "24576")];
        let table = meta(10.0);
        assert_eq!(promised(config(&[]), table.clone(), Some(&card), 30), "", "the server's own auto: nothing in memory");
        assert_eq!(
            promised(config(&[("LAZY_MODE", "off")]), table.clone(), Some(&card), 30),
            "6144",
            "the field keeps the table"
        );
        let back = config(&[("LAZY_MODE", "off"), ("EXTRA_ARGS", "--lazy-mode on")]);
        assert_eq!(promised(back, table, Some(&card), 30), "", "the cell's own words lead, and the table stays on the disk");
        // The order the rule reads is the builder's own: the last word of `--lazy-mode` in the line is the word the rule weighs by.
        let paths = crate::config::args::ArgPaths { model: "model.gguf", ..crate::config::args::ArgPaths::default() };
        for said in [small, big, led, spelled, config(&[]), config(&[("EXTRA_ARGS", "--lazy-mode=on")])] {
            let words = crate::config::args::LlamaArgs::build(&said, &paths, &NoHeaders);
            let mut last = None;
            for (at, word) in words.iter().enumerate() {
                if let Some((_, value)) = word.split_once('=').filter(|(flag, _)| LazyTable::FLAGS.contains(flag)) {
                    last = Some(value.to_string());
                } else if LazyTable::FLAGS.contains(&word.as_str()) {
                    last = words.get(at + 1).cloned();
                }
            }
            let registry = registry();
            let roles = BuildRoles::of(registry.get("llama-server").row(), &said);
            assert_eq!(LazyTable::asked(&roles, &said).0, last, "{said:?}: {words:?}");
        }
    }

    #[test]
    fn a_whole_machine_of_no_card_promises_the_model_whole() {
        // The report says nothing of cards at all: a CPU box, and every byte of the model is its memory.
        assert_eq!(promised(config(&[("N_GPU_LAYERS", "auto")]), json!({}), Some(&[]), 40), "40960");
    }

    /// Issue #720: llama.cpp's own server is no longer refused a file by the words of its name — a model with PrismML's tensor types
    /// tried on it fails its load, and the memory of the failed loads says so (#155). What a start cannot run with is still refused
    /// before the scout is asked: a quantized V cache with flash attention off is no guess at a file.
    #[test]
    fn a_name_of_prismml_s_tensor_types_is_no_refusal_of_llama_cpp_s_server() {
        let registry = registry();
        let runner = registry.get("llama-server");
        for model in ["Bonsai/prism-ml/PQ2_0/Bonsai-8B-PQ2_0.gguf", "Bonsai/prism-ml/PTQ1_0/bonsai-ptq1_0.gguf"] {
            let fields = config(&[("MODEL_FILE", model)]);
            assert!(runner.preflight_start(&fields, model).is_ok(), "{model}: the file the start names is no refusal");
            assert!(runner.preflight_start(&fields, "").is_ok(), "{model}: nor the file the build names");
        }
        let field = |role| crate::domain::aliases::BuildRoles::field_of(runner.row(), role).unwrap();
        let off = [(field(AliasRole::FlashAttention), "0"), (field(AliasRole::KvCache), "q8_0")];
        let kept = config(&[("MODEL_FILE", "Bonsai/prism-ml/PQ2_0/Bonsai-8B-PQ2_0.gguf"), off[0], off[1]]);
        let refused = runner.preflight_start(&kept, "").unwrap_err();
        assert!(refused.message.contains("needs flash attention"), "negative: the cache's refusal stands: {}", refused.message);
    }
}
