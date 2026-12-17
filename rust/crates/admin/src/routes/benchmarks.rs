//! The benchmarks page's routes: the page's whole answer, its sources' state, and the refresh
//! that starts the reads. The answer itself never waits on the network — it says what is kept.

use crate::app::App;
use crate::benchmarks::page::BenchPage;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::Value;

/// The routes.
pub struct BenchRoutes;

impl BenchRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/benchmarks/page", Self::page), ("/api/benchmarks/page/status", Self::status)],
        post: &[("/api/benchmarks/page/refresh", Self::refresh)],
        delete: &[],
    };

    fn page(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&BenchPage::of(app).answer());
        Ok(())
    }

    fn status(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        h.ok(&BenchPage::of(app).status());
        Ok(())
    }

    fn refresh(app: &App, h: &mut Exchange<'_>, _body: Value) -> Result<(), AppError> {
        h.ok(&BenchPage::of(app).refresh());
        Ok(())
    }
}
