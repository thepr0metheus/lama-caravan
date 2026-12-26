//! A human stop outranks the pending restart. A refused command and a lost reply have different outcomes.
use super::*;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::on_demand::OnDemandSwitch;
use crate::tests::StandIn;

impl Yard {
    fn stop_by_hand(&self, ok: bool) -> Value {
        self.stop_of(NIGHT, ok, |stop| CellOps::of(&self.app).action(stop))
    }

    /// The machine is asked by `press` to stop `cell`, and says whether it did. Asked for its state after that, it says what it said before, and the stopped build down.
    pub(super) fn stop_of(&self, cell: &str, ok: bool, press: impl FnOnce(&Value) -> Result<Value, AppError>) -> Value {
        let row = |path: &str, body: Value| {
            (
                path.to_string(),
                "200 OK".to_string(),
                "Content-Type: application/json\r\n".to_string(),
                body.to_string().into_bytes(),
            )
        };
        let host = self.app.admin.change(|doc| Topology::of(doc).hosts()["box"].clone());
        let (list, mut nodes) = (&host["installedEngines"], host["llamaNodes"].clone());
        for node in nodes.as_array_mut().into_iter().flatten().filter(|node| node["id"] == cell) {
            *node = json!({"id":cell,"running":false});
        }
        let scout = StandIn::table_whole(vec![
            row("/api/pairing", json!({"hostId":"box"})),
            row("/api/llama-node/stop", json!({"ok":ok})),
            row(
                "/api/state",
                json!({"host":{"id":"box","name":"box"},"controllerUrl":"http://controller.test","installedEngines":list,"llamaNodes":nodes}),
            ),
        ]);
        self.app.admin.saving(|doc| Topology::of(doc).hosts()["box"]["agentUrl"] = json!(scout.address()));
        let reply = press(&json!({"cellId":cell,"action":"stop"})).unwrap();
        assert_eq!(scout.targets()[1], "/api/llama-node/stop");
        reply
    }
}

#[test]
fn a_manual_stop_cancels_only_this_build_even_for_a_step_already_read() {
    for phase in ["starting", "stopping", "loading", "draining", "queued"] {
        let yard = Yard::running(&format!("hand-{phase}"));
        yard.phase(phase);
        // Let the report record the neighbour's old engine before moving its settings to E2.
        heard(&yard, DAY, ready(42, 95));
        yard.app.admin.saving(|doc| {
            Topology::of(doc).hosts()["box"]["llamaNodes"] =
                json!([{"id":NIGHT,"running":phase!="starting"},{"id":DAY,"running":true}])
        });
        yard.moved(&[DAY]);
        let old = yard.job();
        assert_eq!(old.phase.word(), phase);
        assert_eq!(yard.stop_by_hand(true)["ok"], true);
        assert_eq!(yard.slot(NIGHT)["engineId"], "E2");
        assert_eq!(yard.job().cell, DAY);
        assert!(!yard.moves().held(NIGHT));
        let machine = Machine::new();
        yard.moves().step("sierra", &old, &mut BTreeMap::new(), &machine).unwrap();
        assert_eq!(machine.count(), (0, 0));
        yard.reboot(&machine);
        assert_eq!(yard.job().phase.word(), "draining");
        assert_eq!(yard.told()["restarts"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn a_refused_manual_stop_does_not_abandon_a_build_the_move_stopped() {
    let yard = Yard::to_start("hand-refused");
    yard.phase("starting");
    assert_eq!(yard.stop_by_hand(false)["ok"], false);
    yard.reboot(&Machine::new());
    assert_eq!(yard.job().phase.word(), "loading");
}

#[test]
fn a_missing_file_before_stop_keeps_the_old_process_and_opens_its_output() {
    let yard = Yard::running("preflight-file");
    yard.phase("draining");
    let mut machine = Machine::new();
    machine.prepare_error = Some(AppError::new("no file"));
    yard.stopping(&machine);
    assert_eq!(yard.job().phase.word(), "stayed");
    assert_eq!(yard.job().why.unwrap()["error"], "no file");
    assert_eq!(machine.count(), (0, 0));
    assert!(!yard.moves().held(NIGHT));
}

/// The groups refuse a start by the ids of the build and of the group. A person knows the one by its name and the other by its cards (#772).
#[test]
fn a_refusal_of_a_group_names_the_build_and_the_cards_of_the_group() {
    for (name, cell, group, said) in [("known", NIGHT, "g1", ["Night shift", "GPU 1, 2"]), ("unknown", DAY, "g9", [DAY, "g9"])] {
        let yard = Yard::running(&format!("refused-by-group-{name}"));
        yard.app.admin.saving(|doc| {
            Topology::of(doc).named(OnDemandGroups::SECTION).insert("g1".into(),
                json!({"id":"g1","hostId":"box","cellIds":[DAWN],"cards":[1, 2],"sliceMinutes":1,"waitSeconds":0,"createdAt":1,"on":true}));
        });
        yard.phase("draining");
        let mut machine = Machine::new();
        let params = [("cell", cell), ("cards", "GPU 1"), ("group", group)];
        machine.prepare_error = Some(AppError::with_status("it would start on GPU 1", 409).said("onDemandStartHeld", params));
        yard.stopping(&machine);
        assert_eq!(yard.job().phase.word(), "stayed");
        let why = json!({"error": "it would start on GPU 1", "key": "onDemandStartHeld",
            "params": {"cell": said[0], "cards": "GPU 1", "group": said[1]}});
        assert_eq!(yard.told()["restarts"][0]["why"], why, "{name}: what names neither stays as it was said");
    }
}

#[test]
fn a_group_swap_keeps_the_restart_waiting_until_it_leaves_the_lane() {
    let yard = Yard::new("swap-before-drain");
    heard(&yard, NIGHT, ready(41, 95));
    yard.app.admin.saving(|doc|{
        Topology::of(doc).named(OnDemandGroups::SECTION).insert("g1".into(),json!({"id":"g1","hostId":"box","cellIds":[NIGHT],"cards":[1],"sliceMinutes":1,"waitSeconds":0,"createdAt":1,"on":true}));
    });
    yard.moved(&[NIGHT]);
    let machine = Machine::new();
    yard.app.on_demand.fixture_leaving("g1", 1, NIGHT, 4999.);
    yard.reboot(&machine);
    assert_eq!(yard.job().phase.word(), "queued");
    assert!(!yard.moves().held(NIGHT));
    yard.app.on_demand.swaps().clear();
    yard.reboot(&machine);
    assert_eq!(yard.job().phase.word(), "draining");
}

#[test]
fn repeated_vram_refusals_eventually_release_the_output() {
    let yard = Yard::to_start("vram-end");
    yard.phase("starting");
    let mut machine = Machine::new();
    machine.start_error = Some("VRAM");
    for _ in 0..=OnDemandSwitch::TRIES {
        yard.reboot(&machine);
        yard.clock.pass(4);
    }
    assert_eq!(machine.count().1, OnDemandSwitch::TRIES as usize + 1);
    assert_eq!(yard.job().phase.word(), "failed");
    assert!(!yard.moves().held(NIGHT));
}

#[test]
fn a_stop_refusal_is_checked_against_the_scout_before_reporting_stayed() {
    let yard = Yard::running("stop-gone");
    yard.phase("stopping");
    let mut machine = Machine::new();
    machine.stop_error = Some(AppError::new("no such process"));
    machine.gone_on_check = Some(yard.app.clone());
    yard.stopping(&machine);
    assert_eq!(machine.pulls.borrow().len(), 2);
    assert_eq!(yard.job().phase.word(), "stopping");
    yard.reboot(&machine);
    assert_eq!(yard.job().phase.word(), "starting");
    yard.clock.pass(4);
    yard.reboot(&machine);
    assert_eq!(machine.count(), (1, 1));
    assert_eq!(yard.job().phase.word(), "loading");
}

#[test]
fn a_stop_during_a_manual_start_reaches_the_scout_last() {
    use std::sync::{Mutex, mpsc};
    use std::time::{Duration, Instant};
    const LIMIT: Duration = Duration::from_secs(5);
    for action in ["start", "restart"] {
        let yard = Yard::new(&format!("stop-during-{action}"));
        let (sent, arrived) = mpsc::channel();
        let (resume, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let events = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&events);
        let scout = StandIn::serving_at_once(move |request| {
            let answer = match request.split_whitespace().nth(1) {
                Some("/api/pairing") => json!({"hostId":"box"}),
                Some("/api/llama-node/start") => {
                    sent.send(()).unwrap();
                    wait.lock().unwrap().recv_timeout(LIMIT).unwrap();
                    seen.lock().unwrap().push("start");
                    json!({"ok":true, "port":23001})
                }
                Some("/api/llama-node/stop") => {
                    seen.lock().unwrap().push("stop");
                    json!({"ok":true})
                }
                Some("/api/state") => {
                    json!({"host":{"id":"box","name":"box"},"controllerUrl":"http://controller.test","llamaNodes":[]})
                }
                _ => json!({"ok":true}),
            };
            StandIn::answer("200 OK", "", answer.to_string().as_bytes())
        });
        yard.app.admin.saving(|doc| Topology::of(doc).hosts()["box"]["agentUrl"] = json!(scout.address()));
        let act = |name: &str| CellOps::of(&yard.app).action(&json!({"cellId":NIGHT,"action":name,"force":true})).unwrap();
        let turn = yard.app.engine_moves.for_cell(NIGHT);
        std::thread::scope(|scope| {
            let start = scope.spawn(|| act(action));
            arrived.recv_timeout(LIMIT).unwrap();
            assert!(yard.app.engine_moves.for_cell(DAY).try_lock().is_ok());
            let stop = scope.spawn(|| act("stop"));
            // Wait for the stop to take its reference to this turn, or to have wrongly answered already.
            let began = Instant::now();
            while Arc::strong_count(&turn) < 3 && !stop.is_finished() {
                assert!(began.elapsed() < LIMIT);
                std::thread::sleep(Duration::from_millis(5));
            }
            resume.send(()).unwrap();
            assert_eq!(start.join().unwrap()["ok"], true);
            assert_eq!(stop.join().unwrap()["ok"], true);
        });
        let expected = if action == "restart" { vec!["stop", "start", "stop"] } else { vec!["start", "stop"] };
        assert_eq!(*events.lock().unwrap(), expected);
    }
}

#[test]
fn a_stop_follows_a_start_already_sent_without_blocking_another_build() {
    let yard = Yard::to_start("hand-during-start");
    yard.phase("starting");
    let mut machine = Machine::new();
    let own = yard.app.engine_moves.for_cell(NIGHT);
    let other = yard.app.engine_moves.for_cell(DAY);
    let check = move || {
        assert!(own.try_lock().is_err());
        assert!(other.try_lock().is_ok());
    };
    machine.at_start = Some(Box::new(check));
    yard.reboot(&machine);
    assert_eq!(machine.count(), (0, 1));
    assert_eq!(yard.job().phase.word(), "loading");
    yard.moves()
        .stop_by_hand(NIGHT, || {
            (machine.at_start.as_ref().unwrap())();
            Ok(json!({"ok":true}))
        })
        .unwrap();
    assert!(yard.moves().jobs().is_empty());
}

#[test]
fn an_already_reserved_start_never_waits_for_group_membership_with_the_cell_locked() {
    let yard = Yard::to_start("start-lock-order");
    yard.phase("starting");
    let (sent, received) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        let membership = yard.app.on_demand.membership();
        scope.spawn(|| {
            let machine = Machine::new();
            yard.reboot(&machine);
            sent.send(machine.count()).unwrap();
        });
        let result = received.recv_timeout(std::time::Duration::from_secs(3));
        drop(membership);
        assert_eq!(result, Ok((0, 1)));
    });
}
