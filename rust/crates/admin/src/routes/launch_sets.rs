//! Launch dictionary and sets: any account reads; administrator writes are enforced by RouteAccess.

use crate::app::App;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::engine_icon::{ByAddress, IconGiven};
use crate::domain::launch_sets::LaunchSets;
use crate::domain::param_entries::ParamEntries;
use crate::domain::param_favorites::ParamFavorites;
use crate::domain::param_groups::ParamGroups;
use crate::web::{Exchange, Routes};
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// Dictionary and set endpoints.
pub struct LaunchSetRoutes;

impl LaunchSetRoutes {
    /// The public API table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/launch-sets", Self::list), ("/api/engine-catalog", Self::engines), ("/api/param-groups", Self::groups)],
        post: &[
            ("/api/launch-sets/put", Self::put),
            ("/api/launch-sets/remove", Self::remove),
            ("/api/param-favorites", Self::favorite),
            ("/api/engine-catalog/put", Self::engine_put),
            ("/api/engine-catalog/remove", Self::engine_remove),
            ("/api/engine-catalog/order", Self::engine_order),
            ("/api/param-groups/put", Self::group_put),
            ("/api/param-groups/remove", Self::group_remove),
            ("/api/param-groups/order", Self::group_order),
        ],
        delete: &[],
    };

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let mut data = app.admin.read(|doc| {
            let mut data = LaunchSets::list(doc, &app.runners)?;
            Coerce::put(&mut data, "ok", json!(true));
            Coerce::put(&mut data, "runners", EngineCatalog::runner_rows(doc, &app.runners));
            Ok::<_, AppError>(data)
        })?;
        let flags = app.admin.change(|doc| {
            let flags: serde_json::Map<String, Value> = crate::store::topology::Topology::of(doc)
                .hosts()
                .iter()
                .filter_map(|(id, host)| host.get("buildFlags").filter(|v| v.is_object()).map(|v| (id.clone(), v.clone())))
                .collect();
            json!(flags)
        });
        Coerce::put(&mut data, "flags", flags);
        h.ok(&data);
        Ok(())
    }

    fn put(app: &App, h: &mut Exchange<'_>, mut body: Value) -> Result<(), AppError> {
        let confirm = body.get("confirm").and_then(Value::as_str).unwrap_or("").to_string();
        if let Some(row) = body.as_object_mut() {
            row.shift_remove("confirm");
        }
        let row = app.admin.saving(|doc| LaunchSets::put(doc, &app.runners, body, &confirm, &app.stamp()))?;
        h.ok(&json!({"ok": true, "set": row}));
        Ok(())
    }

    fn remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let id = ParamEntries::at(&body, "id").as_str().ok_or_else(|| AppError::new("id required"))?;
        app.admin.saving(|doc| LaunchSets::remove(doc, id))?;
        h.ok(&json!({"ok": true}));
        Ok(())
    }

    fn favorite(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let id = body.get("id").and_then(Value::as_str).ok_or_else(|| AppError::new("id required"))?;
        let starred = body.get("starred").and_then(Value::as_bool).ok_or_else(|| AppError::new("starred must be a boolean"))?;
        let favorites = app.admin.saving(|doc| ParamFavorites::set(doc, &app.runners, id, starred))?;
        h.ok(&json!({"ok": true, "paramFavorites": favorites}));
        Ok(())
    }

    fn engines(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&app.admin.read(|doc| EngineCatalog::list(doc, &app.runners))?);
        Ok(())
    }

    fn engine_put(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        // The icon is read, fetched and made to size here, outside the lock of the state (#723): one slow or dead address would
        // otherwise hold up every reading and writing of the state on the whole controller — the board, the scouts' reports, the
        // saving — for as long as it takes to answer.
        let icon = IconGiven::of(&body, &app.http, app.clock.as_ref(), ByAddress::Editor)?;
        h.ok(&app.admin.saving(|doc| EngineCatalog::put(doc, &app.runners, &body, icon))?);
        Ok(())
    }

    fn engine_remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let id = body.get("id").and_then(Value::as_str).ok_or_else(|| AppError::new("engine id required"))?;
        h.ok(&app.admin.saving(|doc| EngineCatalog::remove(doc, &app.runners, id))?);
        Ok(())
    }

    fn engine_order(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| EngineCatalog::order(doc, &app.runners, ParamEntries::at(&body, "order")))?);
        Ok(())
    }

    fn groups(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&app.admin.read(ParamGroups::answer)?);
        Ok(())
    }

    fn group_put(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| ParamGroups::put(doc, &body))?);
        Ok(())
    }

    fn group_remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let id = body.get("id").and_then(Value::as_str).ok_or_else(|| AppError::new("group id required"))?;
        h.ok(&app.admin.saving(|doc| ParamGroups::remove(doc, id))?);
        Ok(())
    }

    fn group_order(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| ParamGroups::order(doc, ParamEntries::at(&body, "order")))?);
        Ok(())
    }
}
