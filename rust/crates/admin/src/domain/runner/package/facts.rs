//! What a package says beside the registry's row, read into owned data: its words of its own, the jobs it does, its licence and the plan
//! a scout installs it from. Reading these leaks nothing: `Forever` is the row's alone (forever.rs), so a package added by link (#224) is
//! read as often as it is asked about, and the catalog's packages once, with their rows.

use super::super::MemoryRule;
use super::linked::GitAddress;
use crate::domain::engine_icon::EngineIcon;
use rules::{Coerce, EnginePlan, EngineSource};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use toml::{Table, Value as Toml};

/// A text in the caravan's languages, as a package says it in its own words: English always, the other
/// languages where the package says them, in the format's order. None said is an empty list, never a text made up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnWords {
    said: Vec<(String, String)>,
}

impl OwnWords {
    /// The words of the table `name` under `[words]`, in the order the package wrote them; none where it said none.
    fn of(words: Option<&Table>, name: &str) -> Self {
        Self::of_table(words.and_then(|words| words.get(name)).and_then(Toml::as_table))
    }

    fn of_table(table: Option<&Table>) -> Self {
        let said =
            table.into_iter().flatten().filter_map(|(code, text)| Some((code.clone(), text.as_str()?.to_string()))).collect();
        Self { said }
    }

    /// Whether the package said these words.
    pub fn said(&self) -> bool {
        !self.said.is_empty()
    }

    /// The words in `code`, else in English — the language a package must say them in; none when it said none.
    pub fn in_language(&self, code: &str) -> Option<&str> {
        let find = |wanted: &str| self.said.iter().find(|(said, _)| said == wanted).map(|(_, text)| text.as_str());
        find(code).or_else(|| find("en"))
    }

    /// `{language: text}` as the browser reads it: the page shows its own language, else English.
    pub fn json(&self) -> Value {
        Value::Object(self.said.iter().map(|(code, text)| (code.clone(), json!(text))).collect::<Map<String, Value>>())
    }
}

/// A version its authors published past the one the package's source pins (`[[newer]]`): its word, the day it came out, what is new in
/// it where the package says, and for a package from an archive the archive of that version and its SHA-256 (#306). The format holds it to
/// be no version the source pins, to name a folder, to name its archive and its sum together and only beside `[source.archive]`
/// (`InstallReading::newer`), and keeps a frozen package from naming any (`[frozen]` excludes `[[newer]]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewerVersion {
    /// The version, as the source would name it: the folder of its install.
    pub version: String,
    /// The day it came out, as TOML writes a day: `2026-11-20`.
    pub date: String,
    /// What is new in it; none where the package says nothing.
    pub notes: Option<String>,
    /// The archive of this version and its SHA-256, an archive's version only; none where the package names none, and then the version is
    /// offered and not installed: an archive is installed only at a sum the package pins.
    pub archive: Option<(String, String)>,
}

impl NewerVersion {
    /// The versions of `doc`'s `[[newer]]`, in the order the package wrote them; none where it says none.
    fn all(doc: &Table) -> Vec<Self> {
        let said = doc.get("newer").and_then(Toml::as_array).into_iter().flatten();
        said.filter_map(|newer| {
            let text = |name: &str| newer.get(name).and_then(Toml::as_str).map(str::to_string);
            // The format makes each say its version and its day (schema.rs): one that does not was refused before this.
            let date = newer.get("date").and_then(Toml::as_datetime).map(ToString::to_string)?;
            Some(Self { version: text("version")?, date, notes: text("notes"), archive: text("url").zip(text("sha256")) })
        })
        .collect()
    }

    /// As the page reads it: its day as `released` — a day the package quotes, which no clock works out —, the archive by its address
    /// alone: the sum is the package's to hold, and the plan's.
    pub fn json(&self) -> Value {
        let url = self.archive.as_ref().map(|(url, _)| url.as_str());
        json!({"version": self.version, "released": self.date, "notes": self.notes, "archive": url})
    }
}

/// What a package says beside its row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageFacts {
    /// The engine's id.
    pub id: String,
    /// Its icon; none where the package says none.
    pub icon: Option<String>,
    /// A validated, compiled-in package image. Linked images travel with the addition.
    pub icon_image: Option<EngineIcon>,
    /// What it does, in the jobs' vocabulary (`ModelJobs::JOBS`); empty where the package does not say, which names no job.
    pub jobs: Vec<String>,
    /// The fields of `[words]` that name a word of the caravan's dictionary (`label_key`, …): a package of the catalog's.
    pub keys: Vec<String>,
    /// Its name in its own words.
    pub name: OwnWords,
    /// What it is, in its own words.
    pub about: OwnWords,
    /// What the engine does well, in its own words.
    pub benefits: OwnWords,
    /// What the engine costs or cannot do.
    pub minus: OwnWords,
    /// What the engine needs in order to run.
    pub needs: OwnWords,
    /// Help for the config fields the package names.
    pub fields: BTreeMap<String, OwnWords>,
    /// Its licence as an SPDX expression; none where the package says none.
    pub license: Option<String>,
    /// What it says of the licences of the models it runs.
    pub license_models: Option<String>,
    /// Validated window and concurrency fields for a linked package's version trial.
    pub trial: Option<(String, String)>,
    /// The plan a scout installs it from; none for a package that says no source.
    pub plan: Option<EnginePlan>,
    /// The repository the engine is made in (`engine.repository`), whatever the package installs it from; none where it says none.
    pub repository: Option<String>,
    /// Why the package stays on the version its source pins (`[frozen]`), in its words: a frozen package names no version to move to,
    /// which the format holds (`[frozen]` excludes `[[newer]]`). None for a package that moves on with its engine.
    pub frozen: Option<String>,
    /// The versions its authors published past the pinned one (`[[newer]]`), in the package's order; none said is none.
    pub newer: Vec<NewerVersion>,
    /// How what a version takes is weighed (`[memory]`); none where the package says no rule, and the trial's figure stands for it.
    pub memory: Option<MemoryRule>,
}

impl PackageFacts {
    /// The package's own words on a browser row. A package without them keeps its dictionary keys.
    pub(crate) fn say_words(&self, row: &mut Value) {
        let mut words: Map<String, Value> =
            [("name", &self.name), ("benefits", &self.benefits), ("minus", &self.minus), ("needs", &self.needs)]
                .into_iter()
                .filter(|(_, text)| text.said())
                .map(|(name, text)| (name.to_string(), text.json()))
                .collect();
        if !self.fields.is_empty() {
            let fields: Map<String, Value> = self.fields.iter().map(|(name, text)| (name.clone(), text.json())).collect();
            words.insert("fields".into(), Value::Object(fields));
        }
        if !words.is_empty() {
            Coerce::put(row, "words", Value::Object(words));
        }
    }

    /// What the engine does, on a browser row: `jobs`, the vocabulary's words of `engine.jobs` in its order (#363) — what the board's
    /// chips and /engines read for a cell that says nothing of itself. A package of the catalog's row and a package added by link's say
    /// it by this one rule (#451).
    pub(crate) fn say_jobs(&self, row: &mut Value) {
        Coerce::put(row, "jobs", json!(crate::common::model_jobs::ModelJobs::of_words(&self.jobs)));
    }

    /// The words of a package that says not what its engine does.
    const JOBS_UNSAID: &'static str = "the package says not what the engine does: a trial asks it nothing";

    /// What a package lacks where it says not what its engine does (`engine.jobs` empty, which a package added by link may), in words:
    /// the gap /engines writes in that field, and the refusal of the engine's trial, which has nothing to ask it (#451) — one sentence in
    /// both places, not an empty list of jobs. None for a package that says its jobs.
    pub fn jobs_unsaid(&self) -> Option<&'static str> {
        self.jobs.is_empty().then_some(Self::JOBS_UNSAID)
    }

    /// The facts of `doc`, a package of the engine `id` held to the format already, with its `plan`.
    pub(super) fn of(doc: &Table, id: &str, plan: Option<EnginePlan>, memory: Option<MemoryRule>) -> Self {
        let table = |name: &str| doc.get(name).and_then(Toml::as_table);
        let text =
            |section: &str, name: &str| table(section).and_then(|part| part.get(name)).and_then(Toml::as_str).map(str::to_string);
        let words = table("words");
        let jobs = table("engine").and_then(|engine| engine.get("jobs")).and_then(Toml::as_array);
        Self {
            id: id.to_string(),
            icon: text("engine", "icon"),
            icon_image: None,
            jobs: jobs.into_iter().flatten().filter_map(Toml::as_str).map(str::to_string).collect(),
            keys: words.into_iter().flatten().filter(|(_, said)| said.is_str()).map(|(name, _)| name.clone()).collect(),
            name: OwnWords::of(words, "name"),
            about: OwnWords::of(words, "about"),
            benefits: OwnWords::of(words, "benefits"),
            minus: OwnWords::of(words, "minus"),
            needs: OwnWords::of(words, "needs"),
            fields: words
                .and_then(|words| words.get("fields"))
                .and_then(Toml::as_table)
                .into_iter()
                .flatten()
                .map(|(name, text)| (name.clone(), OwnWords::of_table(text.as_table())))
                .collect(),
            license: text("license", "spdx"),
            license_models: text("license", "models"),
            trial: text("trial", "context_field").zip(text("trial", "parallel_field")),
            plan,
            repository: text("engine", "repository"),
            frozen: text("frozen", "why"),
            newer: NewerVersion::all(doc),
            memory,
        }
    }

    /// The version a scout would install: its source's; none for a package that says no source.
    pub fn version(&self) -> Option<&str> {
        self.plan.as_ref().map(EnginePlan::version)
    }

    /// Whether `text` is written as a package writes its licence (`license.spdx`): the form a consent to the licence of another version
    /// of the engine is held to (#306), by the format's own reading of the kind.
    pub fn licence_reads(text: &str) -> bool {
        super::kind::Kind::Spdx.holds(text)
    }

    /// Whether a link to `url` is a link to this engine (#224): to the repository it installs from (`[source.git]`), or to the one it is
    /// made in (`engine.repository`) — so a link finds a package that installs from git, from an archive or from pip by one rule, the
    /// address written either way (`GitAddress`).
    pub fn made_at(&self, url: &str) -> bool {
        let source = match self.plan.as_ref().map(|plan| &plan.source) {
            Some(EngineSource::Git { url: own, .. }) => Some(own.as_str()),
            _ => None,
        };
        [source, self.repository.as_deref()].into_iter().flatten().any(|own| GitAddress::same(own, url))
    }
}
