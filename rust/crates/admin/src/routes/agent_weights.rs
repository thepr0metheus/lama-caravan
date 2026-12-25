//! An agent's import of an engine's weights into the library (issue #352), by the weights table the engine's package carries: the
//! catalog and one set's files, and the import of a set, each under the grant `models.download` on one store, as the agent's other
//! downloads (issue #291). The table is read and the disk measured outside the grants' lock; the grant is read again just before the
//! job starts, so a grant withdrawn in between starts nothing.

use super::agent_access::AgentAccessRoutes;
use super::agent_models::AgentModelRoutes;
use crate::app::App;
use crate::models::agent_downloads::{ModelRefusal, ModelShelf, Room, WeightsAsk, WeightsPlan, WeightsSet, WeightsTable};
use crate::store::agent_access::AgentIdentity;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// An answer of the controller's: its status and its body.
type Said = (u16, Value);

/// The catalog or a set's files, and a set's import.
pub struct AgentWeightRoutes;

impl AgentWeightRoutes {
    /// Routes authenticated only by an agent token.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/agent/models/engine-weights", Self::files)],
        post: &[("/api/agent/models/engine-weights/download", Self::download)],
        delete: &[],
    };

    const ACTION: &'static str = ModelRefusal::ACTION;

    /// Without a set, the engine's catalog: each recognizer and each locale's stock voices, or the sets its table names by `model`.
    /// With `language`, `locale` and `voice`, or `model`, the set's files and what lies at their places.
    fn files(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let store = h.parsed.param("storeId").ok_or_else(|| AppError::new("storeId is required"))?;
        let engine = h.parsed.param("engine").ok_or_else(|| AppError::new("engine is required"))?;
        let set = WeightsSet::read(
            h.parsed.param("language"),
            h.parsed.param("locale"),
            h.parsed.param("voice"),
            h.parsed.param("model"),
        );
        AgentModelRoutes::reading(app, h, &store.clone(), || {
            let table = WeightsTable::of(app, &engine)?;
            match set? {
                Some(set) => WeightsPlan::look(app, &store, &set, &table).map(|plan| plan.said()),
                None => {
                    let shelf = ModelShelf::of(app).store(&store)?;
                    let mut catalog = table.catalog()?;
                    if let Value::Object(fields) = &mut catalog {
                        fields.insert("ok".to_string(), json!(true));
                        fields.insert("storeId".to_string(), json!(shelf.id));
                        fields.insert("room".to_string(), Room::of(app, &shelf).said());
                    }
                    Ok(catalog)
                }
            }
        })
    }

    fn download(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let agent = AgentAccessRoutes::identity(h)?;
        let answer = Self::start(app, agent, &body)?;
        AgentModelRoutes::said(h, answer);
        Ok(())
    }

    /// The grant, then the set's look with no lock held (the table, the disk), then the grant again and the job, journalled as one
    /// operation of `models.download` with the engine, the set and the number of its files. An engine nobody added to the caravan is
    /// refused once its table is read (#523), and so is a body that names no set, with the sets the table holds.
    fn start(app: &App, agent: &AgentIdentity, body: &Value) -> Result<Option<Said>, AppError> {
        let ask = match WeightsAsk::read(body) {
            Ok(ask) => ask,
            Err(refused) => return AgentModelRoutes::refused(app, agent, Value::Null, &refused),
        };
        match AgentModelRoutes::granted(app, agent, &ask.store)? {
            None => return Ok(None),
            Some(false) => return AgentModelRoutes::refused(app, agent, ask.journalled(None), &ModelRefusal::denied(&ask.store)),
            Some(true) => {}
        }
        let looked = ask.added_engine_table(app).and_then(|table| match &ask.set {
            Some(set) => WeightsPlan::look(app, &ask.store, set, &table),
            None => Err(WeightsSet::unnamed(table.engine(), &table.catalog()?)),
        });
        let plan = match looked.and_then(|plan| plan.check().map(|()| plan)) {
            Ok(plan) => plan,
            Err(refused) => return AgentModelRoutes::refused(app, agent, ask.journalled(None), &refused),
        };
        let target = ask.journalled(Some(plan.count()));
        app.agent_access.with_current(agent, app.now_whole(), |call| {
            if !call.allows(Self::ACTION, &ask.target())? {
                let refused = ModelRefusal::denied(&ask.store);
                call.refuse(Self::ACTION, target, refused.code);
                return Ok((refused.status, refused.answer()));
            }
            let author = json!({"kind": "agent", "agentId": call.identity().id, "name": call.identity().name});
            call.perform(Self::ACTION, target, |_| Ok(plan.start(app, author)))
        })
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
