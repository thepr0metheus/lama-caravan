//! An assembly whose settings changed, and one of unknown size (issue #751). What a run holds its settings changed since change nothing of, and what
//! it gives back of the machine's memory is what it holds now (issue #761).
//! What a start takes only a run of the same settings says: without one it gets the card to itself, and one that did not start there sends
//! nobody away again.

use super::*;
use rules::OnDemandState;

/// ON and LONE on the card, as their runs were measured.
pub(super) const BOTH: [(&str, i64); 2] = [(ON, 16_000), (LONE, 8_000)];

impl Stand {
    /// The machine reports ON and LONE on the card, changed by `but`; so much of its memory is used.
    fn says_but(&self, used_gb: f64, but: impl Fn(&mut Value)) {
        let mut said = self.said_of(&BOTH.map(|(cell, mib)| (cell, mib, 900)), used_gb);
        but(&mut said);
        FleetReads::of(&self.app).record(&said, false).unwrap();
    }

    /// A second later the machine reports these runs, each with the moment it got ready.
    pub(super) fn beats(&self, runs: &[(&str, i64, i64)]) {
        self.pass(1);
        FleetReads::of(&self.app).record(&self.said_of(runs, 20.0), false).unwrap();
    }

    pub(super) fn answers(&self, readiness: Readiness) {
        *self.hands.0.ready.lock().unwrap() = Some(readiness);
    }

    pub(super) fn count(&self, what: &str) -> usize {
        self.hands.done().iter().filter(|said| *said == what).count()
    }

    /// NEXT of unknown size waited for the card, both left it, and it is asked to start.
    pub(super) fn of_unknown_size(name: &str) -> Self {
        let stand = Self::crowded(name, 30_000, 2_048);
        stand.changes(NEXT, "131072");
        stand.holds(&BOTH);
        stand.goes_on(4, &[WAITS]);
        assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("stop {LONE}")]);
        stand
    }

    /// ON and LONE are on the card again, for longer than their slice, and the half a minute NEXT was refused for is over.
    pub(super) fn both_are_back(&self) {
        self.pass(40);
        self.holds(&BOTH);
        self.goes_on(1, &[]);
        self.pass(60);
        self.holds(&BOTH);
    }
}

/// The node of ON in a report, which names it first.
fn on(said: &mut Value) -> &mut serde_json::Map<String, Value> {
    said["llamaNodes"][0].as_object_mut().unwrap()
}

/// Error 4, the reader's experiment on !1227: the settings of ON were changed as it ran, and with a slice of 60 s and a pause of 10 it
/// stood for 133 s. What it holds the machine says now, else its own run's measurement; and that much is free at once when it stops. So
/// with a scout of before, which says no load: that the run got ready is enough.
#[test]
fn one_whose_settings_changed_leaves_on_the_ordinary_terms() {
    for (name, now, before, leaves) in [
        ("read-now", Some(16_000), false, vec![ON]),
        ("less-now", Some(12_000), false, vec![ON, LONE]),
        ("less-now-scout-of-before", Some(12_000), true, vec![ON, LONE]),
        ("at-its-start", None, false, vec![ON]),
    ] {
        let stand = Stand::crowded(&format!("changed-{name}"), 20_000, 2_048);
        stand.changes(ON, "8192");
        stand.says_but(20.0, |said| {
            match now {
                Some(mib) => said["computeApps"][0]["usedMiB"] = json!(mib),
                None => drop(said["computeApps"].as_array_mut().unwrap().remove(0)),
            }
            if before {
                said.as_object_mut().unwrap().remove("gpusReadAt");
            }
        });
        stand.goes_on(1, &[WAITS]);
        assert_eq!(stand.leavers(), leaves, "{name}: 7607 MiB are free, and NEXT needs 20000");
        stand.goes_on(4, &[WAITS]);
        let mut done: Vec<String> = leaves.iter().map(|cell| format!("stop {cell}")).collect();
        done.push(format!("start {NEXT}"));
        assert_eq!(stand.hands.done(), done, "{name}: no word of the machine after the stop is waited for");
    }
}

/// So of the machine's memory: by its own run's measurement, else by what its processes hold now — its scout was started anew as it ran,
/// and names no moment it got ready. What the run before it took, 12 GiB, says nothing of this one.
#[test]
fn the_machine_s_memory_it_held_is_counted_too() {
    for (name, now, leaves) in [
        ("own-run", None, vec![ON]),
        ("scout-anew", Some(12_288_i64), vec![ON]),
        ("scout-anew-holds-less", Some(4_096), vec![ON, LONE]),
    ] {
        let stand = Stand::crowded(&format!("changed-ram-{name}"), 20_000, 12_288);
        stand.takes(NEXT, 20_000, 8_192);
        stand.changes(ON, "8192");
        stand.says_but(60.0, |said| {
            if let Some(mib) = now {
                on(said).remove("ready");
                on(said).insert("ramBytes".to_string(), json!(mib << 20));
            }
        });
        stand.goes_on(1, &[WAITS]);
        assert_eq!(stand.leavers(), leaves, "{name}: 2 GiB are left of the machine's memory, and NEXT needs 8");
        stand.goes_on(4, &[WAITS]);
        let mut done: Vec<String> = leaves.iter().map(|cell| format!("stop {cell}")).collect();
        done.push(format!("start {NEXT}"));
        assert_eq!(stand.hands.done(), done, "{name}");
    }
}

/// Issue #761: a model gives back what its processes hold for themselves now. ON holds 3 GiB more than at its start, and NEXT fits with these 3 alone:
/// the page said for hours that the memory was short, and nobody was asked to leave. The swap goes to its end by the one report it was chosen by.
/// A machine that says no such figure is weighed by the start of the run, never by the most it ever held: that counts the files it read.
#[test]
fn one_gives_back_the_memory_it_holds_now() {
    let own = |mib: i64| Some(json!(mib << 20));
    for (name, now, leaves) in [
        ("three-more", own(5_120), vec![ON]),
        ("as-at-its-start", own(2_048), vec![]),
        ("not-known", Some(Value::Null), vec![]),
        ("scout-of-before", None, vec![]),
        ("not-a-figure", Some(json!("5 GiB")), vec![]),
    ] {
        let stand = Stand::crowded(&format!("own-memory-{name}"), 20_000, 2_048);
        stand.takes(NEXT, 20_000, 7_000);
        stand.app.admin.saving(|doc| {
            let slot = &mut doc["topology"]["serverSlots"][ON];
            slot["peak"] = json!({"ramMiB": 30_000, "ramAt": 950, "vramMiB": [], "of": slot["lastRun"]["of"], "run": 70});
        });
        stand.says_but(60.0, |said| {
            on(said).insert("ramBytes".to_string(), json!(30_000_i64 << 20));
            if let Some(now) = &now {
                on(said).insert("ownRamBytes".to_string(), now.clone());
            }
        });
        stand.goes_on(1, &[WAITS]);
        assert_eq!(stand.leavers(), leaves, "{name}: 2 GiB are left of the machine's memory, and NEXT needs 6.8");
        stand.goes_on(4, &[WAITS]);
        let done = if leaves.is_empty() { vec![] } else { vec![format!("stop {ON}"), format!("start {NEXT}")] };
        assert_eq!(stand.hands.done(), done, "{name}");
    }
}

/// A report with the model's own shared pages makes room for NEXT. With only anonymous pages the group waits.
#[test]
fn the_reported_shared_pages_make_room_for_the_next_model() {
    for (own_kib, used_gb, left) in [
        (23_414_640_i64, 61.5, None),
        (21_320_384, 61.5, Some(21_844.687_5)),
        (20_471 * 1024, 60.0, None),
        (18_478 * 1024, 60.0, Some(21_038.0)),
    ] {
        let stand = Stand::crowded(&format!("shared-pages-{own_kib}"), 20_000, 512);
        stand.takes(ON, 16_000, 20_428);
        stand.takes(NEXT, 20_000, 22_400);
        let report = || {
            stand.says_but(used_gb, |said| {
                on(said).get_mut("ready").unwrap()["ramMiB"] = json!(20_428);
                on(said).insert("ramBytes".to_string(), json!(30_000_i64 << 20));
                on(said).insert("ownRamBytes".to_string(), json!(own_kib << 10));
            })
        };
        report();
        stand.goes_on(5, &[WAITS]);
        if let Some(left) = left {
            // A request may wait for 55 minutes (#761). Another report with the same figures cannot unblock it.
            for seconds in [0, 54 * 60] {
                stand.pass(seconds);
                report();
                stand.goes_on(1, &[WAITS]);
                assert!(stand.hands.done().is_empty());
                let waits = stand.waits(NEXT);
                assert_eq!(waits["reason"], "no-room");
                assert_eq!(waits["lacks"], json!([{"of":"ram","needMiB":22400.0,"leftMiB":left}]));
            }
        } else {
            assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")], "{own_kib} KiB");
        }
    }
}

/// The other half of it: 20 GiB of the model's file and 1 GiB of its own give 1 GiB back, for the machine calls the file's place free already. ON was stopped for
/// 21 GiB, and NEXT had no room after.
#[test]
fn the_mapped_file_of_one_that_leaves_is_not_given_back() {
    let stand = Stand::crowded("own-memory-mapped", 20_000, 512);
    stand.takes(ON, 16_000, 21_504);
    stand.takes(NEXT, 20_000, 4_096);
    let holds = |own_mib: i64| {
        stand.says_but(60.0, |said| {
            on(said).insert("ramBytes".to_string(), json!(21_504_i64 << 20));
            on(said).insert("ownRamBytes".to_string(), json!(own_mib << 20));
        });
    };
    holds(1_024);
    stand.goes_on(3, &[WAITS]);
    assert_eq!((stand.leavers(), stand.hands.done()), (Vec::new(), Vec::new()));
    let short = json!([{"of": "ram", "needMiB": 4_096.0, "leftMiB": 2_048.0 + 1_024.0 + 512.0}]);
    assert_eq!(stand.place(NEXT)["lacks"], short, "what would be left with ON and LONE gone");
    holds(2_560);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON], "negative: with 2.5 GiB of its own it makes the room");
}

/// A run that loads holds a part of what it takes: what its start took is what it is weighed by until it is loaded.
#[test]
fn the_memory_of_one_that_loads_is_that_of_its_start() {
    let stand = Stand::crowded("own-memory-loads", 20_000, 2_048);
    let ram = |loads: bool| {
        stand.says_but(20.0, |said| {
            on(said).insert("ownRamBytes".to_string(), json!(300_i64 << 20));
            if loads {
                on(said).remove("ready");
                on(said).insert("loading".to_string(), json!(true));
            }
        });
        GroupView::all(&stand.app)[0].cell(ON).unwrap().holds(0).ram
    };
    assert_eq!((ram(true), ram(false)), (Some(2_048.0), Some(300.0)));
}

/// What its processes hold of the machine's memory says nothing of the card: a run of no figure there stays, short as that memory may be.
#[test]
fn one_known_by_the_machine_s_memory_alone_stays() {
    let stand = Stand::crowded("known-by-ram", 20_000, 2_048);
    stand.takes(NEXT, 7_000, 8_192);
    stand.changes(ON, "8192");
    stand.says_but(60.0, |said| {
        said["computeApps"].as_array_mut().unwrap().remove(0);
        on(said).remove("ready");
        on(said).insert("ramBytes".to_string(), json!(12_288_i64 << 20));
    });
    stand.proxy(&[WAITS]);
    let said = json!({"card": 0, "leaves": [], "at": null, "why": "unmeasured", "alone": false, "cells": [ON]});
    assert_eq!(stand.place(NEXT), said, "2 GiB are left of the machine's memory, and NEXT needs 8");
    stand.goes_on(4, &[WAITS]);
    assert_eq!(stand.hands.done(), Vec::<String>::new());
}

/// Point 12: nothing says what ON holds. It is not taken off, and the list names it.
#[test]
fn one_nothing_is_known_of_stays() {
    let no_figure = |said: &mut Value| {
        said["computeApps"].as_array_mut().unwrap().remove(0);
        on(said).remove("ready");
    };
    // A scout of before says no load: what ON holds now may be a part of what it takes.
    let may_load = |said: &mut Value| {
        said.as_object_mut().unwrap().remove("gpusReadAt");
        said["computeApps"][0]["usedMiB"] = json!(3_000);
        on(said).remove("ready");
    };
    for (name, but) in [("no-figure", &no_figure as &dyn Fn(&mut Value)), ("may-load", &may_load)] {
        let stand = Stand::crowded(&format!("unknown-resident-{name}"), 20_000, 2_048);
        stand.changes(ON, "8192");
        for _ in 0..6 {
            stand.says_but(20.0, but);
            stand.goes_on(30, &[WAITS]);
        }
        assert_eq!(stand.hands.done(), Vec::<String>::new(), "{name}");
        stand.says_but(20.0, but);
        stand.proxy(&[WAITS]);
        let said = json!({"card": 0, "leaves": [], "at": null, "why": "unmeasured", "alone": false, "cells": [ON]});
        assert_eq!(stand.place(NEXT), said, "{name}");
    }
}

/// A run that loads holds a part of what it takes: what it holds is not known until it is loaded, and nobody is said to leave its card.
#[test]
fn what_a_run_that_loads_holds_is_not_known() {
    let stand = Stand::crowded("loads", 18_000, 2_048);
    stand.changes(ON, "8192");
    let held = |loads: bool| {
        stand.says_but(20.0, |said| {
            said["computeApps"][0]["usedMiB"] = json!(3_000);
            if loads {
                on(said).remove("ready");
                on(said).insert("loading".to_string(), json!(true));
            }
        });
        stand.proxy(&[WAITS]);
        (GroupView::all(&stand.app)[0].cell(ON).unwrap().holds(0).card, stand.place(NEXT)["leaves"].clone())
    };
    assert_eq!(held(true), (None, Value::Null));
    let both = [ON, LONE].map(|cell| json!({"cellId": cell, "at": stand.app.now()}));
    assert_eq!(
        held(false),
        (Some(3_000.0), json!(both)),
        "negative: loaded, it holds so much; 7607 MiB are free, and NEXT needs 18000"
    );
}

/// Trap 15: the controller is started anew, as each deployment does. It knows ON by the report and the document alone.
#[test]
fn a_controller_started_anew_moves_it_too() {
    let mut stand = Stand::crowded("changed-anew", 20_000, 2_048);
    stand.changes(ON, "8192");
    stand.app.admin.save().unwrap();
    stand.app = TestApp::with_clock(&stand._folder.path, &[], stand.clock.clone());
    stand.holds(&BOTH);
    stand.goes_on(60, &[WAITS]);
    assert_eq!(stand.leavers(), Vec::<String>::new(), "their turn is counted from this controller's first pass");
    stand.holds(&BOTH);
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON]);
}

/// Trap 16: the card in the settings of SMALL was changed as it ran. Started before the group took it, it was never put anywhere by the group:
/// it stands where its process is, and gives up that card. It was taken for a run on the other card, outside the group, and stopped there.
#[test]
fn one_whose_card_was_changed_gives_up_the_card_it_stands_on() {
    let stand = cards::stand("card-changed-given-up");
    let id = cards::group(&stand, 1, &[cards::SMALL, cards::BIG]);
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][cards::SMALL]["config"]["DEVICE"] = json!("CUDA0"));
    let beat = || {
        let node = json!({"id": cards::SMALL, "running": true, "phase": "running", "pid": 71, "pids": [71],
            "ready": {"at": 900, "healthSeconds": 30.0, "vramMiB": [{"card": 1, "mib": 9_000}], "ramMiB": 4_096}});
        let mut said = cards::payload(vec![node], 10.0);
        said["computeApps"] = json!([{"gpuUuid": "GPU-1", "pid": 71, "usedMiB": 9_000}]);
        said["gpus"][1]["memoryFreeMiB"] = json!(23_000);
        FleetReads::of(&stand.app).record(&said, false).unwrap();
    };
    let waits = [(cards::BIG, Some(995.0), 0, None)];
    beat();
    stand.goes_on(1, &waits);
    assert_eq!(holder_ids(&cards::lane(&stand, &id, 1)), [cards::SMALL]);
    assert!(!stand.app.on_demand.swap_of(&id).lanes.contains_key(&0), "not on the card of its next start");
    stand.pass(60);
    beat();
    stand.goes_on(1, &waits);
    assert!(matches!(cards::lane(&stand, &id, 1).phase, SwapPhase::Draining { ref from, .. } if *from == [cards::SMALL]));
}

/// Error 5: what NEXT takes of the card is not known — its settings were changed as it stood, or it never ran here. 7.4 GiB were free, it was
/// started beside the two, and after 10 s its requests heard «out of memory». Everybody on the card leaves first, on the ordinary terms.
#[test]
fn one_of_unknown_size_gets_the_card_to_itself() {
    for ran in [true, false] {
        let stand = Stand::crowded(&format!("unknown-size-{ran}"), 30_000, 2_048);
        if ran {
            stand.changes(NEXT, "131072")
        } else {
            stand.never_ran(NEXT)
        }
        stand.holds(&BOTH);
        stand.goes_on(90, &[]);
        assert_eq!(stand.hands.done(), Vec::<String>::new(), "trap 18: nobody waits, and nobody leaves for it");
        stand.holds(&BOTH);
        stand.goes_on(60, &[WAITS, (LONE, None, 1, None)]);
        assert_eq!((stand.leavers(), stand.hands.done()), (Vec::new(), Vec::new()), "point 14: LONE answers");
        let place = stand.place(NEXT);
        assert_eq!(
            (&place["alone"], place["leaves"].as_array().map(Vec::len)),
            (&json!(true), Some(2)),
            "why both leave: {place}"
        );
        stand.holds(&BOTH);
        stand.goes_on(1, &[WAITS]);
        assert_eq!(stand.leavers(), [ON, LONE]);
        stand.goes_on(4, &[WAITS]);
        let begun = [format!("stop {ON}"), format!("stop {LONE}"), format!("start {NEXT}")];
        assert_eq!(stand.hands.done(), begun);
        // Trap 17: measured now, it is weighed as any. The two come back beside it, and that is the one change more.
        stand.ready();
        stand.goes_on(1, &[]);
        let ready = stand.app.now() as i64;
        stand.beats(&[(NEXT, 4_000, ready)]);
        stand.goes_on(3, &[]);
        stand.beats(&[(NEXT, 4_000, ready), (ON, 16_000, 900)]);
        stand.goes_on(3, &[]);
        for _ in 0..10 {
            stand.beats(&[(NEXT, 4_000, ready), (ON, 16_000, 900), (LONE, 8_000, 900)]);
            stand.goes_on(20, &[]);
        }
        let back = stand.hands.done().split_off(begun.len());
        assert_eq!(back, [format!("start {ON}"), format!("start {LONE}")]);
        assert_eq!(holder_ids(&stand.lane()), [ON, NEXT, LONE]);
    }
}

/// A model on the processor: its machine read its cards at the start of ON and found none of its processes there. ON is in nobody's way, and
/// NEXT of unknown size starts beside it at once, as before #751: it waited for the slice of ON.
#[test]
fn one_of_unknown_size_waits_for_nobody_that_holds_nothing_of_the_card() {
    for (name, listed, beside) in
        [("off-the-cards", None, true), ("of-no-figure", Some(0), false), ("on-it-since", Some(4_000), false)]
    {
        let stand = Stand::new(&format!("holds-nothing-{name}"));
        let reports = || {
            let mut said = stand.said_of(&[(ON, 16_000, 900)], 20.0);
            on(&mut said)["ready"]["vramMiB"] = json!([]);
            match listed {
                Some(mib) => said["computeApps"][0]["usedMiB"] = json!(mib),
                None => said["computeApps"] = json!([]),
            }
            FleetReads::of(&stand.app).record(&said, false).unwrap();
        };
        reports();
        stand.goes_on(1, &[]);
        stand.pass(1);
        reports();
        stand.proxy(&[WAITS, (ON, None, 1, None)]);
        let (leaves, place) = (stand.place(NEXT)["leaves"].clone(), stand.place(NEXT));
        assert_eq!(leaves.as_array().map(Vec::len), Some(usize::from(!beside)), "{name}: {place}");
        assert_eq!(
            place["alone"],
            json!(!beside),
            "{name}: nobody leaves for it, so nothing is said of a card to itself: {place}"
        );
        stand.goes_on(2, &[WAITS, (ON, None, 1, None)]);
        let started = if beside { vec![format!("start {NEXT}")] } else { Vec::new() };
        assert_eq!(stand.hands.done(), started, "{name}: ON came a second ago, and answers");
    }
}

/// So of one that waits: its last run held nothing of the cards, and it needs nothing of a full one.
#[test]
fn one_that_needs_nothing_of_the_card_goes_beside_the_others() {
    let stand = Stand::crowded("needs-nothing", 30_000, 2_048);
    stand.never_ran(NEXT);
    let mut said = stand.said_of(&[(NEXT, 4_000, 950)], 20.0);
    on(&mut said)["ready"]["vramMiB"] = json!([]);
    FleetReads::of(&stand.app).record(&said, false).unwrap();
    stand.holds(&[(ON, 23_000), (LONE, 8_000)]);
    stand.goes_on(2, &[WAITS, (ON, None, 1, None)]);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}

/// Point 15 where only ON of the processor stands on the card: NEXT failed there, and nobody has to leave for one more try. Once ON holds
/// something of the card, somebody has.
#[test]
fn one_that_did_not_start_is_tried_again_where_nobody_has_to_leave() {
    let stand = Stand::new("unfit-beside-nothing");
    let reports = |holds: Option<i64>| {
        let mut said = stand.said_of(&[(ON, 16_000, 900)], 20.0);
        on(&mut said)["ready"]["vramMiB"] = json!([]);
        said["computeApps"] = holds.map_or(json!([]), |mib| json!([{"gpuUuid": "GPU-0", "pid": 70, "usedMiB": mib}]));
        FleetReads::of(&stand.app).record(&said, false).unwrap();
    };
    reports(None);
    stand.goes_on(1, &[]);
    stand.pass(1);
    reports(None);
    stand.goes_on(2, &[WAITS]);
    stand.answers(Readiness::Failed("CUDA error: out of memory".to_string()));
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.mark(NEXT), OnDemandState::Failed("CUDA error: out of memory".to_string()));
    stand.pass(40);
    reports(None);
    stand.goes_on(2, &[WAITS]);
    assert_eq!(stand.count(&format!("start {NEXT}")), 2, "half a minute of refusal, and once more: {:?}", stand.hands.done());
    stand.goes_on(1, &[WAITS]);
    stand.pass(400);
    reports(Some(4_000));
    stand.goes_on(2, &[WAITS]);
    assert_eq!((stand.count(&format!("start {NEXT}")), stand.leavers()), (2, Vec::new()), "negative: ON would have to leave");
}

/// Point 13: the card it needs is known, and only the machine's memory is not. The others stay.
#[test]
fn one_whose_machine_memory_alone_is_unknown_goes_beside_the_others() {
    let stand = Stand::crowded("ram-unknown", 30_000, 2_048);
    stand.never_ran(NEXT);
    let mut said = stand.said_of(&[(NEXT, 4_000, 950)], 20.0);
    on(&mut said)["ready"]["ramMiB"] = Value::Null;
    FleetReads::of(&stand.app).record(&said, false).unwrap();
    stand.holds(&BOTH);
    stand.goes_on(2, &[WAITS]);
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}

/// Point 15: NEXT did not start on the card emptied for it. ON and LONE come back, and are not taken off for it again while its settings are
/// the same: its requests hear at once why it did not start, and what a person can do.
#[test]
fn one_that_did_not_start_on_an_empty_card_sends_nobody_away_again() {
    let stand = Stand::of_unknown_size("unfit");
    stand.goes_on(1, &[WAITS]);
    stand.answers(Readiness::Failed("CUDA error: out of memory".to_string()));
    stand.goes_on(1, &[WAITS]);
    assert_eq!(
        stand.mark(NEXT),
        OnDemandState::Failed("CUDA error: out of memory".to_string()),
        "the card is free: nobody is in its way"
    );
    stand.ready();
    stand.beats(&[]);
    stand.goes_on(3, &[]);
    stand.beats(&[(ON, 16_000, 900)]);
    stand.goes_on(3, &[]);
    assert_eq!(
        (stand.count(&format!("start {ON}")), stand.count(&format!("start {LONE}"))),
        (1, 1),
        "they come back by themselves"
    );
    for minute in 0..10 {
        stand.holds(&BOTH);
        stand.goes_on(60, &[WAITS]);
        let words = "CUDA error: out of memory — no other assembly leaves the card for it again with these settings: change them, or switch the group off and on";
        assert_eq!(stand.mark(NEXT), OnDemandState::Failed(words.to_string()), "minute {minute}");
    }
    assert_eq!((stand.count(&format!("stop {ON}")), stand.count(&format!("start {NEXT}"))), (1, 1), "{:?}", stand.hands.done());
    stand.holds(&BOTH);
    stand.proxy(&[]);
    let row = cards::said(&stand, &stand.group(), NEXT);
    assert_eq!(
        row["place"],
        json!({"card": 0, "leaves": [], "at": null, "why": "failed", "alone": true}),
        "said before a request too"
    );
    assert_eq!(row["goes"], json!({"card": null, "reason": "failed"}));
    assert_eq!(
        row["waits"],
        json!({"reason": "failed", "error": "CUDA error: out of memory", "retryAt": null}),
        "it ends by itself never, and the page says the rest in its languages"
    );
}

/// The reader's experiment on !1234: ON of the processor holds nothing of the card and 20 GiB of the machine's memory. NEXT needs 10 of them, no
/// measurement names its card, and it falls every time. ON was taken off for it twelve times in twenty minutes: the card alone was looked at to
/// say that nobody has to leave.
#[test]
fn one_that_did_not_start_sends_nobody_away_for_the_machine_s_memory_either() {
    let stand = Stand::new("unfit-for-memory");
    let measured = |cell: &str, cards: Value, ram: i64| {
        let mut said = stand.said_of(&[(cell, 4_000, 950)], 20.0);
        let ready = &mut on(&mut said)["ready"];
        (ready["vramMiB"], ready["ramMiB"]) = (cards, json!(ram));
        FleetReads::of(&stand.app).record(&said, false).unwrap();
    };
    measured(ON, json!([]), 20_480);
    measured(NEXT, Value::Null, 10_240);
    let reports = |runs: bool, used_gb: f64| {
        let mut said = stand.said_of(if runs { &[(ON, 0, 900)] } else { &[] }, used_gb);
        if runs {
            let ready = &mut on(&mut said)["ready"];
            (ready["vramMiB"], ready["ramMiB"]) = (json!([]), json!(20_480));
        }
        said["computeApps"] = json!([]);
        FleetReads::of(&stand.app).record(&said, false).unwrap();
    };
    let last = |what: &str| stand.hands.done().last().is_some_and(|said| said == what);
    let serves = || !last(&format!("stop {ON}")) && !last(&format!("start {NEXT}"));
    for _ in 0..20 * 60 {
        stand.answers(if last(&format!("start {NEXT}")) {
            Readiness::Failed("CUDA error: out of memory".to_string())
        } else {
            Readiness::Ready(None)
        });
        reports(serves(), if serves() { 56.0 } else { 36.0 });
        stand.goes_on(1, &[WAITS]);
    }
    assert_eq!((stand.count(&format!("stop {ON}")), stand.count(&format!("start {NEXT}"))), (1, 1), "{:?}", stand.hands.done());
    let words = "CUDA error: out of memory — no other assembly leaves the card for it again with these settings: change them, or switch the group off and on";
    assert_eq!(stand.mark(NEXT), OnDemandState::Failed(words.to_string()), "its requests hear why at once");
    reports(true, 40.0);
    // A restart in another group holds RAM even when the switch did not ask for it.
    let view = GroupView::all(&stand.app).remove(0);
    let mut swap = stand.swap();
    let beside = MachineStarts { count: 0, ram_mib: 16_384.0 };
    let demand = ProxyDemand::of(&stand.app).read().unwrap();
    OnDemandSwitch::of(&stand.app).plan(&view, &demand, &mut swap, &beside, stand.app.now());
    assert!(!swap.drains(), "the restart leaves too little RAM to try beside the resident");
    stand.goes_on(2, &[WAITS]);
    assert_eq!(stand.count(&format!("start {NEXT}")), 2, "negative: with memory for both nobody has to leave, and it is tried");
    assert_eq!(stand.count(&format!("stop {ON}")), 1);
}

/// The two ways a person has, a card nobody holds, and a controller started anew: each gives NEXT one more try.
#[test]
fn one_that_did_not_start_is_tried_again_once_something_changed() {
    let failed = |name: &str| {
        let stand = Stand::of_unknown_size(&format!("unfit-{name}"));
        stand.goes_on(1, &[WAITS]);
        stand.answers(Readiness::Failed("CUDA error: out of memory".to_string()));
        stand.goes_on(1, &[WAITS]);
        stand.answers(Readiness::NotYet);
        stand.both_are_back();
        stand.goes_on(5, &[WAITS]);
        assert_eq!(stand.count(&format!("stop {ON}")), 1, "{name}: negative: nothing changed");
        stand.holds(&BOTH);
        stand
    };
    let stand = failed("changed");
    stand.changes(NEXT, "16384");
    stand.goes_on(5, &[WAITS]);
    assert_eq!(
        (stand.count(&format!("stop {ON}")), stand.count(&format!("start {NEXT}"))),
        (2, 2),
        "other settings are another start"
    );

    let stand = failed("another-engine");
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT]["engineId"] = json!("llama-of-may"));
    stand.goes_on(5, &[WAITS]);
    assert_eq!((stand.count(&format!("stop {ON}")), stand.count(&format!("start {NEXT}"))), (2, 2), "so is another engine ID");

    let stand = failed("off-and-on");
    stand.switch(false).unwrap();
    stand.goes_on(6, &[]);
    stand.switch(true).unwrap();
    stand.holds(&[]);
    assert_eq!(stand.mark(NEXT), OnDemandState::Held);
    stand.both_are_back();
    stand.goes_on(5, &[WAITS]);
    assert_eq!(stand.count(&format!("start {NEXT}")), 2, "{:?}", stand.hands.done());

    let stand = failed("free-by-itself");
    for _ in 0..2 {
        stand.beats(&[]);
        stand.goes_on(3, &[WAITS]);
    }
    assert_eq!((stand.count(&format!("stop {ON}")), stand.count(&format!("start {NEXT}"))), (1, 2), "nobody is taken off for it");
    // That try was no fault of its own, and what is remembered of the first one stays.
    stand.answers(Readiness::Silent);
    stand.pass(45 * 60 + 5);
    stand.holds(&[]);
    stand.goes_on(1, &[WAITS]);
    assert!(matches!(stand.mark(NEXT), OnDemandState::Failed(_)), "{:?}", stand.lane());
    stand.answers(Readiness::NotYet);
    stand.both_are_back();
    stand.goes_on(5, &[WAITS]);
    assert_eq!(stand.count(&format!("stop {ON}")), 1, "its machine did not answer once: {:?}", stand.hands.done());

    let mut stand = failed("controller-anew");
    stand.app.admin.save().unwrap();
    stand.app = TestApp::with_clock(&stand._folder.path, &[], stand.clock.clone());
    stand.both_are_back();
    stand.goes_on(5, &[WAITS]);
    assert_eq!(stand.count(&format!("start {NEXT}")), 2, "kept in memory only: a cause may have been an engine updated since");
}

/// Whose fault it was: what befell the assembly itself is remembered — for good where a process of it ran on the card emptied for it, for ten minutes where none did,
/// for what a start is refused by passes (#787). A machine that does not answer and a person's stop say nothing of its settings, and it is tried as any. A run of it
/// that is there already is no failure at all (`a_refused_start_whose_run_is_there_is_waited_for`).
#[test]
fn only_a_fault_of_its_own_is_remembered() {
    let refused = |words: &str| vec![Err(words.to_string())];
    let fell = || Readiness::Failed("the process ended with 1".to_string());
    let limit = 45 * 60 + 5;
    let (good, a_while, not_at_all) = (Some(true), Some(false), None);
    for (name, starts, said, after, own) in [
        ("fell", vec![], fell(), 0, good),
        ("no-process", vec![], Readiness::Unmade("model file not found".to_string()), 0, a_while),
        ("refused", refused("only 3.0 GiB of memory is free"), Readiness::Absent, 0, a_while),
        ("refused-over-a-fall", refused("model file not found"), fell(), 0, a_while),
        (
            "no-memory-for-a-minute",
            vec![Err("only 3.0 GiB VRAM is free on GPU 0".to_string()); 20],
            Readiness::Absent,
            60,
            a_while,
        ),
        ("hangs", vec![], Readiness::NotYet, limit, good),
        ("comes-too-long", vec![], Readiness::Coming, limit, a_while),
        ("silent", refused("hotel unreachable: timed out"), Readiness::Silent, 0, not_at_all),
        ("stopped-by-hand", vec![], Readiness::Absent, limit, not_at_all),
        ("silent-since", vec![], Readiness::Silent, limit, not_at_all),
    ] {
        let stand = Stand::of_unknown_size(&format!("fault-{name}"));
        stand.hands.0.starts.lock().unwrap().extend(starts);
        stand.answers(said);
        if after == 60 {
            stand.goes_on(after, &[WAITS])
        } else {
            stand.goes_on(1, &[WAITS])
        }
        if after == limit {
            // It reports all the while: of a machine that is silent nothing is said at all (`super::super::silent`).
            stand.pass(limit);
            stand.holds(&[]);
        }
        stand.goes_on(1, &[WAITS]);
        assert!(matches!(stand.mark(NEXT), OnDemandState::Failed(_)), "{name}: {:?}", stand.lane());
        let failed = stand.swap().history.back().unwrap()["failedAt"].as_f64().unwrap();
        stand.answers(Readiness::NotYet);
        stand.both_are_back();
        let looks = |leave: bool, when: &str| {
            stand.goes_on(1, &[WAITS]);
            assert_eq!(stand.leavers(), if leave { vec![ON, LONE] } else { vec![] }, "{name}: {when}");
            assert_eq!(matches!(stand.mark(NEXT), OnDemandState::Failed(_)), !leave, "{name}: {when}");
        };
        looks(own.is_none(), "a minute and a half later");
        if own.is_some() {
            stand.pass((failed + 598.0 - stand.app.now()) as u64);
            stand.holds(&BOTH);
            looks(false, "a second before the ten minutes are over");
            looks(own == a_while, "ten minutes later");
        }
    }
}

/// One whose size is known fails as before: half a minute of refusal, and the card is asked for again.
#[test]
fn one_of_known_size_that_failed_is_tried_as_before() {
    let stand = Stand::crowded("known-and-failed", 20_000, 2_048);
    stand.goes_on(5, &[WAITS]);
    stand.answers(Readiness::Failed("the process ended with 1".to_string()));
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.mark(NEXT), OnDemandState::Failed("the process ended with 1".to_string()));
    stand.answers(Readiness::NotYet);
    stand.both_are_back();
    stand.goes_on(1, &[WAITS]);
    assert_eq!(stand.leavers(), [ON]);
}

/// LONE is on its way onto the card NEXT did not start on. The card has room for NEXT by the last report, but LONE has it, and would have to leave: the
/// requests of NEXT hear so at once.
#[test]
fn one_that_did_not_start_hears_so_while_another_comes_onto_the_card() {
    let stand = Stand::of_unknown_size("unfit-behind-a-start");
    stand.goes_on(1, &[WAITS]);
    stand.answers(Readiness::Failed("CUDA error: out of memory".to_string()));
    stand.goes_on(1, &[WAITS]);
    stand.answers(Readiness::NotYet);
    stand.beats(&[]);
    let lone = (LONE, Some(999.0), 0, None);
    stand.goes_on(2, &[lone]);
    assert_eq!(stand.count(&format!("start {LONE}")), 1, "{:?}", stand.hands.done());
    stand.pass(40);
    stand.goes_on(1, &[WAITS, lone]);
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { .. }), "{:?}", stand.lane());
    assert!(matches!(stand.mark(NEXT), OnDemandState::Failed(_)), "{:?}", stand.mark(NEXT));
}

/// The coordinator's point 3: the card is kept for nobody that cannot have it. LAST fits beside the two, and is started with no request.
#[test]
fn the_card_is_not_kept_for_one_that_did_not_start() {
    let stand = Stand::of_unknown_size("unfit-and-others").with_last(4_000);
    // The report LAST was measured by names it on the card: it is not, and NEXT gets the card to itself.
    stand.holds(&[]);
    stand.goes_on(1, &[WAITS]);
    stand.answers(Readiness::Failed("CUDA error: out of memory".to_string()));
    stand.goes_on(1, &[WAITS]);
    stand.answers(Readiness::NotYet);
    stand.both_are_back();
    stand.goes_on(3, &[WAITS]);
    assert_eq!(stand.count(&format!("start {LAST}")), 1, "{:?}", stand.hands.done());
}
