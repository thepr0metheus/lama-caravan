//! Engine ID endpoints (`/api/engine-ids*`, issues #648, #719 and #714): any signed-in account reads `GET /api/engine-ids` and
//! `GET /api/engine-ids/adapter/file`; administrator writes (`preview`, `put`, `remove`, `order`, `adapter/{save,review,revert}`,
//! the window «Команды алиасов»: `commands/{preview,take}`, `offers/decline`, and the words of «Поставить движок»: `install-brief`) are
//! enforced by `RouteAccess`: a reader's POST is refused, and an agent's token opens none of them.

use super::asked::Asked;
use super::weight_endings::WeightEndingRoutes;
use crate::app::App;
use crate::domain::author::Author;
use crate::domain::engine_ids::{EngineIds, InstallBrief, MachinesSeenAt};
use crate::fleet::adapter_assets::AdapterAssets;
use crate::fleet::cell_page::CellPages;
use crate::web::{Exchange, Routes};
use rules::{AppError, Coerce};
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
            ("/api/engine-ids/commands/preview", Self::commands_preview),
            ("/api/engine-ids/commands/take", Self::commands_take),
            ("/api/engine-ids/offers/decline", Self::offers_decline),
            ("/api/engine-ids/install-brief", Self::install_brief),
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
        let at = MachinesSeenAt::new(app.now_whole(), app.paths.host_report_ttl);
        h.ok(&app.admin.read(|doc| EngineIds::list_seen(doc, &app.runners, at))?);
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

    fn commands_preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.read(|doc| EngineIds::commands_preview(doc, &app.runners, &body))?);
        Ok(())
    }

    fn commands_take(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| EngineIds::commands_take(doc, &app.runners, &body))?);
        Ok(())
    }

    fn offers_decline(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| EngineIds::offers_decline(doc, &app.runners, &body))?);
        Ok(())
    }

    /// The words for an agent that installs an engine (#714): they write nothing, and say the caravan at the address the page reached.
    fn install_brief(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let caravan = Self::caravan(h)?;
        h.ok(&app.admin.read(|doc| InstallBrief::answer(doc, &body, &caravan))?);
        Ok(())
    }

    /// The caravan's address as the asking page reached it: its `Host`, over https when the reverse proxy says the browser asked so.
    pub(super) fn caravan(h: &Exchange<'_>) -> Result<String, AppError> {
        let host = h.head().headers.text_of("Host");
        let host = Coerce::strip(&host);
        if host.is_empty() || !host.chars().all(|letter| letter.is_ascii_alphanumeric() || ".-:[]".contains(letter)) {
            return Err(AppError::new("the request names no address of the caravan in its Host"));
        }
        Ok(format!("{}://{host}", if CellPages::over_https(h.head()) { "https" } else { "http" }))
    }
}
