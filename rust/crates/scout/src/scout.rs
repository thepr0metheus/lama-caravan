//! The scout of one machine, put together from its parts: who owns what, and nothing else. The scout knows its machine only: cards, cells, builds. Each part does one job and gets only the parts it needs; none of them reaches the others through the scout.

use crate::api::answering::Answering;
use crate::cells::{
    Cells, CellsParts, autostart::Autostart, logs::CellLogs, migration::StateByCell, peak::PeakWatch, ready::ReadyWatch,
    reconcile::Reconcile, suspect::CrashSuspect, watchdog::Watchdog,
};
use crate::commands::{Commands, SystemCommands};
use crate::config::ScoutConfig;
use crate::driver::DriverFacts;
use crate::driver_packages::DriverPackages;
use crate::engines::ForeignEngines;
use crate::engines::kind::EngineKind;
use crate::engines::lmstudio::LmStudio;
use crate::engines::ollama::Ollama;
use crate::engines::procs::EngineProcs;
use crate::engines::servers::EngineServers;
use crate::entry::known::KnownCells;
use crate::entry::machine_entry::MachineEntry;
use crate::entry::machine_models::MachineModels;
use crate::errors::AppError;
use crate::heartbeat::Heartbeat;
use crate::http_client::HttpClient;
use crate::identity::HostIdentity;
use crate::machine::Machine;
use crate::measure::HardwareMeasure;
use crate::models::cache_off::LibraryFinder;
use crate::models::files::SplitGguf;
use crate::models::{SystemDisks, Walk};
use crate::own_release::{OwnUpdate, Running};
use crate::paths::ScoutPaths;
use crate::process::LogPatterns;
use crate::report::Report;
use crate::runtimes::engine_ram::EngineRam;
use crate::runtimes::homes_before::StandingHomes;
use crate::runtimes::trials::{EngineTrials, TrialParts};
use crate::runtimes::{BackgroundJob, builds::LlamaBuilds, installs::EngineInstalls, installs::RunningCell, vllm::VllmVenv};
use crate::saved_configs::SavedConfigs;
use crate::state::ScoutState;
use crate::telemetry::Telemetry;
use crate::ticking::Ticking;
use os::LocalTime;
use os::clock::{Clock, SystemClock};
use plumbing::LogCap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// The parts.
pub struct Scout {
    /// The settings.
    pub config: Arc<ScoutConfig>,
    /// The machine.
    pub machine: Arc<Machine>,
    /// The cells.
    pub cells: Arc<Cells>,
    /// The `llama.cpp` builds.
    pub builds: Arc<LlamaBuilds>,
    /// The vLLM venv.
    pub vllm: VllmVenv,
    /// The engines installed from their packages, `~/engines/<id>/<version>`.
    pub engine_installs: Arc<EngineInstalls>,
    /// Their trial runs (#223).
    pub engine_trials: Arc<EngineTrials>,
    /// The saved launches.
    pub configs: SavedConfigs,
    /// What starts with the machine.
    pub autostart: Arc<Autostart>,
    /// A fresh build and crashing cells.
    pub suspect: Arc<CrashSuspect>,
    /// The machine second by second.
    pub telemetry: Arc<Telemetry>,
    /// Ollama and LM Studio.
    pub engines: Arc<ForeignEngines>,
    /// The driver's packages.
    pub driver_packages: DriverPackages,
    /// Their install.
    pub driver_install: BackgroundJob,
    /// What this scout says of its machine.
    pub report: Arc<Report>,
    /// Its word to the controller.
    pub heartbeat: Arc<Heartbeat>,
    /// The machine's entry.
    pub entry: MachineEntry,
    /// The door a new release comes in by.
    pub own_update: OwnUpdate,
    /// What it is answering now: what a release in place waits for.
    pub answering: Answering,
    /// The measurement of the machine's links: the hardware page's «Замерить».
    pub measure: HardwareMeasure,
    /// The clocks.
    pub clock: Arc<dyn Clock>,
    watchdog: Arc<Watchdog>,
}

/// What the other parts rest on.
struct Foundations {
    clock: Arc<dyn Clock>,
    commands: Arc<dyn Commands>,
    paths: Arc<ScoutPaths>,
    http: Arc<HttpClient>,
    config: Arc<ScoutConfig>,
    state: Arc<ScoutState>,
    machine: Arc<Machine>,
    identity: Arc<HostIdentity>,
}

impl Foundations {
    fn new(config_path: &Path, state_path: &Path) -> Result<Self, AppError> {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
        let commands: Arc<dyn Commands> = Arc::new(SystemCommands);
        let config = Arc::new(ScoutConfig::load(config_path)?);
        let state = Arc::new(ScoutState::load(state_path, clock.epoch() as i64));
        // Before anything reads `hostId`: the id that stays across renames.
        let identity = Arc::new(HostIdentity::new(Arc::clone(&config), Arc::clone(&state)));
        identity.settle();
        // Before anything reads a cell: what a scout of before kept by a cell's port, kept by the cell's name.
        // absent-ok: a system that cannot place the moment still names the copy by its seconds.
        let stamp = LocalTime::of(clock.epoch() as i64).map_or_else(|| (clock.epoch() as i64).to_string(), |at| at.compact());
        StateByCell::settle(&state, &CellLogs::of_state(&state, Arc::clone(&clock)), &stamp);
        let paths = ScoutPaths::from_environment();
        let machine = Arc::new(Machine::new(Arc::clone(&config), Arc::clone(&commands), Arc::clone(&clock), &paths));
        Ok(Self { clock, commands, paths: Arc::new(paths), http: Arc::new(HttpClient::new()), config, state, machine, identity })
    }

    fn failed(error: regex::Error) -> AppError {
        AppError::with_status(error.to_string(), 500)
    }

    fn cells(&self) -> Result<Arc<Cells>, AppError> {
        Ok(Arc::new(Cells::new(CellsParts {
            machine: Arc::clone(&self.machine),
            config: Arc::clone(&self.config),
            state: Arc::clone(&self.state),
            commands: Arc::clone(&self.commands),
            http: Arc::clone(&self.http),
            clock: Arc::clone(&self.clock),
            paths: Arc::clone(&self.paths),
            patterns: Arc::new(LogPatterns::new().map_err(Self::failed)?),
            splits: Arc::new(SplitGguf::new().map_err(Self::failed)?),
            disks: Arc::new(SystemDisks),
        })))
    }

    /// Ollama, LM Studio: model engines on this machine that are not its cells; their servers' output next to the state.
    fn engines(&self, cells: &Arc<Cells>) -> Arc<ForeignEngines> {
        let procs = EngineProcs::new(
            self.state.folder().join("engine-logs"),
            self.paths.proc_root.clone(),
            self.paths.home.clone(),
            Arc::clone(&self.commands),
            Arc::clone(&self.clock),
        );
        let servers = EngineServers::new(Arc::clone(&self.state), procs, self.paths.home.clone());
        let kinds: Vec<Arc<dyn EngineKind>> =
            vec![Arc::new(Ollama), Arc::new(LmStudio::new(self.paths.home.clone(), Arc::clone(&self.commands)))];
        Arc::new(ForeignEngines::new(Arc::clone(&self.machine), Arc::clone(cells), servers, kinds, Arc::clone(&self.clock)))
    }
}

impl Scout {
    /// Puts it together. What cannot be read of its settings ends the start with the words why.
    pub fn new(config_path: &Path, state_path: &Path) -> Result<Self, AppError> {
        let base = Foundations::new(config_path, state_path)?;
        let cells = base.cells()?;
        let engines = base.engines(&cells);
        let (config, commands, paths) = (Arc::clone(&base.config), Arc::clone(&base.commands), Arc::clone(&base.paths));
        let builds = Arc::new(LlamaBuilds::new(config, commands, paths, Arc::clone(&cells.llama), Arc::clone(&base.clock)));
        let autostart = Arc::new(Autostart::new(Arc::clone(&base.state), Arc::clone(&cells), Arc::clone(&base.clock)));
        // Every command of an install runs with what the scout runs with: its user's home, its PATH.
        let engine_installs = Arc::new(EngineInstalls::new(
            &base.paths.home.join("engines"),
            Arc::clone(&base.commands),
            Arc::clone(&base.http),
            Arc::clone(&base.clock),
            std::env::vars().collect(),
            Arc::clone(&base.config),
            // An install's steps are held in the machine's memory as a cell of no promise is (#321).
            Some(Arc::new(EngineRam { table: Arc::clone(&cells.table) })),
        ));
        // Looked at once before the first report: a report says what is installed from the scout's start, never "not looked yet".
        engine_installs.look();
        let engine_trials = Arc::new(EngineTrials::new(TrialParts::of_cells(&cells, engine_installs.shelf())));
        let suspect = Arc::new(CrashSuspect::new(Arc::clone(&base.state), Arc::clone(&builds), Arc::clone(&base.clock)));
        let telemetry =
            Arc::new(Telemetry::new(Arc::clone(&base.machine), Arc::clone(&base.clock), base.paths.proc_root.join("stat")));
        // What decides whether the NVIDIA card comes back after a reboot: the controller warns before the reboot, not after it.
        let driver = Arc::new(DriverFacts::new(Arc::clone(&base.machine), Arc::clone(&base.clock)).map_err(Foundations::failed)?);
        // The cells the controller keeps for this machine: its answer to a heartbeat says them, so that a stopped cell this scout has not started is a model of the machine too.
        let known = Arc::new(KnownCells::new(Arc::clone(&base.state)));
        let entry_models = Arc::new(MachineModels::new(
            Arc::clone(&cells),
            Arc::clone(&autostart),
            Arc::clone(&base.config),
            Arc::clone(&known),
        ));
        let report = Arc::new(Report {
            build_flags: Arc::new(crate::runtimes::build_flags::BuildFlags::new(
                Arc::clone(&base.paths),
                Arc::clone(&base.commands),
                Arc::clone(&cells.llama),
            )),
            config: Arc::clone(&base.config),
            state: Arc::clone(&base.state),
            machine: Arc::clone(&base.machine),
            cells: Arc::clone(&cells),
            builds: Arc::clone(&builds),
            autostart: Arc::clone(&autostart),
            suspect: Arc::clone(&suspect),
            telemetry: Arc::clone(&telemetry),
            identity: Arc::clone(&base.identity),
            engines: Arc::clone(&engines),
            driver: Arc::clone(&driver),
            entry_models: Arc::clone(&entry_models),
            engine_installs: Arc::clone(&engine_installs),
            engine_trials: Arc::clone(&engine_trials),
            homes_before: Arc::new(StandingHomes::new(base.paths.home.clone(), engine_installs.shelf())),
            clock: Arc::clone(&base.clock),
        });
        Ok(Self {
            // The venv the controller's vLLM start line uses; the versions it had are kept next to the state, like the configs.
            vllm: VllmVenv::new(
                base.paths.engine_home("vllm", &base.paths.home.join("vllm-venv")),
                base.state.folder().join("vllm-versions.json"),
                Arc::clone(&base.clock),
                &base.paths.home,
            ),
            configs: SavedConfigs::new(base.state.folder().join("llama-node-configs")),
            watchdog: Arc::new(Watchdog::new(Arc::clone(&cells), Arc::clone(&suspect), Arc::clone(&base.clock))),
            driver_packages: DriverPackages::new(driver, Arc::clone(&base.commands), Arc::clone(&base.clock))
                .map_err(Foundations::failed)?,
            driver_install: BackgroundJob::new("driver-install", "a driver install is already running", Arc::clone(&base.clock)),
            heartbeat: Arc::new(Heartbeat::new(
                Arc::clone(&base.config),
                Arc::clone(&base.state),
                Arc::clone(&report),
                Arc::clone(&cells),
                known,
                Arc::clone(&base.http),
                Arc::clone(&base.clock),
            )),
            entry: MachineEntry::new(entry_models, Arc::clone(&cells), Arc::clone(&base.http)),
            own_update: OwnUpdate::new(
                Arc::clone(&base.http),
                Arc::clone(&base.commands),
                Arc::clone(&base.config),
                Arc::clone(&base.clock),
            ),
            answering: Answering::default(),
            measure: HardwareMeasure::new(
                Arc::clone(&base.clock),
                Arc::clone(&base.http),
                Arc::clone(&base.commands),
                base.paths.root.join("card-bandwidth"),
            ),
            config: base.config,
            machine: base.machine,
            clock: base.clock,
            cells,
            builds,
            engine_installs,
            engine_trials,
            autostart,
            suspect,
            telemetry,
            engines,
            report,
        })
    }

    /// The release `commit` from the controller, in place of this one. Refused while a restart would cut work of its own; the requests it answers
    /// are waited for (own_release.rs).
    pub fn take_new_release(&self, commit: &str, sha256: &str) -> Result<serde_json::Value, AppError> {
        self.own_update.take(commit, sha256, &self.running_now())
    }

    /// Why the machine is too busy to be measured now, or none: a request answered through its entry, a cell loading, the scout's own work.
    pub fn busy_now(&self) -> Option<String> {
        Self::busy_words(&self.running_now())
    }

    /// What `running` says against a measurement: the requests first, a client would feel the measurement in them.
    pub fn busy_words(running: &Running) -> Option<String> {
        match running.entry {
            0 => running.work.first().cloned(),
            1 => Some("a request is being answered".to_string()),
            count => Some(format!("{count} requests are being answered")),
        }
    }

    /// The files on the two shelves, each once, with their sizes: what a measurement of a disk reads.
    pub fn model_files(&self) -> Vec<(PathBuf, u64)> {
        let (cache, work) = (self.cells.models.cache_dir(), self.cells.work_models.cache_dir());
        let mut files = Walk::files_with_sizes(&cache);
        if work != cache {
            files.extend(Walk::files_with_sizes(&work));
        }
        files.sort();
        files.dedup_by(|one, other| one.0 == other.0);
        files
    }

    /// The cells that run now, as a removal of an engine's version weighs them.
    pub fn running_cells(&self) -> Vec<RunningCell> {
        RunningCell::of_views(&self.cells.views(), |pid| self.cells.processes.command_line(pid))
    }

    /// What runs in this process now that its end would cut: its own work (the two shelves share one move at a time), and what it is answering.
    fn running_now(&self) -> Running {
        let jobs = [
            ("the llama.cpp build", self.builds.status()),
            ("the vLLM update", self.vllm.job_status()),
            ("the driver's install", self.driver_install.status()),
            ("the engine install", self.engine_installs.status()),
            ("the trial of an engine", self.engine_trials.status()),
            ("the making of an engine's copy", self.engine_installs.copy_status()),
        ];
        Running {
            work: OwnUpdate::mid_work(&self.cells.views(), &jobs, self.cells.models.relocation.under_way()),
            connections: self.answering.connections.now(),
            entry: self.answering.entry.now(),
        }
    }

    /// The help of the engines this machine has, read again: each where its start finds it — PrismML's binary, vLLM's venv, Strata on the version its package installed (`installedEngines`).
    fn read_engine_help(&self) {
        let installed = self.engine_installs.installed();
        self.report.build_flags.refresh(&self.cells.prism.facts(), &self.vllm.version(), &installed, self.clock.epoch() as i64);
    }

    /// Starts never trigger a sweep of the shelves.
    fn start_cells(&self) {
        self.autostart.start_all();
    }

    /// Its watches, each on a thread of its own.
    pub fn start_watches(self: &Arc<Self>) {
        let scout = Arc::clone(self);
        let started = std::thread::Builder::new().name("start-cells".to_string()).spawn(move || scout.start_cells());
        if let Err(error) = started {
            crate::log::Log::line(&format!("[autostart] not started: {error}"));
        }
        // A crashed cell comes back, as systemd brings the controller's; a run on its way is measured at its first healthy answer (#301).
        let watchdog = Arc::clone(&self.watchdog);
        Ticking::in_background("watchdog", Duration::from_secs(2), move || watchdog.tick());
        ReadyWatch::watch(&self.cells);
        PeakWatch::watch(&self.cells);
        // A cell it started and lost track of, the scout was killed while it loaded, is held again, so that the board can stop it.
        let mut reconcile = Reconcile::new(Arc::clone(&self.cells));
        Ticking::in_background("reconcile", Duration::from_secs(Reconcile::INTERVAL_SEC), move || {
            reconcile.tick();
        });
        // The machine second by second while a board watches it.
        let telemetry = Arc::clone(&self.telemetry);
        Ticking::in_background("telemetry", Duration::ZERO, move || {
            telemetry.sample();
            std::thread::sleep(Duration::from_secs_f64(telemetry.rest()));
        });
        // The engines next to the cells, rescanned on their own. After the first scan, when it is known what runs, the servers due at boot start.
        let engines = Arc::clone(&self.engines);
        let mut first = true;
        Ticking::in_background("engines", Duration::from_secs(ForeignEngines::PERIOD_SEC), move || {
            engines.refresh();
            if first {
                first = false;
                ForeignEngines::start_at_boot(&engines);
            }
        });
        EngineInstalls::watch(&self.engine_installs, EngineInstalls::LOOK_EVERY);
        self.engine_trials.sweep();
        let scout = Arc::clone(self);
        Ticking::in_background("build-flags", Duration::from_secs(60), move || scout.read_engine_help());
        // The cells' logs: thirty days, and what still lies in the cache's folder comes over. Each day: a machine runs for months.
        let cells = Arc::clone(&self.cells);
        Ticking::in_background("cell-logs", Duration::from_secs(86_400), move || cells.tidy_logs());
        // The library, kept true by its mark: a share may be mounted long after the scout started, and move after it was found.
        let (cells, mut finder) = (Arc::clone(&self.cells), LibraryFinder::here());
        Ticking::in_background("library", Duration::from_secs(300), move || cells.keeper.find_library(&mut finder));
        let heartbeat = Arc::clone(&self.heartbeat);
        Ticking::in_background("heartbeat", Duration::ZERO, move || std::thread::sleep(heartbeat.turn()));
        // Its own log, where it is a file: a launchd agent's on a Mac, which nobody else cuts (issue #113).
        let mut log_cap = LogCap::new(LogCap::MOST);
        Ticking::in_background("log-cap", LogCap::PERIOD, move || log_cap.look());
        // A release in place ends this process once its end cuts nothing, and the service starts the new one.
        let scout = Arc::clone(self);
        Ticking::in_background("release-end", OwnUpdate::TURN, move || {
            scout.own_update.look(
                || scout.running_now(),
                |words| {
                    crate::log::Log::line(words);
                    std::process::exit(0);
                },
            );
        });
    }
}
