//! How an engine stands on a machine for the agent that installs it (#296): the operator's answer (`EngineStanding`, #390), read under the
//! account's grants — the grant `engines.install` on the machine and the engine, and the bindings of the groups it holds `params.read` for.
//! The last report can also settle an install request without a call to the scout.

use super::{AgentEngines, EngineRefusal, Said};
use crate::domain::engine_standing::EngineStanding;
use crate::domain::engine_trust::AskedPackage;
use crate::domain::installed_engines::InstalledEngines;
use crate::store::agent_access::AgentIdentity;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

impl AgentEngines<'_> {
    /// `hostId`, `engine`: how the engine the caravan holds a package of stands on the machine, under the grant `engines.install` there.
    /// The bindings of groups the account may not read (`params.read`) are counted, not shown.
    pub fn status(&self, agent: &AgentIdentity, host: &str, engine: &str) -> Result<Option<Said>, AppError> {
        let target = json!({"hostId": host, "engineId": engine});
        let figures = (self.app.now_whole(), self.app.paths.host_report_ttl);
        self.app.admin.read(|doc| {
            self.app.agent_access.with_current(agent, figures.0, |call| {
                if !call.allows(Self::ACTION, &target).unwrap_or(false) {
                    return Ok(EngineRefusal::denied(Some(host), Some(engine)).said());
                }
                let readable = |group: &str| call.allows("params.read", &json!({"groupId": group})).unwrap_or(false);
                Ok(EngineStanding::read(doc, &self.app.runners, (host, engine), figures, readable)
                    .map_or_else(|error| EngineRefusal::of(&error).said(), |standing| (200, standing)))
            })
        })
    }

    /// The machine's own word on the version, when it settles the request: no such machine (404); the version held whole there already
    /// (`installed`) or installing now (`installing`, its job) — answered as it stands, and nothing goes to its scout. None: install it.
    pub(super) fn standing_there(doc: &Document, host: &str, package: &AskedPackage) -> Option<Said> {
        let record = doc.get("topology").and_then(|topology| topology.get("hosts")).and_then(|hosts| hosts.get(host));
        let Some(record) = record else {
            return Some(EngineRefusal::new(404, "not_found", format!("no scout has reported for host {host}")).said());
        };
        let version = package.version();
        let engine = &package.engine;
        let mut answer = json!({"ok": true, "hostId": host, "engine": engine, "version": version});
        if let Some(path) = InstalledEngines::folder(record.get("installedEngines"), engine, &version) {
            let message = format!(
                "The scout reported {engine} {version} already installed on {host}. This request sent nothing to the scout. \
                 Call engine_status with the same hostId and engine for the trial, bindings, and gaps."
            );
            Coerce::put(&mut answer, "status", json!("installed"));
            Coerce::put(&mut answer, "path", json!(path));
            Coerce::put(&mut answer, "message", json!(message));
            return Some((200, answer));
        }
        let job = record.get("engineInstall").filter(|job| {
            Coerce::truthy(job.get("running"))
                && job.get("tag").and_then(Value::as_str) == Some(format!("{engine}@{version}").as_str())
        })?;
        Coerce::put(&mut answer, "status", json!("installing"));
        Coerce::put(&mut answer, "job", job.clone());
        Some((200, answer))
    }
}
