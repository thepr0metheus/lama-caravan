//! Failures observed after the instruction to stop and before the new process can answer.
use super::*;
use crate::fleet::machine_models::MachineOutputs;

impl Yard {
    pub(super) fn stopping(&self, machine: &Machine) {
        self.clear_demand();
        self.step(machine, &mut BTreeMap::from([(NIGHT.to_string(), self.app.now() - 2.)]));
    }
}

#[test]
fn a_stop_with_no_reply_is_retried_without_preparing_the_dying_process_again() {
    let yard = Yard::running("stop-in-flight");
    yard.phase("stopping");
    let mut machine = Machine::new();
    machine.stop_error = Some(AppError::with_status("no reply", 502));
    yard.stopping(&machine);
    assert_eq!(yard.job().phase.word(), "stopping");
    assert!(yard.moves().held(NIGHT));
    machine.prepare_error = Some(AppError::new("no file"));
    machine.stop_error = None;
    yard.stopping(&machine);
    assert_eq!(machine.count(), (2, 0));
    assert_eq!(yard.job().phase.word(), "starting");
    yard.stopped();
    yard.clock.pass(4);
    yard.reboot(&machine);
    assert_eq!(machine.count(), (2, 1));
    assert_eq!(yard.job().phase.word(), "loading");
}

#[test]
fn a_surviving_process_is_left_alone_only_after_the_last_stop_has_had_time_to_finish() {
    let yard = Yard::running("stop-survived");
    yard.phase("stopping");
    let mut machine = Machine::new();
    machine.stop_error = Some(AppError::with_status("no reply", 502));
    for _ in 0..3 {
        yard.stopping(&machine);
        assert_eq!(yard.job().phase.word(), "stopping");
        yard.clock.pass(1);
    }
    yard.clock.pass(13);
    yard.stopping(&machine);
    assert!(yard.moves().held(NIGHT));
    yard.clock.pass(2);
    yard.stopping(&machine);
    assert_eq!(machine.count(), (3, 0));
    assert_eq!(yard.job().phase.word(), "stayed");
    assert_eq!(yard.job().why.unwrap()["error"], "no reply");
    assert!(!yard.moves().held(NIGHT));
}

#[test]
fn a_saved_id_or_reassigned_row_after_the_stop_starts_the_current_version() {
    for cause in ["config", "row", "host"] {
        let yard = Yard::to_start(&format!("changed-{cause}"));
        yard.phase("starting");
        match cause {
            "config" => yard.put_on(NIGHT, "E3"),
            "row" => yard.app.admin.saving(|doc| doc["engineIds"]["ids"][1]["version"]["value"] = json!("0.6.0")),
            _ => {
                yard.change(NIGHT, |slot| slot["hostId"] = json!("other"));
                yard.app.admin.saving(|doc| {
                    Topology::of(doc).hosts().insert("other".into(), Yard::machine("Other", &["0.10.0"]));
                    Topology::of(doc).hosts()["box"]["lastSeen"] = json!(1);
                });
            }
        }
        let machine = Machine::new();
        for _ in 0..3 {
            if yard.job().phase.word() == "loading" {
                break;
            }
            yard.reboot(&machine);
        }
        let job = yard.job();
        assert_eq!(machine.count(), (0, 1), "{cause}");
        assert_eq!(job.phase.word(), "loading");
        if cause == "host" {
            assert_eq!(job.host, "other");
        } else {
            assert_eq!(job.to.version, "0.6.0");
        }
    }
}

#[test]
fn an_edit_while_the_stop_is_being_saved_keeps_the_obligation_until_deletion() {
    let yard = Yard::to_start("stop-write");
    yard.put_on(NIGHT, "E3");
    yard.phase("starting");
    assert_eq!(yard.job().phase.word(), "starting");
    yard.change(NIGHT, |slot| *slot = Value::Null);
    yard.reboot(&Machine::new());
    assert!(yard.told()["restarts"].is_null());
}

#[test]
fn a_refusal_after_a_saved_change_is_shown_instead_of_dropping_the_job() {
    let yard = Yard::to_start("changed-refused");
    yard.phase("starting");
    yard.put_on(NIGHT, "E3");
    let mut machine = Machine::new();
    machine.start_error = Some("missing version");
    for _ in 0..3 {
        if yard.job().phase.word() == "failed" {
            break;
        }
        yard.reboot(&machine);
    }
    assert_eq!(yard.job().phase.word(), "failed");
    assert_eq!(yard.job().why.unwrap()["error"], "missing version");
}

#[test]
fn the_drain_uses_the_copy_still_answering_under_the_previous_name() {
    for reported in [true, false] {
        let yard = Yard::new(&format!("drain-name-{reported}"));
        heard(&yard, NIGHT, ready(41, 95));
        yard.change(NIGHT, |slot| slot["config"]["MODEL_NAME"] = json!("next"));
        yard.app.admin.saving(|doc| {
            Topology::of(doc).hosts()["box"]["entryModels"] = json!([
                {"id":"other","copies":[{"id":DAY}]},
                {"id":"live","copies":[{"id":DAY},{"id":if reported { NIGHT } else { NEW }}]}
            ]);
        });
        yard.moved(&[NIGHT]);
        let expected = MachineOutputs::output_id("box", if reported { "live" } else { "next" });
        assert_eq!(yard.job().output, expected);
        yard.phase("draining");
        let mut marks = BTreeMap::new();
        yard.moves().marks(&mut marks);
        assert_eq!(marks[&expected]["state"], "held");
        let path = &yard.app.paths.agent_proxy_state_file;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            json!({"time":5000,"agents":{"first":{"active":[{"slotAt":4999,"routedOutputId":expected}]}}}).to_string(),
        )
        .unwrap();
        yard.app.on_demand.demand.forget();
        let machine = Machine::new();
        let mut seen = BTreeMap::from([(NIGHT.to_string(), 4998.)]);
        yard.step(&machine, &mut seen);
        assert_eq!(yard.job().phase.word(), "draining");
        yard.clear_demand();
        yard.step(&machine, &mut seen);
        assert_eq!(yard.job().phase.word(), "stopping");
    }
}

#[test]
fn a_cell_that_lost_its_engine_after_the_stop_keeps_a_visible_failure() {
    let yard = Yard::to_start("lost-engine");
    yard.phase("starting");
    yard.put_on(NIGHT, "E99");
    yard.reboot(&Machine::new());
    assert_eq!(yard.job().phase.word(), "failed");
    assert_eq!(yard.job().why.unwrap()["key"], "engineMoveWinIdGone");
}

#[test]
fn a_start_accepted_on_a_changed_id_is_not_stopped_again_after_a_reboot() {
    let yard = Yard::to_start("changed-accepted");
    yard.phase("starting");
    yard.put_on(NIGHT, "E3");
    heard(&yard, NIGHT, json!({"running":true,"phase":"running","loading":true,"pid":55}));
    let machine = Machine::new();
    yard.reboot(&machine);
    assert_eq!(yard.job().phase.word(), "loading");
    assert_eq!(machine.count(), (0, 0));
}

#[test]
fn a_recent_report_does_not_make_a_transfer_wait_for_the_former_machine() {
    let yard = Yard::to_start("transfer-no-reply");
    yard.phase("starting");
    yard.change(NIGHT, |slot| slot["hostId"] = json!("other"));
    yard.app.admin.saving(|doc| {
        Topology::of(doc).hosts().insert("other".into(), Yard::machine("Other", &["0.10.0"]));
    });
    let mut machine = Machine::new();
    machine.online = false;
    yard.reboot(&machine);
    assert_eq!(yard.job().host, "other");
    assert!(!yard.job().silent);
    machine.online = true;
    yard.reboot(&machine);
    assert_eq!(machine.count(), (0, 1));
}
