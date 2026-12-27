//! Several assemblies leave a card together (issue #751): one that needs more than any of them frees gets the card, as few leave as are
//! needed, nobody leaves while one of them stays, and when one does not stop nobody goes round in circles.

use super::*;

#[path = "again/tests.rs"]
mod again;
#[path = "at_work/tests.rs"]
mod at_work;
#[path = "changed/tests.rs"]
mod changed;
#[path = "refused/tests.rs"]
mod refused;

/// NEXT waits for the card since a while.
const WAITS: (&str, Option<f64>, usize, Option<f64>) = (NEXT, Some(1_000.0), 0, None);

impl Stand {
    /// GPU 0 with ON of 16 000 MiB and LONE of 8 000 on it for longer than their slice, and NEXT, which needs `need`; `ram` MiB each.
    fn crowded(name: &str, need: i64, ram: i64) -> Self {
        let stand = Self::new(name);
        OnDemandGroups::of(&stand.app).add(&json!({"groupId": stand.group(), "cellId": LONE})).unwrap();
        for (cell, mib) in [(ON, 16_000), (LONE, 8_000), (NEXT, need)] {
            stand.measure(cell, mib, ram);
        }
        stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
        stand.goes_on(1, &[]);
        stand.pass(60);
        stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
        stand
    }

    /// LAST kept in the group too, of so much of the card.
    fn with_last(self, mib: i64) -> Self {
        let config = json!({"MODEL_FILE": "proton/last.gguf", "MODEL_NAME": "sierra-last"});
        ServerCells::of(&self.app).fixture_slot("hotel", LAST, Some(&config), None, None).unwrap();
        OnDemandGroups::of(&self.app).add(&json!({"groupId": self.group(), "cellId": LAST})).unwrap();
        self.measure(LAST, mib, 2_048);
        self
    }

    /// The settings of `cell` are saved with another window: its last run is of those before.
    fn changes(&self, cell: &str, window: &str) {
        self.app.admin.saving(|doc| doc["topology"]["serverSlots"][cell]["config"]["CTX_SIZE"] = json!(window));
    }

    /// No run of `cell` is kept.
    fn never_ran(&self, cell: &str) {
        let kept = |field: &str| !["lastRun", "peak"].contains(&field);
        self.app.admin.saving(|doc| doc["topology"]["serverSlots"][cell].as_object_mut().unwrap().retain(|field, _| kept(field)));
    }

    /// The last start of `cell` took other figures than the one before.
    fn takes(&self, cell: &str, mib: i64, ram: i64) {
        self.never_ran(cell);
        self.measure(cell, mib, ram);
    }

    /// The machine reports as its scout does since #751: these run, loaded long ago, each holding so much of the card, 1000 MiB taken beside.
    fn holds(&self, runs: &[(&str, i64)]) {
        self.holds_with_ram(runs, 20.0);
    }

    fn holds_with_ram(&self, runs: &[(&str, i64)], used_gb: f64) {
        let runs: Vec<(&str, i64, i64)> = runs.iter().map(|(cell, mib)| (*cell, *mib, 900)).collect();
        FleetReads::of(&self.app).record(&self.said_of(&runs, used_gb), false).unwrap();
    }

    /// That report, each of its runs with the moment it got ready.
    fn said_of(&self, runs: &[(&str, i64, i64)], used_gb: f64) -> Value {
        let now = self.clock.epoch() as i64;
        let pid = |cell: &str| [ON, LONE, NEXT, LAST].iter().position(|other| *other == cell).unwrap() + 70;
        let nodes: Vec<Value> = runs
            .iter()
            .map(|(cell, mib, ready)| {
                json!({"id": cell, "running": true, "phase": "running", "port": 22_000 + pid(cell), "pid": pid(cell), "pids": [pid(cell)],
                    "uptimeSec": now - ready + 10, "listening": true, "lastError": "",
                    "ready": {"at": ready, "healthSeconds": 30.0, "vramMiB": [{"card": 0, "mib": mib}], "ramMiB": 2_048}})
            })
            .collect();
        let apps: Vec<Value> =
            runs.iter().map(|(cell, mib, _)| json!({"gpuUuid": "GPU-0", "pid": pid(cell), "usedMiB": mib})).collect();
        let used = 1_000 + runs.iter().map(|(_, mib, _)| mib).sum::<i64>();
        json!({"host": {"id": "hotel", "name": "hotel"}, "scoutVersion": "2.80.0", "time": now, "gpusReadAt": now,
            "gpus": [{"index": 0, "uuid": "GPU-0", "name": "NVIDIA GeForce RTX 5090", "vendor": "nvidia", "memoryTotalMiB": 32_607,
                "memoryFreeMiB": 32_607 - used, "memoryUsedMiB": used}],
            "gpuError": "", "computeApps": apps, "cpu": {"ram": {"usedGb": used_gb, "totalGb": 64}}, "llamaNodes": nodes,
            "modelCache": {"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}}})
    }

    /// So many seconds of passes, each with the proxy's word of its moment.
    fn goes_on(&self, count: u64, said: &[(&str, Option<f64>, usize, Option<f64>)]) {
        for _ in 0..count {
            self.pass(1);
            self.proxy(said);
            self.tick();
        }
    }

    /// Who the lane's swap takes off the card; nobody while no swap does.
    fn leavers(&self) -> Vec<String> {
        match self.lane().phase {
            SwapPhase::Draining { from, .. } => from,
            _ => Vec::new(),
        }
    }

    fn place(&self, cell: &str) -> Value {
        cards::said(self, &self.group(), cell)["place"].clone()
    }

    fn waits(&self, cell: &str) -> Value {
        cards::said(self, &self.group(), cell)["waits"].clone()
    }

    /// The machine's last report read its cards a second before the first of its runs got ready.
    fn cards_read_before(&self) {
        self.app.admin.change(|doc| {
            let host = &mut doc["topology"]["hosts"]["hotel"];
            host["gpusReadAt"] = json!(host["llamaNodes"][0]["ready"]["at"].as_i64().unwrap() - 1);
        });
    }
}

/// NEXT needs 30 000 MiB of the 32 607: neither of the two frees enough, both do. Both take no new request from the same moment, both end
/// their answers, both stop, and NEXT starts.
#[test]
fn all_that_are_in_the_way_leave_together() {
    let stand = Stand::crowded("together", 30_000, 2_048);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON, LONE]);
    for cell in [ON, LONE] {
        assert_eq!(stand.mark(cell), rules::OnDemandState::Held, "a new request of {cell} waits in its queue");
        assert_eq!(cards::said(&stand, &stand.group(), cell)["waits"]["next"], NEXT);
    }
    let since = stand.app.now();
    let said = json!({"reason": "draining", "card": 0, "holder": ON, "holders": [ON, LONE], "since": since, "why": "no-room", "expectSeconds": 30.0,
        "lacks": [{"of": "card"}]});
    assert_eq!(stand.waits(NEXT), said);
    stand.goes_on(5, &[WAITS, (LONE, None, 1, None)]);
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "LONE answers still: ON is not stopped before it either");
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("stop {LONE}")]);
    assert_eq!(holder_ids(&stand.lane()), Vec::<&str>::new());
    stand.goes_on(3, &[WAITS]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("stop {LONE}"), format!("start {NEXT}")]);
    stand.ready();
    stand.goes_on(1, &[]);
    let history = stand.swap().history.back().unwrap().clone();
    assert_eq!((&history["from"], &history["fromAll"], &history["to"]), (&json!(ON), &json!([ON, LONE]), &json!(NEXT)));
    assert_eq!(stand.mark(NEXT), rules::OnDemandState::Open);
}

/// One of the two may not leave yet: nobody leaves, and both go as soon as it may.
#[test]
fn nobody_leaves_while_one_of_the_needed_may_not() {
    let stand = Stand::crowded("one-may-not", 30_000, 2_048);
    stand.goes_on(120, &[WAITS, (LONE, None, 1, None)]);
    stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
    let ended = stand.app.now();
    stand.goes_on(9, &[WAITS, (LONE, None, 0, Some(ended))]);
    assert_eq!((stand.lane().phase, stand.hands.done()), (SwapPhase::Steady, Vec::new()), "its agent has its 10 s");
    assert_eq!(stand.mark(ON), rules::OnDemandState::Open, "ON serves on");
    stand.goes_on(1, &[WAITS, (LONE, None, 0, Some(ended))]);
    assert_eq!(stand.leavers(), [ON, LONE], "the longest silent first");
}

/// Where one is enough one leaves, whoever is silent longer, and the group's answer keeps the shape it had.
#[test]
fn one_leaves_where_one_is_enough() {
    for (need, leaves) in [(20_000, ON), (15_000, LONE)] {
        let stand = Stand::crowded(&format!("one-of-two-{need}"), need, 2_048);
        let said = [WAITS, (ON, None, 0, Some(700.0)), (LONE, None, 0, Some(600.0))];
        stand.goes_on(1, &said);
        assert_eq!(stand.leavers(), [leaves], "{need} MiB: LONE is silent longer, and frees 8 000 beside 7 607 free");
        let waits = cards::said(&stand, &stand.group(), NEXT)["waits"].clone();
        assert_eq!((&waits["holder"], waits.get("holders")), (&json!(leaves), None), "one leaves: the words are as they were");
        stand.goes_on(4, &said);
        assert_eq!(stand.hands.done(), [format!("stop {leaves}"), format!("start {NEXT}")]);
        stand.ready();
        stand.goes_on(1, &[]);
        let history = stand.swap().history.back().unwrap().clone();
        assert_eq!((&history["from"], history.get("fromAll")), (&json!(leaves), None));
    }
}

/// The machine's memory is weighed as the card's: NEXT fits the card once either leaves, and the machine only once both do.
#[test]
fn both_leave_for_the_machine_s_memory() {
    for (ram, leaves) in [(24_576, vec![ON, LONE]), (14_336, vec![ON])] {
        let stand = Stand::crowded(&format!("both-for-ram-{ram}"), 15_000, 12_288);
        stand.takes(NEXT, 15_000, ram);
        stand.holds_with_ram(&[(ON, 16_000), (LONE, 8_000)], 60.0);
        stand.goes_on(1, &[WAITS]);
        assert_eq!(stand.leavers(), leaves, "{ram} MiB of 4 GiB free less the 2 kept, and 12 GiB back from each");
    }
}

/// ON stopped for NEXT and LONE did not: NEXT is not started, ON comes back by the ordinary rules and serves, and nobody is stopped for NEXT
/// again but LONE first. Without that memory ON was stopped and started for as long as the request waited.
#[test]
fn one_that_does_not_stop_sends_nobody_round_in_circles() {
    let stand = Stand::crowded("unstopped", 30_000, 2_048);
    let refuse = |count: usize| {
        let mut stops = stand.hands.0.stops.lock().unwrap();
        stops.extend((0..count).map(|_| Err("its process does not end".to_string())));
    };
    stand.hands.0.stops.lock().unwrap().push_back(Ok(()));
    refuse(50);
    stand.goes_on(2, &[WAITS]);
    let both = [format!("stop {ON}"), format!("stop {LONE}")];
    assert_eq!(stand.hands.done(), both);
    assert_eq!((stand.lane().phase.clone(), holder_ids(&stand.lane())), (SwapPhase::Steady, vec![LONE]), "its card stays its");
    assert_eq!((stand.mark(LONE), stand.mark(NEXT)), (rules::OnDemandState::Open, rules::OnDemandState::Held));
    let history = stand.swap().history.back().unwrap().clone();
    assert_eq!(
        (&history["from"], &history["to"], &history["error"]),
        (&json!(ON), &json!(NEXT), &json!(format!("{LONE} did not stop: its process does not end")))
    );
    for _ in 0..5 {
        stand.holds(&[(LONE, 8_000)]);
        stand.goes_on(5, &[WAITS]);
    }
    assert_eq!(stand.hands.done(), both, "half a minute of pause");
    stand.holds(&[(LONE, 8_000)]);
    stand.ready();
    stand.goes_on(7, &[WAITS]);
    let back = [format!("stop {ON}"), format!("stop {LONE}"), format!("start {ON}")];
    assert_eq!(stand.hands.done(), back, "NEXT waits, and cannot have the card: it is ON's again");
    stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
    stand.goes_on(5, &[WAITS, (LONE, None, 1, None)]);
    let answered = (LONE, None, 0, Some(stand.app.now()));
    for _ in 0..120 {
        stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
        stand.goes_on(5, &[WAITS, answered]);
    }
    let done = stand.hands.done();
    let count = |what: &str| done.iter().filter(|said| *said == what).count();
    assert_eq!(
        (count(&format!("stop {ON}")), count(&format!("start {ON}"))),
        (1, 1),
        "ten minutes: ON is touched no more, though it is silent longer than LONE: {done:?}"
    );
    assert!((10..=20).contains(&count(&format!("stop {LONE}"))), "LONE is asked every half a minute: {done:?}");
    stand.hands.0.stops.lock().unwrap().clear();
    stand.goes_on(40, &[WAITS, answered]);
    let last = stand.hands.done().split_off(done.len());
    assert_eq!(last, [format!("stop {LONE}"), format!("stop {ON}"), format!("start {NEXT}")], "LONE first, and it stops now");
}

/// A run of LONE begun anew is another process: whoever is silent longest is asked first again.
#[test]
fn a_new_run_of_one_that_did_not_stop_is_asked_as_any() {
    let stand = Stand::crowded("unstopped-anew", 30_000, 2_048);
    stand.hands.0.stops.lock().unwrap().push_back(Ok(()));
    stand.hands.0.stops.lock().unwrap().push_back(Err("its process does not end".to_string()));
    stand.goes_on(2, &[WAITS]);
    assert_eq!(stand.swap().unstopped.keys().collect::<Vec<_>>(), [LONE]);
    stand.holds(&[(LONE, 8_000)]);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.swap().unstopped.len(), 1, "negative: the same process is up");
    let mut anew = stand.said_of(&[(LONE, 8_000, 900)], 20.0);
    for place in ["/llamaNodes/0/pid", "/llamaNodes/0/pids/0", "/computeApps/0/pid"] {
        *anew.pointer_mut(place).unwrap() = json!(99);
    }
    FleetReads::of(&stand.app).record(&anew, false).unwrap();
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.swap().unstopped.len(), 0, "another process of it is up: the one that did not stop is gone");
}

/// The one that did not stop is gone by the machine's next word: it stopped after all.
#[test]
fn one_that_is_gone_is_stuck_no_more() {
    let stand = Stand::crowded("unstopped-gone", 30_000, 2_048);
    stand.hands.0.stops.lock().unwrap().push_back(Ok(()));
    stand.hands.0.stops.lock().unwrap().push_back(Err("its process does not end".to_string()));
    stand.goes_on(2, &[WAITS]);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.swap().unstopped.len(), 1, "negative: no word of the machine came since");
    stand.holds(&[]);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.swap().unstopped.len(), 0);
}

/// Trap 10 of #751, each while the two end their answers.
#[test]
fn a_request_gone_before_the_first_stop_stops_nobody() {
    let stand = Stand::crowded("request-gone", 30_000, 2_048);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON, LONE]);
    stand.goes_on(2, &[]);
    assert_eq!((stand.lane().phase, stand.hands.done()), (SwapPhase::Steady, Vec::new()));
    assert_eq!((stand.mark(ON), stand.mark(LONE)), (rules::OnDemandState::Open, rules::OnDemandState::Open));
}

/// A person starts LONE again while ON ends its answer: LONE is not cut as it loads, and ON alone frees too little.
#[test]
fn a_load_begun_by_any_of_those_that_leave_keeps_them_all() {
    let stand = Stand::crowded("second-loads-again", 30_000, 2_048);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON, LONE]);
    stand.goes_on(1, &[WAITS, (ON, None, 1, None)]);
    let hand = stand.app.on_demand.starts_by_hand("hotel", LONE, &Value::Null);
    stand.goes_on(3, &[WAITS]);
    assert_eq!((stand.lane().phase, stand.hands.done()), (SwapPhase::Steady, Vec::new()));
    hand.taken(stand.app.now());
}

#[test]
fn a_group_switched_off_as_two_leave_stops_both_and_starts_nobody() {
    let stand = Stand::crowded("off-as-two-leave", 30_000, 2_048);
    stand.goes_on(1, &[WAITS, (LONE, None, 1, None)]);
    assert_eq!(stand.leavers(), Vec::<String>::new());
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON, LONE]);
    stand.switch(false).unwrap();
    stand.goes_on(4, &[]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("stop {LONE}")]);
    assert_eq!(stand.lane().phase, SwapPhase::Steady);
}

#[test]
fn one_taken_out_of_the_group_as_two_leave_is_weighed_anew() {
    let stand = Stand::crowded("out-as-two-leave", 30_000, 2_048);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON, LONE]);
    let removed = OnDemandGroups::of(&stand.app).remove(&json!({"groupId": stand.group(), "cellId": LONE})).unwrap();
    assert_eq!(removed["stopped"]["sent"], false);
    stand.goes_on(1, &[WAITS]);
    // The switch now owns the operator's stop too. It must cancel the other stop of the old pair.
    assert_eq!(stand.hands.done(), [format!("stop {LONE}")], "ON alone frees too little");
}

/// Trap 7: both that left are kept off the card they gave until their machine reports it again.
#[test]
fn neither_that_left_comes_back_at_once() {
    let stand = Stand::crowded("both-yielded", 30_000, 2_048);
    stand.goes_on(2, &[WAITS]);
    let stopped_at = stand.app.now();
    let yielded = stand.swap().yielded;
    assert_eq!(yielded.into_iter().collect::<Vec<_>>(), [(ON.to_string(), (0, stopped_at)), (LONE.to_string(), (0, stopped_at))]);
}

/// Case 22: a request waits for the card, and the group fills it with nobody meanwhile — LAST would have a slice of its own, and NEXT would
/// wait for that too.
#[test]
fn a_card_a_request_waits_for_is_given_to_nobody_idle() {
    let stand = Stand::crowded("kept-for-the-waiting", 30_000, 2_048).with_last(4_000);
    stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
    let answers = (ON, None, 1, None);
    stand.goes_on(5, &[WAITS, answers]);
    assert_eq!(stand.hands.done(), Vec::<String>::new());
    stand.goes_on(3, &[answers]);
    assert_eq!(stand.hands.done(), [format!("start {LAST}")], "negative: nobody waits, and there is room for it");
}

/// NEXT cannot have the card whoever leaves: the machine has too little memory, or the one in its way is not measured. The card is not kept
/// for it, and a request behind it is served.
#[test]
fn a_card_the_waiting_one_cannot_have_is_given_to_the_others() {
    for (name, measured) in [("no-room", true), ("unmeasured", false)] {
        for asked in [false, true] {
            let stand = Stand::crowded(&format!("barred-{name}-{asked}"), 30_000, 2_048).with_last(4_000);
            if measured {
                stand.takes(NEXT, 20_000, 61_440);
            } else {
                stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][LONE].as_object_mut().unwrap().remove("lastRun"));
            }
            let runs = [(ON, 16_000), (LONE, 8_000)];
            stand.holds(&runs);
            if !measured {
                stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][LONE].as_object_mut().unwrap().remove("lastRun"));
                stand.app.admin.change(|doc| {
                    let host = &mut doc["topology"]["hosts"]["hotel"];
                    host["llamaNodes"][1].as_object_mut().unwrap().remove("ready");
                    host["computeApps"].as_array_mut().unwrap().truncate(1);
                });
            }
            let other = (LAST, asked.then_some(1_010.0), 0, None);
            stand.proxy(&[WAITS, other]);
            assert_eq!(stand.place(NEXT)["why"], name);
            assert_eq!(stand.waits(NEXT)["reason"], "no-room", "nobody is ahead");
            stand.goes_on(3, &[WAITS, other]);
            assert_eq!(stand.hands.done(), [format!("start {LAST}")], "{name}, a request of it waits: {asked}");
        }
    }
}

/// What the group's list says of the card NEXT needs, whether a request of it waits or not: who leaves for it, and when.
#[test]
fn the_list_says_who_leaves_for_whom_and_when() {
    let stand = Stand::crowded("place", 30_000, 2_048);
    let ended = stand.app.now() - 4.0;
    for said in [&[(ON, None, 0, Some(ended))][..], &[(ON, None, 0, Some(ended)), WAITS]] {
        stand.proxy(said);
        let leaves = json!([{"cellId": LONE, "at": stand.app.now()}, {"cellId": ON, "at": ended + 10.0}]);
        assert_eq!(stand.place(NEXT), json!({"card": 0, "leaves": leaves, "at": ended + 10.0, "why": null, "alone": false}));
    }
    assert_eq!(stand.place(ON), Value::Null, "negative: it is on the card");
    stand.takes(NEXT, 7_000, 2_048);
    stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
    assert_eq!(stand.place(NEXT), json!({"card": 0, "leaves": [], "at": null, "why": null, "alone": false}), "beside them");
}

/// Issue #755: the card had room, the machine lacked memory, and the list knew the card alone. Each memory that is short is named, `waits` and
/// `place` alike, with what the start needs and what there would be with everybody gone; the 2 GiB kept for the machine are in neither.
#[test]
fn the_list_names_each_memory_that_stays_short_and_its_figures() {
    let ram = json!({"of": "ram", "needMiB": 61_440.0, "leftMiB": 47_104.0});
    let card = json!({"of": "card", "needMiB": 32_000.0, "leftMiB": 31_607.0});
    for (name, takes, lacks) in [
        ("ram", (20_000, 61_440), json!([ram])),
        ("card", (32_000, 2_048), json!([card])),
        ("both", (32_000, 61_440), json!([ram, card])),
    ] {
        let stand = Stand::crowded(&format!("short-of-{name}"), 30_000, 2_048);
        stand.takes(NEXT, takes.0, takes.1);
        stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
        stand.proxy(&[WAITS]);
        let without = json!([ON, LONE]);
        assert_eq!(
            stand.place(NEXT),
            json!({"card": 0, "leaves": [], "at": null, "why": "no-room", "alone": false, "lacks": lacks, "without": without}),
            "{name}"
        );
        assert_eq!(stand.waits(NEXT), json!({"reason": "no-room", "card": 0, "lacks": lacks, "without": without}), "{name}");
        // Its cards read before ON got ready, the machine says its memory of before: which one is short is said, and no figure of it.
        stand.cards_read_before();
        assert_eq!(stand.place(NEXT), Value::Null, "{name}");
        let named: Vec<Value> = lacks.as_array().unwrap().iter().map(|one| json!({"of": one["of"]})).collect();
        assert_eq!(stand.waits(NEXT), json!({"reason": "no-room", "card": 0, "lacks": named}), "{name}");
    }
}

/// Those there leave for it once they may, so nothing stays short: the memory that is short meanwhile is named, and no figure. It is named the
/// same while they end their answers (trap 12 of #755: that word had the card alone too).
#[test]
fn the_memory_short_until_they_leave_is_named_with_no_figure() {
    for (name, takes, lacks) in [
        ("ram", (7_000, 45_056), json!([{"of": "ram"}])),
        ("card", (30_000, 2_048), json!([{"of": "card"}])),
        ("both", (30_000, 45_056), json!([{"of": "ram"}, {"of": "card"}])),
    ] {
        let stand = Stand::crowded(&format!("short-until-{name}"), 30_000, 2_048);
        stand.takes(NEXT, takes.0, takes.1);
        stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
        let answers = (ON, None, 1, None);
        stand.proxy(&[WAITS, answers]);
        assert_eq!(stand.waits(NEXT), json!({"reason": "no-room", "card": 0, "lacks": lacks}), "{name}");
        assert_eq!(stand.place(NEXT).get("lacks"), None, "{name}: they leave");
        stand.goes_on(1, &[WAITS]);
        let said = stand.waits(NEXT);
        assert_eq!((&said["reason"], &said["why"], &said["lacks"]), (&json!("draining"), &json!("no-room"), &lacks), "{name}");
        assert_eq!(said.get("without"), None, "{name}");
    }
}

/// No figure says which memory is short: what it needs was never measured. The list says that it names none, and the page keeps its words of before.
#[test]
fn the_list_names_no_memory_nobody_weighed() {
    let stand = Stand::crowded("short-of-unknown", 30_000, 2_048);
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT].as_object_mut().unwrap().remove("lastRun"));
    stand.proxy(&[WAITS, (ON, None, 1, None)]);
    assert_eq!(stand.waits(NEXT), json!({"reason": "no-room", "card": 0, "lacks": []}));
    assert_eq!(stand.place(NEXT)["alone"], true);
}

/// An admitted pair takes both cards. No shortage remains once its resident leaves.
#[test]
fn the_list_names_no_memory_to_a_model_of_two_cards() {
    let stand = train_queue("short-of-a-pair");
    stand.takes(ON, 20_000, 4_096);
    cards::report(&stand, &[cards::SMALL], 10.0);
    stand.proxy(&[]);
    stand.tick();
    stand.pass(60);
    cards::report(&stand, &[cards::SMALL], 10.0);
    stand.proxy(&[(ON, Some(901.0), 0, None), (cards::SMALL, None, 0, Some(stand.app.now() - 11.0))]);
    stand.tick();
    let said = stand.waits(ON);
    assert_eq!((&said["reason"], &said["holder"], &said["lacks"]), (&json!("draining"), &json!(cards::SMALL), &json!([])));
}

/// The line for an occupied card: the oldest request goes first of those that can have it, and the list says so.
#[test]
fn one_in_line_waits_behind_the_first_that_can_have_the_card() {
    let stand = Stand::crowded("in-line", 30_000, 2_048).with_last(9_000);
    stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
    let line = [WAITS, (LAST, Some(1_010.0), 0, None), (ON, None, 1, None)];
    stand.proxy(&line);
    let waits = |cell: &str| stand.waits(cell);
    assert_eq!(
        (waits(NEXT)["reason"].clone(), waits(LAST)),
        (json!("no-room"), json!({"reason": "behind", "card": 0, "first": NEXT}))
    );
    assert_eq!(
        stand.place(LAST)["leaves"],
        json!([{"cellId": LONE, "at": stand.app.now()}]),
        "who leaves for it once its turn comes"
    );
    stand.goes_on(3, &line);
    assert_eq!(stand.hands.done(), Vec::<String>::new(), "LONE is not taken off for LAST before NEXT, which waits longer");
    stand.takes(NEXT, 20_000, 61_440);
    stand.holds(&[(ON, 16_000), (LONE, 8_000)]);
    stand.proxy(&line);
    assert_eq!((waits(NEXT)["reason"].clone(), waits(LAST)["reason"].clone()), (json!("no-room"), json!("no-room")));
    stand.goes_on(2, &line);
    assert_eq!(stand.hands.done(), [format!("stop {LONE}")], "NEXT cannot have the card, and LAST need not wait for it");
}

/// After a stop that failed nobody is asked for half a minute: the list counts down to the end of that pause, and no sooner.
#[test]
fn the_list_counts_the_pause_after_a_stop_that_failed() {
    let stand = Stand::crowded("place-in-the-pause", 20_000, 2_048);
    stand.hands.0.stops.lock().unwrap().push_back(Err("its process does not end".to_string()));
    stand.goes_on(2, &[WAITS]);
    let tried = stand.app.now();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    stand.goes_on(4, &[WAITS]);
    let leaves = json!([{"cellId": ON, "at": tried + 30.0}]);
    assert_eq!(stand.place(NEXT), json!({"card": 0, "leaves": leaves, "at": tried + 30.0, "why": null, "alone": false}));
}

/// Nothing is promised by figures that are not of now: a run that got ready after the cards were read, one the machine did not name yet, a
/// machine silent for long, a proxy that says nothing.
#[test]
fn the_list_promises_nothing_by_a_word_of_before() {
    let stand = Stand::crowded("place-of-before", 30_000, 2_048);
    let runs = [(ON, 16_000), (LONE, 8_000)];
    let row = || cards::said(&stand, &stand.group(), NEXT);
    let unsaid = |why: &str| assert_eq!(row().get("place"), Some(&Value::Null), "{why}");
    stand.proxy(&[WAITS]);
    assert_eq!(row()["place"]["at"], stand.app.now(), "negative: the word is of now");
    stand.cards_read_before();
    unsaid("the cards were read before ON got ready");
    stand.holds(&runs);
    assert_ne!(row()["place"], Value::Null);
    stand.pass(300);
    stand.proxy(&[WAITS]);
    assert_eq!(
        (row()["waits"]["reason"].clone(), row().get("place")),
        (json!("silent"), None),
        "its machine is silent for five minutes"
    );
    stand.holds(&runs);
    assert_ne!(row()["place"], Value::Null);
    stand.pass(60);
    unsaid("the proxy's word is a minute old");
}

/// Right after a start of the group's own the machine's last word still names nobody on the card. Nothing is promised by it, whether the
/// scout says when it read its cards or is an older one: the list would say that nobody knows what the one on the card holds.
#[test]
fn the_list_promises_nothing_until_the_machine_names_the_one_that_just_started() {
    for says_when in [true, false] {
        let stand = Stand::new(&format!("just-started-{says_when}"));
        for (cell, mib) in [(ON, 16_000), (NEXT, 20_000)] {
            stand.measure(cell, mib, 2_048);
        }
        let report = |runs: &[(&str, i64, i64)]| {
            let mut said = stand.said_of(runs, 20.0);
            if !says_when {
                said.as_object_mut().unwrap().remove("gpusReadAt");
            }
            FleetReads::of(&stand.app).record(&said, false).unwrap();
        };
        report(&[]);
        stand.goes_on(1, &[(ON, Some(990.0), 0, None)]);
        stand.ready();
        stand.goes_on(2, &[]);
        assert_eq!((stand.hands.done(), holder_ids(&stand.lane())), (vec![format!("start {ON}")], vec![ON]));
        assert_eq!(stand.place(NEXT), Value::Null, "the report is of before the start, says_when: {says_when}");
        stand.pass(1);
        report(&[(ON, 16_000, stand.clock.epoch() as i64 - 2)]);
        stand.proxy(&[]);
        assert_eq!(stand.place(NEXT)["leaves"][0]["cellId"], ON, "negative: it names ON now, says_when: {says_when}");
    }
}

/// A machine of two cards and one group on both, an assembly on each for longer than its slice: WIDE on the RTX 3090 and SMALL on the RTX
/// 5090, 9 000 MiB each. NEXT waits: it needs 23 000, so there is room beside neither, and on either once it is empty.
struct TwoCards {
    stand: Stand,
    group: String,
}

impl TwoCards {
    fn new(name: &str) -> Self {
        let stand = cards::stand(name);
        let config = json!({"MODEL_FILE": "proton/next.gguf", "DEVICE": "CUDA0", "MODEL_NAME": "sierra-next"});
        ServerCells::of(&stand.app).fixture_slot("hotel", NEXT, Some(&config), None, None).unwrap();
        let ready = json!({"at": 900, "healthSeconds": 30.0, "vramMiB": [{"card": 0, "mib": 23_000}], "ramMiB": 2_048});
        let node = json!({"id": NEXT, "running": true, "phase": "running", "pid": 7, "uptimeSec": 30, "ready": ready});
        FleetReads::of(&stand.app).record(&cards::payload(vec![node], 10.0), false).unwrap();
        let mut two = Self { stand, group: String::new() };
        two.reports(0);
        let groups = OnDemandGroups::of(&two.stand.app);
        let cells = [cards::WIDE, cards::SMALL, NEXT];
        let body = json!({"hostId": "hotel", "cards": [0, 1], "cellIds": cells, "sliceMinutes": 1, "waitSeconds": 10});
        let id = groups.create(&body).unwrap()["group"]["id"].as_str().unwrap().to_string();
        groups.switch(&json!({"groupId": id, "on": true})).unwrap();
        two.group = id;
        two.stand.pass(1);
        two.reports(0);
        two.stand.goes_on(1, &[]);
        two.stand.pass(60);
        two.reports(0);
        two
    }

    /// Both run, and something apart from the group holds so much of the RTX 5090.
    fn reports(&self, apart: i64) {
        let now = self.stand.clock.epoch() as i64;
        let runs = [(cards::WIDE, 0, 9_000), (cards::SMALL, 1, 9_000)];
        let nodes = runs.map(|(cell, card, mib)| {
            let ready = json!({"at": 900, "healthSeconds": 30.0, "vramMiB": [{"card": card, "mib": mib}], "ramMiB": 2_048});
            json!({"id": cell, "running": true, "phase": "running", "pid": 70 + card, "pids": [70 + card], "uptimeSec": now - 890, "ready": ready})
        });
        let mut said = cards::payload(nodes.to_vec(), 20.0);
        said["computeApps"] =
            json!(runs.map(|(_, card, mib)| json!({"gpuUuid": format!("GPU-{card}"), "pid": 70 + card, "usedMiB": mib})));
        for (card, total, used) in [(0, 24_576, 10_000), (1, 32_607, 10_000 + apart)] {
            said["gpus"][card]["memoryUsedMiB"] = json!(used);
            said["gpus"][card]["memoryFreeMiB"] = json!(total - used);
        }
        said["gpusReadAt"] = json!(now);
        FleetReads::of(&self.stand.app).record(&said, false).unwrap();
    }

    /// The card the list names for NEXT, who leaves it and when.
    fn named(&self) -> (Value, Value) {
        let place = cards::said(&self.stand, &self.group, NEXT)["place"].clone();
        (place["card"].clone(), place["leaves"].clone())
    }
}

/// The card NEXT gets is the one that frees first, not the first of the group: the list names it, and the switch gives it.
#[test]
fn of_two_cards_the_one_that_frees_first_is_named_and_given() {
    for (answered, quiet, card) in [(cards::WIDE, cards::SMALL, 1), (cards::SMALL, cards::WIDE, 0)] {
        let two = TwoCards::new(&format!("two-cards-{card}"));
        let now = two.stand.app.now();
        let line = [WAITS, (answered, None, 0, Some(now - 4.0))];
        two.stand.proxy(&line);
        assert_eq!(two.named(), (json!(card), json!([{"cellId": quiet, "at": now}])));
        two.stand.goes_on(3, &line);
        assert_eq!(two.stand.hands.done(), [format!("stop {quiet}")]);
    }
}

/// Something apart from the group holds so much of the RTX 5090 that NEXT does not fit there even alone: the list names the other card,
/// though its assembly leaves later.
#[test]
fn a_card_it_cannot_have_is_not_named_before_one_it_can() {
    let two = TwoCards::new("two-cards-no-room");
    let now = two.stand.app.now();
    two.stand.proxy(&[WAITS, (cards::WIDE, None, 0, Some(now - 4.0))]);
    assert_eq!(two.named().0, json!(1), "negative: with room there it is the one that frees first");
    two.reports(10_000);
    assert_eq!(two.named(), (json!(0), json!([{"cellId": cards::WIDE, "at": now + 6.0}])));
}

/// SMALL did not stop when it was asked: a card that will free is named before one that may not, though its assembly leaves later.
#[test]
fn a_card_somebody_did_not_stop_on_is_not_named_before_a_sure_one() {
    let two = TwoCards::new("two-cards-stuck");
    two.stand.hands.0.stops.lock().unwrap().push_back(Err("its process does not end".to_string()));
    let answered = |ago: f64| [WAITS, (cards::WIDE, None, 0, Some(two.stand.app.now() - ago))];
    two.stand.goes_on(2, &answered(1.0));
    assert_eq!(two.stand.hands.done(), [format!("stop {}", cards::SMALL)]);
    let ends = two.stand.app.now() + 30.0;
    two.stand.pass(27);
    two.reports(0);
    two.stand.proxy(&answered(2.0));
    let frees = two.stand.app.now() + 8.0;
    assert!(frees > ends, "negative: by the moment alone the card of SMALL is the sooner");
    assert_eq!(two.named(), (json!(0), json!([{"cellId": cards::WIDE, "at": frees}])));
}

impl Stand {
    fn pair_line(name: &str) -> Self {
        let stand = train_queue(name);
        OnDemandGroups::of(&stand.app).add(&json!({"groupId":stand.group(), "cellId":cards::WIDE})).unwrap();
        cards::report(&stand, &[cards::SMALL], 10.);
        stand
    }
}

#[test]
fn pair_line_keeps_the_free_gpu_until_cancellation_then_releases_it_in_the_same_pass() {
    let stand = Stand::pair_line("pair-line-free-card-cancel");
    let later = (cards::WIDE, Some(999.), 0, None);
    let busy = (cards::SMALL, None, 1, None);
    let first = (ON, Some(998.), 0, None);
    stand.seconds(3, &[first, later, busy]);
    assert!(stand.swap().lane_of(cards::WIDE).is_none());
    assert!(stand.hands.done().is_empty());
    stand.seconds(1, &[later, busy]);
    assert_eq!(stand.swap().booked(cards::WIDE), Some(0));
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Open);
}

#[test]
fn pair_line_preserves_an_older_single_and_the_order_of_two_pairs() {
    let stand = Stand::pair_line("pair-line-order");
    let single = (cards::WIDE, Some(997.), 0, None);
    let first = (NEXT, Some(998.), 0, None);
    let second = (ON, Some(999.), 0, None);
    stand.seconds(1, &[second, first, single]);
    assert_eq!(stand.swap().booked(cards::WIDE), Some(0));

    let stand = Stand::pair_line("pair-line-two");
    let busy = (cards::SMALL, None, 1, None);
    let later = (cards::WIDE, Some(1_000.), 0, None);
    stand.seconds(1, &[second, later, first, busy]);
    assert!(stand.swap().lane_of(cards::WIDE).is_none());
    stand.pass(1);
    cards::report(&stand, &[], 10.);
    stand.seconds(1, &[later, second, first]);
    assert_eq!(stand.swap().booked(NEXT), Some(0));
    stand.seconds(1, &[later, second]);
    assert_eq!(stand.swap().booked(ON), Some(1));
    assert!(stand.hands.done().is_empty());
}

#[test]
fn pair_line_holds_the_resident_after_its_slice_without_cutting_an_answer_short() {
    let stand = Stand::pair_line("pair-line-answer");
    let first = (ON, Some(998.), 0, None);
    let busy = (cards::SMALL, None, 1, None);
    let later = (cards::WIDE, Some(999.), 0, None);
    stand.seconds(1, &[first, busy, later]);
    stand.pass(298);
    cards::report(&stand, &[cards::SMALL], 10.);
    stand.seconds(1, &[first, busy, later]);
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Open);
    stand.seconds(3, &[first, busy, later]);
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Held);
    assert!(stand.hands.done().is_empty());
    stand.seconds(1, &[first, later, (cards::SMALL, Some(1_302.), 0, Some(1_303.))]);
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL)]);
    stand.pass(1);
    cards::report(&stand, &[], 10.);
    stand.seconds(2, &[first, later]);
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL), format!("start {ON}")]);
}

#[test]
fn pair_line_loses_its_turn_on_refusal_or_when_the_measurement_no_longer_fits() {
    for why in ["refused", "ram", "card", "cancel"] {
        let stand = Stand::pair_line(&format!("pair-line-{why}"));
        let first = (ON, Some(998.), 0, None);
        let later = (cards::WIDE, Some(999.), 0, None);
        stand.seconds(1, &[first]);
        stand.pass(11);
        stand.seconds(1, &[first]);
        assert!(stand.swap().drains());
        let group = stand.group();
        match why {
            "refused" => {
                stand.app.on_demand.swaps().get_mut(&group).unwrap().record_failure(ON, "refused".into(), stand.app.now())
            }
            "ram" => stand.takes(ON, 9_000, 90_112),
            "card" => stand.takes(ON, 28_000, 4_096),
            _ => {}
        }
        cards::report_with_card(&stand, &[cards::SMALL], 10., Some((0, 23_000.)));
        let line = [later, first];
        stand.seconds(1, if why == "cancel" { &line[..1] } else { &line });
        assert_eq!(stand.swap().booked(cards::WIDE), Some(0), "{why}");
        assert!(stand.hands.done().is_empty(), "{why}");
        assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Open);
    }
}

#[test]
fn pair_line_lets_a_resident_answer_what_it_was_asked_before_the_pair() {
    let stand = Stand::pair_line("pair-line-older-queue");
    let first = (ON, Some(998.), 0, None);
    // One answer runs, and the next in its queue came before the request of the pair.
    let older = (cards::SMALL, Some(997.), 1, None);
    stand.seconds(1, &[first, older]);
    stand.pass(298);
    cards::report(&stand, &[cards::SMALL], 10.);
    stand.seconds(4, &[first, older]);
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Open);
    assert!(stand.hands.done().is_empty());
    stand.seconds(3, &[first, (cards::SMALL, Some(999.), 1, None)]);
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Held);
}

/// A check takes no model somebody works with, not even once its slice is over: the pair it asks for waits.
#[test]
fn pair_line_of_a_check_leaves_the_resident_somebody_works_with() {
    let stand = Stand::pair_line("pair-line-check");
    let busy = (cards::SMALL, None, 1, None);
    Wishes::ask(&stand.app, ON, None).unwrap();
    stand.seconds(1, &[busy]);
    stand.pass(298);
    cards::report(&stand, &[cards::SMALL], 10.);
    stand.seconds(4, &[busy]);
    assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Open);
    // Between two of its requests the model is not stopped either.
    stand.seconds(1, &[(cards::SMALL, None, 0, Some(stand.clock.epoch()))]);
    assert!(stand.hands.done().is_empty());
}
