//! The engines a machine installs from their packages (#222, docs/engine-packages.md), through its scout: a version installed — the one
//! the package pins, or another beside it (#306: a tag of its repository, a version of its `[[newer]]`) —, its job followed line by line,
//! a version removed, the version the machine's assemblies start on chosen (#306, `EngineChoices`), and what every machine has installed
//! and starts on. What can be refused here is refused before the machine is asked: no such machine, a scout that does not install
//! engines, an engine whose package says no source, an engine not added to the caravan or whose licence at that version nobody agreed to
//! (#224), a frozen package, a version the catalog does not offer. What the machine itself refuses — what it lacks, an install already
//! running, a cell on the version, a tag it has not — comes back in its words, with its status.

use super::engine_looks::EngineLooks;
use super::engine_trials::{EngineTrialRuns, TrialHanding};
use super::reports::FleetReads;
use super::scout::ScoutCall;
use super::start::ScoutVersion;
use crate::app::App;
use crate::domain::author::Author;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_choices::{EngineChoices, EnginePins};
use crate::domain::engine_installers::EngineInstallers;
use crate::domain::engine_look::{LicenseGuess, RepoSeen};
use crate::domain::engine_trials::EngineTrials;
use crate::domain::engine_versions::{EnginePackage, VersionOffer};
use crate::domain::installed_engines::InstalledEngines;
use crate::domain::runner::PackageFacts;
use crate::engine_copies::EngineCopies;
use crate::engine_copies::scout_made::ScoutMade;
use crate::store::topology::Topology;
use rules::{AppError, Coerce, EngineFolder, EnginePlan, ScoutPlatform};
use serde_json::{Value, json};

/// The installs of this controller's machines.
pub struct EngineInstalls<'app> {
    app: &'app App,
}

impl<'app> EngineInstalls<'app> {
    /// The scout that installs engines: it reads a plan, and its report says what it installed.
    pub const SCOUT: [u32; 3] = [2, 56, 0];
    /// The scout that fetches the files a plan names beside its source (`[[fetch]]`, #225): an older one refuses such a plan by its
    /// field, so the controller asks it of none.
    pub const FETCHES: [u32; 3] = [2, 59, 0];
    /// An install is answered once the scout has looked at the machine's tools: `nvidia-smi`, `python3`.
    const ASK: u64 = 60;
    /// A removal is answered once the version's folder is gone: thousands of files of a venv.
    const REMOVE: u64 = 300;
    const FOLLOW: u64 = 10;

    /// The installs of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The scout of `host_id`, when it installs engines: a machine that never reported is 404, a scout older than `SCOUT` is refused in
    /// words that say what to do.
    fn scout(&self, host_id: &str) -> Result<ScoutCall<'app>, AppError> {
        Self::scout_of(self.app, host_id, Self::SCOUT, "install engines")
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

    /// `{hostId, engine, tag?}`: a version of the engine's package — a package of the catalog's, or one added by link (#224) —, installed
    /// on the machine as its scout's own user: the version the package pins, or with `tag` another one (#306) beside it — a tag of the
    /// package's repository, looked at by the machine's scout for its commit and its licence file, or a version the package names past its
    /// pin (`VersionOffer`). Answers the job's status at once; the job runs on the machine, followed with `status`. Once the scout took
    /// the job, the version is recorded as installed by `by` (`EngineInstallers`, #390), by the agent's `operation` where one made it.
    pub fn install(&self, body: &Value, by: &Author<'_>, operation: Option<&str>) -> Result<Value, AppError> {
        let said = |key: &str| Coerce::stripped(body.get(key));
        let (host_id, engine, tag) = (said("hostId"), said("engine"), said("tag"));
        if engine.is_empty() {
            return Err(AppError::new("engine is required"));
        }
        let facts = self.app.admin.read(|doc| self.package_of(doc, &engine))?;
        let pinned = facts.plan.as_ref().ok_or_else(|| self.no_plan(&engine))?;
        let (plan, licence, words) = if tag.is_empty() || tag == pinned.version() {
            (pinned.clone(), facts.license.clone(), "add it again on /engines")
        } else {
            let (plan, licence) = self.other_version(&host_id, &facts, pinned, &tag)?;
            (plan, licence, "agree to it on /engines, «Update…»")
        };
        if let Some(spdx) = licence
            && !self.app.admin.read(|doc| EngineAdds::agreed(doc, &engine, &spdx, Some(plan.version())))?
        {
            return Err(AppError::with_status(
                format!("{} is under {spdx}, and nobody agreed to it yet: {words}", plan.tag()),
                409,
            ));
        }
        let answer = self.install_plan(&host_id, &plan)?;
        let (host, now) = (Coerce::text(answer.get("hostId")), self.app.now_whole());
        self.app.admin.saving(|doc| EngineInstallers::record(doc, &host, &plan.tag(), by, operation, now))?;
        Ok(answer)
    }

    /// What the package of engine `engine` says, once it is added and says a source: a scout installs nothing of an engine not in the
    /// caravan, whose licence a person agreed to there.
    fn package_of(&self, doc: &crate::store::base::Document, engine: &str) -> Result<PackageFacts, AppError> {
        let facts = EnginePackage::facts(doc, &self.app.runners, engine)?;
        let facts = facts.filter(|facts| facts.plan.is_some()).ok_or_else(|| self.no_plan(engine))?;
        if !EngineAdds::is_added(doc, engine)? {
            return Err(AppError::with_status(
                format!("{engine} is not added to the caravan: add it on /engines first — its licence is agreed to there"),
                409,
            ));
        }
        Ok(facts)
    }

    /// The plan of `version`, another than the one `pinned` installs, and the licence it is under: of a package from git, the tag looked
    /// at on the machine `host_id` by its scout, at the commit and with the licence file it saw there (a licence the caravan cannot name
    /// is refused: nobody could agree to it); of one from an archive or from pip, a version its package names past its pin, under the
    /// package's licence. Refused before the machine is asked: a version that names no folder (400), a frozen package, a version that
    /// comes from the caravan's catalog only (409).
    fn other_version(
        &self,
        host_id: &str,
        facts: &PackageFacts,
        pinned: &EnginePlan,
        version: &str,
    ) -> Result<(EnginePlan, Option<String>), AppError> {
        if !EngineFolder::holds(version) {
            return Err(AppError::new(format!("tag names the folder of one version: {version:?}")));
        }
        let offer = VersionOffer::of(facts).ok_or_else(|| self.no_plan(&pinned.engine))?;
        let VersionOffer::Tags(url) = offer else {
            return Ok((offer.plan_of(pinned, version)?, facts.license.clone()));
        };
        let seen = self.look(host_id, url, version)?;
        let Some(licence) = seen.license.as_ref().and_then(|file| LicenseGuess::of(&file.text)) else {
            let at = seen.license.as_ref().map_or_else(
                || "no licence file at its root".to_string(),
                |file| format!("its licence file {} is no licence the caravan recognizes", file.file),
            );
            return Err(AppError::with_status(
                format!(
                    "{} {version}: {at} — the caravan installs no version whose licence nobody could agree to",
                    pinned.engine
                ),
                409,
            ));
        };
        Ok((VersionOffer::at_tag(pinned, &seen.tag, &seen.commit)?, Some(licence.to_string())))
    }

    /// The tag `tag` of the repository `url` as the scout of `host_id` sees it (`RepoLook`, 2.58.0 or newer): its commit and its licence
    /// file. Its refusals come back in its words, with its status.
    fn look(&self, host_id: &str, url: &str, tag: &str) -> Result<RepoSeen, AppError> {
        let scout = Self::scout_of(self.app, host_id, EngineLooks::SCOUT, "look at repositories")?;
        let said = scout.post_as_said("/api/engines/inspect", &json!({"url": url, "tag": tag}), EngineLooks::LOOK)?;
        let seen = RepoSeen::read(url, &said)?;
        if seen.tag != tag {
            return Err(AppError::with_status(
                format!("{}: its scout looked at {}, not at {tag}", scout.host_id(), seen.tag),
                502,
            ));
        }
        Ok(seen)
    }

    /// `plan` installed on the machine `host_id`: the job's status as its scout answers it. The caravan's copy of the version goes with
    /// it when there is one that serves the plan and the scout takes it (#225): the scout takes it first, its authors when it does not
    /// serve. `copy` in the answer says whether it went.
    pub(crate) fn install_plan(&self, host_id: &str, plan: &EnginePlan) -> Result<Value, AppError> {
        let scout = if plan.fetch.is_empty() {
            self.scout(host_id)?
        } else {
            Self::scout_of(self.app, host_id, Self::FETCHES, "fetch the files a package names beside its source")?
        };
        let mut asked = json!({"plan": plan.json()});
        let copy = EngineCopies::of(self.app).serving(plan).filter(|_| self.takes_copies(scout.host_id()));
        if let Some(copy) = &copy {
            rules::Coerce::put(&mut asked, "copy", copy.handed());
        }
        let (trial, said) = self.trial_of(scout.host_id(), plan)?;
        if let Some(trial) = &trial {
            rules::Coerce::put(&mut asked, "trial", trial.plan.json());
        }
        // An install refused, or a scout not reached, drops the trial's mark with it (`TrialHanding`).
        let job = scout.post_as_said("/api/engines/install", &asked, Self::ASK)?;
        if let Some(trial) = trial {
            trial.taken();
        }
        let (host, version, handed) = (scout.host_id(), plan.version(), copy.is_some());
        Ok(
            json!({"ok": true, "hostId": host, "engine": plan.engine, "version": version, "job": job, "copy": handed, "trial": said}),
        )
    }

    /// The trial an install hands its scout, to run once the version stands whole (#223), and what the answer says of it: `planned`; the
    /// record of a trial refused before any machine was asked (no trial model, no request for its job), kept as the version's verdict;
    /// or null for a scout that runs no trial (older than `EngineTrialRuns::SCOUT`) — its version stays untried, which the page says.
    /// The trial is handed (`EngineTrialRuns::hand`, #361): planned now, it runs after the install, and no group of the machine is
    /// switched on meanwhile.
    fn trial_of(&self, host_id: &str, plan: &EnginePlan) -> Result<(Option<TrialHanding<'app>>, Value), AppError> {
        let have = self
            .app
            .admin
            .change(|doc| Coerce::text(Topology::of(doc).hosts().get(host_id).and_then(|host| host.get("scoutVersion"))));
        if !Self::at_least(&have, EngineTrialRuns::SCOUT) {
            return Ok((None, Value::Null));
        }
        let trials = EngineTrialRuns::of(self.app);
        // A trial that cannot be planned never stops the install: its words are the version's verdict, refused.
        let why = match trials
            .plan(host_id, &plan.engine, plan.version())
            .map(|planned| planned.and_then(|trial| trials.hand(host_id, trial)))
        {
            Ok(Ok(handing)) => return Ok((Some(handing), json!("planned"))),
            Ok(Err(why)) => why,
            Err(refused) => refused.message,
        };
        Ok((None, trials.refuse(host_id, &plan.engine, plan.version(), &why)?))
    }

    /// Whether the scout of `host_id` takes a copy with an install: one older than `ScoutMade::SCOUT` would not read it, and its
    /// install goes to the authors as before.
    fn takes_copies(&self, host_id: &str) -> bool {
        let have = self
            .app
            .admin
            .change(|doc| Coerce::text(Topology::of(doc).hosts().get(host_id).and_then(|host| host.get("scoutVersion"))));
        Self::at_least(&have, ScoutMade::SCOUT)
    }

    /// Why there is no plan: an engine the program knows whose package says no source is not installed by the caravan yet (#229); any
    /// other is no engine of the catalog.
    fn no_plan(&self, engine: &str) -> AppError {
        if self.app.runners.knows(engine) {
            AppError::with_status(format!("{engine}: its package says no source — the caravan does not install it yet"), 409)
        } else {
            AppError::with_status(format!("no engine {engine:?} in the catalog"), 404)
        }
    }

    /// `{hostId, engine, version}`: one installed version removed from the machine, its folder and nothing else. The machine's list of
    /// installs goes into its record at once, so a page reads it before the next report.
    pub fn uninstall(&self, body: &Value) -> Result<Value, AppError> {
        let said = |key: &str| Coerce::stripped(body.get(key));
        let (host_id, engine, version) = (said("hostId"), said("engine"), said("version"));
        if engine.is_empty() || version.is_empty() {
            return Err(AppError::new("engine and version are required"));
        }
        let scout = self.scout(&host_id)?;
        let asked = json!({"engine": engine, "version": version});
        let answer = scout.post_as_said("/api/engines/uninstall", &asked, Self::REMOVE)?;
        let installed = InstalledEngines::clean(answer.get("installed"));
        if !installed.is_null() {
            self.app.admin.saving(|doc| {
                if let Some(record) = Topology::of(doc).hosts().get_mut(scout.host_id()).filter(|record| record.is_object()) {
                    Coerce::put(record, "installedEngines", installed.clone());
                }
            });
        }
        self.app.admin.saving(|doc| EngineInstallers::forget(doc, scout.host_id(), &format!("{engine}@{version}")))?;
        let removed = answer.get("removed").cloned().unwrap_or(Value::Null);
        Ok(json!({"ok": true, "hostId": scout.host_id(), "engine": engine, "version": version, "removed": removed}))
    }

    /// The install job of `host_id`, with its lines after the first `since` (from the first when it says none). A scout that does not
    /// answer is said in the answer, as the build's job is.
    pub fn status(&self, host_id: &str, since: &str) -> Result<Value, AppError> {
        let since: u64 = match Coerce::strip(since) {
            "" => 0,
            said => said.parse().map_err(|_| AppError::new(format!("since is a count of lines: {said}")))?,
        };
        Ok(self.scout(host_id)?.read(&format!("/api/engines/install-status?since={since}"), Self::FOLLOW))
    }

    /// What every machine with a scout has installed, in the board's order: `installed` is its scout's word, `null` when it says none —
    /// not known, which is not "nothing installed" — and `job` the install it runs or ran last. What its scout can do for an engine is said
    /// beside (#224): `cells`, whether its kind runs assemblies (a scout of a Mac reports alone); `installs`, whether it installs an engine
    /// (`SCOUT` or newer, on a kind that runs assemblies); `looks`, whether it looks at a repository (`EngineLooks::SCOUT` or newer);
    /// `copies`, whether its scout makes a copy's snapshot and wheels (#225, `ScoutMade::SCOUT` or newer, on a kind that runs assemblies).
    /// `needs` says those versions, so that the page says why a machine cannot do one without a copy of them of its own. `uses` says, of
    /// each engine the machine's list names or a version is chosen for (#306), what its assemblies start on there (`EngineUse::json`).
    /// `installers` says who installed each version through the controller (#390, `EngineInstallers`): `engine@version` → the author.
    pub fn installed(&self) -> Result<Value, AppError> {
        let hosts = FleetReads::of(self.app).hosts();
        let uses: Vec<(Value, Value, Value)> = self.app.admin.read(|doc| {
            let pins = EnginePins::of(doc, &self.app.runners)?;
            hosts
                .iter()
                .map(|host| {
                    let id = Coerce::text(host.get("id"));
                    let installers = EngineInstallers::of_host(doc, &id)?;
                    Ok((EngineChoices::uses(doc, &pins, &id, host)?, EngineTrials::of_host(doc, &id)?, installers))
                })
                .collect::<Result<_, AppError>>()
        })?;
        let machines: Vec<Value> = hosts
            .iter()
            .zip(uses)
            .map(|(host, (uses, trials, installers))| {
                let id = Coerce::text(host.get("id"));
                let version = Coerce::text(host.get("scoutVersion"));
                let platform = ScoutPlatform::read(&Coerce::text(host.get("scoutPlatform"))).unwrap_or(ScoutPlatform::UNSAID);
                json!({
                    "hostId": id,
                    "name": EngineChoices::machine(host, &id),
                    "online": host.get("state").and_then(Value::as_str) == Some("online"),
                    "scoutVersion": version,
                    "platform": platform.word(),
                    "cells": platform.runs_cells(),
                    "installs": platform.runs_cells() && Self::at_least(&version, Self::SCOUT),
                    "looks": Self::at_least(&version, EngineLooks::SCOUT),
                    "copies": platform.runs_cells() && Self::at_least(&version, ScoutMade::SCOUT),
                    "tries": platform.runs_cells() && Self::at_least(&version, EngineTrialRuns::SCOUT),
                    "installed": host.get("installedEngines").cloned().unwrap_or(Value::Null),
                    "job": host.get("engineInstall").cloned().unwrap_or(Value::Null),
                    "trial": host.get("engineTrial").cloned().unwrap_or(Value::Null),
                    "trials": trials,
                    "uses": uses,
                    "installers": installers,
                })
            })
            .collect();
        let needs = json!({
            "installs": Self::word(Self::SCOUT), "looks": Self::word(EngineLooks::SCOUT), "copies": Self::word(ScoutMade::SCOUT),
            "trials": Self::word(EngineTrialRuns::SCOUT),
        });
        Ok(json!({"ok": true, "machines": machines, "needs": needs}))
    }
}

#[cfg(test)]
mod tests;
