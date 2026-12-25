//! The watcher over the switches (#768): what it installs with nobody asked, and that no machine waits for another.

use super::*;

/// The rule is one for every machine: a newer version of the series it has. A new series, a machine with no driver, one whose switch says to look only and one
/// whose switches are off get nothing by themselves.
#[test]
fn a_newer_version_of_the_same_series_is_installed_and_nothing_else() {
    let stand = DriverStand::new("driver-watch");
    let alpha = Scout::at(&stand, "Alpha", Says { ends_after: Some(0), ..Says::whole() });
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
    DriverWatch::of(&stand.app).pass();
    assert_eq!(alpha.installs().len(), 1, "it has that version now");
}

/// The controller's own machine goes by the same rule: before #768 the newest series was put on it.
#[test]
fn the_controller_s_own_machine_goes_by_the_same_rule() {
    let stand = DriverStand::new("driver-watch-own");
    let home = Scout::at(&stand, "Home", Says { hostname: stand.app.hostname(), ends_after: Some(0), ..Says::whole() });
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
    let alpha = Scout::at(&stand, "Alpha", Says { ends_after: Some(0), ..Says::whole() });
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

/// Before an install the machine is looked at once more. A person who turns the switch off while that look lasts is heard: nothing is installed.
#[test]
fn a_switch_turned_off_during_the_look_before_an_install_is_heard() {
    let stand = DriverStand::new("driver-watch-off");
    let alpha = Scout::at(&stand, "Alpha", Says { held_from: 2, ..Says::whole() });
    stand.switch("alpha", true, true);
    std::thread::scope(|scope| {
        let held = alpha.hold.lock().unwrap();
        scope.spawn(|| DriverWatch::of(&stand.app).pass());
        alpha.wait_for_looks(2);
        stand.switch("alpha", true, false);
        drop(held);
    });
    assert_eq!(alpha.installs(), Vec::<String>::new());
    assert_eq!(stand.switches("alpha"), json!({"check": true, "install": false, "lastCheckAt": 1_000_000, "lastInstall": null}));
}

/// The last install is one that is over. The machine installs for half a minute: it is asked until it says it has the package, and that moment is kept.
#[test]
fn the_last_install_is_kept_when_the_machine_says_it_has_it() {
    let stand = DriverStand::new("driver-watch-over");
    let alpha = Scout::at(&stand, "Alpha", Says { ends_after: Some(3), ..Says::whole() });
    stand.switch("alpha", true, true);
    DriverWatch::of(&stand.app).pass();
    assert_eq!(alpha.installs(), ["nvidia-driver-700-open"]);
    let last = json!({"package": "nvidia-driver-700-open", "version": "700.20.02-0ubuntu1", "at": 1_000_030});
    assert_eq!(stand.switches("alpha")["lastInstall"], last);
}

/// An install that was begun and brought nothing is no last install: the one of before stays. Its code is no word to go by alone, and an install a person began
/// right after it is not the watcher's.
#[test]
fn an_install_that_brought_nothing_is_no_last_install() {
    let ends = [("failed", Ends::Badly(100)), ("nothing", Ends::Badly(0)), ("replaced", Ends::Replaced)];
    for (name, ends) in ends {
        let stand = DriverStand::new(&format!("driver-watch-{name}"));
        let before = json!({"package": "nvidia-driver-700-open", "version": "700.10.01-0ubuntu1", "at": 900_000});
        let kept = json!({"hosts": {"alpha": {"check": true, "install": true, "lastInstall": before}}});
        stand.app.admin.saving(|doc| drop(doc.insert("gpuDriverAuto".to_string(), kept)));
        let alpha = Scout::at(&stand, "Alpha", Says { ends_after: Some(1), ends, ..Says::whole() });
        DriverWatch::of(&stand.app).pass();
        assert_eq!(alpha.installs(), ["nvidia-driver-700-open"], "{name}");
        assert_eq!(stand.switches("alpha")["lastInstall"], before, "{name}");
        assert_eq!(stand.app.now_whole(), 1_000_010, "{name}: it was heard at the second question");
    }
}

/// A machine that installs may not answer for a while, and its scout may start anew and remember no install. Neither is the end, and neither is a failure:
/// the machine has the package.
#[test]
fn an_install_is_followed_over_a_silence_and_a_scout_that_started_anew() {
    let stand = DriverStand::new("driver-watch-silence");
    let says = Says { silent: 2, ends_after: Some(1), ends: Ends::Forgotten, ..Says::whole() };
    let _alpha = Scout::at(&stand, "Alpha", says);
    stand.switch("alpha", true, true);
    DriverWatch::of(&stand.app).pass();
    let last = json!({"package": "nvidia-driver-700-open", "version": "700.20.02-0ubuntu1", "at": 1_000_030});
    assert_eq!(stand.switches("alpha")["lastInstall"], last);
}

/// The next pass waits for the end of an install, so an end nobody hears is not waited for without a limit.
#[test]
fn an_install_whose_end_is_not_heard_is_left_after_an_hour() {
    let stand = DriverStand::new("driver-watch-endless");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    stand.switch("alpha", true, true);
    DriverWatch::of(&stand.app).pass();
    assert_eq!((alpha.installs().len(), &stand.switches("alpha")["lastInstall"]), (1, &Value::Null));
    assert_eq!(stand.app.now_whole(), 1_003_600);
}

/// A different scout answering the last look is a refusal, not a silence to wait out.
#[test]
fn a_different_machine_cannot_confirm_an_install_or_keep_the_watcher_waiting() {
    let stand = DriverStand::new("driver-watch-other");
    let alpha = Scout::at(&stand, "Alpha", Says { held_from: 3, ends_after: Some(0), ..Says::whole() });
    stand.switch("alpha", true, true);
    std::thread::scope(|scope| {
        let held = alpha.hold.lock().unwrap();
        scope.spawn(|| DriverWatch::of(&stand.app).pass());
        alpha.wait_for_looks(3);
        alpha.say(|says| says.taken_by = Some("Bravo"));
        drop(held);
    });
    assert_eq!(alpha.installs(), ["nvidia-driver-700-open"]);
    assert_eq!(stand.switches("alpha")["lastInstall"], Value::Null);
    assert_eq!(stand.app.now_whole(), 1_000_000, "the refusal ends the watch immediately");
}

/// A machine leaves the caravan while its install is followed: it is asked no more, and nothing is written of it.
#[test]
fn a_machine_that_leaves_during_its_install_is_followed_no_more() {
    let stand = DriverStand::new("driver-watch-left");
    let alpha = Scout::at(&stand, "Alpha", Says { held_from: 3, ends_after: Some(0), ..Says::whole() });
    stand.switch("alpha", true, true);
    std::thread::scope(|scope| {
        let held = alpha.hold.lock().unwrap();
        scope.spawn(|| DriverWatch::of(&stand.app).pass());
        // Two looks before the install, and the one at its end.
        alpha.wait_for_looks(3);
        let (status, said) =
            stand.call(&stand.admin, "POST", "/api/topology/scout/disconnect", Some(&json!({"hostId": "alpha"})));
        assert_eq!(status, 200, "{said}");
        alpha.say(|says| says.taken_by = Some("Bravo"));
        drop(held);
    });
    assert_eq!(stand.kept(), json!({"hosts": {}}));
    assert_eq!(stand.app.now_whole(), 1_000_000, "the other machine answered, so no retry was needed");
}

/// A machine that refuses an install has none: what runs there already was begun by somebody else.
#[test]
fn an_install_the_machine_refused_is_no_last_install() {
    let stand = DriverStand::new("driver-watch-refused");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    stand.switch("alpha", true, true);
    alpha.say(|says| says.job = Says::started(900, "nvidia-driver-710-open"));
    DriverWatch::of(&stand.app).pass();
    assert_eq!(alpha.installs(), Vec::<String>::new());
    let auto = stand.switches("alpha");
    assert_eq!((&auto["lastCheckAt"], &auto["lastInstall"]), (&json!(1_000_000), &Value::Null));
}

/// After a pass the watcher rests for its whole interval, whatever it heard. A machine that did not say its driver keeps the time of its last look: counted from
/// that alone, its turn would come again at once, and it would be asked without end.
#[test]
fn a_machine_that_was_not_looked_at_is_not_asked_again_without_a_rest() {
    let stand = DriverStand::new("driver-watch-rest");
    let alpha = Scout::at(&stand, "Alpha", Says { scout: "2.20.0", ..Says::whole() });
    let kept = json!({"hosts": {"alpha": {"check": true, "lastCheckAt": 1_000_000 - 7 * 3_600}}});
    stand.app.admin.saving(|doc| drop(doc.insert("gpuDriverAuto".to_string(), kept)));
    DriverWatch::start_thread(&stand.app).unwrap();
    for _ in 0..4_000 {
        if !alpha.stand_in.targets().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(alpha.stand_in.targets(), ["/api/state"]);
}
