//! Four rare faults of a group (issue #755): a start its machine makes already, two starts asked in one second, a model that falls as it
//! loads, and one a person stops then.

use super::reading::{Run, WAITS};
use super::*;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::on_demand::view::CellView;
use crate::tests::StandIn;

impl Stand {
    /// What the group sees of `cell` now.
    fn sees(&self, cell: &str) -> CellView {
        GroupView::all(&self.app).remove(0).cell(cell).unwrap().clone()
    }

    /// What the machine says of every start from now on.
    pub(super) fn answers_of_a_start(&self, said: Readiness) {
        *self.hands.0.ready.lock().unwrap() = Some(said);
    }

    fn failed(&self, words: &str) -> bool {
        self.mark(NEXT) == rules::OnDemandState::Failed(words.to_string())
    }

    /// NEXT's row in the group's list: why its requests wait.
    fn why(&self) -> Value {
        cards::said(self, &self.group(), NEXT)["waits"].clone()
    }

    pub(super) fn times(&self, what: &str) -> usize {
        self.hands.done().iter().filter(|said| *said == what).count()
    }

    /// NEXT is started by the group on the free card, and its machine took the start.
    pub(super) fn next_starts(name: &str) -> Self {
        let stand = Self::measured_pair(name, 1_000.0);
        stand.says(&[], 30_000, 0);
        stand.seconds(2, &WAITS);
        assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
        stand
    }

    /// ON had the card for longer than its slice and left it for NEXT, whose start its machine took.
    fn next_after_on(name: &str) -> Self {
        let stand = Self::measured_pair(name, 1_000.0);
        stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
        stand.seconds(1, &WAITS);
        stand.pass(60);
        stand.says(&[Run(ON, 70, 101, Some(71))], 1_000, 0);
        stand.seconds(2, &WAITS);
        stand.says(&[], 30_000, 0);
        stand.seconds(4, &WAITS);
        assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")]);
        stand
    }
}

pub(super) const FELL: &str = "CUDA error: out of memory";

/// A group and a person ask for one start in the same second, and the machine takes one of the two. The other's refusal takes nothing from it:
/// the cell is on its way until a report names its run, whichever of them was refused.
#[test]
fn a_refused_start_forgets_no_other_start_of_the_same_cell() {
    for (name, first_is_taken) in [("first", true), ("second", false)] {
        let stand = Stand::measured_pair(&format!("two-marks-{name}"), 1_000.0);
        stand.says(&[], 30_000, 0);
        let (first, second) = (stand.by_hand(NEXT), stand.by_hand(NEXT));
        let (taken, refused) = if first_is_taken { (first, second) } else { (second, first) };
        taken.taken(stand.app.now());
        assert!(stand.sees(NEXT).coming, "{name}");
        drop(refused);
        assert!(stand.sees(NEXT).coming, "{name}: the refused one takes nothing from the one that was taken");
        drop(stand.by_hand(NEXT));
        assert!(stand.sees(NEXT).coming, "{name}: nor does a third, asked later");
        stand.says(&[Run(NEXT, 71, 2, None)], 29_000, 0);
        stand.says(&[], 30_000, 0);
        assert!(!stand.sees(NEXT).coming, "{name}: negative: a report named its run, and no mark of it is left");
    }
}

/// A person starts a cell again as its group starts it: the machine takes the group's start and refuses the person's. The person's stands until it
/// is refused, and ends nothing of the group's.
#[test]
fn a_start_still_asked_keeps_the_cell_on_its_way_when_another_ends() {
    let stand = Stand::measured_pair("asked-still", 1_000.0);
    stand.says(&[], 30_000, 0);
    let asked = stand.by_hand(NEXT);
    let taken = stand.by_hand(NEXT);
    taken.taken(stand.app.now());
    stand.says(&[Run(NEXT, 71, 2, None)], 29_000, 0);
    stand.says(&[], 30_000, 0);
    assert!(stand.sees(NEXT).coming, "the first is still asked of the machine");
    drop(asked);
    assert!(!stand.sees(NEXT).coming, "negative: refused, it is over");
}

/// The machine that starts a cell already refuses a second start in English and says `underWay` beside it: a person reads it in their own language,
/// and the group takes it for the start it wanted. A refusal without the field is one, whatever its words say.
#[test]
fn a_start_under_way_already_is_a_key_for_a_person_and_a_start_for_the_group() {
    let stand = Stand::measured_pair("under-way", 1_000.0);
    let asked = |said: Value| {
        let row = |path: &str, status: &str, body: &Value| {
            (path.to_string(), status.to_string(), String::new(), body.to_string().into_bytes())
        };
        let scout = StandIn::table(vec![
            row("/api/pairing", "200 OK", &json!({"hostId":"hotel"})),
            row("/api/llama-node/start", "400 Bad Request", &said),
        ]);
        let mut report = stand.said(&[], 30_000, 0, 40.0);
        report["agentUrl"] = json!(scout.address());
        FleetReads::of(&stand.app).record(&report, false).unwrap();
        let person = CellOps::of(&stand.app).action(&json!({"cellId": NEXT, "action": "start", "force": true})).unwrap_err();
        let group = ScoutHands { app: &stand.app }.start(NEXT);
        (person.message, person.said.map(|said| said.key), group.map_err(|why| why.message))
    };
    let words = "startup already in progress for the cell";
    for (phase, key) in [
        ("resolving", "cellStartUnderWay"),
        ("downloading", "cellStartUnderWay"),
        ("loading", "cellStartUnderWay"),
        ("running", "cellStartRunsAlready"),
    ] {
        let said = asked(json!({"ok": false, "error": words, "underWay": true, "phase": phase}));
        assert_eq!(said, (format!("hotel: {words}"), Some(key), Ok(())), "{phase}");
    }
    let refused = asked(json!({"ok": false, "error": words}));
    assert_eq!(refused, (format!("hotel: {words}"), None, Err(format!("hotel: {words}"))), "negative: no field, no key");
}

/// Trap 11: a scout of before refuses the second start in English words and nothing else. That a run of it is there, or on its way, is the start
/// this one came after: the group waits for it.
#[test]
fn a_refused_start_whose_run_is_there_is_waited_for() {
    for (name, run) in [("loads", Readiness::NotYet), ("comes", Readiness::Coming), ("ready", Readiness::Ready(None))] {
        let stand = Stand::measured_pair(&format!("refused-and-there-{name}"), 1_000.0);
        stand.says(&[], 30_000, 0);
        stand.hands.0.starts.lock().unwrap().push_back(Err("startup already in progress for the cell".to_string()));
        stand.answers_of_a_start(run);
        stand.seconds(2, &WAITS);
        assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "{name}: its requests wait");
        stand.answers_of_a_start(Readiness::Ready(None));
        stand.seconds(1, &WAITS);
        assert_eq!(stand.mark(NEXT), rules::OnDemandState::Open, "{name}");
        assert_eq!(stand.hands.done(), [format!("start {NEXT}")], "{name}: one start");
    }
    let stand = Stand::measured_pair("refused-and-gone", 1_000.0);
    stand.says(&[], 30_000, 0);
    stand.hands.0.starts.lock().unwrap().push_back(Err("model file not found".to_string()));
    stand.answers_of_a_start(Readiness::Lost);
    stand.seconds(2, &WAITS);
    assert!(stand.failed("model file not found"), "negative: refused, and there is none");
}

/// Error 2: its machine loads NEXT already — started by a person, by an agent, by the machine itself after a fall. A request that comes waits, and
/// goes the moment the machine says it ready, not at its next report. The group asks for no start, and its journal says no swap.
#[test]
fn a_start_the_group_did_not_ask_is_waited_for() {
    let stand = Stand::measured_pair("not-asked", 1_000.0);
    stand.says(&[Run(NEXT, 71, 5, None)], 20_000, 0);
    stand.seconds(1, &[]);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "it loads: a request waits in its queue, and is not sent to it");
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "nobody waits for it");
    stand.seconds(3, &WAITS);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
    let why = stand.why();
    assert_eq!((&why["reason"], &why["card"], &why["expectSeconds"]), (&json!("starting"), &json!(0), &json!(30.0)), "{why}");
    let swap = stand.swap();
    assert!(!swap.starting(), "it is no start of the group's, and holds up none on another card");
    let views = GroupView::all(&stand.app);
    let mut neighbour = views[0].clone();
    neighbour.group.id = "g-other".to_string();
    let swaps = BTreeMap::from([(views[0].group.id.clone(), swap)]);
    assert_eq!(MachineStarts::of(&views, &neighbour, &swaps).count, 0);
    stand.answers_of_a_start(Readiness::Ready(Some(0)));
    stand.seconds(1, &WAITS);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Open, "a second after, by the report of before");
    assert_eq!(holder_ids(&stand.lane()), [NEXT]);
    stand.seconds(3, &[(NEXT, Some(995.0), 2, None)]);
    assert_eq!(
        stand.mark(NEXT),
        rules::OnDemandState::Open,
        "a request that still waits for its place there does not close it by that report"
    );
    assert_eq!((stand.hands.done(), stand.swap().history.len()), (Vec::new(), 0));
}

/// It comes to nothing: its requests hear why, and the journal of the group says no swap.
#[test]
fn a_start_the_group_did_not_ask_that_fails_is_told_to_its_requests() {
    let stand = Stand::measured_pair("not-asked-and-fails", 1_000.0);
    stand.says(&[Run(NEXT, 71, 5, None)], 20_000, 0);
    stand.seconds(2, &WAITS);
    assert!(stand.lane().adopted());
    stand.answers_of_a_start(Readiness::Failed(FELL.to_string()));
    stand.seconds(1, &WAITS);
    assert!(stand.failed(FELL), "{:?}", stand.mark(NEXT));
    assert_eq!((stand.hands.done(), stand.swap().history.len()), (Vec::new(), 0));
}

/// A person starts NEXT and stops it as it loads, and nobody waits for it. A request that comes then waits its turn: a report names no run of it, though
/// no pass took it off the card yet, and the outputs are written with that word at once. The stand sent twenty requests to a model that was no more.
#[test]
fn one_that_stopped_as_it_loaded_is_not_open() {
    let stand = Stand::measured_pair("stopped-for-nobody-to-see", 1_000.0);
    stand.says(&[Run(NEXT, 71, 2, None)], 20_000, 0);
    stand.seconds(2, &[]);
    assert_eq!(holder_ids(&stand.lane()), [NEXT]);
    stand.says(&[], 30_000, 0);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "before the next pass");
    stand.seconds(1, &[]);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "and after it");
}

/// The outputs are written past the switch too: after a report, after a save of the board. The next pass puts right what they say, though it says what
/// it said at its own last write.
#[test]
fn a_mark_somebody_else_wrote_is_put_right() {
    let stand = Stand::measured_pair("written-past-the-switch", 1_000.0);
    let model = |name: &str| json!({"id": name, "caravan": {"state": "stopped", "copies": []}});
    let mut said = stand.said(&[], 30_000, 0, 40.0);
    (said["agentUrl"], said["entryModels"]) = (json!("http://127.0.0.1:8092"), json!([model("sierra-a"), model("sierra-b")]));
    FleetReads::of(&stand.app).record(&said, false).unwrap();
    assert!(stand.app.cells_follow.idle(std::time::Duration::from_secs(10)), "the report's own write ends");
    let written = || {
        let config = crate::proxies::config::ProxiesConfig::of(&stand.app).load().unwrap();
        let outputs =
            config["routers"].as_array().unwrap().iter().flat_map(|router| router["outputs"].as_array().unwrap().clone());
        outputs.into_iter().find(|out| out["upstreamModel"] == "sierra-b").unwrap()["onDemand"]["state"].clone()
    };
    let switch = OnDemandSwitch::of(&stand.app);
    switch.publish();
    assert_eq!(written(), json!("held"));
    stand.switch(false).unwrap();
    crate::topology::RouterOutputs::follow(&stand.app);
    assert_eq!(written(), json!("off"), "a save of the board wrote it");
    stand.switch(true).unwrap();
    assert_eq!(written(), json!("held"));
}

/// Somebody else's write comes right after the pass's own, and the file says theirs: the next pass writes its own again.
#[test]
fn a_write_that_comes_right_after_the_pass_s_own_is_put_right_too() {
    struct Overtaken<'app>(&'app App, Arc<Mutex<usize>>);
    impl CardHands for Overtaken<'_> {
        fn stop(&self, _: &str, _: &str) -> StopAsked {
            StopAsked::over(Ok(()))
        }
        fn can_start(&self, _: &str, _: u32) -> Result<(), rules::AppError> {
            Ok(())
        }
        fn start(&self, _: &str) -> Result<(), rules::AppError> {
            Ok(())
        }
        fn start_passes(&self, _: &str, _: &OtherPasses) -> Result<(), rules::AppError> {
            Ok(())
        }
        fn readiness(&self, _: &str, _: &str) -> Readiness {
            Readiness::Silent
        }
        fn publish(&self) {
            *self.1.lock().unwrap() += 1;
            self.0.outputs.wrote(BTreeMap::new(), &[], self.0.now());
        }
        fn report(&self, _: &str) {}
    }
    let stand = Stand::measured_pair("overtaken", 1_000.0);
    assert!(stand.app.cells_follow.idle(std::time::Duration::from_secs(10)), "the reports' own write ends");
    stand.app.outputs.wrote(BTreeMap::new(), &[], stand.app.now());
    let writes = Arc::new(Mutex::new(0));
    let switch = OnDemandSwitch::with_hands(&stand.app, Box::new(Overtaken(&stand.app, Arc::clone(&writes))));
    switch.publish();
    switch.publish();
    assert_eq!(*writes.lock().unwrap(), 2);
}

/// The same with nobody waiting: open once the machine reports it ready.
#[test]
fn a_run_that_loads_opens_once_it_is_ready() {
    let stand = Stand::measured_pair("loads-for-nobody", 1_000.0);
    for (up, ready, state) in [(5, None, rules::OnDemandState::Held), (9, Some(1), rules::OnDemandState::Open)] {
        stand.says(&[Run(NEXT, 71, up, ready)], 20_000, 0);
        // Immediately after a controller restart there is no swap yet (#772).
        stand.app.on_demand.swaps().clear();
        assert_eq!(stand.mark(NEXT), state, "before the first pass, up for {up} s");
        stand.seconds(1, &[]);
        assert_eq!(stand.mark(NEXT), state, "up for {up} s");
    }
}

/// Error 2, the fall that heals: it fell once, its machine starts it again by itself, and its requests wait through both.
#[test]
fn one_that_fell_once_is_waited_for() {
    let stand = Stand::next_starts("fell-once");
    stand.answers_of_a_start(Readiness::NotYet);
    stand.seconds(20, &WAITS);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
    stand.answers_of_a_start(Readiness::Ready(Some(0)));
    stand.seconds(1, &WAITS);
    assert_eq!((stand.mark(NEXT), stand.hands.done()), (rules::OnDemandState::Open, vec![format!("start {NEXT}")]));
}

/// Trap 6: it falls every time. After the second fall in a row its requests hear why, for ten minutes and not for half a one; nobody is taken off
/// the card for it meanwhile, and the group does not start it for nobody.
#[test]
fn one_that_fell_twice_is_refused_for_long_and_takes_nobody_off() {
    let stand = Stand::next_after_on("fell-twice");
    stand.says(&[Run(NEXT, 71, 1, None)], 20_000, 0);
    stand.answers_of_a_start(Readiness::FellAgain(FELL.to_string()));
    stand.seconds(1, &WAITS);
    assert!(stand.failed(FELL), "{:?}", stand.mark(NEXT));
    let until = stand.app.now() as i64 + 600;
    stand.seconds(1, &WAITS);
    assert!(stand.failed(FELL), "the report of before it fell names a run that is over");
    assert_eq!(stand.why(), json!({"reason": "failed", "error": FELL, "retryAt": until}));
    let mark = || OnDemandSwitch::of(&stand.app).marks()[&stand.output(NEXT)].clone();
    assert_eq!(mark()["retryAt"], json!(until), "a program hears it by the proxy: {}", mark());
    stand.answers_of_a_start(Readiness::NotYet);
    for minute in 0..9 {
        stand.pass(60);
        stand.says(&[Run(ON, 72, 120 + 60 * minute, Some(100 + 60 * minute))], 1_000, 0);
        stand.seconds(1, &WAITS);
        assert!(stand.failed(FELL), "the minute {minute}");
    }
    assert_eq!(stand.times(&format!("stop {ON}")), 1, "{:?}", stand.hands.done());
    stand.pass(60);
    stand.says(&[Run(ON, 72, 700, Some(680))], 1_000, 0);
    stand.seconds(4, &WAITS);
    assert_eq!(stand.times(&format!("stop {ON}")), 2, "negative: ten minutes later it is tried again");
}

/// What lifts that refusal at once: new settings, a run that is ready, and a start somebody makes after it. Not its machine's own next attempt,
/// which is the third in the row.
#[test]
fn a_long_refusal_ends_with_what_may_have_mended_it() {
    let failed = |name: &str| {
        let stand = Stand::next_starts(&format!("lifted-{name}"));
        stand.answers_of_a_start(Readiness::FellAgain(FELL.to_string()));
        stand.seconds(1, &WAITS);
        assert!(stand.failed(FELL), "{name}");
        stand.answers_of_a_start(Readiness::NotYet);
        stand.pass(2);
        stand
    };
    let loads = |stand: &Stand, falls: i64| {
        let mut said = stand.said(&[Run(NEXT, 73, 1, None)], 20_000, 0, 40.0);
        if falls > 0 {
            said["llamaNodes"][0]["crash"] = json!({"count": falls, "failedInRow": falls, "retryTry": falls + 1, "reason": FELL});
        }
        FleetReads::of(&stand.app).record(&said, false).unwrap();
        stand.seconds(1, &WAITS);
    };
    let stand = failed("third-attempt");
    loads(&stand, 2);
    assert!(stand.failed(FELL), "negative: the third start in the row lifts nothing by itself");
    stand.says(&[Run(NEXT, 73, 9, Some(1))], 20_000, 0);
    stand.seconds(1, &WAITS);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Open, "it got ready after all");

    let stand = failed("by-hand");
    loads(&stand, 0);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "a person started it, and its requests wait for that start");

    let stand = failed("new-settings");
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["config"]["CTX_SIZE"] = json!("8192"));
    stand.seconds(1, &WAITS);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
}

/// NEXT did not get ready in the forty-five minutes a start may take: its files were copied for five of them. Its run is still there, and that it loads
/// does not say the refusal is over; the refusal over, its requests wait for that run, as long as it may take from its own beginning.
#[test]
fn a_start_over_its_limit_is_refused_once() {
    let stand = Stand::next_starts("over-its-limit");
    let loads = |seconds: i64| {
        stand.says(&[Run(NEXT, 71, seconds, None)], 20_000, 0);
        stand.seconds(1, &WAITS);
    };
    let begun = 40 * 60;
    stand.pass(45 * 60);
    loads(begun);
    assert!(matches!(stand.mark(NEXT), rules::OnDemandState::Failed(_)), "{:?}", stand.lane());
    let until = json!(stand.app.now() as i64 + 30);
    for past in [6, 12, 18] {
        stand.pass(5);
        loads(begun + past);
        assert_eq!(stand.why()["retryAt"], until, "{past} s later");
    }
    assert_eq!(stand.swap().history.len(), 1, "{:?}", stand.swap().history);
    stand.pass(15);
    loads(begun + 34);
    assert_eq!((stand.mark(NEXT), stand.lane().adopted()), (rules::OnDemandState::Held, true));
    stand.pass(5 * 60 - 34);
    loads(begun + 5 * 60);
    assert!(matches!(stand.mark(NEXT), rules::OnDemandState::Failed(_)), "forty-five minutes of its own: {:?}", stand.lane());
}

/// ON fell on its card, and its machine starts it again by itself. It is not on the card until it is ready, and its turn begins then.
#[test]
fn one_started_again_on_its_card_has_its_turn_anew() {
    let stand = Stand::measured_pair("again-on-its-card", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 20_000, 0);
    stand.seconds(1, &[]);
    assert_eq!(holder_ids(&stand.lane()), [ON]);
    let waits = [(ON, Some(1_000.0), 0, None)];
    stand.pass(60);
    stand.says(&[Run(ON, 71, 2, None)], 20_000, 0);
    stand.seconds(20, &waits);
    assert!(stand.lane().adopted(), "{:?}", stand.lane());
    assert_eq!(holder_ids(&stand.lane()), Vec::<&str>::new());
    stand.answers_of_a_start(Readiness::Ready(Some(0)));
    stand.seconds(1, &waits);
    assert_eq!((stand.lane().held(ON), stand.mark(ON)), (Some(stand.app.now()), rules::OnDemandState::Open));
}

/// Trap 8: the group chose GPU 1 and wrote it down, and the machine went on with a run of before on GPU 0. The card it stands on is the one that
/// opens; the other is free for the next.
#[test]
fn the_card_a_run_stands_on_is_the_one_that_opens() {
    let stand = cards::stand("stands-elsewhere");
    let desk = OnDemandGroups::of(&stand.app);
    let body =
        json!({"hostId": "hotel", "cards": [0, 1], "cellIds": [cards::SMALL, cards::WIDE], "sliceMinutes": 1, "waitSeconds": 10});
    let id = desk.create(&body).unwrap()["group"]["id"].as_str().unwrap().to_string();
    desk.switch(&json!({"groupId": id, "on": true})).unwrap();
    stand.seconds(2, &[(cards::SMALL, Some(995.0), 0, None)]);
    let chosen = stand.swap().lane_of(cards::SMALL).unwrap().0;
    let real = 1 - chosen;
    assert_eq!(cards::placed(&stand, cards::SMALL), json!(chosen));
    stand.answers_of_a_start(Readiness::Ready(Some(real)));
    stand.seconds(1, &[(cards::SMALL, Some(995.0), 0, None)]);
    assert_eq!(holder_ids(&cards::lane(&stand, &id, real)), [cards::SMALL]);
    let left = cards::lane(&stand, &id, chosen);
    assert_eq!((left.phase.clone(), holder_ids(&left)), (SwapPhase::Steady, Vec::new()));
    assert_eq!(cards::placed(&stand, cards::SMALL), json!(real));
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Open);
    assert_eq!(stand.swap().history.back().unwrap()["card"], json!(real));
}

/// A pair opens on its first card, whichever of its two the machine names. And a card of no group's here opens to nobody: the one the group chose does.
#[test]
fn a_run_found_elsewhere_moves_no_pair_and_opens_no_card_outside_the_group() {
    let stand = train_queue("pair-found-on-its-second");
    stand.seconds(2, &[(ON, Some(995.0), 0, None)]);
    stand.answers_of_a_start(Readiness::Ready(Some(0)));
    stand.seconds(1, &[(ON, Some(995.0), 0, None)]);
    let swap = stand.swap();
    assert_eq!(swap.holds(ON).map(|(card, _)| card), Some(1), "{:?}", swap.lanes);

    let stand = cards::stand("found-outside");
    let id = cards::group(&stand, 1, &[cards::SMALL]);
    stand.seconds(2, &[(cards::SMALL, Some(995.0), 0, None)]);
    stand.answers_of_a_start(Readiness::Ready(Some(0)));
    stand.seconds(1, &[(cards::SMALL, Some(995.0), 0, None)]);
    let lanes = stand.app.on_demand.swap_of(&id).lanes;
    assert_eq!((lanes.keys().copied().collect::<Vec<_>>(), holder_ids(&lanes[&1])), (vec![1], vec![cards::SMALL]));
    assert_eq!(cards::placed(&stand, cards::SMALL), json!(1));
}

/// Pairs leave and are left for by a rule of their own: what a pair gives back of one card nobody knows, and one a person started meanwhile needs
/// both of its cards still.
#[test]
fn pairs_and_the_single_go_by_the_rule_of_pairs() {
    let stand = train_queue("pair-leaves");
    let waits = [(cards::SMALL, Some(995.0), 0, None)];
    cards::report_with_card(&stand, &[ON], 10.0, Some((1, 1_000.0)));
    stand.seconds(1, &[]);
    stand.pass(60);
    cards::report_with_card(&stand, &[ON], 10.0, Some((1, 1_000.0)));
    stand.seconds(3, &waits);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "{:?}", stand.swap().lanes);

    let stand = train_queue("pair-started-by-hand");
    let waits = [(NEXT, Some(995.0), 0, None)];
    cards::report(&stand, &[cards::SMALL], 10.0);
    stand.seconds(1, &[]);
    stand.pass(60);
    cards::report(&stand, &[cards::SMALL], 10.0);
    stand.seconds(1, &waits);
    assert!(stand.swap().lanes.values().any(|lane| matches!(lane.phase, SwapPhase::Draining { .. })), "{:?}", stand.swap().lanes);
    let _asked = stand.by_hand(NEXT);
    stand.seconds(3, &waits);
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL)], "GPU 1 is NEXT's second card");
}

/// WIDE waits for a card, and BIG is held to give it GPU 1; then a person starts WIDE on GPU 0. Nobody leaves for one that loads already: BIG stays.
/// Where BIG is gone by then, WIDE is not started on the card it left: it is waited for where it loads. Two cards never start it at once.
#[test]
fn one_started_on_another_card_takes_nobody_off() {
    for in_time in [true, false] {
        let stand = cards::stand(&format!("started-elsewhere-{in_time}"));
        let desk = OnDemandGroups::of(&stand.app);
        let body = json!({"hostId": "hotel", "cards": [0, 1], "cellIds": [cards::SMALL, cards::BIG, cards::WIDE], "sliceMinutes": 1,
            "waitSeconds": 10});
        let id = desk.create(&body).unwrap()["group"]["id"].as_str().unwrap().to_string();
        desk.switch(&json!({"groupId": id, "on": true})).unwrap();
        let run = |cell: &str, pid: i64, up: i64| json!({"id": cell, "running": true, "phase": "running", "pid": pid, "pids": [pid], "uptimeSec": up});
        let reports = |big: bool, wide: bool| {
            let long = stand.app.now() as i64 - 100;
            let mut nodes = vec![run(cards::SMALL, 71, long)];
            nodes.extend(big.then(|| run(cards::BIG, 72, long)));
            nodes.extend(wide.then(|| run(cards::WIDE, 73, 2)));
            if wide {
                nodes.last_mut().unwrap()["loading"] = json!(true);
            }
            let mut said = cards::payload(nodes, if big { 48.0 } else { 8.0 });
            said["computeApps"] =
                json!([{"gpuUuid": "GPU-0", "pid": 71, "usedMiB": 9_000}, {"gpuUuid": "GPU-1", "pid": 72, "usedMiB": 31_000}]);
            said["gpus"][0]["memoryFreeMiB"] = json!(5_000);
            said["gpus"][1]["memoryFreeMiB"] = json!(if big { 1_000 } else { 32_000 });
            FleetReads::of(&stand.app).record(&said, false).unwrap();
        };
        let waits = [(cards::WIDE, Some(995.0), 0, None), (cards::SMALL, None, 1, None)];
        stand.answers_of_a_start(Readiness::NotYet);
        reports(true, false);
        stand.seconds(1, &waits);
        stand.pass(60);
        reports(true, false);
        stand.seconds(1, &waits);
        assert!(matches!(cards::lane(&stand, &id, 1).phase, SwapPhase::Draining { .. }), "{:?}", cards::lane(&stand, &id, 1));
        if !in_time {
            stand.seconds(1, &waits);
            stand.pass(1);
        }
        reports(in_time, true);
        for _ in 0..6 {
            stand.seconds(1, &waits);
            let moving = stand.swap().lanes.values().filter(|lane| lane.moving().contains(&cards::WIDE)).count();
            assert!(moving <= 1, "{:?}", stand.swap().lanes);
        }
        let gone = if in_time { Vec::new() } else { vec![format!("stop {}", cards::BIG)] };
        assert_eq!(stand.hands.done(), gone);
        assert!(cards::lane(&stand, &id, 0).adopted(), "{:?}", stand.swap().lanes);
        assert_eq!((cards::lane(&stand, &id, 1).phase, stand.mark(cards::WIDE)), (SwapPhase::Steady, rules::OnDemandState::Held));
        stand.answers_of_a_start(Readiness::Ready(Some(0)));
        stand.seconds(1, &waits);
        assert_eq!(holder_ids(&cards::lane(&stand, &id, 0)), [cards::SMALL, cards::WIDE]);
        assert_eq!(stand.mark(cards::WIDE), rules::OnDemandState::Open);
    }
}

const STOPPED: &str = "c0a1b2c3e was stopped while it was loading";

/// Error 4: a person stops NEXT as the group starts it. In a few seconds its requests hear so, and the card is the next one's; before, both waited
/// for the forty-five minutes a start may take.
#[test]
fn one_stopped_as_it_loads_is_noticed_in_seconds() {
    let stand = Stand::measured_pair("stopped", 1_000.0).with_lone();
    let both = [WAITS[0], (LONE, Some(999.0), 0, None)];
    stand.says(&[], 10_000, 0);
    stand.seconds(3, &both);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")], "the card has room for one of the two");
    stand.answers_of_a_start(Readiness::Stopped);
    stand.seconds(5, &both);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "a person who starts a model again stops it first");
    stand.seconds(1, &both);
    assert!(stand.failed(STOPPED), "{:?}", stand.mark(NEXT));
    let until = stand.app.now() as i64 + 30;
    assert_eq!(stand.why(), json!({"reason": "failed", "error": STOPPED, "stopped": true, "retryAt": until}));
    let mark = OnDemandSwitch::of(&stand.app).marks()[&stand.output(NEXT)].clone();
    let said = (&mark["state"], &mark["stopped"], &mark["retryAt"]);
    assert_eq!(said, (&json!("failed"), &json!(true), &Value::Null), "a program hears it by the proxy: {mark}");
    assert_eq!(
        stand.app.on_demand.failures(),
        BTreeMap::new(),
        "a person's stop is no failure of the version it was put on (#760)"
    );
    stand.answers_of_a_start(Readiness::NotYet);
    stand.pass(1);
    stand.says(&[], 10_000, 0);
    stand.seconds(2, &both);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}"), format!("start {LONE}")], "the card is the next one's");
}

/// Trap 5: the group does not start for nobody what a person stopped. A request does, once the refusal is over, as it ever did; and the settings
/// are not held against it, though what it takes of the card is unknown.
#[test]
fn one_a_person_stopped_is_started_by_a_request_alone() {
    let stand = Stand::measured_pair("stopped-for-nobody", 1_000.0);
    stand.says(&[], 30_000, 0);
    stand.seconds(2, &[]);
    assert_eq!(stand.hands.done(), [format!("start {ON}")], "for nobody, in the group's order");
    stand.answers_of_a_start(Readiness::Stopped);
    stand.seconds(6, &[]);
    assert!(matches!(stand.mark(ON), rules::OnDemandState::Failed(_)));
    stand.answers_of_a_start(Readiness::Ready(None));
    for _ in 0..10 {
        stand.pass(60);
        stand.says(&[Run(NEXT, 71, 100, Some(90))], 20_000, 0);
        stand.seconds(2, &[]);
    }
    assert_eq!(stand.times(&format!("start {ON}")), 1, "{:?}", stand.hands.done());
    stand.seconds(3, &[(ON, Some(1_600.0), 0, None)]);
    assert_eq!(stand.times(&format!("start {ON}")), 2, "negative: a request of it waits");

    for (name, said, seconds) in [("stopped", Readiness::Stopped, 6), ("fell-twice", Readiness::FellAgain(FELL.to_string()), 1)] {
        let stand = Stand::next_starts(&format!("asked-once-{name}"));
        stand.answers_of_a_start(said);
        stand.seconds(seconds, &WAITS);
        assert!(matches!(stand.mark(NEXT), rules::OnDemandState::Failed(_)), "{name}");
        stand.answers_of_a_start(Readiness::Ready(None));
        for minute in 1..=12 {
            stand.pass(60);
            stand.says(&[Run(ON, 72, 62 * minute, Some(62 * minute - 10))], 20_000, 0);
            stand.seconds(2, &[]);
        }
        assert_eq!(
            stand.times(&format!("start {NEXT}")),
            1,
            "{name}: a request started it, and none waits: {:?}",
            stand.hands.done()
        );
    }

    let stand = Stand::next_starts("stopped-of-unknown-size");
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["config"]["CTX_SIZE"] = json!("8192"));
    stand.answers_of_a_start(Readiness::Stopped);
    stand.seconds(6, &WAITS);
    assert!(stand.failed(STOPPED));
    stand.pass(100);
    stand.says(&[Run(ON, 70, 100, Some(90))], 1_000, 0);
    stand.seconds(1, &WAITS);
    assert!(!stand.failed(STOPPED), "the stop said nothing of its settings, and ON leaves for it: {:?}", stand.mark(NEXT));
}

/// Trap 3: the machine is silent as NEXT loads. Silence says neither that somebody stopped it nor that nobody did; one answer without it is no fact
/// yet, and the second is, however long the machine was silent between the two.
#[test]
fn a_silent_machine_says_nothing_of_a_stop() {
    let stand = Stand::next_starts("silent-as-it-loads");
    for said in [Readiness::Silent, Readiness::NotYet, Readiness::Silent] {
        stand.answers_of_a_start(said);
        stand.seconds(20, &WAITS);
        assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
    }
    stand.answers_of_a_start(Readiness::Ready(None));
    stand.seconds(1, &WAITS);
    assert_eq!((stand.mark(NEXT), stand.times(&format!("start {NEXT}"))), (rules::OnDemandState::Open, 1));

    let stand = Stand::next_starts("silent-after-a-stop");
    stand.answers_of_a_start(Readiness::Stopped);
    stand.seconds(1, &WAITS);
    stand.answers_of_a_start(Readiness::Silent);
    stand.seconds(20, &WAITS);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "one answer is no fact");
    stand.answers_of_a_start(Readiness::Stopped);
    stand.seconds(1, &WAITS);
    assert!(stand.failed(STOPPED), "{:?}", stand.mark(NEXT));

    let stand = Stand::next_starts("gone-and-back");
    for back in [Readiness::NotYet, Readiness::Coming, Readiness::NotYet, Readiness::Coming] {
        stand.answers_of_a_start(Readiness::Stopped);
        stand.seconds(4, &WAITS);
        stand.answers_of_a_start(back);
        stand.seconds(1, &WAITS);
    }
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "a run seen between the two begins the count anew");
}

/// Trap 4: a person presses «Stop» and «Start» again a moment later. Their start is asked of the machine for as long as the machine takes, and the
/// requests hear no refusal meanwhile. The machine that refuses it leaves the stop as it is.
#[test]
fn one_started_again_by_hand_is_waited_for() {
    for (name, takes) in [("again-by-hand", true), ("refused-by-hand", false)] {
        let stand = Stand::next_starts(name);
        stand.answers_of_a_start(Readiness::Stopped);
        stand.seconds(3, &WAITS);
        let asked = stand.by_hand(NEXT);
        stand.seconds(12, &WAITS);
        assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "{name}: the machine was asked for it");
        if !takes {
            drop(asked);
            stand.seconds(6, &WAITS);
            assert!(stand.failed(STOPPED), "negative: {:?}", stand.mark(NEXT));
            continue;
        }
        asked.taken(stand.app.now());
        stand.answers_of_a_start(Readiness::NotYet);
        stand.seconds(20, &WAITS);
        stand.answers_of_a_start(Readiness::Ready(None));
        stand.seconds(1, &WAITS);
        assert_eq!((stand.mark(NEXT), stand.hands.done()), (rules::OnDemandState::Open, vec![format!("start {NEXT}")]));
    }
    let stand = Stand::next_starts("stopped-again-by-hand");
    stand.answers_of_a_start(Readiness::Stopped);
    stand.seconds(3, &WAITS);
    stand.by_hand(NEXT).taken(stand.app.now());
    stand.seconds(6, &WAITS);
    assert!(stand.failed(STOPPED), "that start was taken, and stopped as the one before it: {:?}", stand.mark(NEXT));
}

/// Trap 2: the machine's program was started again as it copied NEXT's files. Nobody there goes on with that start, and nobody stopped it: the
/// request that waits has it started again, and hears no refusal. The journal says why there were two.
#[test]
fn a_start_lost_with_the_machines_program_is_made_again() {
    let stand = Stand::next_starts("lost");
    stand.answers_of_a_start(Readiness::Lost);
    for second in 1..=9 {
        stand.seconds(1, &WAITS);
        assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "the second {second}");
    }
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "the rule gives the card anew");
    let words = "its machine lost the start: the program there was started again";
    assert_eq!(stand.swap().history.back().unwrap()["error"], json!(words));
    stand.pass(1);
    stand.says(&[], 30_000, 0);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.times(&format!("start {NEXT}")), 2);
    stand.seconds(4, &WAITS);
    assert!(stand.swap().starting(), "the second start has seconds of its own: {:?}", stand.lane());
    stand.answers_of_a_start(Readiness::Ready(None));
    stand.seconds(1, &WAITS);
    assert_eq!((stand.mark(NEXT), stand.times(&format!("start {NEXT}"))), (rules::OnDemandState::Open, 2));
}

/// Trap 2 on the stand: the last report of the program that is gone says NEXT's files are on their way still. That start is over, and the machine is
/// asked for its word at once: the request waited for the next beat, up to a minute, as if the start went on.
#[test]
fn a_lost_start_waits_for_no_beat_of_its_machine() {
    let stand = Stand::next_starts("lost-as-it-copied");
    stand.pass(1);
    let mut said = stand.said(&[], 30_000, 0, 40.0);
    said["llamaNodes"] = json!([{"id": NEXT, "running": false, "phase": "downloading"}]);
    FleetReads::of(&stand.app).record(&said, false).unwrap();
    stand.seconds(1, &WAITS);
    stand.answers_of_a_start(Readiness::Lost);
    let before = stand.hands.asked();
    stand.seconds(8, &WAITS);
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "the start is let go of");
    assert_eq!(stand.hands.asked(), before + 1, "and the machine is asked what it does now");
    stand.says(&[], 30_000, 0);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.times(&format!("start {NEXT}")), 2);
}

/// Trap 11: a scout of before names no run, and cannot say who was stopped. The group's own start is waited for as ever. One it did not ask is let
/// go of, and the request that waits has it started.
#[test]
fn a_machine_of_before_says_nothing_of_a_stop() {
    let stand = Stand::next_starts("absent-own");
    stand.answers_of_a_start(Readiness::Absent);
    stand.seconds(60, &WAITS);
    assert_eq!((stand.mark(NEXT), stand.hands.done().len()), (rules::OnDemandState::Held, 1));
    assert!(stand.swap().starting() && stand.swap().history.is_empty(), "it is the same start still: {:?}", stand.lane());

    let stand = Stand::measured_pair("absent-not-asked", 1_000.0);
    stand.report_nodes(vec![json!({"id": NEXT, "running": false, "phase": "downloading"})], 40.0, Some(30_000.0));
    stand.answers_of_a_start(Readiness::NotYet);
    stand.seconds(10, &WAITS);
    assert!(stand.lane().adopted(), "{:?}", stand.lane());
    stand.answers_of_a_start(Readiness::Absent);
    stand.seconds(5, &WAITS);
    for second in 6..=9 {
        stand.seconds(1, &WAITS);
        assert_eq!(stand.lane().phase, SwapPhase::Steady, "the second {second}: the report of before names a start that is gone");
    }
    assert_eq!(stand.hands.done(), Vec::<String>::new());
    stand.answers_of_a_start(Readiness::NotYet);
    stand.pass(1);
    stand.report_nodes(Vec::new(), 40.0, Some(30_000.0));
    stand.seconds(2, &WAITS);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
    assert!(stand.swap().history.is_empty(), "no swap of the group's ended: {:?}", stand.swap().history);
}

/// A pair on its way that the group did not ask is not its to take back when the request that waited goes away, as its own is.
#[test]
fn a_pair_the_group_did_not_start_is_not_taken_back() {
    for (name, asked) in [("pair-of-another", false), ("pair-of-its-own", true)] {
        let stand = train_queue(name);
        let waits = [(ON, Some(995.0), 0, None)];
        if !asked {
            let node = json!({"id": ON, "running": true, "phase": "running", "pid": 7, "uptimeSec": 3, "loading": true});
            FleetReads::of(&stand.app).record(&cards::payload(vec![node], 10.0), false).unwrap();
        }
        stand.answers_of_a_start(Readiness::NotYet);
        stand.seconds(3, &waits);
        assert_eq!(stand.swap().lane_of(ON).map(|(card, lane)| (card, lane.adopted())), Some((1, !asked)), "{name}");
        stand.seconds(3, &[]);
        assert_eq!(stand.times(&format!("stop {ON}")), usize::from(asked), "{name}: {:?}", stand.hands.done());
        if asked {
            continue;
        }
        stand.answers_of_a_start(Readiness::Ready(None));
        stand.seconds(1, &[]);
        assert_eq!((stand.mark(ON), stand.hands.done().len()), (rules::OnDemandState::Open, 0));
        let view = GroupView::all(&stand.app).remove(0);
        assert!(stand.swap().free_for(&view, None).is_empty(), "it has both cards");
    }
}

/// A group switched off stops what loads on its cards, whoever started it.
#[test]
fn switched_off_it_stops_a_start_it_did_not_ask() {
    let stand = Stand::measured_pair("off-as-it-loads", 1_000.0);
    stand.says(&[Run(NEXT, 71, 5, None)], 20_000, 0);
    stand.seconds(2, &WAITS);
    assert!(stand.lane().adopted());
    stand.switch(false).unwrap();
    let off = stand.app.now() + 1.0;
    stand.seconds(3, &[]);
    assert_eq!(stand.hands.done(), [format!("stop {NEXT}")]);
    assert_eq!(stand.swap().history.back().unwrap()["began"], json!(off), "the journal says when it was held");
}

/// For how long the page may say that its requests are refused: a second of the clock, for ever where nothing but a person ends it, and nothing once a
/// request would be tried again, though the words of the failure still stand.
#[test]
fn a_failed_start_says_until_when_its_requests_are_refused() {
    let stand = Stand::next_starts("until");
    stand.answers_of_a_start(Readiness::Failed("the process ended with 1".to_string()));
    stand.seconds(1, &WAITS);
    let until = stand.app.now() as i64 + 30;
    assert_eq!(stand.why(), json!({"reason": "failed", "error": "the process ended with 1", "retryAt": until}));
    stand.pass(30);
    assert_eq!(stand.why(), json!({"reason": "failed", "error": "the process ended with 1"}), "a new request is tried");

    let words = || "the process ended with 1".to_string();
    for (name, said) in [("failed", Readiness::Failed(words())), ("fell-twice", Readiness::FellAgain(words()))] {
        let stand = Stand::next_after_on(&format!("until-for-good-{name}"));
        stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["config"]["CTX_SIZE"] = json!("8192"));
        stand.answers_of_a_start(said);
        stand.seconds(1, &WAITS);
        stand.pass(60);
        stand.says(&[Run(ON, 72, 100, Some(90))], 1_000, 0);
        stand.seconds(1, &WAITS);
        assert_eq!(stand.why(), json!({"reason": "failed", "error": words(), "retryAt": null}), "{name}");
        let mark = OnDemandSwitch::of(&stand.app).marks()[&stand.output(NEXT)].clone();
        assert_eq!(
            (&mark["state"], &mark["retryAt"]),
            (&json!("failed"), &Value::Null),
            "{name}: nor does a program hear a time: {mark}"
        );
    }
}

#[test]
fn a_failed_swap_names_the_resident_that_left() {
    let stand = Stand::next_after_on("failed-swap");
    stand.answers_of_a_start(Readiness::Failed(FELL.into()));
    stand.seconds(2, &WAITS);
    let last = stand.swap().history.back().unwrap().clone();
    assert_eq!(last["to"], NEXT);
    assert_eq!(last["from"], ON, "{last}");
}

#[test]
fn stopping_in_the_second_a_run_opened_tells_its_waiting_requests() {
    let stand = Stand::next_starts("stop-at-ready");
    stand.answers_of_a_start(Readiness::Ready(None));
    stand.seconds(1, &WAITS);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Open);
    let state = stand.said(&[], 30_000, 0, 40.0);
    let scout = StandIn::scout("hotel", move |request| {
        let mut said = if request.contains("/api/state") { state.clone() } else { json!({"ok":true}) };
        said["controllerUrl"] = json!("http://controller.test");
        StandIn::answer("200 OK", "Content-Type: application/json\r\n", said.to_string().as_bytes())
    });
    let mut report = stand.said(&[Run(NEXT, 71, 5, Some(0))], 20_000, 0, 40.0);
    report["agentUrl"] = json!(scout.address());
    FleetReads::of(&stand.app).record(&report, false).unwrap();
    let stopped = CellOps::of(&stand.app).action(&json!({"cellId":NEXT,"action":"stop"})).unwrap();
    assert_eq!(stopped["ok"], true);
    stand.seconds(1, &WAITS);
    assert!(stand.swap().holds(NEXT).is_none());
    assert_eq!(stand.why()["stopped"], true);
    assert!(matches!(stand.mark(NEXT), rules::OnDemandState::Failed(_)));
}

impl Stand {
    pub(super) fn names_version(&self, version: &str) {
        self.app.admin.saving(|doc| {
            doc.insert(
                "engineIds".into(),
                json!({"next":2,"ids":[{"number":"E1","rowId":"r-00000000000000a1","name":null,"engine":"llama-server",
                    "version":{"kind":"exact","value":version},"place":1}]}),
            );
        });
    }

    fn on_e1(&self, cell: &str) {
        self.app.admin.saving(|doc| doc["topology"]["serverSlots"][cell]["engineId"] = json!("E1"));
    }

    pub(super) fn measured_on_b10(name: &str) -> Self {
        let stand = Stand::new(name);
        stand.names_version("b10");
        stand.on_e1(NEXT);
        stand.measure(NEXT, 8_192, 4_096);
        stand.report(&[], 10.);
        stand
    }
}

#[test]
fn former_version_keeps_both_figures_until_a_new_run_and_disappears_on_return() {
    let stand = Stand::measured_on_b10("same-id-new-version");
    let run = || cards::said(&stand, &stand.group(), NEXT)["lastRun"].clone();
    let first = run();
    assert_eq!(first["state"], "measured");
    assert!(first.get("formerVersion").is_none());
    stand.names_version("b11");
    let old = run();
    assert_eq!(old["state"], "measured");
    assert_eq!(old["formerVersion"], "b10");
    let need = stand.sees(NEXT).start_need();
    assert_eq!((need.card, need.ram), (Some(8_192.), Some(4_096.)));
    assert_eq!(old["healthSeconds"], first["healthSeconds"]);
    stand.names_version("b10");
    assert_eq!(run(), first);
    stand.names_version("b11");
    stand.pass(5);
    let ready = json!({"at": 1_004, "healthSeconds": 11.0, "vramMiB": [{"card": 0, "mib": 7000}], "ramMiB": 5000});
    stand.report_nodes(
        vec![json!({"id": NEXT, "running": true, "phase": "running", "pid": 88, "uptimeSec": 3, "ready": ready})],
        10.,
        None,
    );
    let fresh = run();
    assert_eq!(fresh["state"], "measured");
    assert!(fresh.get("formerVersion").is_none(), "{fresh}");
    let need = stand.sees(NEXT).start_need();
    assert_eq!((need.card, need.ram), (Some(7_000.), Some(5_000.)));
}

#[test]
fn gap_p20_another_engine_of_the_same_version_names_the_former_version() {
    let stand = Stand::measured_on_b10("gap-other-engine");
    assert_eq!(stand.sees(NEXT).last_run["state"], "measured");
    stand.app.admin.saving(|doc| doc["engineIds"]["ids"][0]["engine"] = json!("whisper"));
    let run = stand.sees(NEXT).last_run;
    assert_eq!(run["state"], "measured");
    assert_eq!(run["formerVersion"], "b10");
}

#[test]
fn former_version_is_not_an_estimate_after_a_change_of_settings_model_machine_or_id() {
    let stand = Stand::measured_on_b10("former-version-stale");
    stand.names_version("b11");
    stand.app.admin.read(|doc| {
        let fields = crate::domain::assembly::AssemblyFields::read(&stand.app.runners).unwrap();
        let rules = crate::fleet::on_demand::admission::GroupRules::of(&stand.app, doc);
        let mut slot = doc["topology"]["serverSlots"][NEXT].clone();
        slot["hostId"] = json!("another-machine");
        let moved = rules.measurement(&fields, &slot);
        assert_eq!(moved["state"], "stale");
        assert!(moved.get("formerVersion").is_none());
    });
    for (key, value) in [("CTX_SIZE", "65536"), ("MODEL_FILE", "proton/other.gguf")] {
        let original = stand.app.admin.read(|doc| doc["topology"]["serverSlots"][NEXT]["config"].clone());
        stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["config"][key] = json!(value));
        let run = stand.sees(NEXT).last_run;
        assert_eq!(run["state"], "stale", "{key}");
        assert!(run.get("formerVersion").is_none());
        stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["config"] = original);
        assert_eq!(stand.sees(NEXT).last_run["state"], "measured");
    }
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["engineId"] = json!("E2"));
    let run = stand.sees(NEXT).last_run;
    assert_eq!(run["state"], "stale");
    assert!(run.get("formerVersion").is_none());
    stand.on_e1(NEXT);
    stand.app.admin.saving(|doc| {
        doc["topology"]["serverSlots"][NEXT].as_object_mut().unwrap().remove("lastRun");
    });
    assert_eq!(stand.sees(NEXT).last_run, json!({"state":"unmeasured"}));
}

#[test]
fn former_version_allows_a_different_gpu_when_the_configured_one_is_outside_or_busy() {
    for outside in [true, false] {
        let stand = cards::stand(&format!("former-place-{outside}"));
        stand.names_version("b10");
        stand.on_e1(cards::SMALL);
        let desk = OnDemandGroups::of(&stand.app);
        let gpus = if outside { vec![0] } else { vec![0, 1] };
        let ids = if outside { vec![cards::SMALL] } else { vec![cards::SMALL, cards::BIG] };
        let group = desk.create(&json!({"hostId":"hotel","cards":gpus,"cellIds":ids})).unwrap();
        let id = group["group"]["id"].as_str().unwrap();
        let ready = json!({"at": 950, "healthSeconds": 30., "vramMiB": [{"card": 1, "mib": 9000}], "ramMiB": 4096});
        let node = json!({"id": cards::SMALL,"running":true,"phase":"running","pid":81,"uptimeSec":30,"ready":ready});
        FleetReads::of(&stand.app).record(&cards::payload(vec![node], 10.), false).unwrap();
        stand.names_version("b11");
        cards::report(&stand, if outside { &[] } else { &[cards::BIG] }, 10.);
        desk.switch(&json!({"groupId":id,"on":true})).unwrap();
        let requests = [(cards::SMALL, Some(999.), 0, None), (cards::BIG, None, 2, None)];
        stand.seconds(2, &requests[..ids.len()]);
        assert_eq!(stand.hands.done(), [format!("start {}", cards::SMALL)]);
        assert_eq!(cards::placed(&stand, cards::SMALL), 0);
    }
}

#[test]
fn former_version_keeps_the_normal_retry_deadline_with_a_resident() {
    for (name, wait) in [("missing-version", 30), ("two-falls", 600)] {
        let stand = Stand::measured_on_b10(name);
        stand.names_version("b11");
        if wait == 30 {
            stand.hands.0.starts.lock().unwrap().push_back(Err("version is not installed".into()));
        }
        stand.report_with_card(&[], 10., Some(30_000.));
        stand.seconds(2, &WAITS);
        if wait == 600 {
            stand.answers_of_a_start(Readiness::FellAgain(FELL.to_string()));
            stand.seconds(1, &WAITS);
            stand.answers_of_a_start(Readiness::NotYet);
        }
        let now = stand.app.now();
        if wait == 600 {
            let mark = &OnDemandSwitch::of(&stand.app).marks()[&stand.output(NEXT)];
            assert_eq!(mark["retryAt"], now as i64 + 600);
        }
        stand.pass(wait - 1);
        stand.report_with_card(&[ON], 10., Some(1_000.));
        let view = GroupView::all(&stand.app).remove(0);
        let cell = view.cell(NEXT).unwrap();
        let swap = stand.swap();
        let until = now + wait as f64;
        assert_eq!(swap.refusal(&view, cell, until - 1.).unwrap().retry_at, Some(until as i64), "{name}");
        assert!(swap.refusal(&view, cell, until).is_none());
        assert!(swap.unfit(cell, until).is_none());
        stand.report_with_card(&[], 10., Some(30_000.));
        stand.seconds(2, &WAITS);
        assert_eq!(stand.times(&format!("start {NEXT}")), 2, "{name}");
    }
}

#[test]
fn former_version_keeps_the_ram_estimate_even_before_the_first_request() {
    let stand = cards::stand("former-ram");
    stand.names_version("b10");
    stand.on_e1(cards::WIDE);
    let ready = json!({"at": 950, "healthSeconds": 30., "vramMiB": [{"card": 0, "mib": 9000}], "ramMiB": 20_480});
    let node = json!({"id": cards::WIDE, "running":true, "phase":"running", "pid":81, "uptimeSec":30, "ready":ready});
    FleetReads::of(&stand.app).record(&cards::payload(vec![node], 10.), false).unwrap();
    cards::report(&stand, &[cards::BIG], 50.4);
    cards::group(&stand, 0, &[cards::WIDE]);
    stand.names_version("b11");
    stand.seconds(3, &[]);
    assert!(stand.hands.done().is_empty());
    // A planned start in the journal does not mean that the controller asked the scout to launch the process.
    let request = [(cards::WIDE, Some(999.), 0, None)];
    stand.seconds(3, &request);
    assert!(stand.hands.done().is_empty());
    let rules::OnDemandState::Failed(words) = stand.mark(cards::WIDE) else { panic!("missing RAM refusal") };
    assert!(words.contains("needs 20.0 GiB of RAM") && words.contains("hotel has 11.6 GiB free"), "{words}");
    stand.pass(31);
    cards::report(&stand, &[], 10.);
    stand.seconds(3, &request);
    assert_eq!(stand.hands.done(), [format!("start {}", cards::WIDE)]);
}
