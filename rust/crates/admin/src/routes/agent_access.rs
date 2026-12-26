//! The administrator's agent accounts and the agent's own identity.

use super::agent_tools::AgentTools;
use crate::app::App;
use crate::domain::agent_assembly::{FleetView, KeptAssembly};
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::param_groups::ParamGroups;
use crate::fleet::reports::FleetReads;
use crate::models::stores::StoreRegistry;
use crate::store::agent_access::{AgentIdentity, AgentRequest, AuditQuery};
use crate::store::topology::Topology;
use crate::web::{Exchange, Routes};
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::sync::Arc;

/// Agent access and account administration.
pub struct AgentAccessRoutes;

impl AgentAccessRoutes {
    /// The exact paths covered by the agent access contract.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/agent/me", Self::me), ("/api/auth/agents", Self::accounts), ("/api/auth/agent-audit", Self::audit)],
        post: &[("/api/auth/agents", Self::change), ("/api/agent/access-check", Self::check)],
        delete: &[],
    };

    pub(super) fn identity<'request>(h: &'request Exchange<'_>) -> Result<&'request AgentIdentity, AppError> {
        h.agent.as_ref().ok_or_else(|| AppError::with_status("agent identity missing after authorization", 500))
    }

    /// The account, its grants and its tools: every tool the API document names (`AgentTools`), and whether its grants hold one of the
    /// actions the tool needs now. An adapter lists the granted ones; the controller still checks each call's target.
    fn me(_app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let identity = Self::identity(h)?;
        let tools = AgentTools::listed(&identity.grants)?;
        let operations: Vec<Value> = tools.iter().filter_map(|tool| tool.get("name").cloned()).collect();
        h.ok(&json!({"ok": true, "id": identity.id, "name": identity.name, "grants": identity.grants,
            "operations": operations, "tools": tools}));
        Ok(())
    }

    fn check(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let request = AgentRequest::read(&body)?;
        let answer = app.agent_access.check(Self::identity(h)?, &request, app.now_whole())?;
        if let Some(answer) = answer {
            h.send_json(&answer, if answer.get("allowed").and_then(Value::as_bool) == Some(true) { 200 } else { 403 });
        } else {
            h.agent_unauthenticated();
        }
        Ok(())
    }

    fn accounts(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&json!({"ok": true, "accounts": app.agent_access.accounts(app.now_whole())?,
            "actions": AgentRequest::choices(), "resources": Self::resources(app)}));
        Ok(())
    }

    fn resources(app: &App) -> Value {
        let machines = FleetReads::of(app).hosts();
        let hosts = machines
            .iter()
            .filter_map(|host| {
                let id = host.get("id")?.as_str()?;
                let gpus: Vec<Value> = host
                    .get("gpus")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|gpu| {
                        let uuid = gpu["uuid"].as_str().filter(|uuid| !uuid.is_empty())?;
                        Some(json!({"id": uuid, "name": gpu["name"]}))
                    })
                    .collect();
                Some(json!({"id": id, "name": host.get("name"), "gpus": gpus}))
            })
            .collect::<Vec<_>>();
        let (engines, groups) = app.admin.read(|doc| {
            let engines = EngineCatalog::rows(doc, &app.runners).ok().map(|rows| {
                rows.iter()
                    .filter(|row| row["registered"] == true || row["package"] == "link")
                    .map(|row| json!({"id": row["id"], "name": row["name"], "labelKey": row["labelKey"], "words": row["words"]}))
                    .collect::<Vec<_>>()
            });
            (engines, ParamGroups::list(doc).ok())
        });
        let stores: Vec<Value> = StoreRegistry::of(app)
            .stores()
            .into_iter()
            .map(|store| json!({"id": store.id, "name": store.name, "role": store.role}))
            .collect();
        json!({"hosts": hosts, "engines": engines, "groups": groups, "stores": stores, "assemblies": Self::assemblies(app, machines)})
    }

    /// The kept assemblies, each as a grant to start it names it: its machine, engine, model and cards, worked out as a start works them
    /// out (`KeptAssembly`), so that the page gives the right without guessing where an assembly lands. One whose cards cannot be told
    /// says its machine and its cell alone: a right to stop it takes no more. The slots are copied out first, so that no reading of a
    /// machine's cards waits under the lock of the settings.
    fn assemblies(app: &App, machines: Vec<Value>) -> Vec<Value> {
        let slots = app.admin.read(|doc| Topology::slots_in(doc).cloned()).unwrap_or_default(); // absent-ok: a document without slots keeps no assembly
        let kept = slots.iter().filter(|(_, slot)| slot.is_object());
        let cells: Vec<(String, String)> = kept.map(|(id, slot)| (id.clone(), Coerce::stripped(slot.get("hostId")))).collect();
        let view = FleetView::new(machines, Arc::default(), slots);
        let named = |(cell, host): (String, String)| match KeptAssembly::of(&view, &app.runners, &cell) {
            Ok(kept) => kept.assigned(),
            Err(_) => json!({"cellId": cell, "hostId": host}),
        };
        cells.into_iter().map(named).collect()
    }

    /// `agentId`, `operationId`, `engineId`, `hostId`: each one said narrows the journal to the events that name it (#390).
    fn audit(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let said = |key: &str| h.parsed.param(key);
        let (agent, operation, engine, host) = (said("agentId"), said("operationId"), said("engineId"), said("hostId"));
        let query = AuditQuery {
            agent: agent.as_deref(),
            operation: operation.as_deref(),
            engine: engine.as_deref(),
            host: host.as_deref(),
        };
        let events = app.agent_access.audit(&query)?;
        h.ok(&json!({"ok": true, "events": events}));
        Ok(())
    }

    fn word<'body>(body: &'body Value, key: &str) -> Result<&'body str, AppError> {
        body.get(key).and_then(Value::as_str).ok_or_else(|| AppError::new(format!("{key} is required")))
    }

    fn change(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let session = app
            .session_of(h)?
            .filter(|session| session.is_admin())
            .ok_or_else(|| AppError::with_status("administrator session required", 403))?;
        let now = app.now_whole();
        let action = Self::word(&body, "action")?;
        if action == "create" {
            let result = app.agent_access.create(&session.user, Self::word(&body, "name")?, now)?;
            h.ok(&result);
            return Ok(());
        }
        let id = Self::word(&body, "id")?;
        let revision = body.get("revision").and_then(Value::as_u64).ok_or_else(|| AppError::new("revision is required"))?;
        let result = match action {
            "issue" => {
                let expires =
                    body.get("expiresAt").and_then(Value::as_i64).ok_or_else(|| AppError::new("expiresAt is required"))?;
                app.agent_access.issue(&session.user, id, revision, expires, now)?
            }
            "revoke" => app.agent_access.revoke(&session.user, id, revision, now)?,
            "set-grants" => {
                let grants = body.get("grants").ok_or_else(|| AppError::new("grants is required"))?;
                app.agent_access.set_grants(&session.user, id, revision, grants, now)?
            }
            "delete" => app.agent_access.delete(&session.user, id, revision, now)?,
            _ => return Err(AppError::new("action must be create, issue, revoke, set-grants or delete")),
        };
        h.ok(&result);
        Ok(())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
