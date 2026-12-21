//! The on-demand groups (issue #301, epic #299): any account reads them; an administrator makes, changes and deletes one, switches it on
//! or off (#333), marks a machine's card for it (#317), and adds an assembly to it or takes one out (`RouteAccess`: a POST is the
//! admin's).

use super::asked::Asked;
use crate::app::App;
use crate::common::verdict::Verdict;
use crate::fleet::on_demand::OnDemandGroups;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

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
            ("/api/on-demand/group/transfer", Self::transfer),
        ],
        delete: &[],
    };

    fn list(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let groups = OnDemandGroups::of(app);
        let host = Asked::word(h, "hostId");
        let list = if Asked::word(h, "transfers") == "1" { groups.list_with_transfers(&host)? } else { groups.list(&host)? };
        h.ok(&list);
        Ok(())
    }

    fn transfer(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let result = OnDemandGroups::of(app).transfer(&body);
        match &result {
            Ok(answer) => h.ok(answer),
            Err(error) => {
                let mut refusal = Verdict::of(&result);
                refusal.remove("may");
                refusal.insert("ok".into(), json!(false));
                refusal.insert("committed".into(), json!(false));
                h.send_json(&Value::Object(refusal), error.status);
            }
        }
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
