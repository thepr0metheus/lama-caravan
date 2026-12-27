//! By which reading of the cards a start goes (issue #751): a scout that says when it read them, a run that still loads, and what a
//! person stops, starts and starts again while another assembly of the group waits for the card.

use super::*;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::on_demand::by_hand::StartByHand;
use crate::store::topology::Topology;
use crate::tests::{PinsHeld, StandIn};
use std::sync::OnceLock;

/// How far the machine's clock runs ahead of this controller's: a time of one weighed against a time of the other would show.
const AHEAD: i64 = 5_000;

/// A run as its scout names it: the cell, its process, how many seconds it runs, and how many ago it got ready — none while it loads.
#[derive(Clone, Copy)]
pub(super) struct Run(pub(super) &'static str, pub(super) i64, pub(super) i64, pub(super) Option<i64>);

impl Run {
    /// The fields a scout says of a llama.cpp's run, its memory measured at its first healthy answer.
    fn node(self, now: i64) -> Value {
        let Self(cell, pid, up, ready) = self;
        let mut node = json!({"id": cell, "running": true, "phase": "running", "port": 22_000 + pid, "pid": pid, "pids": [pid],
            "uptimeSec": up, "listening": ready.is_some(), "ramBytes": 4_096_i64 << 20, "lastError": ""});
        match ready {
            Some(ago) => {
                node["ready"] =
                    json!({"at": now - ago, "healthSeconds": 2.0, "vramMiB": [{"card": 0, "mib": 8_192}], "ramMiB": 4_096});
            }
            None => node["loading"] = json!(true),
        }
        node
    }
}

impl Stand {
    /// The machine reports as its scout does since #751: its runs, then its card, read `ago` seconds before.
    pub(super) fn says(&self, runs: &[Run], free_mib: i64, ago: i64) {
        self.says_with_ram(runs, free_mib, ago, 40.0);
    }

    fn says_with_ram(&self, runs: &[Run], free_mib: i64, ago: i64, used_gb: f64) {
        FleetReads::of(&self.app).record(&self.said(runs, free_mib, ago, used_gb), false).unwrap();
    }

    /// That report, or the machine's state asked of its scout.
    pub(super) fn said(&self, runs: &[Run], free_mib: i64, ago: i64, used_gb: f64) -> Value {
        let now = self.clock.epoch() as i64 + AHEAD;
        let apps: Vec<Value> = runs
            .iter()
            .map(|run| json!({"gpuUuid": "GPU-0", "pid": run.1, "name": "/engine/llama-server", "usedMiB": 8_192}))
            .collect();
        json!({"host": {"id": "hotel", "name": "hotel"}, "scoutVersion": "2.80.0", "time": now, "gpusReadAt": now - ago,
            "installedEngines": PinsHeld::list(&self.app.runners),
            "gpus": [{"index": 0, "uuid": "GPU-0", "name": "NVIDIA GeForce RTX 5090", "vendor": "nvidia", "memoryTotalMiB": 32_607,
                "memoryFreeMiB": free_mib, "memoryUsedMiB": 32_607 - free_mib}],
            "gpuError": "", "computeApps": apps, "cpu": {"ram": {"usedGb": used_gb, "totalGb": 64}},
            "llamaNodes": runs.iter().map(|run| run.node(now)).collect::<Vec<_>>(),
            "modelCache": {"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}}})
    }

    /// `cell` is started past the switch from now on, as the board's button does.
    pub(super) fn by_hand(&self, cell: &str) -> StartByHand<'_> {
        let record = self.app.admin.change(|doc| Topology::of(doc).hosts()["hotel"].clone());
        self.app.on_demand.starts_by_hand("hotel", cell, &record)
    }

    /// So many seconds, and at the end of each no swap is under way on the card: a start planned by a word that weighs nothing would be taken
    /// back at the next pass, and said in the journal each time.
    fn plans_nothing(&self, count: u64, said: &[(&str, Option<f64>, usize, Option<f64>)]) {
        for second in 1..=count {
            self.seconds(1, said);
            assert_eq!(self.lane().phase, SwapPhase::Steady, "the second {second}");
        }
    }

    /// LONE is an assembly of the group too, measured.
    pub(super) fn with_lone(self) -> Self {
        OnDemandGroups::of(&self.app).add(&json!({"groupId": self.group(), "cellId": LONE})).unwrap();
        self.measure(LONE, 8_192, 4_096);
        self
    }

    /// ON had the card for its slice, and leaves it for NEXT.
    fn on_leaves_for_next(&self) {
        self.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
        self.seconds(1, &WAITS);
        self.pass(60);
        self.says(&[Run(ON, 70, 101, Some(71))], 1_000, 0);
        self.seconds(2, &WAITS);
        assert_eq!(self.hands.done(), [format!("stop {ON}")]);
    }

    /// So many seconds of passes, each with the proxy's word of its moment.
    pub(super) fn seconds(&self, count: u64, said: &[(&str, Option<f64>, usize, Option<f64>)]) {
        for _ in 0..count {
            self.pass(1);
            self.proxy(said);
            self.tick();
        }
    }
}

/// NEXT waits for the card since a while.
pub(super) const WAITS: [(&str, Option<f64>, usize, Option<f64>); 1] = [(NEXT, Some(995.0), 0, None)];

/// The reader's experiment on !1227: the report says 9000 MiB free, read as ON still loaded; 1000 are left once it is ready, and NEXT needs
/// 8192. Started by that figure, NEXT died with «CUDA error: out of memory».
#[test]
fn a_reading_of_before_a_load_gives_the_card_to_nobody() {
    let stand = Stand::measured_pair("reading-before-a-load", 1_000.0);
    stand.says(&[Run(ON, 70, 30, Some(2))], 9_000, 7);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "the card was read before ON got ready");
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "it waits, and hears no refusal");
    stand.says(&[Run(ON, 70, 32, Some(4))], 1_000, 0);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "the reading of now has no room for it");
    stand.says(&[Run(ON, 70, 34, Some(6))], 9_000, 0);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")], "negative: a reading of after the load gives it the room it says");
}

/// The reader's experiment on !1234: the machine's clock was set back an hour as ON ran, so ON «got ready» after every reading of the cards. NEXT
/// was not started for twenty minutes, the machine was asked 400 times, and nothing said why. A moment later than the report itself is of
/// another clock, and says nothing of when the cards were read.
#[test]
fn a_clock_set_back_holds_up_nobody() {
    for (name, back, goes) in [("set-back", 3_600, true), ("not-set", 0, false)] {
        let stand = Stand::measured_pair(&format!("clock-{name}"), 1_000.0);
        let mut said = stand.said(&[Run(ON, 70, 300, Some(3))], 9_000, 7, 40.0);
        for moment in ["time", "gpusReadAt"] {
            said[moment] = json!(said[moment].as_i64().unwrap() - back);
        }
        FleetReads::of(&stand.app).record(&said, false).unwrap();
        stand.seconds(2, &WAITS);
        let started = if goes { vec![format!("start {NEXT}")] } else { Vec::new() };
        assert_eq!(stand.hands.done(), started, "{name}: the cards were read 4 s before ON got ready, by one and the same clock");
    }
}

/// Trap 2 of #751: the report was made as ON loaded, and came after. Whatever it says is free, ON still takes.
#[test]
fn a_run_that_still_loads_is_waited_for() {
    let stand = Stand::measured_pair("behind-a-load", 1_000.0);
    stand.says(&[Run(ON, 70, 5, None)], 30_000, 0);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.hands.done(), Vec::<String>::new());
    assert_eq!(cards::said(&stand, &stand.group(), NEXT)["waits"], json!({"reason": "behind", "card": 0, "first": ON}));
    stand.pass(120);
    stand.says(&[Run(ON, 70, 127, None)], 1_000, 0);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.lane().phase, SwapPhase::Steady, "its slice is long over, and it is not asked to leave before it served");
    stand.says(&[Run(ON, 70, 130, Some(1))], 9_000, 0);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}

/// A run that hangs as it loads holds the card no longer than a start may take; then it is weighed as before #751.
#[test]
fn a_run_that_loads_longer_than_a_start_may_take_is_weighed_as_any() {
    let stand = Stand::measured_pair("hung-load", 1_000.0);
    let hung = 45 * 60;
    stand.says(&[Run(ON, 70, hung - 70, None)], 1_000, 0);
    stand.seconds(2, &WAITS);
    stand.pass(60);
    stand.says(&[Run(ON, 70, hung - 8, None)], 1_000, 0);
    stand.seconds(1, &WAITS);
    assert_eq!(stand.lane().phase, SwapPhase::Steady);
    stand.pass(10);
    stand.says(&[Run(ON, 70, hung + 3, None)], 1_000, 0);
    stand.seconds(1, &WAITS);
    assert!(matches!(stand.lane().phase, SwapPhase::Draining { ref from, .. } if *from == [ON]), "{:?}", stand.lane());
}

#[test]
fn nobody_is_started_for_nobody_beside_a_run_that_loads() {
    let stand = Stand::measured_pair("idle-beside-a-load", 1_000.0);
    stand.says(&[Run(ON, 70, 5, None)], 30_000, 0);
    stand.seconds(2, &[]);
    assert_eq!(stand.hands.done(), Vec::<String>::new());
    stand.says(&[Run(ON, 70, 8, Some(0))], 30_000, 3);
    stand.plans_nothing(2, &[]);
    stand.says(&[Run(ON, 70, 9, Some(1))], 9_000, 0);
    stand.seconds(2, &[]);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")], "negative: once it is loaded, the room beside it is given");
}

/// A person stops ON as NEXT waits for its card (#751, 6 refusals of 8 on the stand): the card's memory comes back a moment after the
/// process, and NEXT waits for it as after a stop of the switch's own.
#[test]
fn a_card_a_person_emptied_is_given_once_its_memory_is_back() {
    let stand = Stand::measured_pair("emptied-by-hand", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
    stand.seconds(1, &WAITS);
    for _ in 0..3 {
        stand.says(&[], 1_000, 0);
        stand.seconds(3, &WAITS);
        assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "its driver has not given the memory back yet");
        assert_eq!(stand.hands.done(), Vec::<String>::new());
    }
    stand.says(&[], 30_000, 0);
    stand.seconds(4, &WAITS);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}

/// The memory of an emptied card is waited for a minute, no longer: something else holds it then, and the words say so.
#[test]
fn an_emptied_card_whose_memory_does_not_come_back_refuses_in_words() {
    let stand = Stand::measured_pair("never-emptied", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
    stand.seconds(1, &WAITS);
    let mut waited = 0;
    while stand.mark(NEXT) == rules::OnDemandState::Held {
        stand.says(&[], 1_000, 0);
        stand.seconds(1, &WAITS);
        waited += 1;
        assert!(waited < 100, "it waits for ever");
    }
    let rules::OnDemandState::Failed(words) = stand.mark(NEXT) else { panic!("refused") };
    assert_eq!(words, format!("{NEXT} needs 8.0 GiB of VRAM as its last start took, and GPU 0 has 1.0 GiB free"));
    assert!((57..=66).contains(&waited), "a minute, as after a stop of the switch's own: {waited} s");
    assert_eq!(stand.hands.done(), Vec::<String>::new());
}

#[test]
fn a_card_free_for_long_and_too_small_refuses_at_once() {
    let stand = Stand::measured_pair("free-and-small", 1_000.0);
    stand.says(&[], 1_000, 0);
    stand.seconds(2, &[(ON, None, 0, None)]);
    stand.pass(300);
    stand.says(&[], 1_000, 0);
    stand.seconds(3, &WAITS);
    assert!(
        matches!(stand.mark(NEXT), rules::OnDemandState::Failed(words) if words.contains("8.0 GiB of VRAM")),
        "{:?}",
        stand.mark(NEXT)
    );
}

/// Trap 2, the machine's memory: a report made before the switch's own stop and heard after it names the run stopped, and its memory taken.
/// NEXT was refused by it for 30 s.
#[test]
fn a_report_of_before_the_stop_refuses_nobody_for_the_machine_s_memory() {
    let stand = Stand::measured_pair("late-after-a-stop", 1_000.0);
    let tight = 59.0;
    stand.says_with_ram(&[Run(ON, 70, 40, Some(10))], 1_000, 0, tight);
    stand.seconds(1, &WAITS);
    stand.pass(60);
    stand.says_with_ram(&[Run(ON, 70, 100, Some(70))], 1_000, 0, tight);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    stand.pass(1);
    stand.says_with_ram(&[Run(ON, 70, 103, Some(73))], 1_000, 3, tight);
    stand.seconds(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")], "{:?}", stand.mark(NEXT));
}

/// Trap 2, the longest way: a report of before ON's start is heard after ON got ready. It names nobody on the card.
#[test]
fn a_report_of_before_the_start_frees_no_card() {
    let stand = Stand::measured_pair("late-after-a-start", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
    stand.seconds(2, &WAITS);
    stand.says(&[], 30_000, 12);
    stand.plans_nothing(2, &WAITS);
    stand.says(&[Run(ON, 70, 44, Some(14))], 1_000, 0);
    stand.seconds(6, &WAITS);
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "one report that names it gone is not its card free");
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held);
}

/// The rule chose a start by one report, and before it is asked another says the room is gone: a resident grew, or a person started a third.
#[test]
fn a_start_whose_room_is_gone_goes_back_to_the_queue() {
    let stand = Stand::measured_pair("room-gone", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 9_000, 0);
    stand.seconds(1, &WAITS);
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { .. }), "{:?}", stand.lane());
    stand.says(&[Run(ON, 70, 41, Some(11))], 1_000, 0);
    stand.seconds(1, &WAITS);
    assert_eq!(
        (stand.lane().phase, stand.mark(NEXT)),
        (SwapPhase::Steady, rules::OnDemandState::Held),
        "no refusal: ON may leave"
    );
    assert_eq!(stand.hands.done(), Vec::<String>::new());
}

/// The machine is asked for its word while a request waits for it, once in 3 s; a machine with nothing to add, and an old scout, never.
#[test]
fn the_machine_is_asked_for_its_word_only_while_a_request_waits_for_it() {
    let stand = Stand::measured_pair("asked", 1_000.0);
    stand.says(&[Run(ON, 70, 30, Some(2))], 9_000, 7);
    stand.seconds(7, &WAITS);
    assert_eq!(stand.hands.asked(), 3, "at the seconds 1, 4 and 7");
    stand.says(&[Run(ON, 70, 37, Some(9))], 1_000, 0);
    stand.seconds(7, &WAITS);
    assert_eq!(stand.hands.asked(), 3, "negative: this reading weighs the card, and it is full");
    stand.says(&[Run(ON, 70, 44, Some(16))], 9_000, 20);
    stand.seconds(7, &[]);
    assert_eq!(stand.hands.asked(), 3, "negative: nobody waits");
    stand.pass(1_000);
    stand.seconds(7, &WAITS);
    assert_eq!(stand.hands.asked(), 3, "negative: a machine not heard is not asked");

    let old = Stand::awaiting_card("asked-of-an-old-scout");
    old.seconds(7, &WAITS);
    assert_eq!(old.hands.asked(), 0, "negative: it says no time of its reading, and would say an older one again");
}

/// The card's memory comes back after a stop, and any word of the machine may say it is there: it is asked for one at every try of the start.
#[test]
fn the_machine_is_asked_as_the_memory_of_its_card_comes_back() {
    let stand = Stand::measured_pair("asked-as-it-comes-back", 1_000.0);
    stand.on_leaves_for_next();
    stand.pass(1);
    stand.says(&[], 1_000, 0);
    let before = stand.hands.asked();
    stand.seconds(9, &WAITS);
    assert_eq!(stand.hands.asked(), before + 3, "at each of its tries");
    assert_eq!((stand.mark(NEXT), stand.hands.done()), (rules::OnDemandState::Held, vec![format!("stop {ON}")]));
}

/// While a start is under way nothing is decided, whatever the machine says.
#[test]
fn the_machine_is_not_asked_while_a_start_is_under_way() {
    let stand = Stand::measured_pair("not-asked-as-it-starts", 1_000.0).with_lone();
    stand.on_leaves_for_next();
    stand.seconds(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")]);
    let before = stand.hands.asked();
    stand.seconds(9, &[(LONE, Some(996.0), 0, None)]);
    assert_eq!(stand.hands.asked(), before, "no report came since the stop, and LONE waits for the start before it");
}

/// Two are on the card, and one of them still loads: that one is waited for, and the list names it.
#[test]
fn the_list_names_the_run_that_loads_and_not_the_one_that_serves() {
    let stand = Stand::measured_pair("which-is-first", 1_000.0).with_lone();
    stand.says(&[Run(ON, 70, 40, Some(10)), Run(NEXT, 71, 5, None)], 15_000, 0);
    stand.seconds(2, &[(LONE, Some(996.0), 0, None)]);
    assert_eq!(cards::said(&stand, &stand.group(), LONE)["waits"], json!({"reason": "behind", "card": 0, "first": NEXT}));
}

/// NEXT's start is planned beside ON, and ON's machine had started ON again a moment before: the next word was read as it loaded.
#[test]
fn a_planned_start_is_not_asked_by_a_reading_of_before_a_load_s_end() {
    let stand = Stand::measured_pair("planned-before", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 9_000, 0);
    stand.seconds(1, &WAITS);
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { .. }), "{:?}", stand.lane());
    stand.says(&[Run(ON, 71, 4, Some(0))], 25_000, 2);
    stand.seconds(2, &WAITS);
    assert_eq!((stand.mark(NEXT), stand.hands.done()), (rules::OnDemandState::Held, Vec::new()), "ON has yet to take the rest");
    stand.says(&[Run(ON, 71, 7, Some(3))], 1_000, 0);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "and it took it");
}

/// NEXT died as it loaded: what it took comes back a moment after, and LONE behind it is not refused by the word of before that.
#[test]
fn the_memory_of_a_start_that_failed_is_waited_for() {
    let stand = Stand::measured_pair("after-a-failure", 1_000.0).with_lone();
    let both = [(NEXT, Some(995.0), 0, None), (LONE, Some(996.0), 0, None)];
    stand.pass(1);
    stand.says(&[], 30_000, 0);
    stand.seconds(3, &both);
    stand.says(&[], 30_000, 0);
    stand.seconds(2, &both);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
    *stand.hands.0.ready.lock().unwrap() = Some(Readiness::Failed("CUDA error: out of memory".to_string()));
    stand.seconds(2, &both);
    assert!(matches!(stand.mark(NEXT), rules::OnDemandState::Failed(_)), "{:?}", stand.mark(NEXT));
    stand.says(&[], 1_000, 0);
    stand.seconds(4, &both);
    assert_eq!((stand.mark(LONE), stand.hands.done().len()), (rules::OnDemandState::Held, 1), "its memory is not back yet");
    stand.says(&[], 30_000, 0);
    stand.seconds(4, &both);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}"), format!("start {LONE}")]);
}

/// An assembly of no group leaves the card of the group: its memory comes back a moment after, as after a stop of the switch's own.
#[test]
fn the_memory_of_a_card_one_of_no_group_held_is_waited_for() {
    let stand = Stand::measured_pair("another-s-memory", 1_000.0);
    stand.says(&[Run(LONE, 72, 40, Some(10))], 1_000, 0);
    stand.seconds(1, &WAITS);
    assert_eq!(cards::said(&stand, &stand.group(), NEXT)["waits"]["reason"], "held");
    for _ in 0..2 {
        stand.says(&[], 1_000, 0);
        stand.seconds(3, &WAITS);
        assert_eq!((stand.mark(NEXT), stand.hands.done()), (rules::OnDemandState::Held, Vec::new()));
    }
    stand.says(&[], 30_000, 0);
    stand.seconds(4, &WAITS);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}

/// ON was started again between two reports, by its machine itself: none names it gone, and its turn begins anew all the same.
#[test]
fn a_restart_no_report_saw_begins_a_turn_anew() {
    let stand = Stand::measured_pair("restart-unseen", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
    stand.seconds(1, &WAITS);
    stand.pass(50);
    stand.says(&[Run(ON, 71, 3, Some(1))], 1_000, 0);
    stand.seconds(1, &WAITS);
    assert_eq!(stand.lane().held(ON), Some(stand.app.now()));
    stand.plans_nothing(55, &WAITS);
}

/// A machine that says nothing of the start asked of it, and another machine's report: the start is under way still, and ON is not stopped as
/// it loads.
#[test]
fn a_report_of_another_machine_ends_no_start() {
    let stand = Stand::measured_pair("another-machine", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
    stand.seconds(1, &WAITS);
    stand.pass(55);
    stand.says(&[Run(ON, 70, 96, Some(66))], 1_000, 0);
    stand.by_hand(ON).taken(stand.app.now());
    stand.pass(11);
    let other =
        json!({"host": {"id": "india", "name": "india"}, "cpu": {"ram": {"usedGb": 4.0, "totalGb": 32}}, "llamaNodes": []});
    FleetReads::of(&stand.app).record(&other, false).unwrap();
    stand.plans_nothing(3, &WAITS);
    assert_eq!(stand.hands.done(), Vec::<String>::new());
}

/// After a load of the switch's own the next start waits for the machine's word, and that is asked for: it took up to a minute.
#[test]
fn a_start_beside_the_run_just_opened_goes_by_the_word_asked_for_it() {
    let stand = Stand::measured_pair("beside-the-opened", 1_000.0).with_lone();
    stand.says(&[Run(ON, 70, 40, Some(10))], 20_000, 0);
    let both = [(NEXT, Some(995.0), 0, None), (LONE, Some(996.0), 0, None)];
    stand.seconds(2, &both);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
    let before = stand.hands.asked();
    stand.seconds(5, &[(LONE, Some(996.0), 0, None)]);
    assert_eq!(stand.hands.asked(), before, "negative: a start is under way, and nothing is decided whatever the machine says");
    stand.ready();
    stand.seconds(1, &[(LONE, Some(996.0), 0, None)]);
    assert_eq!(holder_ids(&stand.lane()), [ON, NEXT]);
    stand.seconds(1, &[(LONE, Some(996.0), 0, None)]);
    assert_eq!((stand.hands.asked(), stand.hands.done().len()), (before + 1, 1), "asked, and not started by the word of before");
    stand.says(&[Run(ON, 70, 49, Some(19)), Run(NEXT, 71, 8, Some(1))], 11_000, 0);
    stand.seconds(2, &[(LONE, Some(996.0), 0, None)]);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}"), format!("start {LONE}")]);
}

/// A person starts ON again as NEXT waits for its card (#751, 0 answers and 7 refusals of 8 on the stand). Between the stop and the start no
/// report names a run on the card, and the rule gave it to NEXT. ON keeps its card, and its turn begins anew.
#[test]
fn a_run_started_again_by_hand_keeps_its_card_and_the_waiting_one_waits() {
    let stand = Stand::measured_pair("again-by-hand-waited-for", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
    stand.seconds(1, &WAITS);
    let hand = stand.by_hand(ON);
    stand.says(&[], 30_000, 0);
    stand.seconds(3, &WAITS);
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "stopped to be started again: its card is not free");
    assert_eq!(cards::said(&stand, &stand.group(), NEXT)["waits"], json!({"reason": "behind", "card": 0, "first": ON}));
    hand.taken(stand.app.now());
    stand.says(&[Run(ON, 70, 45, Some(15))], 1_000, 5);
    stand.seconds(1, &WAITS);
    for _ in 0..2 {
        stand.says(&[], 30_000, 0);
        stand.seconds(2, &WAITS);
    }
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "a report of before the stop is not its new run");
    stand.says(&[Run(ON, 71, 1, None)], 29_000, 0);
    stand.seconds(3, &WAITS);
    stand.says(&[Run(ON, 71, 4, Some(1))], 1_000, 0);
    stand.seconds(1, &WAITS);
    let since = stand.lane().held(ON).unwrap();
    assert!(since >= 1_006.0, "its turn begins with its new run, not with the one before: {since}");
    stand.seconds(50, &WAITS);
    assert_eq!((stand.lane().phase, stand.mark(NEXT)), (SwapPhase::Steady, rules::OnDemandState::Held), "its slice is a minute");
    stand.says(&[Run(ON, 71, 55, Some(52))], 1_000, 0);
    stand.seconds(12, &WAITS);
    stand.says(&[], 30_000, 0);
    stand.seconds(4, &WAITS);
    assert_eq!(
        stand.hands.done(),
        [format!("stop {ON}"), format!("start {NEXT}")],
        "then it leaves by the rule, and NEXT serves"
    );
}

/// The machine refused the start after the stop: ON is not coming, and its card is NEXT's.
#[test]
fn a_restart_the_machine_refused_leaves_the_card_to_the_waiting_one() {
    let stand = Stand::measured_pair("again-refused", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
    let hand = stand.by_hand(ON);
    stand.says(&[], 30_000, 0);
    stand.seconds(2, &WAITS);
    assert_eq!(stand.hands.done(), Vec::<String>::new());
    drop(hand);
    stand.says(&[], 30_000, 0);
    stand.seconds(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}

/// The machine took the start and rebooted before it said a word of it: its reports name no run, and the card is not kept for ever.
#[test]
fn a_start_its_machine_lost_does_not_keep_the_card() {
    let stand = Stand::measured_pair("again-lost", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
    stand.by_hand(ON).taken(stand.app.now());
    for _ in 0..3 {
        stand.says(&[], 30_000, 0);
        stand.seconds(3, &WAITS);
    }
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "negative: a report of the first 10 s may be of before the start");
    stand.seconds(2, &WAITS);
    stand.says(&[], 30_000, 0);
    stand.seconds(1, &WAITS);
    stand.says(&[], 30_000, 0);
    stand.seconds(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}

/// The rule asked ON to leave, and a person started it again before it stopped: a stop now would cut a load.
#[test]
fn a_resident_started_again_as_it_leaves_stays() {
    let stand = Stand::measured_pair("again-as-it-leaves", 1_000.0);
    stand.says(&[Run(ON, 70, 40, Some(10))], 1_000, 0);
    stand.seconds(1, &WAITS);
    stand.pass(60);
    stand.says(&[Run(ON, 70, 101, Some(71))], 1_000, 0);
    let answers = [(NEXT, Some(995.0), 0, None), (ON, None, 1, None)];
    stand.seconds(1, &WAITS);
    stand.seconds(2, &answers);
    assert!(matches!(stand.lane().phase, SwapPhase::Draining { .. }), "its answer ends first: {:?}", stand.lane());
    let hand = stand.by_hand(ON);
    stand.seconds(2, &WAITS);
    assert_eq!((stand.lane().phase, stand.hands.done()), (SwapPhase::Steady, Vec::new()), "nobody stops it now");
    hand.taken(stand.app.now());
}

/// NEXT's start is planned on the card just vacated, and a person starts LONE there first.
#[test]
fn a_start_gives_way_to_one_a_person_began_on_the_card() {
    let stand = Stand::measured_pair("hand-first", 1_000.0).with_lone();
    stand.on_leaves_for_next();
    stand.by_hand(LONE).taken(stand.app.now());
    stand.seconds(5, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "no report names LONE yet, and the card is its");
    stand.says(&[Run(LONE, 72, 1, Some(0))], 1_000, 0);
    stand.seconds(4, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "two of them do not fit");
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Held, "it waits for LONE by the rule");
}

/// The machine of `cards`, two of them, reports as its scout does since #751.
fn two_cards(stand: &Stand, runs: &[Run], free_mib: [i64; 2], used_gb: f64) {
    let now = stand.clock.epoch() as i64 + AHEAD;
    let mut said = cards::payload(runs.iter().map(|run| run.node(now)).collect(), used_gb);
    for (card, free) in free_mib.into_iter().enumerate() {
        said["gpus"][card]["memoryFreeMiB"] = json!(free);
    }
    (said["time"], said["gpusReadAt"]) = (json!(now), json!(now));
    FleetReads::of(&stand.app).record(&said, false).unwrap();
}

/// Trap 9 of #751: the machine's memory is one for its cards. A person started BIG on the other card, and it has yet to take its 40 GiB: a
/// start beside it is weighed with them, whichever group BIG is of. BIG may hang as it loads, so it holds up nobody it leaves room to.
#[test]
fn a_load_a_person_began_on_the_other_card_counts_its_memory_and_holds_up_nobody() {
    for own in [false, true] {
        let stand = cards::stand(if own { "hand-on-its-other-card" } else { "hand-in-the-next-group" });
        let group = if own {
            let body = json!({"hostId": "hotel", "cards": [0, 1], "cellIds": [cards::WIDE, cards::SMALL, cards::BIG], "sliceMinutes": 1, "waitSeconds": 10});
            let id = OnDemandGroups::of(&stand.app).create(&body).unwrap()["group"]["id"].as_str().unwrap().to_string();
            OnDemandGroups::of(&stand.app).switch(&json!({"groupId": id, "on": true})).unwrap();
            id
        } else {
            cards::group(&stand, 1, &[cards::BIG]);
            cards::group(&stand, 0, &[cards::WIDE, cards::SMALL])
        };
        let loads = |ago: i64| two_cards(&stand, &[Run(cards::BIG, 70, ago, None)], [24_000, 30_000], 10.0);
        loads(5);
        stand.seconds(3, &[(cards::WIDE, Some(995.0), 0, None)]);
        assert_eq!(stand.hands.done(), Vec::<String>::new(), "own: {own}");
        let rules::OnDemandState::Failed(words) = stand.mark(cards::WIDE) else {
            panic!("own: {own}: {:?}", stand.mark(cards::WIDE))
        };
        assert!(
            words.contains("needs 20.0 GiB of RAM") && words.contains("has 12.0 GiB free"),
            "54 free less BIG's 40 and 2 kept: {words}"
        );
        loads(9);
        stand.seconds(3, &[(cards::SMALL, Some(996.0), 0, None)]);
        assert_eq!(stand.hands.done(), [format!("start {}", cards::SMALL)], "negative, own: {own}: there is room for 4 GiB");
        assert_eq!(cards::said(&stand, &group, cards::SMALL)["goes"]["card"], 0);
    }
}

/// SMALL left for WIDE, and a person started BIG on the other card before WIDE's start: by the word of before the stop the machine's memory is
/// too small for both. A word of before refuses nobody (point 4 of #751): the machine is asked, and its word of now does.
#[test]
fn the_machine_s_memory_of_before_the_stop_refuses_nobody() {
    let stand = cards::stand("hand-after-the-stop");
    cards::group(&stand, 1, &[cards::BIG]);
    cards::group(&stand, 0, &[cards::SMALL, cards::WIDE]);
    OnDemandGroups::of(&stand.app).place(cards::SMALL, 0).unwrap();
    let waits = [(cards::WIDE, Some(995.0), 0, None)];
    let small = |up: i64| two_cards(&stand, &[Run(cards::SMALL, 70, up, Some(up - 30))], [1_000, 20_000], 30.0);
    small(40);
    stand.seconds(1, &waits);
    stand.pass(60);
    small(101);
    stand.seconds(2, &waits);
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL)]);
    stand.by_hand(cards::BIG).taken(stand.app.now());
    let before = stand.hands.asked();
    stand.seconds(5, &waits);
    assert_eq!((stand.mark(cards::WIDE), stand.hands.done().len()), (rules::OnDemandState::Held, 1));
    assert!(stand.hands.asked() > before, "the machine is asked for its word");
    two_cards(&stand, &[Run(cards::BIG, 71, 4, None)], [24_000, 20_000], 28.0);
    stand.seconds(4, &waits);
    let rules::OnDemandState::Failed(words) = stand.mark(cards::WIDE) else { panic!("{:?}", stand.mark(cards::WIDE)) };
    assert!(words.contains("needs 20.0 GiB of RAM"), "{words}");
}

/// Requests wait for both cards, and a resident of one still loads: it has served nobody yet, however long it loads.
#[test]
fn a_pair_waits_for_a_resident_that_loads() {
    let stand = train_queue("pair-behind-a-load");
    let waits = [(ON, Some(901.0), 0, None)];
    two_cards(&stand, &[Run(cards::SMALL, 70, 5, None)], [24_000, 20_000], 10.0);
    stand.seconds(1, &[]);
    stand.pass(120);
    two_cards(&stand, &[Run(cards::SMALL, 70, 126, None)], [24_000, 20_000], 10.0);
    stand.seconds(2, &waits);
    assert!(stand.swap().lanes.values().all(|lane| lane.phase == SwapPhase::Steady), "{:?}", stand.swap().lanes);
    two_cards(&stand, &[Run(cards::SMALL, 70, 128, Some(1))], [24_000, 20_000], 10.0);
    stand.seconds(1, &waits);
    let drains = |lane: &Lane| matches!(lane.phase, SwapPhase::Draining { ref from, .. } if *from == [cards::SMALL]);
    assert!(stand.swap().lanes.values().any(drains), "negative: loaded, it leaves as ever: {:?}", stand.swap().lanes);
}

/// A resident of one card stopped as a pair waits for both: the pair is asked again as the card's memory comes back, as a single is.
#[test]
fn a_pair_waits_for_the_memory_of_the_card_just_left() {
    // GPU 1 is the first card of ON, and the second of NEXT.
    for pair in [ON, NEXT] {
        let stand = train_queue(&format!("pair-after-a-leave-{pair}"));
        let took = json!({"at": 900, "healthSeconds": 30.0, "vramMiB": [{"card": 0, "mib": 20_000}, {"card": 1, "mib": 25_000}], "ramMiB": 4_096});
        let node = json!({"id": pair, "running": true, "phase": "running", "pid": 9, "uptimeSec": 30, "ready": took});
        FleetReads::of(&stand.app).record(&cards::payload(vec![node], 10.0), false).unwrap();
        stand.pass(1);
        let waits = [(pair, Some(901.0), 0, None), (cards::SMALL, None, 1, None)];
        two_cards(&stand, &[Run(cards::SMALL, 70, 40, Some(10))], [24_000, 20_000], 10.0);
        stand.seconds(1, &waits);
        for _ in 0..2 {
            two_cards(&stand, &[], [24_000, 20_000], 10.0);
            stand.seconds(3, &waits[..1]);
            assert_eq!(
                (stand.mark(pair), stand.hands.done()),
                (rules::OnDemandState::Held, Vec::new()),
                "GPU 1's 8 GiB are not back yet"
            );
        }
        two_cards(&stand, &[], [24_000, 32_000], 10.0);
        stand.seconds(4, &waits[..1]);
        assert_eq!(stand.hands.done(), [format!("start {pair}")]);
    }
}

/// The whole way of the board's button: the stop, the start, and a pass of the switch between them.
#[test]
fn the_board_s_restart_keeps_the_card_through_the_passes_between_its_stop_and_its_start() {
    let stand = Arc::new(Stand::measured_pair("board-restart", 1_000.0));
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let address: Arc<OnceLock<String>> = Arc::default();
    let (behind, asked, door) = (Arc::clone(&stand), Arc::clone(&seen), Arc::clone(&address));
    let scout = StandIn::scout("hotel", move |request| {
        let target = request.split_whitespace().nth(1).unwrap_or_default().to_string();
        asked.lock().unwrap().push(target.clone());
        let started = asked.lock().unwrap().iter().any(|path| path == "/api/llama-node/start");
        let said = match target.as_str() {
            "/api/llama-node/start" => {
                for _ in 0..2 {
                    behind.seconds(2, &WAITS);
                    let mut word = behind.said(&[], 30_000, 0, 40.0);
                    word["agentUrl"] = json!(door.get());
                    FleetReads::of(&behind.app).record(&word, false).unwrap();
                }
                behind.seconds(2, &WAITS);
                json!({"ok": true, "port": 22_071})
            }
            "/api/llama-node/stop" => json!({"ok": true}),
            _ => {
                let runs: &[Run] = if started { &[Run(ON, 71, 1, None)] } else { &[] };
                let mut state = behind.said(runs, 30_000, 0, 40.0);
                state["controllerUrl"] = json!("http://controller.test");
                state
            }
        };
        StandIn::answer("200 OK", "Content-Type: application/json\r\n", said.to_string().as_bytes())
    });
    address.set(scout.address().to_string()).unwrap();
    let mut report = stand.said(&[Run(ON, 70, 40, Some(10))], 1_000, 0, 40.0);
    report["agentUrl"] = json!(address.get());
    FleetReads::of(&stand.app).record(&report, false).unwrap();
    stand.seconds(1, &WAITS);
    let said = CellOps::of(&stand.app).action(&json!({"cellId": ON, "action": "restart", "force": true})).unwrap();
    assert_eq!(said["ok"], true, "{said}");
    let paths = ["/api/llama-node/stop", "/api/state", "/api/llama-node/start", "/api/state"];
    assert_eq!(*seen.lock().unwrap(), paths, "the machine is heard after its start too, not at its next beat");
    stand.seconds(3, &WAITS);
    assert_eq!(stand.hands.done(), Vec::<String>::new());
    assert_eq!(cards::said(&stand, &stand.group(), NEXT)["waits"], json!({"reason": "behind", "card": 0, "first": ON}));
}

#[test]
fn an_idle_failure_asks_for_a_reading_before_the_next_idle_start() {
    let stand = Stand::measured_pair("idle-report", 1_000.0);
    stand.says(&[], 30_000, 0);
    stand.hands.0.starts.lock().unwrap().push_back(Err("not installed".to_string()));
    stand.seconds(3, &[]);
    assert_eq!(stand.hands.done(), [format!("start {ON}")]);
    assert_eq!(stand.hands.asked(), 1);
    stand.says(&[], 30_000, 0);
    stand.seconds(2, &[]);
    assert_eq!(stand.hands.done(), [format!("start {ON}"), format!("start {NEXT}")]);
}

#[test]
fn a_confirmed_stop_asks_again_when_the_first_report_times_out() {
    let stand = Stand::measured_pair("stop-delayed", 1_000.0);
    let scout = StandIn::scout("hotel", |request| {
        if request.contains("/api/state") {
            std::thread::sleep(std::time::Duration::from_millis(2_200));
        }
        StandIn::answer("200 OK", "Content-Type: application/json\r\n", br#"{"ok":true}"#)
    });
    let mut report = stand.said(&[Run(ON, 70, 40, Some(10))], 1_000, 0, 40.0);
    report["agentUrl"] = json!(scout.address());
    FleetReads::of(&stand.app).record(&report, false).unwrap();
    stand.seconds(1, &WAITS);
    let before = stand.hands.asked();
    let said = CellOps::of(&stand.app).action(&json!({"cellId":ON,"action":"stop"})).unwrap();
    assert_eq!(said["ok"], true, "{said}");
    stand.seconds(1, &WAITS);
    assert_eq!(stand.hands.asked(), before + 1);
    assert!(stand.hands.done().is_empty(), "the old reading cannot give the card away");
    assert!(!stand.swap().failed.contains_key(ON), "finding an old resident is not the moment it became ready");
    stand.says(&[], 30_000, 0);
    stand.seconds(4, &WAITS);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}

/// A scout can omit a card, and the same report can reach the controller more than once.
impl Stand {
    fn missing_card(&self, stamp: i64) {
        let mut payload = cards::payload(Vec::new(), 10.);
        payload["gpus"].as_array_mut().unwrap().pop();
        payload["time"] = json!(stamp);
        payload["gpusReadAt"] = json!(stamp);
        FleetReads::of(&self.app).record(&payload, false).unwrap();
    }

    fn waiting_for_card(&self, id: &str) -> Value {
        self.proxy(&[(cards::SMALL, Some(self.clock.epoch()), 0, None)]);
        self.tick();
        cards::said(self, id, cards::SMALL)
    }
}

#[test]
fn missing_card_one_report_read_twice_is_not_two_even_after_thirty_seconds() {
    let stand = cards::stand("missing-once");
    let id = cards::group(&stand, 1, &[cards::SMALL]);
    stand.missing_card(12);
    for _ in 0..3 {
        let row = stand.waiting_for_card(&id);
        assert_eq!(row["waits"], json!({"reason":"unreported","card":1}));
        assert!(row["cardFit"]["words"].is_null());
        stand.pass(15);
    }
    stand.missing_card(12);
    assert_eq!(stand.waiting_for_card(&id)["mark"], "held");
    stand.missing_card(13);
    assert_eq!(stand.waiting_for_card(&id)["mark"], "failed");
    assert!(stand.hands.done().is_empty());
}

#[test]
fn missing_card_returns_at_nine_and_a_half_seconds_then_gets_a_whole_new_interval() {
    let stand = cards::stand("missing-twice");
    let id = cards::group(&stand, 1, &[cards::SMALL]);
    stand.missing_card(10);
    stand.pass(2);
    stand.missing_card(11);
    stand.clock.sleep(std::time::Duration::from_millis(7_500));
    cards::report(&stand, &[], 10.);
    assert_eq!(cards::said(&stand, &id, cards::SMALL)["goes"]["reason"], "free");
    stand.missing_card(20);
    stand.pass(1);
    stand.missing_card(21);
    stand.clock.sleep(std::time::Duration::from_millis(28_999));
    assert_eq!(stand.waiting_for_card(&id)["mark"], "held");
    stand.clock.sleep(std::time::Duration::from_millis(1));
    let row = stand.waiting_for_card(&id);
    assert_eq!(row["mark"], "failed");
    assert_eq!(row["waits"]["error"], row["cardFit"]["words"]);
    assert!(row["waits"]["error"].as_str().unwrap().contains("GPU 1 its machine's report does not name"));
    cards::report(&stand, &[], 10.);
    assert_eq!(stand.waiting_for_card(&id)["mark"], "held");
    stand.seconds(1, &[(cards::SMALL, Some(999.), 0, None)]);
    assert_eq!(stand.hands.done(), [format!("start {}", cards::SMALL)]);
}

#[test]
fn missing_card_the_first_request_an_hour_later_gets_no_new_interval_and_restart_forgets() {
    let stand = cards::stand("missing-old");
    let id = cards::group(&stand, 1, &[cards::SMALL]);
    stand.missing_card(1);
    stand.pass(3600);
    stand.missing_card(3601);
    assert_eq!(cards::said(&stand, &id, cards::SMALL)["mark"], "failed");
    assert_eq!(stand.waiting_for_card(&id)["mark"], "failed");
    stand.app.admin.save().unwrap();
    let app = TestApp::with_clock(&stand._folder.path, &[], stand.clock.clone());
    let again = Stand { app, hands: TestHands::default(), ..stand };
    again.missing_card(3602);
    again.pass(31);
    assert_eq!(again.waiting_for_card(&id)["waits"]["reason"], "unreported");
}

#[test]
fn missing_card_uses_another_card_of_the_group_right_away() {
    let stand = cards::stand("missing-spare");
    let groups = OnDemandGroups::of(&stand.app);
    let body = json!({"hostId":"hotel","cards":[0,1],"cellIds":[cards::SMALL],"sliceMinutes":1,"waitSeconds":10});
    let id = groups.create(&body).unwrap()["group"]["id"].clone();
    groups.switch(&json!({"groupId": id, "on":true})).unwrap();
    stand.missing_card(1);
    stand.waiting_for_card(id.as_str().unwrap());
    stand.seconds(1, &[(cards::SMALL, Some(999.), 0, None)]);
    assert_eq!(stand.hands.done(), [format!("start {}", cards::SMALL)]);
    assert_eq!(stand.swap().lane_of(cards::SMALL).unwrap().0, 0);
}

#[test]
fn missing_card_wrong_number_counts_from_the_first_report_even_if_never_seen() {
    let stand = cards::stand("missing-wrong");
    let id = cards::group(&stand, 1, &[cards::SMALL]);
    stand.app.admin.change(|doc| doc["topology"][OnDemandGroups::SECTION][&id]["cards"] = json!([7]));
    stand.missing_card(1);
    assert_eq!(stand.waiting_for_card(&id)["waits"], json!({"reason":"unreported","card":7}));
    stand.pass(30);
    stand.missing_card(2);
    assert_eq!(stand.waiting_for_card(&id)["mark"], "failed");
    assert!(stand.hands.done().is_empty());
}

#[path = "restart/tests.rs"]
mod restart;

/// A check reads no output mark: a card gone for good ends it at once, as any other refusal does.
#[test]
fn missing_card_gone_for_good_ends_a_check() {
    let stand = cards::stand("missing-check");
    cards::group(&stand, 1, &[cards::SMALL]);
    let ready = || stand.app.on_demand.wishes.ready(cards::SMALL, stand.app.now());
    stand.missing_card(1);
    Wishes::ask(&stand.app, cards::SMALL, None).unwrap();
    stand.seconds(1, &[]);
    assert_eq!(ready(), Ok(false), "the card may come back");
    stand.pass(30);
    stand.missing_card(32);
    stand.seconds(1, &[]);
    assert_eq!(ready(), Err("load"));
}
