//! Engine ID endpoints (`/api/engine-ids*`, issue #648 step 1): any signed-in account reads `GET /api/engine-ids`; administrator writes
//! (`preview`, `put`, `remove`, `order`) are enforced by `RouteAccess`.

use crate::app::App;
use crate::domain::engine_ids::EngineIds;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::Value;

/// Engine ID HTTP routes.
pub struct EngineIdRoutes;

impl EngineIdRoutes {
    /// Route table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/engine-ids", Self::list)],
        post: &[
            ("/api/engine-ids/preview", Self::preview),
            ("/api/engine-ids/put", Self::put),
            ("/api/engine-ids/remove", Self::remove),
            ("/api/engine-ids/order", Self::order),
        ],
        delete: &[],
    };

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&app.admin.read(|doc| EngineIds::list(doc, &app.runners))?);
        Ok(())
    }

    fn preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.read(|doc| EngineIds::preview(doc, &app.runners, &body))?);
        Ok(())
    }

    fn put(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &body))?);
        Ok(())
    }

    fn remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| EngineIds::remove(doc, &app.runners, &body))?);
        Ok(())
    }

    fn order(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| EngineIds::order(doc, &app.runners, &body))?);
        Ok(())
    }
}
