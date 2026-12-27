//! The watcher of the drivers: every six hours it looks at each machine whose switch says so, and installs a newer version of the driver it has where the
//! second switch says so too (`DriverSwitches`).

use super::machine::{BegunInstall, InstallStands, MachineDriver, StandingOffer};
use super::offers::DriverOffers;
use super::switches::DriverSwitches;
use crate::app::App;
use crate::fleet::scout::ScoutCall;
use plumbing::{Log, Ticking};
use rules::{AppError, Coerce};
use std::sync::Arc;
use std::time::Duration;

/// The watcher of one controller.
pub struct DriverWatch<'app> {
    app: &'app App,
}

impl<'app> DriverWatch<'app> {
    const INTERVAL_DEFAULT: i64 = 6 * 3600;
    /// Between two questions about an install that runs.
    const INSTALL_REST: Duration = Duration::from_secs(10);
    /// How long the end of an install is waited for, in seconds: one that builds its kernel module takes minutes.
    const INSTALL_MOST: f64 = 3600.0;
    /// How long a machine is asked for an install whose answer was lost, in seconds: its scout reads the packages before it begins, a minute and a half by its
    /// tools' own limits.
    const ANSWER_MOST: f64 = 120.0;

    /// The watcher of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn interval(&self) -> i64 {
        // absent-ok: `int(os.environ.get(name) or 6 * 3600)`: the variable says nothing, or nothing a number.
        self.app
            .env
            .get("LLAMA_DRIVER_WATCH_SECONDS")
            .and_then(|said| Coerce::strip(said).parse().ok())
            .filter(|seconds| *seconds != 0)
            .unwrap_or(Self::INTERVAL_DEFAULT)
    }

    /// One pass: every machine on a thread of its own, so that one that is off or slow holds up no other. A machine that was not looked at keeps the time of
    /// its last look, and is asked again at the next pass. An install the pass began is followed to its end, and the next pass comes an interval after that.
    pub fn pass(&self) {
        std::thread::scope(|scope| {
            for host_id in DriverSwitches::watched(self.app) {
                scope.spawn(move || {
                    Ticking::once("gpu-driver-watch", || match self.look_at(&host_id) {
                        Ok(None) => {}
                        Ok(Some(what)) => Log::line(&format!("[gpu-driver] {host_id}: {what} is installed")),
                        Err(error) if ScoutCall::wrong_machine(&error) => {}
                        Err(error) => Log::line(&format!("[gpu-driver] {}", error.message)),
                    });
                });
            }
        });
    }

    /// One machine looked at: the driver it installed for it, if any. Only a newer version of the series it has is installed with nobody asked. A new series,
    /// a machine with no driver and one whose series is not known wait for a person (`DriverOffers::SAME`). An install is the machine's last one once the
    /// machine says it has the package: one that was begun may fail.
    fn look_at(&self, host_id: &str) -> Result<Option<String>, AppError> {
        let driver = MachineDriver::of(self.app, host_id)?;
        let look = driver.status(true)?;
        let switches = driver.switches();
        switches.checked(self.app.now_whole());
        let offers = Coerce::list(look.get("offers"));
        let same = offers.iter().find(|offer| Coerce::text(offer.get("kind")) == DriverOffers::SAME);
        let Some(offer) = same.filter(|_| switches.installs()) else {
            return Ok(None);
        };
        let (package, version) = (Coerce::text(offer.get("package")), Coerce::text(offer.get("version")));
        let standing = driver.offered(&package, &version)?;
        // That took one more look at the machine, a second long, and on a slow one most of a minute: a person may have turned the switch off meanwhile.
        if !switches.installs() {
            return Ok(None);
        }
        let begun = self.begun(host_id, standing)?;
        Log::line(&format!("[gpu-driver] {host_id}: {package} {version} installs, by the machine's own switch"));
        let version = self.end_of(host_id, &begun)?;
        switches.installed(&package, &version, self.app.now_whole());
        Ok(Some(format!("{package} {version}")))
    }

    /// The install of `standing`, begun. Its answer may be lost and the install run all the same: the machine is asked for it then, and never to install once
    /// more. `standing` is held as long, so a press that comes meanwhile begins no other install, which nobody could tell from this one.
    fn begun(&self, host_id: &str, standing: StandingOffer<'_, '_>) -> Result<BegunInstall, AppError> {
        let lost = match standing.install() {
            Err(refused) if MachineDriver::is_unconfirmed(&refused) => refused,
            said => return said,
        };
        let clock = &self.app.clock;
        let until = clock.monotonic() + Self::ANSWER_MOST;
        while clock.monotonic() < until {
            if let Ok(Some(begun)) = MachineDriver::of(self.app, host_id)?.begun(&standing) {
                return Ok(begun);
            }
            clock.sleep(Self::INSTALL_REST);
        }
        Err(lost)
    }

    /// The version machine `host_id` has once the install `begun` is over. A machine that does not answer for a while may still install, so that is no end, and
    /// neither is a scout that started anew and remembers none, nor another machine that answers at the address: what that one says is not taken (`ScoutCall`).
    /// The machine is looked up each time: one that left the caravan is asked no more, and one that reported a new address is asked there.
    fn end_of(&self, host_id: &str, begun: &BegunInstall) -> Result<String, AppError> {
        let clock = &self.app.clock;
        let until = clock.monotonic() + Self::INSTALL_MOST;
        while clock.monotonic() < until {
            match MachineDriver::of(self.app, host_id)?.how(begun) {
                Ok(InstallStands::Done(version)) => return Ok(version),
                Ok(InstallStands::Failed(why)) => return Err(AppError::new(format!("{host_id}: the install {why}"))),
                Ok(InstallStands::Runs | InstallStands::Unknown) | Err(_) => clock.sleep(Self::INSTALL_REST),
            }
        }
        Err(AppError::new(format!("{host_id}: the end of the install was not heard in an hour")))
    }

    /// Seconds to the first pass after a start: the time since the last look counts across restarts, or a controller redeployed daily would never look. Of
    /// several machines the one whose turn comes first decides.
    fn first_wait(&self) -> i64 {
        let (interval, now) = (self.interval(), self.app.now_whole());
        let left = |host_id: &String| {
            // absent-ok: a look never made is no reason to hurry: 0 is that.
            match Coerce::i64_or_zero(DriverSwitches::of(self.app, host_id).said().get("lastCheckAt")) {
                0 => interval,
                last => (interval - (now - last)).clamp(0, interval),
            }
        };
        DriverSwitches::watched(self.app).iter().map(left).min().unwrap_or(interval)
    }

    /// The watcher's thread.
    pub fn start_thread(app: &Arc<App>) -> std::io::Result<()> {
        let app = Arc::clone(app);
        std::thread::Builder::new().name("gpu-driver-watch".to_string()).spawn(move || {
            let watch = DriverWatch::of(&app);
            let mut wait = watch.first_wait();
            loop {
                if wait > 0 {
                    std::thread::sleep(Duration::from_secs(wait.unsigned_abs()));
                }
                Ticking::once("gpu-driver-watch", || watch.pass());
                wait = watch.interval();
            }
        })?;
        Ok(())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{HandClock, TestApp, TestFolder};
    use serde_json::{Value, json};

    /// Six hours count from the last look, across a restart too; of several machines the one whose turn comes first is not kept waiting for the rest.
    #[test]
    fn the_first_look_after_a_start_counts_from_the_last_one() {
        let folder = TestFolder::new("driver-watch-wait");
        let (now, hour) = (1_000_000, 3_600);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000_000));
        let wait_with = |hosts: Value| {
            app.admin.saving(|doc| drop(doc.insert("gpuDriverAuto".to_string(), json!({"hosts": hosts}))));
            DriverWatch::of(&app).first_wait()
        };
        let row = |check: bool, last: i64| json!({"check": check, "lastCheckAt": last});
        assert_eq!(wait_with(json!({})), 6 * hour, "nobody to look at");
        assert_eq!(wait_with(json!({"a": row(true, 0)})), 6 * hour, "never looked at is no hurry");
        assert_eq!(wait_with(json!({"a": row(true, now - hour)})), 5 * hour);
        assert_eq!(wait_with(json!({"a": row(true, now - hour), "b": row(true, now - 4 * hour)})), 2 * hour);
        assert_eq!(
            wait_with(json!({"a": row(true, now - hour), "b": row(false, now - 4 * hour)})),
            5 * hour,
            "negative: b is off"
        );
        assert_eq!(wait_with(json!({"a": row(true, now - 9 * hour)})), 0, "its turn has passed");
        assert_eq!(wait_with(json!({"a": row(true, now + hour)})), 6 * hour, "a clock that went back");
    }
}
