//! The versions of engines on this controller's machines (#222, docs/engine-packages.md), through their scouts: what every machine has
//! installed and starts on (#306, `EngineChoices`), and a version removed. The caravan installs no version itself since #715: an agent
//! installs one by the words of the window «Install an engine» (#714), and the scout's report lists it. What can be refused here is
//! refused before the machine is asked: no such machine, a scout that does not remove versions. What the machine itself refuses — no such
//! version, a cell on it — comes back in its words, with its status.

use super::engine_moves::VersionNeed;
use super::engine_trials::EngineTrialRuns;
use super::reports::FleetReads;
use super::scout::ScoutCall;
use super::start::ScoutVersion;
use crate::app::App;
use crate::domain::engine_choices::{EngineChoices, EnginePins};
use crate::domain::engine_trials::EngineTrials;
use crate::domain::host::HostRecord;
use crate::domain::installed_engines::InstalledEngines;
use crate::store::topology::Topology;
use rules::{AppError, Coerce, ScoutPlatform};
use serde_json::{Value, json};

/// The installs of this controller's machines.
pub struct EngineInstalls<'app> {
    app: &'app App,
}

impl<'app> EngineInstalls<'app> {
    /// The scout that removes an installed version (its `POST /api/engines/uninstall`): the one that first installed them. A removal says
    /// its own need and its own words, for the install leaves the controller and the removal stays (#715).
    pub const REMOVES: [u32; 3] = [2, 56, 0];
    /// A removal is answered once the version's folder is gone: thousands of files of a venv.
    const REMOVE: u64 = 300;

    /// The installs of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The scout of `host_id` of `need` or newer, which does what `does` says; a machine that never reported is 404, an older scout is
    /// refused in words that say what to do.
    pub(crate) fn scout_of(app: &'app App, host_id: &str, need: [u32; 3], does: &str) -> Result<ScoutCall<'app>, AppError> {
        let scout = ScoutCall::of_host(app, host_id)?;
        let have = app
            .admin
            .change(|doc| Coerce::text(Topology::of(doc).hosts().get(scout.host_id()).and_then(|host| host.get("scoutVersion"))));
        if ScoutVersion::older(&have, &need) {
            return Err(AppError::with_status(
                format!("{}: its scout {have} does not {does} — update the scout to {}", scout.host_id(), Self::word(need)),
                409,
            ));
        }
        Ok(scout)
    }

    /// Whether the scout of `version` is `need` or newer, by its word: a version nothing said is no knowledge of it.
    fn at_least(version: &str, need: [u32; 3]) -> bool {
        ScoutVersion::of(version).is_some_and(|parts| parts.as_slice() >= need.as_slice())
    }

    /// A scout's version in the words a scout says it: `2.56.0`.
    fn word([major, minor, patch]: [u32; 3]) -> String {
        format!("{major}.{minor}.{patch}")
    }

    /// `{hostId, engine, version}`: one installed version removed from the machine, its folder and nothing else. Refused while a build needs
    /// the version (`VersionNeed`, #760). The machine's list of installs goes into its record at once, so a page reads it before the next
    /// report.
    pub fn uninstall(&self, body: &Value) -> Result<Value, AppError> {
        let said = |key: &str| Coerce::stripped(body.get(key));
        let (host_id, engine, version) = (said("hostId"), said("engine"), said("version"));
        if engine.is_empty() || version.is_empty() {
            return Err(AppError::new("engine and version are required"));
        }
        let scout = Self::scout_of(self.app, &host_id, Self::REMOVES, "remove engine versions")?;
        VersionNeed::let_go(self.app, scout.host_id(), &engine, &version)?;
        let asked = json!({"engine": engine, "version": version});
        let answer = scout.post_keyed("/api/engines/uninstall", &asked, Self::REMOVE)?;
        let installed = InstalledEngines::clean(answer.get("installed"));
        if !installed.is_null() {
            self.app.admin.saving(|doc| {
                if let Some(record) = Topology::of(doc).hosts().get_mut(scout.host_id()).filter(|record| record.is_object()) {
                    Coerce::put(record, "installedEngines", installed.clone());
                }
            });
        }
        let removed = answer.get("removed").cloned().unwrap_or(Value::Null);
        Ok(json!({"ok": true, "hostId": scout.host_id(), "engine": engine, "version": version, "removed": removed}))
    }

    /// What every machine with a scout has installed, in the board's order: `installed` is its scout's word, `null` when it says none —
    /// not known, which is not "nothing installed". What its scout can do for an engine is said beside: `cells`, whether its kind runs
    /// assemblies (a scout of a Mac reports alone); `tries`, whether it runs a version's trial (`EngineTrialRuns::SCOUT` or newer, on a kind
    /// that runs assemblies, #223); `trial` the trial it runs or ran last. `needs` says that version, so that the page says why a machine
    /// cannot run one. No copy on the NAS is said since #715: no scout installs from one. `uses` says, of each engine the machine's list names or a version is chosen for (#306), what its assemblies start on
    /// there (`EngineUse::json`).
    pub fn installed(&self) -> Result<Value, AppError> {
        let hosts = FleetReads::of(self.app).hosts();
        let said: Vec<(String, Value, Value)> = self.app.admin.read(|doc| {
            let pins = EnginePins::of(doc, &self.app.runners)?;
            hosts
                .iter()
                .map(|host| {
                    let id = Coerce::text(host.get("id"));
                    let uses = EngineChoices::uses(doc, &pins, &id, host)?;
                    Ok((HostRecord::shown_name(doc, &id), uses, EngineTrials::of_host(doc, &id)?))
                })
                .collect::<Result<_, AppError>>()
        })?;
        let machines: Vec<Value> = hosts
            .iter()
            .zip(said)
            .map(|(host, (name, uses, trials))| {
                let id = Coerce::text(host.get("id"));
                let version = Coerce::text(host.get("scoutVersion"));
                let platform = ScoutPlatform::read(&Coerce::text(host.get("scoutPlatform"))).unwrap_or(ScoutPlatform::UNSAID);
                json!({
                    "hostId": id,
                    "name": name,
                    "online": host.get("state").and_then(Value::as_str) == Some("online"),
                    "scoutVersion": version,
                    "platform": platform.word(),
                    "cells": platform.runs_cells(),
                    "tries": platform.runs_cells() && Self::at_least(&version, EngineTrialRuns::SCOUT),
                    "installed": host.get("installedEngines").cloned().unwrap_or(Value::Null),
                    "trial": host.get("engineTrial").cloned().unwrap_or(Value::Null),
                    "trials": trials,
                    "uses": uses,
                })
            })
            .collect();
        Ok(json!({"ok": true, "machines": machines, "needs": {"trials": Self::word(EngineTrialRuns::SCOUT)}}))
    }
}

#[cfg(test)]
mod tests;
