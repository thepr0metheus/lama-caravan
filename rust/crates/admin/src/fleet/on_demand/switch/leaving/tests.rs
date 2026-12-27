//! An assembly taken out of a group switched on, while its machine still stops it (issue #763). The other groups go on, and this one waits as it
//! always did: its card is not free, and what was starting on it is no steady card yet.

use super::*;
use crate::tests::StandIn;
use std::sync::mpsc;
use std::time::Duration;

const LONG: Duration = Duration::from_secs(20);

impl Stand {
    /// The switch decides a start at one pass and asks for it at the next.
    fn two_ticks(&self) {
        self.tick();
        self.tick();
    }
}

#[test]
fn nobody_starts_on_the_card_of_an_assembly_that_leaves_before_it_stopped() {
    let stand = Stand::new("leaving");
    let (asked, stopping) = mpsc::channel();
    let (let_stop, stopped) = mpsc::channel::<()>();
    let (asked, stopped) = (Mutex::new(asked), Mutex::new(stopped));
    let scout = StandIn::scout("hotel", move |request| {
        if !request.starts_with("POST /api/llama-node/stop") {
            return StandIn::answer("404 Not Found", "", b"nothing here");
        }
        asked.lock().unwrap().send(()).unwrap();
        let _until = stopped.lock().unwrap().recv_timeout(LONG);
        StandIn::answer("200 OK", "Content-Type: application/json\r\n", br#"{"ok": true}"#)
    });
    // ON starts for a request: its machine names no run of it yet, and what it takes of the card nobody has measured.
    stand.report(&[], 10.0);
    stand.proxy(&[(ON, Some(995.0), 0, None)]);
    stand.two_ticks();
    assert_eq!(stand.hands.done(), [format!("start {ON}")]);
    let address = json!(scout.address());
    stand.app.admin.saving(|doc| crate::store::topology::Topology::of(doc).hosts()["hotel"]["agentUrl"] = address.clone());
    let id = stand.group();
    let (during, after) = std::thread::scope(|scope| {
        let removed = scope.spawn(|| OnDemandGroups::of(&stand.app).remove(&json!({"groupId": id, "cellId": ON})));
        let asked = stopping.recv_timeout(LONG);
        stand.proxy(&[(NEXT, Some(996.0), 0, None)]);
        stand.two_ticks();
        let during = stand.hands.done();
        let_stop.send(()).unwrap();
        removed.join().unwrap().unwrap();
        assert!(asked.is_ok(), "its machine was asked to stop it");
        stand.two_ticks();
        (during, stand.hands.done())
    });
    assert_eq!(during, [format!("start {ON}")], "the card is not free while the one that leaves it stops");
    assert_eq!(after, [format!("start {ON}"), format!("start {NEXT}")], "and once it stopped, the one that waits comes");
}

#[test]
fn nobody_starts_on_the_reserved_card_until_the_engine_restart_finishes() {
    let stand = Stand::new("leaving-restart");
    stand.report(&[], 10.0);
    stand.proxy(&[(NEXT, Some(995.0), 0, None)]);
    let group = stand.group();
    stand.restarting(&group, ON);
    stand.two_ticks();
    assert!(stand.hands.done().is_empty());
    stand.app.admin.saving(|doc| {
        doc.remove("engineMoves");
    });
    stand.two_ticks();
    assert_eq!(stand.hands.done(), [format!("start {NEXT}")]);
}

impl Stand {
    fn restarting(&self, group: &str, cell: &str) {
        self.app.admin.saving(|doc| {
            doc.insert(
                "engineMoves".into(),
                json!({"sample":{"restarts":[{
                    "cellId":cell,"hostId":"hotel","output":"old","name":"Reading","place":{"group":{"id":group}},
                    "to":{"number":"E1","rowId":"r-0000000000000001","version":"v1"},"tries":0,
                    "after":null,"phase":"starting","silent":false
                }]}}),
            );
        });
    }
}

#[test]
fn a_restart_keeps_only_its_own_card() {
    let stand = cards::stand("restart-beside");
    let desk = OnDemandGroups::of(&stand.app);
    let body = json!({"hostId":"hotel","cards":[0,1],"cellIds":[cards::SMALL,cards::WIDE]});
    let group = desk.create(&body).unwrap()["group"]["id"].as_str().unwrap().to_string();
    desk.switch(&json!({"groupId":group,"on":true})).unwrap();
    stand.restarting(&group, cards::SMALL);
    stand.proxy(&[(cards::SMALL, Some(900.), 0, None), (cards::WIDE, Some(950.), 0, None)]);
    stand.two_ticks();
    assert_eq!(stand.hands.done(), [format!("start {}", cards::WIDE)]);
    assert_eq!(cards::placed(&stand, cards::WIDE), 0);
}

#[test]
fn taking_out_a_resident_waits_for_its_answer() {
    let stand = Stand::new("removed-while-answering");
    let output = stand.output(ON);
    stand.found(&[ON]);
    stand.proxy(&[(ON, None, 1, None)]);
    stand.tick();
    let group = stand.group();
    let desk = OnDemandGroups::of(&stand.app);
    let answer = desk.remove(&json!({"groupId": group, "cellId": ON})).unwrap();
    assert_eq!(answer["stopped"]["sent"], false, "{answer}");
    assert!(GroupView::all(&stand.app)[0].cell(ON).is_none());
    stand.seconds(3, &[(ON, None, 1, None)]);
    assert!(stand.hands.done().is_empty());
    assert_ne!(OnDemandSwitch::of(&stand.app).marks()[&output]["state"], "open");
    stand.seconds(2, &[]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
}

#[test]
fn removing_a_resident_requires_a_new_proxy_reading_and_stops_it_once() {
    let stand = Stand::new("remove-await-reading");
    stand.found(&[ON]);
    stand.proxy(&[(ON, None, 2, None)]);
    stand.tick();
    let id = stand.group();
    let answer = OnDemandGroups::of(&stand.app).remove(&json!({"groupId":id,"cellId":ON})).unwrap();
    assert_eq!(answer["stopped"]["sent"], false, "{answer}");
    stand.pass(16);
    stand.two_ticks();
    assert!(stand.hands.done().is_empty());
    stand.seconds(2, &[(ON, None, 1, None)]);
    assert!(stand.hands.done().is_empty());
    stand.seconds(5, &[]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
}

#[test]
fn a_removed_resident_waits_for_the_page_even_after_the_group_was_switched_off() {
    let stand = Stand::new("remove-page");
    stand.found(&[ON]);
    stand.seconds(1, &[]);
    let app = &stand.app;
    let talking = app.on_demand.pages.begin(&app.clock, ON, || true).unwrap();
    let group = stand.group();
    let answer = OnDemandGroups::of(app).remove(&json!({"groupId":group,"cellId":ON})).unwrap();
    assert_eq!(answer["stopped"]["sent"], false, "{answer}");
    stand.switch(false).unwrap();
    stand.seconds(3, &[]);
    assert!(stand.hands.done().is_empty());
    drop(talking);
    stand.seconds(3, &[]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
}

#[test]
fn a_removal_cannot_follow_a_build_to_another_machine() {
    let stand = Stand::new("remove-before-move");
    stand.found(&[ON]);
    stand.seconds(1, &[(ON, None, 1, None)]);
    let app = &stand.app;
    let answer = OnDemandGroups::of(app).remove(&json!({"groupId":stand.group(),"cellId":ON})).unwrap();
    assert_eq!(answer["stopped"]["sent"], false);
    app.admin.saving(|doc| doc["topology"]["serverSlots"][ON]["hostId"] = json!("india"));
    stand.seconds(4, &[]);
    assert!(stand.hands.done().is_empty());
}

#[test]
fn gap_p01_a_removal_does_not_stop_the_next_run() {
    let stand = Stand::new("gap-next-run");
    stand.found(&[ON]);
    stand.seconds(1, &[(ON, None, 1, None)]);
    let body = json!({"groupId": stand.group(), "cellId": ON});
    let answer = OnDemandGroups::of(&stand.app).remove(&body).unwrap();
    assert_eq!(answer["stopped"]["sent"], false, "{answer}");
    stand.seconds(1, &[(ON, None, 1, None)]);
    // Off, so that the rule of an outside assembly on the group's cards (#355) stops nobody.
    stand.switch(false).unwrap();
    stand.report_nodes(vec![json!({"id": ON, "running": true, "phase": "running", "pid": 99})], 10.0, None);
    stand.seconds(5, &[]);
    assert!(
        stand.hands.done().is_empty(),
        "the run a person started after the removal is no run of the group: {:?}",
        stand.hands.done()
    );
}

#[test]
fn gap_p19_a_quiet_reading_of_before_the_removal_stops_nobody() {
    let stand = Stand::new("gap-quiet-reading");
    stand.found(&[ON]);
    stand.seconds(1, &[]);
    let body = json!({"groupId": stand.group(), "cellId": ON});
    let answer = OnDemandGroups::of(&stand.app).remove(&body).unwrap();
    assert_eq!(answer["stopped"]["sent"], false, "{answer}");
    for _ in 0..3 {
        stand.pass(1);
        stand.tick();
    }
    assert!(stand.hands.done().is_empty(), "the proxy has said nothing since the mark: {:?}", stand.hands.done());
    stand.seconds(3, &[(ON, None, 1, None)]);
    assert!(stand.hands.done().is_empty(), "an answer let in as the mark was written runs on: {:?}", stand.hands.done());
    stand.seconds(3, &[]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
}

#[test]
fn gap_p10_a_restarting_pair_keeps_both_cards() {
    let stand = train_queue("restart-pair");
    stand.restarting(&stand.group(), ON);
    let view = GroupView::all(&stand.app).remove(0);
    assert!(view.restart_cards().is_none(), "the group cannot offer even the second card");
    stand.seconds(3, &[(cards::SMALL, Some(999.), 0, None)]);
    assert!(stand.hands.done().is_empty());
}

#[test]
fn gap_p11_an_engine_restart_still_needs_the_machine_memory_after_the_stop() {
    let stand = train_queue("restart-ram");
    stand.restarting(&stand.group(), cards::SMALL);
    cards::report(&stand, &[], 10.);
    let view = GroupView::all(&stand.app).remove(0);
    let room = stand.swap().room_of(&view, 0, &[], &MachineStarts::default());
    assert_eq!(room.ram, Some((64. - 10. - 2. - 4.) * 1024.));
}

#[test]
fn gap_p12_the_switch_does_not_start_the_build_the_engine_is_already_restarting() {
    let stand = train_queue("restart-idle");
    stand.restarting(&stand.group(), cards::SMALL);
    let view = GroupView::all(&stand.app).remove(0);
    let build = view.cell(cards::SMALL).unwrap();
    assert!(!stand.swap().idle_candidate(&view, &Demand::default(), build, stand.app.now()));
}

#[test]
fn engine_restart_can_start_after_the_stopped_report_and_releases_the_card_on_failure() {
    let stand = train_queue("restart-booking");
    let groups = OnDemandGroups::of(&stand.app);
    let slot = || stand.app.admin.read(|doc| doc["topology"]["serverSlots"][cards::SMALL].clone());
    cards::report(&stand, &[cards::SMALL], 10.);
    stand.seconds(1, &[]);
    stand.restarting(&stand.group(), cards::SMALL);
    cards::report(&stand, &[], 10.);
    let waiting = [(ON, Some(999.), 0, None)];
    stand.seconds(2, &waiting);
    groups.lets_start(cards::SMALL, &slot()).unwrap();
    assert!(stand.hands.done().is_empty());
    stand.app.admin.saving(|doc| {
        let job = &mut doc["engineMoves"]["sample"]["restarts"][0];
        job["phase"] = json!("failed");
        job["why"] = json!({"error":"failed to start"});
    });
    stand.seconds(2, &waiting);
    assert!(groups.lets_start(cards::SMALL, &slot()).is_err());
    assert_eq!(stand.hands.done(), [format!("start {ON}")]);
}

#[test]
fn restart_booking_survives_an_empty_switch_but_only_for_the_saved_cards() {
    for cell in [cards::SMALL, ON] {
        let stand = train_queue(&format!("restart-cold-{cell}"));
        let groups = OnDemandGroups::of(&stand.app);
        let mut slot = stand.app.admin.read(|doc| doc["topology"]["serverSlots"][cell].clone());
        stand.restarting(&stand.group(), cell);
        cards::report(&stand, &[], 10.);
        assert!(stand.swap().lanes.is_empty());
        groups.lets_start(cell, &slot).unwrap();
        slot["config"]["DEVICE"] = json!("CUDA0");
        assert!(groups.lets_start(cell, &slot).is_err());
        stand.app.admin.saving(|doc| {
            doc.remove("engineMoves");
        });
        let saved = stand.app.admin.read(|doc| doc["topology"]["serverSlots"][cell].clone());
        assert!(groups.lets_start(cell, &saved).is_err());
    }
}

#[test]
fn a_restarting_build_keeps_its_ram_even_while_the_engine_id_changes() {
    let stand = cards::stand("restart-other-id");
    let groups = OnDemandGroups::of(&stand.app);
    let body = json!({"hostId":"hotel","cards":[0,1],"cellIds":[cards::BIG,cards::WIDE]});
    let group = groups.create(&body).unwrap()["group"]["id"].as_str().unwrap().to_string();
    groups.switch(&json!({"groupId":group,"on":true})).unwrap();
    stand.restarting(&group, cards::BIG);
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][cards::BIG]["lastRun"]["engine"] = json!("E9"));
    cards::report(&stand, &[], 10.);
    let view = GroupView::all(&stand.app).remove(0);
    assert_eq!(view.cell(cards::BIG).unwrap().last_run["state"], "stale");
    assert_eq!(stand.swap().room_of(&view, 0, &[], &MachineStarts::default()).ram, Some(12. * 1024.));
    let waits = [(cards::WIDE, Some(999.), 0, None)];
    stand.seconds(3, &waits);
    assert!(stand.hands.done().is_empty());
    assert!(stand.swap().refusal(&view, view.cell(cards::WIDE).unwrap(), stand.app.now()).is_none());
    stand.app.admin.saving(|doc| {
        doc.remove("engineMoves");
    });
    stand.seconds(2, &waits);
    assert_eq!(stand.hands.done(), [format!("start {}", cards::WIDE)]);
}

#[test]
fn a_restart_beats_a_retry_of_an_unmeasured_neighbour_even_after_it_was_planned() {
    let stand = cards::stand("restart-before-retry");
    let groups = OnDemandGroups::of(&stand.app);
    let body = json!({"hostId":"hotel","cards":[0,1],"cellIds":[cards::BIG,cards::WIDE]});
    let group = groups.create(&body).unwrap()["group"]["id"].as_str().unwrap().to_string();
    groups.switch(&json!({"groupId":group,"on":true})).unwrap();
    cards::report(&stand, &[cards::BIG], 50.);
    stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][cards::WIDE]["lastRun"]["engine"] = json!("E9"));
    let waits = [(cards::WIDE, Some(999.), 0, None)];
    stand.seconds(1, &waits);
    assert_eq!(stand.swap().booked(cards::WIDE), Some(0));
    stand.restarting(&group, cards::BIG);
    cards::report(&stand, &[], 10.);
    stand.seconds(3, &waits);
    assert!(stand.hands.done().is_empty());
    stand.app.admin.saving(|doc| {
        doc.remove("engineMoves");
    });
    stand.seconds(2, &waits);
    assert_eq!(stand.hands.done(), [format!("start {}", cards::WIDE)]);
}

/// ON alone is on the card by its machine's word, which names the folder for the files of its groups too: an add asks for one.
fn on_the_card(stand: &Stand) {
    stand.found(&[ON]);
    let shelves = json!({"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}});
    stand.app.admin.saving(|doc| doc["topology"]["hosts"]["hotel"]["modelCache"] = shelves);
}

/// Issue #793: taken out of the group and put back at once, when its machine was told to stop it already. A request let in then would be cut off with it.
#[test]
fn a_model_put_back_while_it_stops_is_held_until_it_is_started_again() {
    let stand = Stand::new("put-back");
    on_the_card(&stand);
    stand.seconds(1, &[]);
    assert_eq!(stand.mark(ON), rules::OnDemandState::Open);
    let desk = OnDemandGroups::of(&stand.app);
    let body = json!({"groupId": stand.group(), "cellId": ON});
    let (answer, waits) = (stand.next_stop_waits(), [(ON, Some(1_004.0), 0, None)]);
    desk.remove(&body).unwrap();
    stand.seconds(3, &[]);
    desk.add(&body).unwrap();
    let held = |when: &str| {
        assert_eq!(stand.mark(ON), rules::OnDemandState::Held, "{when}");
        assert_eq!(stand.hands.done(), [format!("stop {ON}")], "{when}");
    };
    held("no pass yet");
    stand.seconds(3, &waits);
    held("its machine has not answered the stop");
    assert_eq!(cards::said(&stand, &stand.group(), ON)["goes"], json!({"card": 0, "reason": "on"}));
    delayed::finish(answer, Ok(()));
    stand.seconds(3, &waits);
    held("the last report is of before it stopped");
    stand.found(&[]);
    stand.seconds(2, &waits);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {ON}")]);
}

/// The same where its machine did not stop it: it serves on.
#[test]
fn a_model_put_back_that_did_not_stop_is_open_again() {
    let stand = Stand::new("put-back-refused");
    on_the_card(&stand);
    stand.seconds(1, &[]);
    let desk = OnDemandGroups::of(&stand.app);
    let body = json!({"groupId": stand.group(), "cellId": ON});
    let answer = stand.next_stop_waits();
    desk.remove(&body).unwrap();
    stand.seconds(3, &[]);
    desk.add(&body).unwrap();
    delayed::finish(answer, Err(rules::AppError::new("still up")));
    stand.seconds(2, &[]);
    assert_eq!((stand.mark(ON), stand.hands.done()), (rules::OnDemandState::Open, vec![format!("stop {ON}")]));
}

/// Put into another group of the machine meanwhile, on another card: the stop under way is the only one, and it goes on with its work on that card.
#[test]
fn a_model_put_into_another_group_while_it_stops_is_stopped_once() {
    let stand = cards::stand("put-elsewhere");
    // The machine has memory for the small one, not for the wide one.
    let (from, to) = (cards::group(&stand, 1, &[cards::SMALL]), cards::group(&stand, 0, &[cards::WIDE]));
    cards::report(&stand, &[cards::SMALL], 50.0);
    stand.seconds(1, &[]);
    let desk = OnDemandGroups::of(&stand.app);
    let answer = stand.next_stop_waits();
    desk.remove(&json!({"groupId": from, "cellId": cards::SMALL})).unwrap();
    stand.seconds(3, &[]);
    desk.add(&json!({"groupId": to, "cellId": cards::SMALL})).unwrap();
    for when in ["no pass yet", "its stop is under way"] {
        assert_eq!(stand.mark(cards::SMALL), rules::OnDemandState::Held, "{when}");
        stand.seconds(3, &[]);
    }
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL)]);
    delayed::finish(answer, Ok(()));
    stand.seconds(1, &[]);
    cards::report(&stand, &[], 50.0);
    stand.seconds(8, &[]);
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL), format!("start {}", cards::SMALL)]);
    assert_eq!(cards::placed(&stand, cards::SMALL), json!(0));
}

/// Put back and taken out once more before its machine answered: it was told to stop, and is not told again.
#[test]
fn a_model_put_away_again_while_it_stops_is_stopped_once() {
    let stand = Stand::new("put-away-again");
    on_the_card(&stand);
    stand.seconds(1, &[]);
    let desk = OnDemandGroups::of(&stand.app);
    let body = json!({"groupId": stand.group(), "cellId": ON});
    let answer = stand.next_stop_waits();
    desk.remove(&body).unwrap();
    stand.seconds(3, &[]);
    desk.add(&body).unwrap();
    stand.seconds(1, &[]);
    desk.remove(&body).unwrap();
    stand.seconds(5, &[]);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    delayed::finish(answer, Ok(()));
    stand.found(&[]);
    stand.seconds(3, &[]);
    assert_eq!(stand.hands.done()[0], format!("stop {ON}"));
    assert!(!stand.hands.done().contains(&format!("start {ON}")), "{:?}", stand.hands.done());
}

/// Put back before its machine was told anything, for it still answers: nothing stops it.
#[test]
fn a_model_put_back_while_it_answers_is_not_stopped() {
    let stand = Stand::new("put-back-in-time");
    on_the_card(&stand);
    let answers = [(ON, None, 1, None)];
    stand.seconds(1, &answers);
    let desk = OnDemandGroups::of(&stand.app);
    let body = json!({"groupId": stand.group(), "cellId": ON});
    desk.remove(&body).unwrap();
    stand.seconds(3, &answers);
    desk.add(&body).unwrap();
    assert_eq!(stand.mark(ON), rules::OnDemandState::Open);
    stand.seconds(5, &[]);
    assert_eq!((stand.mark(ON), stand.hands.done()), (rules::OnDemandState::Open, Vec::<String>::new()));
}

/// SMALL is in a group of `cells` on card 1, WIDE in none; both run, and both answer to one name. The stand, the group and the output of that name.
fn one_name(name: &str, cells: &[&str]) -> (Stand, String, String) {
    let stand = cards::stand(name);
    let id = cards::group(&stand, 1, cells);
    let twin = json!({"MODEL_FILE": "proton/wide.gguf", "DEVICE": "CUDA0", "MODEL_NAME": "sierra-small"});
    ServerCells::of(&stand.app).fixture_slot("hotel", cards::WIDE, Some(&twin), None, None).unwrap();
    cards::report(&stand, &[cards::SMALL, cards::WIDE], 30.0);
    let output = stand.output(cards::SMALL);
    (stand, id, output)
}

/// What the mark of `output` says to a request; none where it has no mark, and is open to all.
fn told(stand: &Stand, output: &str) -> Option<Value> {
    OnDemandSwitch::of(&stand.app).marks().get(output).map(|mark| mark["state"].clone())
}

/// Issue #793: an assembly of no group answers to the name of one that is taken out of its group. The mark of the one that leaves is the name's, and the
/// other's requests were refused with it until the last answer ended.
#[test]
fn a_model_taken_out_leaves_its_name_to_the_other_that_answers_to_it() {
    let (stand, id, output) = one_name("one-name", &[cards::SMALL]);
    let said = || told(&stand, &output);
    let (open, held) = (None, Some(json!("held")));
    let (answers, stopped) = ([(cards::SMALL, None, 1, None)], [format!("stop {}", cards::SMALL)]);
    stand.seconds(1, &answers);
    assert_eq!(said(), Some(json!("open")), "of its group");
    OnDemandGroups::of(&stand.app).remove(&json!({"groupId": id, "cellId": cards::SMALL})).unwrap();
    assert_eq!(said(), open, "before any pass");
    for _ in 0..3 {
        stand.seconds(2, &answers);
        assert_eq!((said(), stand.hands.done().len()), (open.clone(), 0), "an answer of either goes on");
    }
    let stop = stand.next_stop_waits();
    stand.seconds(1, &[]);
    assert_eq!((said(), stand.hands.done().len()), (held.clone(), 0), "who comes now waits, and is not refused");
    stand.seconds(1, &answers);
    assert_eq!((said(), stand.hands.done().len()), (open.clone(), 0), "one came in before the proxy heard of the hold");
    stand.seconds(3, &[]);
    assert_eq!((said(), stand.hands.done()), (held, stopped.to_vec()), "until it has stopped");
    delayed::finish(stop, Ok(()));
    cards::report(&stand, &[cards::WIDE], 20.0);
    stand.seconds(2, &[]);
    assert_eq!((said(), stand.hands.done()), (open, stopped.to_vec()));
}

/// The other one is never without an answer: no moment comes in which nothing runs on the name, and the one taken out kept the group's card for ever. The
/// name is open for as long as the group waits for an agent of its own, and no longer than that; not at all where somebody of the group waits for the card.
/// The answers begun by then go on to their ends. The next model has no room beside the one that leaves, and has the card once that one stopped.
#[test]
fn a_name_two_answer_to_gives_the_card_back_under_answers_that_never_pause() {
    for (waited, held_after) in [(true, 1), (false, 10)] {
        let (stand, id, output) = one_name(&format!("one-name-no-pause-{waited}"), &[cards::SMALL, cards::BIG]);
        let said = || told(&stand, &output);
        let held = Some(json!("held"));
        let next = waited.then_some(1_002.0);
        stand.seconds(1, &[(cards::SMALL, None, 1, None)]);
        OnDemandGroups::of(&stand.app).remove(&json!({"groupId": id, "cellId": cards::SMALL})).unwrap();
        let stop = stand.next_stop_waits();
        for second in 1..held_after {
            stand.seconds(1, &[(cards::SMALL, None, 1, None), (cards::BIG, next, 0, None)]);
            assert_eq!((said(), stand.hands.done().len()), (None, 0), "waited {waited}, second {second}");
        }
        for second in 0..4 {
            stand.seconds(1, &[(cards::SMALL, None, 1, None), (cards::BIG, next, 0, None)]);
            assert_eq!(
                (said(), stand.hands.done().len()),
                (held.clone(), 0),
                "waited {waited}, {second} s of the answers begun before"
            );
        }
        stand.seconds(1, &[(cards::BIG, next, 0, None)]);
        assert_eq!((said(), stand.hands.done()), (held, vec![format!("stop {}", cards::SMALL)]), "waited {waited}: they ended");
        delayed::finish(stop, Ok(()));
        cards::report(&stand, &[cards::WIDE], 20.0);
        stand.seconds(3, &[(cards::BIG, next, 0, None)]);
        assert_eq!(said(), None, "waited {waited}: the other answers those who waited");
        assert_eq!(
            stand.hands.done().get(1),
            Some(&format!("start {}", cards::BIG)),
            "waited {waited}: the card is the group's again"
        );
    }
}

/// Their machine falls silent with the name held: nobody can stop the one that leaves then, and a request would wait with no end. The name is open until the
/// machine is heard again.
#[test]
fn a_name_two_answer_to_is_held_only_while_their_machine_is_heard() {
    let (stand, id, output) = one_name("one-name-silent", &[cards::SMALL]);
    let (answers, held) = ([(cards::SMALL, None, 1, None)], Some(json!("held")));
    stand.seconds(1, &answers);
    OnDemandGroups::of(&stand.app).remove(&json!({"groupId": id, "cellId": cards::SMALL})).unwrap();
    stand.seconds(10, &answers);
    assert_eq!(told(&stand, &output), held, "its time is over");
    stand.pass(181);
    stand.seconds(1, &answers);
    assert_eq!(told(&stand, &output), None, "nobody knows when it will stop");
    cards::report(&stand, &[cards::SMALL, cards::WIDE], 30.0);
    stand.seconds(1, &answers);
    assert_eq!((told(&stand, &output), stand.hands.done()), (held, Vec::new()), "its machine is heard, and it still answers");
}

/// The other one is of another group of the machine, and got that name in its settings since: the mark of its own group says «open», and the name is held all
/// the same until the one that leaves has stopped. A mark that refuses its requests stays.
#[test]
fn a_name_is_held_over_the_open_mark_of_the_group_of_the_other() {
    let stand = cards::stand("one-name-two-groups");
    let (from, to) = (cards::group(&stand, 1, &[cards::SMALL]), cards::group(&stand, 0, &[cards::WIDE]));
    stand.app.admin.saving(|doc| {
        doc["topology"]["serverSlots"][cards::WIDE]["config"]["MODEL_NAME"] = json!("sierra-small");
    });
    cards::report(&stand, &[cards::SMALL, cards::WIDE], 30.0);
    let output = stand.output(cards::SMALL);
    assert_eq!(stand.output(cards::WIDE), output);
    let said = || told(&stand, &output);
    let (open, held) = (Some(json!("open")), Some(json!("held")));
    let desk = OnDemandGroups::of(&stand.app);
    stand.seconds(1, &[(cards::SMALL, None, 1, None)]);
    desk.remove(&json!({"groupId": from, "cellId": cards::SMALL})).unwrap();
    assert_eq!(said(), open, "of the group of the other");
    let stop = stand.next_stop_waits();
    stand.seconds(1, &[]);
    assert_eq!((said(), stand.hands.done().len()), (held.clone(), 0), "who comes now waits for the stop");
    desk.switch(&json!({"groupId": to, "on": false})).unwrap();
    assert_eq!(said(), Some(json!("off")), "the group of the other is switched off");
    desk.switch(&json!({"groupId": to, "on": true})).unwrap();
    cards::report(&stand, &[cards::SMALL, cards::WIDE], 30.0);
    stand.seconds(3, &[]);
    assert_eq!((said(), stand.hands.done()), (held, vec![format!("stop {}", cards::SMALL)]));
    delayed::finish(stop, Ok(()));
    cards::report(&stand, &[cards::WIDE], 20.0);
    stand.seconds(2, &[]);
    assert_eq!((said(), stand.hands.done().len()), (open, 1), "it has stopped, and the other answers");
}

/// The other one stops as well, or never ran: the name is closed as ever, and the stop waits for the proxy to hear that.
#[test]
fn a_model_taken_out_closes_its_name_once_the_other_that_answers_to_it_is_gone() {
    let (stand, id, output) = one_name("one-name-alone", &[cards::SMALL]);
    let said = || told(&stand, &output);
    let answers = [(cards::SMALL, None, 1, None)];
    stand.seconds(1, &answers);
    OnDemandGroups::of(&stand.app).remove(&json!({"groupId": id, "cellId": cards::SMALL})).unwrap();
    stand.seconds(2, &answers);
    assert_eq!(said(), None);
    cards::report(&stand, &[cards::SMALL], 20.0);
    stand.seconds(1, &answers);
    assert!(matches!(said(), Some(state) if state != "held"), "{:?}", said());
    stand.seconds(1, &[]);
    stand.seconds(3, &[]);
    assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL)]);
}

/// The other one was saved with another name since it was started: until its next launch it answers to the name its machine says.
#[test]
fn a_model_taken_out_shares_its_name_with_whoever_serves_it_now() {
    for (saved, served) in [("sierra-small", "sierra-wide"), ("sierra-wide", "sierra-small")] {
        let stand = cards::stand(&format!("one-name-{served}"));
        let id = cards::group(&stand, 1, &[cards::SMALL]);
        let twin = json!({"MODEL_FILE": "proton/wide.gguf", "DEVICE": "CUDA0", "MODEL_NAME": saved});
        ServerCells::of(&stand.app).fixture_slot("hotel", cards::WIDE, Some(&twin), None, None).unwrap();
        cards::report(&stand, &[cards::SMALL, cards::WIDE], 30.0);
        stand.app.admin.saving(|doc| {
            doc["topology"]["hosts"]["hotel"]["entryModels"] =
                json!([{"id": "sierra-small", "copies": [{"id": cards::SMALL}]}, {"id": served, "copies": [{"id": cards::WIDE}]}]);
        });
        let output = stand.output(cards::SMALL);
        stand.seconds(1, &[(cards::SMALL, None, 1, None)]);
        OnDemandGroups::of(&stand.app).remove(&json!({"groupId": id, "cellId": cards::SMALL})).unwrap();
        let open = !OnDemandSwitch::of(&stand.app).marks().contains_key(&output);
        assert_eq!(open, served == "sierra-small", "saved as {saved}, serves {served}");
    }
}
