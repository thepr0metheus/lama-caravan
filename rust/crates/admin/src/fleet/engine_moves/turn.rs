//! One new restart at a time per engine. A silent machine keeps its reservation but lets the next machine go.
//! No machine I/O under either lock. Already started jobs on returning machines resume independently.
//! The controller re-publishes a drain after a reboot before trusting even a fresh proxy report.

use super::phase::Phase;
use super::restart::Restart;
use super::{App, AppError, BuildOn, Document, EngineMoves, FleetReads, Kept, Log, Topology};
use crate::fleet::cell_ops::CellOps;
use crate::fleet::on_demand::{CardHands, OnDemandSwitch, Readiness, demand::ProxyDemand, hands::ScoutHands, silence::Silence};
use crate::topology::RouterOutputs;
use rules::{AfterFailure, OnDemandMark, OnDemandState};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

enum Before {
    Remove,
    Follow,
    Silent,
    Returned,
    Wait,
    Ready,
}

/// Machine operations needed for a restart, in addition to card swaps.
pub(super) trait RestartHands {
    fn start(&self, cell: &str) -> Result<(), AppError>;
    fn stop(&self, cell: &str) -> Result<(), AppError>;
    fn readiness(&self, host: &str, cell: &str) -> Readiness;
    fn pull(&self, host: &str) -> bool;
    fn prepare(&self, cell: &str) -> Result<(), AppError>;
}

impl RestartHands for ScoutHands<'_> {
    fn start(&self, cell: &str) -> Result<(), AppError> {
        self.act(cell, "start")
    }
    fn stop(&self, cell: &str) -> Result<(), AppError> {
        self.act(cell, "stop")
    }
    fn readiness(&self, host: &str, cell: &str) -> Readiness {
        CardHands::readiness(self, host, cell)
    }

    fn pull(&self, host: &str) -> bool {
        FleetReads::of(self.app).pull(host).is_ok()
    }

    fn prepare(&self, cell: &str) -> Result<(), AppError> {
        CellOps::of(self.app).check_restart(cell)
    }
}

impl Restart {
    pub(super) fn group(&self) -> Option<&str> {
        self.place.get("group")?.get("id")?.as_str()
    }

    fn checking_start(&self, engine: &str, build: &BuildOn) -> bool {
        match self.phase {
            Phase::Loading => true,
            // A start accepted just before a crash may already use a newly assigned engine ID.
            Phase::Starting => build.up,
            Phase::Stopping => false,
            Phase::Queued | Phase::Draining | Phase::Stayed | Phase::Failed => {
                build.up && build.began_on(engine, &self.to.version)
            }
        }
    }

    pub(super) fn changed(&self, phase: Phase, why: Option<Value>) -> Self {
        Self { phase, why, silent: false, ..self.clone() }
    }
}

impl EngineMoves<'_> {
    pub(crate) fn watch(app: &Arc<App>) {
        let app = Arc::clone(app);
        let mut published = BTreeMap::new();
        plumbing::Ticking::in_background("engine-restarts", Duration::from_secs(1), move || {
            let moves = EngineMoves::of(&app);
            for (engine, job) in moves.jobs() {
                if let Err(why) = moves.step(&engine, &job, &mut published, &ScoutHands { app: &app }) {
                    Log::line(&format!("[engine-moves] {engine}: {}", why.message));
                }
            }
        });
    }

    /// Include every reservation, even when its machine is silent and a different job has the turn.
    pub(super) fn jobs(&self) -> Vec<(String, Restart)> {
        self.records().into_iter().filter(|(_, job)| job.pending()).collect()
    }

    /// The same with those that came to their end: a person reads of them in the strip.
    pub(super) fn records(&self) -> Vec<(String, Restart)> {
        self.app.admin.read(Self::records_in)
    }

    pub(super) fn records_in(doc: &Document) -> Vec<(String, Restart)> {
        let mut records = Vec::new();
        for engine in Kept::engines(doc) {
            if let Ok(kept) = Kept::of(doc, engine) {
                records.extend(kept.restarts.into_iter().map(|job| (engine.clone(), job)));
            }
        }
        records
    }

    pub(crate) fn marks(&self, marks: &mut BTreeMap<String, Value>) {
        for (_, job) in self.jobs() {
            let state = if job.holds() {
                if self.app.admin.read(|doc| job.served_beside(doc)) {
                    continue;
                }
                OnDemandState::Held
            } else if job.silent && job.reserves() && !marks.contains_key(&job.output) {
                // No group gives a queued request a refusal here. Removing Held alone would send it to the silent machine.
                let machine = self.app.admin.read(|doc| crate::domain::host::HostRecord::shown_name(doc, &job.host));
                OnDemandState::Silent(Silence::words_for(&machine))
            } else {
                continue;
            };
            let mark = OnDemandMark { group: OnDemandMark::MOVE.to_string(), state, after: AfterFailure::default() };
            marks.insert(job.output, mark.json());
        }
    }

    /// Compare with the work actually inspected: a return or another move may have replaced it.
    pub(super) fn advance(&self, engine: &str, job: &Restart, next: Option<Restart>) -> Result<(), AppError> {
        // A committed job already owns its place. It may let it go, but never waits for membership under the build lock.
        let _membership = (!job.committed()).then(|| self.app.on_demand.membership());
        if next.as_ref().is_some_and(|one| one.phase == Phase::Draining)
            && let Some(group) = job.group()
            && self.app.on_demand.swap_of(group).moves(&job.cell)
        {
            return Ok(());
        }
        self.write(engine, |doc, kept| {
            if !kept.restarts.contains(job) {
                return Ok(());
            }
            if job.phase == Phase::Queued
                && next.as_ref().is_some_and(|one| one.phase == Phase::Draining)
                && kept.next() != Some(job)
            {
                return Ok(());
            }
            let builds = BuildOn::all(doc, &self.app.runners)?;
            let build = job.at_work(doc, &builds);
            let slot = Topology::slots_in(doc).and_then(|slots| slots.get(&job.cell)).filter(|slot| slot.is_object());
            let saved = match (next, build) {
                (_, None) if job.committed() && slot.is_some() => {
                    // A broken engine assignment is still a saved cell, not a deletion.
                    let why = AppError::new("engine ID changed or missing")
                        .said("engineMoveWinIdGone", std::iter::empty::<(&str, &str)>());
                    Some(job.changed(Phase::Failed, Some(why.answer())))
                }
                (Some(mut new), Some(build)) => {
                    if job.committed() {
                        self.follow(doc, &mut new, build);
                    }
                    Some(new)
                }
                _ => job.displaced(doc, &builds),
            };
            if let Some(new) = saved {
                kept.finish_restart(job, new, &builds);
            } else {
                kept.restarts.retain(|one| one != job);
            }
            Ok(())
        })
    }

    pub(super) fn refused(&self, engine: &str, job: &Restart, why: AppError, up: bool) -> Result<(), AppError> {
        Log::line(&format!("[engine-moves] {engine} {}: {why}", job.cell));
        let reason = self.app.admin.read(|doc| job.reason(doc, why));
        self.advance(engine, job, Some(job.changed(if up { Phase::Stayed } else { Phase::Failed }, Some(reason))))
    }

    fn expired(&self, doc: &Document, job: &Restart) -> bool {
        let last = Topology::hosts_in(doc)
            .and_then(|hosts| hosts.get(&job.host))
            .and_then(|host| host.get("lastSeen"))
            .and_then(Value::as_f64);
        // After a reboot only a report from the silent machine can bring it back.
        (job.silent && last.is_none()) || Silence::since(self.app, last, self.app.now()).is_some()
    }

    fn silence(&self, engine: &str, job: &Restart) -> Result<(), AppError> {
        if job.silent || !self.app.admin.read(|doc| self.expired(doc, job)) {
            return Ok(());
        }
        self.advance(engine, job, Some(Restart { silent: true, ..job.clone() }))
    }

    pub(super) fn drained(&self, job: &Restart, published: &mut BTreeMap<String, f64>) -> bool {
        if !matches!(job.phase, Phase::Draining | Phase::Stopping) {
            published.remove(&job.cell);
            return true;
        }
        if !published.contains_key(&job.cell) {
            OnDemandSwitch::of(self.app).publish();
        }
        // Its hold is not in the file the proxy goes by, and its requests still come: nobody is stopped under them (issue #769).
        if !RouterOutputs::stand(self.app) {
            return false;
        }
        let since = *published.entry(job.cell.clone()).or_insert_with(|| self.app.now());
        ProxyDemand::of(self.app).read().is_some_and(|demand| {
            self.app.outputs.heard(since, demand.at)
                && demand.of_output(&job.output).running == 0
                && demand.of_page(&job.cell).running == 0
        })
    }

    fn loading(&self, engine: &str, job: &Restart) -> Result<(), AppError> {
        self.advance(
            engine,
            job,
            Some(Restart { loading_since: Some(self.app.now()), after: None, ..job.changed(Phase::Loading, None) }),
        )
    }

    fn waiting(&self, engine: &str, job: &Restart) -> Result<(), AppError> {
        let Some(at) = job.loading_since else { return self.loading(engine, job) };
        if self.app.now() - at <= OnDemandSwitch::START_LIMIT {
            return Ok(());
        }
        let minutes = (OnDemandSwitch::START_LIMIT / 60.0) as u64;
        let why = AppError::new(format!("No health response in {minutes} min"))
            .said("engineRestartTimeout", [("minutes", minutes.to_string())]);
        self.refused(engine, job, why, false)
    }

    fn starting(&self, engine: &str, job: &Restart, hands: &dyn RestartHands) -> Result<(), AppError> {
        if job.phase == Phase::Stopping {
            let after = Some(self.app.now() + OnDemandSwitch::AFTER_STOP);
            return self.advance(
                engine,
                job,
                Some(Restart { after, tries: 0, stop_error: None, ..job.changed(Phase::Starting, None) }),
            );
        }
        match hands.start(&job.cell) {
            Ok(()) => self.loading(engine, job),
            Err(why) if why.message.contains("VRAM") && job.tries < OnDemandSwitch::TRIES => {
                let after = Some(self.app.now() + OnDemandSwitch::RETRY_EVERY);
                self.advance(engine, job, Some(Restart { after, tries: job.tries + 1, ..job.clone() }))
            }
            Err(why) => self.unanswered(engine, job, why, false, hands),
        }
    }

    /// A broken connection can leave a stop in flight. The scout serializes repeated stops of one cell.
    fn stopping(&self, engine: &str, job: &Restart, hands: &dyn RestartHands) -> Result<(), AppError> {
        if let Some(error) = &job.stop_error {
            // A fresh report still sees the process after the scout's TERM and KILL deadlines.
            return self.refused(engine, job, AppError::with_status(error, 502), true);
        }
        Log::line(&format!("[engine-moves] {engine}: restarting {} on {}", job.cell, job.to.version));
        match hands.stop(&job.cell) {
            Ok(()) => self.starting(engine, job, hands),
            Err(why) if why.status == 502 || job.tries > 0 => {
                let mut retry = job.clone();
                retry.tries += 1;
                if retry.tries >= 3 {
                    // Stopping::child in the scout allows ten seconds to end and five after a kill.
                    retry.after = Some(self.app.now() + 15.);
                    retry.stop_error = Some(why.message);
                }
                self.advance(engine, job, Some(retry))
            }
            Err(why) => self.unanswered(engine, job, why, true, hands),
        }
    }

    /// A refusal is final only if a fresh report still shows the old state.
    fn unanswered(&self, engine: &str, job: &Restart, why: AppError, up: bool, hands: &dyn RestartHands) -> Result<(), AppError> {
        if !hands.pull(&job.host) {
            return self.silence(engine, job);
        }
        let alive = self
            .app
            .admin
            .read(|doc| BuildOn::all(doc, &self.app.runners).map(|all| all.iter().any(|b| b.cell == job.cell && b.up)))?;
        if alive == up { self.refused(engine, job, why, up) } else { Ok(()) }
    }

    fn readiness(&self, engine: &str, job: &Restart, hands: &dyn RestartHands) -> Result<(), AppError> {
        match hands.readiness(&job.host, &job.cell) {
            Readiness::Ready(_) | Readiness::Stopped => self.advance(engine, job, None),
            Readiness::Failed(why) | Readiness::FellAgain(why) | Readiness::Unmade(why) => {
                self.refused(engine, job, AppError::new(why), false)
            }
            Readiness::Silent => self.silence(engine, job),
            Readiness::Lost | Readiness::Absent => self.refused(
                engine,
                job,
                AppError::new("the start disappeared").said("engineRestartLost", std::iter::empty::<(&str, &str)>()),
                false,
            ),
            Readiness::NotYet | Readiness::Coming => self.waiting(engine, job),
        }
    }

    /// Check the document before contacting the scout. A vanished machine cannot tell us its build moved or was deleted.
    fn before(&self, engine: &str, job: &Restart) -> Result<Before, AppError> {
        self.app.admin.read(|doc| {
            let builds = BuildOn::all(doc, &self.app.runners)?;
            let Some(build) = job.at_work(doc, &builds) else { return Ok(Before::Remove) };
            if job.committed() && job.host != build.host {
                return Ok(Before::Follow);
            }
            if self.expired(doc, job) {
                return Ok(Before::Silent);
            }
            if job.silent {
                return Ok(Before::Returned);
            }
            if job.never_left(engine, build) {
                return Ok(Before::Remove);
            }
            if job.phase == Phase::Queued && Kept::of(doc, engine)?.next() != Some(job) {
                return Ok(Before::Wait);
            }
            Ok(Before::Ready)
        })
    }

    pub(super) fn step(
        &self,
        engine: &str,
        job: &Restart,
        published: &mut BTreeMap<String, f64>,
        hands: &dyn RestartHands,
    ) -> Result<(), AppError> {
        let cell = &job.cell;
        let before = self.before(engine, job)?;
        if !matches!(before, Before::Ready) {
            published.remove(cell);
        }
        match before {
            Before::Ready => {}
            Before::Wait => return Ok(()),
            Before::Silent => return self.silence(engine, job),
            Before::Returned => return self.advance(engine, job, Some(job.changed(job.phase, None))),
            Before::Follow => return self.advance(engine, job, Some(job.clone())),
            Before::Remove => return self.advance(engine, job, None),
        }
        if job.after.is_some_and(|at| at > self.app.now()) || (job.phase != Phase::Stopping && !self.drained(job, published)) {
            return Ok(());
        }
        if !hands.pull(&job.host) {
            return self.silence(engine, job);
        }
        // A stop by hand may have won while we were asking for the report. If the start wins, the stop follows it.
        let lock = job.committed().then(|| self.app.engine_moves.for_cell(cell));
        let _action = lock.as_ref().map(|one| one.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let doc = self.app.admin.read(Document::clone);
        if !Kept::of(&doc, engine)?.restarts.contains(job) {
            return Ok(());
        }
        let builds = BuildOn::all(&doc, &self.app.runners)?;
        let Some(build) = builds.iter().find(|b| b.cell == cell && (job.committed() || job.current(&doc, b))) else {
            return self.advance(engine, job, None);
        };
        let change = |phase| self.advance(engine, job, Some(job.changed(phase, None)));
        if job.checking_start(engine, build) {
            return self.readiness(engine, job, hands);
        }
        if !build.up {
            return if job.committed() { self.starting(engine, job, hands) } else { self.advance(engine, job, None) };
        }
        if job.phase == Phase::Queued {
            return change(Phase::Draining);
        }
        if job.phase == Phase::Draining {
            return match hands.prepare(cell) {
                Ok(()) => change(Phase::Stopping),
                Err(why) => self.refused(engine, job, why, true),
            };
        }
        // A live old process may have served new requests while its machine was silent.
        if !self.drained(job, published) {
            return Ok(());
        }
        self.stopping(engine, job, hands)
    }
}
