//! An agent's downloads of models into the library (issue #291): routes reached only with an agent's token, each under the grant
//! `models.download` on one store. The hub is read, the disk measured and the settings asked outside the grants' lock (#765); the grant
//! is read again just before a job starts, so a grant withdrawn in between starts nothing.

use super::agent_access::AgentAccessRoutes;
use super::hf::HfRoutes;
use crate::app::App;
use crate::models::agent_downloads::{DownloadView, ModelAsk, ModelRefusal, ModelShelf};
use crate::models::downloads::Downloads;
use crate::store::agent_access::AgentIdentity;
use crate::web::{Exchange, Routes};
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// An answer of the controller's: its status and its body.
type Said = (u16, Value);

/// Search, files, download, its state and its cancel.
pub struct AgentModelRoutes;

impl AgentModelRoutes {
    /// Routes authenticated only by an agent token.
    pub const ROUTES: Routes = Routes {
        get: &[
            ("/api/agent/models/search", Self::search),
            ("/api/agent/models/files", Self::files),
            ("/api/agent/models/downloads", Self::downloads),
        ],
        post: &[("/api/agent/models/download", Self::download), ("/api/agent/models/download/cancel", Self::cancel)],
        delete: &[],
    };

    const ACTION: &'static str = ModelRefusal::ACTION;
    const SEARCH_LIMIT: (i64, i64, i64) = (5, 20, 100);

    pub(super) fn said(h: &mut Exchange<'_>, answer: Option<Said>) {
        match answer {
            Some((status, body)) => h.send_json(&body, status),
            None => h.agent_unauthenticated(),
        }
    }

    fn store_param(h: &Exchange<'_>) -> Result<String, AppError> {
        h.parsed.param("storeId").ok_or_else(|| AppError::new("storeId is required"))
    }

    /// Whether the account holds the grant on `store` now: `None` for a credential no longer current.
    pub(super) fn granted(app: &App, agent: &AgentIdentity, store: &str) -> Result<Option<bool>, AppError> {
        app.agent_access.with_current(agent, app.now_whole(), |call| call.allows(Self::ACTION, &json!({"storeId": store})))
    }

    /// A read under the grant on `store`: the look runs after the grant was read, with no lock held, since it asks the hub.
    pub(super) fn reading(
        app: &App,
        h: &mut Exchange<'_>,
        store: &str,
        look: impl FnOnce() -> Result<Value, ModelRefusal>,
    ) -> Result<(), AppError> {
        let agent = AgentAccessRoutes::identity(h)?;
        let answer = match Self::granted(app, agent, store)? {
            None => None,
            Some(false) => Some(Self::refusal(&ModelRefusal::denied(store))),
            Some(true) => Some(look().map_or_else(|refused| Self::refusal(&refused), |found| (200, found))),
        };
        Self::said(h, answer);
        Ok(())
    }

    pub(super) fn refusal(refused: &ModelRefusal) -> Said {
        (refused.status, refused.answer())
    }

    /// A refusal journalled as the account's, with its code and no operation.
    pub(super) fn refused(
        app: &App,
        agent: &AgentIdentity,
        target: Value,
        refused: &ModelRefusal,
    ) -> Result<Option<Said>, AppError> {
        app.agent_access.with_current(agent, app.now_whole(), |call| {
            call.refuse(Self::ACTION, target, refused.code);
            Ok(Self::refusal(refused))
        })
    }

    fn search(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let store = Self::store_param(h)?;
        let query = h.parsed.param_or("q", "");
        if query.trim().is_empty() {
            return Err(AppError::new("q is required"));
        }
        let (low, usual, high) = Self::SEARCH_LIMIT;
        let limit = match h.parsed.param("limit") {
            None => usual,
            Some(said) => said
                .parse::<i64>()
                .ok()
                .filter(|limit| (low..=high).contains(limit))
                .ok_or_else(|| AppError::new(format!("limit must be a whole number from {low} to {high}")))?,
        };
        Self::reading(app, h, &store, || ModelShelf::of(app).search(&query, limit))
    }

    fn files(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let store = Self::store_param(h)?;
        let repo = h.parsed.param("repo").ok_or_else(|| AppError::new("repo is required"))?;
        let repo = Coerce::strip(&repo).trim_matches('/').to_string();
        Self::reading(app, h, &store.clone(), || ModelShelf::of(app).files(&store, &repo))
    }

    fn download(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let agent = AgentAccessRoutes::identity(h)?;
        let answer = Self::start(app, agent, &body)?;
        Self::said(h, answer);
        Ok(())
    }

    /// The grant, then the plan with no lock held (the hub's listing, the disk, the settings), then the grant again and the job, journalled
    /// as one operation of `models.download`.
    fn start(app: &App, agent: &AgentIdentity, body: &Value) -> Result<Option<Said>, AppError> {
        let ask = match ModelAsk::read(body) {
            Ok(ask) => ask,
            Err(refused) => return Self::refused(app, agent, Value::Null, &refused),
        };
        match Self::granted(app, agent, &ask.store)? {
            None => return Ok(None),
            Some(false) => return Self::refused(app, agent, ask.journalled(), &ModelRefusal::denied(&ask.store)),
            Some(true) => {}
        }
        let plan = match ModelShelf::of(app).plan(&ask) {
            Ok(plan) => plan,
            Err(refused) => return Self::refused(app, agent, ask.journalled(), &refused),
        };
        app.agent_access.with_current(agent, app.now_whole(), |call| {
            if !call.allows(Self::ACTION, &ask.target())? {
                let refused = ModelRefusal::denied(&ask.store);
                call.refuse(Self::ACTION, ask.journalled(), refused.code);
                return Ok(Self::refusal(&refused));
            }
            let author = json!({"kind": "agent", "agentId": call.identity().id, "name": call.identity().name});
            call.perform(Self::ACTION, ask.journalled(), |_| Ok(plan.start(app, author)))
        })
    }

    /// The jobs on the stores the account holds the grant for, or the one `jobId` names.
    fn downloads(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let wanted = h.parsed.param("jobId");
        let agent = AgentAccessRoutes::identity(h)?;
        let downloads = Downloads::of(app);
        downloads.forget_finished(app.now(), HfRoutes::FINISHED_KEPT);
        let answer = app.agent_access.with_current(agent, app.now_whole(), |call| {
            let view = DownloadView::of(app, &agent.id);
            let mut rows = Vec::new();
            for (id, job) in downloads.all() {
                if wanted.as_ref().is_some_and(|wanted| *wanted != id) {
                    continue;
                }
                let store = DownloadView::store_of(&job);
                if !call.allows(Self::ACTION, &json!({"storeId": store}))? {
                    if wanted.is_some() {
                        return Ok(Some(Self::refusal(&ModelRefusal::denied(&store))));
                    }
                    continue;
                }
                rows.push(view.row(&id, &job));
            }
            if rows.is_empty() && wanted.is_some() {
                return Ok(None);
            }
            Ok(Some((200, json!({"ok": true, "jobs": rows}))))
        })?;
        // A job not in memory is looked for on the disk after the grants are let go: the look walks the models folder.
        let answer = match (answer, &wanted) {
            (Some(None), Some(id)) => Some(Self::refusal(&Self::gone(app, id))),
            (answer, _) => answer.flatten(),
        };
        Self::said(h, answer);
        Ok(())
    }

    /// A job this controller does not hold. One a restart lost is told so, with the partial it left and how it goes on; the manifest
    /// beside each partial keeps its job's ID. Saying "no such download" of it would tell the agent the bytes are not there.
    fn gone(app: &App, id: &str) -> ModelRefusal {
        let models = app.models_dir().to_string_lossy().into_owned();
        let left: Vec<Value> = Downloads::of(app)
            .scan_interrupted(&models)
            .into_iter()
            .filter(|row| row.get("formerJobId").and_then(Value::as_str) == Some(id))
            .map(|row| {
                let said = |key: &str| row.get(key).cloned().unwrap_or(Value::Null); // absent-ok: a row says each of these
                json!({"repo": said("repo"), "dest": said("current_path"), "partialBytes": said("total_bytes_done")})
            })
            .collect();
        if left.is_empty() {
            return ModelRefusal::new(
                404,
                "not_found",
                "no such download: a job is kept 5 minutes after it ends and not across a restart, and no partial on the disk names it; model_files says what lies in the library",
            );
        }
        let held: Vec<String> = left
            .iter()
            .map(|row| format!("{}.part holds {} bytes", Coerce::text(row.get("dest")), row["partialBytes"]))
            .collect();
        let words = format!(
            "download {id} was lost when the controller restarted; the bytes it fetched stay on the disk: {}; call model_download again with the same files and the new job continues from them",
            held.join(", ")
        );
        ModelRefusal::new(404, "job_lost", words).with("partials", json!(left))
    }

    fn cancel(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let agent = AgentAccessRoutes::identity(h)?;
        let answer = Self::stop(app, agent, &body)?;
        Self::said(h, answer);
        Ok(())
    }

    /// The account's own running job, on a store it still holds the grant for, is asked to stop.
    fn stop(app: &App, agent: &AgentIdentity, body: &Value) -> Result<Option<Said>, AppError> {
        let id = body
            .as_object()
            .filter(|said| said.keys().all(|key| key == "jobId"))
            .and_then(|said| said.get("jobId"))
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .map(str::to_string);
        let Some(id) = id else {
            let refused =
                ModelRefusal::new(400, "invalid_parameter", "the body is {\"jobId\": \"…\"}, the ID model_download answered");
            return Self::refused(app, agent, Value::Null, &refused);
        };
        let downloads = Downloads::of(app);
        let Some(job) = downloads.job(&id) else {
            return Self::refused(app, agent, json!({"jobId": id}), &Self::gone(app, &id));
        };
        app.agent_access.with_current(agent, app.now_whole(), |call| {
            let view = DownloadView::of(app, &agent.id);
            let store = DownloadView::store_of(&job);
            let target = json!({"storeId": store, "jobId": id});
            let refused = if !call.allows(Self::ACTION, &json!({"storeId": store}))? {
                Some(ModelRefusal::denied(&store))
            } else if !view.mine(&job) {
                Some(ModelRefusal::not_yours(DownloadView::author_words(&job)))
            } else if Coerce::truthy(job.get("done")) {
                Some(ModelRefusal::new(
                    409,
                    "already_finished",
                    format!("download {id} already ended: {}", Coerce::text(job.get("status"))),
                ))
            } else {
                None
            };
            if let Some(refused) = refused {
                call.refuse(Self::ACTION, target, refused.code);
                return Ok(Self::refusal(&refused));
            }
            call.perform(Self::ACTION, target, |_| {
                // absent-ok: a job that ended between the look above and this ask is read as it ended.
                let job = downloads.cancel(&id).or_else(|| downloads.job(&id)).unwrap_or_else(|| json!({}));
                Ok(json!({"ok": true, "job": view.row(&id, &job)}))
            })
        })
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
