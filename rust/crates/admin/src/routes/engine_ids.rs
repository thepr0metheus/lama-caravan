//! Engine ID endpoints (`/api/engine-ids*`, issues #648 and #719): any signed-in account reads `GET /api/engine-ids` and
//! `GET /api/engine-ids/adapter/file`; administrator writes (`preview`, `put`, `remove`, `order`, `adapter/{save,review,revert}`)
//! are enforced by `RouteAccess`.

use super::asked::Asked;
use super::weight_endings::WeightEndingRoutes;
use crate::app::App;
use crate::domain::author::Author;
use crate::domain::engine_ids::EngineIds;
use crate::fleet::adapter_assets::AdapterAssets;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// Engine ID HTTP routes.
pub struct EngineIdRoutes;

impl EngineIdRoutes {
    /// Route table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/engine-ids", Self::list), ("/api/engine-ids/adapter/file", Self::adapter_file)],
        post: &[
            ("/api/engine-ids/preview", Self::preview),
            ("/api/engine-ids/put", Self::put),
            ("/api/engine-ids/remove", Self::remove),
            ("/api/engine-ids/order", Self::order),
            ("/api/engine-ids/adapter/save", Self::adapter_save),
            ("/api/engine-ids/adapter/review", Self::adapter_review),
            ("/api/engine-ids/adapter/revert", Self::adapter_revert),
        ],
        delete: &[],
    };

    /// Format a single adapter file answer shared by operator and agent routes.
    pub(super) fn file_answer(app: &App, h: &Exchange<'_>) -> Result<Value, AppError> {
        let number = Asked::word(h, "number");
        let name = Asked::word(h, "name");
        let rev = match h.parsed.param("rev") {
            None => None,
            Some(raw) => {
                Some(raw.parse::<u64>().ok().filter(|r| *r >= 1).ok_or_else(|| AppError::new("rev must be a positive integer"))?)
            }
        };
        let (actual_rev, file, bytes) = AdapterAssets::of(app).bytes(&number, rev, &name)?;
        let content = String::from_utf8(bytes).map_err(|_| AppError::with_status("adapter file is not valid UTF-8 text", 500))?;
        Ok(json!({
            "ok": true,
            "number": number,
            "rev": actual_rev,
            "name": file.name,
            "sha256": file.sha256,
            "size": file.size,
            "executable": file.executable,
            "content": content,
        }))
    }

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&app.admin.read(|doc| EngineIds::list(doc, &app.runners))?);
        Ok(())
    }

    fn adapter_file(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&Self::file_answer(app, h)?);
        Ok(())
    }

    fn preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.read(|doc| EngineIds::preview(doc, &app.runners, &body))?);
        Ok(())
    }

    fn put(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let answer = app.admin.saving(|doc| {
            let answer = EngineIds::put(doc, &app.runners, &body)?;
            WeightEndingRoutes::look_again(app);
            Ok::<Value, AppError>(answer)
        })?;
        h.ok(&answer);
        Ok(())
    }

    fn remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let answer = app.admin.saving(|doc| {
            let answer = EngineIds::remove(doc, &app.runners, &body)?;
            WeightEndingRoutes::look_again(app);
            Ok::<Value, AppError>(answer)
        })?;
        h.ok(&answer);
        Ok(())
    }

    fn order(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| EngineIds::order(doc, &app.runners, &body))?);
        Ok(())
    }

    fn adapter_save(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let at = app.now_whole();
        let session =
            app.session_of(h)?.ok_or_else(|| AppError::with_status("no session after the guard let the write through", 500))?;
        let store = AdapterAssets::of(app).store();
        let answer = app
            .admin
            .saving(|doc| EngineIds::adapter_save(doc, &app.runners, &store, &body, &Author::Operator(&session.user), at))?;
        h.ok(&answer);
        Ok(())
    }

    fn adapter_review(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let at = app.now_whole();
        let session =
            app.session_of(h)?.ok_or_else(|| AppError::with_status("no session after the guard let the write through", 500))?;
        let answer =
            app.admin.saving(|doc| EngineIds::adapter_review(doc, &app.runners, &body, &Author::Operator(&session.user), at))?;
        h.ok(&answer);
        Ok(())
    }

    fn adapter_revert(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| EngineIds::adapter_revert(doc, &app.runners, &body))?);
        Ok(())
    }
}
