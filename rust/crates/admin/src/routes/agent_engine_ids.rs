//! Agent routes for engine IDs and custom launch adapters (`/api/agent/engine-ids*`, issue #719).
//!
//! Uses `engine_ids.write` for `put`, `adapter/save`, and `adapter/revert`, and `engine_ids.review` for `adapter/review`
//! (with a strict ban against an agent reviewing its own revision).

use super::agent_access::AgentAccessRoutes;
use super::agent_params::AgentParamRoutes;
use super::engine_ids::EngineIdRoutes;
use super::weight_endings::WeightEndingRoutes;
use crate::app::App;
use crate::domain::author::Author;
use crate::domain::engine_ids::{EngineIds, MachinesSeenAt};
use crate::fleet::adapter_assets::AdapterAssets;
use crate::store::agent_access::AgentCall;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// Scoped agent routes for engine IDs and adapters.
pub struct AgentEngineIdRoutes;

impl AgentEngineIdRoutes {
    /// Routes authenticated only by an agent token.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/agent/engine-ids", Self::list), ("/api/agent/engine-ids/adapter/file", Self::adapter_file)],
        post: &[
            ("/api/agent/engine-ids/put", Self::put),
            ("/api/agent/engine-ids/adapter/save", Self::adapter_save),
            ("/api/agent/engine-ids/adapter/review", Self::adapter_review),
            ("/api/agent/engine-ids/adapter/revert", Self::adapter_revert),
        ],
        delete: &[],
    };

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let at = MachinesSeenAt::new(app.now_whole(), app.paths.host_report_ttl);
        AgentParamRoutes::reading(app, h, |doc, _| EngineIds::list_seen(doc, &app.runners, at))
    }

    fn adapter_file(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let allowed = AgentParamRoutes::held(app, h, |_, call| {
            let ok = call.holds_any("engine_ids.write") || call.holds_any("engine_ids.review") || call.holds_any("catalog.read");
            ok.then_some(()).ok_or_else(AgentCall::denied)
        })?;
        if allowed.is_some() {
            h.ok(&EngineIdRoutes::file_answer(app, h)?);
        }
        Ok(())
    }

    fn put(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        AgentParamRoutes::saving(app, h, |doc, call| {
            call.perform("engine_ids.write", json!({}), |call| {
                call.require("engine_ids.write", &json!({}))?;
                let answer = EngineIds::put_as_agent(doc, &app.runners, &body)?;
                WeightEndingRoutes::look_again(app);
                Ok(answer)
            })
        })
    }

    fn adapter_save(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let at = app.now_whole();
        let who = AgentAccessRoutes::identity(h)?;
        let (id, name) = (who.id.clone(), who.name.clone());
        let store = AdapterAssets::of(app).store();
        AgentParamRoutes::saving(app, h, |doc, call| {
            call.perform("engine_ids.write", json!({}), |call| {
                call.require("engine_ids.write", &json!({}))?;
                EngineIds::adapter_save(doc, &app.runners, &store, &body, &Author::Agent { id: &id, name: &name }, at)
            })
        })
    }

    fn adapter_review(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let at = app.now_whole();
        let who = AgentAccessRoutes::identity(h)?;
        let (id, name) = (who.id.clone(), who.name.clone());
        AgentParamRoutes::saving(app, h, |doc, call| {
            call.perform("engine_ids.review", json!({}), |call| {
                call.require("engine_ids.review", &json!({}))?;
                EngineIds::adapter_review(doc, &app.runners, &body, &Author::Agent { id: &id, name: &name }, at)
            })
        })
    }

    fn adapter_revert(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        AgentParamRoutes::saving(app, h, |doc, call| {
            call.perform("engine_ids.write", json!({}), |call| {
                call.require("engine_ids.write", &json!({}))?;
                EngineIds::adapter_revert(doc, &app.runners, &body)
            })
        })
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
