//! The copies of engine versions on the NAS (#225): the list with the store's limit and what is taken, a copy saved, checked or taken
//! away, and the job that does it; and a piece of a copy for the scout that installs from it, with the fleet token. A write is an
//! admin's: a viewer reads (`RouteAccess`). Who saved a copy is the session's account, never a word of the body; the page asks before it
//! takes a copy away.

use super::asked::Asked;
use crate::app::App;
use crate::engine_copies::EngineCopies;
use crate::web::{Exchange, FileStream, Routes};
use rules::AppError;
use serde_json::Value;

/// The routes.
pub struct EngineCopyRoutes;

impl EngineCopyRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[
            ("/api/engines/copies", Self::list),
            ("/api/engines/copies/status", Self::status),
            ("/api/engines/copies/piece", Self::piece),
        ],
        post: &[
            ("/api/engines/copies/save", Self::save),
            ("/api/engines/copies/check", Self::check),
            ("/api/engines/copies/delete", Self::delete),
        ],
        delete: &[],
    };

    /// Every copy, what each engine would be copied as, the store and the job.
    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&EngineCopies::of(app).list()?);
        Ok(())
    }

    /// The copy job, its lines after `since`.
    fn status(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&EngineCopies::of(app).status(&Asked::word(h, "since"))?);
        Ok(())
    }

    /// `sha256`: a piece of a copy, its bytes, for the scout that installs from it.
    fn piece(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let (file, name) = EngineCopies::of(app).piece(&Asked::word(h, "sha256"))?;
        FileStream::send(h, &file, &name)
    }

    /// `{engine, version?, hostId?}`: a copy of the version the engine's package pins, saved by the session's account.
    fn save(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let session = app.session_of(h)?.ok_or_else(|| AppError::with_status("authentication required", 401))?;
        h.ok(&EngineCopies::of(app).save(&body, &session.user)?);
        Ok(())
    }

    /// `{engine, version}`: a copy's pieces hashed again.
    fn check(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&EngineCopies::of(app).check(&body)?);
        Ok(())
    }

    /// `{engine, version}`: a copy taken away, and each piece no other copy names.
    fn delete(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&EngineCopies::of(app).delete(&body)?);
        Ok(())
    }
}
