//! The on-demand groups (issue #301, epic #299): any account reads them; an administrator makes, changes and deletes one, switches it on
//! or off (#333), marks a machine's card for it (#317), and adds an assembly to it or takes one out (`RouteAccess`: a POST is the
//! admin's).

use super::asked::Asked;
use crate::app::App;
use crate::fleet::on_demand::OnDemandGroups;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::Value;

/// The routes.
pub struct OnDemandRoutes;

impl OnDemandRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/on-demand/groups", Self::list)],
        post: &[
            ("/api/on-demand/group/create", Self::create),
            ("/api/on-demand/group/change", Self::change),
            ("/api/on-demand/group/delete", Self::delete),
            ("/api/on-demand/group/switch", Self::switch),
            ("/api/on-demand/card", Self::card),
            ("/api/on-demand/group/add", Self::add),
            ("/api/on-demand/group/remove", Self::remove),
        ],
        delete: &[],
    };

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&OnDemandGroups::of(app).list(&Asked::word(h, "hostId"))?);
        Ok(())
    }

    fn create(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&OnDemandGroups::of(app).create(&body)?);
        Ok(())
    }

    fn change(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&OnDemandGroups::of(app).change(&body)?);
        Ok(())
    }

    fn delete(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&OnDemandGroups::of(app).delete(&body)?);
        Ok(())
    }

    fn switch(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&OnDemandGroups::of(app).switch(&body)?);
        Ok(())
    }

    fn card(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&OnDemandGroups::of(app).mark(&body)?);
        Ok(())
    }

    fn add(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&OnDemandGroups::of(app).add(&body)?);
        Ok(())
    }

    fn remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&OnDemandGroups::of(app).remove(&body)?);
        Ok(())
    }
}
