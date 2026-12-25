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

    fn other(why: AppError) {
        assert_eq!(why.status, 502);
        assert_eq!(why.answer()["key"], "driverOtherMachine");
        assert_eq!(why.answer()["params"], json!({"host":"Studio","other":"Lab"}));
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

#[test]
fn every_way_of_asking_hears_the_other_machine_by_its_board_name_without_a_probe() {
    let stand = Stand::new("other-here", true, json!({}), "421 Misdirected Request", json!({"scoutHostId":"other"}));
    let call = stand.call();
    for post in [ScoutCall::post, ScoutCall::post_keyed, ScoutCall::post_as_said, ScoutCall::post_or_silent] {
        Stand::other(post(&call, "/order", &json!({}), 30).unwrap_err());
    }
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
    let warnings = &stand.app.scout_warnings;
    assert!(warnings.changed(ID, "first"));
    assert!(!warnings.changed(ID, "first"));
    assert!(warnings.changed(ID, "second"));
    assert!(!warnings.changed(ID, "second"));
    call.post("/ok", &json!({}), 2).unwrap();
    assert!(warnings.changed(ID, "second"));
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
