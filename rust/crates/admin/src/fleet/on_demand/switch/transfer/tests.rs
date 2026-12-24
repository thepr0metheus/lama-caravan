//! One confirmation changes the document. Only the ordinary switch may change the process (#734).
use super::cards::{BIG, SMALL, VLLM, WIDE};
use super::*;
use crate::domain::assembly::AssemblyFields;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::on_demand::GroupRules;
use crate::tests::StandIn;
use rules::OnDemandState;
use std::sync::Barrier;

const A: &str = "g11111111";
const B: &str = "g22222222";
const C: &str = "g33333333";

struct Move {
    stand: Stand,
    scout: StandIn,
}

impl Move {
    // Copy the measured machine onto a quiet controller without the fixture's asynchronous router updates.
    fn new(name: &str, running: &[&str], reverse: bool, on: bool) -> Self {
        let seed = cards::stand(name);
        cards::report(&seed, running, 10.);
        let folder = TestFolder::new(&format!("move-{name}"));
        let clock = seed.clock.clone();
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let scout = StandIn::table_whole(vec![]);
        let mut doc = seed.app.admin.read(Clone::clone);
        doc["topology"]["hosts"]["hotel"]["agentUrl"] = json!(scout.address());
        let group = |cards: Value, cells: Value, on: bool| json!({"hostId":"hotel","cards":cards,"cellIds":cells,"on":on,"sliceMinutes":1,"waitSeconds":10});
        let a = group(json!([1]), if running.contains(&BIG) { json!([BIG, SMALL]) } else { json!([SMALL]) }, true);
        let b = group(json!([0]), if running.contains(&WIDE) { json!([WIDE]) } else { json!([]) }, on);
        doc["topology"][OnDemandGroups::SECTION] = if reverse { json!({B:b,A:a}) } else { json!({A:a,B:b}) };
        app.admin.change(|current| *current = doc);
        app.admin.save().unwrap();
        Self { stand: Stand { _folder: folder, app, clock, hands: TestHands::default() }, scout }
    }

    fn request(&self, from: &str, to: &str) -> Value {
        self.request_for(from, to, SMALL)
    }

    fn request_for(&self, from: &str, to: &str, cell: &str) -> Value {
        let app = &self.stand.app;
        let fields = AssemblyFields::read(&app.runners).unwrap();
        app.admin.read(|doc| {
            let plan = GroupRules::of(app, doc).transfer(from, to, cell, &app.on_demand.swaps(), &fields).unwrap();
            json!({"cellId":cell,"fromGroupId":from,"toGroupId":to,"expected":plan.expected()})
        })
    }

    fn desk(&self) -> OnDemandGroups<'_> {
        OnDemandGroups::of(&self.stand.app)
    }

    fn commit(&self) -> Value {
        let answer = self.desk().transfer(&self.request(A, B)).unwrap();
        assert_eq!(answer["committed"], true);
        assert!(self.stand.hands.0.done.lock().unwrap().is_empty());
        assert!(self.scout.asked().is_empty());
        answer
    }

    fn restart(&mut self, running: &[&str]) {
        let s = &mut self.stand;
        s.app = TestApp::with_clock(&s._folder.path, &[], s.clock.clone());
        s.pass(1);
        cards::report(s, running, 10.);
    }

    fn tick(&self, seconds: u64) {
        self.stand.pass(seconds);
        self.stand.proxy(&[]);
        self.stand.tick();
    }

    fn count(&self) -> usize {
        self.stand.app.admin.store().replacements()
    }

    fn saved(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.stand.app.admin.store().path()).unwrap()).unwrap()
    }

    // #355 needs the actual PID on the old GPU. Absence of computeApps is tested separately.
    fn found(&self) {
        self.stand.app.admin.change(|doc| {
            let host = &mut doc["topology"]["hosts"]["hotel"];
            let node = host["llamaNodes"].as_array_mut().unwrap().iter_mut().find(|node| node["id"] == SMALL).unwrap();
            node["pid"] = json!(71);
            host["computeApps"] = json!([{"pid":71,"gpuUuid":"GPU-1","usedMiB":9000}]);
        });
    }

    fn held(&self) {
        let s = &self.stand;
        let source = GroupView::all(&s.app).into_iter().find(|v| v.group.id == A).unwrap();
        assert!(source.held_cards().contains(&1));
        assert!(!s.app.on_demand.swap_of(A).free_for(&source, None).contains(&1));
        assert!(!source.held_by.iter().find(|h| h.cell == SMALL).unwrap().stopping);
        assert_eq!(cards::placed(s, SMALL), 1);
    }
}

#[test]
fn transfer_running_drains_once() {
    for (reverse, restart) in [(false, false), (true, false), (false, true), (true, true)] {
        let running = &[BIG, SMALL];
        let mut m = Move::new("drain", running, reverse, true);
        m.found();
        assert_eq!(m.commit()["transition"], "pending");
        if restart {
            m.restart(running);
            m.found();
        }
        let s = &m.stand;
        assert_eq!(GroupView::all(&s.app)[0].group.id, if reverse { B } else { A });
        assert_eq!(s.mark(SMALL), OnDemandState::Open);
        assert_eq!(cards::placed(s, SMALL), 1);
        m.tick(0);
        assert_eq!(s.mark(SMALL), OnDemandState::Held);
        m.held();
        assert!(matches!(cards::lane(s, B, 1).phase, SwapPhase::Leaving { .. }));
        assert!(s.hands.done().is_empty());
        m.tick(1);
        assert_eq!(s.hands.done(), [format!("stop {SMALL}")]);
        m.held();
        s.pass(3);
        cards::report(s, &[BIG], 10.);
        m.tick(0);
        s.ready();
        m.tick(1);
        assert_eq!(s.hands.done(), [format!("stop {SMALL}"), format!("start {SMALL}")]);
        assert_eq!(cards::placed(s, SMALL), 0);
        assert_eq!(s.mark(SMALL), OnDemandState::Open);
        assert_eq!(s.mark(BIG), OnDemandState::Open);
        assert!(m.scout.asked().is_empty());
    }
}

#[test]
fn transfer_old_report() {
    for loading in [false, true] {
        let m = Move::new("old", &[SMALL], false, true);
        m.commit();
        let s = &m.stand;
        m.tick(0);
        m.tick(1);
        if loading {
            s.app.admin.change(|doc| {
                let node = &mut doc["topology"]["hosts"]["hotel"]["llamaNodes"][0];
                node["phase"] = json!("loading");
                node["running"] = json!(false);
            });
        }
        m.tick(3);
        assert_eq!(cards::placed(s, SMALL), 1);
        assert_eq!(s.hands.done(), [format!("stop {SMALL}")]);
        m.held();
        assert!(matches!(cards::lane(s, B, 0).phase, SwapPhase::Steady));
        s.pass(1);
        cards::report(s, &[], 10.);
        s.proxy(&[(SMALL, Some(900.), 0, None)]);
        s.tick();
        s.tick();
        assert_eq!(s.hands.done(), [format!("stop {SMALL}"), format!("start {SMALL}")]);
        assert_eq!(cards::placed(s, SMALL), 0);
    }
}

#[test]
fn transfer_off() {
    for restart in [false, true] {
        let mut m = Move::new("off", &[SMALL], false, false);
        m.found();
        assert_eq!(m.commit()["transition"], "stopping");
        if restart {
            m.restart(&[SMALL]);
            m.found();
        }
        assert!(matches!(m.stand.mark(SMALL), OnDemandState::Off(_)));
        m.tick(0);
        m.held();
        m.tick(1);
        m.stand.pass(3);
        cards::report(&m.stand, &[], 10.);
        m.tick(0);
        m.tick(1);
        assert_eq!(m.stand.hands.done(), [format!("stop {SMALL}")]);
        assert!(matches!(m.stand.mark(SMALL), OnDemandState::Off(_)));
        assert_eq!(m.saved()["topology"][OnDemandGroups::SECTION][B]["on"], false);
    }
}

impl Move {
    fn third(&self) {
        self.stand.app.admin.saving(|doc| {
            let topo = &mut doc["topology"];
            let host = &mut topo["hosts"]["hotel"];
            let mut gpu = host["gpus"][0].clone();
            gpu["index"] = json!(2);
            gpu["uuid"] = json!("GPU-2");
            host["gpus"].as_array_mut().unwrap().push(gpu);
            let groups = &mut topo[OnDemandGroups::SECTION];
            groups[C] = groups[B].clone();
            groups[C]["cards"] = json!([2]);
        });
    }
}

#[test]
fn transfer_queue() {
    let m = Move::new("queue", &[SMALL], false, true);
    let s = &m.stand;
    let output = MachineOutputs::output_id("hotel", "sierra-small");
    assert_eq!(s.output(SMALL), output);
    let active = [(SMALL, Some(940.), 1, None), (SMALL, Some(910.), 0, None)];
    s.proxy(&active);
    let queue = cards::said(s, A, SMALL)["queue"].clone();
    assert_eq!(queue, json!({"running":1,"waiting":2,"waitingSince":910.,"lastDoneAt":null}));
    m.commit();
    assert_eq!(s.output(SMALL), output);
    assert_eq!(cards::said(s, B, SMALL)["queue"], queue);
    std::fs::remove_file(&s.app.paths.agent_proxy_state_file).unwrap();
    s.app.on_demand.demand.forget();
    s.tick();
    s.proxy_state(&json!({"time":1.,"agents":{}}));
    s.tick();
    assert!(matches!(cards::lane(s, B, 1).phase, SwapPhase::Steady));
    m.tick(0);
    assert!(matches!(cards::lane(s, B, 1).phase, SwapPhase::Leaving { .. }));
    assert!(s.hands.0.done.lock().unwrap().iter().any(|v| v == "publish"));
    s.pass(1);
    s.proxy_state(&json!({"time":1000.99,"agents":{}}));
    s.tick();
    s.proxy(&active);
    s.tick();
    assert_eq!(cards::said(s, B, SMALL)["queue"], queue);
    assert!(s.hands.done().is_empty());
    s.proxy(&[(SMALL, Some(910.), 0, None), (SMALL, Some(940.), 0, None)]);
    s.tick();
    assert_eq!(s.hands.done(), [format!("stop {SMALL}")]);
}

#[test]
fn transfer_after_commit_failure() {
    for timeout in [false, true] {
        let m = Move::new("failed", &[SMALL], false, true);
        let s = &m.stand;
        let body = m.request(A, B);
        let answer = m.commit();
        m.tick(0);
        assert_eq!(m.desk().transfer(&body).unwrap_err().status, 409);
        m.tick(1);
        if !timeout {
            s.hands.0.starts.lock().unwrap().push_back(Err("start refused".into()));
        }
        s.pass(3);
        cards::report(s, &[], 10.);
        m.tick(0);
        if timeout {
            s.pass(2700);
            cards::report(s, &[], 10.);
            m.tick(1);
        }
        assert!(matches!(s.mark(SMALL), OnDemandState::Failed(_)));
        assert_eq!(m.desk().transfer(&body).unwrap_err().status, 409);
        assert_eq!(s.hands.done(), [format!("stop {SMALL}"), format!("start {SMALL}")]);
        let doc = m.saved();
        assert_eq!(doc["topology"][OnDemandGroups::SECTION][B]["cellIds"], json!([SMALL]));
        assert_eq!(doc["topology"]["serverSlots"][SMALL]["onDemandTransferRevision"], answer["revision"]);
    }
}

#[test]
fn transfer_failed_stop_needs_a_new_report() {
    for still_up in [true, false] {
        let m = Move::new("stop-error", &[SMALL], false, true);
        let s = &m.stand;
        m.commit();
        s.hands.0.stops.lock().unwrap().push_back(Err("stop refused".into()));
        m.tick(0);
        m.tick(1);
        let lane = cards::lane(s, B, 1);
        assert!(matches!(lane.phase, SwapPhase::Leaving { .. }));
        assert_eq!(lane.note.unwrap()["error"], "stop refused");
        assert_eq!(s.app.on_demand.swap_of(B).pause_until, 1031.);
        assert_eq!(m.saved()["topology"][OnDemandGroups::SECTION][B]["cellIds"], json!([SMALL]));
        m.tick(30);
        assert_eq!(s.hands.done(), [format!("stop {SMALL}")]);
        cards::report(s, if still_up { &[SMALL] } else { &[] }, 10.);
        m.tick(0);
        assert_eq!(s.hands.done(), vec![format!("stop {SMALL}"); if still_up { 2 } else { 1 }]);
        assert!(cards::lane(s, B, 1).note.is_none());
    }
}

#[test]
fn transfer_destination_busy() {
    let m = Move::new("busy", &[SMALL, WIDE], false, true);
    m.commit();
    m.tick(0);
    m.tick(1);
    m.tick(3);
    let s = &m.stand;
    assert_eq!(s.hands.done(), [format!("stop {SMALL}")]);
    assert_eq!(s.mark(WIDE), OnDemandState::Open);
    assert_eq!(s.mark(SMALL), OnDemandState::Held);
}

#[test]
fn transfer_keeps_a_pair_reserved() {
    let m = Move::new("reserve", &[], false, true);
    m.third();
    let s = &m.stand;
    let config = json!({"MODEL_FILE":"p/pair.gguf","DEVICE":"CUDA0,CUDA2","MODEL_NAME":"pair"});
    ServerCells::of(&s.app).fixture_slot("hotel", ON, Some(&config), None, None).unwrap();
    s.app.admin.change(|doc| {
        let groups = &mut doc["topology"][OnDemandGroups::SECTION];
        groups.as_object_mut().unwrap().remove(C);
        groups[A]["on"] = json!(false);
        groups[B]["cards"] = json!([0, 2]);
        groups[B]["cellIds"] = json!([ON]);
    });
    s.proxy(&[(ON, Some(900.), 0, None)]);
    s.tick();
    let reserved = || {
        let v = GroupView::all(&s.app).into_iter().find(|v| v.group.id == B).unwrap();
        let swap = s.app.on_demand.swap_of(B);
        assert_eq!(swap.booked(ON), Some(0));
        assert!(swap.free_for(&v, None).is_empty());
    };
    reserved();
    let answer = m.desk().transfer(&m.request(A, B)).unwrap();
    assert_eq!(answer["transition"], "none");
    reserved();
    assert!(s.hands.done().is_empty());
    s.tick();
    assert_eq!(s.hands.done(), [format!("start {ON}")]);
    assert_eq!(cards::placed(s, ON), json!([0, 2]));
}

#[test]
fn transfer_already_stopped() {
    let m = Move::new("gone", &[SMALL], false, true);
    m.commit();
    m.tick(0);
    m.stand.pass(1);
    cards::report(&m.stand, &[], 10.);
    m.tick(0);
    assert!(m.stand.hands.done().is_empty());
    m.tick(3);
    assert_eq!(m.stand.hands.done(), [format!("start {SMALL}")]);
}

#[test]
fn transfer_queue_oldest_request_keeps_priority() {
    let m = Move::new("priority", &[], false, true);
    let s = &m.stand;
    s.app.admin.change(|doc| doc["topology"][OnDemandGroups::SECTION][B]["cellIds"] = json!([WIDE]));
    s.proxy(&[(WIDE, Some(920.), 0, None), (SMALL, Some(930.), 0, None), (SMALL, Some(910.), 0, None)]);
    m.commit();
    s.tick();
    s.tick();
    assert_eq!(s.hands.done(), [format!("start {SMALL}")]);
}

#[path = "commit/tests.rs"]
mod commit;

#[test]
fn transfer_does_not_exempt_nonmembers_from_eviction() {
    let m = Move::new("outsider", &[SMALL, VLLM, WIDE], false, false);
    // Only GPU 1 belongs to an enabled group. Neither outsider belongs to either group.
    m.stand.app.admin.change(|doc| {
        doc["topology"][OnDemandGroups::SECTION][B]["cellIds"] = json!([]);
        let host = &mut doc["topology"]["hosts"]["hotel"];
        for node in host["llamaNodes"].as_array_mut().unwrap() {
            if node["id"] == VLLM {
                node["pid"] = json!(81);
            }
            if node["id"] == WIDE {
                node["pid"] = json!(82);
            }
        }
        host["computeApps"] = json!([{"pid":81,"gpuUuid":"GPU-1"},{"pid":82,"gpuUuid":"GPU-0"}]);
    });
    m.tick(0);
    m.tick(1);
    assert_eq!(m.stand.hands.done(), [format!("stop {VLLM}")]);
}

#[path = "api/tests.rs"]
mod api;

#[path = "late/tests.rs"]
mod late;
