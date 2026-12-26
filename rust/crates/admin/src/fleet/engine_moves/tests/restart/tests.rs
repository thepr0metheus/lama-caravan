//! A queue is written with the move. Every transition below reads it back from the document.
#[path = "steps/tests.rs"]
mod steps;
use super::told::{heard, ready};
use super::*;
use crate::fleet::on_demand::{OnDemandGroups, PageTalk};
use phase::Phase;

#[test]
fn restart_only_the_build_running_at_commit() {
    let yard = Yard::new("moves-running");
    let request = yard.request(&[NIGHT, DAY]);
    heard(&yard, NIGHT, ready(41, 95));
    yard.moves().go(&request).unwrap();
    let told = yard.told();
    assert_eq!(told["restarts"][0]["cellId"], NIGHT);
    assert_eq!(told["restarts"].as_array().unwrap().len(), 1);
}

impl Yard {
    fn job(&self) -> restart::Restart {
        restart::Restart::read(&self.told()["restarts"][0]).unwrap()
    }
    fn phase(&self, phase: &str) {
        let job = self.job();
        let next = job.changed(Phase::read(phase).unwrap(), None);
        self.moves().advance("sierra", &job, Some(next)).unwrap();
    }
    fn undo(&self) -> Result<Value, AppError> {
        self.moves().back(&json!({"engine":"sierra","at":self.told()["last"]["at"]}))
    }
    fn running(name: &str) -> Self {
        let yard = Self::new(name);
        heard(&yard, NIGHT, ready(41, 95));
        yard.moved(&[NIGHT]);
        yard
    }
}

#[test]
fn undo_before_stop_removes_the_hold_and_a_late_step_does_not_restore_it() {
    let yard = Yard::running("restart-cancel");
    yard.phase("draining");
    let job = yard.job();
    assert!(yard.moves().held(NIGHT));
    yard.undo().unwrap();
    yard.moves().advance("sierra", &job, Some(job.changed(Phase::Stopping, None))).unwrap();
    assert!(!yard.moves().held(NIGHT));
    assert!(yard.told()["restarts"].is_null());
}

#[test]
fn a_second_move_keeps_the_first_and_only_one_output_is_held() {
    let yard = Yard::running("restart-two");
    yard.phase("draining");
    // A report is a complete list. Both processes still run at the second commit.
    yard.app.admin.saving(|doc| {
        let mut night = ready(41, 95);
        let mut day = ready(42, 96);
        night["id"] = json!(NIGHT);
        day["id"] = json!(DAY);
        Topology::of(doc).hosts()["box"]["llamaNodes"] = json!([night, day]);
    });
    yard.moved(&[DAY]);
    assert_eq!(yard.told()["restarts"][1]["cellId"], DAY);
    assert!(yard.moves().held(NIGHT));
    assert!(!yard.moves().held(DAY));
    yard.phase("stopping");
    assert!(yard.undo().is_err());
}

/// Two builds of one model, or of one name, are one and the same in a sentence that says the name alone (#772).
#[test]
fn builds_of_one_name_are_told_apart_by_their_cells() {
    for (name, label) in [("m", Value::Null), ("Shift", json!("Shift"))] {
        let yard = Yard::new(&format!("moves-twins-{name}"));
        for cell in [NIGHT, DAY] {
            yard.change(cell, |slot| slot["label"] = label.clone());
        }
        let request = yard.request(&[NIGHT, DAY]);
        yard.app.admin.saving(|doc| {
            let nodes = [(NIGHT, 41), (DAY, 42)].map(|(cell, pid)| {
                let mut node = ready(pid, 95);
                Coerce::put(&mut node, "id", json!(cell));
                node
            });
            Topology::of(doc).hosts()["box"]["llamaNodes"] = json!(nodes);
        });
        yard.moves().go(&request).unwrap();
        let [night, day] = [NIGHT, DAY].map(|cell| format!("{name} ({cell})"));
        let told = yard.told();
        assert_eq!([&told["restarts"][0]["name"], &told["restarts"][1]["name"]], [&json!(night), &json!(day)]);
        yard.phase("draining");
        assert_eq!(yard.moves().check_talk(NIGHT).unwrap_err().answer()["params"], json!({"cell": night}));
        assert_eq!(yard.moves().accept_cell(NIGHT).unwrap_err().answer()["params"], json!({"name": night}));
        let request = json!({"engine": "sierra", "restart": NIGHT, "to": Yard::seen("E1", "0.8.0")});
        assert_eq!(Yard::refusal(yard.moves().go(&request)).2["name"], night);
    }
}

/// «✕» of the strip puts the move away, and the way back with it: not while a build of that move restarts (#772).
#[test]
fn a_move_is_not_put_away_under_its_restart() {
    let yard = Yard::running("restart-close");
    let close = || yard.moves().strip(&json!({"engine": "sierra", "close": yard.told()["stamp"]}));
    for phase in ["queued", "draining", "stopping", "starting", "loading"] {
        yard.phase(phase);
        let (status, key, params) = Yard::refusal(close());
        assert_eq!((status, key, params["name"].as_str()), (409, "engineRestartBusy", "Night shift"), "{phase}");
        assert_eq!(yard.told()["last"]["builds"][0]["cellId"], NIGHT, "{phase}");
    }
    yard.moves().refused("sierra", &yard.job(), AppError::new("bad flag"), false).unwrap();
    close().unwrap();
    let told = yard.told();
    assert_eq!((&told["last"], &told["restarts"]), (&Value::Null, &Value::Null), "one that came to its end goes with the move");
}

#[test]
fn the_old_document_needs_an_explicit_restart_and_checks_the_saved_row() {
    let yard = Yard::running("restart-old");
    let mut request = json!({"engine":"sierra","restart":NIGHT,"to":yard.told()["last"]["to"]});
    yard.app.admin.saving(|doc| {
        Coerce::take(&mut doc["engineMoves"]["sierra"], "restarts");
    });
    assert!(yard.told()["restarts"].is_null());
    yard.moves().go(&request).unwrap();
    assert_eq!(yard.job().cell, NIGHT);
    request["to"]["rowId"] = json!("another");
    let (status, key, params) = Yard::refusal(yard.moves().go(&request));
    assert_eq!((status, key), (409, "engineRestartChanged"));
    assert_eq!(params["name"], "Night shift");
}

#[test]
fn a_stopped_deleted_or_reassigned_build_drops_out_before_stop() {
    for cause in ["stop", "delete", "move"] {
        let yard = Yard::running(&format!("restart-{cause}"));
        yard.phase("draining");
        match cause {
            "stop" => heard(&yard, NIGHT, json!({"running":false})),
            "delete" => yard.change(NIGHT, |slot| *slot = Value::Null),
            _ => yard.put_on(NIGHT, "E3"),
        }
        yard.phase("stopping");
        assert!(yard.told()["restarts"].is_null(), "{cause}");
    }
}

#[test]
fn a_preflight_refusal_opens_the_output_and_only_a_failed_start_is_owed_another() {
    for up in [true, false] {
        let yard = Yard::running(&format!("restart-refusal-{up}"));
        yard.phase("draining");
        if !up {
            yard.phase("loading");
            heard(&yard, NIGHT, json!({"running":false,"phase":"error","lastError":"bad flag"}));
        }
        yard.moves().refused("sierra", &yard.job(), AppError::new("bad flag"), up).unwrap();
        assert!(!yard.moves().held(NIGHT));
        assert_eq!(yard.job().phase.word(), if up { "stayed" } else { "failed" });
        yard.undo().unwrap();
        assert_eq!(yard.moves().held(NIGHT), !up);
    }
}

#[test]
fn the_drain_waits_for_a_page_outside_a_group_and_the_previous_proxy() {
    let yard = Yard::running("restart-page");
    let answer = PageTalk::of(&yard.app).hold(NIGHT).unwrap();
    yard.phase("draining");
    let job = yard.job();
    let mut seen = BTreeMap::from([(NIGHT.to_string(), 4998.0)]);
    let drain = |seen: &mut BTreeMap<String, f64>| yard.moves().drained(&job, seen);
    let path = &yard.app.paths.agent_proxy_state_file;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let report = |state: Value| {
        std::fs::write(path, state.to_string()).unwrap();
        yard.app.on_demand.demand.forget();
    };
    report(json!({"time":5000}));
    assert!(!drain(&mut seen));
    drop(answer);
    report(json!({"time":5000,"oldestDrainAt":4997}));
    assert!(!drain(&mut seen));
    report(json!({"time":5000,"missingDrains":[1]}));
    assert!(!drain(&mut seen));
    report(json!({"time":5000,"agents":{"old":{"active":[{"slotAt":4900,"routedOutputId":job.output}]}}}));
    assert!(!drain(&mut seen));
    report(json!({"time":5000}));
    assert!(drain(&mut seen));
    assert!(!drain(&mut BTreeMap::new()), "a controller that just started publishes again");
}

#[test]
fn changing_a_reserved_group_is_refused_before_its_cards_can_change() {
    let yard = Yard::running("restart-place");
    yard.app.admin.saving(|doc|{
        Topology::of(doc).named(OnDemandGroups::SECTION).insert("g1".into(),json!({"id":"g1","hostId":"box","cellIds":[NIGHT],"cards":[1],"sliceMinutes":1,"waitSeconds":0,"createdAt":1,"on":true}));
        doc["engineMoves"]["sierra"]["restarts"][0]["place"]["group"]=OnDemandGroups::restart_place(doc,NIGHT);
    });
    yard.phase("draining");
    let groups = OnDemandGroups::of(&yard.app);
    let body = json!({"groupId":"g1","on":false,"cellId":NIGHT,"cards":[0]});
    for result in [groups.switch(&body), groups.delete(&body), groups.remove(&body), groups.change(&body)] {
        let (status, key, params) = Yard::refusal(result);
        assert_eq!((status, key), (409, "engineRestartBusy"));
        assert_eq!(params["name"], "Night shift");
    }
    let transfer = json!({"fromGroupId":"g1","toGroupId":"g2","cellId":NIGHT,"expected":{
        "hostId":"box", "runningCard":1, "revision":null,
        "from":{"cards":[1],"on":true,"cellIds":[NIGHT]}, "to":{"cards":[0],"on":false,"cellIds":[]}
    }});
    assert!(groups.transfer(&transfer).unwrap_err().message.contains("restarting"));
    assert!(yard.moves().reserved("g1").is_err());
    assert!(yard.moves().reserved("g2").is_ok());
}
