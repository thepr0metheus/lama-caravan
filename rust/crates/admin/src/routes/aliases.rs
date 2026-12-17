//! `/params` alias endpoints (`/api/aliases*`, issue #648 step 2): any signed-in account reads `GET /api/aliases`; administrator writes
//! (`preview`, `put`, `move`, `remove`) are enforced by `RouteAccess`. `basis` writes nothing: the build form asks it, as any account that
//! may save a build (#650).

use crate::app::App;
use crate::domain::aliases::Aliases;
use crate::domain::build_fields::BuildFields;
use crate::fleet::launch_lines::LaunchLines;
use crate::models::part_index::PartIndex;
use crate::web::{Exchange, Routes};
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// Alias HTTP routes.
pub struct AliasRoutes;

impl AliasRoutes {
    /// Route table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/aliases", Self::list), ("/api/aliases/lines", Self::lines)],
        post: &[
            ("/api/aliases/preview", Self::preview),
            ("/api/aliases/put", Self::put),
            ("/api/aliases/move", Self::move_alias),
            ("/api/aliases/remove", Self::remove),
            ("/api/aliases/role/preview", Self::role_preview),
            ("/api/aliases/role", Self::role),
            ("/api/aliases/ready", Self::ready),
            ("/api/aliases/basis", Self::basis),
        ],
        delete: &[],
    };

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&app.admin.read(|doc| Aliases::list(doc, &app.runners))?);
        Ok(())
    }

    /// Each build's line of before beside its line from alias commands, and their differences (#650): read only, for an administrator,
    /// as a line may carry a key. `cell` names one build: the build form of a build still on its fields reads its row (#651 step 5).
    fn lines(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let cell = h.parsed.param("cell");
        h.ok(&LaunchLines::of(app).report_on(cell.as_deref())?);
        Ok(())
    }

    /// What a save of build `config` with `values` on engine ID `engineId` would keep it on, `{basis: "fields" | "values"}`, written
    /// nowhere (#650, #651 step 5): the build form's trial of an engine ID promises the line of its commands only for `values`. The save's
    /// own decision (`LaunchLines::tried`).
    fn basis(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        // absent-ok: what is no object is an empty config, as the preview of a line reads it.
        let fields = body.get("config").filter(|config| config.is_object()).map(Coerce::fields).unwrap_or_default();
        let config = BuildFields::of_map(fields);
        let engine_id = Coerce::text(body.get("engineId"));
        h.ok(&json!({"basis": LaunchLines::of(app).basis(&config, &engine_id, body.get("values"))?}));
        Ok(())
    }

    fn preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let (mut answer, part) = app.admin.read(|doc| Aliases::draft_preview(doc, &app.runners, &body))?;
        if let Some(path) = body.get("modelPath")
            && answer.get("ok") == Some(&Value::Bool(true))
        {
            let part = part.ok_or_else(|| AppError::new("modelPath requires part"))?;
            let rel = path.as_str().ok_or_else(|| AppError::new("modelPath must be text"))?;
            Coerce::put(&mut answer, "partSize", PartIndex::measure(app, rel, &part)?);
        }
        h.ok(&answer);
        Ok(())
    }

    fn put(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &body))?);
        Ok(())
    }

    fn move_alias(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| Aliases::move_alias(doc, &app.runners, &body))?);
        Ok(())
    }

    fn remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| Aliases::remove(doc, &app.runners, &body))?);
        Ok(())
    }

    fn role_preview(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.read(|doc| Aliases::role_preview(doc, &app.runners, &body))?);
        Ok(())
    }

    fn role(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| Aliases::transfer_role(doc, &app.runners, &body))?);
        Ok(())
    }

    fn ready(app: &App, h: &mut Exchange<'_>, _body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| Aliases::ready(doc, &app.runners, &app.alias_ids))?);
        Ok(())
    }
}
