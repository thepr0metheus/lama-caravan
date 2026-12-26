//! Agent routes for engine IDs and custom launch adapters (`/api/agent/engine-ids*`, issue #719).
//!
//! Uses `engine_ids.write` for `put`, `adapter/save`, and `adapter/revert`, and `engine_ids.review` for `adapter/review`
//! (with a strict ban against an agent reviewing its own revision). A line may hold a key: an agent without `engine_ids.write` reads it with its keys
//! hidden, and one without the right to change an alias the commands offered for it. So may an adapter's text, in no place that could be told (#772).

use super::agent_access::AgentAccessRoutes;
use super::agent_params::AgentParamRoutes;
use super::engine_ids::EngineIdRoutes;
use super::weight_endings::WeightEndingRoutes;
use crate::app::App;
use crate::domain::author::Author;
use crate::domain::engine_ids::{AdapterFile, EngineIds, MachinesSeenAt};
use crate::fleet::adapter_assets::AdapterAssets;
use crate::store::agent_access::AgentCall;
use crate::web::{Exchange, Routes};
use rules::{AppError, Coerce};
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
        AgentParamRoutes::reading(app, h, |doc, call| {
            Ok(EngineIds::read_by(call, doc, EngineIds::list_seen(doc, &app.runners, at)?))
        })
    }

    /// The rights that open an adapter's text: who writes one, and who reads it to say it may run.
    const OPENS: [&'static str; 2] = ["engine_ids.write", "engine_ids.review"];

    fn adapter_file(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let opened = AgentParamRoutes::held(app, h, |_, call| {
            let opened = Self::OPENS.iter().any(|action| call.holds_any(action));
            (opened || call.holds_any("catalog.read")).then_some(opened).ok_or_else(AgentCall::denied)
        })?;
        let Some(opened) = opened else {
            return Ok(());
        };
        let answer = EngineIdRoutes::file_answer(app, h)?;
        h.ok(&if opened { answer } else { Self::closed(&answer) });
        Ok(())
    }

    /// A file told by its name, its language and its size, with the rights that open its text. A text is a program, and a program writes a key down in more
    /// ways than anybody could list: with a part of it hidden it would only look safe (#772).
    fn closed(answer: &Value) -> Value {
        let mut told = Coerce::fields(answer);
        told.retain(|field, _| ["ok", "number", "rev", "name", "size"].contains(&field.as_str()));
        told.insert("language".to_string(), json!(AdapterFile::language(&Coerce::text(answer.get("name")))));
        told.insert("opensBy".to_string(), json!(Self::OPENS));
        Value::Object(told)
    }

    fn put(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        AgentParamRoutes::saving(app, h, |doc, call| {
            call.perform("engine_ids.write", json!({}), |call| {
                call.require("engine_ids.write", &json!({}))?;
                let answer = EngineIds::put_as_agent(doc, &app.runners, &body)?;
                WeightEndingRoutes::look_again(app);
                Ok(EngineIds::read_by(call, doc, answer))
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
