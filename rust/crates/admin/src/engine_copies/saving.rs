//! A copy saved (#225): what the controller fetches itself and what a machine's scout makes, under one job, then the inventory written
//! whole. A copy of a repository or of pip packages takes the machine whose scout makes its pieces (`hostId`); a copy of an archive takes
//! one only to keep the wheels of the version as that machine installed it.

use super::EngineCopies;
use super::inventory::CopyInventory;
use super::save::{CopyFetch, CopyWant};
use super::scout_made::ScoutMade;
use super::store::CopyStore;
use rules::{AppError, Coerce, EnginePlan};
use serde_json::Value;

impl EngineCopies<'_> {
    /// `{engine, version?, hostId?}`: the copy of the version the engine's package pins saved by `by`, as a job; its status at once.
    /// Refused before the job: no such engine (404), a version other than the one the package pins, a licence that keeps no copy, a store
    /// that takes none, a job that runs (409); no machine for a copy that takes a scout (400), a machine that never reported (404), a
    /// scout older than `ScoutMade::SCOUT` (409).
    pub fn save(&self, body: &Value, by: &str) -> Result<Value, AppError> {
        let (plan, licence) = self.asked_plan(body)?;
        let (wants, licence) = Self::wanted(&plan, licence.as_deref())
            .map_err(|refused| AppError::with_status(Coerce::text(refused.get("words")), 409))?;
        let maker = self.maker(&plan, body)?;
        let store = self.store();
        store.usable().map_err(|refused| AppError::with_status(refused.to_string(), 409))?;
        let job = &self.app.engine_copies;
        job.begin("save", &plan.tag(), self.app.now_whole())?;
        let Some(app) = self.app.shared() else {
            job.end(Err("the controller is not shared: no job starts".to_string()), self.app.now_whole());
            return Ok(job.status_since(0));
        };
        let by = by.to_string();
        let started = std::thread::Builder::new().name("engine-copy".to_string()).spawn(move || {
            let ended = EngineCopies::of(&app).saved(&store, &plan, &wants, (&licence, &by), maker.as_deref());
            app.engine_copies.end(ended, app.now_whole());
        });
        if let Err(error) = started {
            job.end(Err(format!("the job did not start: {error}")), self.app.now_whole());
        }
        Ok(job.status_since(0))
    }

    /// The plan of the engine a body names, and the licence its package says: the version its package pins, and no other.
    fn asked_plan(&self, body: &Value) -> Result<(EnginePlan, Option<String>), AppError> {
        let engine = Coerce::stripped(body.get("engine"));
        if engine.is_empty() {
            return Err(AppError::new("engine is required"));
        }
        let (plan, licence) = self.plan_of(&engine)?;
        let asked = Coerce::stripped(body.get("version"));
        if !asked.is_empty() && asked != plan.version() {
            return Err(AppError::with_status(
                format!(
                    "{engine}'s package pins {}: a copy is made of the version its package pins, not of {asked}",
                    plan.version()
                ),
                409,
            ));
        }
        Ok((plan, licence))
    }

    /// The machine whose scout makes the copy's pieces, held to it before the job: required for a repository or pip packages, taken for
    /// an archive when said.
    fn maker(&self, plan: &EnginePlan, body: &Value) -> Result<Option<String>, AppError> {
        let host = Coerce::stripped(body.get("hostId"));
        if host.is_empty() {
            if CopyWant::takes_a_scout(plan) {
                return Err(AppError::new(format!(
                    "hostId is required: a copy of a {} source is made by a machine's scout — say which",
                    plan.source.kind()
                )));
            }
            return Ok(None);
        }
        Ok(Some(ScoutMade::of(self.app, &host)?.host_id().to_string()))
    }

    /// The save, on the job's thread: each piece the controller fetches, then each a scout makes, then the inventory written whole.
    /// `saved` is the licence and the account that saved it.
    pub(super) fn saved(
        &self,
        store: &CopyStore,
        plan: &EnginePlan,
        wants: &[CopyWant],
        saved: (&str, &str),
        maker: Option<&str>,
    ) -> Result<(), String> {
        let job = &self.app.engine_copies;
        job.say(&format!("saving a copy of {} into {}", plan.tag(), store.root().display()));
        store.clear_incoming();
        let fetch = CopyFetch { http: &self.app.http, store, job };
        let mut pieces = wants.iter().map(|want| fetch.take(want)).collect::<Result<Vec<_>, String>>()?;
        let mut said = None;
        if let Some(host) = maker {
            let scout = ScoutMade::of(self.app, host).map_err(|refused| refused.message)?;
            let (made, wheels) = scout.take(plan, &fetch)?;
            pieces.extend(made);
            said = wheels;
        }
        let (licence, by) = saved;
        let mut inventory = CopyInventory::of(plan, licence, pieces, by, self.app.now_whole());
        if let Some(wheels) = said {
            wheels.fits(&inventory.pieces).map_err(|why| format!("the copy of {} is not saved: {why}", plan.tag()))?;
            inventory.wheels = wheels;
        }
        if let Some(gap) = inventory.wheels.gap() {
            job.say(&format!("the copy of {} does not hold all of the version's wheels: {gap}", plan.tag()));
        }
        store.write(&inventory)?;
        job.say(&format!("the copy of {} is saved: {} pieces, {} bytes", plan.tag(), inventory.pieces.len(), inventory.bytes()));
        Ok(())
    }
}
