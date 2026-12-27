//! The address belongs to somebody else. The scout either checks the addressee itself or has to be asked before each order (#771).
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed stand and expected answers")]

use super::*;
use crate::fleet::scout_pairing::ScoutPairing;
use crate::tests::{StandIn, TestApp, TestFolder};
use std::sync::Arc;

const ID: &str = "Box Я 2%";

struct Stand {
    _folder: TestFolder,
    app: Arc<App>,
    scout: StandIn,
}

impl Stand {
    fn new(label: &str, checks: bool, who: Value, status: &str, answer: Value) -> Self {
        let folder = TestFolder::new(label);
        let app = TestApp::over(&folder.path, &[]);
        let scout = StandIn::table_whole(vec![
            ("/api/pairing".into(), "200 OK".into(), String::new(), who.to_string().into_bytes()),
            ("/".into(), status.into(), String::new(), answer.to_string().into_bytes()),
        ]);
        app.admin.change(|doc| {
            doc["topology"] = json!({"hosts": {
                (ID): {"id": ID, "name": "Box", "hostname": "box.local", "agentUrl": scout.address(), "checksHostId": checks},
                "other": {"id":"other","name":"Other"}
            }, "clientAliases":{(ID):"Studio","other":"Lab"}});
        });
        Self { _folder: folder, app, scout }
    }

    fn call(&self) -> ScoutCall<'_> {
        ScoutCall::of_host(&self.app, ID).unwrap()
    }

    /// The machine answers from now on by a scout that checks the addressee and names itself in the head of every answer, this one among them.
    fn names_itself(&self, status: &'static str, answer: &Value) -> StandIn {
        let body = answer.to_string().into_bytes();
        let echo = "X-Caravan-Host: Box%20%D0%AF%202%25\r\n";
        let scout = StandIn::serving_at_once(move |_| StandIn::answer(status, echo, &body));
        self.app.admin.change(|doc| {
            let record = &mut doc["topology"]["hosts"][ID];
            record["agentUrl"] = json!(scout.address());
            record["checksHostId"] = json!(true);
        });
        scout
    }

    fn other(why: AppError) {
        assert_eq!(why.status, 502);
        assert_eq!(why.answer()["key"], "driverOtherMachine");
        assert_eq!(why.answer()["params"], json!({"host":"Studio","other":"Lab"}));
    }

    /// `ScoutCall::post_or_lost` as the other ways of asking are called.
    fn post_or_lost(call: &ScoutCall<'_>, path: &str, payload: &Value, timeout: u64) -> Result<Value, AppError> {
        call.post_or_lost(path, payload, timeout, || AppError::new("the order was lost"))
    }

    fn every_request_names_its_host(&self) {
        for request in self.scout.asked() {
            assert!(request.lines().any(|line| line == "X-Caravan-Host: Box%20%D0%AF%202%25"), "{request}");
        }
    }
}

#[test]
fn a_scout_of_before_is_asked_once_before_each_order_and_never_before_a_read() {
    let stand = Stand::new("before-each", false, json!({"hostId":ID}), "200 OK", json!({"ok":true}));
    let call = stand.call();
    call.read_or_silent("/read", 2).unwrap();
    call.post("/one", &json!({}), 30).unwrap();
    call.post_keyed("/two", &json!({}), 30).unwrap();
    assert_eq!(stand.scout.targets(), ["/read", "/api/pairing", "/one", "/api/pairing", "/two"]);
    stand.every_request_names_its_host();
}

#[test]
fn another_scout_of_before_gets_no_order_not_even_unpair() {
    let stand = Stand::new("before-other", false, json!({"hostId":"other"}), "200 OK", json!({"ok":true}));
    Stand::other(stand.call().post("/one", &json!({}), 30).unwrap_err());
    let said = ScoutPairing::of(&stand.app).disconnect(ID).unwrap();
    assert_eq!(said["unpaired"], false);
    assert_eq!(said["otherMachine"], "Lab");
    assert!(ScoutCall::of_host(&stand.app, ID).is_err());
    assert_eq!(stand.scout.targets(), ["/api/pairing", "/api/pairing"]);
}

#[test]
fn no_id_is_no_permission_to_send_an_order() {
    let stand = Stand::new("before-silent", false, json!({"hostname":ID}), "200 OK", json!({}));
    let why = stand.call().post_as_said("/order", &json!({}), 600).unwrap_err();
    assert_eq!(why.answer()["key"], "engineMachineSilent");
    assert_eq!(stand.scout.targets(), ["/api/pairing"]);
}

/// An order that left and got no answer may have run. One the machine never heard did not run: nobody listens at its address, or nobody said whose address it is.
#[test]
fn an_order_is_lost_only_when_it_left() {
    let stand = Stand::new("lost-order", true, json!({}), "200 OK", json!({}));
    let (mute, closed) = (StandIn::serving_at_once(|_| Vec::new()), crate::fleet::refused::Refused::new());
    let order = |address: &str, checks: bool| {
        let record = json!({"agentUrl": address, "checksHostId": checks});
        let call = ScoutCall::at(&stand.app, ID.into(), &record).unwrap();
        Stand::post_or_lost(&call, "/order", &json!({}), 2).unwrap_err()
    };
    assert_eq!(order(mute.address(), true).message, "the order was lost");
    assert_eq!(order(&format!("http://{}", closed.address()), true).answer()["key"], "engineMachineSilent");
    assert_eq!(order(mute.address(), false).answer()["key"], "engineMachineSilent");
    assert_eq!(mute.targets(), ["/order?addressed", "/api/pairing"], "the last one was asked who it is, and no more");
}

#[test]
fn every_way_of_asking_hears_the_other_machine_by_its_board_name_without_a_probe() {
    let stand = Stand::new("other-here", true, json!({}), "421 Misdirected Request", json!({"scoutHostId":"other"}));
    let call = stand.call();
    for post in [ScoutCall::post, ScoutCall::post_keyed, ScoutCall::post_as_said] {
        Stand::other(post(&call, "/order", &json!({}), 30).unwrap_err());
    }
    Stand::other(Stand::post_or_lost(&call, "/order", &json!({}), 30).unwrap_err());
    Stand::other(call.read_or_silent("/read", 2).unwrap_err());
    Stand::other(call.read_if_known("/read", 2).unwrap_err());
    assert_eq!(call.read("/read", 2)["key"], "driverOtherMachine");
    assert_eq!(ScoutPairing::of(&stand.app).disconnect(ID).unwrap()["unpaired"], false);
    let paths = stand.scout.targets();
    assert_eq!(paths.len(), 8);
    assert!(!paths.contains(&"/api/pairing".to_string()));
    stand.every_request_names_its_host();
}

#[test]
fn a_scout_of_before_at_a_new_ones_address_cannot_understand_the_order() {
    let stand = Stand::new("mixed", true, json!({"hostId":"other"}), "404 Not Found", json!({"error":"not found"}));
    Stand::other(stand.call().post("/order", &json!({}), 30).unwrap_err());
    assert_eq!(stand.scout.targets(), ["/order?addressed", "/api/pairing"]);
}

/// The scout of this very machine went back to a release of before and has not reported since: the record still says it checks the addressee. «Not found»
/// says nothing to whoever pressed the button: the refusal names the cause and what to do. The order is not sent again.
#[test]
fn a_scout_older_than_its_last_report_is_said_with_the_cause_and_the_step() {
    let stand = Stand::new("rolled-back", true, json!({"hostId":ID}), "404 Not Found", json!({"error":"not found"}));
    let call = stand.call();
    let ways =
        [ScoutCall::post, ScoutCall::post_as_said, ScoutCall::post_keyed].map(|post| post(&call, "/order", &json!({}), 30));
    let lost = Stand::post_or_lost(&call, "/order", &json!({}), 30);
    for (answer, status) in ways.into_iter().chain([lost]).zip([502, 404, 404, 502]) {
        let why = answer.unwrap_err();
        assert_eq!((why.status, &why.answer()["key"]), (status, &json!("scoutRolledBack")), "{}", why.message);
        assert_eq!(why.answer()["params"], json!({"host":"Studio"}));
        assert!(why.message.contains("older than its last report") && why.message.contains("next report"), "{}", why.message);
        assert!(ScoutCall::blocked(&why), "the order did not run, and its state is not asked for");
    }
    assert_eq!(stand.scout.targets(), ["/order?addressed", "/api/pairing"].repeat(4));
}

#[test]
fn a_path_the_machine_s_own_scout_lacks_is_its_own_word_and_nobody_is_asked_who_it_is() {
    let stand = Stand::new("own-404", true, json!({}), "200 OK", json!({}));
    let own = stand.names_itself("404 Not Found", &json!({"error":"not found"}));
    let why = stand.call().post("/order", &json!({}), 30).unwrap_err();
    assert_eq!((why.message.as_str(), why.said.is_none()), ("Box Я 2%: not found", true));
    assert_eq!(own.targets(), ["/order?addressed"]);
}

#[test]
fn a_disk_decision_cannot_turn_an_address_refusal_into_an_upgrade_advice() {
    let stand = Stand::new("wrong-disk", true, json!({}), "421 Misdirected Request", json!({"scoutHostId":"other"}));
    let disk = crate::fleet::model_cache::ModelCache::of(&stand.app);
    for how in ["disk", "preview"] {
        Stand::other(disk.work_request(&json!({"hostId":ID, "how":how, "path":"/data"})).unwrap_err());
    }
    assert_eq!(stand.scout.targets(), ["/api/llama-node/cache", "/api/llama-node/cache"]);
}

#[test]
fn a_refusal_says_the_scout_s_own_words() {
    let reason = |said: &str| ScoutCall::reason(&HttpError::Status(500, said.to_string()));
    assert_eq!(reason(r#"{"error": "no disk"}"#), "no disk");
    assert_eq!(reason("plain words"), "plain words");
    assert_eq!(reason(r#"{"other": 1}"#), r#"{"other": 1}"#);
    assert_eq!(reason(""), "HTTP Error 500: Internal Server Error");
}

#[test]
#[should_panic(expected = "ScoutCall::ask under admin.json")]
fn a_scout_call_under_the_document_is_refused_before_it_takes_the_token_lock() {
    let stand = Stand::new("scout-order", true, json!({}), "200 OK", json!({}));
    let call = stand.call();
    stand.app.admin.read(|_| call.read("/read", 2));
}

#[test]
fn a_slow_pairing_gets_its_own_short_limit_and_never_an_order() {
    let stand = Stand::new("short-probe", false, json!({}), "200 OK", json!({}));
    let app = Arc::clone(&stand.app);
    let slow = StandIn::serving_at_once(move |_| {
        app.admin.read(|_| ());
        std::thread::sleep(Duration::from_secs(11));
        StandIn::answer("200 OK", "", json!({"hostId": ID}).to_string().as_bytes())
    });
    let call = ScoutCall::at(&stand.app, ID.into(), &json!({"agentUrl": slow.address()})).unwrap();
    let why = call.post("/long", &json!({}), 600).unwrap_err();
    assert_eq!(why.answer()["key"], "engineMachineSilent");
    assert_eq!(slow.targets(), ["/api/pairing"]);
}

#[test]
fn a_legacy_probe_allows_a_busy_card_four_seconds() {
    let stand = Stand::new("busy-probe", false, json!({}), "200 OK", json!({}));
    let slow = StandIn::serving_at_once(|request| {
        if request.starts_with("GET /api/pairing ") {
            std::thread::sleep(Duration::from_secs(4));
        }
        StandIn::answer("200 OK", "", json!({"hostId": ID}).to_string().as_bytes())
    });
    let call = ScoutCall::at(&stand.app, ID.into(), &json!({"agentUrl": slow.address()})).unwrap();
    call.post("/clear", &json!({}), 1).unwrap();
    assert_eq!(slow.targets(), ["/api/pairing", "/clear"]);
}

#[test]
fn a_legacy_measurement_only_goes_into_its_own_record() {
    let done = json!({"state":"done","finishedAt":15,"steps":[{"state":"done","kind":"memory","gbs":4}]});
    for (label, id, checks) in [("right-measure", ID, false), ("wrong-measure", "other", false), ("stale-measure", "other", true)]
    {
        let stand = Stand::new(label, checks, json!({"hostId":id}), "200 OK", done.clone());
        let measure = crate::fleet::machine_measure::MachineMeasure::of(&stand.app);
        let answer = measure.follow(ID);
        if id == ID {
            assert_eq!(answer.unwrap()["kept"]["memory"]["gbs"], 4);
        } else {
            Stand::other(answer.unwrap_err());
            assert_eq!(measure.kept(ID), json!({}));
        }
    }
}

#[test]
fn a_measurement_confirmed_in_the_response_needs_no_question() {
    let stand = Stand::new("echo-measure", false, json!({}), "200 OK", json!({}));
    let echo = StandIn::serving_at_once(|_| {
        StandIn::answer("200 OK", "X-Caravan-Host: Box%20%D0%AF%202%25\r\n", br#"{"state":"done","finishedAt":5,"steps":[]}"#)
    });
    stand.app.admin.change(|doc| doc["topology"]["hosts"][ID]["agentUrl"] = json!(echo.address()));
    crate::fleet::machine_measure::MachineMeasure::of(&stand.app).follow(ID).unwrap();
    assert_eq!(echo.targets(), ["/api/host/hardware/measure"]);
}

#[test]
fn a_legacy_cache_only_goes_into_its_own_record() {
    let stand = Stand::new("wrong-cache", false, json!({"hostId":"other"}), "200 OK", json!({"ok":true,"keep":7}));
    let cache = crate::fleet::model_cache::ModelCache::of(&stand.app);
    assert!(cache.refresh(ID).is_null());
    assert!(stand.app.admin.read(|doc| doc["topology"]["hosts"][ID].get("modelCache").is_none()));
}

#[test]
fn both_the_refusal_code_and_the_identity_are_required() {
    let stand = Stand::new("neither-alone", true, json!({}), "200 OK", json!({}));
    let call = stand.call();
    for (code, body) in [(421, json!({"hostId":"other"})), (409, json!({"scoutHostId":"other"}))] {
        assert!(call.refusal(&HttpError::Status(code, body.to_string())).is_none());
    }
}

/// The journal names the machine that took an address once, not at each tick, and once more when it takes it again. In between the machine itself answered
/// there: an order done or refused, a look, or the question who it is. An answer that names nobody may be anybody's and ends nothing.
#[test]
fn any_answer_of_the_machine_itself_ends_the_memory_of_the_one_that_took_its_address() {
    let stand = Stand::new("memory", false, json!({"hostId":ID}), "200 OK", json!({"host":{"id":ID}}));
    let warnings = &stand.app.scout_warnings;
    assert!(warnings.changed(ID, "first") && !warnings.changed(ID, "first"));
    assert!(warnings.changed(ID, "other") && !warnings.changed(ID, "other"));
    let ended = |ask: &dyn Fn(&ScoutCall<'_>)| {
        warnings.changed(ID, "other");
        ask(&stand.call());
        warnings.changed(ID, "other")
    };
    assert!(!ended(&|call| drop(call.read("/read", 2))), "negative: a scout of before does not say who answered a look");
    assert!(ended(&|call| drop(call.check_legacy(false))), "it said who it is");
    assert!(ended(&|call| drop(call.state(2))), "and its state names it");
    for status in ["200 OK", "404 Not Found", "409 Conflict", "500 Internal Server Error"] {
        let _own = stand.names_itself(status, &json!({"error":"not now"}));
        assert!(ended(&|call| drop(call.read("/read", 2))), "{status}: a look");
        assert!(ended(&|call| drop(call.read_if_known("/read", 2))), "{status}: a look at what may not be there");
        assert!(ended(&|call| drop(call.post("/order", &json!({}), 2))), "{status}: an order");
    }
}

#[test]
fn disconnect_keeps_a_refusing_scout_but_forgets_its_own_or_a_silent_one() {
    for (code, expected) in [("200 OK", Some(true)), ("409 Conflict", None), ("404 Not Found", Some(false))] {
        let stand = Stand::new("disconnect", false, json!({"hostId":ID}), code, json!({"error":"refused"}));
        let result = ScoutPairing::of(&stand.app).disconnect(ID);
        assert_eq!(result.ok().map(|said| said["unpaired"].clone()), expected.map(Value::Bool));
        assert_eq!(ScoutCall::of_host(&stand.app, ID).is_ok(), expected.is_none());
        assert_eq!(stand.scout.targets(), ["/api/pairing", "/api/unpair"]);
    }
    let stand = Stand::new("silent-unpair", false, json!({}), "200 OK", json!({}));
    assert_eq!(ScoutPairing::of(&stand.app).disconnect(ID).unwrap()["unpaired"], false);
    assert_eq!(stand.scout.targets(), ["/api/pairing"]);
    // Older than its last report, it lacks the marked path. It may never report again: the record is let go all the same.
    let stand = Stand::new("rolled-back-unpair", true, json!({"hostId":ID}), "404 Not Found", json!({"error":"not found"}));
    assert_eq!(ScoutPairing::of(&stand.app).disconnect(ID).unwrap()["unpaired"], false);
    assert!(ScoutCall::of_host(&stand.app, ID).is_err());
}

#[test]
fn a_new_id_at_the_same_address_has_its_own_record_and_the_latest_capability() {
    let stand = Stand::new(
        "moved",
        false,
        json!({"hostId":"Box"}),
        "200 OK",
        json!({"host":{"id":"Box","hostname":"box.local"}, "controllerUrl":"http://board", "checksHostId":true}),
    );
    let reads = crate::fleet::reports::FleetReads::of(&stand.app);
    let report = json!({"host":{"id":"Box","hostname":"box.local","name":"Display"}, "agentUrl":stand.scout.address()});
    reads.record(&report, false).unwrap();
    assert!(reads.pull(ID).is_err());
    assert!(!ScoutCall::of_host(&stand.app, "Box").unwrap().checks);
    reads.pull("Box").unwrap();
    let moved = ScoutCall::of_host(&stand.app, "Box").unwrap();
    assert!(moved.checks);
    moved.post("/go", &json!({}), 2).unwrap();
    assert!(stand.scout.asked().last().unwrap().contains("X-Caravan-Host: Box\r\n"));
    reads.record(&report, false).unwrap();
    assert!(!ScoutCall::of_host(&stand.app, "Box").unwrap().checks);
    assert!(stand.call().post("/wrong", &json!({}), 2).is_err());
    assert_eq!(stand.scout.targets(), ["/api/state", "/api/state", "/go?addressed", "/api/pairing"]);
}
