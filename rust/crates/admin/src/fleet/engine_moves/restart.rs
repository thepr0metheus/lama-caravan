//! A move and a return share one queue per engine. The saved target includes the row key because numbers are reusable.
//! No entry in an older document means no automatic restart, even for a process left on the previous version.

use super::phase::Phase;
use super::{BuildOn, Document, EngineIds, EngineMoves, IdSeen, Kept, Topology};
use crate::fleet::machine_cells::SlotModel;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::on_demand::OnDemandGroups;
use rules::{AppError, Coerce, ModelName};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Restart {
    pub(super) cell: String,
    pub(super) host: String,
    pub(super) output: String,
    pub(super) name: String,
    pub(super) to: IdSeen,
    pub(super) place: Value,
    pub(super) phase: Phase,
    pub(super) tries: u32,
    /// Nothing is ordered for it before this moment of the controller's: a retry waits for it, and of a build put back while its machine was silent it is that moment.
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
            phase: Phase::read(&word("phase")?)?,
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
            "to":self.to.json(),"place":self.place,"tries":self.tries,"after":self.after,"phase":self.phase.word(),"silent":self.silent,"why":self.why,"loadingSince":self.loading_since});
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

    /// Whether the caravan owes its build a start: it stopped the build itself, and the build did not get ready. A person's word on the build takes this record away,
    /// and the debt with it (`PersonsWord`) (#772).
    pub(super) fn is_due(&self) -> bool {
        self.phase == Phase::Failed
    }

    pub(super) fn holds(&self) -> bool {
        self.reserves() && !self.silent
    }

    pub(super) fn reserves(&self) -> bool {
        self.pending() && self.phase != Phase::Queued
    }

    pub(super) fn busy(&self) -> AppError {
        AppError::with_status(format!("{}: the engine is restarting this build", self.name), 409)
            .said("engineRestartBusy", [("name", &self.name)])
    }

    /// `why` as the strip and the conversation of the build say it. A refusal of the on-demand groups names the build and the group by their ids, which a person
    /// reads nowhere else: here it is the name of the build and the cards of the group (#772).
    pub(super) fn reason(&self, doc: &Document, mut why: AppError) -> Value {
        for (param, word) in why.said.iter_mut().flat_map(|said| &mut said.params) {
            if param == "cell" && *word == self.cell {
                word.clone_from(&self.name);
            } else if param == "group"
                && let Some(cards) = OnDemandGroups::shown_as(doc, word)
            {
                *word = cards;
            }
        }
        why.answer()
    }

    pub(super) fn committed(&self) -> bool {
        matches!(self.phase, Phase::Stopping | Phase::Starting | Phase::Loading)
    }

    /// Whether the start it was asked for is the one `build` is still to take: on that machine, by that row.
    fn asked_of(&self, build: &BuildOn) -> bool {
        self.host == build.host && Self::target(build).as_ref() == Some(&self.to)
    }

    pub(super) fn current(&self, doc: &Document, build: &BuildOn) -> bool {
        self.asked_of(build) && self.place == Self::place(doc, build)
    }

    /// The build of `builds` it still has to do with: whichever it began to stop, and one it has not while that runs on as it was asked for.
    pub(super) fn at_work<'b, 'doc>(&self, doc: &Document, builds: &'b [BuildOn<'doc>]) -> Option<&'b BuildOn<'doc>> {
        builds.iter().find(|build| build.cell == self.cell && (self.committed() || (build.up && self.current(doc, build))))
    }

    /// The end of a restart not begun whose build was taken into a group, or whose group changed or is gone: it works on as it did, and the strip says why (#772).
    pub(super) fn displaced(&self, doc: &Document, builds: &[BuildOn<'_>]) -> Option<Self> {
        let build = builds.iter().find(|build| build.cell == self.cell && build.up)?;
        if self.committed() || !self.asked_of(build) || self.place == Self::place(doc, build) {
            return None;
        }
        let why = AppError::new(format!("the on-demand group of {} changed before its restart", self.name))
            .said("engineRestartPlace", std::iter::empty::<(&str, &str)>());
        Some(self.changed(Phase::Stayed, Some(why.answer())))
    }

    /// The start owed to a build that was put on `to` at `now` while its machine was silent: nobody can ask how far the restart came, so once the machine
    /// answers it is taken from the stop again (#772).
    fn owed(&self, to: IdSeen, place: Value, now: f64) -> Self {
        let again = self.changed(Phase::Stopping, None);
        Self { to, place, tries: 0, after: Some(now), stop_error: None, loading_since: None, silent: true, ..again }
    }

    /// Whether `build`, put back while its machine was silent, runs on as it did, on the version it is put back on: nothing is owed to it then. A run first heard of
    /// after that is of a start sent before it, for another version, though the report of it is taken for one of this (`RunEngine::follow`).
    pub(super) fn never_left(&self, engine: &str, build: &BuildOn) -> bool {
        let put_back = self.after.filter(|_| self.phase == Phase::Stopping && self.stop_error.is_none());
        let heard = build.ran.as_ref().map(|run| run.at as f64);
        build.up && build.began_on(engine, &self.to.version) && heard.zip(put_back).is_some_and(|(heard, back)| heard < back)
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
                && (job.phase != Phase::Stayed || build.up)
                && !job.to.ready_since(build.slot, &job.ready_before)
        });
    }

    /// Finish the failure and spare the remaining live builds in the very same document write.
    pub(super) fn finish_restart(&mut self, previous: &Restart, mut new: Restart, builds: &[BuildOn<'_>]) {
        if !new.pending() {
            new.remember_ready(builds);
        }
        if new.phase == Phase::Failed {
            let version = &new.to.version;
            let why = AppError::new(format!("{} failed to start on {version}", new.name))
                .said("engineRestartSpared", [("name", &new.name), ("version", version)])
                .answer();
            for other in &mut self.restarts {
                if other.cell != new.cell && other.pending() && !other.committed() && other.to.version == *version {
                    *other = other.changed(Phase::Stayed, Some(why.clone()));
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
                if kept.restarts.iter().any(|job| job.cell == cell && job.phase == Phase::Failed) {
                    kept.forget_resolved(doc, &BuildOn::all(doc, &self.app.runners).ok()?);
                    if let Some(job) = kept.restarts.into_iter().find(|job| job.cell == cell && job.phase == Phase::Failed) {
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

    /// What a restart calls `build`: its name, else its model's, with its cell beside it where another build of the engine is called the same (#772).
    fn called(&self, doc: &Document, builds: &[BuildOn], build: &BuildOn) -> String {
        let name = |one: &BuildOn| EngineIds::assembly_name(one.slot).unwrap_or_else(|| self.model_name(doc, one));
        let mine = name(build);
        let twin = builds.iter().any(|one| one.engine == build.engine && one.cell != build.cell && name(one) == mine);
        if twin { format!("{mine} ({})", build.cell) } else { mine }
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
            if job.phase == Phase::Loading {
                *job = job.changed(Phase::Starting, None);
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
        changing: &BTreeSet<String>,
    ) -> Result<(), AppError> {
        let builds = BuildOn::all(doc, &self.app.runners)?;
        for build in builds.iter().filter(|b| cells.iter().any(|id| id == b.cell)) {
            let Some(to) = Restart::target(build) else { continue };
            let previous = kept.restarts.iter_mut().find(|one| one.cell == build.cell);
            // The start is owed on the version it is put on now, a new one as well as the one before (#772).
            let retry = previous.as_ref().is_some_and(|one| one.is_due());
            if let Some(job) = previous.filter(|one| one.committed()) {
                if !(back && job.silent) {
                    return Err(job.busy());
                }
                *job = job.owed(to, Restart::place(doc, build), self.app.now());
                continue;
            }
            kept.restarts.retain(|one| one.cell != build.cell);
            if (!build.up && !retry) || (build.up && build.began_on(engine, &to.version)) {
                continue;
            }
            // Its group gave the card to a neighbour meanwhile. It comes back at its next request, as every assembly of a group does; a start past the group finds no memory.
            if !build.up && OnDemandGroups::card_taken(doc, build.cell, changing) {
                continue;
            }
            kept.restarts.push(Restart {
                cell: build.cell.to_string(),
                host: build.host.clone(),
                output: MachineOutputs::output_id(&build.host, &self.model_name(doc, build)),
                name: self.called(doc, &builds, build),
                to,
                place: Restart::place(doc, build),
                phase: if retry && !build.up { Phase::Starting } else { Phase::Queued },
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
                    let name = builds.iter().find(|b| b.cell == cell).map(|b| self.called(doc, &builds, b));
                    return Err(match name {
                        Some(name) => AppError::with_status(format!("{name}: the running build changed"), 409)
                            .said("engineRestartChanged", [("name", name)]),
                        None => {
                            AppError::with_status("the running build changed", 409).said("engineMoveOver", [("engine", &engine)])
                        }
                    });
                }
                self.enqueue(doc, kept, &engine, &[cell.to_string()], false, &BTreeSet::new())
            })?;
        }
        self.state()
    }
}
