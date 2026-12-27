//! A machine reboots under a check of the nominations whose model has other passes than its build is saved with (#787). It brings the build up by its saved line, and
//! until its first report the caravan has nothing but the word of before, which names the check's run. By that line the build answers a task otherwise here: a
//! mark of it is seen at once.

use super::*;
use crate::nominations::{Builds, checks::Checks};

impl Machine {
    /// It boots now, and brings `cell` up by its saved line.
    fn boots(&self, cell: &str) {
        *self.booted.lock().unwrap() = Some(self.clock.epoch());
        self.nodes.lock().unwrap().clear();
        self.by_saved_line.lock().unwrap().insert(cell.to_string());
        self.brings_up(cell);
    }

    fn is_off(&self, off: bool) {
        self.off.store(off, Ordering::SeqCst);
    }
}

impl Page {
    /// The check has asked a question, and its answer waits. How many tasks have their marks by then.
    fn holds_a_question(&self) -> u64 {
        self.machine.hold();
        self.turn_of_the_check();
        Self::soon("a question is at the machine", || self.machine.at_the_gate.load(Ordering::SeqCst) > 0);
        // It may have been asked in the last moment of a place that is as old as the pause before it. A pass of this moment makes the place good for what comes.
        OnDemandSwitch::with_hands(&self.stand.app, Box::new(MachineHands(self))).tick();
        self.progress()["done"].as_u64().unwrap()
    }

    fn turn_of_the_check(&self) {
        Checks::tick(&self.stand.app);
        self.second();
    }

    /// The run by the saved line stops, and the one the check asked for comes back.
    fn has_its_run_back(&self) {
        self.until("the run by the saved line stops", |page| page.hands().last() == Some(&format!("stop {NEXT}")));
        *self.stand.hands.0.ready.lock().unwrap() = None;
        self.brought(NEXT, " x3");
    }

    /// It does, and every task has its mark from that one.
    fn goes_on_after_the_boot(&self) {
        self.has_its_run_back();
        self.has_every_mark_from_it();
    }

    fn has_every_mark_from_it(&self) {
        self.until_done(3);
        self.until_returned("done");
        let (stop, start) = (format!("stop {NEXT}"), format!("start {NEXT} x3"));
        assert_eq!(self.hands(), [format!("stop {ON}"), start.clone(), stop.clone(), start, stop, format!("start {ON}")]);
        self.every_task_is_solved();
    }

    fn every_task_is_solved(&self) {
        let told = self.progress();
        assert_eq!((&told["done"], &told["skipped"]), (&json!(3), &json!(0)), "{told}");
        let marks = self.written()["book"]["results"].clone();
        let solved = |of: &Value| of.as_object().is_some_and(|of| of.values().all(|mark| mark["mark"] == "yes"));
        assert!(marks.as_object().unwrap().values().all(solved), "{marks}");
    }
}

/// The machine rebooted as the question was on its way, and the build answers it by its saved line before anybody heard of that. The answer is no mark of the check: the
/// machine is asked what runs there before one is written.
#[test]
fn an_answer_by_the_saved_line_after_a_boot_is_no_mark() {
    let page = Page::in_the_second_task("boot-between", false);
    page.holds_a_question();
    page.stand.pass(1);
    page.machine.boots(NEXT);
    page.machine.go();
    page.goes_on_after_the_boot();
}

/// All of that is over while the check rests after its question: the group has the run by the saved line stopped, and the one asked for up in its place. That one may
/// be asked, and neither the answer nor the failure of the question is its own: it is asked anew.
#[test]
fn what_came_of_a_question_is_no_word_on_the_run_in_the_place_of_the_one_asked() {
    for (name, cut) in [("boot-rested", false), ("boot-rested-cut", true)] {
        let page = Page::in_the_second_task(name, false);
        page.holds_a_question();
        page.stand.pass(1);
        page.machine.boots(NEXT);
        page.stand.clock.hold_sleepers();
        page.machine.cut.store(cut, Ordering::SeqCst);
        page.machine.go();
        Page::soon("the check rests after its question", || page.stand.clock.sleepers() > 0);
        page.machine.cut.store(false, Ordering::SeqCst);
        page.has_its_run_back();
        page.until("that run may be asked", |page| page.stand.app.on_demand.wishes.ready(NEXT, page.now()) == Ok(true));
        page.stand.clock.wake();
        page.has_every_mark_from_it();
    }
}

/// A pass of the groups had read the word of before the boot, and gave the model its place after the check had heard the machine: it takes as long over a pass as the
/// machines do over what is asked of them. The answer is no mark all the same.
#[test]
fn a_pass_that_goes_by_the_word_of_before_makes_no_mark_of_an_answer() {
    let page = Page::in_the_second_task("boot-late-pass", false);
    page.holds_a_question();
    page.stand.pass(1);
    page.machine.boots(NEXT);
    page.stand.clock.hold_sleepers();
    page.machine.go();
    Page::soon("the check rests after its question", || page.stand.clock.sleepers() > 0);
    let wishes = &page.stand.app.on_demand.wishes;
    wishes.seat(&BTreeSet::from([wishes.of_cell(NEXT).unwrap().number]), page.now());
    page.stand.clock.wake();
    page.goes_on_after_the_boot();
}

/// It rebooted under a question. The question failed with the machine and not with the model: no task is passed over, and it is asked once more of the run the check
/// asked for, once the machine is back.
#[test]
fn a_question_whose_machine_went_away_is_asked_once_more() {
    let page = Page::in_the_second_task("boot-under", false);
    page.holds_a_question();
    page.machine.is_off(true);
    page.machine.go();
    Page::soon("the check waits for the machine", || page.progress()["waiting"] == true);
    page.stand.pass(1);
    page.machine.boots(NEXT);
    page.machine.is_off(false);
    page.goes_on_after_the_boot();
}

/// It rebooted before it had named the run of the check, and the first run it names is by the saved line.
#[test]
fn a_boot_before_the_first_word_of_a_run_gives_no_mark() {
    let page = Page::three_tasks("boot-unnamed", false);
    page.asks();
    page.until("three passes are asked for", |page| page.hands().last() == Some(&format!("start {NEXT} x3")));
    page.stand.pass(1);
    page.machine.boots(NEXT);
    page.stand.ready();
    page.goes_on_after_the_boot();
}

/// The same, and by its saved line the build fell. The machine says so of the start the group waits for; its whole report says that it booted since.
#[test]
fn a_fall_by_the_saved_line_after_a_boot_passes_no_task_over() {
    let page = Page::three_tasks("boot-fell", false);
    page.asks();
    page.until("three passes are asked for", |page| page.hands().last() == Some(&format!("start {NEXT} x3")));
    page.stand.pass(1);
    page.machine.boots(NEXT);
    *page.machine.nodes.lock().unwrap() =
        vec![json!({"id": NEXT, "running": false, "phase": "error", "crashed": true, "lastError": "no memory"})];
    *page.stand.hands.0.ready.lock().unwrap() = Some(Readiness::Failed("no memory".to_string()));
    page.goes_on_after_the_boot();
}

/// The machine is up for long, and its report was not read twice after an answer. The answer stands: nothing is asked again, and nothing started.
#[test]
fn an_answer_stands_once_its_machine_is_heard() {
    let page = Page::in_the_second_task("boot-long-ago", false);
    let done = page.holds_a_question();
    *page.machine.booted.lock().unwrap() = Some(page.now() - 900.0);
    page.machine.unread.store(2, Ordering::SeqCst);
    page.machine.go();
    Page::soon("the mark is written", || page.progress()["done"] == done + 1);
    assert_eq!(page.machine.unread.load(Ordering::SeqCst), 0);
    page.until_done(3);
    page.until_returned("done");
    let there_and_back = [format!("stop {ON}"), format!("start {NEXT} x3"), format!("stop {NEXT}"), format!("start {ON}")];
    assert_eq!(page.hands(), there_and_back);
    page.every_task_is_solved();
}

/// A person presses «Stop» while the check waits for its machine: nothing more is asked, and the model from before comes back with the machine. One that stays away
/// keeps no check open.
#[test]
fn a_check_that_waits_for_its_machine_is_stopped() {
    for stays_away in [false, true] {
        let page = Page::in_the_second_task(&format!("boot-stopped-{stays_away}"), false);
        let done = page.holds_a_question();
        let asked = page.machine.asked().len();
        page.machine.is_off(true);
        page.machine.go();
        Page::soon("the check waits for the machine", || page.progress()["waiting"] == true);
        Checks::command(&page.stand.app, &json!({"action": "stop", "number": page.progress()["number"]}), "guest").unwrap();
        if stays_away {
            page.stand.pass(1_200);
            Page::soon("the check is over", || page.progress()["state"] == "stopped" && page.progress()["cards"].is_null());
        } else {
            page.stand.pass(1);
            page.machine.boots(NEXT);
            page.machine.is_off(false);
            page.until_returned("stopped");
        }
        assert_eq!((page.machine.asked().len(), &page.progress()["done"]), (asked, &json!(done)));
    }
}

/// A check that asks the build as it is saved: by that line it answers after a boot as before it, and nothing is started anew.
#[test]
fn an_answer_by_the_saved_line_is_as_good_after_a_boot_for_a_check_of_that_line() {
    let page = Page::holding("boot-as-saved");
    let who = Builds::snapshot(&page.stand.app)[NEXT]["id"].clone();
    page.orders(&who, &[ON, LONE], false);
    page.brought(NEXT, "");
    page.until_done(1);
    page.stand.pass(1);
    page.machine.boots(NEXT);
    page.machine.by_saved_line.lock().unwrap().clear();
    page.until_done(3);
    page.until_returned("done");
    let there_and_back = [format!("stop {ON}"), format!("start {NEXT}"), format!("stop {NEXT}"), format!("start {ON}")];
    assert_eq!(page.hands(), there_and_back);
    page.every_task_is_solved();
}
