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
