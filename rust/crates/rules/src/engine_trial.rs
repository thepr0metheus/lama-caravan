//! The trial run of an engine's version on a machine (issue #223, docs/engine-packages.md «Пробный запуск»): the acceptance a version
//! passes before assemblies use it. The controller plans it (`TrialPlan`): the line a cell of the engine would start, on that version's
//! folder, a small model of the library, the one request of the engine's job and the room it asks of a card. The scout of the machine
//! runs it — starts the engine, waits for its health, asks the request, weighs what it took, looks at the caches outside the library,
//! stops it — and says how it went (`TrialVerdict`). Both programs read both here, under one set of names, so neither reads the other's
//! words its own way; strict as an engine's plan is (`EnginePlan`): a field this reading does not know is refused by its place.
//!
//! What the request of each job is, and how its answer is read, is `TrialAsk` (ask.rs): one table for the controller, which refuses a
//! trial of a job it has no request for, and for the scout, which asks it.

mod ask;
mod devices;
mod fields;
#[cfg(test)]
mod tests;
mod verdict;

pub use ask::{TrialAsk, TrialExpect, TrialWav};
pub use devices::TrialDevices;
pub use verdict::{TrialCache, TrialFigures, TrialOn, TrialState, TrialVerdict};

use crate::engine_install::EngineFolder;
use fields::TrialFields;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// How the trial starts the engine: as a cell of it would start, with the version's folder for its home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialStart {
    /// The whole line `bash -lc` runs: `TrialPlan::PORT_MARK` where its port goes, `TrialPlan::HOME_MARK` where the version's folder goes.
    pub shell_line: String,
    /// The command the line ends in, for the words.
    pub command: String,
    /// What the process starts with beside the scout's own environment.
    pub env: BTreeMap<String, String>,
    /// Where it answers its health.
    pub health_path: String,
    /// The model files it reads, as the library names them.
    pub files: Vec<String>,
    /// Where the controller reads each of them (`{path, size, dir?}` by its name): the scout reads one in place where its machine has the
    /// same file at that path, and copies none.
    pub in_place: Map<String, Value>,
    /// What this start promises of the machine's memory and the whole of what it will hold there, as a cell's start of the same line
    /// carries it (`ram`: `{reserveMiB, who, why, need}`, the controller's `CellRamPlan::carried`): the scout weighs it as it weighs a
    /// cell's, and sizes the memory scope the engine runs in by it. None where the engine's runner promises nothing.
    pub ram: Option<Map<String, Value>>,
}

/// A card of the machine that an on-demand group switched on holds (#345, the rule of #317 and #333): no trial runs on it, whatever
/// room it has, for the group's own assemblies start on it at a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialHeldCard {
    /// Its index, as `nvidia-smi` numbers it.
    pub card: u32,
    /// The id of the group that holds it.
    pub group: String,
}

impl TrialHeldCard {
    const FIELDS: [&'static str; 2] = ["card", "group"];

    /// As the controller sends it.
    fn json(&self) -> Value {
        json!({"card": self.card, "group": self.group})
    }

    fn read(said: &TrialFields<'_>) -> Result<Self, String> {
        said.only(&Self::FIELDS)?;
        let card = said.count("card")?;
        let card = u32::try_from(card).map_err(|_| format!("trial.heldCards: a card's index, not {card}"))?;
        Ok(Self { card, group: said.text("group")? })
    }
}

/// One trial, as the controller asks it of a machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialPlan {
    /// The engine's id.
    pub engine: String,
    /// The version tried: the folder `~/engines/<engine>/<version>` its install made.
    pub version: String,
    /// The job its request asks, of `TrialAsk::JOBS`.
    pub job: String,
    /// The model it starts on, as the library names it: for the words.
    pub model: String,
    /// The model's id in the request, where the engine's runner names one (`Runner::talk_model`); none where it names none.
    pub talk_model: Option<String>,
    /// How it starts.
    pub start: TrialStart,
    /// What it asks free on a card, MiB: the package's fixed figure, or the model and a margin. None where nothing weighs it — the trial
    /// then asks for a card nobody computes on —, and for an engine on the processor alone, which asks nothing of a card.
    pub need_mib: Option<i64>,
    /// What the engine computes on, as its package says it (#414): a card only, refused with no card that has room and never tried on the
    /// processor; the processor only, tried there whatever room a card has; or a card with room, else the processor.
    pub devices: TrialDevices,
    /// How long it may take to answer its health, seconds.
    pub health_seconds: u64,
    /// How long its request may take, seconds.
    pub ask_seconds: u64,
    /// How its model was chosen, in words: what the caravan knows of what it does, and the models passed over and why (#315). Empty
    /// from a controller of before.
    pub choice: String,
    /// The cards of the machine the trial may not run on (#345): those on-demand groups switched on hold. Empty where no group of the
    /// machine is switched on — and then the plan does not say the field at all (`heldCards`), for a scout before 2.70.0 refuses a plan
    /// by a field it does not know, and a trial with no card held back is one it runs as it always did. A plan that does not say it
    /// holds no card back: a controller of before held none.
    pub held_cards: Vec<TrialHeldCard>,
}

impl TrialPlan {
    /// Where the port goes in the start line: the one a cell's start fills too (the controller's `LlamaArgs::LEASED_PORT`).
    pub const PORT_MARK: &'static str = "{{PORT}}";
    /// Where the version's folder goes in the start line: the scout fills it with the folder its install made.
    pub const HOME_MARK: &'static str = "{{ENGINE_HOME}}";
    /// The longest any wait may be: an hour.
    const MOST_SECONDS: u64 = 3600;
    const FIELDS: [&'static str; 13] = [
        "engine",
        "version",
        "job",
        "model",
        "talkModel",
        "start",
        "needMiB",
        "gpuOnly",
        "cpuOnly",
        "healthSeconds",
        "askSeconds",
        "choice",
        "heldCards",
    ];
    const START: [&'static str; 7] = ["shellLine", "command", "env", "healthPath", "files", "inPlace", "ram"];

    /// `engine@version`: the trial's name in a job's record and in words.
    pub fn tag(&self) -> String {
        format!("{}@{}", self.engine, self.version)
    }

    /// As the controller sends it.
    pub fn json(&self) -> Value {
        let start = &self.start;
        let mut said = json!({
            "engine": self.engine, "version": self.version, "job": self.job, "model": self.model, "talkModel": self.talk_model,
            "start": {
                "shellLine": start.shell_line, "command": start.command, "env": start.env, "healthPath": start.health_path,
                "files": start.files, "inPlace": start.in_place, "ram": start.ram,
            },
            "needMiB": self.need_mib, "healthSeconds": self.health_seconds, "askSeconds": self.ask_seconds, "choice": self.choice,
        });
        if let Some(fields) = said.as_object_mut() {
            self.devices.put(fields);
            if !self.held_cards.is_empty() {
                let held: Vec<Value> = self.held_cards.iter().map(TrialHeldCard::json).collect();
                fields.insert("heldCards".to_string(), Value::Array(held));
            }
        }
        said
    }

    /// The plan `said` says; refused by the place of what is wrong: a field it does not know, a job no request is made for, an engine or
    /// a version that names no folder, a start line with no place for its port, a wait of no length or past an hour.
    pub fn read(said: &Value) -> Result<Self, String> {
        let fields = TrialFields::of("trial", said)?;
        fields.only(&Self::FIELDS)?;
        let (engine, version) = (fields.text("engine")?, fields.text("version")?);
        if !EngineFolder::holds(&engine) || !EngineFolder::holds(&version) {
            return Err(format!("trial.engine, trial.version: name one installed version, not {engine:?} {version:?}"));
        }
        let job = fields.text("job")?;
        if !TrialAsk::JOBS.contains(&job.as_str()) {
            return Err(format!("trial.job: no trial request is made for {job:?}"));
        }
        let plan = Self {
            engine,
            version,
            job,
            model: fields.text("model")?,
            talk_model: fields.optional_text("talkModel")?,
            start: Self::start_of(&fields.table("start")?)?,
            need_mib: fields.optional_count("needMiB")?,
            devices: TrialDevices::read(&fields)?,
            health_seconds: fields.seconds("healthSeconds", Self::MOST_SECONDS)?,
            ask_seconds: fields.seconds("askSeconds", Self::MOST_SECONDS)?,
            choice: fields.words_or_empty("choice")?,
            held_cards: fields.objects("heldCards")?.iter().map(TrialHeldCard::read).collect::<Result<_, _>>()?,
        };
        Ok(plan)
    }

    fn start_of(start: &TrialFields<'_>) -> Result<TrialStart, String> {
        start.only(&Self::START)?;
        let shell_line = start.text("shellLine")?;
        if !shell_line.contains(Self::PORT_MARK) {
            return Err(format!("trial.start.shellLine: no place for the port ({})", Self::PORT_MARK));
        }
        let health_path = start.text("healthPath")?;
        if !health_path.starts_with('/') {
            return Err(format!("trial.start.healthPath: a path from /, not {health_path:?}"));
        }
        Ok(TrialStart {
            shell_line,
            command: start.text("command")?,
            env: start.words_by_name("env")?,
            health_path,
            files: start.words("files")?,
            in_place: start.objects_by_name("inPlace")?,
            ram: start.optional_object("ram")?,
        })
    }
}
