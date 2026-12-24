//! Whether a version of an engine is needed (#760): the one rule its removal asks, from the strip over the engine IDs of /engines and from the row of
//! one alike. A build needs the version its next start takes — a stopped build too, and one of another machine, where cells move to —, the version its
//! process began on, and one whose folder its start names by its path (`FolderNames`). The machine's scout refuses less: only the folder a running
//! process names.

use super::BuildOn;
use super::named::FolderNames;
use crate::app::App;
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::RunnerRegistry;
use crate::fleet::cell_ops::CellAutostart;
use crate::fleet::reports::FleetReads;
use crate::fleet::scout::ScoutCall;
use crate::paths::HostIds;
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, Coerce};
use serde_json::Value;

/// Who needs a version, each as a refusal names it.
#[derive(Debug, Default)]
pub(crate) struct VersionNeed {
    /// The builds whose next start takes it.
    held: Vec<String>,
    /// The builds of another version whose process began on it and goes on.
    runs: Vec<String>,
    /// The builds of other versions that name its folder themselves.
    named: Vec<String>,
    /// The engine IDs of other versions that name its folder, each with the builds on it that start so.
    ids: Vec<String>,
}

impl VersionNeed {
    /// Who needs `version` of `engine` by `doc`.
    pub(crate) fn of(app: &App, doc: &Document, engine: &str, version: &str) -> Result<Self, AppError> {
        let mut need = Self::default();
        let builds = BuildOn::all(doc, &app.runners)?;
        for build in &builds {
            if build.stands_on(engine, version) {
                need.held.push(build.said());
            } else if build.up && build.began_on(engine, version) {
                need.runs.push(build.said());
            }
        }
        let (rows, pins) = (EngineIds::rows(doc, &app.runners)?, EnginePins::of(doc, &app.runners)?);
        for namer in FolderNames::of(app, doc, &builds, &rows).of_version(&pins, engine, version) {
            let builds: Vec<String> = namer.builds.iter().map(|build| build.said()).collect();
            match namer.row {
                None => need.named = builds,
                Some(row) if builds.is_empty() => need.ids.push(row.number.clone()),
                Some(row) => need.ids.push(format!("{}: {}", row.number, builds.join(", "))),
            }
        }
        Ok(need)
    }

    /// Lets `version` of `engine` go from machine `host`, or refuses while somebody needs it: by what the machine says now, not by its last report.
    /// A machine keeps the whole start of a build for its boot and takes it when the controller does not answer then: each such start of the engine is
    /// made anew from what its build is now. The machine says the engine of the start it keeps and not the folder, so any of them may name this one; one of
    /// another engine is made anew where its settings name the folder. One that was not renewed keeps the version.
    pub(crate) fn let_go(app: &App, host: &str, engine: &str, version: &str) -> Result<(), AppError> {
        let need = || app.admin.read(|doc| Self::of(app, doc, engine, version));
        need()?.held_by_none(engine, version)?;
        // What runs there is not known while the machine does not say it.
        let said = FleetReads::of(app).said(host).map_err(|why| ScoutCall::silent(app, host, &why))?;
        need()?.none_needs(engine, version)?;
        for (cell, build) in app.admin.read(|doc| Self::kept_starts(app, doc, &said, host, engine, version)) {
            let renewed = CellAutostart::of(app).set(&cell, true);
            if renewed.get("ok").and_then(Value::as_bool) != Some(true) {
                let why = Coerce::text(renewed.get("error"));
                let words = format!(
                    "{engine} {version} stays: the start of {build} its machine keeps for its boot was not renewed: {why}"
                );
                let said = [("engine", engine), ("version", version), ("builds", &build), ("why", &why)];
                return Err(AppError::with_status(words, 409).said("engineVersionBoots", said));
            }
        }
        Ok(())
    }

    /// The builds of machine `host` whose start it keeps for its boot and may name the folder of `version` of `engine`, by what it `said`: the cell and what
    /// a refusal calls it. A start kept of a build that is on another machine now, or on none, brings nothing up: the controller refuses it.
    fn kept_starts(app: &App, doc: &Document, said: &Value, host: &str, engine: &str, version: &str) -> Vec<(String, String)> {
        let here = |slot: &Value| HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == HostIds::canonical(host);
        let on_engine = |request: &Value| {
            // absent-ok: a request that says no settings runs the engine that a build without them runs.
            let config = request.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
            RunnerRegistry::runner_id(&config) == engine
        };
        let kept = said.get("autostartRequests").and_then(Value::as_object).into_iter().flatten();
        kept.filter(|(_, request)| on_engine(request) || FolderNames::by_start(app, doc, request, engine, version))
            .filter_map(|(cell, _)| {
                let slot = Topology::slots_in(doc)?.get(cell).filter(|slot| here(slot))?;
                Some((cell.clone(), BuildOn::said_of(cell, slot)))
            })
            .collect()
    }

    /// Refuses while somebody needs it.
    pub(super) fn none_needs(&self, engine: &str, version: &str) -> Result<(), AppError> {
        self.held_by_none(engine, version)?;
        Self::none("engineVersionRuns", &self.runs, "still run from it: restart or stop them first", engine, version)?;
        Self::none("engineVersionNamed", &self.named, "name its folder: take the path out of them first", engine, version)?;
        let words = "name its folder in their start line or commands: take the path out of there first";
        Self::none("engineVersionNamedById", &self.ids, words, engine, version)
    }

    /// Refuses while a build's next start takes it.
    pub(super) fn held_by_none(&self, engine: &str, version: &str) -> Result<(), AppError> {
        Self::none("engineVersionHeld", &self.held, "stand on it: put them on another engine ID first", engine, version)
    }

    /// The refusal that names `builds` — or engine IDs with theirs —, where there are any.
    fn none(key: &'static str, builds: &[String], words: &str, engine: &str, version: &str) -> Result<(), AppError> {
        if builds.is_empty() {
            return Ok(());
        }
        let (names, count) = (builds.join(", "), builds.len().to_string());
        let said = [("engine", engine), ("version", version), ("builds", &names), ("count", &count)];
        Err(AppError::with_status(format!("{engine} {version} stays: {names} {words}"), 409).said(key, said))
    }
}
