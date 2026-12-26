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

/// `apt` goes by the lists of the moment it installs, and they may have moved on since the look: the version that is kept is the one the machine has then.
#[test]
fn the_last_install_is_the_version_the_machine_has_and_not_the_one_it_was_offered() {
    let stand = DriverStand::new("driver-watch-later");
    let ends = Ends::With("nvidia-driver-700-open", "700.30.03-0ubuntu1");
    let alpha = Scout::at(&stand, "Alpha", Says { ends_after: Some(1), ends, ..Says::whole() });
    assert_eq!(stand.driver("alpha")["offers"][0]["version"], "700.20.02-0ubuntu1");
    stand.switch("alpha", true, true);
    DriverWatch::of(&stand.app).pass();
    let last = json!({"package": "nvidia-driver-700-open", "version": "700.30.03-0ubuntu1", "at": 1_000_010});
    assert_eq!((alpha.installs().len(), &stand.switches("alpha")["lastInstall"]), (1, &last));
}

/// An install that was begun and brought nothing is no last install: the one of before stays. Its code is no word to go by alone, and another package is not the
/// one that was asked for. An install a person began right after it is not the watcher's, neither while it runs nor once it brought the same package.
#[test]
fn an_install_that_brought_nothing_is_no_last_install() {
    let ends = [
        ("failed", Ends::Badly(100)),
        ("nothing", Ends::Badly(0)),
        ("replaced", Ends::Replaced { over: false }),
        ("replaced-over", Ends::Replaced { over: true }),
        ("another", Ends::With("nvidia-driver-710-open", "710.05.01-0ubuntu1")),
    ];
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

/// A version with an epoch (`1:`) is offered in place of one without, and the install brought nothing. The driver of before is not taken for it, though its first
/// number is higher than the epoch.
#[test]
fn the_driver_of_before_is_not_taken_for_an_offered_one_with_an_epoch() {
    let stand = DriverStand::new("driver-watch-epoch");
    let mut says = Says { ends_after: Some(1), ends: Ends::Badly(0), ..Says::whole() };
    says.facts["available"] = json!([Says::row("nvidia-driver-700-open", "1:700.20.02-0ubuntu1")]);
    let alpha = Scout::at(&stand, "Alpha", says);
    stand.switch("alpha", true, true);
    DriverWatch::of(&stand.app).pass();
    assert_eq!(alpha.installs(), ["nvidia-driver-700-open"], "it is a newer version, by its epoch");
    assert_eq!(stand.switches("alpha")["lastInstall"], Value::Null);
}

/// A machine that installs may not answer for a while, and its scout may start anew and remember no install. Neither is the end, and neither is a failure:
/// the machine has the package.
#[test]
fn an_install_is_followed_over_a_silence_and_a_scout_that_started_anew() {
    let stand = DriverStand::new("driver-watch-silence");
    let says = Says { silent: 2, ends_after: Some(1), ends: Ends::Forgotten(0), ..Says::whole() };
    let _alpha = Scout::at(&stand, "Alpha", says);
    stand.switch("alpha", true, true);
    DriverWatch::of(&stand.app).pass();
    let last = json!({"package": "nvidia-driver-700-open", "version": "700.20.02-0ubuntu1", "at": 1_000_030});
    assert_eq!(stand.switches("alpha")["lastInstall"], last);
}

/// The machine began the install, and its answer was lost. It is asked for it, and never to install once more. Its scout reads the packages first, so for a while
/// it tells of the install of before: that one is not taken for this one, though it is of the same package.
#[test]
fn an_install_whose_answer_was_lost_is_followed_all_the_same() {
    let stand = DriverStand::new("driver-watch-unheard");
    let mut says = Says { unheard: Some((3, "nvidia-driver-700-open")), ends_after: Some(1), ..Says::whole() };
    says.job = Says::started(900, "nvidia-driver-700-open");
    says.ended(0);
    let alpha = Scout::at(&stand, "Alpha", says);
    stand.switch("alpha", true, true);
    DriverWatch::of(&stand.app).pass();
    let last = json!({"package": "nvidia-driver-700-open", "version": "700.20.02-0ubuntu1", "at": 1_000_030});
    assert_eq!(stand.switches("alpha")["lastInstall"], last);
    assert_eq!(alpha.requests(), 1);
}

/// The request may have been lost on its way, and then nothing is installed; and an install of another package is somebody else's. The machine is asked for two
/// minutes: its scout may take most of them to begin.
#[test]
fn an_install_nobody_heard_of_in_two_minutes_was_not_begun() {
    for (name, unheard) in [("lost", (usize::MAX, "nvidia-driver-700-open")), ("other", (0, "nvidia-driver-710-open"))] {
        let stand = DriverStand::new(&format!("driver-watch-unheard-{name}"));
        let says = Says { unheard: Some(unheard), ends_after: Some(0), ..Says::whole() };
        let alpha = Scout::at(&stand, "Alpha", says);
        stand.switch("alpha", true, true);
        DriverWatch::of(&stand.app).pass();
        assert_eq!((alpha.requests(), &stand.switches("alpha")["lastInstall"]), (1, &Value::Null), "{name}");
        assert_eq!(stand.app.now_whole(), 1_000_120, "{name}");
    }
}

/// While nobody knows whether an install began, a press on the page begins no other one: the two could not be told apart.
#[test]
fn a_press_begins_nothing_while_a_machine_is_asked_for_an_install_whose_answer_was_lost() {
    let stand = DriverStand::new("driver-watch-unheard-press");
    let says = Says {
        unheard: Some((0, "nvidia-driver-700-open")),
        held_unheard: true,
        held_from: usize::MAX,
        ends_after: Some(0),
        ..Says::whole()
    };
    let alpha = Scout::at(&stand, "Alpha", says);
    stand.switch("alpha", true, true);
    let (status, said) = std::thread::scope(|scope| {
        let held = alpha.hold.lock().unwrap();
        scope.spawn(|| DriverWatch::of(&stand.app).pass());
        alpha.wait_until("a question about the install whose answer was lost", |scout| {
            let asked = scout.stand_in.targets();
            asked
                .iter()
                .skip_while(|path| *path != "/api/host/driver/install")
                .any(|path| path == "/api/host/driver/install-status")
        });
        let press = stand.update("alpha", "nvidia-driver-700-open", "700.20.02-0ubuntu1");
        drop(held);
        press
    });
    assert_eq!((status, &said["key"]), (409, &json!("driverInstallRuns")), "{said}");
    assert_eq!(alpha.requests(), 1);
    assert_eq!(stand.switches("alpha")["lastInstall"]["version"], "700.20.02-0ubuntu1");
}

/// The scout starts anew in the middle of an install, and `apt` goes on without it. The empty record it has then is a silence and no end: the machine is asked
/// on, and the moment it has the package is kept.
#[test]
fn a_scout_that_started_anew_in_the_middle_of_an_install_is_no_end_of_it() {
    let stand = DriverStand::new("driver-watch-anew");
    let alpha = Scout::at(&stand, "Alpha", Says { ends_after: Some(1), ends: Ends::Forgotten(3), ..Says::whole() });
    stand.switch("alpha", true, true);
    DriverWatch::of(&stand.app).pass();
    let last = json!({"package": "nvidia-driver-700-open", "version": "700.20.02-0ubuntu1", "at": 1_000_040});
    assert_eq!(stand.switches("alpha")["lastInstall"], last);
    assert_eq!(alpha.installs(), ["nvidia-driver-700-open"], "negative: it was not asked for once more");
}

/// The next pass waits for the end of an install, so an end nobody hears is not waited for without a limit: neither of an install that runs, nor of one its
/// scout remembers no more.
#[test]
fn an_install_whose_end_is_not_heard_is_left_after_an_hour() {
    let forgotten = Says { checked: true, ends_after: Some(1), ends: Ends::Forgotten(usize::MAX), ..Says::whole() };
    for (name, says) in [("runs", Says::whole()), ("forgotten", forgotten)] {
        let stand = DriverStand::new(&format!("driver-watch-endless-{name}"));
        let alpha = Scout::at(&stand, "Alpha", says);
        stand.switch("alpha", true, true);
        DriverWatch::of(&stand.app).pass();
        assert_eq!((alpha.installs().len(), &stand.switches("alpha")["lastInstall"]), (1, &Value::Null), "{name}");
        assert_eq!(stand.app.now_whole(), 1_003_600, "{name}");
    }
}

/// Another machine answers at the address while the install is followed. Whatever it says of its own install and its own driver is not this machine's, though the two
/// have the same card and the same package: nothing is kept by it, for as long as it is asked.
#[test]
fn another_machine_at_the_address_confirms_no_install() {
    let stand = DriverStand::new("driver-watch-other");
    let alpha = Scout::at(&stand, "Alpha", Says { held_from: 3, checked: true, ends_after: Some(0), ..Says::whole() });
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
    assert_eq!(stand.app.now_whole(), 1_003_600, "it may come back, and is asked for as long as an install may last");
}

/// The machine has a new address by the end of its install, and another one has the old. Its next report says where it is, and it is asked there: the driver is on
/// it, and its last install is kept.
#[test]
fn a_machine_with_a_new_address_is_asked_there_how_its_install_ended() {
    let stand = DriverStand::new("driver-watch-moved");
    let before = Scout::at(&stand, "Alpha", Says { held_from: 3, ends_after: Some(0), ..Says::whole() });
    stand.switch("alpha", true, true);
    let moved = std::thread::scope(|scope| {
        let held = before.hold.lock().unwrap();
        scope.spawn(|| DriverWatch::of(&stand.app).pass());
        // Two looks before the install, and the one at its end.
        before.wait_for_looks(3);
        let mut says = Says { job: Says::started(1_000, "nvidia-driver-700-open"), ..Says::whole() };
        says.installed("nvidia-driver-700-open");
        let moved = Scout::at(&stand, "Alpha", says);
        before.say(|says| says.taken_by = Some("Bravo"));
        drop(held);
        moved
    });
    let last = json!({"package": "nvidia-driver-700-open", "version": "700.20.02-0ubuntu1", "at": 1_000_010});
    assert_eq!(stand.switches("alpha")["lastInstall"], last);
    assert_eq!((before.requests(), moved.requests()), (1, 0), "negative: it is asked how it stands, and not to install again");
}

/// A machine leaves the caravan while its install is followed: it is asked no more, though it would answer, and nothing is written of it.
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
        stand.remove("alpha");
        // The look under way ends in one silence, which is no end of an install: the machine would be asked again, and would say that it has the package.
        alpha.say(|says| {
            says.job = Says::started(1_000, "nvidia-driver-700-open");
            says.silent = 1;
        });
        drop(held);
    });
    assert_eq!(alpha.looks(), 3, "it was looked at no more");
    assert_eq!(stand.kept(), json!({"hosts": {}}));
    assert_eq!(stand.app.now_whole(), 1_000_010, "the next question is not asked");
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
