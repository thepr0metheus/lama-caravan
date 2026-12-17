//! Comments on the caravan's subjects (issue #226): any account reads a feed; every account but a viewer writes — the guard's rule
//! (`RouteAccess`), which also tells a reader whether it may — and a comment is changed only by its author or an admin, which the feed
//! decides (`domain::comments`). The author is the session's account, never a word of the body.

use crate::app::App;
use crate::domain::comments::subject::Subject;
use crate::domain::comments::{CommentFeeds, Reader};
use crate::web::access::RouteAccess;
use crate::web::{Exchange, Routes};
use net::Randomness;
use rules::AppError;
use serde_json::Value;

/// The routes.
pub struct CommentRoutes;

impl CommentRoutes {
    /// The path a new comment comes by: whether a reader may write at all is the guard's answer for it.
    const ADD: &'static str = "/api/comments/add";
    /// How many random bytes a comment's id is made of (`CommentId::fresh`).
    const ID_BYTES: usize = 4;

    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/comments", Self::list)],
        post: &[
            (Self::ADD, Self::add),
            ("/api/comments/edit", Self::edit),
            ("/api/comments/remove", Self::remove),
            ("/api/comments/pin", Self::pin),
        ],
        delete: &[],
    };

    /// Who asks, as the request's session names them. The guard let the request in with a good session; one that ended in between is
    /// refused as the guard refuses it.
    fn reader(app: &App, h: &Exchange<'_>) -> Result<Reader, AppError> {
        let session = app.session_of(h)?.ok_or_else(|| AppError::with_status("authentication required", 401))?;
        let writes = RouteAccess::role_may(&session.role, "POST", Self::ADD);
        Ok(Reader::new(session.user.clone(), session.is_admin(), writes))
    }

    /// GET: the feed of the subject `kind` and `subject` name, oldest first.
    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let subject = Subject::of(&h.parsed.param_or("kind", ""), &h.parsed.param_or("subject", ""))?;
        let reader = Self::reader(app, h)?;
        let answer = app.admin.read(|doc| CommentFeeds::answer(doc, &app.runners, &subject, &reader))?;
        h.ok(&answer);
        Ok(())
    }

    /// POST: a new comment on the subject, by the session's account.
    fn add(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let (subject, reader) = (Subject::asked(&body)?, Self::reader(app, h)?);
        let now = app.now_whole();
        let mut draw = || Randomness::bytes(Self::ID_BYTES);
        let answer = app.admin.saving(|doc| CommentFeeds::add(doc, &app.runners, &subject, &reader, &body, now, &mut draw))?;
        h.ok(&answer);
        Ok(())
    }

    /// POST: a comment's words or labels changed, by its author or an admin.
    fn edit(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let (subject, reader) = (Subject::asked(&body)?, Self::reader(app, h)?);
        let now = app.now_whole();
        let answer = app.admin.saving(|doc| CommentFeeds::edit(doc, &app.runners, &subject, &reader, &body, now))?;
        h.ok(&answer);
        Ok(())
    }

    /// POST: a comment taken away, by its author or an admin.
    fn remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let (subject, reader) = (Subject::asked(&body)?, Self::reader(app, h)?);
        let answer = app.admin.saving(|doc| CommentFeeds::remove(doc, &app.runners, &subject, &reader, &body))?;
        h.ok(&answer);
        Ok(())
    }

    /// POST: a comment pinned, or its pin taken away, by its author or an admin.
    fn pin(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let (subject, reader) = (Subject::asked(&body)?, Self::reader(app, h)?);
        let answer = app.admin.saving(|doc| CommentFeeds::pin(doc, &app.runners, &subject, &reader, &body))?;
        h.ok(&answer);
        Ok(())
    }
}

#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
