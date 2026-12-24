//! The strip over the engine IDs of /engines (#760, `fleet::engine_moves`): every signed-in account reads it, and only an administrator moves builds, takes
//! them back, hides a line of it and removes versions (`RouteAccess`). An agent's token opens none of these.

use crate::app::App;
use crate::fleet::engine_moves::EngineMoves;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::Value;

/// The routes of the strip.
pub struct EngineMoveRoutes;

impl EngineMoveRoutes {
    /// Its table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/engine-moves", Self::state)],
        post: &[
            ("/api/engine-moves/preview", Self::preview),
            ("/api/engine-moves/move", Self::go),
            ("/api/engine-moves/back", Self::back),
            ("/api/engine-moves/strip", Self::strip),
            ("/api/engine-moves/remove", Self::remove),
        ],
        delete: &[],
    };

    fn state(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&EngineMoves::of(app).state()?);
        Ok(())
    }

    fn preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&EngineMoves::of(app).preview(&body)?);
        Ok(())
    }

    fn go(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&EngineMoves::of(app).go(&body)?);
        Ok(())
    }

    fn back(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&EngineMoves::of(app).back(&body)?);
        Ok(())
    }

    fn strip(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&EngineMoves::of(app).strip(&body)?);
        Ok(())
    }

    fn remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let session =
            app.session_of(h)?.ok_or_else(|| AppError::with_status("no session after the guard let the write through", 500))?;
        h.ok(&EngineMoves::of(app).remove(&body, &session.user)?);
        Ok(())
    }
}
