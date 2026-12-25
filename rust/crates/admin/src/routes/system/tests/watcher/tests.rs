//! The watcher over the switches (#768): what it installs with nobody asked, and that no machine waits for another.

use super::*;
use crate::fleet::gpu_driver::DriverWatch;

/// The rule is one for every machine: a newer version of the series it has. A new series, a machine with no driver, one whose switch says to look only and one
/// whose switches are off get nothing by themselves.
#[test]
fn a_newer_version_of_the_same_series_is_installed_and_nothing_else() {
    let stand = DriverStand::new("driver-watch");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    let mut newest = Says::whole();
    newest.facts["installed"] = json!([Says::row("nvidia-driver-700-open", "700.20.02-0ubuntu1")]);
    let bravo = Scout::at(&stand, "Bravo", newest);
    let mut bare = Says { boot: Value::Null, ..Says::whole() };
    bare.facts["installed"] = json!([]);
    bare.facts["running"] = json!("");
    let charlie = Scout::at(&stand, "Charlie", bare);
    let delta = Scout::at(&stand, "Delta", Says::whole());
    let echo = Scout::at(&stand, "Echo", Says::whole());
    for id in ["alpha", "bravo", "charlie"] {
        stand.switch(id, true, true);
    }
    stand.switch("delta", true, false);
    DriverWatch::of(&stand.app).pass();
    assert_eq!(alpha.installs(), ["nvidia-driver-700-open"], "of the two offers, the one of its series");
    let version = json!({"package": "nvidia-driver-700-open", "version": "700.20.02-0ubuntu1", "at": 1_000_000});
    assert_eq!(
        stand.switches("alpha"),
        json!({"check": true, "install": true, "lastCheckAt": 1_000_000, "lastInstall": version})
    );
    for (scout, id) in [(&bravo, "bravo"), (&charlie, "charlie"), (&delta, "delta")] {
        assert_eq!((scout.installs(), scout.looks()), (Vec::new(), 1), "negative: {id} was looked at, and left as it is");
        let auto = stand.switches(id);
        assert_eq!((&auto["lastCheckAt"], &auto["lastInstall"]), (&json!(1_000_000), &Value::Null), "{id}");
    }
    assert_eq!(echo.stand_in.targets(), Vec::<String>::new(), "negative: a machine whose switches are off is not asked");
    alpha.say(|says| says.installed("nvidia-driver-700-open"));
    DriverWatch::of(&stand.app).pass();
    assert_eq!(alpha.installs().len(), 1, "it has that version now");
}

/// The controller's own machine goes by the same rule: before #768 the newest series was put on it.
#[test]
fn the_controller_s_own_machine_goes_by_the_same_rule() {
    let stand = DriverStand::new("driver-watch-own");
    let home = Scout::at(&stand, "Home", Says { hostname: stand.app.hostname(), ..Says::whole() });
    stand.switch("home", true, true);
    DriverWatch::of(&stand.app).pass();
    assert_eq!(home.installs(), ["nvidia-driver-700-open"]);
    assert_eq!(stand.kept()["lastInstall"]["version"], "700.20.02-0ubuntu1");
    assert_eq!(stand.kept().get("hosts"), None);
}

/// One machine reads its packages without end and another is off. The third is looked at meanwhile, and has its driver before either is given up.
#[test]
fn a_machine_that_is_slow_or_off_holds_up_no_other() {
    let stand = DriverStand::new("driver-watch-slow");
    let slow = Scout::at(&stand, "Slow", Says::whole());
    drop(Scout::at(&stand, "Offone", Says::whole()));
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    for id in ["slow", "offone", "alpha"] {
        stand.switch(id, true, true);
    }
    std::thread::scope(|scope| {
        let held = slow.hold.lock().unwrap();
        scope.spawn(|| DriverWatch::of(&stand.app).pass());
        for _ in 0..4_000 {
            if !alpha.installs().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let meanwhile = alpha.installs().len();
        assert_eq!(stand.switches("slow")["lastCheckAt"], 0, "it was not looked at to the end yet");
        drop(held);
        assert_eq!(meanwhile, 1, "the third machine waited for the slow one");
    });
    assert_eq!(stand.switches("slow")["lastCheckAt"], 1_000_000);
    assert_eq!(stand.switches("offone")["lastCheckAt"], 0, "a machine that was not looked at is not said to be");
}
