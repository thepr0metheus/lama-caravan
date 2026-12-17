//! How an engine stands on a machine (#296, #390): the package the caravan holds and its trust, the version's install there and who
//! installed it, its trial, the bindings /params holds for the engine — who bound each and those that need a check marked —, and what the
//! caravan lacks to start the engine and to bind its parameters, each named (`gaps`). One answer for an agent and for an operator: the
//! agent's route reads it under its grants, the operator's session reads it whole. What a machine did not say is said as not known, never
//! as fine.

use super::engine_catalog::EngineCatalog;
use super::engine_choices::EngineUse;
use super::engine_ids::EngineIds;
use super::engine_installers::EngineInstallers;
use super::engine_trials::EngineTrials;
use super::engine_trust::{AskedPackage, EngineTrust, TrustAsk};
use super::installed_engines::InstalledEngines;
use super::param_agent::ParamAgent;
use super::runner::RunnerRegistry;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// One engine on one machine, as the document holds them.
pub struct EngineStanding<'a> {
    doc: &'a Document,
    registry: &'a RunnerRegistry,
    package: &'a AskedPackage,
    host: &'a str,
    record: &'a Value,
}

impl EngineStanding<'_> {
    /// How engine `engine` stands on the machine `host`: one answer for an agent's `engine_status` (#296) and an operator's
    /// `GET /api/engines/status` (#390). `readable` says of an alias's group whether its bindings are shown; the others are counted in
    /// `bindingsOutsideGrants`. Refused: an engine the caravan holds no package of (404), one whose package says no source or no longer
    /// reads (409), a machine that never reported (404).
    pub fn read(
        doc: &Document,
        registry: &RunnerRegistry,
        (host, engine): (&str, &str),
        (now, ttl): (i64, i64),
        readable: impl Fn(&str) -> bool,
    ) -> Result<Value, AppError> {
        let package = AskedPackage::of(doc, registry, &TrustAsk::Engine(engine.to_string()))?;
        let record = doc.get("topology").and_then(|topology| topology.get("hosts")).and_then(|hosts| hosts.get(host));
        let record = record.ok_or_else(|| AppError::with_status(format!("no scout has reported for host {host}"), 404))?;
        let there = EngineStanding { doc, registry, package: &package, host, record };
        let (bindings, outside) = ParamAgent::of(doc, registry, now, ttl)?.bindings_of(&package.engine, host, readable)?;
        let (install, trial) = (there.install()?, there.trial()?);
        let chosen = EngineIds::host_exact_version(doc, registry, host, Some(record), &package.engine)?;
        let pin = package.version();
        let used = EngineUse::of(record.get("installedEngines"), &package.engine, Some(&pin), chosen.as_deref()).json();
        let gaps = there.gaps(&install, &trial, bindings.is_empty() && outside == 0);
        Ok(json!({
            "ok": true, "hostId": host, "engine": package.engine,
            "package": {"from": package.from.word(), "version": pin, "license": package.facts.license, "packageSha256": package.sha256(),
                "link": package.link_json()},
            "trust": EngineTrust::standing(doc, &package)?.json(),
            "install": install, "trial": trial, "use": used, "bindings": bindings, "bindingsOutsideGrants": outside, "gaps": gaps,
        }))
    }

    fn tag(&self) -> String {
        format!("{}@{}", self.package.engine, self.package.version())
    }

    /// The version the package pins, as the machine's list says it: `installed`, `installing`, `failed`, `interrupted`, `unreadable`;
    /// `absent` where the list names it not; `unknown` where the scout says nothing of its installs (older than 2.56.0). Beside it, the
    /// install job of that version, the versions held whole, and who installed it through the controller (`EngineInstallers`, #390).
    fn install(&self) -> Result<Value, AppError> {
        let (engine, version) = (&self.package.engine, self.package.version());
        let listed = self.record.get("installedEngines").and_then(Value::as_array);
        let row = listed.into_iter().flatten().find(|row| row["engine"] == *engine && row["version"] == version);
        let state = match (listed, row) {
            (None, _) => "unknown",
            (Some(_), None) => "absent",
            (Some(_), Some(row)) => row["state"].as_str().unwrap_or("unreadable"), // absent-ok: a kept row says its state
        };
        let job =
            self.record.get("engineInstall").filter(|job| job.get("tag").and_then(Value::as_str) == Some(self.tag().as_str()));
        let whole = InstalledEngines::whole(self.record.get("installedEngines"), engine);
        let by = EngineInstallers::of(self.doc, self.host, &self.tag())?;
        Ok(
            json!({"state": state, "version": version, "path": row.map(|row| row["path"].clone()), "error": row.map(|row| row["error"].clone()),
            "finishedAt": row.map(|row| row["finishedAt"].clone()), "job": job, "versionsWhole": whole, "installedBy": by}),
        )
    }

    /// The version's trial there: `running` while the machine says so, else the verdict kept (`passed`, `failed`, `refused`), `unreadable`
    /// for a record that does not read, `none` where it was never tried there.
    fn trial(&self) -> Result<Value, AppError> {
        let (engine, version) = (&self.package.engine, self.package.version());
        let running = self.record.get("engineTrial").filter(|trial| {
            Coerce::truthy(trial.get("running")) && trial.get("tag").and_then(Value::as_str) == Some(self.tag().as_str())
        });
        if let Some(job) = running {
            return Ok(json!({"state": "running", "job": job, "record": null}));
        }
        let record = EngineTrials::of(self.doc, self.host, engine, &version)?;
        let state = match &record {
            None => "none".to_string(),
            Some(record) if record.get("unreadable").is_some() => "unreadable".to_string(),
            Some(record) => Coerce::text(record.get("verdict").and_then(|verdict| verdict.get("state"))),
        };
        Ok(json!({"state": state, "job": null, "record": record}))
    }

    /// What the caravan lacks to start the engine and to bind its parameters there, `{at, says}` each, by what the package, the program
    /// and the machine say now.
    fn gaps(&self, install: &Value, trial: &Value, unbound: bool) -> Vec<Value> {
        let (engine, facts) = (&self.package.engine, &self.package.facts);
        let gap = |at: &str, says: String| json!({"at": at, "says": says});
        let mut gaps = Vec::new();
        if install["state"] != "installed" {
            let state = Coerce::text(install.get("state"));
            gaps.push(gap("install", format!("{engine} {} is not installed whole here: {state}", self.package.version())));
        }
        if !self.registry.knows(engine) {
            gaps.push(gap("start", format!("nothing starts {engine}: its package says no start line (`[start]`) and its cells are not llama.cpp's (`cell.llama_config = true`)")));
        }
        if let Some(unsaid) = facts.jobs_unsaid() {
            gaps.push(gap("engine.jobs", unsaid.to_string()));
        }
        if unbound && self.registry.knows(engine) && self.registry.get(engine).starts_from_commands() {
            gaps.push(gap("meanings", "no common alias command for this engine on /params".to_string()));
        }
        if !EngineCatalog::raw_args(self.registry, engine) {
            gaps.push(gap(
                "arguments",
                format!("the start of {engine} takes no operator arguments: a binding of a flag stays reference only"),
            ));
        }
        let help = self.record.get("buildFlags").and_then(|flags| flags.get(engine.as_str()));
        if help.and_then(|help| help.get("state")).and_then(Value::as_str) != Some("read") {
            let said = help.map_or_else(|| "it says no help of this engine".to_string(), |help| Coerce::text(help.get("error")));
            gaps.push(gap(
                "help",
                format!("the machine's scout has read no help of {engine} ({said}): a binding of a flag stays unverified (#380)"),
            ));
        }
        match trial["state"].as_str() {
            Some("none") => gaps.push(gap("trial", "the version was never tried on this machine (#223)".to_string())),
            Some(state @ ("failed" | "refused")) => {
                let why = Coerce::text(trial.pointer("/record/verdict/why"));
                gaps.push(gap("trial", format!("its trial {state}: {why}")));
            }
            Some("unreadable") => gaps.push(gap("trial", "the kept trial does not read".to_string())),
            _ => {}
        }
        gaps
    }
}
