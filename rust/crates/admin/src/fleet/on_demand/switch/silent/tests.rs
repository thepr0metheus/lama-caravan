//! A machine this controller does not hear (issue #761): a request to its models is refused at once in words of their own, nobody asks it anything
//! while it is silent, and its silence is no failure of a model. Heard again, it serves with nobody's help.

use super::rare::FELL;
use super::reading::{Run, WAITS};
use super::*;
use rules::OnDemandState;

/// What a request of any model of `hotel` hears once it is silent.
fn silent(machine: &str) -> OnDemandState {
    OnDemandState::Silent(format!("the machine {machine} does not report: its models take no requests until it does"))
}

impl Stand {
    fn marks_of_both(&self) -> (OnDemandState, OnDemandState) {
        (self.mark(ON), self.mark(NEXT))
    }

    fn row(&self, cell: &str) -> Value {
        cards::said(self, &self.group(), cell)
    }

    /// A minute of the controller at a time, the machine unheard.
    fn silent_minutes(&self, count: u64, said: &[(&str, Option<f64>, usize, Option<f64>)]) {
        for _ in 0..count {
            self.pass(60);
            self.proxy(said);
            self.tick();
        }
    }
}

/// The live model and the one off the card alike: a request waited for either for as long as its queue let it.
#[test]
fn a_model_of_a_silent_machine_refuses_and_serves_again_by_itself() {
    let stand = Stand::measured_pair("silent", 1_000.0);
    stand.app.admin.saving(|doc| doc["topology"]["clientAliases"] = json!({"hotel": "Studio"}));
    let served = (OnDemandState::Open, OnDemandState::Held);
    assert_eq!(stand.marks_of_both(), served);
    stand.pass(180);
    assert_eq!(stand.marks_of_both(), served, "its last report still speaks");
    stand.pass(1);
    assert_eq!(stand.marks_of_both(), (silent("Studio"), silent("Studio")), "by the name the board shows");
    stand.switch(false).unwrap();
    assert!(matches!(stand.mark(NEXT), OnDemandState::Off(_)), "a group switched off says that it is");
    stand.switch(true).unwrap();
    assert_eq!(stand.mark(NEXT), silent("Studio"));
    stand.report_with_card(&[ON], 40.0, Some(1_000.0));
    assert_eq!(stand.marks_of_both(), served, "heard again");
}

/// The proxy is told of a silence once: words that moved with the clock would write its settings every second.
#[test]
fn the_proxy_is_told_of_a_silence_once() {
    let stand = Stand::measured_pair("silent-once", 1_000.0);
    assert!(stand.app.cells_follow.idle(std::time::Duration::from_secs(10)), "the reports' own write ends");
    let told = || stand.hands.0.done.lock().unwrap().iter().filter(|said| *said == "publish").count();
    stand.proxy(&[]);
    stand.tick();
    let before = told();
    stand.pass(181);
    stand.proxy(&[]);
    stand.tick();
    assert_eq!(told(), before + 1, "it fell silent, and no report of it says so");
    stand.silent_minutes(5, &WAITS);
    assert_eq!(told(), before + 1, "the same silence");
}

/// The first three minutes of a controller: a machine it did not hear yet may be on its way, and requests wait for it as before.
#[test]
fn a_machine_not_heard_since_the_controller_started_has_as_long_to_report() {
    let mut stand = Stand::measured_pair("silent-anew", 1_000.0);
    stand.app.admin.save().unwrap();
    stand.pass(3_600);
    stand.app = TestApp::with_clock(&stand._folder.path, &[], stand.clock.clone());
    let started = stand.app.now();
    stand.pass(180);
    assert_eq!(stand.mark(NEXT), OnDemandState::Held);
    stand.pass(1);
    assert_eq!(stand.mark(NEXT), silent("hotel"));
    assert_eq!(stand.row(NEXT)["waits"]["since"], json!(started), "for as long at least");
    stand.report_with_card(&[ON], 40.0, Some(1_000.0));
    assert_eq!(stand.marks_of_both(), (OnDemandState::Open, OnDemandState::Held));
}

/// The group's list says the same: which machine is silent and since when, whether a request waits or not, and no card a request would go on.
#[test]
fn the_list_says_which_machine_is_silent_and_since_when() {
    let stand = Stand::measured_pair("silent-listed", 1_000.0);
    stand.pass(181);
    stand.silent_minutes(1, &WAITS);
    for cell in [ON, NEXT] {
        let row = stand.row(cell);
        assert_eq!(row["mark"], "silent", "{cell}");
        assert_eq!(row["waits"], json!({"reason": "silent", "machine": "hotel", "since": 1_000.0}), "{cell}");
        assert_eq!(row["goes"], json!({"card": null, "reason": "silent"}), "{cell}");
        assert!(row["place"].is_null(), "{cell}: nobody leaves a card for it: {row}");
    }
    stand.switch(false).unwrap();
    assert_eq!((&stand.row(NEXT)["waits"], &stand.row(NEXT)["goes"]["reason"]), (&Value::Null, &json!("off")));
}

/// A start is under way as the machine falls silent. Nobody knows what became of it: the machine is asked nothing — each question would hold up the
/// pass of every group for seconds —, no failure is written down, and the time of the silence is not counted against the start.
#[test]
fn a_start_outlives_the_silence_of_its_machine() {
    let stand = Stand::next_starts("silent-as-it-starts");
    stand.answers_of_a_start(Readiness::Silent);
    stand.seconds(5, &WAITS);
    stand.pass(181);
    stand.proxy(&WAITS);
    let asked = stand.hands.looks();
    stand.silent_minutes(60, &WAITS);
    assert_eq!(stand.hands.looks(), asked, "a silent machine is asked nothing");
    assert_eq!((stand.mark(NEXT), stand.swap().failed.len()), (silent("hotel"), 0));
    stand.answers_of_a_start(Readiness::NotYet);
    stand.says(&[Run(NEXT, 71, 20, None)], 20_000, 0);
    stand.seconds(20, &WAITS);
    assert_eq!((stand.mark(NEXT), stand.swap().failed.len()), (OnDemandState::Held, 0), "it loads, and its requests wait");
    stand.answers_of_a_start(Readiness::Ready(None));
    stand.seconds(1, &WAITS);
    assert_eq!((stand.mark(NEXT), stand.times(&format!("start {NEXT}"))), (OnDemandState::Open, 1));
}

/// What is remembered of a model that falls every time is as it was before the silence: neither forgotten nor made longer.
#[test]
fn a_silence_leaves_the_memory_of_a_fall_as_it_was() {
    let stand = Stand::next_starts("silent-after-falls");
    stand.answers_of_a_start(Readiness::FellAgain(FELL.to_string()));
    stand.seconds(1, &WAITS);
    let fell = OnDemandState::Failed(FELL.to_string());
    assert_eq!(stand.mark(NEXT), fell);
    stand.silent_minutes(5, &WAITS);
    assert_eq!(stand.mark(NEXT), silent("hotel"), "its machine is why it takes no request now");
    stand.says(&[], 30_000, 0);
    assert_eq!(stand.mark(NEXT), fell, "ten minutes from the fall");
    stand.pass(301);
    stand.says(&[], 30_000, 0);
    assert_eq!(stand.mark(NEXT), OnDemandState::Held);
}
