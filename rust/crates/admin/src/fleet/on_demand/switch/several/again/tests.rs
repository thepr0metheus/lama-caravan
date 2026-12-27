//! Who leaves a card is weighed again before the first of them stops (issue #755, the leftovers of the review of #751). A stop is not taken
//! back, and what it was decided by may be over: another group of the machine took its memory, or the settings of the one that waits changed.

use super::*;
use crate::tests::StandIn;

/// Two groups of the machine, each with one assembly on its card for longer than its slice and one that waits for the card: VLLM leaves for BIG,
/// which takes 40 GiB of the machine's memory, and SMALL for WIDE, which takes 20. 44 GiB are free: enough for either.
struct Neighbours {
    stand: Stand,
    /// The group of SMALL and WIDE, the second a pass goes over.
    second: String,
    /// The machine's word of now, as its scout answers it when it is asked.
    state: Arc<Mutex<Value>>,
    scout: StandIn,
}

impl Neighbours {
    const WAIT: [(&'static str, Option<f64>, usize, Option<f64>); 2] =
        [(cards::BIG, Some(1_000.0), 0, None), (cards::WIDE, Some(1_001.0), 0, None)];

    fn new(name: &str) -> Self {
        let stand = cards::stand(name);
        cards::group(&stand, 1, &[cards::VLLM, cards::BIG]);
        let second = cards::group(&stand, 0, &[cards::SMALL, cards::WIDE]);
        stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][cards::SMALL][OnDemandGroups::PLACED] = json!(0));
        let state: Arc<Mutex<Value>> = Arc::default();
        let said = Arc::clone(&state);
        let scout = StandIn::serving(move |_| StandIn::answer("200 OK", "", said.lock().unwrap().to_string().as_bytes()));
        let two = Self { stand, second, state, scout };
        for _ in 0..2 {
            two.reports(&[cards::VLLM, cards::SMALL], 20.0);
            two.stand.goes_on(1, &[]);
            two.stand.pass(60);
        }
        two.reports(&[cards::VLLM, cards::SMALL], 20.0);
        two
    }

    /// The machine with these on its cards and so much of its memory used: 23 000 MiB of the RTX 5090 are free and 8 000 of the RTX 3090.
    fn word(&self, running: &[&str], used_gb: f64) -> Value {
        let nodes = running.iter().map(|cell| json!({"id": cell, "running": true, "phase": "running", "pid": 7})).collect();
        let mut said = cards::payload(nodes, used_gb);
        (said["gpus"][0]["memoryFreeMiB"], said["gpus"][1]["memoryFreeMiB"]) = (json!(8_000), json!(23_000));
        (said["agentUrl"], said["controllerUrl"]) = (json!(self.scout.address()), json!("http://controller.test"));
        said
    }

    fn reports(&self, running: &[&str], used_gb: f64) {
        FleetReads::of(&self.stand.app).record(&self.word(running, used_gb), false).unwrap();
    }

    /// Both groups decided to change their card, and the first one did: the machine says so when it is asked, right after the start.
    fn first_changed(&self, used_gb: f64) {
        self.stand.goes_on(1, &Self::WAIT);
        assert!(
            matches!(self.second_lane().phase, SwapPhase::Draining { .. }),
            "both are about to change: {:?}",
            self.second_lane()
        );
        self.stand.goes_on(4, &Self::WAIT);
        assert_eq!(self.stand.hands.done(), [format!("stop {}", cards::VLLM), format!("start {}", cards::BIG)]);
        *self.state.lock().unwrap() = self.word(&[cards::BIG, cards::SMALL], used_gb);
        self.stand.ready();
        self.stand.goes_on(1, &Self::WAIT[1..]);
    }

    fn second_lane(&self) -> Lane {
        cards::lane(&self.stand, &self.second, 0)
    }
}

/// The reader's experiment on !1234: the first group's start took the memory both had counted on. The second stopped its own assembly all the
/// same, and the start it stopped it for was refused for the machine's memory. In the very pass of that start too: the pass read the machine
/// before it.
#[test]
fn nobody_stops_once_another_group_took_the_memory() {
    let two = Neighbours::new("memory-taken-beside");
    two.first_changed(56.0);
    two.stand.goes_on(5, &Neighbours::WAIT[1..]);
    assert_eq!(two.stand.hands.done().len(), 2, "SMALL is not stopped: {:?}", two.stand.hands.done());
    assert_eq!((holder_ids(&two.second_lane()), two.stand.mark(cards::SMALL)), (vec![cards::SMALL], rules::OnDemandState::Open));
    let lacks = json!([{"of": "ram", "needMiB": 20_480.0, "leftMiB": 10_240.0}]);
    assert_eq!(
        cards::said(&two.stand, &two.second, cards::WIDE)["waits"],
        json!({"reason": "no-room", "card": 0, "lacks": lacks, "without": [cards::SMALL]}),
        "8 GiB are free and SMALL holds 4, less the 2 of the machine"
    );
    assert_eq!(two.stand.mark(cards::WIDE), rules::OnDemandState::Held, "it waits, and hears no refusal");
}

/// The same with memory for both: the second changes right after the first, by the hold it had before.
#[test]
fn the_second_group_changes_too_where_the_memory_is_enough_for_both() {
    let two = Neighbours::new("memory-for-both");
    two.first_changed(30.0);
    assert_eq!(two.stand.hands.done().last(), Some(&format!("stop {}", cards::SMALL)), "in the pass of the first one's start");
    two.stand.goes_on(4, &Neighbours::WAIT[1..]);
    assert_eq!(two.stand.hands.done().last(), Some(&format!("start {}", cards::WIDE)));
}

/// The reader's reading of !1234: ON was to leave for NEXT, and LONE to stay beside it. The settings of NEXT were changed meanwhile, and what it
/// takes of the card is not known any more. It was started beside LONE, fell for the card's memory, and was remembered as one that does not
/// start on a card of its own. So while ON still answers, and once ON has stopped.
#[test]
fn settings_changed_as_the_card_is_freed_give_the_card_to_that_one_alone() {
    for stopped in [false, true] {
        let stand = Stand::crowded(&format!("changed-as-it-is-freed-{stopped}"), 14_000, 2_048);
        stand.goes_on(1, &[WAITS]);
        assert_eq!(stand.leavers(), [ON], "ON alone frees enough");
        if stopped {
            stand.goes_on(1, &[WAITS]);
            assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
        } else {
            stand.goes_on(3, &[WAITS, (ON, None, 1, None)]);
            assert_eq!(stand.hands.done(), Vec::<String>::new(), "ON answers");
        }
        stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["config"]["CTX_SIZE"] = json!("131072"));
        for _ in 0..4 {
            let left = [ON, LONE].map(|cell| (cell, !stand.hands.done().contains(&format!("stop {cell}"))));
            let on: Vec<(&str, i64)> =
                [(ON, 16_000), (LONE, 8_000)].into_iter().zip(left).filter(|(_, (_, on))| *on).map(|(run, _)| run).collect();
            stand.holds(&on);
            stand.goes_on(3, &[WAITS]);
        }
        let done = [format!("stop {ON}"), format!("stop {LONE}"), format!("start {NEXT}")];
        assert_eq!(stand.hands.done(), done, "once ON has stopped: {stopped}");
    }
}

/// NEXT goes beside the two, and its settings are saved anew in the second before its machine is asked: what it takes of the card is not known any
/// more, and it is not started beside anybody.
#[test]
fn settings_changed_before_a_start_beside_the_others_give_the_card_anew() {
    let stand = Stand::crowded("changed-before-it-joins", 30_000, 2_048);
    stand.takes(NEXT, 5_000, 2_048);
    stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
    stand.goes_on(1, &[WAITS]);
    let planned = |lane: &Lane| matches!(lane.phase, SwapPhase::Starting { ref to, asked: false, .. } if to == NEXT);
    assert!(planned(&stand.lane()), "{:?}", stand.lane());
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["config"]["CTX_SIZE"] = json!("131072"));
    stand.goes_on(1, &[WAITS]);
    assert_eq!((stand.hands.done(), stand.leavers()), (Vec::new(), vec![ON.to_string(), LONE.to_string()]));
}

#[test]
fn restoring_a_measurement_during_a_drain_spares_the_other_resident() {
    let stand = Stand::crowded("restored-during-drain", 14_000, 2_048);
    stand.changes(NEXT, "131072");
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers().len(), 2);
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["config"].as_object_mut().unwrap().remove("CTX_SIZE"));
    stand.goes_on(3, &[WAITS]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
}

#[test]
fn restoring_settings_after_the_first_stop_keeps_the_drain_in_progress() {
    let stand = Stand::crowded("restored-after-stop", 14_000, 2_048);
    stand.changes(NEXT, "131072");
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON, LONE]);
    let answer = stand.delayed_stop();
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["config"].as_object_mut().unwrap().remove("CTX_SIZE"));
    stand.goes_on(2, &[WAITS]);
    assert!(stand.lane().stopping.is_some());
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    super::super::delayed::finish(answer, Ok(()));
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("stop {LONE}")]);
}
