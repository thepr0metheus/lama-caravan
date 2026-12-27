//! For how long a check of the nominations waits for its model (#793): for as long as the model is on its way. The ten minutes are of a wait in which nobody brings it.

use super::*;

impl Page {
    /// So many minutes later, the machine heard in each of them, and the proxy every 12 s: its word is good for 15 s, and the worker of a check may look at any moment.
    fn minutes(&self, count: u64) {
        for _ in 0..count {
            self.heard();
            for _ in 0..5 {
                self.stand.pass(11);
                self.second();
            }
        }
        // The worker of a check looks by the wall clock, four times a second.
        std::thread::sleep(Duration::from_millis(600));
    }

    /// Twice so long later as the ten minutes, in two steps: the check still waits, and has passed nobody over.
    fn waits_on(&self, for_what: &str) {
        for _ in 0..2 {
            self.minutes(12);
            let run = self.progress();
            assert_eq!(
                (&run["state"], &run["missed"], &run["error"]),
                (&json!("running"), &json!({}), &Value::Null),
                "{for_what}"
            );
        }
    }

    /// In how many minutes the check is over, looked at every `step` of them: an hour and a half at most.
    fn over_in(&self, step: u64) -> u64 {
        for at in 1..=90 / step {
            self.minutes(step);
            if !matches!(self.progress()["state"].as_str(), Some("running" | "stopping")) {
                return at * step;
            }
        }
        panic!("the check still waits: {} {:?}", self.progress(), self.hands());
    }

    /// The machine has brought up `cell`, and the check may ask it.
    fn stands(&self, cell: &str) {
        self.swapped_to(cell);
        self.heard();
        self.second();
    }

    /// Nobody stops on this machine, however often one is asked to.
    fn stops_nobody(&self) {
        let refused = (0..100).map(|_| Err("its process does not end".to_string()));
        self.stand.hands.0.stops.lock().unwrap().extend(refused);
    }

    /// The machine names one more of its cells, that a person started.
    fn by_hand(&self, node: Value) {
        self.machine.nodes.lock().unwrap().push(node);
        self.heard();
        self.second();
    }
}

/// The group gives a client half an hour. The check waits for its end, and its model is not said to have failed: nobody has started it.
#[test]
fn a_check_waits_out_a_pause_longer_than_ten_minutes() {
    let page = Page::new("check-long-pause");
    OnDemandGroups::of(&page.stand.app).change(&json!({"groupId": page.stand.group(), "sliceMinutes": 30})).unwrap();
    page.says(&[(ON, None, 0, Some(page.now()))]);
    page.second();
    page.check(NEXT);
    page.waits_on("the pause of the client");
    assert_eq!(page.hands(), [""; 0], "nobody was asked to go or to come");
    page.later(400);
    page.stands(NEXT);
    Page::soon("the mark", || page.progress()["done"] == 1);
    page.stands(ON);
    Page::soon("the check is over", || page.progress()["state"] == "done");
}

/// A big model loads for longer than ten minutes, and so does the one that was there before it. Both come, and the check says of neither that it did not.
#[test]
fn a_check_waits_for_a_load_longer_than_ten_minutes() {
    let page = Page::new("check-long-load");
    page.check(NEXT);
    let asked =
        |cell: &str| page.until("its machine is asked for it", |page| page.hands().last() == Some(&format!("start {cell}")));
    asked(NEXT);
    page.waits_on("the load of the checked model");
    page.stands(NEXT);
    Page::soon("the mark", || page.progress()["done"] == 1);
    // The next one loads as long.
    *page.stand.hands.0.ready.lock().unwrap() = None;
    asked(ON);
    page.waits_on("the load of the model of before");
    page.stands(ON);
    Page::soon("the check is over", || page.progress()["state"] == "done");
    assert_eq!(page.progress()["error"], Value::Null);
}

/// Nobody has to go, and nobody brings the model: that wait has its end.
#[test]
fn a_check_does_not_wait_for_a_model_nobody_brings() {
    let page = Page::new("check-still");
    let who = page.check(NEXT);
    // The machine and the proxy are heard, and the switch has no pass.
    for _ in 0..20 {
        if page.progress()["state"] == "done" {
            break;
        }
        page.stand.pass(200);
        page.heard();
        page.stand.proxy(&[]);
        std::thread::sleep(Duration::from_millis(400));
    }
    assert_eq!((page.progress()["missed"][who]["load"].clone(), page.hands()), (json!(1), Vec::<String>::new()));
}

/// The model on the card does not stop, and is asked again every half a minute for as long as anybody waits. No check waits so: it says in ten minutes that its model did not
/// load, and goes on. A person's start on the other card, which may hang, does not keep it longer.
#[test]
fn a_check_does_not_wait_for_a_model_that_does_not_stop() {
    let alone = (Page::new("check-no-stop"), NEXT);
    let beside = (Page::of_two_cards("check-no-stop-beside").0, cards::VLLM);
    beside.0.machine.runs(&[cards::BIG]);
    beside.0.by_hand(json!({"id": cards::WIDE, "running": false, "phase": "downloading"}));
    for (page, next) in [alone, beside] {
        page.stops_nobody();
        let who = page.check(next);
        let minutes = page.over_in(2);
        assert!((10..=20).contains(&minutes), "{next}: {minutes} min");
        assert_eq!(page.progress()["missed"][who]["load"], 1, "{next}");
        let asked = page.hands();
        assert!(asked.len() > 3 && asked.iter().all(|done| done.starts_with("stop ")), "{asked:?}");
    }
}

/// «Cancel» is pressed, and the checked model does not stop for the one that was there before it. The page says «Stopping the check…» no longer than that.
#[test]
fn a_cancelled_check_does_not_wait_for_a_model_that_does_not_stop() {
    use crate::nominations::checks::Checks;
    let page = Page::new("check-cancel-no-stop");
    page.machine.hold();
    page.check(NEXT);
    page.stands(NEXT);
    page.machine.reached(1);
    page.stops_nobody();
    Checks::command(&page.stand.app, &json!({"action": "stop", "number": 1}), "guest").unwrap();
    let minutes = page.over_in(2);
    page.machine.go();
    assert!((10..=20).contains(&minutes), "{minutes} min");
    assert_eq!(page.progress()["state"], "stopped");
}

/// A person started another model on the card, and it loads for longer than ten minutes. The check waits for it, and has its own turn after it.
#[test]
fn a_check_waits_for_the_load_of_a_person_s_model_on_its_card() {
    let page = Page::of_three("check-by-hand");
    page.machine.runs(&[]);
    let node =
        json!({"id": LONE, "running": true, "phase": "running", "loading": true, "startedAt": page.now() as i64, "pid": 4_000});
    page.by_hand(node);
    page.check(NEXT);
    page.waits_on("the load of a person's model");
    assert_eq!(page.hands(), [""; 0], "nobody comes onto the card before it");
    page.machine.brings_up(LONE);
    page.heard();
    page.stands(NEXT);
    Page::soon("the mark", || page.progress()["done"] == 1);
    page.stands(LONE);
    Page::soon("the check is over", || page.progress()["state"] == "done");
}

/// The machine copies the files of a person's model and says no more than that, for hours. A check waits for as long as a start may last and the ten minutes after it, and does so
/// once: the next participant of the group has the ten minutes alone. A proxy that is silent for a minute, as while it starts anew, gives that start no more time.
#[test]
fn a_check_waits_once_for_a_start_without_an_end() {
    let page = Page::of_three("check-copying");
    page.machine.runs(&[]);
    page.by_hand(json!({"id": LONE, "running": false, "phase": "downloading"}));
    let both = page.check_each(&[NEXT, ON]);
    // The worker has its first look before the clock goes: the time of that start is counted from there.
    page.minutes(0);
    page.waits_on("the files of a person's model");
    page.minutes(20);
    let missed = || page.progress()["missed"].as_object().unwrap().len();
    assert_eq!(missed(), 0, "in 44 minutes");
    page.stand.pass(60);
    Page::soon("the check sees that the proxy is silent", || page.progress()["waiting"] == true);
    // They are over in 57 minutes and in 69. A worker that looked a few steps later than the clock went has them later by as much.
    (0..8).for_each(|_| page.minutes(2));
    Page::soon("one of them is passed over in 61 minutes", || missed() == 1);
    (0..8).for_each(|_| page.minutes(2));
    Page::soon("and the other in 77", || page.progress()["state"] == "done");
    let run = page.progress();
    assert!(both.iter().all(|who| run["missed"][who]["load"] == 1), "{run}");
    assert_eq!(page.hands(), [""; 0]);
}

/// The group starts another model on the card, and the client who asked for it is gone. The check waits for the end of that start, and has its own then.
#[test]
fn a_check_waits_for_another_start_of_its_group() {
    let page = Page::of_three("check-other-start");
    page.says(&[(LONE, Some(page.now()), 0, None)]);
    page.until("the other one is asked to start", |page| page.hands().last() == Some(&format!("start {LONE}")));
    page.says(&[]);
    page.check(NEXT);
    page.waits_on("the start of another model");
    assert_eq!(page.hands().last(), Some(&format!("start {LONE}")));
    page.stands(LONE);
    page.stands(NEXT);
    Page::soon("the check is over", || page.progress()["state"] == "done");
    assert_eq!(page.progress()["done"], 1);
}

/// The card is free, and another group of the machine starts a model: the machine has one start at a time.
#[test]
fn a_check_waits_for_a_start_of_the_machine_s_other_group() {
    let (page, ..) = Page::of_two_cards("check-other-group");
    page.says(&[(cards::SMALL, Some(page.now()), 0, None)]);
    let last = |cell: &str| page.hands().last() == Some(&format!("start {cell}"));
    page.until("the other group starts its model", |_| last(cards::SMALL));
    page.says(&[]);
    page.machine.runs(&[]);
    page.heard();
    page.second();
    page.check(cards::VLLM);
    page.waits_on("the start of the other group");
    assert!(last(cards::SMALL), "{:?}", page.hands());
    page.machine.runs(&[cards::SMALL]);
    page.stand.ready();
    page.until("it has its own then", |_| last(cards::VLLM));
    page.machine.brings_up(cards::VLLM);
    page.heard();
    page.second();
    Page::soon("the check is over", || page.progress()["state"] == "done");
    assert_eq!(page.progress()["done"], 1);
}
