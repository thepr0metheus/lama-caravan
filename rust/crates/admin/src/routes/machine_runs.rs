//! The runs of a machine's assemblies in the last day (issue #737): the strip under a card's name. Any account reads them, as it reads the
//! board: they say nothing the board did not show while they went on.

use super::asked::Asked;
use crate::app::App;
use crate::fleet::machine_runs::MachineRuns;
use crate::web::{Exchange, Routes};
use rules::AppError;

/// The routes.
pub struct MachineRunRoutes;

impl MachineRunRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes { get: &[("/api/machine-runs", Self::day)], post: &[], delete: &[] };

    fn day(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let day = MachineRuns::of(app, app.now_whole()).day(&Asked::word(h, "hostId"))?;
        h.ok(&day);
        Ok(())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use crate::fleet::reports::FleetReads;
    use crate::routes::AllRoutes;
    use crate::tests::{HandClock, TestApp, TestFolder};
    use crate::web::server::ServedOnce;
    use serde_json::{Value, json};

    #[test]
    fn whoever_reads_the_board_reads_the_day_and_nobody_else() {
        let folder = TestFolder::new("machine-runs-route");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        app.auth.create_user("observer", "a test password", "viewer", 1_000).unwrap();
        FleetReads::of(&app).record(&json!({"host": {"id": "box", "name": "Box"}}), false).unwrap();
        let routes = AllRoutes::table().unwrap();
        let asked = |cookie: &str, query: &str| {
            let request =
                format!("GET /api/machine-runs{query} HTTP/1.1\r\nHost: board\r\nCookie: {cookie}\r\nConnection: close\r\n\r\n");
            let answer = ServedOnce::answer(&app, &routes, &request).unwrap();
            let (head, body) = answer.split_once("\r\n\r\n").unwrap();
            let status: u16 = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
            (status, serde_json::from_str::<Value>(body).unwrap())
        };
        for account in [1, 2] {
            let cookie = format!("caravan_session={}", app.auth.create_session(account, "local", "test", 1_000).unwrap());
            let (status, day) = asked(&cookie, "?hostId=box");
            assert_eq!(
                (status, &day["ok"], &day["runs"], &day["since"]),
                (200, &json!(true), &json!([]), &json!(1_000)),
                "{day}"
            );
            assert_eq!(asked(&cookie, "").0, 400, "no machine is named");
            assert_eq!(asked(&cookie, "?hostId=far").0, 404, "a machine nobody heard");
        }
        assert_eq!(asked("caravan_session=none", "?hostId=box").0, 401, "negative: no session, no day");
    }
}
