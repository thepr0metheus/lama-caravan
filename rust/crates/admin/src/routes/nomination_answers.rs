//! The password of the answers, and what it opens. Every address here is a POST: the door lets an administrator alone to it (`RouteAccess`), no agent has
//! one like it, and the password comes in the body, never in an address a log keeps.

use crate::app::App;
use crate::domain::author::Author;
use crate::nominations::{Answers, Change, Judging, Refusal};
use crate::web::{Exchange, Routes};
use plumbing::Log;
use rules::AppError;
use serde_json::{Value, json};

/// The routes of the answers.
pub(super) struct NominationAnswerRoutes;

impl NominationAnswerRoutes {
    pub(super) const ROUTES: Routes = Routes {
        get: &[],
        post: &[
            ("/api/nominations/answers/make", Self::make),
            ("/api/nominations/answers/open", Self::open),
            ("/api/nominations/answers/change", Self::change),
            ("/api/nominations/answers/forget", Self::forget),
        ],
        delete: &[],
    };

    /// A password as it was typed: no space is cut. A refusal names the field and never what stood in it.
    pub(super) fn password<'body>(body: &'body Value, field: &str) -> Result<&'body str, AppError> {
        body.get(field).and_then(Value::as_str).filter(|said| !said.is_empty()).ok_or_else(|| Change::bad(field))
    }

    fn done(h: &mut Exchange<'_>, done: Result<(), Refusal>) -> Result<(), AppError> {
        done.map_err(|refusal| refusal.told())?;
        h.ok(&json!({"ok": true}));
        Ok(())
    }

    fn make(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Change::fields(&body, &["password"])?;
        let done = Answers::of(app).make(Self::password(&body, "password")?);
        Self::done(h, done)
    }

    fn open(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Change::fields(&body, &["password", "task", "participant"])?;
        let task = Change::word(&body, "task", 120)?;
        let person = body.get("participant").map(|_| Change::word(&body, "participant", 120)).transpose()?;
        let answers = Answers::of(app).shown(Self::password(&body, "password")?, task, person)?;
        h.ok(&json!({"ok": true, "answers": answers}));
        Ok(())
    }

    fn change(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Change::fields(&body, &["password", "next"])?;
        let done = Answers::of(app).change(Self::password(&body, "password")?, Self::password(&body, "next")?);
        Self::done(h, done)
    }

    fn forget(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        Change::fields(&body, &["lock"])?;
        let session = app.session_of(h)?;
        let user = session.ok_or_else(|| AppError::with_status("no session after the guard let the write through", 500))?.user;
        let lock = Change::word(&body, "lock", 120)?;
        // What comes after the texts has to be able to hear of it: they are gone for good, and «nothing was changed» would be a lie then.
        Judging::of(app).hears()?;
        Answers::of(app).forget(lock).map_err(|refusal| refusal.told())?;
        // The judges' keys are dead from here on: every one of them hangs on the lock that is gone. What a full disk leaves of the rounds lies there for nobody.
        if let Err(refused) = Judging::of(app).forgotten(Author::Operator(&user), app.now_whole()) {
            Log::line(&format!(
                "nominations: the password is forgotten, and its rounds of judging are still in the files: {}",
                refused.message
            ));
        }
        Self::done(h, Ok(()))
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
