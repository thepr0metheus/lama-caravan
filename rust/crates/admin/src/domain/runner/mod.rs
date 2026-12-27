//! A runner as an object, not as a string everything else compares against. A "runner" is the launch flavour of a cell. One object per runner, the questions are methods on it, and a runner that does not answer a question takes the default's answer. `RunnerRegistry` is the only list, and everything else reads it. What the browser receives is `registry_json`, the dicts in the same order.

mod basalt;
mod engines;
use super::model_architecture::ModelArchitecture;
use crate::domain::build_fields::Field;
mod launcher;
mod line_texts;
mod linked;
/// A fork of llama.cpp added by link, by a neutral name (#322): the package text the crate's tests add.
#[cfg(test)]
pub(crate) use linked::tests::FORK as LINKED_FORK;
/// A package added by link that says its start line, by a neutral name (#398): the package text the crate's tests add.
#[cfg(test)]
pub(crate) use linked::tests::SERVE as LINKED_SERVE;
/// The same fork with a projector among its files, and a fork held by a controller of the tests as one added by link (#758).
#[cfg(test)]
pub(crate) use linked::tests::{hold_fork, seeing_fork};
pub use linked::{LinkedPackage, LinkedPackages};
mod llama;
mod llama_expert_layers;
mod llama_layers;
mod llama_lazy_table;
mod llama_projector;
mod memory_inputs;
mod memory_plan;
pub use memory_plan::{CardShare, MemoryPlan, MemoryRule, RamOffload, VramReserve};
mod model_give;
pub use model_give::{HubCache, ModelGive};
mod package;
pub(crate) use package::TableAsset;
pub use package::{
    GitAddress, LinkRules, LinkSeen, NewerVersion, OwnWords, PackageAssets, PackageFacts, PackageRefusal, PackageShelf,
};
mod package_runner;
pub use package_runner::PackageRunner;
mod check_log;
pub use check_log::CheckLog;
pub(crate) use check_log::CheckRun;
mod passes;
mod thinking;
pub(crate) use passes::{LayerPasses, OtherPasses, PassEngines};
pub(crate) use thinking::Thinking;
mod pinned_card;
pub use pinned_card::PinnedCard;
mod row_fields;
mod row_json;
mod run_cards;
pub use run_cards::{CardsBy, CardsField, ParallelCards, RunCards};
mod specs;
mod spoken;
mod start_line;
mod strata;
mod strata_ds;
mod vllm;

pub use llama::{LlamaServerRunner, PrismRunner};
pub(crate) use llama_expert_layers::ExpertLayers;
pub(crate) use llama_layers::LlamaLayers;
pub(crate) use llama_lazy_table::LazyTable;
pub(crate) use llama_projector::Projector;
pub use specs::{FieldsLine, FolderRule, LauncherSpec, LiveSpec, PageName, PageSpec, StartGroup, StartSpec, TalkSpec};
pub use strata::StrataRunner;
use strata_ds::STRATA_RESERVED_FLAGS;
pub use vllm::VllmRunner;

use crate::config::args::{LlamaServicePart, OwnSwitches};
use crate::config::builder::FileSizes;
use crate::config::shell::ShellSplit;
use crate::domain::aliases::{BuildRoles, LauncherDefault, OwnPlace, OwnRun, ServiceText, ZeroWindow};
use crate::domain::build_fields::BuildFields;
use rules::model_table::{ModelTable, TableModel};
use rules::{AliasRole, AppError, Coerce, EnginePlan, WeightFormats};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// What a runner is: the registry's row.
#[derive(Debug, Clone, Copy)]
pub struct RunnerRow {
    /// What the config's RUNNER field holds.
    pub id: &'static str,
    /// Its icon.
    pub icon: &'static str,
    /// The word of its name.
    pub label_key: &'static str,
    /// The word of what it is good for.
    pub benefits_key: &'static str,
    /// The word of what it costs.
    pub minus_key: &'static str,
    /// The word of why the tab is greyed when the picked model is another kind.
    pub needs_key: &'static str,
    /// The word of the engine's own description, said where the owner's note on it stands until he writes one (issue #143).
    pub note_key: &'static str,
    /// The KIND of artifact this runner can launch.
    pub artifacts: &'static [&'static str],
    /// The older, extension-only version of the same idea, kept because a browser holding cached JS still reads it.
    pub formats: &'static [&'static str],
    /// The health path as the registry advertises it.
    pub health: &'static str,
    /// Its API.
    pub api: &'static str,
    /// When a cell of this runner cannot run on the CPU.
    pub gpu_only: bool,
    /// When its engine computes on the processor alone (`devices.cpu_only`, #414). The format refuses it beside `gpu_only`, `one_card`,
    /// `auto_device` and the way its cards are picked.
    pub cpu_only: bool,
    /// When a cell runs on ONE card, the one its ENV pins.
    pub one_card: bool,
    /// When the cell picks its device itself while nothing pins one.
    pub auto_device: bool,
    /// How the package picks the cards of a start (`devices.cards_by`): named in a field of the placement (#410), or counted by the
    /// field of its tensor parallel (#411); none: they land as its runner's rule says.
    pub cards_by: Option<CardsBy>,
    /// Per-quant hardware gates.
    pub format_requirements: &'static [(&'static str, f64)],
    /// Where in the config this runner keeps its model.
    pub model_field: Option<&'static str>,
    /// The file of its package's folder that holds its table of models (`models.table`, #437): the words its model field takes and
    /// the folder of the library each reads. None for a runner whose model is a file or a folder of the library, or a word of its own.
    pub model_table: Option<&'static str>,
    /// That table, read with the row from the catalog's files (`PackageShelf::with_files`); none for a row read without them.
    pub(crate) table: Option<TableAsset>,
    /// The closed set of values its model's field takes (`models.choices`, #397), the first the field's when it is empty: the engines of
    /// the voice clone. Empty: the field takes a model of the library, or a word of its own.
    pub model_choices: &'static [&'static str],
    /// How the shared model picker treats this runner.
    pub shared_picker: &'static str,
    /// GGUF architectures this runner declares it can read.
    pub gguf_archs: &'static [&'static str],
    /// Checkpoint types this runner declares it can read (config.json `model_type`).
    pub st_archs: &'static [&'static str],
    /// The config fields that name model files a command cell of this runner reads.
    pub model_files: &'static [&'static str],
    /// The fields of the files this runner finds beside its model itself (`Runner::complete`): the cell's, whatever the model list pairs with the model. A form
    /// draws no suggestion of the list over them and keeps a file of another repository there (Strata's DeepSeek sets, 2026-11-03).
    pub own_companions: &'static [&'static str],
    /// How its engine takes its model of the library, as its package says (`models.give`, issue #228); `None`: the package does not say,
    /// and no way is supposed for it. An engine whose package says its way is kept offline (`HubCache`).
    pub give: Option<ModelGive>,
    /// The folders of a checkpoint its engine reads beside the weights, by their names in the checkpoint (`models.checkpoint_folders`,
    /// issue #338): Step-Audio 2's `token2wav/`. The /hf plan of a checkpoint whose `model_type` this runner claims (`st_archs`) takes them
    /// whole, whatever the files in them are. Empty: the engine reads the weights and the files beside them alone.
    pub checkpoint_folders: &'static [&'static str],
    /// The oldest caravan-scout that can start this runner's cells.
    pub min_scout: Option<(u32, u32, u32)>,
    /// When a start writes what it makes from the model on the machine's disk (Strata's pack, about 2.3 GB, at every start): the owner, 2026-11-03, wants it in a folder he chose, and no start
    /// until he chose one.
    pub work_folder: bool,
    /// When this cell's work is measured in tokens, so that its window means something to it.
    pub token_context: bool,
    /// When the cell launches through the generic command machinery.
    pub command_path: bool,
    /// Uses the GGUF parameters, placement and memory estimator of `llama.cpp`.
    pub llama_config: bool,
    /// When the command IS the config: typed by a person rather than built from fields.
    pub free_form_command: bool,
    /// What `health_path` answers when the config names no path; `health` where this says none.
    pub default_health_path: &'static str,
    /// When `start.sh`'s config block must carry a concrete `LLAMA_MODELS_DIR`.
    pub needs_models_dir: bool,
    /// Whether the cell editor draws a tab for this runner.
    pub editor_tab: bool,
    /// A cell whose model runs inside an engine next to it.
    pub engine_cell: bool,
    /// How the voice window talks to it.
    pub talk: TalkSpec,
    /// How the board talks live with it.
    pub live: LiveSpec,
    /// The page it serves itself.
    pub page: PageSpec,
    /// What a launcher cell says.
    pub launcher: Option<LauncherSpec>,
    /// Explicit fields of a package with its own start line.
    pub(crate) memory_fields: memory_inputs::MemoryFields,
    /// Reservation rules for the engine.
    pub memory: MemoryPlan<'static>,
    /// The start line its package says (`[start]`, #397); none where it says none. Its one reader is `StartLine` (start_line.rs, #398),
    /// for the runner of a package no class of the program takes (`PackageRunner`).
    pub start: Option<StartSpec>,
}

impl RunnerRow {
    /// Whether the runner uses llama.cpp's rule for the resident weights of a GGUF.
    pub(crate) fn uses_llama_ram(&self) -> bool {
        self.llama_config && self.memory.rule() == Some(MemoryRule::Gguf)
    }

    /// `{field: path}` of its fields of model files (`model_files`) in `config`, in that order, the empty ones left out.
    pub fn files_of(&self, config: &BuildFields) -> Vec<(String, String)> {
        self.model_files
            .iter()
            .map(|field| ((*field).to_string(), config.word_named(field)))
            .filter(|(_, path)| !path.is_empty())
            .collect()
    }

    /// How many cards a start of `config` takes over tensor parallel, by the build's value of the role `tensor-parallel` (#411): one
    /// for a build that says none.
    pub fn parallel_cards(&self, config: &BuildFields) -> ParallelCards {
        memory_inputs::MemoryInputs::of(self, config).cards()
    }

    /// Both Strata runners charge the conversation cache in addition to their promised weights.
    pub(crate) fn weighs_conversation_cache(&self) -> bool {
        matches!(self.id, "strata" | "strata-ds")
    }

    /// Expert placement supported by the two native runners. Linked forks do not advertise this operation.
    pub(super) fn expert_fields(&self) -> Option<&'static [&'static str]> {
        match self.id {
            RunnerRegistry::DEFAULT => Some(&["N_CPU_MOE", "CPU_MOE"]),
            "prism" => Some(&["N_CPU_MOE"]),
            _ => None,
        }
    }

    /// The values the carrier of `field` takes, in its order: the closed set the form offers and a start holds the cell's value to. Empty
    /// where the row carries the field as a number or free text, or does not carry it.
    pub fn choices_of(&self, field: &str) -> &'static [&'static str] {
        match (self.id, field) {
            ("basalt", "KV_CACHE_DTYPE") => &["auto", "fp16", "int8", "q4_0", "k8v4", "fp8"],
            ("basalt", "BASALT_VISION") => &["dynamic", "off"],
            ("llama-server", "LAZY_MODE") => &["on", "auto", "off"],
            ("strata", "STRATA_KV") => &["int8", "q4_0", "k8v4"],
            ("strata", "STRATA_DRAFT_VOCAB") => &["cyrillic", "cjk", "en", "fr"],
            ("vllm", "KV_CACHE_DTYPE") => &["auto", "fp8", "fp8_e4m3", "fp8_e5m2"],
            _ => &[],
        }
    }

    /// The refusal of the service part of a line of values (`Runner::command_service`) by a runner whose builds start from their
    /// fields: one sentence, for the trait's own answer and for a package whose head takes no commands (`StartLine::service`).
    pub(super) fn no_service_part(&self) -> AppError {
        AppError::new(format!("{} builds no line from the commands of aliases: its builds start from their fields", self.id))
    }

    /// What a runner that says nothing says.
    pub const BASE: Self = Self {
        id: "",
        icon: "",
        label_key: "",
        benefits_key: "",
        minus_key: "",
        needs_key: "",
        note_key: "",
        artifacts: &["*"],
        formats: &["*"],
        health: "",
        api: "raw",
        gpu_only: false,
        cpu_only: false,
        one_card: false,
        auto_device: false,
        cards_by: None,
        format_requirements: &[],
        model_field: None,
        model_table: None,
        table: None,
        model_choices: &[],
        shared_picker: "ignored",
        gguf_archs: &[],
        st_archs: &[],
        model_files: &[],
        own_companions: &[],
        give: None,
        checkpoint_folders: &[],
        min_scout: None,
        work_folder: false,
        token_context: false,
        command_path: true,
        llama_config: false,
        free_form_command: false,
        default_health_path: "",
        needs_models_dir: false,
        editor_tab: true,
        engine_cell: false,
        talk: TalkSpec::NONE,
        live: LiveSpec { path: "", protocol: "" },
        page: PageSpec { field: "" },
        launcher: None,
        memory_fields: memory_inputs::MemoryFields::NONE,
        memory: MemoryPlan::UNSAID,
        start: None,
    };
}

/// Where a cell's line finds the models, as a shell word: `LLAMA_MODELS_DIR`, which the scout sets at the start — to the folder a cell's
/// model file came to on its machine, and for a cell that names no file, as whisper's and translate's lines do (they name the model's
/// folder of the library), to the library of its machine (issue #228, the scout's `ModelsRoot`) — else the library under the machine's
/// home. Every runner's line reads this shell word (#214). The page fills its remote settings with `NewCellDefaults.REMOTE_MODELS_DIR`;
/// scripts/check_models_root.py holds both to the same folder. `~/llama-model-cache`: where the scout's installer keeps its downloads and where the launch builder
/// points a cell of another machine; a cell with no file falls back to it on a machine whose scout knows no library. Until #214 a line
/// with a file said `~/llama.cpp/models` here while whisper and translate said this folder.
pub const MODELS_ROOT: &str = "\"${LLAMA_MODELS_DIR:-$HOME/llama-model-cache}\"/";

/// The questions a runner answers. A runner that does not answer one takes this default.
pub trait Runner: Send + Sync {
    /// Its row.
    fn row(&self) -> &RunnerRow;

    /// How a model check must handle this engine's output for this launch line.
    fn check_log(&self, engine: &str, line: &str) -> CheckLog {
        // An engine ID with its own launch command needs no installed package. Its stand-in has no ID.
        let id = self.row().id;
        CheckLog::read(line, RunnerRow::prints_prompts(if id.is_empty() { engine } else { id }))
    }

    /// Layer passes requested by the effective command. An unreadable request is unknown.
    fn passes(&self, _config: &BuildFields, line: &str) -> Option<u32> {
        LayerPasses::read(line, None)
    }

    /// Additional counts this launch supports, empty without evidence of layer repetition.
    fn pass_choices(&self, _file: &str, line: &str) -> &'static [u32] {
        LayerPasses::choices(line)
    }

    /// The alias role that switches this engine's second pass on (#778); none for an engine whose line says a count.
    fn passes_role(&self) -> Option<AliasRole> {
        None
    }

    /// The own words that ask a line with no count of its own for `passes` passes through the layers of the model `file`, whose header names
    /// `architecture` (#778); none where nothing says that this engine reads such a count of such a file.
    fn pass_words(&self, _file: &str, _architecture: &str, _passes: u32) -> Option<String> {
        None
    }

    /// Split modes verified for this release. "auto" means an ordered list with no user mode or ratio.
    fn split_modes(&self, _version: Option<&str>) -> &'static [&'static str] {
        &[]
    }

    /// The thing a cell actually serves, as this runner names it. Every runner keeps its model somewhere different, and the board used to read `MODEL_FILE` for all of them: the model picker's leftover value, drawn as fact.
    fn model_ref(&self, config: &BuildFields) -> String {
        self.row().model_field.map_or_else(String::new, |field| config.word_named(field))
    }

    /// An explicit model id this runner supplies in Talk. `None` keeps the legacy request without that field.
    fn talk_model(&self, _config: &BuildFields) -> Result<Option<String>, AppError> {
        Ok(None)
    }

    /// The model of a cell named by its place among the controller's models, for a runner whose own field can say other things too: vLLM's. `None` for what cannot be such a place.
    fn named_by_place(&self, _config: &BuildFields) -> Option<String> {
        None
    }

    /// What a cell RUNS, in one short phrase, for lists with no room for a card. Empty means "the caller already shows the model file".
    fn artifact_label(&self, _config: &BuildFields, _quant_words: &[&str]) -> String {
        String::new()
    }

    /// `{field: path}` of the model files this runner's cell reads, in that order, the empty fields left out: its row's fields
    /// (`RunnerRow::files_of`), or for a runner whose model reads files beside it the names it gives them (Strata's builds, #546).
    fn model_file_values(&self, config: &BuildFields) -> Vec<(String, String)> {
        self.row().files_of(config)
    }

    /// The shape of a GGUF architecture its engine is built for, as the header facts of the library's rows name them
    /// (`embeddingLength`): a file of its claimed architecture and of another shape is not its (#546, `ModelArchitecture::claimed_by`).
    /// Empty for a runner that reads every shape of what it claims: every package's, which the format says no shape for.
    fn gguf_shape(&self) -> &'static [(&'static str, i64)] {
        &[]
    }

    /// The shell command this cell runs, without `exec`. The default is the stored COMMAND: right for the two runners that have no command of their own to build.
    fn command(&self, config: &BuildFields) -> Result<String, AppError> {
        Ok(config.word(Field::COMMAND))
    }

    /// Only a runner that owns the whole line may build it outside migration.
    fn own_command(&self, config: &BuildFields) -> Result<String, AppError> {
        if self.starts_from_commands() {
            return Err(AppError::new("alias commands require build values"));
        }
        self.command(config)
    }

    /// The variables the start line of its package sets (`[start.env]`, #398), its holes filled for `config`: exported after the runner's
    /// own (`launch_env`) and before the cell's `ENV`, which beats them (`LaunchScript`). None for a runner whose package says no line.
    fn start_env(&self, _config: &BuildFields) -> Result<Vec<(String, String)>, AppError> {
        Ok(Vec::new())
    }

    /// Whether its command line runs what lies in the folder of its engine's version (`{home}` of its package's line, #398): a start with
    /// no version of the engine in use on its machine is refused in words, before the scout is asked (`ScoutStart`).
    fn reads_home(&self) -> bool {
        false
    }

    /// The table of the weights this engine's cells read from the library, as its package carries it (#352; its table of models,
    /// `models.table`, #437): each set's files with their places, their addresses and the size and checksum their source gives, for an
    /// agent's import. `None` for an engine whose package carries none: its weights come by /hf or by link.
    fn weights_table(&self) -> Option<&'static str> {
        None
    }

    /// The table of the folders of the library this runner's cells read (#437): its package's table of models (`models.table`), or the
    /// one its runner carries beside the package where its model field names a file, not a word of a table (Strata's Qwen4 builds,
    /// #529). The library's walk names each folder of it one model of this runner, and /hf's rows of a repository it lists read it; the
    /// model field, its picker and a start read the package's alone (`RunnerRow::table`). None for a runner of no table.
    fn library_table(&self) -> Option<&'static ModelTable> {
        self.row().table.map(|table| table.models)
    }

    /// The file of `model`, a row of its library table (`library_table`), that its model field names, from the library's root: for a
    /// runner whose field names a file of the row's folder, not a word of a table — a Qwen4-35B-A3B build's `.strata` file (#546). The
    /// library lists such a model by that file, one row with its runner and its word (#554). None for a runner whose field names a word
    /// of its package's table: the library lists that folder as one model of the table's kind.
    fn field_file(&self, _model: &TableModel) -> Option<String> {
        None
    }

    /// Whether one separate API key flag consumes a list of keys in the preview (#670). An attached value is always one key.
    fn takes_multiple_api_keys(&self) -> bool {
        false
    }

    /// Whether the line this runner builds takes the operator's own words, `EXTRA_ARGS`: a llama.cpp config's line does, a runner whose
    /// builder splits them into its line says so itself, and a package's line says it by `{extra}` (`PackageRunner`, #398). The engines
    /// page and the parameter dictionary read it (`EngineCatalog::raw_args`).
    fn takes_extra_args(&self) -> bool {
        self.row().llama_config
    }

    /// Whether the builds of this runner start from the commands of their aliases (#651 steps 1–4): the llama.cpp family's — its own
    /// server, PrismML's fork and a fork added by link, by the package's word that its cells are llama.cpp's (`cell.llama_config`) —,
    /// and those of a runner that says it itself, with the service part of its command line (`command_service`). An engine moves by
    /// its runner's word, never by its id written into the program (`check_engine_names.py`).
    fn starts_from_commands(&self) -> bool {
        self.row().llama_config
    }

    /// The service part of the line of a build on values, for a runner whose cell starts by a command line and whose builds start from
    /// the commands of their aliases (#651 steps 2–4, plan #627 «Служебная часть»): the words the caravan keeps for itself, as the shell
    /// text the line begins with — the program, the model it serves, where it listens, its name at the entry — and the text after the
    /// commands, where a launcher reads its pack (`ServiceText`). A runner that says none refuses in words: its builds start from their
    /// fields, and the llama.cpp family's part is `LlamaServicePart`.
    fn command_service(&self, _config: &BuildFields) -> Result<ServiceText, AppError> {
        Err(self.row().no_service_part())
    }

    /// Where the line of fields `command` of build `config` — the line `prepare` answered with — lays the build's own words
    /// (`EXTRA_ARGS`), as its builder lays them, never found by their text (the reader's A, C and D on !1149): last, behind the mark
    /// of the service part of its line of values (`command_service`), for a runner whose builder lays them last — vLLM's, Strata's.
    /// None where it lays none, and where its last words are not they: no word, and the comparison holds the own words of the line of
    /// values to none. A package's line says it itself (`StartLine::command_laid`); the llama.cpp family's line is
    /// `CellCommand::local_laid`'s.
    fn own_on_fields(&self, config: &BuildFields, command: &str) -> Result<Option<OwnRun>, AppError> {
        // The build's own words, not a package's word of them (`package::OwnWords`).
        let own = crate::domain::aliases::OwnWords::of(config, self.takes_extra_args(), false);
        if own.is_empty() || self.row().llama_config {
            return Ok(None);
        }
        let OwnPlace::Last(mark) = self.command_service(config)?.own else { return Ok(None) };
        let laid: Vec<String> = mark.map(str::to_string).into_iter().chain(own).collect();
        let words = ShellSplit::split(command).map_err(AppError::new)?;
        let start = words.len().checked_sub(laid.len()).filter(|start| words.get(*start..) == Some(laid.as_slice()));
        Ok(start.map(|start| OwnRun { start, len: laid.len() }))
    }

    /// The fields the service part of the line of a build on values reads beside its model's files and what the caravan reads of every
    /// build (#651 step 5, `ServiceFields`): the form of such a build shows them with its values. The llama.cpp family's part's
    /// (`LlamaServicePart::fields`), a package's line's (`LineTexts::fields`); none for a runner whose part reads no more — vLLM's and
    /// Strata's name their model, their files and their name at the entry alone —, or whose builds start from their fields.
    fn service_fields(&self) -> Vec<&'static str> {
        if self.row().llama_config { LlamaServicePart::fields() } else { Vec::new() }
    }

    /// What a window of `0`, or none, of build `config` says in its line, its model's header saying `model_window` where the caravan
    /// read it (#651, plan #627 section 2 «Окно модели»): the model's window for the llama.cpp family, whose server reads `0` as the
    /// model's window itself; the build's word for any other, whose launcher reads it as it reads it. A runner whose launcher refuses
    /// `0` says otherwise itself (Strata's, #651 step 4).
    fn zero_window(&self, _config: &BuildFields, model_window: Option<i64>) -> ZeroWindow {
        if self.row().llama_config { ZeroWindow::Model(model_window) } else { ZeroWindow::AsSaid }
    }

    /// The fields of a build as its line of fields reads them, for the move of a saved build onto its values and for the save's cleaning
    /// (#651 steps 2–4, `ServerCells::kept_config`): what that line leaves out taken away, and a word it writes otherwise written as it
    /// writes it — so that the values these fields say give the line of before. The fields as they stand for a runner whose line reads
    /// each field as it is written; the llama.cpp family's move is `LlamaFields::moved`, which reads the model's header as well, and its
    /// save's cleaning `LlamaFields::cleaned`.
    fn fields_as_read(&self, config: &BuildFields) -> BuildFields {
        config.clone()
    }

    /// Why the move of a saved build of `config` onto its values keeps it on its fields, one sentence each (#651 step 3,
    /// `MovedFields::kept`): what its line of fields says that no value of its fields can say, or leaves out of a field that says a word —
    /// the line of its values would differ, and only the owner changes a build's word. None for a runner whose line of fields says each
    /// field as it is written; the llama.cpp family's are `LlamaFields::moved`'s.
    fn kept_on_fields(&self, _config: &BuildFields) -> Vec<String> {
        Vec::new()
    }

    /// The fields of build `config` whose words are a draft's its line of fields leaves out, which the move of the build onto its values
    /// leaves out of them (`MovedFields::unsaid`, the owner's word of 2026-12-13 on #651): as a value such a word would change the line,
    /// so the build moves without it, and its field stays as written. None for a runner whose line of fields leaves no draft's word out;
    /// the llama.cpp family's are `LlamaFields::moved`'s.
    fn unsaid_on_values(&self, _config: &BuildFields) -> Vec<String> {
        Vec::new()
    }

    /// The flags its launcher takes at a word of its own where its line names them not (#651 step 3, the review's group 4,
    /// `LauncherDefault`): a line of before that says one at that word starts as a line of values that names it not, so a field its line
    /// of fields writes that word for moves with no value, and the comparison of the two lines holds the flag as not said. None for a
    /// launcher that takes no flag so; Basalt's budget of experts is one (`BasaltRunner`).
    fn launcher_defaults(&self) -> &'static [LauncherDefault] {
        &[]
    }

    /// Where the server of a `llama.cpp`-like runner is under `llama_home`; `None` for a runner that builds no such line.
    fn server_binary(&self, _llama_home: &str) -> Option<String> {
        None
    }

    /// Which switches the start of a `llama.cpp`-like runner adds by itself where a field says nothing (#324): every one, but a fork's.
    fn own_switches(&self) -> OwnSwitches {
        OwnSwitches::Every
    }

    /// The variables a start gives its process from what it weighed of the machine's memory (#327): `ram`, the start's promise with its
    /// `need`, and `named_high_mib`, the ceiling the operator wrote for the cell. None for a runner whose engine sizes nothing by it. A
    /// refusal where what was weighed leaves the engine no figure it takes (#342): the start is refused in its words, before the scout.
    fn need_env(&self, _ram: &Value, _named_high_mib: Option<f64>) -> Result<Vec<(String, String)>, AppError> {
        Ok(Vec::new())
    }

    /// The variables a start gives its process from what it weighed of the card (#580): a count its engine would choose by itself at its
    /// start, and the card's figure counts — the requests a Qwen4-35B-A3B build of Strata holds at once. `gpus`: the machine's cards as
    /// its scout reported them. None for a runner whose engine sizes nothing by the cards.
    fn card_env(&self, _config: &BuildFields, _gpus: &[Value]) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Lines `start.sh` runs before the exec.
    fn bootstrap_lines(&self) -> Vec<String> {
        Vec::new()
    }

    /// What a save adds to `config` from the controller's own knowledge where the config says nothing: nothing, but for a runner whose model reads files the library holds
    /// apart, found there by name (Strata's DeepSeek sets, 2026-11-03). A save of the cell runs it, so what is found stands in the cell's settings.
    fn complete(&self, _config: &mut BuildFields, _defaults: &RunnerDefaults) {}

    /// Checks the syntax of a placement without depending on a machine's last report: the field the package names its cards in, where it
    /// picks them by one (#410).
    fn check_placement(&self, config: &BuildFields) -> Result<(), AppError> {
        self.row().cards_by.and_then(CardsBy::named_in).map_or(Ok(()), |cards| cards.named(config).map(|_| ()))
    }

    /// Validates and completes `merged` in place, and answers with its command.
    fn prepare(&self, merged: &mut BuildFields, defaults: &RunnerDefaults) -> Result<String, AppError> {
        if self.row().needs_models_dir {
            defaults.fill_models_dir(merged);
        }
        self.command(merged)
    }

    /// Refuses a start that cannot possibly work, naming what is missing. `model` is what the caller resolved for this cell.
    fn preflight_start(&self, _config: &BuildFields, _model: &str) -> Result<(), AppError> {
        Ok(())
    }

    /// What a start reserves on a card the moment it runs: `{device, reserveMiB, who, why, lower}`, so that a start the card cannot hold is refused before it is attempted.
    /// The card is the one the start pins: a start over a set of cards reserves on none of them.
    fn vram_reservation(&self, config: &BuildFields, gpus: &[Value]) -> Option<Value> {
        let row = self.row();
        row.memory.vram_reservation(&memory_inputs::MemoryInputs::of(row, config), self.pinned_card(config, gpus)?, gpus)
    }

    /// What a start leaves free on the card it lands on where its engine takes all that is free there, in MiB (`MemoryPlan::leaves_on_card`, #753):
    /// what it takes there is the rest, whatever its model. None for an engine that takes a figure of its own, or goes by its model.
    fn leaves_on_card(&self, config: &BuildFields) -> Option<f64> {
        let row = self.row();
        row.memory.leaves_on_card(&memory_inputs::MemoryInputs::of(row, config))
    }

    /// What a start keeps resident in the machine's memory: `{reserveMiB, who, why, lower}`. `gpus`: the machine's cards, `None` where no report was had; `meta`: the main model's header facts.
    /// llama.cpp's rule for a GGUF, else what its package's rule keeps of each card its tensor parallel takes (`ram = "offload"`, #411).
    fn ram_reservation(&self, config: &BuildFields, sizes: &FileSizes, gpus: Option<&[Value]>, meta: &Value) -> Option<Value> {
        let row = self.row();
        if row.uses_llama_ram() {
            return llama::LlamaRam::promise(row, config, sizes, gpus, meta);
        }
        row.memory.ram_reservation(&memory_inputs::MemoryInputs::of(row, config))
    }

    /// The companion parts whose use this runner can describe for the machine page, from the requested launch.
    fn companion_parts(&self, _config: &BuildFields, _sizes: &FileSizes) -> Vec<Value> {
        Vec::new()
    }

    /// Whether this runner promises its weights in the machine's memory at all.
    fn keeps_ram(&self) -> bool {
        self.row().memory.keeps_ram()
    }

    /// How a start takes VRAM when its cost is not its model's files, for the cell form's estimate bar.
    fn vram_plan(&self) -> Value {
        let row = self.row();
        row.memory.vram_plan(
            row.memory_fields.reserve.or_else(|| BuildRoles::field_of(row, AliasRole::VramReserve)),
            row.cards_by.and_then(CardsBy::named_in),
        )
    }

    /// The rule a start takes the machine's RAM by, for the page's estimate (issue #144); null: its row says none.
    fn ram_plan(&self) -> Value {
        self.row().memory.ram_plan()
    }

    /// The environment the engine itself must start with. Every engine gets the card numbering of the board; a runner adds its own.
    ///
    /// The cards are numbered the way `nvidia-smi` and the board number them, by PCI bus: CUDA's own default numbers them fastest first (2026-10-17).
    fn launch_env(&self, _config: &BuildFields) -> Vec<(String, String)> {
        vec![rules::CudaCards::order()]
    }

    /// The variables that put a process on the cards the settings of a build name, where its line is not this runner's but its engine ID's
    /// own (#719): the numbering of the board, and the cards of the field the settings name them in. This runner's line says such a field by a
    /// word of its own; an ID's line has no word for it, and until #772 the page showed card 1 while the model lay on card 0. A card the
    /// build's `ENV` pins needs nothing here: the line is given the `ENV` whole.
    fn cards_env(&self, config: &BuildFields) -> Vec<(String, String)> {
        let mut env = vec![rules::CudaCards::order()];
        if let Some(RunCards::Named(cards)) = self.row().cards_by.and_then(CardsBy::named_in).map(|field| field.cards(config)) {
            let seen = cards.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
            env.push(("CUDA_VISIBLE_DEVICES".to_string(), seen));
        }
        env
    }

    /// How many of the first parts of a split GGUF named in `field` a start brings, when not every part the name counts: `None` for all of them. The scout copies what it is told (2.44.0).
    fn parts_brought(&self, _field: &str, _value: &str) -> Option<u32> {
        None
    }

    /// The card a one-card start lands on: the last `CUDA_VISIBLE_DEVICES` in the cell's ENV, else card 0; `None` when the pin names no single card or the machine has no such card,
    /// and for a start whose cards the package names in a field of its own (#410): a set of cards, independent of the ENV's pin. A start
    /// whose cards its tensor parallel counts (#411) pins the one card it lands on while it counts one, as `cards` reads it.
    fn pinned_card(&self, config: &BuildFields, gpus: &[Value]) -> Option<i64> {
        match self.row().cards_by {
            None => PinnedCard::of(config, gpus),
            Some(CardsBy::Named(_)) => None,
            Some(CardsBy::Parallel) => match self.cards(config) {
                RunCards::Named(cards) => match cards.as_slice() {
                    [card] => PinnedCard::on(gpus, *card),
                    _ => None,
                },
                RunCards::Every | RunCards::Processor | RunCards::Unsaid => None,
            },
        }
    }

    /// The cards a start of `config` lands on (issue #301, `RunCards`): the ones the field its package names its cards in says (#410), or
    /// as many as the field of its tensor parallel counts (#411); a runner that loads on one card lands on the one its ENV pins, else on
    /// card 0 — or where it decides, for one that picks its device itself; any other runner on the card its ENV pins, else where its
    /// settings do not say. A runner that places itself by a rule of its own says so in its own answer.
    fn cards(&self, config: &BuildFields) -> RunCards {
        let row = self.row();
        match row.cards_by {
            Some(CardsBy::Named(cards)) => return cards.cards(config),
            Some(CardsBy::Parallel) => return row.parallel_cards(config).cards(config),
            None => {}
        }
        if row.one_card {
            return RunCards::one_card(config, row.auto_device);
        }
        RunCards::pinned(config).unwrap_or(RunCards::Unsaid)
    }

    /// The config of a start of `config` on card `card` instead of where its settings land (issue #317): an on-demand group starts an
    /// assembly on the card it fits. A runner that lands on one card, or whose ENV pins one, is pinned to it by its ENV, as `cards` reads
    /// it; none for a runner whose start a group does not move — its cards are its settings' alone: those of one whose package picks its
    /// cards (`devices.cards_by`) are a set the engine sizes itself to, or counts, not one card a pin moves (#410, #411); and one that
    /// takes a share of its card whatever its model (the owner, 2026-11-30, issue #317) is sized by no run of its own: what its last run
    /// held says nothing of another card (#411).
    fn on_card(&self, config: &BuildFields, card: u32) -> Option<BuildFields> {
        let row = self.row();
        if row.cards_by.is_some() || row.memory.takes_share() {
            return None;
        }
        let pinned = row.one_card || RunCards::pinned(config).is_some();
        pinned.then(|| PinnedCard::pin(config, card))
    }

    /// The window, in tokens, a start of `config` asks its server for, while the server has not said its own: the number in the
    /// field its window is typed into, the trained window for a field left empty (`AskedWindow`). `None` when it cannot be told.
    fn asked_window(&self, config: &BuildFields, trained: Option<i64>) -> Option<i64> {
        BuildRoles::of(self.row(), config).window(trained).ok().flatten()
    }

    /// Where a build of `config` says that it is ready: the path its settings name, else its package's for settings that name none, else where its
    /// engine's server says it. A server that starts by no command line is told no path (`ScoutStart::server_part`) and asked where its engine's
    /// says it: a path in its settings was typed for a command that stood there before.
    fn health_path(&self, config: &BuildFields) -> String {
        let row = self.row();
        let typed = if row.command_path { config.word(Field::HEALTH_PATH) } else { String::new() };
        let said = [typed.as_str(), row.default_health_path, row.health].into_iter().find(|path| !path.is_empty());
        // absent-ok: no path at all is said as none: such a build is as ready as its port listens (`RemoteCells::command_cell_ready`).
        said.unwrap_or_default().to_string()
    }

    /// Service flags owned by Caravan on this engine (`GET /api/aliases`, `AliasCommandRule`), which no alias command may write.
    fn reserved_flags(&self) -> &'static [&'static str] {
        if self.row().llama_config {
            &[
                "--host",
                "--port",
                "--model",
                "-m",
                "--mmproj",
                "--model-draft",
                "--chat-template-file",
                "--n-gpu-layers",
                "-ngl",
                "--fit",
                "--fit-target",
                "--fit-ctx",
                "--device",
                "--mmproj-offload",
                "--no-mmproj-offload",
                "--alias",
                "--metrics",
            ]
        } else {
            &["--host", "--port", "--model", "-m", "--config", "--engine", "--engine-help"]
        }
    }

    /// The row as the browser reads it, with the shape of what it claims where it says one (`ggufShape`, #546).
    fn as_json(&self) -> Value {
        let mut row = row_json::RowJson::of(self.row(), self.vram_plan(), self.keeps_ram(), self.ram_plan());
        row_json::RowJson::say_shape(self.gguf_shape(), &mut row);
        row_json::RowJson::say_switches(&self.own_switches(), &mut row);
        row
    }
}

/// Where the shared models lie, for a config that must say it.
#[derive(Debug, Clone)]
pub struct RunnerDefaults {
    /// `DEFAULT_MODELS_DIR`.
    pub models_dir: String,
    /// `~`.
    pub home: String,
}

impl RunnerDefaults {
    fn fill_models_dir(&self, merged: &mut BuildFields) {
        if !Coerce::truthy(merged.get(Field::LLAMA_MODELS_DIR)) {
            merged.put(Field::LLAMA_MODELS_DIR, json!(self.models_dir));
        }
    }
}

/// A RUNNER value nothing in the registry answers to: a config saved by a NEWER caravan, or corrupted, is read as "a cell whose runner I do not know" rather than crashing a page that was only trying to draw a card. Deliberately absent from the registry, so that nothing offers it in the editor.
struct UnknownRunner {
    row: RunnerRow,
}

impl UnknownRunner {
    /// Reads what the default reads (`default`, the row of `llama.cpp`'s package): the conservative keeping for a cell whose runner nothing
    /// here knows — or whose runner declares no files (`RunnerRegistry::for_gc`): what such a cell reads is not known, and the GC errs
    /// toward keeping (issue #215). With no line of its engine ID's own it starts as the default does (`ScoutStart::server_part`), and is asked where
    /// the default says that it is ready.
    fn reading_as(default: &RunnerRow) -> Self {
        Self {
            row: RunnerRow {
                model_field: Some("MODEL_FILE"),
                model_files: default.model_files,
                health: default.health,
                command_path: false,
                ..RunnerRow::BASE
            },
        }
    }
}

impl Runner for UnknownRunner {
    fn row(&self) -> &RunnerRow {
        &self.row
    }
}

/// What the program's own text holds that it cannot read: a pattern written in its code, or an engine package compiled into it
/// (`engines/`, build.rs). Either is the program's defect and never the operator's; a start that meets one stops and says which.
#[derive(Debug)]
pub enum OwnTextRefusal {
    /// A pattern of the code.
    Pattern(regex::Error),
    /// A package of the catalog.
    Package(PackageRefusal),
}

impl From<regex::Error> for OwnTextRefusal {
    fn from(error: regex::Error) -> Self {
        Self::Pattern(error)
    }
}

impl From<PackageRefusal> for OwnTextRefusal {
    fn from(refusal: PackageRefusal) -> Self {
        Self::Package(refusal)
    }
}

impl std::fmt::Display for OwnTextRefusal {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pattern(error) => write!(out, "{error}"),
            Self::Package(refusal) => write!(out, "{refusal}"),
        }
    }
}

impl std::error::Error for OwnTextRefusal {}

/// The one list of runners. Order is the order the editor draws the tabs in.
pub struct RunnerRegistry {
    runners: Vec<Box<dyn Runner>>,
    unknown: UnknownRunner,
    /// What each package of the catalog says beside its row, by the engine's id: its licence, its words, and the plan a scout installs it
    /// from (#222) when it says a source.
    catalog: BTreeMap<String, PackageFacts>,
    /// The packages added by link (#224), read once for the texts the controller's data holds (linked.rs).
    linked: linked::LinkedMemory,
    /// The weight endings the operator says (#722), told by the controller from its own document (spoken.rs). `weight_formats` reads them
    /// after the packages; nothing else counts by them.
    spoken: spoken::SpokenMemory,
    /// The weight formats declared by engine IDs (#719 step 4), told by the controller from `engineIds` at startup and after writes.
    id_formats: spoken::SpokenMemory,
    /// The files the packages' cells fetch before they start (`[assets]`, #229).
    assets: PackageAssets,
}

impl RunnerRegistry {
    /// The runner a config that names none runs on: `llama.cpp`'s own server, whose package is engines/llama-server (#229).
    pub const DEFAULT: &'static str = "llama-server";
    /// The runner of a command its owner wrote: nothing of the build but that line says what runs.
    pub const OWN_COMMAND: &'static str = "custom";

    /// The list, with the engines' catalog compiled into the program (docs/engine-packages.md). The patterns in it and the packages are
    /// this program's own text.
    pub fn new(defaults: &RunnerDefaults) -> Result<Self, OwnTextRefusal> {
        Self::with(defaults, PackageShelf::built_in()?)
    }

    /// The list, with the packages of `shelf`: each runner that serves a package takes its row there; a package no class of the program
    /// took gets the runner of its kind (`PackageRunners::of`: the reader of its start line, a fork of llama.cpp, #398), its tab after the
    /// program's own; and a package nothing would start, or a runner whose package the shelf lacks, is refused by its file.
    pub fn with(defaults: &RunnerDefaults, mut shelf: PackageShelf) -> Result<Self, OwnTextRefusal> {
        // The default runner's row, which the stand-in for an unknown runner reads as well.
        let llama = shelf.take(Self::DEFAULT)?;
        let mut runners: Vec<Box<dyn Runner>> = vec![
            Box::new(llama::LlamaServerRunner::new(llama)),
            Box::new(llama::PrismRunner::new(defaults.home.clone(), shelf.take("prism")?)),
            Box::new(vllm::VllmRunner::new(shelf.take("vllm")?)),
            Box::new(
                strata::StrataRunner::new(shelf.take("strata")?)?
                    .with_builds(shelf.held_table("strata", strata::StrataRunner::BUILDS)?)?,
            ),
            Box::new(strata_ds::StrataDeepSeekRunner::new(shelf.take("strata-ds")?)?),
            launcher::LauncherRunners::inferssd(&mut shelf)?,
            Box::new(basalt::BasaltRunner::new(PackageRunner::in_tab(&mut shelf, "basalt")?)),
            Box::new(PackageRunner::in_tab(&mut shelf, "gr00t")?),
        ];
        runners.extend(package_runner::SpeechTabs::all(&mut shelf)?);
        runners.extend(launcher::LauncherRunners::all(&mut shelf)?);
        runners.extend(engines::OtherRunners::all(&mut shelf)?);
        runners.extend(shelf.serve_left(package_runner::PackageRunners::of)?);
        let catalog = shelf.facts();
        let assets = shelf.assets()?;
        shelf.finish()?;
        Ok(Self {
            runners,
            unknown: UnknownRunner::reading_as(&llama),
            catalog,
            linked: linked::LinkedMemory::default(),
            spoken: spoken::SpokenMemory::default(),
            id_formats: spoken::SpokenMemory::default(),
            assets,
        })
    }

    /// The files the packages' cells fetch before they start, and the bytes of those their folders hold.
    pub fn assets(&self) -> &PackageAssets {
        &self.assets
    }

    /// The plan a scout installs the engine `id` of the catalog from; none when its package says no source, or there is no such package.
    pub fn plan(&self, id: &str) -> Option<&EnginePlan> {
        self.catalog.get(id).and_then(|facts| facts.plan.as_ref())
    }

    /// What the package of the catalog's engine `id` says beside its row: its licence, its words; none for an engine of the program that
    /// is no package yet (#229).
    pub fn catalog_facts(&self, id: &str) -> Option<&PackageFacts> {
        self.catalog.get(id)
    }

    /// What every package of the catalog says beside its row, in the order of their ids.
    pub fn catalog_packages(&self) -> impl Iterator<Item = &PackageFacts> {
        self.catalog.values()
    }

    /// The engines of the catalog whose packages are made in the repository `url` — the one each installs from, or the one it names
    /// (`PackageFacts::made_at`, #224), by their ids: a link to it adds one of them, and no new package comes. One repository may be
    /// several engines (Strata and Strata · DeepSeek); none is a repository the catalog does not know.
    pub fn catalog_by_link(&self, url: &str) -> Vec<&str> {
        self.catalog.iter().filter(|(_, facts)| facts.made_at(url)).map(|(id, _)| id.as_str()).collect()
    }

    /// The effective runner id of a cell config. Explicit RUNNER wins; legacy `CELL_KIND="command"` maps to custom; the default is `llama-server`.
    pub fn runner_id(config: &BuildFields) -> String {
        Self::runner_id_in(config.as_map())
    }

    /// `runner_id` of a config's fields as a slot holds them, borrowed: no `BuildFields` is made of them.
    pub fn runner_id_in(fields: &Map<String, Value>) -> String {
        let id = BuildFields::word_in(fields, Field::RUNNER.name()).to_lowercase();
        if !id.is_empty() {
            return id;
        }
        let kind = BuildFields::word_in(fields, Field::CELL_KIND.name()).to_lowercase();
        if kind == "command" { Self::OWN_COMMAND.to_string() } else { Self::DEFAULT.to_string() }
    }

    /// The runner of the list with this id, else of a package added by link that a runner starts — a fork of llama.cpp (#322), a package
    /// with its start line (#398) —, by the reading last made of the controller's data; or none. The strip and the lower-case are the
    /// registry's one rule of reading an id.
    fn find(&self, id: &str) -> Option<&dyn Runner> {
        self.find_by(id, &self.linked.last())
    }

    /// `find` by the reading `linked` of the packages added by link, which the caller made of the document it reads: its configs and
    /// its packages are of one moment, whoever read the packages since (the review of !1209, R2-I1).
    fn find_by(&self, id: &str, linked: &LinkedPackages) -> Option<&dyn Runner> {
        let id = Coerce::strip(id).to_lowercase();
        self.runners.iter().find(|runner| runner.row().id == id).map(Box::as_ref).or_else(|| linked.runner(&id))
    }

    /// The runner with this id, or the unknown-runner stand-in.
    pub fn get(&self, id: &str) -> &dyn Runner {
        self.find(id).unwrap_or(&self.unknown)
    }

    /// Whether `id` names a runner of the list: the stand-in answers to every id and is not one. A model's engine marks may name only
    /// these (issue #23).
    pub fn knows(&self, id: &str) -> bool {
        self.find(id).is_some()
    }

    /// Whether `id` names a runner of the program's own list, of its catalog: a package added by link is a runner too where its cells are
    /// llama.cpp's (#322), and its id is still its package's, which a new text of it may keep (#325).
    pub fn own(&self, id: &str) -> bool {
        let id = Coerce::strip(id).to_lowercase();
        self.runners.iter().any(|runner| runner.row().id == id)
    }

    /// A linked start line may forward its arguments to a server taking several keys. Its manifest does not specify arity.
    /// Only previews use this conservative choice, both for fields and for values.
    pub(crate) fn preview_key_list(&self, runner: &dyn Runner) -> bool {
        runner.takes_multiple_api_keys() || (runner.row().start.is_some() && !self.own(runner.row().id))
    }

    /// The runner a config runs on. Never none.
    pub fn for_config(&self, config: &BuildFields) -> &dyn Runner {
        self.get(&Self::runner_id(config))
    }

    /// `for_config` of a config's fields as a slot holds them, borrowed, by the reading `linked` of the packages added by link the caller
    /// made of the document the fields are of (`EngineAdds::linked`), not by the reading last made by anyone: a cell's page is read so
    /// (fleet/cell_page.rs, #735).
    pub fn for_fields_by(&self, fields: &Map<String, Value>, linked: &LinkedPackages) -> &dyn Runner {
        self.find_by(&Self::runner_id_in(fields), linked).unwrap_or(&self.unknown)
    }

    /// The runner whose declaration the GC keeps a config's files by: the config's own runner when it declares files, the conservative
    /// stand-in when it declares none. An empty declaration is not "reads nothing": we do not know what such a runner reads, so the files
    /// the config names in the stand-in's fields are kept — an extra reference keeps a file, a missing one deletes a live one. Before the
    /// declaration existed the GC kept three fields for every cell, and a custom cell's `MODEL_FILE` named a file it reads (issue #215).
    pub fn for_gc(&self, config: &BuildFields) -> &dyn Runner {
        let runner = self.for_config(config);
        if runner.row().model_files.is_empty() { &self.unknown } else { runner }
    }

    /// The registry as the frontend has always received it, the runners of the packages added by link last (#322): the cell form draws a
    /// fork of llama.cpp with llama.cpp's fields, and a package's start line by what its row says of it (`start`, #398).
    pub fn registry_json(&self) -> Value {
        let linked = self.linked.last();
        Value::Array(
            self.runners_with(&linked)
                .map(|runner| {
                    let mut row = runner.as_json();
                    self.say_package(&linked, runner.row().id, &mut row);
                    row
                })
                .collect(),
        )
    }

    /// The rows as a model's engine marks read them (issue #23), in the editor's order, the runners of the packages added by link last
    /// (#452), with what each package says its engine does: a page without the registry tells a folder's job by them (#363).
    pub fn marks_json(&self) -> Value {
        let linked = self.linked.last();
        Value::Array(
            self.runners_with(&linked)
                .map(|runner| {
                    let row = runner.row();
                    let mut mark = row_json::RowJson::mark(row);
                    self.say_package(&linked, row.id, &mut mark);
                    mark
                })
                .collect(),
        )
    }

    /// Every runner: the program's, in the editor's order, then those of the packages added by link (#322, #398) as `linked` holds them.
    /// The one reading of "each runner" wherever what an engine does is said (#452); `all` is the program's own list alone.
    fn runners_with<'s>(&'s self, linked: &LinkedPackages) -> impl Iterator<Item = &'s dyn Runner> + use<'s> {
        let added: Vec<&'s dyn Runner> = linked.runners().to_vec();
        self.all().chain(added)
    }

    /// Writes beside a runner's row what its package says (`package_facts`), its words and its jobs; nothing for a runner of no package.
    fn say_package(&self, linked: &LinkedPackages, id: &str, row: &mut Value) {
        if let Some(facts) = self.package_facts(linked, id) {
            facts.say_words(row);
            facts.say_jobs(row);
        }
    }

    /// What the package of the engine `id` says: the catalog's (#229), else the one added by link as `linked` holds it (#224), when it
    /// reads; none for a runner of no package.
    fn package_facts<'s>(&'s self, linked: &'s LinkedPackages, id: &str) -> Option<&'s PackageFacts> {
        self.catalog_facts(id).or_else(|| linked.get(id).and_then(|package| package.reading.as_ref().ok()))
    }

    /// The program's own runners, the catalog's, in the editor's order. With those of the packages added by link: `runners_with`.
    pub fn all(&self) -> impl Iterator<Item = &dyn Runner> {
        self.runners.iter().map(Box::as_ref)
    }

    /// All claimants of an architecture, ordered by id so reordering the registry cannot change preference.
    pub fn arch_claimants(&self, architecture: ModelArchitecture<'_>) -> Vec<&'static str> {
        let linked = self.linked.last();
        let claimants = self.runners_with(&linked).filter(|runner| architecture.claimed_by(*runner));
        let mut ids: Vec<_> = claimants.map(|runner| runner.row().id).collect();
        ids.sort_unstable();
        ids
    }

    /// The auxiliary directories that packages declare for a checkpoint of this type.
    pub fn checkpoint_folders_for(&self, model_type: &str) -> Vec<&'static str> {
        let linked = self.linked.last();
        let architecture = ModelArchitecture::Safetensors(model_type);
        let mut dirs: Vec<_> = self
            .runners_with(&linked)
            .filter(|runner| architecture.claimed_by(*runner))
            .flat_map(|runner| runner.row().checkpoint_folders.iter().copied())
            .collect();
        dirs.sort_unstable();
        dirs.dedup();
        dirs
    }

    /// What a file of one weight file is, by its name: GGUF, the library's own, then the formats the packages of the catalog declare
    /// (`models.formats`, #435), then those of the packages added by link (#322), as the reading last made has them, then the endings the
    /// operator said (#722), then the formats declared by engine IDs (#719 step 4). This is the one place the four sources come together:
    /// every page, walk, library child and scout counts by what it answers, and no source is read anywhere else.
    pub fn weight_formats(&self) -> WeightFormats {
        let (linked, spoken, id_formats) = (self.linked.last(), self.spoken.last(), self.id_formats.last());
        WeightFormats::of(
            self.rows_with(&linked)
                .flat_map(|row| row.formats.iter().copied())
                .chain(spoken.iter().map(String::as_str))
                .chain(id_formats.iter().map(String::as_str)),
        )
    }

    /// The rows of the runners `runners_with` reads.
    fn rows_with<'s>(&'s self, linked: &LinkedPackages) -> impl Iterator<Item = &'s RunnerRow> + use<'s> {
        self.runners_with(linked).map(|runner| runner.row())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod architecture_tests {
    use super::{ModelArchitecture, OwnTextRefusal, RunnerDefaults, RunnerRegistry};

    #[test]
    fn deepseek_claimants_have_the_same_order_after_reordering_the_registry() -> Result<(), OwnTextRefusal> {
        let mut registry = RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() })?;
        let header = serde_json::json!({"architecture": "deepseek41"});
        let deepseek = ModelArchitecture::Gguf("deepseek41", &header);
        let expected = ["inferssd", "strata-ds"];
        assert_eq!(registry.arch_claimants(deepseek), expected);
        registry.runners.reverse();
        assert_eq!(registry.arch_claimants(deepseek), expected);
        Ok(())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod command_line_tests {
    use super::{BuildFields, OwnTextRefusal, RunnerDefaults, RunnerRegistry};
    use serde_json::json;

    /// #651 steps 2–4: a runner whose builds start from the commands of their aliases and whose cell starts by a command line says the
    /// service part of that line, its model in it — before the commands (vLLM, Strata's launcher) or after them (Basalt's pack, which its
    /// launcher reads after its options); every other runner refuses in words, for its builds start from their fields (the llama.cpp family's part is
    /// `LlamaServicePart`). A moved engine with no service part would start a line with no program in it.
    #[test]
    fn a_runner_that_starts_from_commands_says_its_service_part() -> Result<(), OwnTextRefusal> {
        let registry = RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() })?;
        let mut said = Vec::new();
        for runner in registry.all() {
            let row = runner.row();
            let mut config = BuildFields::new();
            config.insert("RUNNER".to_string(), json!(row.id));
            if let Some(field) = row.model_field {
                // A model of the first format its package reads (Basalt's `.basalt` pack): a model of another is refused before any line
                // is said.
                let model = row.formats.first().map_or_else(|| "org/model".to_string(), |format| format!("org/model.{format}"));
                config.insert(field.to_string(), json!(model));
            }
            match runner.command_service(&config) {
                Ok(part) if runner.starts_from_commands() && !row.llama_config => {
                    let text = format!("{} {}", part.head, part.tail);
                    assert!(text.split(' ').any(|word| word.contains("org/model")), "{}: {part:?}", row.id);
                    said.push(row.id);
                }
                Ok(part) => panic!("{}: its builds start from their fields, and it says a service part: {part:?}", row.id),
                Err(refused) => {
                    assert!(!runner.starts_from_commands() || row.llama_config, "{}: {}", row.id, refused.message);
                    assert!(refused.message.contains("builds no line from the commands of aliases"), "{}", refused.message);
                }
            }
        }
        said.sort_unstable();
        assert_eq!(
            said,
            ["basalt", "gr00t", "inferssd", "strata", "strata-ds", "vllm"],
            "#651 steps 2–5 moved vLLM, Basalt, both Strata engines, InferSSD and GR00T"
        );
        Ok(())
    }
}
