//! The engines a machine installs from their packages (#222): install, follow, remove, and what every machine has installed; the trial
//! of an installed version and its job (#223); the version a machine's assemblies start on (#306); and the engines added to the caravan
//! (#224): one added — an engine of the catalog by its id, or a package by link —, one taken out, the licence of another version agreed
//! to (#306); a repository looked at by a machine's scout, a package checked, what an engine's package says. A write is an admin's: a
//! viewer reads (`RouteAccess`). Who added an engine and agreed to a licence is the session's account, never a word of the body. The
//! packages agents asked to install that the caravan did not trust yet, and an administrator's word on each (#296).

use super::asked::Asked;
use crate::app::App;
use crate::domain::author::Author;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_icon::{ByAddress, IconGiven};
use crate::domain::engine_standing::EngineStanding;
use crate::domain::engine_trust::EngineTrust;
use crate::fleet::engine_installs::EngineInstalls;
use crate::fleet::engine_looks::EngineLooks;
use crate::fleet::engine_trials::EngineTrialRuns;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// The routes.
pub struct EngineInstallRoutes;

impl EngineInstallRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[
            ("/api/engines/install-status", Self::status),
            ("/api/engines/trial-status", Self::trial_status),
            ("/api/engines/installed", Self::installed),
            ("/api/engines/package", Self::package),
            ("/api/engines/trust-requests", Self::trust_requests),
            ("/api/engines/status", Self::standing),
        ],
        post: &[
            ("/api/engines/install", Self::install),
            ("/api/engines/trial", Self::trial),
            ("/api/engines/uninstall", Self::uninstall),
            ("/api/engines/add", Self::add),
            ("/api/engines/consent", Self::consent),
            ("/api/engines/remove", Self::remove),
            ("/api/engines/inspect", Self::inspect),
            ("/api/engines/check", Self::check),
            ("/api/engines/trust-requests/decide", Self::decide),
        ],
        delete: &[],
    };

    fn status(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&EngineInstalls::of(app).status(&Asked::word(h, "hostId"), &Asked::word(h, "since"))?);
        Ok(())
    }

    /// `{hostId, engine, version}`: the trial of an installed version on its machine (#223).
    fn trial(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&EngineTrialRuns::of(app).start(&body)?);
        Ok(())
    }

    fn trial_status(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&EngineTrialRuns::of(app).status(&Asked::word(h, "hostId"), &Asked::word(h, "since"))?);
        Ok(())
    }

    fn installed(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&EngineInstalls::of(app).installed()?);
        Ok(())
    }

    /// The install is recorded as the session's account's (#390).
    fn install(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let session = app.session_of(h)?.ok_or_else(|| AppError::with_status("authentication required", 401))?;
        h.ok(&EngineInstalls::of(app).install(&body, &Author::Operator(&session.user), None)?);
        Ok(())
    }

    fn uninstall(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&EngineInstalls::of(app).uninstall(&body)?);
        Ok(())
    }

    /// `{engine | toml, link?, license?}`: an engine added to the caravan by the session's account, its licence agreed to as it was shown.
    /// An icon by address is refused here (#723): the same form of value two writings read, and the owner said the address way is the
    /// engine's editor alone.
    fn add(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let session = app.session_of(h)?.ok_or_else(|| AppError::with_status("authentication required", 401))?;
        EngineLooks::of(app).verify_file(&body)?;
        let icon = IconGiven::of(&body, &app.http, app.clock.as_ref(), ByAddress::Adding)?;
        let now = app.now_whole();
        h.ok(&app.admin.saving(|doc| EngineAdds::add(doc, &app.runners, &body, &session.user, now, icon))?);
        Ok(())
    }

    /// `{engine, version, spdx?}`: the licence of an added engine at another version agreed to by the session's account.
    fn consent(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let session = app.session_of(h)?.ok_or_else(|| AppError::with_status("authentication required", 401))?;
        let now = app.now_whole();
        h.ok(&app.admin.saving(|doc| EngineAdds::agree(doc, &app.runners, &body, &session.user, now))?);
        Ok(())
    }

    /// `{engine}`: an engine taken out of the caravan, once no machine has a version of it.
    fn remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&app.admin.saving(|doc| EngineAdds::remove(doc, &body))?);
        Ok(())
    }

    /// `{hostId, url, tag?}`: a repository looked at by a machine's scout, and what the caravan makes of it.
    fn inspect(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&EngineLooks::of(app).inspect(&body)?);
        Ok(())
    }

    /// `{toml, link}`: a package as the person edited it, held as an add would hold it.
    fn check(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&EngineLooks::of(app).check(&body)?);
        Ok(())
    }

    /// `hostId`, `engine`: how the engine stands on the machine (#390), the answer an agent's `engine_status` reads (`EngineStanding`),
    /// every binding shown: a session reads the whole dictionary.
    fn standing(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let (host, engine) = (Asked::word(h, "hostId"), Asked::word(h, "engine"));
        if host.is_empty() || engine.is_empty() {
            return Err(AppError::new("hostId and engine are required"));
        }
        let figures = (app.now_whole(), app.paths.host_report_ttl);
        h.ok(&app.admin.read(|doc| EngineStanding::read(doc, &app.runners, (&host, &engine), figures, |_| true))?);
        Ok(())
    }

    /// The packages agents asked to install that the caravan did not trust yet (#296), the newest first: each with its exact text, its
    /// link, the lines its install runs, who asked and for which machine, and how an administrator decided.
    fn trust_requests(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let requests = app.admin.read(EngineTrust::list)?;
        h.ok(&json!({"ok": true, "requests": requests}));
        Ok(())
    }

    /// `{id, decision, license?, why?}`: the session's account approves a package an agent asked for — added as an add adds it, its licence
    /// agreed to as `license` says it was shown — or refuses it.
    fn decide(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let session = app.session_of(h)?.ok_or_else(|| AppError::with_status("authentication required", 401))?;
        let now = app.now_whole();
        h.ok(&app.admin.saving(|doc| EngineTrust::decide(doc, &app.runners, &body, &session.user, now))?);
        Ok(())
    }

    /// `engine`: what the package of an engine says, for the page that adds it or installs it.
    fn package(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&EngineLooks::of(app).package(&Asked::word(h, "engine"))?);
        Ok(())
    }
}
