//! One install, on the job's thread: the source into the version's folder, the files beside it, then the package's steps in it — each
//! held in the machine's memory as a cell of no promise is (#321, `EngineRam`), its ceiling told to it (`CARAVAN_MEMORY_MAX_MIB`) —, then
//! the mark that says how it ended, and the trial of the version the controller handed with it (#223), once the version stands whole. What the caravan's copy holds is taken from it first (copy.rs), and its wheels lie beside the steps' pip
//! while they run (`PIP_FIND_LINKS`), gone when the install ends. A failure leaves the folder as the failure left it, marked `failed` with its words, until the operator removes it or installs
//! the version again.

use super::copy::InstallCopy;
use super::shelf::{EngineShelf, MarkState};
use super::source::SourceFetch;
use crate::commands::Commands;
use crate::http_client::HttpClient;
use crate::runtimes::engine_ram::{EngineRam, Held};
use crate::runtimes::job::{JobEnd, JobOutput, JobWork};
use crate::runtimes::trials::EngineTrials;
use os::clock::Clock;
use rules::{Coerce, EnginePlan, TrialPlan};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// One install step as it runs: its command, inside the memory scope where one is made; its environment, its ceiling told; the ceiling.
struct HeldStep {
    argv: Vec<String>,
    environment: BTreeMap<String, String>,
    /// The scope's hard ceiling, MiB; none where the step runs in no scope.
    ceiling_mib: Option<f64>,
}

/// An install under way.
pub struct InstallWork {
    /// What it installs.
    pub plan: EnginePlan,
    /// Where: `~/engines/<id>/<version>`, made and marked `installing` before the job started.
    pub folder: PathBuf,
    /// The shelf it lands on, looked at again when it ends.
    pub shelf: Arc<EngineShelf>,
    /// The questions to the machine's tools.
    pub commands: Arc<dyn Commands>,
    /// How an archive is fetched.
    pub http: Arc<HttpClient>,
    /// What every command runs with.
    pub environment: BTreeMap<String, String>,
    /// The clock of its end.
    pub clock: Arc<dyn Clock>,
    /// The mark it started with.
    pub mark: Value,
    /// The caravan's copy of the version, handed with the install; none when there is none.
    pub copy: Option<InstallCopy>,
    /// The trial of the version the controller handed with the install, and the trials it starts on; none when none was handed.
    pub then: Option<(Arc<EngineTrials>, TrialPlan)>,
    /// The machine's memory the steps are held in; none where the scout knows no cells to weigh it by.
    pub ram: Option<Arc<EngineRam>>,
}

impl InstallWork {
    /// The mark at its start: what is installed from where, and since when.
    pub fn first_mark(plan: &EnginePlan, now: i64) -> Value {
        json!({
            "engine": plan.engine, "version": plan.version(), "state": MarkState::Installing.word(),
            "source": plan.source.json(), "startedAt": now,
        })
    }

    /// The source, then each step: the commit the source is at, for a repository.
    fn steps(&self, out: &JobOutput<'_>) -> Result<Option<String>, JobEnd> {
        out.say(&format!("installing {} into {}", self.plan.tag(), self.folder.display()));
        let fetch = SourceFetch {
            out,
            folder: &self.folder,
            environment: &self.environment,
            commands: self.commands.as_ref(),
            http: &self.http,
            copy: self.copy.as_ref(),
        };
        let commit = fetch.fetch(&self.plan.source)?;
        for file in &self.plan.fetch {
            if let Some(say) = &file.say {
                out.say(&format!("# {say}"));
            }
            fetch.file(file)?;
        }
        let mut environment = self.environment.clone();
        if let Some(wheels) = self.copy.as_ref().filter(|_| !self.plan.install.is_empty()).and_then(|copy| fetch.wheels(copy)) {
            out.say(&format!("pip is handed the copy's wheels beside its index: PIP_FIND_LINKS={}", wheels.display()));
            environment.insert("PIP_FIND_LINKS".to_string(), wheels.display().to_string());
        }
        for (at, step) in self.plan.install.iter().enumerate() {
            if let Some(say) = &step.say {
                out.say(&format!("# {say}"));
            }
            let place = format!("install step {} of {}", at + 1, self.plan.install.len());
            let held = self.held(&step.run, &environment, out).map_err(|why| JobEnd::failed(-1, format!("{place}: {why}")))?;
            let words: Vec<&str> = held.argv.iter().map(String::as_str).collect();
            fetch.command_with(&words, &held.environment).map_err(|end| {
                // The scope is said with a failure inside it: a build past its ceiling is killed there, and the words the build
                // ended with may name no memory at all.
                let scope = held.ceiling_mib.map_or_else(String::new, |mib| {
                    format!(" — in a scope held to {:.1} GiB of the machine's memory (#321)", mib / 1024.0)
                });
                JobEnd::failed(end.rc, format!("{place}: {}{scope}", end.error))
            })?;
        }
        Ok(commit)
    }

    /// What a step's environment says of the ceiling its scope holds it to, in MiB: a build sizes its parallel jobs by it.
    pub const MEMORY_ENV: &'static str = "CARAVAN_MEMORY_MAX_MIB";

    /// The step `run` as it runs: inside the memory scope a start of no promise gets on this machine (#321 — the rule of #316, which
    /// a build beside Basalt would otherwise wake the kernel's OOM killer past), with its ceiling told to it (`MEMORY_ENV`), and that
    /// ceiling, MiB; as it is, and no ceiling, where the scout knows no cells or the machine makes no scope. A machine with less than a GiB
    /// free refuses the step in words, and nothing ran.
    fn held(&self, run: &str, environment: &BTreeMap<String, String>, out: &JobOutput<'_>) -> Result<HeldStep, String> {
        let argv = vec!["sh".to_string(), "-c".to_string(), run.to_string()];
        let Some(ram) = &self.ram else {
            return Ok(HeldStep { argv, environment: environment.clone(), ceiling_mib: None });
        };
        let room = ram.room(None, Held::InstallStep)?;
        out.say(&format!("# {}", room.said));
        let (argv, ceiling_mib) = ram.launched(&room, &argv);
        let mut environment = environment.clone();
        if let Some(mib) = ceiling_mib {
            environment.insert(Self::MEMORY_ENV.to_string(), (mib.trunc() as i64).to_string());
        }
        Ok(HeldStep { argv, environment, ceiling_mib })
    }
}

impl JobWork for InstallWork {
    fn work(self: Box<Self>, out: &JobOutput<'_>) -> JobEnd {
        let ended = self.steps(out);
        // The copy's wheels served the install's pip and are no part of the version; a folder not there holds nothing to remove.
        drop(std::fs::remove_dir_all(self.folder.join(SourceFetch::WHEELS)));
        let mut mark = self.mark.clone();
        Coerce::put(&mut mark, "finishedAt", json!(self.clock.epoch() as i64));
        let end = match ended {
            Ok(commit) => {
                Coerce::put(&mut mark, "state", json!(MarkState::Installed.word()));
                if let Some(commit) = commit {
                    Coerce::put(&mut mark, "commit", json!(commit));
                }
                out.say(&format!("installed {} in {}", self.plan.tag(), self.folder.display()));
                JobEnd::ran(0)
            }
            Err(end) => {
                Coerce::put(&mut mark, "state", json!(MarkState::Failed.word()));
                Coerce::put(&mut mark, "error", json!(end.error));
                out.say(&format!("the install of {} failed: {}", self.plan.tag(), end.error));
                end
            }
        };
        // A mark that stayed `installing` is listed interrupted: the job's words say why.
        let end = match EngineShelf::write_mark(&self.folder, &mark) {
            Ok(()) => end,
            Err(error) => {
                let before = if end.error.is_empty() { format!("{} was installed", self.plan.tag()) } else { end.error };
                JobEnd::failed(-1, format!("{before}, and its mark was not written: {error}"))
            }
        };
        self.shelf.look(None);
        if end.rc == 0
            && let Some((trials, plan)) = &self.then
        {
            match trials.begin(plan.clone()) {
                Ok(_) => out.say(&format!("the trial of {} starts: GET /api/engines/trial-status follows it", plan.tag())),
                Err(refused) => out.say(&format!("the trial of {} did not start: {}", plan.tag(), refused.message)),
            }
        }
        end
    }
}
