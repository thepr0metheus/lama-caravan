//! The engine IDs a model is marked for (`/api/model-fits`, issue #720): any signed-in account reads, an administrator sets and takes a
//! mark off (`RouteAccess` holds the write back from a viewer), and an agent reads and writes the same marks under its own two routes.
//! Both ways answer the same body, so neither the page nor the tool has two readings of one mark.

use super::agent_access::AgentAccessRoutes;
use super::agent_params::AgentParamRoutes;
use crate::app::App;
use crate::domain::author::Author;
use crate::models::fits::ModelFits;
use crate::store::agent_access::AgentCall;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// The routes of the models' marks.
pub struct ModelFitRoutes;

impl ModelFitRoutes {
    /// The agent's grant to set and take off a mark. One set of marks for the whole caravan, so the grant names no resource.
    const WRITE: &'static str = "model_fits.write";
    /// The grants an agent reads the marks with: any of them is a right to know which engine IDs a model was seen or said to run on.
    const READ: [&'static str; 4] = ["catalog.read", Self::WRITE, "engine_ids.write", "drafts.prepare"];

    /// Route table.
    pub const ROUTES: Routes =
        Routes { get: &[("/api/model-fits", Self::list)], post: &[("/api/model-fits", Self::set)], delete: &[] };

    /// The agent's routes: the same marks, the same answers, reached by an agent token under its own grants.
    pub const AGENT_ROUTES: Routes = Routes {
        get: &[("/api/agent/model-fits", Self::agent_list)],
        post: &[("/api/agent/model-fits", Self::agent_set)],
        delete: &[],
    };

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&app.admin.read(|doc| ModelFits::answer(doc, &app.runners))?);
        Ok(())
    }

    fn set(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let at = app.now_whole();
        let session =
            app.session_of(h)?.ok_or_else(|| AppError::with_status("no session after the guard let the write through", 500))?;
        let user = session.user.as_str();
        let answer = app.admin.saving(|doc| ModelFits::said(doc, &app.runners, &body, &Author::Operator(user), at))?;
        h.ok(&answer);
        Ok(())
    }

    fn agent_list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        AgentParamRoutes::reading(app, h, |doc, call| {
            Self::READ.into_iter().any(|action| call.holds_any(action)).then_some(()).ok_or_else(AgentCall::denied)?;
            ModelFits::answer(doc, &app.runners)
        })
    }

    fn agent_set(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let at = app.now_whole();
        let who = AgentAccessRoutes::identity(h)?;
        let (id, name) = (who.id.clone(), who.name.clone());
        AgentParamRoutes::saving(app, h, |doc, call| {
            // `perform` journals the outcome and does not read the grants: `require` is the check, and it stands inside `perform` so that
            // a refusal is journaled too, as every other write of the caravan's is.
            call.perform(Self::WRITE, json!({}), |call| {
                call.require(Self::WRITE, &json!({}))?;
                ModelFits::said(doc, &app.runners, &body, &Author::Agent { id: &id, name: &name }, at)
            })
        })
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
