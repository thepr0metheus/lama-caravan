//! Another machine answers at the address of the one that was asked for (#768). Every scout listens on one port and takes one token of the fleet, so the
//! address of a machine that is off answers as soon as another computer has it: what is said and done there is that one's.

use super::*;
use crate::fleet::gpu_driver::DriverWatch;

impl DriverStand {
    /// Machine Alpha as its last report left it: at the address where the scout of `other` answers.
    fn alpha_was_at(&self, other: &Scout) {
        self.heard("Alpha", other.stand_in.address(), &Says::whole());
    }

    /// `said` is the refusal of Alpha for `other` answers at its address.
    fn is_other(&self, (status, said): &(u16, Value), other: &str) {
        let wanted = json!({"host": "Alpha", "other": other});
        assert_eq!((*status, &said["key"], &said["params"]), (502, &json!("driverOtherMachine"), &wanted), "{said}");
    }

    fn press(&self) -> (u16, Value) {
        self.update("alpha", "nvidia-driver-700-open", "700.20.02-0ubuntu1")
    }
}

/// Neither its driver nor its install is shown under the name of the machine that is off. By its own name it answers as before.
#[test]
fn the_driver_of_the_machine_that_answers_there_is_not_shown_under_this_one_s_name() {
    let stand = DriverStand::new("driver-other-shown");
    let bravo = Scout::at(&stand, "Bravo", Says::whole());
    stand.alpha_was_at(&bravo);
    for path in [DRIVER, JOB] {
        stand.is_other(&stand.get(&format!("{path}?hostId=alpha")), "Bravo");
    }
    assert_eq!(bravo.looks(), 0, "negative: its packages were not read for another machine");
    assert_eq!(stand.driver("bravo")["cards"], json!(["NVIDIA Testcard 24G"]));
    assert_eq!(stand.get(&format!("{JOB}?hostId=bravo")).0, 200);
}

/// What stands in the way there is not said of the machine that was asked for: it may have its card and a new scout.
#[test]
fn what_the_other_machine_cannot_do_is_not_said_of_this_one() {
    let stand = DriverStand::new("driver-other-bare");
    let bare = Scout::at(&stand, "Bravo", Says { cards: json!([]), boot: Value::Null, ..Says::whole() });
    stand.alpha_was_at(&bare);
    stand.is_other(&stand.get(&format!("{DRIVER}?hostId=alpha")), "Bravo");
    let old = Scout::at(&stand, "Charlie", Says { scout: "2.23.9", ..Says::whole() });
    stand.alpha_was_at(&old);
    stand.is_other(&stand.get(&format!("{DRIVER}?hostId=alpha")), "Charlie");
}

#[test]
fn a_press_installs_nothing_on_the_machine_that_answers_there() {
    let stand = DriverStand::new("driver-other-press");
    let bravo = Scout::at(&stand, "Bravo", Says::whole());
    stand.alpha_was_at(&bravo);
    stand.is_other(&stand.press(), "Bravo");
    assert_eq!(bravo.installs(), Vec::<String>::new());
}

/// The machine goes off while its packages are read, and the address is another's before the install is asked for.
#[test]
fn an_address_that_changes_hands_during_the_look_installs_nothing() {
    let stand = DriverStand::new("driver-other-during");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    let said = std::thread::scope(|scope| {
        let held = alpha.hold.lock().unwrap();
        let press = scope.spawn(|| stand.press());
        alpha.wait_for_looks(1);
        alpha.say(|says| says.taken_by = Some("Bravo"));
        drop(held);
        press.join().unwrap()
    });
    // No report named that machine, so the board has no name for it but its id.
    stand.is_other(&said, "bravo");
    assert_eq!(alpha.installs(), Vec::<String>::new());
}

/// A machine no report named has the address: the fleet does not hold it, and it is no less another one.
#[test]
fn a_machine_the_fleet_does_not_hold_is_another_one_too() {
    let stand = DriverStand::new("driver-other-new");
    let alpha = Scout::at(&stand, "Alpha", Says::whole());
    alpha.say(|says| says.taken_by = Some("Newcomer"));
    for answer in [stand.get(&format!("{DRIVER}?hostId=alpha")), stand.get(&format!("{JOB}?hostId=alpha")), stand.press()] {
        stand.is_other(&answer, "newcomer");
    }
    assert_eq!((alpha.looks(), alpha.installs()), (0, Vec::new()));
}

/// The switches are the machine's, not the address's: the one that is off may install by itself, the one that answers there may not.
#[test]
fn the_watcher_installs_nothing_on_the_machine_that_answers_there() {
    let stand = DriverStand::new("driver-other-watch");
    let bravo = Scout::at(&stand, "Bravo", Says::whole());
    stand.alpha_was_at(&bravo);
    stand.switch("alpha", true, true);
    DriverWatch::of(&stand.app).pass();
    assert_eq!((bravo.looks(), bravo.installs()), (0, Vec::new()));
    let auto = stand.switches("alpha");
    assert_eq!((&auto["lastCheckAt"], &auto["lastInstall"]), (&json!(0), &Value::Null), "it was not looked at");
}

/// A computer that was renamed and given its scout anew is two records of one address. The switches of the old name do nothing any more; those of the new one
/// do, once.
#[test]
fn the_switches_of_a_computer_s_former_name_do_nothing() {
    let stand = DriverStand::new("driver-other-renamed");
    let bravo = Scout::at(&stand, "Bravo", Says { ends_at_once: true, ..Says::whole() });
    stand.alpha_was_at(&bravo);
    stand.switch("alpha", true, true);
    DriverWatch::of(&stand.app).pass();
    assert_eq!(bravo.installs(), Vec::<String>::new(), "only the former name's are on");
    stand.switch("bravo", true, true);
    DriverWatch::of(&stand.app).pass();
    assert_eq!(bravo.installs(), ["nvidia-driver-700-open"]);
    assert_eq!(stand.switches("alpha")["lastInstall"], Value::Null);
    assert_eq!(stand.switches("bravo")["lastInstall"]["version"], "700.20.02-0ubuntu1");
}
