//! Each report belongs to one machine. The first build in the queue is on a machine we can silence.
use super::*;

impl Yard {
    fn pair(name: &str, active: bool) -> Self {
        let yard = Yard::running(name);
        if active {
            yard.phase("draining");
        }
        yard.change(DAY, |slot| slot["hostId"] = json!("second"));
        yard.app.admin.saving(|doc| {
            let mut second = Yard::machine("Second", &["0.8.0", "0.10.0"]);
            second["llamaNodes"] = json!([{"id":DAY,"running":true,"phase":"running","pid":57}]);
            Topology::of(doc).hosts().insert("second".into(), second);
        });
        yard.moved(&[DAY]);
        yard.app.admin.saving(|doc| Topology::of(doc).hosts()["box"]["lastSeen"] = json!(1));
        yard
    }

    fn pass(&self, machine: &Machine, seen: &mut BTreeMap<String, f64>) {
        self.clock.pass(2);
        self.clear_demand();
        for (engine, job) in self.moves().jobs() {
            self.moves().step(&engine, &job, seen, machine).unwrap();
        }
    }

    fn phase_of(&self, cell: &str) -> Option<&'static str> {
        self.moves().jobs().into_iter().find(|(_, job)| job.cell == cell).map(|(_, job)| job.phase.word())
    }
}

#[test]
fn a_silent_machine_skips_its_turn_and_finishes_when_it_reports_again() {
    let yard = Yard::pair("queue-silent", false);
    let mut machine = Machine::new();
    let mut seen = BTreeMap::new();
    for _ in 0..5 {
        yard.pass(&machine, &mut seen);
        assert!(yard.moves().jobs().iter().any(|(_, job)| job.cell == NIGHT && job.silent));
    }
    assert_eq!(yard.phase_of(DAY), Some("starting"));
    assert_eq!(machine.count(), (1, 0));
    assert!(!machine.pulls.borrow().iter().any(|host| host == "box"));
    yard.app.admin.saving(|doc| Topology::of(doc).hosts()["second"]["llamaNodes"] = json!([]));
    heard(&yard, NIGHT, ready(41, 95));
    yard.pass(&machine, &mut seen);
    assert_eq!(yard.phase_of(NIGHT), Some("queued"));
    assert_eq!(yard.phase_of(DAY), Some("loading"));
    machine.ready = Readiness::Ready(None);
    yard.pass(&machine, &mut seen);
    assert_eq!(yard.phase_of(DAY), None);
    for _ in 0..4 {
        yard.pass(&machine, &mut seen);
    }
    assert_eq!(yard.phase_of(NIGHT), Some("starting"));
    yard.stopped();
    for _ in 0..3 {
        yard.pass(&machine, &mut seen);
    }
    assert_eq!(machine.count(), (2, 2));
    assert!(yard.moves().jobs().is_empty());
}

#[test]
fn stale_or_deleted_work_does_not_need_the_old_machine_to_answer() {
    for cause in ["delete", "transfer", "id"] {
        let yard = Yard::pair(&format!("queue-{cause}"), false);
        let machine = Machine::new();
        let mut seen = BTreeMap::new();
        yard.pass(&machine, &mut seen);
        match cause {
            "delete" => yard.change(NIGHT, |slot| *slot = Value::Null),
            "id" => yard.put_on(NIGHT, "E3"),
            _ => yard.change(NIGHT, |slot| slot["hostId"] = json!("second")),
        }
        yard.app.admin.saving(|doc| {
            Topology::of(doc).hosts().remove("box");
        });
        yard.pass(&machine, &mut seen);
        assert_eq!(yard.phase_of(NIGHT), None, "{cause}");
        assert!(!machine.pulls.borrow().iter().any(|host| host == "box"));
    }
}

/// The group a build was taken into puts it on a card by its own choice: the restart asked for before that ends in words, and the build works on (#772).
#[test]
fn a_queued_build_taken_into_a_group_stays_as_it_is_and_says_why() {
    for up in [true, false] {
        let yard = Yard::running(&format!("queue-grouped-{up}"));
        yard.app.admin.saving(|doc| {
            let group = json!({"id":"g1","hostId":"box","cellIds":[NIGHT],"cards":[1],"sliceMinutes":1,"waitSeconds":0,"createdAt":1,"on":true});
            Topology::of(doc).named(OnDemandGroups::SECTION).insert("g1".into(), group);
        });
        if !up {
            yard.stopped();
        }
        let machine = Machine::new();
        yard.reboot(&machine);
        let said = yard.told()["restarts"].clone();
        if up {
            assert_eq!((&said[0]["phase"], &said[0]["why"]["key"]), (&json!("stayed"), &json!("engineRestartPlace")));
        } else {
            assert!(said.is_null(), "negative: nothing of it runs, and nothing is said of it: {said}");
        }
        assert!(!yard.moves().held(NIGHT));
        assert_eq!(machine.count(), (0, 0));
    }
}

#[test]
fn both_started_jobs_keep_their_marks_and_resume_with_independent_drains() {
    let yard = Yard::pair("queue-marks", true);
    yard.app.admin.saving(|doc| {
        for (index,(id,host,cell)) in [("g1","box",NIGHT),("g2","second",DAY)].into_iter().enumerate() {
            let group=json!({"id":id,"hostId":host,"cellIds":[cell],"cards":[1],"sliceMinutes":1,"waitSeconds":0,"createdAt":1,"on":true});
            Topology::of(doc).named(OnDemandGroups::SECTION).insert(id.into(),group);
            doc["engineMoves"]["sierra"]["restarts"][index]["place"]["group"]=OnDemandGroups::restart_place(doc,cell);
        }
    });
    let machine = Machine::new();
    let mut seen = BTreeMap::new();
    yard.pass(&machine, &mut seen);
    yard.pass(&machine, &mut seen);
    assert!(yard.moves().held(DAY));
    assert!(!yard.moves().held(NIGHT));
    assert!(yard.moves().accept_cell(NIGHT).is_err());
    assert!(yard.moves().accept_cell(DAY).is_err());
    assert!(yard.moves().reserved("g1").is_err());
    assert!(yard.moves().reserved("g2").is_err());
    let mut marks = BTreeMap::new();
    yard.moves().marks(&mut marks);
    assert_eq!(marks.len(), 2);
    assert!(marks.values().any(|mark| mark["state"] == "silent"));
    heard(&yard, NIGHT, ready(41, 95));
    yard.pass(&machine, &mut seen);
    assert!(yard.moves().held(NIGHT));
    assert!(yard.moves().held(DAY));
    yard.pass(&machine, &mut seen);
    assert_eq!(yard.phase_of(NIGHT), Some("draining"));
    assert_eq!(yard.phase_of(DAY), Some("starting"));
    yard.pass(&machine, &mut seen);
    assert_eq!(yard.phase_of(NIGHT), Some("stopping"));
}

impl Yard {
    fn three(name: &str) -> Self {
        let yard = Yard::new(name);
        yard.app.admin.saving(|doc| {
            Topology::of(doc).hosts()["box"]["llamaNodes"] =
                json!([{"id":NIGHT,"running":true},{"id":DAY,"running":true},{"id":DAWN,"running":true}]);
        });
        yard.moved(&[NIGHT, DAY, DAWN]);
        yard.phase("loading");
        yard
    }

    fn fail_first(&self) {
        let mut machine = Machine::new();
        machine.ready = Readiness::Failed("bad version".into());
        self.reboot(&machine);
    }
}

#[test]
fn one_bad_version_spares_both_running_builds_in_the_same_write() {
    let yard = Yard::three("queue-spare");
    let writes = yard.writes();
    yard.fail_first();
    assert_eq!(yard.writes(), writes + 1);
    let told = yard.told();
    assert_eq!(told["restarts"][0]["phase"], "failed");
    for i in [1, 2] {
        let job = &told["restarts"][i];
        assert_eq!(job["phase"], "stayed");
        assert_eq!(job["why"]["key"], "engineRestartSpared");
        assert_eq!(job["why"]["params"]["name"], "Night shift");
        assert_eq!(job["why"]["params"]["version"], "0.10.0");
    }
    let machine = Machine::new();
    for _ in 0..6 {
        yard.pass(&machine, &mut BTreeMap::new());
    }
    assert_eq!(machine.count(), (0, 0));
    assert!(yard.moves().jobs().is_empty());
}

#[test]
fn a_failure_keeps_a_loading_build_and_a_return_to_a_different_version() {
    let yard = Yard::three("queue-other");
    yard.app.admin.saving(|doc| {
        doc["engineMoves"]["sierra"]["restarts"][1]["phase"] = json!("loading");
        Topology::of(doc).hosts()["box"]["llamaNodes"][0]["running"] = json!(false);
    });
    yard.fail_first();
    assert_eq!(yard.phase_of(DAY), Some("loading"));
    let back = yard.moves().back(&json!({"engine":"sierra","at":yard.told()["last"]["at"],"cells":[NIGHT]})).unwrap();
    assert_eq!(back["returned"], json!([NIGHT]));
    assert_eq!(yard.phase_of(DAY), Some("loading"));
    assert_eq!(yard.phase_of(NIGHT), Some("starting"));
    assert_eq!(yard.slot(NIGHT)["engineId"], "E1");
    assert_eq!(yard.slot(DAY)["engineId"], "E2");
    assert!(yard.moves().held(DAY));
}

#[test]
fn a_preflight_refusal_does_not_cancel_the_next_restart() {
    let yard = Yard::three("queue-continue");
    yard.moves().refused("sierra", &yard.job(), AppError::new("no file"), true).unwrap();
    yard.pass(&Machine::new(), &mut BTreeMap::new());
    assert_eq!(yard.phase_of(DAY), Some("draining"));
}

#[test]
fn a_later_ready_report_clears_the_failure_but_a_live_process_does_not() {
    let yard = Yard::running("queue-healed");
    yard.phase("loading");
    heard(&yard, NIGHT, json!({"running":true,"phase":"running","pid":42}));
    yard.fail_first();
    assert_eq!(yard.job().phase.word(), "failed");
    heard(&yard, NIGHT, ready(42, 105));
    assert_eq!(yard.told()["last"]["builds"][0]["state"], "started");
    assert!(yard.told()["restarts"].is_null());
    yard.stopped();
    yard.undo().unwrap();
    assert!(yard.told()["restarts"].is_null());
}

#[test]
fn a_stopped_previous_version_or_a_reassigned_or_deleted_build_loses_its_warning() {
    for why in ["stop", "move", "delete", "transfer"] {
        let yard = Yard::running(&format!("queue-clear-{why}"));
        yard.phase("draining");
        yard.moves().refused("sierra", &yard.job(), AppError::new("no file"), true).unwrap();
        assert_eq!(yard.job().phase.word(), "stayed");
        match why {
            "move" => yard.put_on(NIGHT, "E3"),
            "delete" => yard.change(NIGHT, |slot| *slot = Value::Null),
            "transfer" => yard.change(NIGHT, |slot| slot["hostId"] = json!("other")),
            _ => yard.stopped(),
        }
        assert!(yard.told()["restarts"].is_null(), "{why}");
    }
}

#[test]
fn a_drain_for_the_bad_version_stays_but_a_queued_return_runs() {
    let yard = Yard::three("queue-different");
    yard.app.admin.saving(|doc| {
        doc["engineMoves"]["sierra"]["restarts"][1]["phase"] = json!("draining");
        doc["engineMoves"]["sierra"]["restarts"][2]["to"] = Yard::seen("E3", "0.6.0");
        Topology::of(doc).find_slot(DAWN).unwrap()["engineId"] = json!("E3");
    });
    yard.fail_first();
    assert!(!yard.moves().held(DAY));
    assert_eq!(yard.told()["restarts"][1]["phase"], "stayed");
    yard.pass(&Machine::new(), &mut BTreeMap::new());
    assert_eq!(yard.phase_of(DAWN), Some("draining"));
}

#[test]
fn readiness_already_known_when_the_start_failed_does_not_clear_the_refusal() {
    let yard = Yard::running("queue-before");
    yard.phase("loading");
    heard(&yard, NIGHT, ready(42, 105));
    yard.fail_first();
    assert_eq!(yard.job().phase.word(), "failed");
    heard(&yard, NIGHT, ready(43, 115));
    assert!(yard.told()["restarts"].is_null());
}

impl Yard {
    fn saved(&self) -> Value {
        crate::settings::SettingsBundle::of(&self.app).export(false).unwrap()
    }

    /// `file` loaded over what stands, the report of its machine after that — a record that came from a file waits for one —, and the turns that follow.
    fn loads(&self, file: &Value, machine: &Machine) {
        crate::settings::SettingsBundle::of(&self.app).apply(file, "").unwrap();
        self.stopped();
        for _ in 0..4 {
            self.pass(machine, &mut BTreeMap::new());
        }
    }
}

/// A settings file says what is set, not what was under way on its day (#772): that day's restart would start a build that a person stopped since.
#[test]
fn a_settings_file_saved_during_a_restart_starts_no_build_stopped_since() {
    for phase in ["queued", "draining", "starting", "loading"] {
        let yard = Yard::running(&format!("queue-file-then-{phase}"));
        yard.phase(phase);
        let file = yard.saved();
        let kept = &file["files"]["admin-state"]["content"]["engineMoves"]["sierra"]["restarts"];
        assert_eq!(kept[0]["phase"], phase, "the condition: the file was saved in the middle of it");
        yard.moves().stop_by_hand(NIGHT, || Ok(json!({"ok": true}))).unwrap();
        yard.stopped();
        assert!(yard.told()["restarts"].is_null(), "the condition: a person's stop ended it");
        let machine = Machine::new();
        yard.loads(&file, &machine);
        assert_eq!(machine.count(), (0, 0), "{phase}");
        let told = yard.told();
        assert!(told["restarts"].is_null(), "{phase}: {}", told["restarts"]);
        assert_eq!(told["last"]["builds"][0]["cellId"], NIGHT, "the file's own last move comes with it");
    }
}

/// And it takes away none of now (#772): a build stopped by the caravan for its new version is owed a start, whichever day's settings are loaded meanwhile.
/// It starts on the engine ID the file says.
#[test]
fn a_build_stopped_for_its_restart_starts_over_a_settings_file_of_before() {
    for (moved, version) in [(false, "0.8.0"), (true, "0.10.0")] {
        let yard = Yard::new(&format!("queue-file-before-{moved}"));
        heard(&yard, NIGHT, ready(41, 95));
        let before = yard.saved();
        yard.moved(&[NIGHT]);
        let file = if moved { yard.saved() } else { before };
        yard.phase("starting");
        yard.stopped();
        let machine = Machine::new();
        yard.loads(&file, &machine);
        assert_eq!(machine.count(), (0, 1), "moved in the file: {moved}");
        let said = yard.told()["restarts"][0].clone();
        assert_eq!((&said["phase"], &said["to"]["version"]), (&json!("loading"), &json!(version)));
    }
}
