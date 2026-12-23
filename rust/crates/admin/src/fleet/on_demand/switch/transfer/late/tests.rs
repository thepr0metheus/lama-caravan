//! Count independent reports, not reads of the same document or passes of the switch (#734).
use super::*;

impl Move {
    fn stopped(name: &str, on: bool) -> Self {
        let m = Self::new(name, &[SMALL], false, on);
        m.found();
        m.commit();
        m.tick(0);
        m.tick(1);
        assert_eq!(m.stand.hands.done(), [format!("stop {SMALL}")]);
        m.stand.pass(1);
        m
    }

    fn run(&self) -> Value {
        let list = self.desk().list_with_transfers("hotel").unwrap();
        let target = list["groups"].as_array().unwrap().iter().find(|g| g["id"] == B).unwrap();
        target["cells"][0]["run"].clone()
    }

    fn running(&self, pid: i64) {
        let ready = json!({"at":900, "healthSeconds":30., "vramMiB":[{"card":1,"mib":9000}], "ramMiB":4096});
        let node = json!({"id":SMALL,"running":true,"phase":"running","pid":pid,"ready":ready});
        let payload = cards::payload(vec![node], 10.);
        FleetReads::of(&self.stand.app).record(&payload, false).unwrap();
    }
}

#[test]
fn transfer_late_pid_is_not_ready_even_after_an_empty_report() {
    for (name, after_empty) in [("late-before-empty", false), ("late-after-empty", true)] {
        let m = Move::stopped(name, false);
        let revision = m.run()["revision"].clone();
        if after_empty {
            cards::report(&m.stand, &[], 10.);
            assert_eq!(m.run()["state"], "stopped");
            m.stand.pass(1);
        }
        m.running(71);
        for _ in 0..4 {
            assert_eq!(m.run(), json!({"revision":revision,"state":"unknown","card":null,"error":null}));
            m.tick(1);
            m.held();
        }
        cards::report(&m.stand, &[], 10.);
        assert_eq!(m.run()["state"], "stopped");
        assert_eq!(m.stand.hands.done(), [format!("stop {SMALL}")]);
    }
}

/// Such a report says the memory of before the stop too (#751): no start is weighed by it.
#[test]
fn transfer_late_pid_weighs_no_card() {
    let m = Move::stopped("late-weighs", true);
    let weighs = |nodes: Vec<Value>| {
        let mut said = cards::payload(nodes, 10.);
        said["gpusReadAt"] = json!(5_000);
        FleetReads::of(&m.stand.app).record(&said, false).unwrap();
        let view = GroupView::all(&m.stand.app).into_iter().find(|view| view.group.id == B).unwrap();
        m.stand.app.on_demand.swap_of(B).weighs(&view, 0)
    };
    assert!(!weighs(vec![json!({"id": SMALL, "running": true, "phase": "running", "pid": 71})]), "the process just stopped");
    assert!(weighs(vec![]), "negative: a report without it");
}

#[test]
fn transfer_late_pid_does_not_recreate_leaving() {
    for (name, on) in [("late-leaving-off", false), ("late-leaving-on", true)] {
        let m = Move::stopped(name, on);
        m.running(71);
        for _ in 0..5 {
            m.tick(1);
        }
        assert_eq!(m.stand.hands.done(), [format!("stop {SMALL}")]);
        assert!(m.stand.app.on_demand.swap_of(B).holds(SMALL).is_none());
        m.held();
    }
}

#[test]
fn transfer_late_pid_before_place_waits_for_empty() {
    let m = Move::stopped("late-before-place", true);
    let s = &m.stand;
    m.running(71);
    assert_eq!(m.run()["state"], "unknown");
    m.tick(3);
    m.held();
    assert_eq!(s.mark(SMALL), OnDemandState::Held);
    assert_eq!(s.hands.done(), [format!("stop {SMALL}")]);
    s.pass(1);
    cards::report(s, &[], 10.);
    assert_eq!(m.run()["state"], "stopped");
    s.proxy(&[(SMALL, Some(900.), 0, None)]);
    s.tick();
    s.tick();
    assert_eq!(s.hands.done(), [format!("stop {SMALL}"), format!("start {SMALL}")]);
    assert_eq!(cards::placed(s, SMALL), 0);
}

#[test]
fn transfer_late_two_reports_confirm_the_survivor() {
    let m = Move::stopped("late-survivor", false);
    m.running(71);
    for _ in 0..3 {
        m.tick(0);
    }
    assert!(m.stand.app.on_demand.swap_of(B).holds(SMALL).is_none());
    // Two deliveries can have the same whole second of receipt.
    m.running(71);
    assert_eq!(m.run()["state"], "ready");
    m.tick(0);
    m.tick(1);
    assert_eq!(m.stand.hands.done(), vec![format!("stop {SMALL}"); 2]);
}

#[test]
fn transfer_late_another_process_and_start_without_pid_are_visible() {
    let m = Move::stopped("late-another", false);
    m.running(72);
    assert_eq!(m.run()["state"], "ready");
    for phase in ["resolving", "downloading", "loading"] {
        let payload = cards::payload(vec![json!({"id":SMALL,"running":false,"phase":phase})], 10.);
        FleetReads::of(&m.stand.app).record(&payload, false).unwrap();
        assert_eq!(m.run()["state"], "starting", "{phase}");
    }
}

#[test]
fn transfer_late_failed_stop_keeps_pause_and_requires_one_report() {
    let m = Move::new("late-err", &[SMALL], false, false);
    m.found();
    m.commit();
    m.stand.hands.0.stops.lock().unwrap().push_back(Err("refused".into()));
    m.tick(0);
    m.tick(1);
    assert_eq!(m.run()["error"], "refused");
    m.tick(29);
    m.tick(1);
    assert_eq!(m.stand.hands.done(), [format!("stop {SMALL}")]);
    m.running(71);
    m.tick(0);
    assert_eq!(m.stand.hands.done(), vec![format!("stop {SMALL}"); 2]);
}

#[test]
fn transfer_late_after_place_is_not_a_new_run_or_admission() {
    let m = Move::stopped("late-after-place", true);
    let s = &m.stand;
    s.pass(3);
    cards::report(s, &[], 10.);
    m.tick(0);
    s.ready();
    m.tick(1);
    assert_eq!(cards::placed(s, SMALL), 0);
    s.pass(1);
    m.running(71);
    let list = m.desk().list_with_transfers("hotel").unwrap();
    let source = list["groups"].as_array().unwrap().iter().find(|g| g["id"] == A).unwrap();
    assert_eq!(source["transfers"][0]["key"], "onDemandTransferBusy");
    assert_eq!(m.run()["state"], "unknown");
    m.running(72);
    assert_eq!(m.run()["state"], "ready");
    assert_eq!(m.request(B, A)["expected"]["runningCard"], 0);
}

#[test]
fn transfer_late_sighting_is_specific_to_host_cell_and_process() {
    let m = Move::new("late-scope", &[SMALL, WIDE], false, true);
    m.found();
    m.commit();
    m.tick(0);
    m.tick(1);
    m.stand.pass(1);
    let nodes = vec![
        json!({"id":WIDE,"running":true,"phase":"running","pid":72}),
        json!({"id":SMALL,"running":true,"phase":"running","pid":71}),
    ];
    let mut payload = cards::payload(nodes, 10.);
    let reads = FleetReads::of(&m.stand.app);
    reads.record(&payload, false).unwrap();
    payload["host"]["id"] = json!("another");
    reads.record(&payload, false).unwrap();
    m.tick(1);
    let list = m.desk().list_with_transfers("hotel").unwrap();
    let target = list["groups"].as_array().unwrap().iter().find(|g| g["id"] == B).unwrap();
    let rows = &target["cells"];
    assert_eq!(rows[0]["cellId"], WIDE);
    assert_eq!(rows[0]["run"]["state"], "running");
    assert_eq!(rows[1]["cellId"], SMALL);
    assert_eq!(rows[1]["run"]["state"], "unknown");
    assert_eq!(m.stand.hands.done(), [format!("stop {SMALL}")]);
}
