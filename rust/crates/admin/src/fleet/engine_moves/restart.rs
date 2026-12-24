//! A move and a return share one queue per engine. The saved target includes the row key because numbers are reusable.
//! No entry in an older document means no automatic restart, even for a process left on the previous version.

use super::{BuildOn, Document, EngineIds, EngineMoves, IdSeen, Kept, Topology};
use crate::fleet::machine_cells::SlotModel;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::on_demand::OnDemandGroups;
use rules::{AppError, Coerce, ModelName};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Restart {
    pub(super) cell: String,
    pub(super) host: String,
    pub(super) output: String,
    pub(super) name: String,
    pub(super) to: IdSeen,
    pub(super) place: Value,
    pub(super) phase: String,
    pub(super) tries: u32,
    pub(super) after: Option<f64>,
    pub(super) stop_error: Option<String>,
    pub(super) silent: bool,
    pub(super) why: Option<Value>,
    pub(super) loading_since: Option<f64>,
    // The last successful run already known at refusal. A process can still look alive during a failed start.
    pub(super) ready_before: Value,
}

impl Restart {
    pub(super) fn read(row: &Value) -> Option<Self> {
        let word = |key: &str| row.get(key)?.as_str().map(str::to_string);
        Some(Self {
            cell: word("cellId")?,
            host: word("hostId")?,
            output: word("output")?,
            name: word("name")?,
            to: IdSeen::read(row.get("to"))?,
            place: row.get("place")?.clone(),
            phase: word("phase")?,
            tries: u32::try_from(row.get("tries")?.as_u64()?).ok()?,
            after: row.get("after")?.as_f64(),
            stop_error: word("stopError"),
            ready_before: row.get("readyBefore").cloned().unwrap_or(Value::Null),
            silent: row.get("silent")?.as_bool()?,
            why: row.get("why").filter(|v| v.is_object()).cloned().or_else(|| word("error").map(|error| json!({"error":error}))),
            loading_since: row.get("loadingSince").and_then(Value::as_f64),
        })
    }

    pub(super) fn kept(&self) -> Value {
        let mut row = self.json();
        if !self.ready_before.is_null() {
            Coerce::put(&mut row, "readyBefore", self.ready_before.clone());
        }
        row
    }

    fn json(&self) -> Value {
        let mut row = json!({"cellId":self.cell,"hostId":self.host,"name":self.name,"output":self.output,
            "to":self.to.json(),"place":self.place,"tries":self.tries,"after":self.after,"phase":self.phase,"silent":self.silent,"why":self.why,"loadingSince":self.loading_since});
        if let Some(error) = &self.stop_error {
            Coerce::put(&mut row, "stopError", json!(error));
        }
        row
    }

    fn remember_ready(&mut self, builds: &[BuildOn<'_>]) {
        if let Some(at) =
            builds.iter().find(|one| one.cell == self.cell).and_then(|one| one.slot.get("lastRun")).and_then(|run| run.get("at"))
        {
            self.ready_before = at.clone();
        }
    }

    pub(super) fn pending(&self) -> bool {
        self.why.is_none()
    }

    pub(super) fn holds(&self) -> bool {
        self.reserves() && !self.silent
    }

    pub(super) fn reserves(&self) -> bool {
        self.pending() && self.phase != "queued"
    }

    pub(super) fn busy(&self) -> AppError {
        AppError::with_status(format!("{}: the engine is restarting this build", self.name), 409)
            .said("engineRestartBusy", [("name", &self.name)])
    }

    pub(super) fn committed(&self) -> bool {
        matches!(self.phase.as_str(), "stopping" | "starting" | "loading")
    }

    /// A saved name can already be for the next launch. The scout knows which output is serving this copy now.
    fn reported_name<'a>(doc: &'a Document, build: &BuildOn) -> Option<&'a str> {
        let models = Topology::hosts_in(doc)?.get(&build.host)?.get("entryModels")?.as_array()?;
        models.iter().find_map(|model| {
            let mut copies = model.get("copies")?.as_array()?.iter();
            if !copies.any(|copy| copy.get("id").and_then(Value::as_str) == Some(build.cell)) {
                return None;
            }
            model.get("id")?.as_str().filter(|name| !name.is_empty())
        })
    }

    pub(super) fn place(doc: &Document, build: &BuildOn) -> Value {
        json!({"group":OnDemandGroups::restart_place(doc,build.cell),"card":build.slot.get(OnDemandGroups::PLACED)})
    }

    pub(super) fn target(build: &BuildOn) -> Option<IdSeen> {
        let (number, row_id) = build.id.clone()?;
        Some(IdSeen { number, row_id, version: build.version.clone()? })
    }
}

impl Kept {
    /// A refusal can be resolved on the machine page. Check both before displaying it and before acting on a return.
    pub(super) fn forget_resolved(&mut self, doc: &Document, builds: &[BuildOn<'_>]) {
        self.restarts.retain(|job| {
            if job.pending() {
                return true;
            }
            let Some(build) = builds.iter().find(|build| build.cell == job.cell) else {
                // The broken assignment itself may be the reason the controller could not start the build.
                return Topology::slots_in(doc).and_then(|slots| slots.get(&job.cell)).is_some_and(Value::is_object)
                    && job.why.as_ref().and_then(|why| why.get("key")).and_then(Value::as_str) == Some("engineMoveWinIdGone");
            };
            job.host == build.host
                && Restart::target(build).as_ref() == Some(&job.to)
                && (job.phase != "stayed" || build.up)
                && !job.to.ready_since(build.slot, &job.ready_before)
        });
    }

    /// Finish the failure and spare the remaining live builds in the very same document write.
    pub(super) fn finish_restart(&mut self, previous: &Restart, mut new: Restart, builds: &[BuildOn<'_>]) {
        if !new.pending() {
            new.remember_ready(builds);
        }
        if new.phase == "failed" {
            let version = &new.to.version;
            let why = AppError::new(format!("{} failed to start on {version}", new.name))
                .said("engineRestartSpared", [("name", &new.name), ("version", version)])
                .answer();
            for other in &mut self.restarts {
                if other.cell != new.cell && other.pending() && !other.committed() && other.to.version == *version {
                    *other = other.changed("stayed", Some(why.clone()));
                    other.remember_ready(builds);
                }
            }
        }
        if let Some(row) = self.restarts.iter_mut().find(|one| *one == previous) {
            *row = new;
        }
    }

    pub(super) fn restarts_json(&self) -> Value {
        Value::Array(self.restarts.iter().map(Restart::json).collect())
    }

    /// Only one fresh drain can begin. A previously started job has priority when its machine reports again.
    pub(super) fn next(&self) -> Option<&Restart> {
        let mut live = self.restarts.iter().filter(|one| one.pending() && !one.silent);
        live.clone().find(|job| job.reserves()).or_else(|| live.next())
    }
}

impl EngineMoves<'_> {
    fn holding(&self, cell: &str) -> Option<Restart> {
        self.jobs().into_iter().map(|(_, job)| job).find(|job| job.cell == cell && job.holds())
    }

    pub(crate) fn held(&self, cell: &str) -> bool {
        self.holding(cell).is_some()
    }

    pub(crate) fn check_talk(&self, cell: &str) -> Result<(), AppError> {
        if let Some(job) = self.holding(cell) {
            return Err(AppError::with_status(format!("{} is restarting on a new engine version", job.name), 409)
                .said("cellTalkRestarting", [("cell", &job.name)]));
        }
        Ok(())
    }

    /// Preserve the same refusal, translation key and arguments the engine strip displays.
    pub(crate) fn failed_talk(&self, cell: &str) -> Option<Value> {
        self.app.admin.read(|doc| {
            for engine in Kept::engines(doc) {
                let Ok(mut kept) = Kept::of(doc, engine) else { continue };
                if kept.restarts.iter().any(|job| job.cell == cell && job.phase == "failed") {
                    kept.forget_resolved(doc, &BuildOn::all(doc, &self.app.runners).ok()?);
                    if let Some(job) = kept.restarts.into_iter().find(|job| job.cell == cell && job.phase == "failed") {
                        return job.why;
                    }
                }
            }
            None
        })
    }

    fn model_name(&self, doc: &Document, build: &BuildOn) -> String {
        Restart::reported_name(doc, build)
            .map(str::to_string)
            .unwrap_or_else(|| ModelName::of(build.slot.get("config"), &SlotModel::path(self.app, build.slot), build.cell))
    }

    /// After the stop is committed, the same cell is owed a start wherever its current settings place it.
    pub(super) fn follow(&self, doc: &Document, job: &mut Restart, build: &BuildOn) {
        if let Some(to) = Restart::target(build) {
            job.to = to;
        }
        job.place = Restart::place(doc, build);
        if build.host != job.host {
            job.host.clone_from(&build.host);
            job.output = MachineOutputs::output_id(&build.host, &self.model_name(doc, build));
            job.silent = false;
            if job.phase == "loading" {
                *job = job.changed("starting", None);
                job.loading_since = None;
            }
        }
    }

    pub(super) fn enqueue(
        &self,
        doc: &Document,
        kept: &mut Kept,
        engine: &str,
        cells: &[String],
        back: bool,
    ) -> Result<(), AppError> {
        for build in BuildOn::all(doc, &self.app.runners)?.into_iter().filter(|b| cells.iter().any(|id| id == b.cell)) {
            let Some(to) = Restart::target(&build) else { continue };
            let previous = kept.restarts.iter().find(|one| one.cell == build.cell);
            if let Some(job) = previous.filter(|j| j.committed()) {
                return Err(job.busy());
            }
            let retry = back && previous.is_some_and(|one| one.phase == "failed");
            kept.restarts.retain(|one| one.cell != build.cell);
            if (!build.up && !retry) || (build.up && build.began_on(engine, &to.version)) {
                continue;
            }
            let name = self.model_name(doc, &build);
            kept.restarts.push(Restart {
                cell: build.cell.to_string(),
                host: build.host.clone(),
                output: MachineOutputs::output_id(&build.host, &name),
                name: EngineIds::assembly_name(build.slot).unwrap_or(name),
                to,
                place: Restart::place(doc, &build),
                phase: if retry && !build.up { "starting" } else { "queued" }.to_string(),
                tries: 0,
                after: None,
                stop_error: None,
                ready_before: Value::Null,
                silent: false,
                why: None,
                loading_since: None,
            });
        }
        Ok(())
    }

    /// Explicit recovery of a move made before automatic restarts. No settings are written.
    pub(super) fn restart(&self, body: &Value, cell: &str) -> Result<Value, AppError> {
        let engine = Self::engine(body)?;
        if body.get("builds").is_some() || body.get("newest").is_some() {
            return Err(AppError::new("a restart cannot also move builds"));
        }
        let to = Self::target(body)?;
        self.app.engine_moves.none_runs(&engine)?;
        {
            let _membership = self.app.on_demand.membership();
            self.write(&engine, |doc, kept| {
                let builds = BuildOn::all(doc, &self.app.runners)?;
                let valid = builds.iter().any(|b| {
                    b.cell == cell
                        && b.up
                        && b.engine == engine
                        && Restart::target(b).as_ref() == Some(&to)
                        && b.ran
                            .as_ref()
                            .is_some_and(|run| run.engine == engine && run.version.as_ref().is_some_and(|v| v != &to.version))
                });
                if !valid {
                    let name = builds.iter().find(|b| b.cell == cell).and_then(|b| EngineIds::assembly_name(b.slot));
                    return Err(match name {
                        Some(name) => AppError::with_status(format!("{name}: the running build changed"), 409)
                            .said("engineRestartChanged", [("name", name)]),
                        None => {
                            AppError::with_status("the running build changed", 409).said("engineMoveOver", [("engine", &engine)])
                        }
                    });
                }
                self.enqueue(doc, kept, &engine, &[cell.to_string()], false)
            })?;
        }
        self.state()
    }
}
