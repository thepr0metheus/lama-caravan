//! How a trial went, as the scout says it when the trial ends and the controller keeps it per machine, engine and version. What was
//! not measured is said as not weighed (null), never as 0: a card the trial never read is no empty card.

use super::fields::TrialFields;
use crate::engine_install::EngineFolder;
use serde_json::{Value, json};

/// The end of a trial, in one word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialState {
    /// The engine started on the version's folder, answered its health and the request of its job, and no cache outside the library grew.
    Passed,
    /// It did not: the words say where it stopped.
    Failed,
    /// The trial did not start the engine: no trial model, no room on any card, no request for its job — said in words. Nothing about
    /// the engine is known by it.
    Refused,
}

impl TrialState {
    /// The states, by their words.
    pub const ALL: [Self; 3] = [Self::Passed, Self::Failed, Self::Refused];

    /// Its word.
    pub fn word(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Refused => "refused",
        }
    }

    /// The state a word names.
    pub fn of(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.word() == word)
    }
}

/// Where the engine ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrialOn {
    /// On one card, the only one it saw (`CUDA_VISIBLE_DEVICES`).
    Card {
        /// The card's index, as `nvidia-smi` numbers it.
        index: i64,
        /// Its model, as `nvidia-smi` names it: no machine's name.
        name: String,
    },
    /// On the processor, no card shown to it: its package does not say it needs one, and no card had room.
    Cpu,
}

impl TrialOn {
    /// As a verdict writes it, and a scout's status of the trial that runs (#362).
    pub fn json(&self) -> Value {
        match self {
            Self::Card { index, name } => json!({"card": index, "name": name}),
            Self::Cpu => json!({"cpu": true}),
        }
    }

    /// Where the trial that runs now runs, as its scout's status says it (`engineTrial.on`, #362): the shape of the verdict's `on`, read
    /// by the same rule. Refused by the place of what is wrong.
    pub fn of(said: &Value) -> Result<Self, String> {
        Self::read(&TrialFields::of("on", said)?)
    }

    fn read(fields: &TrialFields<'_>) -> Result<Self, String> {
        fields.only(&["card", "name", "cpu"])?;
        match fields.optional_count("card")? {
            Some(index) => Ok(Self::Card { index, name: fields.words_or_empty("name")? }),
            None if fields.flag("cpu")? => Ok(Self::Cpu),
            None => Err("trial.on: a card or the processor".to_string()),
        }
    }
}

/// What the trial weighed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrialFigures {
    /// Seconds from the start to its first healthy answer; none where it never answered.
    pub health_seconds: Option<f64>,
    /// Seconds its request took; none where none was asked or none came back.
    pub ask_seconds: Option<f64>,
    /// Each card's memory the engine's processes held at their peak, `(index, MiB)`; none where no card was read — on the processor,
    /// or a machine whose `nvidia-smi` did not answer.
    pub vram_mib: Option<Vec<(i64, i64)>>,
    /// The memory of the machine its processes held at their peak, MiB; none where `ps` did not answer.
    pub ram_mib: Option<i64>,
}

impl TrialFigures {
    fn json(&self) -> Value {
        let cards = self
            .vram_mib
            .as_ref()
            .map(|cards| cards.iter().map(|(card, mib)| json!({"card": card, "mib": mib})).collect::<Vec<Value>>());
        json!({"healthSeconds": self.health_seconds, "askSeconds": self.ask_seconds, "vramMiB": cards, "ramMiB": self.ram_mib})
    }

    fn read(fields: &TrialFields<'_>) -> Result<Self, String> {
        fields.only(&["healthSeconds", "askSeconds", "vramMiB", "ramMiB"])?;
        let vram = match fields.optional_table_list("vramMiB")? {
            None => None,
            Some(cards) => Some(
                cards
                    .iter()
                    .map(|card| {
                        card.only(&["card", "mib"])?;
                        Ok((card.count("card")?, card.count("mib")?))
                    })
                    .collect::<Result<Vec<_>, String>>()?,
            ),
        };
        Ok(Self {
            health_seconds: fields.optional_duration("healthSeconds")?,
            ask_seconds: fields.optional_duration("askSeconds")?,
            vram_mib: vram,
            ram_mib: fields.optional_count("ramMiB")?,
        })
    }
}

/// A cache outside the library, as the trial left it: grown by what, or not weighed, and what the growth is. Only a model the engine
/// downloaded by itself fails a trial — the issue's words are «движок, который качает сам»: a compiler's kernels, a package manager's
/// wheels are no download, and a version whose engine builds them at its first start is said and allowed (decided 2026-11-30).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialCache {
    /// The folder, from the scout's home: `~/.cache/huggingface`.
    pub folder: String,
    /// How many bytes it grew by; none where it could not be weighed before or after.
    pub grew_bytes: Option<i64>,
    /// Whether what came there is a model the engine downloaded by itself: a cache of models grew, or model weights came to another.
    pub download: bool,
    /// What the growth is, in words: `a cache of models`, `model weights: model.safetensors (120.0 MiB)`, `compile cache, allowed`.
    pub said: String,
}

impl TrialCache {
    /// The cache in words: `~/.cache/vllm grew by 312.0 MiB: compile cache, allowed`; one not weighed says only what it is.
    pub fn words(&self) -> String {
        match self.grew_bytes {
            Some(bytes) => format!("{} grew by {:.1} MiB: {}", self.folder, bytes as f64 / 1_048_576.0, self.said),
            None => format!("{}: {}", self.folder, self.said),
        }
    }

    fn json(&self) -> Value {
        json!({"folder": self.folder, "grewBytes": self.grew_bytes, "download": self.download, "said": self.said})
    }
}

/// How one trial went.
#[derive(Debug, Clone, PartialEq)]
pub struct TrialVerdict {
    /// The engine.
    pub engine: String,
    /// The version tried.
    pub version: String,
    /// The job its request asked.
    pub job: String,
    /// The model it started on.
    pub model: String,
    /// How it ended.
    pub state: TrialState,
    /// Why it failed or was refused, in words; empty for a trial that passed.
    pub why: String,
    /// When it started and ended, epoch seconds.
    pub started_at: i64,
    /// When it ended.
    pub ended_at: i64,
    /// Where the engine ran; none where it was refused before it ran.
    pub on: Option<TrialOn>,
    /// What was weighed.
    pub figures: TrialFigures,
    /// The caches outside the library that grew during the trial, or could not be weighed; none of them is an empty list.
    pub caches: Vec<TrialCache>,
    /// What the engine answered, in a few words; empty where it answered nothing.
    pub answer: String,
    /// The last lines of the engine's output.
    pub log: Vec<String>,
}

impl TrialVerdict {
    /// The most lines of the engine's output a verdict keeps.
    pub const LOG_LINES: usize = 40;
    const FIELDS: [&'static str; 14] = [
        "engine",
        "version",
        "job",
        "model",
        "state",
        "why",
        "startedAt",
        "endedAt",
        "on",
        "figures",
        "caches",
        "answer",
        "log",
        "tag",
    ];

    /// `engine@version`.
    pub fn tag(&self) -> String {
        format!("{}@{}", self.engine, self.version)
    }

    /// As the scout writes it and the controller keeps it.
    pub fn json(&self) -> Value {
        let caches: Vec<Value> = self.caches.iter().map(TrialCache::json).collect();
        json!({
            "engine": self.engine, "version": self.version, "tag": self.tag(), "job": self.job, "model": self.model,
            "state": self.state.word(), "why": self.why, "startedAt": self.started_at, "endedAt": self.ended_at,
            "on": self.on.as_ref().map(TrialOn::json), "figures": self.figures.json(), "caches": caches, "answer": self.answer,
            "log": self.log,
        })
    }

    /// The verdict `said` says; refused by the place of what is wrong. A trial that passed says no reason; one that did not says one.
    pub fn read(said: &Value) -> Result<Self, String> {
        let fields = TrialFields::of("verdict", said)?;
        fields.only(&Self::FIELDS)?;
        let (engine, version) = (fields.text("engine")?, fields.text("version")?);
        if !EngineFolder::holds(&engine) || !EngineFolder::holds(&version) {
            return Err(format!("verdict.engine, verdict.version: name one installed version, not {engine:?} {version:?}"));
        }
        let word = fields.text("state")?;
        let state = TrialState::of(&word).ok_or_else(|| format!("verdict.state: passed, failed or refused, not {word:?}"))?;
        let why = fields.words_or_empty("why")?;
        if (state == TrialState::Passed) != why.trim().is_empty() {
            return Err("verdict.why: a reason for a trial that did not pass, and none for one that did".to_string());
        }
        let caches = fields.objects("caches")?.iter().map(Self::cache).collect::<Result<Vec<_>, String>>()?;
        let mut log = fields.words("log")?;
        log.truncate(Self::LOG_LINES);
        Ok(Self {
            engine,
            version,
            job: fields.words_or_empty("job")?,
            model: fields.words_or_empty("model")?,
            state,
            why,
            started_at: fields.count("startedAt")?,
            ended_at: fields.count("endedAt")?,
            on: fields.optional_table("on")?.map(|on| TrialOn::read(&on)).transpose()?,
            figures: fields
                .optional_table("figures")?
                .map_or_else(|| Ok(TrialFigures::default()), |part| TrialFigures::read(&part))?,
            caches,
            answer: fields.words_or_empty("answer")?,
            log,
        })
    }

    fn cache(fields: &TrialFields<'_>) -> Result<TrialCache, String> {
        fields.only(&["folder", "grewBytes", "download", "said"])?;
        Ok(TrialCache {
            folder: fields.text("folder")?,
            grew_bytes: fields.optional_count("grewBytes")?,
            download: fields.flag("download")?,
            said: fields.text("said")?,
        })
    }
}
