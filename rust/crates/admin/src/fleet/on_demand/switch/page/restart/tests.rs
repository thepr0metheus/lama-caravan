//! The same inbound message before, during and after an engine restart (#767).
use super::*;

impl Page {
    fn moving(&self, phase: &str) {
        self.stand.app.admin.change(|doc| {
            let mut jobs = Vec::new();
            if !phase.is_empty() {
                let why = matches!(phase, "failed" | "stayed")
                    .then(|| json!({"error":"bad launch","key":"engineRestartTimeout","params":{"minutes":"45"}}));
                let mut target = json!({"number":"E1","rowId":"r-0000000000000001","version":"v1"});
                if phase == "failed" {
                    let line = json!({"command": "{home}/run --port {port} --model {model}", "health": "/health"});
                    let put = json!({"engine":"example","version":{"kind":"exact","value":"v1"},"launch":line});
                    let id = EngineIds::put(doc, &self.stand.app.runners, &put).unwrap()["engineId"].clone();
                    Topology::of(doc).find_slot(LONE).unwrap()["engineId"] = id["number"].clone();
                    target["number"] = id["number"].clone();
                    target["rowId"] = id["rowId"].clone();
                }
                jobs.push(json!({"cellId":LONE,"hostId":"hotel","output":"one","name":"Night shift","place":{},
                    "to":target,"tries":0,"after":null,"phase":phase,"silent":false,"why":why}));
            }
            doc.insert("engineMoves".to_string(), json!({"example":{"restarts":jobs}}));
        });
    }

    fn send_waiting(&self) {
        for thread in self.desk().pass() {
            thread.join().unwrap();
        }
    }
}

#[test]
fn a_restart_refuses_the_direct_door_without_waiting_or_forwarding_abandoned_requests() {
    let page = Page::new("restart-direct");
    page.moving("draining");
    let (tx, rx) = std::sync::mpsc::channel();
    let app = Arc::clone(&page.stand.app);
    let handle = std::thread::spawn(move || tx.send(PageTalk::of(&app).at_once(Page::body(LONE, "Gone"))).unwrap());
    let answer = rx.recv_timeout(Duration::from_secs(2));
    page.moving("");
    handle.join().unwrap();
    let refused = answer.expect("the direct door must not wait").unwrap_err();
    assert_eq!(refused.status, 409);
    assert_eq!(refused.answer()["key"], "cellTalkRestarting");
    assert_eq!(refused.answer()["params"]["cell"], "Night shift");
    assert!(page.machine.asked().is_empty());
    assert!(page.stand.app.on_demand.pages.demand().is_empty());
}

#[test]
fn a_queued_restart_takes_no_thread_and_only_the_live_message_goes() {
    let page = Page::new("restart-message");
    page.moving("starting");
    let id = page.ask(LONE, "New");
    let cancelled = page.ask(LONE, "Gone");
    assert!(page.desk().pass().is_empty());
    assert_eq!(page.state(&id), "waiting");
    page.desk().cancel(&json!({"id":cancelled})).unwrap();
    page.machine.runs(&[LONE]);
    page.machine.loading.lock().unwrap().insert(LONE.into());
    page.heard();
    page.moving("");
    assert!(page.desk().pass().is_empty());
    assert_eq!(page.state(&id), "waiting");
    page.machine.loading.lock().unwrap().clear();
    page.send_waiting();
    assert_eq!(page.said(&id)["answer"]["text"], format!("Hello from {LONE}"));
    assert_eq!(page.machine.asked(), [(LONE.to_string(), json!("New"))]);
    assert!(page.stand.app.on_demand.pages.demand().is_empty());
}

#[test]
fn a_restart_message_finishes_on_failure_stop_deletion_deadline_or_a_page_that_left() {
    for reason in ["failed", "stopped", "deleted", "limit", "left"] {
        let page = Page::new(&format!("restart-{reason}"));
        page.moving("starting");
        let id = page.ask(LONE, "Wait");
        match reason {
            "deleted" => {
                ServerCells::of(&page.stand.app).delete_slot(LONE);
            }
            "failed" => page.moving("failed"),
            "stopped" => page.moving(""),
            "limit" => {
                page.limit(100);
                page.stand.clock.pass(101);
            }
            _ => page.stand.clock.pass(301),
        }
        assert!(page.desk().pass().is_empty());
        let said = page.said(&id);
        assert_eq!(said["state"], "refused", "{reason}: {said}");
        assert_eq!(said["reason"], if reason == "stopped" { "failed" } else { reason });
        match reason {
            "failed" => {
                assert_eq!(said["error"], "bad launch");
                assert_eq!(said["key"], "engineRestartTimeout");
                assert_eq!(said["params"]["minutes"], "45");
            }
            "stopped" => assert_eq!(said["key"], "cellTalkStopped"),
            _ => {}
        }
        page.moving("");
        page.machine.runs(&[LONE]);
        page.heard();
        page.send_waiting();
        assert!(page.machine.asked().is_empty());
    }
}

#[test]
fn a_message_reaching_the_queue_after_a_restart_or_preflight_refusal_is_answered() {
    for phase in ["", "stayed"] {
        let page = Page::new(&format!("restart-gap-{phase}"));
        page.machine.runs(&[LONE]);
        page.heard();
        page.moving(phase);
        let id = page.ask(LONE, "Hello");
        assert_eq!(page.over_with(&id)["answer"]["text"], format!("Hello from {LONE}"));
    }
}

#[test]
fn a_restart_which_wins_during_registration_releases_the_direct_answer() {
    let page = Page::new("restart-begin");
    let answer = page.desk().register(LONE, || {
        page.moving("draining");
        true
    });
    assert_eq!(answer.err().unwrap().answer()["key"], "cellTalkRestarting");
    assert!(page.stand.app.on_demand.pages.demand().is_empty());
}

#[test]
fn a_second_restart_during_the_health_check_keeps_the_message_waiting() {
    let page = Page::new("restart-take");
    page.machine.runs(&[LONE]);
    page.heard();
    page.machine.hold_health();
    let app = Arc::clone(&page.stand.app);
    let asked = std::thread::spawn(move || PageTalk::of(&app).ask(Page::body(LONE, "Wait")).unwrap());
    Page::soon("the old process is asked about health", || page.healths(LONE) > 0);
    page.moving("draining");
    page.machine.go();
    let said = asked.join().unwrap();
    assert_eq!(said["state"], "waiting");
    assert!(page.machine.asked().is_empty());
    page.moving("");
    page.send_waiting();
    assert_eq!(page.machine.asked(), [(LONE.into(), json!("Wait"))]);
}
