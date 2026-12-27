//! A stop that outlives its pass (#772). The switch owns the card until the machine answers, but never waits for that answer.

use super::reading::{Run, WAITS};
use super::*;
use crate::fleet::server_cells::BuildSave;
use crate::store::topology::Topology;
use crate::tests::StandIn;
use rules::{AppError, OnDemandState};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(10);

/// The reply to a stop under way, in the test's hand.
type Reply = (mpsc::Sender<Result<(), AppError>>, StopAsked);

impl Stand {
    /// ON has yielded to NEXT. The proxy has heard the hold, but the pass that sends the stop has not run yet.
    fn draining_now(name: &str) -> Self {
        let stand = Self::measured_pair(name, 1_000.0);
        stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
        stand.seconds(1, &WAITS);
        stand.pass(60);
        stand.says(&[Run(ON, 70, 101, Some(71))], 1_000, 0);
        stand.seconds(1, &WAITS);
        assert!(matches!(stand.lane().phase, SwapPhase::Draining { .. }));
        assert!(stand.hands.done().is_empty());
        stand
    }

    /// The machine answers the next stop only as the test says (`finish`): it holds both the reply and the clock.
    pub(super) fn next_stop_waits(&self) -> Reply {
        let (send, receive) = mpsc::channel();
        let stop = StopAsked::on_its_way(&self.app, move |_| receive.recv_timeout(LIMIT).unwrap());
        *self.hands.0.delayed.lock().unwrap() = Some(stop.clone());
        (send, stop)
    }

    /// The stop of ON is asked and not answered yet. The switch sees the reply only on its next pass.
    pub(super) fn delayed_stop(&self) -> Reply {
        let reply = self.next_stop_waits();
        self.seconds(1, &WAITS);
        assert_eq!(self.hands.done(), [format!("stop {ON}")]);
        reply
    }
}

pub(super) fn finish((send, stop): Reply, result: Result<(), AppError>) {
    send.send(result).unwrap();
    let until = Instant::now() + LIMIT;
    while stop.end(0.0).is_none() {
        assert!(Instant::now() < until, "the stop was answered");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn no_change_of_mind_opens_a_run_already_stopping() {
    for change in ["no demand", "off and on", "removed neighbour"] {
        let stand = Stand::draining_now(change);
        let answer = stand.delayed_stop();
        if change == "off and on" {
            stand.switch(false).unwrap();
            stand.seconds(2, &[]);
            assert!(matches!(stand.mark(ON), OnDemandState::Off(_)));
            assert!(stand.lane().stopping.is_some());
            stand.switch(true).unwrap();
        } else if change == "removed neighbour" {
            OnDemandGroups::of(&stand.app).remove(&json!({"groupId": stand.group(), "cellId": NEXT})).unwrap();
        }
        stand.seconds(3, &[]);
        assert_eq!(stand.mark(ON), OnDemandState::Held, "{change}");
        assert_eq!(stand.hands.done(), [format!("stop {ON}")], "{change}");
        finish(answer, Ok(()));
        stand.seconds(1, &[]);
        assert!(stand.lane().stopping.is_none(), "{change}");
        assert_eq!(stand.mark(ON), OnDemandState::Held, "the old report predates the stop");
    }
}

#[test]
fn a_failed_stop_rests_from_its_answer_even_when_the_pass_reads_it_later() {
    for off in [false, true] {
        let stand = Stand::draining_now("rest-after-answer");
        let answer = stand.delayed_stop();
        if off {
            stand.switch(false).unwrap();
            stand.seconds(1, &[]);
        }
        stand.pass(39);
        let ended = stand.app.now();
        finish(answer, Err(AppError::new("still up")));
        stand.seconds(5, &WAITS);
        assert_eq!(stand.swap().pause_until, ended + 30.0, "off: {off}");
        stand.seconds(24, &WAITS);
        assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    }
}

#[test]
fn silence_defers_both_a_drain_and_a_stop_after_switching_off() {
    for off in [false, true] {
        let stand = Stand::draining_now("silent-in-drain");
        if off {
            stand.switch(false).unwrap();
            stand.seconds(1, &[]);
            assert!(matches!(stand.lane().phase, SwapPhase::Leaving { .. }));
        }
        stand.pass(181);
        stand.seconds(4, &WAITS);
        assert!(stand.hands.done().is_empty(), "off: {off}");
        stand.says(&[Run(ON, 70, 300, Some(270))], 1_000, 0);
        stand.seconds(1, &WAITS);
        assert_eq!(stand.hands.done(), [format!("stop {ON}")], "heard again, off: {off}");
    }
}

/// Hold a real stop at the scout's HTTP door. Waiting in the pass would block all four operations and the second group's start.
#[test]
fn a_slow_stop_leaves_the_other_machine_and_the_groups_doors_free() {
    let stand = Stand::draining_now("slow-stop");
    let app = &stand.app;
    let (asked, stopping) = mpsc::channel();
    let (release, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    let scout = StandIn::scout("hotel", move |request| {
        if !request.starts_with("POST /api/llama-node/stop") {
            return StandIn::answer("404 Not Found", "", b"nothing here");
        }
        asked.send(()).unwrap();
        let _released = wait.lock().unwrap().recv_timeout(LIMIT + LIMIT);
        StandIn::answer("200 OK", "Content-Type: application/json\r\n", br#"{"ok":true}"#)
    });
    let mut other = cards::payload(vec![], 10.);
    other["host"] = json!({"id":"india","name":"india"});
    FleetReads::of(app).record(&other, false).unwrap();
    let config = json!({"MODEL_FILE":"other.gguf","MODEL_NAME":"other","DEVICE":"CUDA0"});
    ServerCells::of(app).fixture_slot("india", LAST, Some(&config), None, None).unwrap();
    let groups = OnDemandGroups::of(app);
    let id = groups.create(&json!({"hostId":"india","cards":[0],"cellIds":[LAST]})).unwrap()["group"]["id"].clone();
    app.admin.saving(|doc| Topology::of(doc).hosts()["hotel"]["agentUrl"] = json!(scout.address()));
    stand.pass(1);
    stand.proxy(&WAITS);
    std::thread::scope(|scope| {
        let (send, read) = mpsc::channel();
        scope.spawn(move || {
            OnDemandSwitch::of(app).tick();
            send.send(()).unwrap();
        });
        stopping.recv_timeout(LIMIT).unwrap();
        let began = Instant::now();
        let passed = read.recv_timeout(LIMIT).is_ok();
        if passed {
            groups.list_with_transfers("").unwrap();
            let save = BuildSave { config: Some(&config), values: Some(&json!({})), kept: true, ..BuildSave::default() };
            ServerCells::of(app).save_build("india", LAST, &save).unwrap();
            groups.switch(&json!({"groupId":id, "on":true})).unwrap();
            stand.seconds(2, &[(LAST, Some(995.), 0, None)]);
            assert_eq!(stand.hands.done(), [format!("start {LAST}")]);
            assert!(groups.lets_back("india", LAST).unwrap().is_some());
            assert_eq!(stand.mark(ON), OnDemandState::Held);
        }
        release.send(()).unwrap();
        assert!(passed, "the pass waited for the machine");
        assert!(began.elapsed() < LIMIT, "a door waited for the machine");
        let until = Instant::now() + LIMIT;
        while stand.lane().stopping.is_some() {
            assert!(Instant::now() < until, "the stop never finished");
            std::thread::sleep(Duration::from_millis(10));
            stand.seconds(1, &[]);
        }
    });
}

#[test]
fn removing_the_run_already_stopping_uses_the_same_stop() {
    let stand = Stand::draining_now("remove-already-stopping");
    let answer = stand.delayed_stop();
    let result = OnDemandGroups::of(&stand.app).remove(&json!({"groupId": stand.group(), "cellId": ON})).unwrap();
    assert_eq!(result["stopped"]["sent"], false);
    stand.seconds(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    finish(answer, Ok(()));
    stand.seconds(2, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
}
