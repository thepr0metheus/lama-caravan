//! Engines this scout installs from their packages (issue #222, docs/engine-packages.md): each version in a folder of its own,
//! `~/engines/<id>/<version>`, as the scout's own user and never as root. What the machine lacks of a package's system part is named before
//! anything runs, and installed by its owner, not here. One install at a time, its job and its log as the `llama.cpp` build has them
//! (`BackgroundJob`); a version is removed alone, its folder and nothing else, and never while a cell runs on it. Before an engine is
//! added by link, its repository is looked at here (`RepoLook`, #224): its tags and the files that say what it is, nothing of it run. The
//! caravan's copy of a version on the NAS (#225) is taken first when the controller hands it with an install (`InstallCopy`), and the
//! pieces of a copy that need git and pip are made here for the controller to take (`copies.rs`).

mod copies;
mod copy;
mod look;
mod make;
mod needs;
mod shelf;
mod source;
#[cfg(test)]
mod tests;
mod venv_packages;
mod work;

pub use copy::{HandedPiece, InstallCopy};
pub use look::{RepoLook, RepoTag, TagListing};
pub use needs::NeedsCheck;
pub use shelf::{EngineShelf, MarkState};
pub use source::ArchiveKind;

use crate::commands::Commands;
use crate::config::ScoutConfig;
use crate::errors::{AppError, OsWords};
use crate::http_client::HttpClient;
use crate::runtimes::engine_ram::EngineRam;
use crate::runtimes::job::{BackgroundJob, BuildPath};
use crate::runtimes::trials::EngineTrials;
use crate::ticking::Ticking;
use os::clock::Clock;
use rules::{EngineFolder, EnginePlan, TrialPlan};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use work::InstallWork;

/// A running cell, as a removal weighs it: its name, its model, the command lines of its processes.
#[derive(Debug, Clone)]
pub struct RunningCell {
    /// Its name, `c…`.
    pub id: String,
    /// Its model's file, for the words.
    pub model: String,
    /// The command lines of its process and of what that started.
    pub command_lines: Vec<String>,
}

impl RunningCell {
    /// The running cells of `views`, as the cells' table draws them: each by its name, its model's file, and the command lines of its
    /// process and of what that started, which `command_line` reads by pid.
    pub fn of_views(views: &[Value], command_line: impl Fn(i64) -> String) -> Vec<Self> {
        let running = views.iter().filter(|view| view.get("running") == Some(&Value::Bool(true)));
        running
            .map(|view| {
                let pid = view.get("pid").and_then(Value::as_i64).into_iter();
                let children = view.get("pids").and_then(Value::as_array).into_iter().flatten();
                let pids: Vec<i64> = pid.chain(children.filter_map(Value::as_i64)).collect();
                let model = view.get("modelPath").and_then(Value::as_str).map(Path::new).and_then(Path::file_name);
                Self {
                    id: rules::Coerce::text(view.get("id")),
                    model: model.map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
                    command_lines: pids.into_iter().map(&command_line).collect(),
                }
            })
            .collect()
    }

    /// Whether a command line of it names the folder or a path inside it — a server started from it, its venv's Python, a library
    /// path in a `--flag=…` or a `PATH`-like list: such a cell runs on the version.
    pub fn runs_in(&self, folder: &Path) -> bool {
        let folder = folder.display().to_string();
        let inside = format!("{folder}/");
        self.command_lines.iter().any(|line| {
            line.split(|letter: char| letter.is_whitespace() || matches!(letter, '=' | ':' | '"' | '\'' | ','))
                .any(|word| word == folder || word.starts_with(&inside))
        })
    }
}

/// The installs of this machine.
pub struct EngineInstalls {
    shelf: Arc<EngineShelf>,
    needs: NeedsCheck,
    job: BackgroundJob,
    commands: Arc<dyn Commands>,
    http: Arc<HttpClient>,
    clock: Arc<dyn Clock>,
    environment: BTreeMap<String, String>,
    /// Held from the look at a folder to the job's start, and through a removal: two requests never act on one folder at once.
    acting: Mutex<()>,
    /// The repositories looked at before an engine is added by link (#224): their clones lie a moment under `~/engines/.caravan-look`.
    looks: RepoLook,
    /// What the scout was set up with: the controller a copy's pieces are fetched from, and the fleet token they are asked with.
    config: Arc<ScoutConfig>,
    /// The making of a copy's pieces (#225), one at a time, under `~/engines/.caravan-copy`.
    copy_job: BackgroundJob,
    /// Where they are made.
    copy_staging: std::path::PathBuf,
    /// The machine's memory an install's steps are held in (#321); none where the scout knows no cells.
    ram: Option<Arc<EngineRam>>,
}

impl EngineInstalls {
    /// The installs under `root`, `~/engines`. `environment` is what the scout runs with: every command of an install runs with it, the
    /// CUDA compiler's folder first on its `PATH` and git never asking for a password on a terminal there is none of.
    pub fn new(
        root: &Path,
        commands: Arc<dyn Commands>,
        http: Arc<HttpClient>,
        clock: Arc<dyn Clock>,
        environment: BTreeMap<String, String>,
        config: Arc<ScoutConfig>,
        ram: Option<Arc<EngineRam>>,
    ) -> Self {
        let mut environment = BuildPath::of(environment);
        environment.insert("GIT_TERMINAL_PROMPT".to_string(), "0".to_string());
        Self {
            looks: RepoLook::new(root.join(".caravan-look"), Arc::clone(&commands), Arc::clone(&clock), &[]),
            config,
            copy_job: BackgroundJob::new("engine-copy", "a copy is already being made", Arc::clone(&clock)),
            copy_staging: root.join(".caravan-copy"),
            shelf: Arc::new(EngineShelf::new(root.to_path_buf())),
            needs: NeedsCheck::new(Arc::clone(&commands)),
            job: BackgroundJob::new("engine-install", "an engine install is already running", Arc::clone(&clock)),
            commands,
            http,
            clock,
            environment,
            acting: Mutex::new(()),
            ram,
        }
    }

    /// The `PATH` an install runs with.
    fn path(&self) -> &str {
        self.environment.get("PATH").map_or("", String::as_str)
    }

    /// Starts the install of `body.plan` and answers the job's status. Refused before anything runs: a plan that does not read, a trial
    /// handed with it that does not read or is of another version (400), a machine that lacks what it needs (409, each missing thing
    /// named), another install running, a trial running, an engine's folder that holds its home of before, the version installed already,
    /// its folder taken by what is not the installer's (409). A folder an install left unfinished is the installer's, and goes first. The
    /// trial handed with it (`body.trial`, #223) starts on `trials` as soon as the version stands whole.
    pub fn install(&self, body: &Map<String, Value>, trials: Option<&Arc<EngineTrials>>) -> Result<Value, AppError> {
        let said =
            body.get("plan").ok_or_else(|| AppError::new("plan is required: the engine's install as the controller reads it"))?;
        let plan = EnginePlan::read(said).map_err(|why| AppError::new(format!("the plan does not read: {why}")))?;
        let copy = InstallCopy::read(body.get("copy"), &self.config.text("controllerUrl"), &self.config.token())?;
        let then = Self::then(body.get("trial"), &plan, trials)?;
        let missing = self.needs.missing(&plan, self.path());
        if !missing.is_empty() {
            let notes = plan.needs.notes.as_ref().map_or_else(String::new, |notes| format!(" The package says too: {notes}"));
            let words = format!(
                "this machine lacks what {} needs: {}. Its owner installs that; the scout does not.{notes}",
                plan.tag(),
                missing.join("; ")
            );
            return Err(AppError::with_status(words, 409));
        }
        let _acting = self.acting.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(running) = self.job.running_tag() {
            return Err(AppError::with_status(format!("an engine install is already running: {running}"), 409));
        }
        if let Some(stray) = self.shelf.stray(&plan.engine, plan.version()) {
            return Err(AppError::with_status(
                format!(
                    "{} is an install of before, no version of a package: a package's versions stand alone in their engine's folder — remove the old install first",
                    stray.display()
                ),
                409,
            ));
        }
        let folder = self.shelf.folder(&plan.engine, plan.version());
        self.clear(&plan, &folder)?;
        let mark = InstallWork::first_mark(&plan, self.clock.epoch() as i64);
        fs::create_dir_all(&folder)
            .and_then(|()| EngineShelf::write_mark(&folder, &mark))
            .map_err(|error| Self::unwritable(&folder, &error))?;
        let tag = plan.tag();
        let work = InstallWork {
            plan,
            folder,
            shelf: Arc::clone(&self.shelf),
            commands: Arc::clone(&self.commands),
            http: Arc::clone(&self.http),
            environment: self.environment.clone(),
            clock: Arc::clone(&self.clock),
            mark,
            copy,
            then,
            ram: self.ram.clone(),
        };
        let status = self.job.start_work(Box::new(work), &tag)?;
        self.shelf.look(Some(&tag));
        Ok(status)
    }

    /// The trial handed with an install (`said`), with the trials it starts on: none where none was handed. Refused: a trial running now
    /// (409), one that does not read or tries another version than `plan` installs (400), an installer of no trials (500).
    fn then(
        said: Option<&Value>,
        plan: &EnginePlan,
        trials: Option<&Arc<EngineTrials>>,
    ) -> Result<Option<(Arc<EngineTrials>, TrialPlan)>, AppError> {
        if let Some(running) = trials.and_then(|trials| trials.running_tag()) {
            return Err(AppError::with_status(format!("a trial is running: {running} — the install waits for its end"), 409));
        }
        let Some(said) = said.filter(|said| !said.is_null()) else {
            return Ok(None);
        };
        let trial = TrialPlan::read(said).map_err(|why| AppError::new(format!("the trial does not read: {why}")))?;
        if trial.engine != plan.engine || trial.version != plan.version() {
            return Err(AppError::new(format!("the trial handed with the install of {} tries {}", plan.tag(), trial.tag())));
        }
        let trials = trials.ok_or_else(|| {
            AppError::with_status(
                format!("this installer tries no version: the trial of {} has nowhere to run", trial.tag()),
                500,
            )
        })?;
        Ok(Some((Arc::clone(trials), trial)))
    }

    /// What stands in the version's folder, cleared for its install: nothing, or what an install of it left unfinished. The version
    /// installed whole, or a folder that is not the installer's, is refused.
    fn clear(&self, plan: &EnginePlan, folder: &Path) -> Result<(), AppError> {
        if !folder.exists() {
            return Ok(());
        }
        let Some(mark) = EngineShelf::mark(folder) else {
            return Err(AppError::with_status(
                format!("{} is there and is not the installer's: move it aside first", folder.display()),
                409,
            ));
        };
        let state = mark.as_ref().and_then(|mark| mark.get("state")).and_then(Value::as_str).and_then(MarkState::of);
        if state == Some(MarkState::Installed) {
            return Err(AppError::with_status(format!("{} is installed already, in {}", plan.tag(), folder.display()), 409));
        }
        fs::remove_dir_all(folder).map_err(|error| Self::unwritable(folder, &error))
    }

    /// Removes the folder of `engine`'s `version` and nothing else. Refused: words that name no folder (400), no such install here (404),
    /// a folder that is not the installer's, its install running, its trial running (`trying`, the tag of the trial that runs), a cell of
    /// `running` on it (409, by its name).
    pub fn uninstall(
        &self,
        engine: &str,
        version: &str,
        running: &[RunningCell],
        trying: Option<&str>,
    ) -> Result<Value, AppError> {
        if !EngineFolder::holds(engine) || !EngineFolder::holds(version) {
            return Err(AppError::new(format!("engine and version name an install: {engine:?}, {version:?}")));
        }
        let tag = format!("{engine}@{version}");
        let _acting = self.acting.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = self.shelf.folder(engine, version);
        if EngineShelf::mark(&folder).is_none() {
            return Err(if folder.exists() {
                AppError::with_status(format!("{} is not the installer's: it is not removed here", folder.display()), 409)
            } else {
                AppError::with_status(format!("no install of {tag} on this machine"), 404)
            });
        }
        if self.job.running_tag().as_deref() == Some(tag.as_str()) {
            return Err(AppError::with_status(format!("the install of {tag} is running: it ends first"), 409));
        }
        if trying == Some(tag.as_str()) {
            return Err(AppError::with_status(format!("the trial of {tag} is running: it ends first"), 409));
        }
        if let Some(cell) = running.iter().find(|cell| cell.runs_in(&folder)) {
            let model = if cell.model.is_empty() { String::new() } else { format!(" ({})", cell.model) };
            return Err(AppError::with_status(format!("the cell {}{model} runs on {tag}: stop it first", cell.id), 409));
        }
        fs::remove_dir_all(&folder).map_err(|error| Self::unwritable(&folder, &error))?;
        self.look();
        Ok(
            json!({"ok": true, "engine": engine, "version": version, "removed": folder.display().to_string(), "installed": self.installed()}),
        )
    }

    fn unwritable(folder: &Path, error: &std::io::Error) -> AppError {
        AppError::with_status(format!("{}: {}", folder.display(), OsWords::of(error)), 500)
    }

    /// How often the watch looks again: the sizes of the folders move while their cells write beside them.
    pub const LOOK_EVERY: Duration = Duration::from_secs(300);

    /// Its watch, on a thread of its own: the folders looked at again every `every` (`LOOK_EVERY`). The first look was the scout's
    /// start's (`Scout::new`), before its first report, so the watch's first pass looks at nothing.
    pub fn watch(installs: &Arc<Self>, every: Duration) {
        let installs = Arc::clone(installs);
        let mut started = true;
        Ticking::in_background("engine-installs", every, move || {
            if !std::mem::take(&mut started) {
                installs.look();
            }
        });
    }

    /// Looks at the folders again.
    pub fn look(&self) {
        self.shelf.look(self.job.running_tag().as_deref());
    }

    /// What the report says of the installs: every version with a mark, `null` before the first look.
    pub fn installed(&self) -> Value {
        self.shelf.listing()
    }

    /// The job, with the lines after the first `since`.
    pub fn status_since(&self, since: u64) -> Value {
        self.job.status_since(since)
    }

    /// The job, whole.
    pub fn status(&self) -> Value {
        self.job.status()
    }

    /// `{url, tag?}`: a repository looked at before its engine is added by link (`RepoLook::look`).
    pub fn inspect(&self, body: &Map<String, Value>) -> Result<Value, AppError> {
        self.looks.look(body)
    }

    /// The job, for a heartbeat.
    pub fn status_slim(&self) -> Value {
        self.job.status_slim()
    }

    /// The install that runs now, `engine@version`; none while none does.
    pub fn running(&self) -> Option<String> {
        self.job.running_tag()
    }

    /// The installs' shelf: what a trial reads a version's folder and its mark off.
    pub fn shelf(&self) -> Arc<EngineShelf> {
        Arc::clone(&self.shelf)
    }
}
