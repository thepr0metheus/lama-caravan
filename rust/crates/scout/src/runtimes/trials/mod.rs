//! The trial runs of the engines this scout installed (issue #223, docs/engine-packages.md «Пробный запуск»): the acceptance a version
//! passes before assemblies use it. The controller plans a trial (`rules::TrialPlan`) — the line a cell of the engine would start, on the
//! version's folder, a small model of the library, the request of its job — and the scout runs it here as a job of its own: one at a time,
//! its lines followed as an install's are, its verdict (`rules::TrialVerdict`) kept beside the job until the next trial and said in every
//! report, so that the controller keeps it whether or not a page watched. While it runs, every report says where, once it chose (`on`,
//! #362). An install the controller hands a trial with starts it as soon as the version is installed whole (`EngineInstalls::install`).
//!
//! A trial disturbs nothing that runs: it starts the engine only on a card with room for it, shown that card alone, or on the processor
//! when the package does not say it needs a card; only where the machine's memory has room for what a cell of its start would hold, and
//! inside the memory scope such a cell runs in (`EngineRam`); it copies no model; and it ends the engine's whole group when it is done.
//! One a scout of before left running when it stopped is ended when this one starts (`sweep`).

mod caches;
mod engine;
mod gauge;
mod room;
#[cfg(test)]
mod tests;
mod work;

pub use caches::TrialCaches;
pub use engine::TrialEngine;
use room::PlaceNow;
pub use room::{TrialCard, TrialPlace, TrialRoom};

use super::engine_ram::EngineRam;
use super::installs::EngineShelf;
use crate::cells::Cells;
use crate::commands::Commands;
use crate::config::ScoutConfig;
use crate::errors::AppError;
use crate::http_client::HttpClient;
use crate::log::Log;
use crate::models::ModelFetcher;
use crate::process::HostProcesses;
use crate::runtimes::job::BackgroundJob;
use os::Signals;
use os::clock::Clock;
use rules::{Coerce, TrialPlan};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use work::TrialWork;

/// Where this machine holds a model file a trial names, read where it lies: the trial copies none.
pub trait TrialModels: Send + Sync {
    /// The file `raw` of the library, where the controller reads it as `hint` says: at the same path here, or a copy this scout's cache
    /// holds already; none where the machine would have to copy it.
    fn held(&self, raw: &str, hint: Option<&Value>) -> Option<PathBuf>;
    /// The fields a request to the controller carries: what the launcher's files are fetched with.
    fn fields(&self) -> Vec<(&'static str, String)>;
    /// The caravan's own folders, which no cache weighing counts: the model cache.
    fn skipped(&self) -> Vec<PathBuf>;
}

impl TrialModels for ModelFetcher {
    /// Where the model lies on this machine, in this order: at the controller's own path; in the library this machine mounts
    /// (`libraryHere`), for the controller's path is its own — a machine that mounts the library elsewhere refused every trial
    /// (#311); a copy this scout's cache holds already. A file of another size than the controller's is another model, wherever it lies.
    fn held(&self, raw: &str, hint: Option<&Value>) -> Option<PathBuf> {
        let size = hint.map_or(0, |hint| Coerce::int_or_zero(hint.get("size")).unwrap_or(0)); // absent-ok: a hint of no size says nothing to differ from.
        let same =
            |path: &Path| std::fs::metadata(path).is_ok_and(|meta| meta.is_dir() || size == 0 || meta.len() == size as u64);
        Self::in_place(raw, hint)
            .or_else(|| self.off.library().map(|library| library.join(raw)).filter(|path| same(path)))
            .or_else(|| Some(self.cache_dir().join(raw)).filter(|path| same(path)))
    }

    fn fields(&self) -> Vec<(&'static str, String)> {
        self.token_fields()
    }

    fn skipped(&self) -> Vec<PathBuf> {
        vec![self.cache_dir()]
    }
}

/// What a trial needs of the scout.
pub struct TrialParts {
    /// The installs: a version's folder and its mark.
    pub shelf: Arc<EngineShelf>,
    /// Where the machine holds a model.
    pub models: Arc<dyn TrialModels>,
    /// The questions to the machine's tools: `nvidia-smi`, `ps`.
    pub commands: Arc<dyn Commands>,
    /// How the engine and the controller are asked.
    pub http: Arc<HttpClient>,
    /// The clocks.
    pub clock: Arc<dyn Clock>,
    /// What the scout runs with: the engine's environment, the start's over it, and where its caches lie.
    pub environment: BTreeMap<String, String>,
    /// The settings: the controller's address.
    pub config: Arc<ScoutConfig>,
    /// The home of the scout's user: the caches weighed, the launcher's files.
    pub home: PathBuf,
    /// The scout's own folder, the mark of whose the engine is (`HostProcesses::HOME_ENV`).
    pub scout_home: String,
    /// The file the engine writes its output to.
    pub log: PathBuf,
    /// The folder the engine may fill with what it makes from its model, as a cell's scratch folder is (`CARAVAN_CELL_SCRATCH`): emptied
    /// at the trial's start, removed at its end. Without it a launcher writes under `~/.cache`, and the trial would read its own pack as
    /// a download.
    pub scratch: PathBuf,
    /// Whether this is Linux: where `nvidia-smi` and `/proc` are asked.
    pub linux: bool,
    /// The questions to the host's processes: what a scout of before left of a trial.
    pub processes: HostProcesses,
    /// The machine's memory, as the cells' starts weigh it, and the scope they run in.
    pub ram: EngineRam,
}

impl TrialParts {
    /// The parts of the trials on the machine of `cells`, of the versions on `shelf`: a model found where the cells' cache and the
    /// library hold it, the engine started with what the scout runs with, its output beside the installs (`EngineTrials::log_in`).
    pub fn of_cells(cells: &Cells, shelf: Arc<EngineShelf>) -> Self {
        let home = cells.paths.home.clone();
        Self {
            shelf,
            models: Arc::clone(&cells.models) as Arc<dyn TrialModels>,
            commands: Arc::clone(&cells.commands),
            http: Arc::clone(&cells.http),
            clock: Arc::clone(&cells.clock),
            environment: std::env::vars().collect(),
            config: Arc::clone(&cells.config),
            scout_home: cells.processes.scout_home().to_string(),
            log: EngineTrials::log_in(&home.join("engines")),
            scratch: EngineTrials::scratch_in(&home.join("engines")),
            home,
            linux: cfg!(target_os = "linux"),
            processes: cells.processes.clone(),
            ram: EngineRam { table: Arc::clone(&cells.table) },
        }
    }
}

/// The trials of this machine.
pub struct EngineTrials {
    parts: Arc<TrialParts>,
    job: BackgroundJob,
    /// The verdict of the last trial, once it ended; none while one runs or before the first.
    verdict: Arc<Mutex<Option<Value>>>,
    /// Where the trial that runs now runs, once it chose (#362).
    place: PlaceNow,
}

impl EngineTrials {
    /// The trials of these parts.
    pub fn new(parts: TrialParts) -> Self {
        let job = BackgroundJob::new("engine-trial", "a trial is already running", Arc::clone(&parts.clock));
        Self { parts: Arc::new(parts), job, verdict: Arc::new(Mutex::new(None)), place: PlaceNow::default() }
    }

    /// `{trial}`: the trial of a version installed here (`rules::TrialPlan`), started; the job's status at once. Refused: no plan, one that
    /// does not read (400), an install running (`installing`, its tag), a trial running (409).
    pub fn start(&self, body: &Map<String, Value>, installing: Option<String>) -> Result<Value, AppError> {
        let said = body.get("trial").ok_or_else(|| AppError::new("trial is required: the trial as the controller plans it"))?;
        let plan = TrialPlan::read(said).map_err(|why| AppError::new(format!("the trial does not read: {why}")))?;
        if let Some(tag) = installing {
            return Err(AppError::with_status(format!("an engine install is running: {tag} — the trial waits for its end"), 409));
        }
        self.begin(plan)
    }

    /// The trial of `plan`, started: what an install that ended whole starts too.
    pub fn begin(&self, plan: TrialPlan) -> Result<Value, AppError> {
        let tag = plan.tag();
        if let Some(running) = self.job.running_tag() {
            return Err(AppError::with_status(format!("a trial is already running: {running}"), 409));
        }
        *self.verdict.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let work =
            TrialWork { plan, parts: Arc::clone(&self.parts), verdict: Arc::clone(&self.verdict), place: self.place.clone() };
        self.job.start_work(Box::new(work), &tag)
    }

    /// The trial that runs now, `engine@version`; none while none does.
    pub fn running_tag(&self) -> Option<String> {
        self.job.running_tag()
    }

    /// A status of the job with what the trial says beside it: where the one that runs now runs (`on`, #362), and the verdict of the
    /// last one. Each status says both, the report's too: one set of names for all of them.
    fn with_place_and_verdict(&self, mut status: Value) -> Value {
        let verdict = self.verdict.lock().unwrap_or_else(PoisonError::into_inner).clone().unwrap_or(Value::Null); // absent-ok: no trial ended yet is said as null.
        Coerce::put(&mut status, "on", self.place.json());
        Coerce::put(&mut status, "verdict", verdict);
        status
    }

    /// The job, with the lines after the first `since`, where the trial runs, and the verdict once it ended.
    pub fn status_since(&self, since: u64) -> Value {
        self.with_place_and_verdict(self.job.status_since(since))
    }

    /// The job, whole.
    pub fn status(&self) -> Value {
        self.with_place_and_verdict(self.job.status())
    }

    /// The job for a report: its last line, where the trial that runs now runs — the card the controller holds an on-demand group off
    /// (#362) —, and the verdict once it ended — the controller keeps it from the report.
    pub fn status_slim(&self) -> Value {
        self.with_place_and_verdict(self.job.status_slim())
    }

    /// Ends what a trial of a scout of before left running: every process this scout's mark and a trial's carry. Once, at the start, when
    /// no trial of this scout runs yet.
    pub fn sweep(&self) {
        for pid in self.parts.processes.marked(TrialEngine::MARK) {
            Log::line(&format!("[engine-trial] pid {pid} is left of a trial of a scout before this one: ending it"));
            drop(Signals::terminate(pid));
        }
    }

    /// Where the engine's output goes under the engines' folder `root`.
    pub fn log_in(root: &Path) -> PathBuf {
        root.join(".caravan-trial.log")
    }

    /// The engine's scratch folder under the engines' folder `root`.
    pub fn scratch_in(root: &Path) -> PathBuf {
        root.join(".caravan-trial-scratch")
    }
}
