//! A human stop outranks the pending restart. A refused command and a lost reply have different outcomes.
use super::*;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::on_demand::OnDemandSwitch;
use crate::tests::StandIn;

impl Yard {
    fn stop_by_hand(&self, ok: bool) -> Value {
        let row = |path: &str, body: Value| {
            (
                path.to_string(),
                "200 OK".to_string(),
                "Content-Type: application/json\r\n".to_string(),
                body.to_string().into_bytes(),
            )
        };
        let scout = StandIn::table_whole(vec![
            row("/api/pairing", json!({"hostId":"box"})),
            row("/api/llama-node/stop", json!({"ok":ok})),
            row(
                "/api/state",
                json!({"host":{"id":"box","name":"box"},"controllerUrl":"http://controller.test","llamaNodes":[{"id":NIGHT,"running":false},{"id":DAY,"running":true}]}),
            ),
        ]);
        self.app.admin.saving(|doc| Topology::of(doc).hosts()["box"]["agentUrl"] = json!(scout.address()));
        let reply = CellOps::of(&self.app).action(&json!({"cellId":NIGHT,"action":"stop"})).unwrap();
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
        assert_eq!(old.phase, phase);
        assert_eq!(yard.stop_by_hand(true)["ok"], true);
        assert_eq!(yard.slot(NIGHT)["engineId"], "E2");
        assert_eq!(yard.job().cell, DAY);
        assert!(!yard.moves().held(NIGHT));
        let machine = Machine::new();
        yard.moves().step("sierra", &old, &mut BTreeMap::new(), &machine).unwrap();
        assert_eq!(machine.count(), (0, 0));
        yard.reboot(&machine);
        assert_eq!(yard.job().phase, "draining");
        assert_eq!(yard.told()["restarts"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn a_refused_manual_stop_does_not_abandon_a_build_the_move_stopped() {
    let yard = Yard::to_start("hand-refused");
    yard.phase("starting");
    assert_eq!(yard.stop_by_hand(false)["ok"], false);
    yard.reboot(&Machine::new());
    assert_eq!(yard.job().phase, "loading");
}

#[test]
fn a_missing_file_before_stop_keeps_the_old_process_and_opens_its_output() {
    let yard = Yard::running("preflight-file");
    yard.phase("draining");
    let mut machine = Machine::new();
    machine.prepare_error = true;
    yard.stopping(&machine);
    assert_eq!(yard.job().phase, "stayed");
    assert_eq!(yard.job().why.unwrap()["error"], "no file");
    assert_eq!(machine.count(), (0, 0));
    assert!(!yard.moves().held(NIGHT));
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
    assert_eq!(yard.job().phase, "queued");
    assert!(!yard.moves().held(NIGHT));
    yard.app.on_demand.swaps().clear();
    yard.reboot(&machine);
    assert_eq!(yard.job().phase, "draining");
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
    assert_eq!(yard.job().phase, "failed");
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
    assert_eq!(yard.job().phase, "stopping");
    yard.reboot(&machine);
    assert_eq!(yard.job().phase, "starting");
    yard.clock.pass(4);
    yard.reboot(&machine);
    assert_eq!(machine.count(), (1, 1));
    assert_eq!(yard.job().phase, "loading");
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
    assert_eq!(yard.job().phase, "loading");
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
