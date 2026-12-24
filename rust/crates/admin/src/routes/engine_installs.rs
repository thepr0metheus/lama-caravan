//! The engines on this controller's machines (#222): what every machine has installed; the trial of an installed version and its job
//! (#223); and an engine of the catalog added to the caravan (#224), its licence agreed to as it was shown. The caravan installs no version
//! itself since #715: an agent does, by the words of the window «Install an engine» (#714); a version is removed with its engine IDs, by
//! `/api/engine-moves/remove` (#760). A write is an admin's: a viewer reads (`RouteAccess`). Who added an engine and agreed to a licence is
//! the session's account, never a word of the body.

use super::asked::Asked;
use crate::app::App;
use crate::domain::engine_adds::EngineAdds;
use crate::fleet::engine_installs::EngineInstalls;
use crate::fleet::engine_trials::EngineTrialRuns;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::Value;

/// The routes.
pub struct EngineInstallRoutes;

impl EngineInstallRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/engines/trial-status", Self::trial_status), ("/api/engines/installed", Self::installed)],
        post: &[("/api/engines/trial", Self::trial), ("/api/engines/add", Self::add)],
        delete: &[],
    };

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

    /// `{engine, license?}`: an engine of the catalog added to the caravan by the session's account, its licence agreed to as it was shown.
    fn add(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let session = app.session_of(h)?.ok_or_else(|| AppError::with_status("authentication required", 401))?;
        let now = app.now_whole();
        h.ok(&app.admin.saving(|doc| EngineAdds::add(doc, &app.runners, &body, &session.user, now))?);
        Ok(())
    }
}
