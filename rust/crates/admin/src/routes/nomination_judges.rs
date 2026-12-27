//! The judges of the answers: what the owner orders, with a session, and what a judge does, with the key its text holds. A password and a key come in the body or in
//! a header, never in an address a log keeps.

use super::engine_ids::EngineIdRoutes;
use super::nomination_answers::NominationAnswerRoutes;
use crate::app::App;
use crate::domain::author::Author;
use crate::nominations::{Change, Desk, Judging, Order};
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// The routes of the judges.
pub(super) struct NominationJudgeRoutes;

impl NominationJudgeRoutes {
    /// The owner's: the door lets an administrator alone to a POST that no list names.
    pub(super) const ROUTES: Routes = Routes {
        get: &[],
        post: &[
            ("/api/nominations/judges/give", Self::give),
            ("/api/nominations/judges/finish", Self::finish),
            ("/api/nominations/judges/revoke", Self::revoke),
            ("/api/nominations/judges/names", Self::names),
            ("/api/nominations/judges/mine", Self::mine),
            ("/api/nominations/judges/score", Self::score),
        ],
        delete: &[],
    };

    /// The judge's own: the door asks for its key (`Access::Judge`).
    pub(super) const JUDGE_ROUTES: Routes = Routes {
        get: &[("/api/judge/answers", Self::judge_answers)],
        post: &[("/api/judge/start", Self::judge_start), ("/api/judge/scores", Self::judge_scores)],
        delete: &[],
    };

    fn user(app: &App, h: &mut Exchange<'_>) -> Result<String, AppError> {
        let session = app.session_of(h)?;
        Ok(session.ok_or_else(|| AppError::with_status("no session after the guard let the write through", 500))?.user)
    }

    fn category(body: &Value) -> Result<&str, AppError> {
        Change::word(body, "nomination", 120)
    }

    /// How many judges were done when the owner was asked to end the round of a category: the caravan ends it by that word alone.
    fn told(body: &Value) -> Result<u64, AppError> {
        body.get("done").and_then(Value::as_u64).ok_or_else(|| Change::bad("done"))
    }

    /// The end of the round the owner was asked about, which names it. A page of the program before this one says none: it does not know by itself which round it ends,
    /// and is told to load anew.
    fn until(body: &Value) -> Result<i64, AppError> {
        let until = body.get("until").and_then(Value::as_i64);
        until.ok_or_else(|| Change::bad("until").said("nominationStale", [] as [(&str, &str); 0]))
    }

    fn give(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Change::fields(&body, &["nomination", "kind", "judges", "own", "language", "password"])?;
        let (user, address) = (Self::user(app, h)?, EngineIdRoutes::caravan(h)?);
        let password = NominationAnswerRoutes::password(&body, "password")?;
        let given = Judging::of(app).give(&Order::read(&body, &user)?, password, &address, app.now_whole())?;
        h.ok(&given);
        Ok(())
    }

    fn finish(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Change::fields(&body, &["nomination", "done", "until"])?;
        Judging::of(app).finish(Self::category(&body)?, Self::told(&body)?, Self::until(&body)?, app.now_whole())?;
        h.ok(&json!({"ok": true}));
        Ok(())
    }

    fn revoke(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Change::fields(&body, &["nomination", "done", "until"])?;
        Judging::of(app).revoke(Self::category(&body)?, Self::told(&body)?, Self::until(&body)?, app.now_whole())?;
        h.ok(&json!({"ok": true}));
        Ok(())
    }

    fn names(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Change::fields(&body, &["nomination", "password"])?;
        let user = Self::user(app, h)?;
        let password = NominationAnswerRoutes::password(&body, "password")?;
        let told = Judging::of(app).names(Self::category(&body)?, password, Author::Operator(&user), app.now_whole())?;
        h.ok_compact(&told);
        Ok(())
    }

    fn mine(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Change::fields(&body, &["nomination", "password"])?;
        let user = Self::user(app, h)?;
        let password = NominationAnswerRoutes::password(&body, "password")?;
        h.ok_compact(&Judging::of(app).mine(Self::category(&body)?, &user, password, app.now_whole())?);
        Ok(())
    }

    fn score(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Change::fields(&body, &["nomination", "no", "score"])?;
        let user = Self::user(app, h)?;
        h.ok(&Judging::of(app).score(Self::category(&body)?, &user, &body, app.now_whole())?);
        Ok(())
    }

    fn desk<'app>(app: &'app App, h: &Exchange<'_>) -> Desk<'app> {
        Desk::of(app, &h.field_or_empty("Authorization"))
    }

    fn judge_start(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&Self::desk(app, h).start(&body, app.now_whole())?);
        Ok(())
    }

    fn judge_answers(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&Self::desk(app, h).answers(app.now_whole())?);
        Ok(())
    }

    fn judge_scores(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&Self::desk(app, h).scores(&body, app.now_whole())?);
        Ok(())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
#[path = "nomination_judges/blind/tests.rs"]
mod blind;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
#[path = "nomination_judges/breaks/tests.rs"]
mod breaks;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
#[path = "nomination_judges/closed/tests.rs"]
mod closed;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
#[path = "nomination_judges/means/tests.rs"]
mod means;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
#[path = "nomination_judges/spoiled/tests.rs"]
mod spoiled;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod stand;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
