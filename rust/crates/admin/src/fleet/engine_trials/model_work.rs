//! What the caravan knows a model of its library does, for the model a trial picks (#313). The smallest GGUF of a library was an
//! embedding model, and a chat trial of llama.cpp asked it for a chat: the trial failed a good version, and #223's gate hid it from new
//! assemblies.
//!
//! A model's job is known two ways, and its name is neither. By an assembly of the fleet that runs a file of the model's folder of the
//! library (`ModelNotes::model_of`, the folder the owner's notes and ratings are kept by too): its jobs as the vocabulary reads its
//! settings (`ModelJobs::cell_jobs`: the embeddings switch, its runner, `CELL_KIND`). And by packages whose declarations match its file
//! (`ModelKinds::evidence`). A generic GGUF or checkpoint with no matching declaration says
//! nothing of its job: only an assembly tells an embedding model from a chat there. The controller keeps no job of a model of its
//! library beside these — its notes are words, ratings and the engines marked for it, and an engine is no job.
//!
//! Two assemblies may say two jobs of one model, and one of them rules the model out (#315): one ran an embedding model's Q8_0 file as a
//! chat, another its f16 file as embeddings, and the trial believed the chat, which answered «user友友 user:user:…». A model any assembly
//! makes embeddings with is no chat model for a trial, whatever another assembly does with it; the plan says each model passed over so.

use crate::common::model_jobs::ModelJobs;
use crate::domain::aliases::BuildRoles;
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::RunnerRegistry;
use crate::domain::trial_models::ModelKinds;
use crate::fleet::launch::LaunchScript;
use crate::fleet::server_cells::RunMeasure;
use crate::models::model_tables::ModelTables;
use crate::models::notes::ModelNotes;
use crate::store::base::Document;
use rules::{Coerce, TrialAsk};
use serde_json::Value;
use std::collections::BTreeMap;

/// How well the caravan knows that a model does a job, the best last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Knowledge {
    /// Nothing says it does: its file claims no runner that does, and no assembly of the job runs it.
    Unknown,
    /// Its file is of a runner's kind that does the job, or an assembly of the job runs it and no run of it was measured ready.
    Known,
    /// An assembly of the job runs it, and a run of it was measured ready (#301).
    Working,
}

/// How a trial of one engine stands on a model, the best last: whether an assembly of that very engine runs it, then how well the caravan
/// knows the model does the job. A trial picks in this order (#318): a model its own engine's assemblies run is one this engine reads,
/// where a model only another engine runs may not be — PrismML's fork was tried on the Inkling an assembly of llama.cpp ran, and ended
/// before its health, and the version it judged was sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Footing {
    /// An assembly of the trial's engine runs the model for the job, or the engine declares support for its file.
    own: bool,
    /// How well the caravan knows the model does the job.
    knowledge: Knowledge,
}

/// One assembly's word on its model: which assembly, of which engine, what it does, and whether a run of it was measured ready.
struct AssemblyWord {
    cell: String,
    runner: String,
    jobs: Vec<&'static str>,
    worked: bool,
    unknown_embedding: bool,
}

/// The model a trial starts on, and the words of how it was chosen: what the caravan knows of it, and the models passed over.
pub struct TrialModel<'r> {
    /// Its row of the library.
    pub row: &'r Value,
    /// How it was chosen, for the plan (`TrialPlan::choice`).
    pub words: String,
}

/// The exact engine build under trial and a library file it already passed a trial with on this machine.
pub(super) struct TrialBuild<'a> {
    pub(super) engine: &'a str,
    pub(super) version: &'a str,
    pub(super) passed_model: Option<&'a str>,
}

impl TrialBuild<'_> {
    /// Why the file needs build-specific evidence before an unattended trial can judge the engine with it.
    fn unproven(&self, kinds: &ModelKinds<'_>, row: &Value) -> Option<String> {
        let path = row.get("path")?.as_str()?;
        (self.passed_model != Some(path) && kinds.needs_build_proof(row, self.engine))
            .then(|| format!("{path}: compatibility with {} {} has not been confirmed", self.engine, self.version))
    }
}

/// What the assemblies of the fleet say of their models.
pub struct ModelWork<'a> {
    /// By the model: its folder of the library, or its path where it lies in none.
    by_model: BTreeMap<String, Vec<AssemblyWord>>,
    kinds: ModelKinds<'a>,
    /// What each runner does: its package's words (`RunnerRegistry::package_jobs`).
    registry: &'a RunnerRegistry,
    models_root: String,
}

impl<'a> ModelWork<'a> {
    /// The jobs an assembly that runs a model for one of them rules the model out of a trial of: `(the trial's job, the ruling job)`.
    /// A model an assembly makes embeddings with is no chat model: run as a chat, it answers words that answer nothing (#315).
    const RULED_OUT: [(&'static str, &'static str); 1] = [("llm", "embed")];

    /// An unreadable build is no evidence of a job. It can still rule its entire model folder out of chat.
    fn embedding(doc: &Document, registry: &RunnerRegistry, slot: &Value) -> Option<bool> {
        if slot.get("values").is_none_or(Value::is_null) {
            return LaunchScript::legacy_embedding(slot);
        }
        if EngineIds::kept_number(slot).is_null() {
            return None;
        }
        let config = EngineIds::slot_config(doc, registry, slot);
        let roles = BuildRoles::of(registry.for_config(&config).row(), &config);
        if !roles.on_values() {
            return None;
        }
        match roles.word(rules::AliasRole::EmbeddingMode).as_deref() {
            Some("true") => Some(true),
            Some("false") | None => Some(false),
            Some(_) => None,
        }
    }

    /// The assemblies of `doc`, each by the model its runner's field names — a speech runner's by the library folder its word names —,
    /// with the jobs the vocabulary reads off its settings. An assembly that names no model, or does nothing the vocabulary names, says
    /// nothing of one.
    pub fn read(doc: &Document, registry: &'a RunnerRegistry, models_root: &str) -> Self {
        let slots = doc.get("topology").and_then(|topology| topology.get("serverSlots")).and_then(Value::as_object);
        let mut by_model: BTreeMap<String, Vec<AssemblyWord>> = BTreeMap::new();
        for (cell, slot) in slots.into_iter().flatten() {
            let Some(config) = slot.get("config").filter(|config| config.is_object()) else {
                continue;
            };
            let runner = ModelJobs::cell_runner_id(Some(config));
            let path = Self::model_of(registry, &runner, &BuildFields::of_value(config));
            let package_jobs = registry.package_jobs(&runner);
            let (jobs, unknown_embedding) = if registry.get(&runner).starts_from_commands() {
                match Self::embedding(doc, registry, slot) {
                    Some(true) => (vec!["embed"], false),
                    Some(false) => (package_jobs, false),
                    None => (Vec::new(), true),
                }
            } else {
                (ModelJobs::cell_jobs(&package_jobs, None, Some(config)), false)
            };
            if path.is_empty() || (jobs.is_empty() && !unknown_embedding) {
                continue;
            }
            let word = AssemblyWord { cell: cell.clone(), runner, jobs, unknown_embedding, worked: RunMeasure::got_ready(slot) };
            by_model.entry(Self::key(&path, models_root)).or_default().push(word);
        }
        Self { by_model, kinds: ModelKinds::of(registry), registry, models_root: models_root.to_string() }
    }

    /// The model an assembly of `runner` runs by `config`, "" for none named.
    fn model_of(registry: &RunnerRegistry, runner: &str, config: &BuildFields) -> String {
        let row = registry.get(runner).row();
        if let Some(model) = ModelTables::of(row, config) {
            return model.folder().to_string();
        }
        row.model_field.map_or_else(String::new, |field| Coerce::stripped(config.get_named(field)))
    }

    /// The model a path is of: its folder of the library, or the path itself where it lies in no folder.
    fn key(path: &str, models_root: &str) -> String {
        let folder = ModelNotes::model_of(path, models_root);
        if folder.is_empty() { Coerce::strip(path).to_string() } else { folder }
    }

    /// The assemblies' words on the model of `row`.
    fn words_on(&self, row: &Value) -> (String, &[AssemblyWord]) {
        let key = Self::key(&Coerce::text(row.get("path")), &self.models_root);
        let words = self.by_model.get(&key).map_or(&[][..], Vec::as_slice);
        (key, words)
    }

    /// How a trial of `engine` stands on `row` for `job`, and by what, in words: the assembly that says it best — of this engine before
    /// another's, a run measured ready before none (#318) —, else the packages whose declarations match the file.
    fn known(&self, row: &Value, job: &str, engine: &str) -> (Footing, String) {
        let doing = TrialAsk::doing(job).unwrap_or(job); // absent-ok: a job of no trial request says its own word.
        let (_, words) = self.words_on(row);
        let runs = words.iter().filter(|word| word.jobs.contains(&job));
        if let Some(word) = runs.max_by_key(|word| (word.runner == engine, word.worked)) {
            let (knowledge, ready) =
                if word.worked { (Knowledge::Working, ", and a run of it got ready") } else { (Knowledge::Known, "") };
            let footing = Footing { own: word.runner == engine, knowledge };
            return (footing, format!("{} runs it to {doing}{ready}", word.cell));
        }
        let declared = self
            .kinds
            .evidence(row)
            .into_iter()
            .filter(|runner| self.registry.package_jobs(runner).contains(&job))
            .min_by_key(|runner| (*runner != engine, *runner));
        if let Some(runner) = declared {
            return (
                Footing { own: runner == engine, knowledge: Knowledge::Known },
                format!("{runner} declares support for its file and does it"),
            );
        }
        (Footing { own: false, knowledge: Knowledge::Unknown }, String::new())
    }

    /// Why the model of `row` is no model for a trial of `job`, in words: the assemblies that run it for a job that rules it out
    /// (`RULED_OUT`); none where none does.
    fn ruled_out(&self, row: &Value, job: &str) -> Option<String> {
        let (_, ruling) = Self::RULED_OUT.iter().find(|(trial, _)| *trial == job)?;
        let (key, words) = self.words_on(row);
        if let Some(word) = words.iter().find(|word| word.unknown_embedding) {
            return Some(format!("{key}: embedding mode of {} is unknown, choose another model for chat", word.cell));
        }
        let cells: Vec<&str> = words.iter().filter(|word| word.jobs.contains(ruling)).map(|word| word.cell.as_str()).collect();
        let (doing, ruled) = (TrialAsk::doing(job)?, TrialAsk::doing(ruling)?);
        (!cells.is_empty()).then(|| {
            format!(
                "{key}, which {} runs to {ruled}: no model to {doing} for a trial, whatever another assembly does with it",
                cells.join(", ")
            )
        })
    }

    /// The model of `rows` a trial of `engine` for `job` starts on, of one of `kinds`: of those the caravan knows to do the job and no
    /// assembly rules out, one an assembly of this engine runs first (#318), then one a working assembly runs, the smallest of them; else
    /// the words of why there is none. Never a model whose job is not known: a trial that guessed would judge a version by a model that
    /// does another job. The words name each model passed over.
    pub(super) fn pick<'r>(
        &self,
        rows: &'r [Value],
        kinds: &[&str],
        job: &str,
        build: TrialBuild<'_>,
    ) -> Result<TrialModel<'r>, String> {
        let mut best: Option<(Footing, i64, &'r Value, String)> = None;
        let mut passed: Vec<String> = Vec::new();
        let mut of_kind = false;
        for row in rows.iter().filter(|row| self.kinds.takes(row, build.engine, kinds)) {
            let Some(size) = ModelKinds::size(row) else {
                continue;
            };
            of_kind = true;
            if let Some(why) = build.unproven(&self.kinds, row) {
                passed.push(why);
                continue;
            }
            let (known, words) = self.known(row, job, build.engine);
            if known.knowledge == Knowledge::Unknown
                && !(job == "llm" && self.words_on(row).1.iter().any(|word| word.unknown_embedding))
            {
                continue;
            }
            if let Some(why) = self.ruled_out(row, job) {
                if !passed.contains(&why) {
                    passed.push(why);
                }
                continue;
            }
            if best.as_ref().is_none_or(|(was, smallest, ..)| known > *was || (known == *was && size < *smallest)) {
                best = Some((known, size, row, words));
            }
        }
        let passed = if passed.is_empty() { String::new() } else { format!("; passed over: {}", passed.join("; ")) };
        if let Some((_, _, row, words)) = best {
            return Ok(TrialModel { row, words: format!("{words}{passed}") });
        }
        let kinds = kinds.join(", ");
        if !of_kind {
            return Err(format!("no trial model for {kinds} in the library: a trial downloads none"));
        }
        let doing = TrialAsk::doing(job).unwrap_or(job); // absent-ok: a job of no trial request says its own word.
        if !passed.is_empty() {
            return Err(format!("no model in the library is known to {doing} — a trial does not guess{passed}"));
        }
        Err(format!(
            "no model in the library is known to {doing}: no assembly of the caravan runs one of its {kinds} models for it, and their files do not say what they do — a trial does not guess"
        ))
    }
}
