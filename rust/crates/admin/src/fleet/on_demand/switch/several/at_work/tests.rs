//! Who goes beside whom is weighed by what each takes of the card at work (issue #761): by the most its runs were seen to hold, else by its start with a
//! margin. The figures of the fault: a card of 32 607 MiB, 405 of them the driver's; one model took 12 686 as it started and 15 496 at work, the other
//! 16 152 and 16 882. They stood side by side, and one of them fell for want of memory five times in a night.

use super::*;

/// What a run took of the card as it got ready, and the most it was seen to hold; none where nobody saw it.
type Took = (i64, Option<i64>);

const FIRST: Took = (12_686, Some(15_496));
const SECOND: Took = (16_152, Some(16_882));

impl Stand {
    /// ON on the card for longer than its slice, holding `held` of it now, and NEXT off it: each with what its last run took.
    fn working(name: &str, on: Took, held: i64, next: Took) -> Self {
        let stand = Self::new(&format!("at-work-{name}"));
        stand.ran(ON, on);
        stand.ran(NEXT, next);
        stand.works(&[(ON, held)]);
        // NEXT answers somewhere the group does not see: nobody starts it meanwhile.
        stand.goes_on(1, &[(NEXT, None, 1, None)]);
        stand.pass(60);
        stand.works(&[(ON, held)]);
        stand
    }

    /// A run of `cell` is over: its machine measured it as it got ready, and watched the most it held.
    fn ran(&self, cell: &str, (start, most): Took) {
        let ready = json!({"at": 900, "healthSeconds": 30.0, "vramMiB": [{"card": 0, "mib": start}], "ramMiB": 2_048});
        let mut node = json!({"id": cell, "running": true, "phase": "running", "pid": 7, "uptimeSec": 30, "ready": ready});
        if let Some(mib) = most {
            node["peak"] = Self::peak(0, mib);
        }
        self.report_nodes(vec![node], 40.0, None);
    }

    fn peak(card: u32, mib: i64) -> Value {
        json!({"ramMiB": 2_048, "ramAt": 950, "vramMiB": [{"card": card, "mib": mib, "at": 950}]})
    }

    /// The machine reports these on its card, whose driver keeps 405 MiB.
    fn works(&self, runs: &[(&str, i64)]) {
        self.works_but(runs, |_| {});
    }

    fn works_but(&self, runs: &[(&str, i64)], but: impl Fn(&mut Value)) {
        let runs: Vec<(&str, i64, i64)> = runs.iter().map(|(cell, mib)| (*cell, *mib, 900)).collect();
        let mut said = self.said_of(&runs, 20.0);
        said["gpus"][0]["memoryFreeMiB"] = json!(32_607 - 405 - runs.iter().map(|(_, mib, _)| mib).sum::<i64>());
        but(&mut said);
        FleetReads::of(&self.app).record(&said, false).unwrap();
    }

    /// ON was started anew with the settings of now, a process of its own, and its start took 16 000 MiB of the card: it holds `most`, the most it was seen to.
    fn sees_on_take(&self, most: i64) {
        self.works_but(&[(ON, most)], |said| {
            let ready = json!({"at": 980, "healthSeconds": 30.0, "vramMiB": [{"card": 0, "mib": 16_000}], "ramMiB": 2_048});
            (said["llamaNodes"][0]["ready"], said["llamaNodes"][0]["peak"]) = (ready, Self::peak(0, most));
            (said["llamaNodes"][0]["pid"], said["llamaNodes"][0]["pids"], said["computeApps"][0]["pid"]) =
                (json!(90), json!([90]), json!(90));
        });
    }

    /// The machine of `crowded` saw LONE take so much of the card, which holds 8 000 MiB of it now, beside the 16 000 of ON.
    fn sees_lone_take(&self, most: i64) {
        let mut said = self.said_of(&[(ON, 16_000, 900), (LONE, 8_000, 900)], 20.0);
        said["llamaNodes"][1]["peak"] = Self::peak(0, most);
        FleetReads::of(&self.app).record(&said, false).unwrap();
    }

    /// What the group did in five seconds with a request of NEXT, or with none.
    fn does(&self, asked: bool) -> Vec<String> {
        self.goes_on(5, if asked { &[WAITS] } else { &[] });
        self.hands.done()
    }
}

fn start(cell: &str) -> String {
    format!("start {cell}")
}

fn stop(cell: &str) -> String {
    format!("stop {cell}")
}

/// Whichever of them is on the card, and much or little of its work's memory taken already: the other is not started beside it for nobody, and a request of it
/// brings it onto the card in its turn.
#[test]
fn two_that_outgrow_the_card_at_work_take_turns() {
    for (name, on, held, next) in
        [("first", FIRST, 12_686, SECOND), ("second", SECOND, 16_152, FIRST), ("first-grown", FIRST, 15_496, SECOND)]
    {
        let stand = |asked: bool| Stand::working(&format!("turns-{name}-{asked}"), on, held, next);
        assert_eq!(stand(false).does(false), Vec::<String>::new(), "{name}");
        assert_eq!(stand(true).does(true), [stop(ON), start(NEXT)], "{name}");
    }
}

/// To the last MiB, and the pair of small ones that stood on the smaller card of that machine.
#[test]
fn two_the_card_holds_at_work_stand_side_by_side() {
    for (name, on, next) in [
        ("small", (560, Some(582)), (2_200, Some(2_336))),
        ("small-with-margins", (582, Some(582)), (2_336, Some(2_336))),
        ("to-the-last", FIRST, (16_152, Some(16_706))),
    ] {
        for asked in [false, true] {
            let stand = Stand::working(&format!("beside-{name}-{asked}"), on, on.0, next);
            assert_eq!(stand.does(asked), [start(NEXT)], "{name}, a request of it waits: {asked}");
            stand.ready();
            stand.goes_on(1, &[]);
            assert_eq!(holder_ids(&stand.lane()), [ON, NEXT]);
        }
    }
}

/// Nobody saw what the one takes at work, or what is kept is of its settings before: it is weighed by its start and the margin of #712, 5 %, not under
/// 1 GiB, much or little of that taken already. One seen to hold no more than its start took, or less, was not seen at work either.
#[test]
fn what_nobody_saw_is_the_start_and_a_margin() {
    for (name, on, held, next, beside) in [
        ("the-least", (16_000, None), 16_000, (14_154, None), true),
        ("over-the-least", (16_000, None), 16_000, (14_155, None), false),
        ("the-least-grown", (16_000, None), 16_900, (14_154, None), true),
        ("over-the-least-grown", (16_000, None), 16_900, (14_155, None), false),
        ("the-share", (24_000, None), 24_000, (5_978, None), true),
        ("over-the-share", (24_000, None), 24_000, (5_979, None), false),
        ("the-share-of-the-next", (5_000, Some(6_000)), 5_000, (24_954, None), true),
        ("over-the-share-of-the-next", (5_000, Some(6_000)), 5_000, (24_955, None), false),
        ("as-much-as-its-start", (5_000, Some(6_000)), 5_000, (24_954, Some(24_954)), true),
        ("over-as-much-as-its-start", (5_000, Some(6_000)), 5_000, (24_955, Some(24_955)), false),
        ("less-than-its-start", (5_000, Some(6_000)), 5_000, (24_954, Some(20_000)), true),
        ("over-less-than-its-start", (5_000, Some(6_000)), 5_000, (24_955, Some(20_000)), false),
        ("a-mib-over-its-start", (5_000, Some(6_000)), 5_000, (26_201, Some(26_202)), true),
    ] {
        let stand = Stand::working(&format!("margin-{name}"), on, held, next);
        assert_eq!(stand.does(false), if beside { vec![start(NEXT)] } else { Vec::new() }, "{name}");
    }
    for (mib, beside) in [(14_154, true), (14_155, false)] {
        let stand = Stand::working(&format!("margin-of-before-{mib}"), (16_000, None), 16_000, (10_000, Some(30_000)));
        stand.changes(NEXT, "131072");
        stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT].as_object_mut().unwrap().remove("lastRun"));
        stand.ran(NEXT, (mib, None));
        stand.works(&[(ON, 16_000)]);
        assert_eq!(
            stand.does(false),
            if beside { vec![start(NEXT)] } else { Vec::new() },
            "{mib} MiB, and 30 000 before its settings changed"
        );
    }
}

/// ON was started anew with other settings and has not answered yet: the most it was seen to hold is what its start took, which says nothing of its work. It has
/// the margin then. NEXT came beside it by the bare start before, and the first answer brought one of the two down. What it takes as it answers counts from the
/// next report on, less than the margin or more.
#[test]
fn one_that_has_not_answered_yet_has_the_margin() {
    let started = |name: &str, next: i64| {
        let stand = Stand::working(&format!("not-answered-{name}"), (12_000, Some(30_000)), 12_000, (14_000, Some(next)));
        stand.changes(ON, "131072");
        stand.sees_on_take(16_000);
        stand
    };
    assert_eq!(started("fits", 15_178).does(false), [start(NEXT)], "beside 16 000 and the margin of 1 024, to the last MiB");
    let stand = started("grew-little", 15_179);
    assert_eq!(stand.does(false), Vec::<String>::new(), "a MiB too many: by the bare start 1 023 would be left over");
    stand.proxy(&[WAITS]);
    let lacks = json!([{"of": "card", "needMiB": 15_179.0, "leftMiB": 15_178.0}]);
    assert_eq!(stand.waits(NEXT), json!({"reason": "at-work", "card": 0, "lacks": lacks, "beside": [ON]}));
    stand.sees_on_take(16_100);
    assert_eq!(stand.does(false), [start(NEXT)], "it answered, and took 100 MiB more than its start");
    let stand = started("grew-much", 15_178);
    stand.sees_on_take(18_000);
    assert_eq!(stand.does(false), Vec::<String>::new(), "it answered, and took more than the margin");
}

/// A group moves a model between its cards, and a run may hold a little of a card beside its own: the most it took of one of them counts, whichever that was.
#[test]
fn the_card_it_was_seen_on_does_not_matter() {
    for cards in [[(0, 12_686), (1, 15_496)], [(0, 15_496), (1, 300)]] {
        let stand = Stand::working(&format!("seen-on-{cards:?}"), (12_686, None), 12_686, SECOND);
        stand.works_but(&[(ON, 12_686)], |said| {
            let seen: Vec<Value> = cards.iter().map(|(card, mib)| Stand::peak(*card, *mib)["vramMiB"][0].clone()).collect();
            said["llamaNodes"][0]["peak"] = json!({"ramMiB": 2_048, "ramAt": 950, "vramMiB": seen});
        });
        assert_eq!(stand.does(false), Vec::<String>::new(), "{cards:?}");
    }
}

/// The settings of ON were saved anew as it ran. Its next start takes what nobody knows yet; this run takes what it was seen to. A record of some run before
/// this one says nothing of it, and it is weighed by its own start with the margin.
#[test]
fn a_run_comes_to_what_it_was_seen_to_take_whatever_was_saved_since() {
    for (name, own, beside) in [("its-own", true, false), ("of-a-run-before", false, true)] {
        let stand = Stand::working(&format!("saved-since-{name}"), FIRST, 12_686, SECOND);
        if own {
            stand.works_but(&[(ON, 12_686)], |said| said["llamaNodes"][0]["peak"] = Stand::peak(0, 15_496));
        }
        stand.changes(ON, "8192");
        assert_eq!(stand.does(false), if beside { vec![start(NEXT)] } else { Vec::new() }, "{name}");
    }
}

/// What a model takes at work refuses it nothing: one that takes more than its whole card gets it to itself. Nobody is put beside it then, small as it is.
#[test]
fn one_larger_at_work_than_its_card_stands_alone() {
    let stand = Stand::working("larger", FIRST, 12_686, (20_000, Some(40_000))).with_last(1_000);
    stand.works(&[(ON, 12_686)]);
    assert_eq!(stand.does(true), [stop(ON), start(NEXT)]);
    stand.ready();
    stand.goes_on(1, &[]);
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Open);
    for _ in 0..10 {
        stand.pass(55);
        stand.works(&[(NEXT, 20_000)]);
        stand.goes_on(5, &[]);
    }
    assert_eq!(stand.hands.done().len(), 2, "12 202 MiB are free, and LAST takes 1 000: {:?}", stand.hands.done());
    stand.ran(NEXT, (20_000, Some(20_000)));
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["peak"]["vramMiB"][0]["mib"] = json!(20_000));
    stand.works(&[(NEXT, 20_000)]);
    assert_eq!(
        stand.does(false).split_off(2),
        [start(LAST)],
        "negative: seen to take no more than its start, it leaves LAST room with the margin too"
    );
}

/// Those side by side already are parted by nobody, much as they grew: only the next that comes onto the card is weighed so.
#[test]
fn those_side_by_side_already_stay_so() {
    let stand = Stand::working("stay", FIRST, 12_686, SECOND);
    let both = [(ON, 12_686), (NEXT, 16_152)];
    for _ in 0..10 {
        stand.works(&both);
        stand.goes_on(5, &[]);
        stand.pass(55);
    }
    assert_eq!((stand.hands.done(), holder_ids(&stand.lane())), (Vec::new(), vec![ON, NEXT]));
    assert_eq!((stand.mark(ON), stand.mark(NEXT)), (rules::OnDemandState::Open, rules::OnDemandState::Open));
}

/// The one that gave its card up is not put back beside the other for nobody: it would be a minute later, by what their starts took.
#[test]
fn the_one_that_left_is_not_put_back_beside() {
    let stand = Stand::working("left", FIRST, 12_686, SECOND);
    let done = [stop(ON), start(NEXT)];
    assert_eq!(stand.does(true), done);
    stand.ready();
    for _ in 0..10 {
        stand.goes_on(5, &[]);
        stand.pass(55);
        stand.works(&[(NEXT, 16_152)]);
    }
    assert_eq!(stand.hands.done(), done);
}

/// The count right before the first stop is the one they were chosen by: the swap goes to its end by one report. LONE holds 8 000 MiB; seen to take 17 700 at
/// work it leaves too, though ON alone frees enough for the start of NEXT.
#[test]
fn those_who_leave_are_chosen_and_checked_by_one_count() {
    for (most, leaves) in [(8_001, vec![ON]), (17_700, vec![ON, LONE])] {
        let stand = Stand::crowded(&format!("at-work-one-count-{most}"), 16_000, 2_048);
        stand.sees_lone_take(most);
        stand.goes_on(1, &[WAITS]);
        assert_eq!(stand.leavers(), leaves, "LONE takes {most} MiB at work");
        stand.goes_on(4, &[WAITS]);
        let done: Vec<String> = leaves.iter().map(|cell| stop(cell)).chain([start(NEXT)]).collect();
        assert_eq!(stand.hands.done(), done);
    }
}

/// LONE was to stay beside NEXT, and grew as ON ended its answer: nobody is stopped by the count of before, and they are chosen anew.
#[test]
fn one_seen_to_take_more_as_the_card_is_freed_is_weighed_anew() {
    let stand = Stand::crowded("at-work-grew", 16_000, 2_048);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON]);
    stand.sees_lone_take(17_700);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.hands.done(), Vec::<String>::new());
    stand.goes_on(5, &[WAITS]);
    assert_eq!(stand.hands.done(), [stop(ON), stop(LONE), start(NEXT)]);
}

/// What the start of one takes of the card nobody measured, and what it takes of the machine's memory somebody did: it is not started beside anybody for
/// nobody. It was planned there each second, and the plan taken back.
#[test]
fn one_of_unknown_size_is_started_beside_nobody_for_nobody() {
    let stand = Stand::working("unknown", (1_000, Some(1_000)), 1_000, SECOND);
    let ready = json!({"at": 900, "healthSeconds": 30.0, "vramMiB": null, "ramMiB": 2_048});
    let node = json!({"id": NEXT, "running": true, "phase": "running", "pid": 7, "uptimeSec": 30, "ready": ready});
    stand.never_ran(NEXT);
    stand.report_nodes(vec![node], 40.0, None);
    stand.works(&[(ON, 1_000)]);
    stand.goes_on(1, &[]);
    assert_eq!((stand.lane().phase, stand.hands.done()), (SwapPhase::Steady, Vec::new()));
    assert_eq!(stand.does(true), [stop(ON), start(NEXT)], "asked for, it gets the card to itself");
}

/// An engine that loads its model for the first request: it stands on the card and holds nothing of it yet.
#[test]
fn one_that_takes_the_card_only_at_work_is_weighed_too() {
    for (most, beside) in [(Some(15_496), false), (Some(15_320), true)] {
        let stand = Stand::working(&format!("lazy-{most:?}"), (0, most), 0, (16_152, Some(16_882)));
        stand.works_but(&[(ON, 0)], |said| {
            said["computeApps"] = json!([]);
            said["llamaNodes"][0]["ready"]["vramMiB"] = json!([]);
        });
        assert_eq!(stand.does(false), if beside { vec![start(NEXT)] } else { Vec::new() }, "{most:?}");
    }
}

/// What the group's list says of such a wait: another reason than too little memory, for there is enough of it for the start. The figures are those it was
/// weighed by, and those of now alone.
#[test]
fn the_list_says_it_waits_its_turn_and_the_figures_of_the_work() {
    let stand = Stand::working("list", FIRST, 12_686, SECOND);
    let lacks = json!([{"of": "card", "needMiB": 16_882.0, "leftMiB": 16_706.0}]);
    let answers = (ON, None, 1, None);
    stand.proxy(&[WAITS, answers]);
    let mut said = json!({"reason": "at-work", "card": 0, "lacks": lacks, "beside": [ON]});
    assert_eq!(stand.waits(NEXT), said);
    let at = stand.app.now() + 10.0;
    assert_eq!(
        stand.place(NEXT),
        json!({"card": 0, "leaves": [{"cellId": ON, "at": at}], "at": at, "why": null, "alone": false})
    );
    stand.goes_on(1, &[WAITS]);
    let leaving = stand.waits(NEXT);
    assert_eq!((&leaving["reason"], &leaving["why"], &leaving["holder"]), (&json!("draining"), &json!("at-work"), &json!(ON)));
    assert_eq!((&leaving["lacks"], &leaving["beside"]), (&lacks, &json!([ON])));

    let stand = Stand::working("list-of-before", FIRST, 12_686, SECOND);
    stand.proxy(&[WAITS, answers]);
    stand.cards_read_before();
    said["lacks"] = json!([{"of": "card"}]);
    assert_eq!(stand.waits(NEXT), said, "its cards read before ON got ready, the machine says its memory of before");
}

/// Too little memory for the start itself is said as ever, with the figures of the start: more at work changes neither.
#[test]
fn the_list_says_no_room_where_the_start_finds_none() {
    let stand = Stand::working("no-room", FIRST, 12_686, (20_000, Some(31_000)));
    stand.proxy(&[WAITS, (ON, None, 1, None)]);
    assert_eq!(stand.waits(NEXT), json!({"reason": "no-room", "card": 0, "lacks": [{"of": "card"}]}));
    let stand = Stand::working("no-room-at-all", FIRST, 12_686, (32_300, Some(40_000)));
    stand.proxy(&[WAITS]);
    let lacks = json!([{"of": "card", "needMiB": 32_300.0, "leftMiB": 32_202.0}]);
    assert_eq!(stand.waits(NEXT), json!({"reason": "no-room", "card": 0, "lacks": lacks, "without": [ON]}));
}
