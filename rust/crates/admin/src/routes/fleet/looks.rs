//! The doors of what the board asks a machine before its last question (`ModelCache`'s looks): nothing on the machine changes by them.

use super::FleetRoutes;
use crate::app::App;
use crate::fleet::model_cache::ModelCache;
use crate::routes::asked::Asked;
use crate::web::Exchange;
use rules::AppError;

impl FleetRoutes {
    pub(super) fn cache_library(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&ModelCache::of(app).look_at_library(&Asked::word(h, "hostId"), &Asked::word(h, "path"))?);
        Ok(())
    }

    pub(super) fn cache_work_pair(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&ModelCache::of(app).pair_of_quant(&Asked::word(h, "hostId"), &Asked::word(h, "name"))?);
        Ok(())
    }
}
