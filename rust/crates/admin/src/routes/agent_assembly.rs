//! The agent's catalog and its drafts of an assembly (issue #288): routes reached only with an agent's token, under the grants the
//! account holds at the moment of the request.

use super::agent_params::AgentParamRoutes;
use crate::app::App;
use crate::domain::agent_assembly::{AgentCatalog, AgentDrafts, CatalogAsk, DraftAsk, FleetView};
use crate::fleet::draft_memory::DraftMemory;
use crate::fleet::reports::FleetReads;
use crate::models::model_list::ModelList;
use crate::store::topology::Topology;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// Catalog, preview and save of an agent's drafts.
pub struct AgentAssemblyRoutes;

impl AgentAssemblyRoutes {
    /// Routes authenticated only by an agent token.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/agent/catalog", Self::catalog)],
        post: &[("/api/agent/drafts/preview", Self::preview), ("/api/agent/drafts/save", Self::save)],
        delete: &[],
    };

    /// How many placements one machine lists unless the agent asks fewer, and the most it may ask.
    const LIMIT: (usize, usize) = (50, 200);

    /// The fleet as this request sees it, read before the agent's grants are held: a report or a walk of the library never waits
    /// under the lock every agent request takes.
    fn view(app: &App) -> FleetView {
        let hosts = FleetReads::of(app).hosts();
        let models = ModelList::of(app).rows();
        let slots = app.admin.change(|doc| Topology::of(doc).slots().clone());
        FleetView::new(hosts, models, slots)
    }

    fn catalog(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let limit = match h.parsed.param("limit") {
            None => Self::LIMIT.0,
            Some(said) => said
                .parse::<usize>()
                .ok()
                .filter(|limit| (1..=Self::LIMIT.1).contains(limit))
                .ok_or_else(|| AppError::new(format!("limit must be a whole number from 1 to {}", Self::LIMIT.1)))?,
        };
        let query = h.parsed.param_or("q", "").trim().to_lowercase();
        let ask = CatalogAsk { host: h.parsed.param("hostId"), query, limit };
        let view = Self::view(app);
        if let Some(answer) =
            AgentParamRoutes::held(app, h, |doc, call| AgentCatalog::new(doc, &app.runners, call, &view).answer(&ask))?
        {
            h.ok(&answer);
        }
        Ok(())
    }

    /// The plan of a draft, its memory by the plan a start of it carries, and the kept draft's current revision when it names one.
    /// Nothing is written: the memory is weighed after the grants are let go, since it reads the machine's report and the library.
    fn preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let ask = DraftAsk::read(&body)?;
        let view = Self::view(app);
        let held = AgentParamRoutes::held(app, h, |doc, call| {
            let plan = ask.plan(doc, &app.runners, call, &view)?;
            let current = match ask.id() {
                Some(id) => AgentDrafts::owned(doc, id, call)?.map(|row| json!({"id": id, "revision": row["revision"]})),
                None => None,
            };
            Ok((plan, current))
        })?;
        let Some((plan, current)) = held else { return Ok(()) };
        let memory = DraftMemory::of(app, &plan);
        let mut draft = plan.content.clone();
        if let Some(id) = ask.id() {
            rules::Coerce::put(&mut draft, "id", json!(id));
        }
        h.ok(&json!({
            "ok": true, "status": if plan.reasons.is_empty() { "ready" } else { "unavailable" }, "draft": draft, "current": current,
            "host": plan.host, "engine": plan.engine, "model": plan.model, "cards": plan.cards,
            "config": plan.config, "memory": memory, "reasons": plan.reasons, "unknowns": plan.unknowns,
        }));
        Ok(())
    }

    /// Keeps the draft under the agent's account, journalled as `drafts.prepare` with its target; answers its ID and revision.
    fn save(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let ask = DraftAsk::read(&body)?;
        let view = Self::view(app);
        let now = app.now_whole();
        AgentParamRoutes::saving(app, h, |doc, call| {
            call.perform("drafts.prepare", ask.target(), |call| {
                let plan = ask.plan(doc, &app.runners, call, &view)?;
                AgentDrafts::save(doc, &ask, &plan, call, now)
            })
        })
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
