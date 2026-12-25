//! The weight endings the operator adds (`/api/weight-endings*`, issue #722): any signed-in account reads, an administrator writes
//! (`RouteAccess` holds the write back from a viewer), and an agent reads and writes the same list under its own two routes. Both ways
//! answer the same body, warnings of every saved word among it, so neither the page nor the tool has to guess a warning from a status.

use super::agent_access::AgentAccessRoutes;
use super::agent_params::AgentParamRoutes;
use crate::app::App;
use crate::domain::author::Author;
use crate::domain::weight_endings::WeightEndings;
use crate::models::model_list::ModelList;
use crate::models::stores::StoreRegistry;
use crate::store::agent_access::AgentCall;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// The operator's routes.
pub struct WeightEndingRoutes;

impl WeightEndingRoutes {
    /// Route table.
    pub const ROUTES: Routes =
        Routes { get: &[("/api/weight-endings", Self::list)], post: &[("/api/weight-endings/save", Self::save)], delete: &[] };

    /// The agent's routes: the same list, the same answers, reached by an agent token under its own grants.
    pub const AGENT_ROUTES: Routes = Routes {
        get: &[("/api/agent/weight-endings", Self::agent_list)],
        post: &[("/api/agent/weight-endings/save", Self::agent_save)],
        delete: &[],
    };

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&app.admin.read(|doc| WeightEndings::answer(doc, &app.runners)));
        Ok(())
    }

    fn save(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let at = app.now_whole();
        let session =
            app.session_of(h)?.ok_or_else(|| AppError::with_status("no session after the guard let the write through", 500))?;
        let user = session.user.as_str();
        let answer = app.admin.saving(|doc| {
            let answer = WeightEndings::save(doc, &app.runners, &body, &Author::Operator(user), at)?;
            Self::look_again(app);
            Ok::<Value, AppError>(answer)
        })?;
        h.ok(&answer);
        Ok(())
    }

    fn agent_list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        AgentParamRoutes::reading(app, h, |doc, call| {
            // The list names no resource and shows nothing a signed-in page keeps back: the right to read the catalog is the right to
            // know what the caravan counts as a weight. An agent of no grants reads /api/agent/me, not the fleet's rule.
            call.holds_any("catalog.read").then_some(()).ok_or_else(AgentCall::denied)?;
            Ok(WeightEndings::answer(doc, &app.runners))
        })
    }

    fn agent_save(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let at = app.now_whole();
        let who = AgentAccessRoutes::identity(h)?;
        let (id, name) = (who.id.clone(), who.name.clone());
        AgentParamRoutes::saving(app, h, |doc, call| {
            // A word here changes what every library on every machine counts as a model, so it asks a grant of its own, named for the
            // caravan as a whole (`weightEndings.write`, no resource to point at), where the reading asks only the catalog's.
            // `perform` journals the outcome and does not read the grants: `require` is the check, and it stands inside `perform` so that
            // a refusal is journaled too, as every other write of the caravan's is.
            call.perform("weightEndings.write", json!({}), |call| {
                call.require("weightEndings.write", &json!({}))?;
                let answer = WeightEndings::save(doc, &app.runners, &body, &Author::Agent { id: &id, name: &name }, at)?;
                Self::look_again(app);
                Ok(answer)
            })
        })
    }

    /// What follows a saved list: every library is looked at again. The memory of a store's listing lives 15 seconds
    /// (`StoreMemory::TTL`); a page that came back inside them would show the files as they were counted before the word came or went
    /// (#722). The words themselves the registry is told by `WeightEndings::save`.
    pub(crate) fn look_again(app: &App) {
        StoreRegistry::of(app).forget_every();
        ModelList::of(app).forget();
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
