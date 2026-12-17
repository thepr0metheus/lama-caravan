//! The token-only parameter API takes the same dictionary and validation as the operator's endpoints.

use super::agent_access::AgentAccessRoutes;
use crate::app::App;
use crate::domain::aliases::{AliasIdMint, Aliases, agent::AgentAliases};
use crate::domain::engine_ids::EngineIds;
use crate::domain::launch_sets::ScopedSet;
use crate::store::{agent_access::AgentCall, base::Document};
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// Scoped discovery, rehearsal and writes for agent accounts.
pub struct AgentParamRoutes;

impl AgentParamRoutes {
    /// Routes authenticated only by an agent token.
    pub const ROUTES: Routes = Routes {
        get: &[
            ("/api/agent/aliases/find", Self::find),
            ("/api/agent/engine-ids", Self::engine_ids),
            ("/api/agent/launch-sets/schema", Self::schema),
        ],
        post: &[
            ("/api/agent/aliases/preview", Self::preview),
            ("/api/agent/aliases/save", Self::save),
            ("/api/agent/aliases/role/preview", Self::role_preview),
            ("/api/agent/aliases/role", Self::role_save),
            ("/api/agent/launch-sets/preview", Self::set_preview),
            ("/api/agent/launch-sets/save", Self::set_save),
        ],
        delete: &[],
    };

    /// A look under the agent's current grants: `None` once the refusal is answered — a credential no longer current (401) or a target
    /// outside the grants (403, `insufficient_scope`) —, else what the look found. Every reading route of an agent answers its refusals so.
    pub(super) fn held<T>(
        app: &App,
        h: &mut Exchange<'_>,
        read: impl FnOnce(&Document, &AgentCall<'_>) -> Result<T, AppError>,
    ) -> Result<Option<T>, AppError> {
        let agent = AgentAccessRoutes::identity(h)?;
        let answer = app.admin.read(|doc| app.agent_access.with_current(agent, app.now_whole(), |call| read(doc, call)));
        match answer {
            Ok(Some(found)) => return Ok(Some(found)),
            Ok(None) => h.agent_unauthenticated(),
            Err(error) if error.status == 403 => {
                h.send_json(&json!({"error": error.message, "code": "insufficient_scope"}), 403);
            }
            Err(error) => return Err(error),
        }
        Ok(None)
    }

    pub(super) fn reading(
        app: &App,
        h: &mut Exchange<'_>,
        read: impl FnOnce(&Document, &AgentCall<'_>) -> Result<Value, AppError>,
    ) -> Result<(), AppError> {
        if let Some(answer) = Self::held(app, h, read)? {
            h.ok(&answer);
        }
        Ok(())
    }

    /// A write under the agent's current grants, held until it is done: the operation answers its own status and is journalled.
    pub(super) fn saving(
        app: &App,
        h: &mut Exchange<'_>,
        write: impl FnOnce(&mut Document, &mut AgentCall<'_>) -> Result<(u16, Value), AppError>,
    ) -> Result<(), AppError> {
        let agent = AgentAccessRoutes::identity(h)?;
        // Resolve the target after obtaining the dictionary lock and hold the live grants until the write finishes.
        let answer = app.admin.saving(|doc| app.agent_access.with_current(agent, app.now_whole(), |call| write(doc, call)))?;
        if let Some((status, answer)) = answer {
            h.send_json(&answer, status);
        } else {
            h.agent_unauthenticated();
        }
        Ok(())
    }

    fn find(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let group = h.parsed.param("group");
        let query = h.parsed.param_or("q", "");
        let role = h.parsed.param("role");
        Self::reading(app, h, |doc, call| {
            AgentAliases::new(&app.runners, call).find(doc, &query, group.as_deref(), role.as_deref())
        })
    }

    fn engine_ids(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        Self::reading(app, h, |doc, _| EngineIds::list(doc, &app.runners))
    }

    fn preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Self::reading(app, h, |doc, call| {
            // Preview reserves no permanent IDs. Report only validation and examples.
            let (_, mut answer) = AgentAliases::new(&app.runners, call).stage(doc, &AliasIdMint::sequential(), &body)?;
            if let Some(results) = answer.get_mut("results").and_then(Value::as_array_mut) {
                results.iter_mut().for_each(Self::preview_fields);
            } else {
                Self::preview_fields(&mut answer);
            }
            Ok(answer)
        })
    }

    fn preview_fields(answer: &mut Value) {
        if let Some(fields) = answer.as_object_mut() {
            fields.shift_remove("alias");
            fields.shift_remove("id");
        }
    }

    fn save(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Self::saving(app, h, |doc, call| {
            call.perform("aliases.write", json!({}), |call| {
                let (next, answer) = AgentAliases::new(&app.runners, call).stage(doc, &app.alias_ids, &body)?;
                *doc = next;
                Ok(answer)
            })
        })
    }

    fn role_preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Self::reading(app, h, |doc, call| {
            AgentAliases::new(&app.runners, call).authorize_role(doc, &body)?;
            Aliases::role_preview(doc, &app.runners, &body)
        })
    }

    fn role_save(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Self::saving(app, h, |doc, call| {
            call.perform("aliases.write", json!({}), |call| {
                AgentAliases::new(&app.runners, call).authorize_role(doc, &body)?;
                Aliases::transfer_role(doc, &app.runners, &body)
            })
        })
    }

    fn schema(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let engine = h.parsed.param("engine").ok_or_else(|| AppError::new("engine is required"))?;
        Self::reading(app, h, |doc, call| ScopedSet::schema(doc, &app.runners, call, &engine))
    }

    fn set_preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let draft = ScopedSet::read(&body)?;
        Self::reading(app, h, |doc, call| draft.preview(doc, &app.runners, call))
    }

    fn set_save(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let draft = ScopedSet::read(&body)?;
        Self::saving(app, h, |doc, call| {
            call.perform("sets.write", draft.target(), |call| draft.save(doc, &app.runners, call, &app.stamp()))
        })
    }
}
