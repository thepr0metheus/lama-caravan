//! Panel contract through the session guard, route table and handlers on loopback (#734).
use super::*;
use crate::config::shown::viewer::ViewerSight;
use crate::routes::AllRoutes;
use crate::web::{RouteTable, server::ServedOnce};

const LIST: &str = "/api/on-demand/groups?hostId=hotel&transfers=1";
const POST: &str = "/api/on-demand/group/transfer";

struct Panel<'a> {
    app: &'a App,
    routes: RouteTable,
    admin: String,
    viewer: String,
}

impl<'a> Panel<'a> {
    fn new(m: &'a Move) -> Self {
        let app = &m.stand.app;
        let sign = |role: &str| {
            let pass = "a-long-password";
            app.auth.create_user(role, pass, role, 1).unwrap();
            let (id, _) = app.auth.verify_login(role, pass, "127.0.0.1", app.now()).unwrap();
            let token = app.auth.create_session(id, "127.0.0.1", "test", app.now_whole()).unwrap();
            format!("Cookie: caravan_session={token}\r\n")
        };
        Self { app, routes: AllRoutes::table().unwrap(), admin: sign("admin"), viewer: sign("viewer") }
    }

    #[track_caller]
    fn ask(&self, cookie: &str, target: &str, body: Option<&Value>, status: u16) -> Value {
        let method = if body.is_some() { "POST" } else { "GET" };
        let body = body.map_or_else(String::new, Value::to_string);
        let raw = format!(
            "{method} {target} HTTP/1.1\r\nHost: board\r\n{cookie}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let reply = ServedOnce::answer(self.app, &self.routes, &raw).unwrap();
        let (head, text) = reply.split_once("\r\n\r\n").unwrap();
        assert_eq!(head.split_whitespace().nth(1).unwrap().parse::<u16>().unwrap(), status, "{text}");
        serde_json::from_str(text).unwrap()
    }
    fn list(&self) -> Value {
        self.ask(&self.viewer, LIST, None, 200)
    }
    fn post(&self, body: &Value, status: u16) -> Value {
        self.ask(&self.admin, POST, Some(body), status)
    }
    /// The row as an administrator reads it.
    fn row(&self, id: &str, cell: &str) -> Value {
        Self::row_of(&self.ask(&self.admin, LIST, None, 200), id, cell)
    }
    fn row_of(groups: &Value, id: &str, cell: &str) -> Value {
        let group = groups["groups"].as_array().unwrap().iter().find(|g| g["id"] == id).unwrap();
        group["cells"].as_array().unwrap().iter().find(|c| c["cellId"] == cell).unwrap().clone()
    }
}

#[test]
fn transfer_contract() {
    let m = Move::new("http", &[SMALL], false, true);
    let p = Panel::new(&m);
    let body = m.request(A, B);
    assert_eq!(p.ask("", POST, Some(&body), 401), json!({"error":"authentication required"}));
    assert_eq!(p.ask(&p.viewer, POST, Some(&body), 403), json!({"error":"read-only account"}));
    let before = p.list();
    assert_eq!(before["transferVersion"], 1);
    let target = &before["groups"][1];
    let expected = json!({"hostId":"hotel","from":{"cards":[1],"on":true,"cellIds":[SMALL]},
        "to":{"cards":[0],"on":true,"cellIds":[]},"runningCard":1,"revision":null});
    assert_eq!(
        target["transfers"],
        json!([{"cellId":SMALL,"fromGroupId":A,"may":true,"error":null,
        "key":null,"params":null,"expected":expected}])
    );
    assert_eq!(body["expected"], expected);
    let added = target["admits"].as_array().unwrap().iter().find(|v| v["cellId"] == SMALL).unwrap();
    assert_eq!(added["key"], "onDemandJoinOtherGroup");
    let count = m.count();
    let answer = p.post(&body, 200);
    let revision = answer["revision"].as_str().unwrap();
    assert_eq!(revision.len(), 16);
    assert_eq!(
        answer,
        json!({"ok":true,"committed":true,"cellId":SMALL,"revision":revision,
        "from":{"groupId":A,"cellIds":[],"on":true},"to":{"groupId":B,"cellIds":[SMALL],"on":true},"transition":"pending"})
    );
    let again = p.post(&body, 409);
    assert_eq!(
        again,
        json!({"ok":false,"committed":false,"error":"The groups changed. Refresh the groups.",
        "key":"onDemandTransferChanged","params":{"cell":SMALL}})
    );
    let after = p.list();
    assert_eq!(after["groups"][0]["cells"], json!([]));
    let run = &after["groups"][1]["cells"][0]["run"];
    assert_eq!(*run, json!({"revision":revision,"state":"running","card":1,"error":null}));
    assert_eq!(m.count(), count + 1);
    assert!(m.scout.asked().is_empty());
}

#[test]
fn transfer_legacy_list() {
    let m = Move::new("legacy", &[SMALL], false, true);
    let p = Panel::new(&m);
    let old = p.ask(&p.viewer, "/api/on-demand/groups?hostId=hotel", None, 200);
    assert_eq!(old, m.desk().list("hotel").unwrap());
    assert_eq!(old, p.ask(&p.viewer, "/api/on-demand/groups?hostId=hotel&transfers=0", None, 200));
    let mut new = p.list();
    assert_eq!(new.as_object_mut().unwrap().remove("transferVersion"), Some(json!(1)));
    for group in new["groups"].as_array_mut().unwrap() {
        assert!(group.as_object_mut().unwrap().remove("transfers").unwrap().is_array());
        for cell in group["cells"].as_array_mut().unwrap() {
            assert!(cell.as_object_mut().unwrap().remove("run").unwrap().is_object());
        }
    }
    assert_eq!(new, old);
    assert_eq!(
        p.ask(&p.admin, "/api/on-demand/groups?transfers=1&hostId=other", None, 200),
        json!({"ok":true,"transferVersion":1,"groups":[]})
    );
    let legacy = p.ask(&p.admin, "/api/on-demand/group/add", Some(&json!({"groupId":B,"cellId":SMALL})), 409);
    assert_eq!(legacy["key"], "onDemandJoinOtherGroup");
    assert!(legacy.get("committed").is_none());
    let switched = p.ask(&p.admin, "/api/on-demand/group/switch", Some(&json!({"groupId":B,"on":false})), 200);
    assert!(switched["group"].get("transfers").is_none());
    assert_eq!(switched["group"]["on"], false);
}

#[test]
fn transfer_contract_refusals() {
    let m = Move::new("errors", &[SMALL], false, true);
    let p = Panel::new(&m);
    let body = m.request(A, B);
    let count = m.count();
    let mut wrong = body.clone();
    wrong["switchOn"] = json!(true);
    let invalid = p.post(&wrong, 400);
    assert_eq!(
        invalid,
        json!({"ok":false,"committed":false,"key":null,"params":null,
        "error":"a transfer requires cellId, fromGroupId, toGroupId and the complete expected snapshot"})
    );
    wrong = body.clone();
    wrong["fromGroupId"] = json!("gone");
    let missing = p.post(&wrong, 404);
    assert_eq!(missing, json!({"ok":false,"committed":false,"error":"no on-demand group gone","key":null,"params":null}));
    m.stand.pass(1000);
    let verdict = p.list()["groups"][1]["transfers"][0].clone();
    let denied = p.post(&body, 409);
    assert_eq!(
        verdict,
        json!({"cellId":SMALL,"fromGroupId":A,"may":false,"error":"The assembly is changing cards. Refresh the groups.",
        "key":"onDemandTransferBusy","params":{"cell":SMALL},"expected":null})
    );
    assert_eq!(
        denied,
        json!({"ok":false,"committed":false,"error":verdict["error"],"key":verdict["key"],"params":verdict["params"]})
    );
    p.app.admin.change(|doc| doc["topology"][OnDemandGroups::SECTION][B]["cards"] = json!([0, 0]));
    let corrupt = p.post(&body, 500);
    assert_eq!(corrupt["committed"], false);
    assert!(corrupt["error"].as_str().unwrap().contains("does not read"));
    assert!(p.list()["groups"][1].get("transfers").is_none());
    assert_eq!(m.count(), count);
    assert!(m.scout.asked().is_empty());
}

#[test]
fn transfer_run_is_not_membership() {
    let m = Move::new("run", &[SMALL, WIDE], false, true);
    let p = Panel::new(&m);
    let fresh = p.row(A, SMALL);
    assert_eq!(fresh["mark"], "open");
    assert_eq!(fresh["run"], json!({"revision":null,"state":"running","card":1,"error":null}));
    let answer = p.post(&m.request(A, B), 200);
    let rev = &answer["revision"];
    m.stand.hands.0.stops.lock().unwrap().push_back(Err("stop refused".into()));
    m.tick(0);
    assert_eq!(p.row(B, SMALL)["run"], json!({"revision":rev,"state":"leaving","card":1,"error":null}));
    m.tick(1);
    let leaving = p.row(B, SMALL)["run"].clone();
    assert_eq!(leaving, json!({"revision":rev,"state":"leaving","card":1,"error":"stop refused"}));
    assert_eq!(p.row(B, WIDE)["run"], json!({"revision":null,"state":"running","card":0,"error":null}));
    m.stand.pass(30);
    cards::report(&m.stand, &[SMALL, WIDE], 10.);
    m.tick(0);
    let after = p.row(B, SMALL)["run"].clone();
    assert_eq!(after, json!({"revision":rev,"state":"unknown","card":null,"error":null}));
}

#[test]
fn transfer_run_after_stop_and_start() {
    let m = Move::new("start", &[SMALL], false, true);
    m.found(); // The process ready below (PID 7) is a new run, distinct from the stopped PID 71.
    let p = Panel::new(&m);
    let answer = p.post(&m.request(A, B), 200);
    let rev = &answer["revision"];
    m.tick(0);
    m.tick(1);
    let starting = p.row(B, SMALL)["run"].clone();
    assert_eq!(starting, json!({"revision":rev,"state":"starting","card":null,"error":null}));
    m.stand.pass(3);
    cards::report(&m.stand, &[], 10.);
    m.stand.hands.0.starts.lock().unwrap().push_back(Err("start refused".into()));
    m.tick(0);
    let failed = p.row(B, SMALL)["run"].clone();
    assert_eq!(failed, json!({"revision":rev,"state":"failed","card":null,"error":"start refused"}));
    let seen = Panel::row_of(&p.list(), B, SMALL)["run"].clone();
    assert_eq!(
        seen,
        json!({"revision":rev,"state":"failed","card":null,"error":ViewerSight::MARK}),
        "a viewer is told that it failed"
    );
    m.stand.pass(1);
    cards::report(&m.stand, &[SMALL], 10.);
    p.app.admin.change(|doc| doc["topology"]["hosts"]["hotel"]["llamaNodes"][0]["ready"] = json!({"at":1005}));
    assert_eq!(p.row(B, SMALL)["run"], json!({"revision":rev,"state":"ready","card":0,"error":null}));
}

#[test]
fn transfer_run_unknown_stopped_and_pair() {
    let m = Move::new("detail", &[], false, true);
    let p = Panel::new(&m);
    assert_eq!(p.row(A, SMALL)["run"], json!({"revision":null,"state":"stopped","card":null,"error":null}));
    for nodes in [Value::Null, json!([{}]), json!([{"id":SMALL}]), json!([{"id":SMALL,"running":false,"phase":"unknown"}])] {
        p.app.admin.change(|doc| doc["topology"]["hosts"]["hotel"]["llamaNodes"] = nodes);
        assert_eq!(p.row(A, SMALL)["run"]["state"], "unknown");
    }
    p.app.admin.change(|doc| {
        let topo = &mut doc["topology"];
        topo[OnDemandGroups::SECTION].as_object_mut().unwrap().remove(B);
        topo[OnDemandGroups::SECTION][A]["cards"] = json!([1, 0]);
        topo["serverSlots"][SMALL]["config"]["DEVICE"] = json!("CUDA0,CUDA1");
        topo["hosts"]["hotel"]["llamaNodes"] = json!([{"id":SMALL,"running":true,"phase":"running","ready":{}}]);
    });
    assert_eq!(p.row(A, SMALL)["run"], json!({"revision":null,"state":"ready","card":0,"error":null}));
    for seen in [Value::Null, json!(1), json!(1001)] {
        p.app.admin.change(|doc| doc["topology"]["hosts"]["hotel"]["lastSeen"] = seen);
        assert_eq!(p.row(A, SMALL)["run"], json!({"revision":null,"state":"unknown","card":null,"error":null}));
    }
}

#[test]
fn transfer_contract_save_error() {
    let m = Move::new("write", &[SMALL], false, true);
    let p = Panel::new(&m);
    let body = m.request(A, B);
    let before = p.list();
    let count = m.count();
    m.block_write();
    let rejected = p.post(&body, 500);
    assert_eq!(
        rejected,
        json!({"ok":false,"committed":false,"key":"onDemandTransferSave","params":{"cell":SMALL},
        "error":"Could not save the groups. No transfer was made."})
    );
    assert_eq!(p.list(), before);
    assert_eq!(m.count(), count);
    assert!(m.scout.asked().is_empty());
}

#[test]
fn transfer_run_uses_reported_device_and_reset() {
    let m = Move::new("card", &[SMALL], false, true);
    let p = Panel::new(&m);
    m.found();
    p.app.admin.change(|doc| doc["topology"]["hosts"]["hotel"]["computeApps"][0]["gpuUuid"] = json!("GPU-0"));
    assert_eq!(p.row(A, SMALL)["run"]["card"], 0);
    assert_eq!(p.list()["groups"][1]["transfers"][0]["may"], false);
    p.app.admin.change(|doc| {
        let host = &mut doc["topology"]["hosts"]["hotel"];
        host["computeApps"] = json!([]);
        host["llamaNodes"] = json!([{"id":SMALL,"phase":"error","running":false,"lastError":"old start"}]);
    });
    assert_eq!(p.row(A, SMALL)["run"], json!({"revision":null,"state":"failed","card":null,"error":"old start"}));
    let saved = p.post(&m.request(A, B), 200);
    assert_eq!(saved["transition"], "none");
    let revision = &saved["revision"];
    assert_eq!(p.row(B, SMALL)["run"], json!({"revision":revision,"state":"stopped","card":null,"error":null}));
    p.app.admin.change(|doc| {
        let topo = &mut doc["topology"];
        topo["serverSlots"][SMALL]["runs"] = json!({"state":"stopped","stoppedAt":1001});
        topo["hosts"]["hotel"]["llamaNodes"][0]["lastError"] = json!("new start");
        topo["hosts"]["hotel"]["lastSeen"] = json!(1001);
    });
    m.stand.pass(1);
    assert_eq!(p.row(B, SMALL)["run"], json!({"revision":revision,"state":"failed","card":null,"error":"new start"}));
}

#[test]
fn transfer_contract_off_and_lost_reply() {
    let m = Move::new("off-reply", &[SMALL], true, false);
    let p = Panel::new(&m);
    let body = m.request(A, B);
    let saved = p.post(&body, 200);
    assert_eq!(saved["transition"], "stopping");
    assert_eq!(saved["to"]["on"], false);
    drop(saved);
    let recovered = p.list();
    let destination = &recovered["groups"][0];
    assert_eq!(destination["id"], B);
    assert_eq!(destination["on"], false);
    assert_eq!(destination["cells"][0]["cellId"], SMALL);
    assert_eq!(destination["cells"][0]["run"]["card"], 1);
    assert!(destination["cells"][0]["run"]["revision"].is_string());
    assert_eq!(recovered["groups"][1]["cells"], json!([]));
    assert!(m.scout.asked().is_empty());
    m.tick(0);
    m.tick(1);
    assert_eq!(p.row(B, SMALL)["run"]["state"], "unknown");
    m.stand.pass(1);
    cards::report(&m.stand, &[], 10.);
    assert_eq!(p.row(B, SMALL)["run"]["state"], "stopped");
    assert_eq!(m.stand.hands.done(), [format!("stop {SMALL}")]);
}

#[test]
fn transfer_reads_one_report_age_for_both_groups() {
    let m = Move::new("report-age", &[SMALL], false, true);
    let ttl = m.stand.app.paths.host_report_ttl;
    m.stand.pass(ttl as u64 - 1);
    m.stand.clock.each_look_takes(1);
    let groups = m.desk().list_with_transfers("hotel").unwrap()["groups"].clone();
    assert_eq!(groups[0]["cells"][0]["run"]["state"], "running");
    assert_eq!(groups[1]["transfers"][0]["may"], true);
    let later = m.desk().list_with_transfers("hotel").unwrap();
    assert_eq!(later["groups"][0]["cells"][0]["run"]["state"], "unknown");
    assert_eq!(later["groups"][1]["transfers"][0]["may"], false);
}
