//! Human reads need a session. RouteAccess restricts every human POST to administrators.
use super::engine_ids::EngineIdRoutes;
use crate::app::App;
use crate::domain::author::Author;
use crate::nominations::checks::Checks;
use crate::nominations::{Answers, Book, Builds, Change, Judging, Places, Spoiled};
use crate::web::{Exchange, Routes};
use plumbing::Log;
use rules::AppError;
use serde_json::Value;

pub(super) struct NominationRoutes;

impl NominationRoutes {
    pub(super) const ROUTES: Routes = Routes {
        get: &[("/api/nominations", Self::list), ("/api/nominations/places", Self::places)],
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

    /// The page of a person, `whole` for an administrator, or of an `agent`.
    fn page(app: &App, agent: bool, whole: bool) -> Result<Value, AppError> {
        let builds = Builds::snapshot(app);
        let book = Book::read(&app.nominations)?;
        let (judging, now) = (Judging::of(app), app.now_whole());
        let seen = judging.seen(book.clone(), agent, now);
        let mut page = Book::page(&seen, &builds, agent);
        if !agent {
            // A check goes by the book of the file: an answer with scores is not asked again, and its readers are told of those only while the names are open.
            rules::Coerce::put(&mut page, "check", Checks::page(app, &book, &seen, &builds));
        }
        crate::benchmarks::Benchmarks::of(app).nominations(&mut page);
        if let Some(fields) = page.as_object_mut().filter(|_| !agent) {
            let judging = judging.page(&book, &seen, fields.get("participants").unwrap_or(&Value::Null), whole, now);
            fields.insert("judging".to_string(), judging);
            fields.insert("answers".to_string(), Answers::of(app).page(&book));
            // An agent may be a judge tomorrow, and is not told who is the first now.
            Places::mark(&mut page);
        }
        Ok(page)
    }

    /// What stands in files of its own, brought after a change of the book.
    fn follow(app: &App, said: &Value) {
        Answers::of(app).follow(said);
        if let Err(refused) = Judging::of(app).follow(app.now_whole()) {
            Log::line(&format!("nominations: the rounds of the judges do not follow the last change: {}", refused.message));
        }
    }

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok_compact(&Self::page(app, false, !h.reads_less())?);
        Ok(())
    }

    /// Who has the first places, for the list of a machine's builds: counted over what a person reads now, so a round of judges that is still on does not show in it.
    fn places(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let book = Judging::of(app).seen(Book::read(&app.nominations)?, false, app.now_whole());
        let mut page = Book::page(&book, &Builds::snapshot(app), false);
        crate::benchmarks::Benchmarks::of(app).nominations(&mut page);
        h.ok_compact(&Places::of(&page).answer());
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
        let body = Spoiled::shut(app, body)?;
        let judging = Judging::of(app);
        // What takes answers out of the book waits for a deal under way, and is then refused by its round, or takes the round away with its tasks.
        let turn = matches!(op, "undo" | "delete").then(|| judging.turn());
        let closed = (op == "undo").then(|| judging.closed(at));
        let answer = Book::edit(&app.nominations, |book| {
            let answer = Change::apply(book, &builds, op, &body, Author::Operator(&session.user), at)?;
            closed.map_or(Ok(()), |closed| closed.lets(book))?;
            Ok(answer)
        })?;
        drop(turn);
        Self::follow(app, &answer);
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
            h.ok_compact(&Self::page(app, true, false)?)
        }
        Ok(())
    }

    fn agent_write(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let who = super::agent_access::AgentAccessRoutes::identity(h)?;
        let op = Self::action(h)?;
        let action = if op == "results" { Self::RESULTS } else { Self::WRITE };
        let allowed = app.agent_access.with_current(who, app.now_whole(), |call| Ok(call.holds_any(action)))?;
        let builds = (allowed == Some(true)).then(|| Builds::snapshot(app));
        let body = if builds.is_some() { Spoiled::shut(app, body)? } else { body };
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
            Self::follow(app, &value);
            h.send_json(&value, status)
        } else {
            h.agent_unauthenticated()
        }
        Ok(())
    }
}
