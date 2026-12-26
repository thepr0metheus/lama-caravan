//! Human reads need a session. RouteAccess restricts every human POST to administrators.
use super::engine_ids::EngineIdRoutes;
use crate::app::App;
use crate::domain::author::Author;
use crate::nominations::checks::Checks;
use crate::nominations::{Answers, Book, Builds, Change};
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::Value;

pub(super) struct NominationRoutes;

impl NominationRoutes {
    pub(super) const ROUTES: Routes = Routes {
        get: &[("/api/nominations", Self::list)],
        post: &[
            ("/api/nominations/check", Self::write),
            ("/api/nominations/save", Self::write),
            ("/api/nominations/tasks", Self::write),
            ("/api/nominations/results", Self::write),
            ("/api/nominations/participants", Self::write),
            ("/api/nominations/undo", Self::write),
            ("/api/nominations/delete", Self::write),
            ("/api/nominations/brief", Self::brief),
        ],
        delete: &[],
    };

    fn page(app: &App, agent: bool) -> Result<Value, AppError> {
        let builds = Builds::snapshot(app);
        let book = Book::read(&app.nominations)?;
        let mut page = Book::page(&book, &builds, agent);
        if !agent {
            rules::Coerce::put(&mut page, "check", Checks::page(app, &book, &builds));
        }
        crate::benchmarks::Benchmarks::of(app).nominations(&mut page);
        if let Some(fields) = page.as_object_mut().filter(|_| !agent) {
            fields.insert("answers".to_string(), Answers::of(app).page(&book));
        }
        Ok(page)
    }

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok_compact(&Self::page(app, false)?);
        Ok(())
    }

    fn action<'a>(h: &'a Exchange<'_>) -> Result<&'a str, AppError> {
        h.parsed.path.rsplit('/').next().ok_or_else(|| Change::bad("action"))
    }

    fn write(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let session =
            app.session_of(h)?.ok_or_else(|| AppError::with_status("no session after the guard let the write through", 500))?;
        let op = Self::action(h)?;
        if op == "check" {
            h.ok(&Checks::command(app, &body, &session.user)?);
            return Ok(());
        }
        let builds = Builds::snapshot(app);
        let at = app.now_whole();
        let answer =
            Book::edit(&app.nominations, |book| Change::apply(book, &builds, op, &body, Author::Operator(&session.user), at))?;
        Answers::of(app).follow(&answer);
        h.ok(&answer);
        Ok(())
    }

    fn brief(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let address = EngineIdRoutes::caravan(h)?;
        h.ok(&Book::brief(&Book::read(&app.nominations)?, &body, &address)?);
        Ok(())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

impl NominationRoutes {
    const WRITE: &'static str = "nominations.write";
    const RESULTS: &'static str = "nominations.results";
    pub(super) const AGENT_ROUTES: Routes = Routes {
        get: &[("/api/agent/nominations", Self::agent_list)],
        post: &[
            ("/api/agent/nominations/save", Self::agent_write),
            ("/api/agent/nominations/tasks", Self::agent_write),
            ("/api/agent/nominations/results", Self::agent_write),
        ],
        delete: &[],
    };

    fn agent_list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let allowed = super::agent_params::AgentParamRoutes::held(app, h, |_, call| {
            (call.holds_any(Self::WRITE) || call.holds_any(Self::RESULTS))
                .then_some(())
                .ok_or_else(crate::store::agent_access::AgentCall::denied)
        })?;
        if allowed.is_some() {
            h.ok_compact(&Self::page(app, true)?)
        }
        Ok(())
    }

    fn agent_write(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let who = super::agent_access::AgentAccessRoutes::identity(h)?;
        let op = Self::action(h)?;
        let action = if op == "results" { Self::RESULTS } else { Self::WRITE };
        let allowed = app.agent_access.with_current(who, app.now_whole(), |call| Ok(call.holds_any(action)))?;
        let builds = (allowed == Some(true)).then(|| Builds::snapshot(app));
        let at = app.now_whole();
        let answer = app.agent_access.with_current(who, at, |call| {
            call.perform(action, serde_json::json!({}), |call| {
                call.require(action, &serde_json::json!({}))?;
                let builds = builds.as_ref().ok_or_else(crate::store::agent_access::AgentCall::denied)?;
                let actor = Author::Agent { id: &who.id, name: &who.name };
                Book::edit(&app.nominations, |book| Change::apply(book, builds, op, &body, actor, at))
            })
        })?;
        if let Some((status, value)) = answer {
            // The rights are let go by now: the texts are a file of their own.
            Answers::of(app).follow(&value);
            h.send_json(&value, status)
        } else {
            h.agent_unauthenticated()
        }
        Ok(())
    }
}
