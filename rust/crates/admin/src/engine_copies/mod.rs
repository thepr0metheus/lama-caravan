//! Copies of engine versions on the NAS (#225): so that a version installs again whatever its author does with the files — a release
//! taken down, a tag moved, a feed frozen. The copy is the version's pinned pieces, each in the store by its SHA-256, with an inventory of
//! the version; a scout installs from it through the controller (docs/engine-packages.md, «Копия на NAS»).
//!
//! What is decided here, and why:
//! - **Whether a copy may be kept** is read off the package's licence (`rules::CopyLicence`): a rule of its SPDX expression, not a field.
//! - **The controller fetches what a SHA-256 pins** — a source's archive, the files beside a source — itself: the pin vouches for the
//!   bytes, no machine is needed, and they come once from their author to the NAS (`save.rs`). A repository's snapshot and the wheels of
//!   a version need git and pip, which the controller's image does not have: a machine's scout makes those (`scout_made.rs`).
//! - **A scout installs from the copy first** (`serving`): a copy that is never used is never tested.
//! - **One job at a time** (`job.rs`): a copy saved or checked. A removal is refused while one runs, so that no piece a running save just
//!   kept is taken for nobody's.
//! - **The store is never made by the controller** (`store.rs`): the NAS share is mounted at it.

mod check;
pub mod inventory;
pub mod job;
pub mod save;
mod saving;
pub mod scout_made;
pub mod store;
#[cfg(test)]
mod tests;
pub mod wheels;

use crate::app::App;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::runner::PackageFacts;
use inventory::CopyInventory;
use rules::{AppError, Coerce, CopyLicence, EnginePlan, PinForms};
use save::CopyWant;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use store::CopyStore;

/// The copies of this controller.
pub struct EngineCopies<'app> {
    app: &'app App,
}

impl<'app> EngineCopies<'app> {
    /// The copies of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The store, as the controller's paths say it.
    pub fn store(&self) -> CopyStore {
        let paths = &self.app.paths;
        CopyStore::new(paths.engine_copies_dir.clone(), paths.data_dir.clone(), paths.engine_copies_limit)
    }

    /// The plan of the engine `engine` — of the catalog, or added by link — and the licence its package says; refused in words when
    /// there is none to copy.
    fn plan_of(&self, engine: &str) -> Result<(EnginePlan, Option<String>), AppError> {
        let runners = &self.app.runners;
        if let Some(plan) = runners.plan(engine) {
            return Ok((plan.clone(), runners.catalog_facts(engine).and_then(|facts| facts.license.clone())));
        }
        let linked = self.app.admin.read(|doc| EngineAdds::linked(doc, runners))?;
        match linked.get(engine).map(|package| &package.reading) {
            Some(Ok(facts)) => match &facts.plan {
                Some(plan) => Ok((plan.clone(), facts.license.clone())),
                None => {
                    Err(AppError::with_status(format!("{engine}: its package says no source: there is nothing to copy"), 409))
                }
            },
            Some(Err(refusal)) => Err(AppError::with_status(format!("{engine}: its package does not read: {refusal}"), 409)),
            None if runners.knows(engine) => {
                Err(AppError::with_status(format!("{engine}: its package says no source: there is nothing to copy"), 409))
            }
            None => Err(AppError::with_status(format!("no engine {engine:?} in the catalog"), 404)),
        }
    }

    /// Whether a copy of `plan` under `licence` may be kept: the pieces the controller fetches and the licence, or the refusal as the
    /// page says it: `{why, id, words}`.
    fn wanted(plan: &EnginePlan, licence: Option<&str>) -> Result<(Vec<CopyWant>, String), Value> {
        let Some(spdx) = licence else {
            return Err(json!({"why": "unread", "id": "", "words": format!("{}: its package says no licence", plan.tag())}));
        };
        CopyLicence::judge(spdx).map_err(|refusal| {
            json!({"why": refusal.why.word(), "id": refusal.id, "words": format!("a copy of {} is not kept: {refusal}", plan.tag())})
        })?;
        Ok((CopyWant::of(plan), spdx.to_string()))
    }

    /// The copy an install of `plan` is handed: one of its pins, every piece in the store at its size, and not found broken at its last
    /// check; none when there is no such copy, or no store to hold it.
    pub fn serving(&self, plan: &EnginePlan) -> Option<CopyInventory> {
        let store = self.store();
        store.usable().ok()?;
        let inventory = store.inventory(&plan.engine, plan.version()).ok().flatten()?;
        let whole = inventory.pieces.iter().all(|piece| store.holds(&piece.sha256, piece.bytes));
        (inventory.serves(plan) && whole && inventory.checked.broken.is_none()).then_some(inventory)
    }

    /// The file of the piece `sha256` and its name, for a scout that installs from a copy: only a piece an inventory names and the store
    /// holds. Refused: no SHA-256 (400), a store that takes none (409), a piece no copy names (404).
    pub fn piece(&self, sha256: &str) -> Result<(PathBuf, String), AppError> {
        if !PinForms::sha256(sha256) {
            return Err(AppError::new(format!("sha256 names a piece by its SHA-256: {sha256:?}")));
        }
        let store = self.store();
        store.usable().map_err(|refused| AppError::with_status(refused.to_string(), 409))?;
        let named = store
            .inventories()
            .into_iter()
            .flatten()
            .flat_map(|inventory| inventory.pieces)
            .find(|piece| piece.sha256 == sha256 && store.holds(&piece.sha256, piece.bytes));
        let piece = named.ok_or_else(|| AppError::with_status(format!("no copy holds a piece of SHA-256 {sha256}"), 404))?;
        Ok((store.piece(sha256), piece.name))
    }

    /// `{engine, version}`: the copy taken away — its inventory and each piece no other copy names. Refused while a job runs (409), a copy
    /// that is not there (404).
    pub fn delete(&self, body: &Value) -> Result<Value, AppError> {
        let (engine, version) = Self::named(body)?;
        let store = self.store();
        store.usable().map_err(|refused| AppError::with_status(refused.to_string(), 409))?;
        if let Some(running) = self.app.engine_copies.running() {
            return Err(AppError::with_status(format!("a copy job runs ({running}): a copy is removed once it ends"), 409));
        }
        if store.inventory(&engine, &version).map_err(|why| AppError::with_status(why, 409))?.is_none() {
            return Err(AppError::with_status(format!("no copy of {engine}@{version}"), 404));
        }
        let (freed, kept) = store.remove(&engine, &version).map_err(|why| AppError::with_status(why, 500))?;
        Ok(
            json!({"ok": true, "engine": engine, "version": version, "freedBytes": freed, "kept": kept, "store": self.store_json(&store)}),
        )
    }

    /// `engine` and `version` of a body, both required and each a word that names one folder.
    fn named(body: &Value) -> Result<(String, String), AppError> {
        let (engine, version) = (Coerce::stripped(body.get("engine")), Coerce::stripped(body.get("version")));
        if engine.is_empty() || version.is_empty() {
            return Err(AppError::new("engine and version are required"));
        }
        Ok((engine, version))
    }

    /// The job, with its lines after the first `since`.
    pub fn status(&self, since: &str) -> Result<Value, AppError> {
        let since: u64 = match Coerce::strip(since) {
            "" => 0,
            said => said.parse().map_err(|_| AppError::new(format!("since is a count of lines: {said}")))?,
        };
        Ok(self.app.engine_copies.status_since(since))
    }

    /// What the store is now: its folder, whether it takes copies and why not, its limit, what its pieces take and what its disk has free.
    fn store_json(&self, store: &CopyStore) -> Value {
        let refused = store.usable().err();
        json!({
            "root": store.root().display().to_string(), "usable": refused.is_none(),
            "refused": refused.as_ref().map(|refused| json!({"why": refused.word(), "words": refused.to_string()})),
            "limitBytes": store.limit(), "usedBytes": store.used(), "freeBytes": store.free(),
        })
    }

    /// Every copy with what it takes and whether its pieces are there, what each engine with a source would be copied as or why not, the
    /// store and the job. A copy whose pieces are not all there is `broken`, its missing pieces named; one that holds them all and not
    /// all of its version's wheels is `partial`, why in `gap` (#323); an inventory that does not read is said with its file, never left
    /// out.
    pub fn list(&self) -> Result<Value, AppError> {
        let store = self.store();
        let copies: Vec<Value> = store
            .inventories()
            .into_iter()
            .map(|read| match read {
                Ok(inventory) => self.copy_json(&store, &inventory),
                Err((file, why)) => json!({"unreadable": file.display().to_string(), "why": why}),
            })
            .collect();
        Ok(json!({
            "ok": true, "store": self.store_json(&store), "copies": copies, "savable": self.savable()?,
            "job": self.app.engine_copies.status_since(u64::MAX),
        }))
    }

    fn copy_json(&self, store: &CopyStore, inventory: &CopyInventory) -> Value {
        let missing: Vec<&str> = inventory
            .pieces
            .iter()
            .filter(|piece| !store.holds(&piece.sha256, piece.bytes))
            .map(|piece| piece.name.as_str())
            .collect();
        let gap = inventory.wheels.gap();
        let state = match (missing.is_empty(), &gap) {
            (false, _) => "broken",
            (true, Some(_)) => "partial",
            (true, None) => "whole",
        };
        let mut said = inventory.json();
        Coerce::put(&mut said, "bytes", json!(inventory.bytes()));
        Coerce::put(&mut said, "state", json!(state));
        Coerce::put(&mut said, "missing", json!(missing));
        Coerce::put(&mut said, "gap", json!(gap));
        said
    }

    /// Each package — of the catalog, or added by link and readable — by its engine's id: the version its source pins and whether a copy
    /// of it is the controller's to make, or why not (`refused`: `{why, id, words}`). A package that says no source has no version, and
    /// says so (`why: source`): there is nothing to copy.
    fn savable(&self) -> Result<Map<String, Value>, AppError> {
        let runners = &self.app.runners;
        let linked = self.app.admin.read(|doc| EngineAdds::linked(doc, runners))?;
        let catalog = runners.catalog_packages();
        let by_link = linked.all().filter_map(|package| package.reading.as_ref().ok());
        Ok(catalog.chain(by_link).map(|facts| (facts.id.clone(), Self::savable_of(facts))).collect())
    }

    /// What the package `facts` would be copied as, or why not: the version its source pins, whether a copy of it is the controller's to
    /// make, and whether a scout makes part of it; a package that says no source has no version, and says so (`why: source`).
    fn savable_of(facts: &PackageFacts) -> Value {
        match &facts.plan {
            Some(plan) => {
                let refused = Self::wanted(plan, facts.license.as_deref()).err();
                let machine = CopyWant::takes_a_scout(plan);
                json!({"version": plan.version(), "savable": refused.is_none(), "machine": machine, "refused": refused})
            }
            None => {
                let words = format!("{}: its package says no source: there is nothing to copy", facts.id);
                json!({"version": null, "savable": false, "machine": false, "refused": {"why": "source", "id": "", "words": words}})
            }
        }
    }
}
