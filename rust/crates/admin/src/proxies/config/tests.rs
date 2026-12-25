//! The proxy document's checks, and its changes made at once by many writers.

use super::*;
use crate::cloud::consumers::ConsumerDesk;
use crate::cloud::pools::PoolDesk;
use crate::fleet::engine_outputs::EngineOutputs;
use crate::fleet::reports::FleetReads;
use crate::proxies::ops::ProxyStops;
use crate::tests::{TestApp, TestFolder};
use crate::topology::server::FleetCells;
use crate::topology::watch::BoardWatch;
use crate::topology::{RouterOutputs, TopologyState};
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;
use std::time::Duration;

/// How many routers the board saves at once, and how many changes each writer below makes.
const ROUTERS: usize = 4;
const STEPS: usize = 20;

/// A client of the entry, as a hand writes it.
fn hotel() -> Value {
    json!({"id": "client-hotel", "label": "hotel", "kind": "consumer", "apiKey": "lcv1_hotel"})
}

/// A controller whose proxy document is `document`, written as a hand writes it.
fn app_with(folder: &TestFolder, document: &Value) -> Arc<App> {
    let app = TestApp::over(&folder.path, &[]);
    std::fs::create_dir_all(app.proxies.path().parent().unwrap()).unwrap();
    std::fs::write(app.proxies.path(), document.to_string()).unwrap();
    app
}

/// The proxy document and its copies, each with what it holds, and the inode the document stands on: a write replaces it.
fn look(app: &App) -> (BTreeMap<String, Vec<u8>>, u64) {
    let path = app.proxies.path();
    let files = std::fs::read_dir(path.parent().unwrap()).unwrap().flatten();
    let ours = files.filter(|file| file.file_name().to_string_lossy().starts_with("agent-proxies.json"));
    let held = ours.map(|file| (file.file_name().to_string_lossy().into_owned(), std::fs::read(file.path()).unwrap()));
    (held.collect(), std::fs::metadata(path).unwrap().ino())
}

fn router<'doc>(payload: &'doc Value, id: &str) -> &'doc Value {
    payload["routers"].as_array().unwrap().iter().find(|row| row["id"] == json!(id)).unwrap()
}

fn ids(rows: &Value) -> Vec<String> {
    rows.as_array().unwrap().iter().map(|row| Coerce::text(row.get("id"))).collect()
}

/// One router's graph given a node, as the board saves it: the whole list sent with the version it was read at, made again on the
/// current list when it is refused as stale.
fn add_node(config: &ProxiesConfig<'_>, at: usize, step: usize) {
    for _ in 0..10_000 {
        let reading = config.read_payload();
        let revision = ProxyRevisions::of(&reading)["routers"].clone();
        let mut routers = config.load_from(&reading).unwrap()["routers"].clone();
        let row = routers.as_array_mut().unwrap().iter_mut().find(|row| row["id"] == json!(format!("r{at}"))).unwrap();
        let node = json!({"id": format!("n{at}-{step}"), "type": "failover", "x": step, "y": at});
        row["graph"]["nodes"].as_array_mut().unwrap().push(node);
        match config.set_routers(&routers, Some(&revision)) {
            Ok(_) => return,
            Err(refusal) if StaleCopy::is(&refusal) => {}
            Err(refusal) => panic!("router r{at}, step {step}: {}", refusal.message),
        }
    }
    panic!("router r{at}, step {step}: never saved");
}

/// The pools the outputs follow at `step`: one, then two, in turn.
fn pools(step: usize) -> Value {
    let all = [json!({"id": "proton", "name": "Proton"}), json!({"id": "sierra", "name": "Sierra"})];
    Value::Array(all.into_iter().take(1 + step % 2).collect())
}

#[test]
fn changes_made_at_once_all_reach_the_file() {
    let folder = TestFolder::new("proxies-at-once");
    let routers: Vec<Value> = (0..ROUTERS).map(|at| json!({"id": format!("r{at}"), "name": format!("Router {at}")})).collect();
    let app = app_with(&folder, &json!({"routes": [hotel()], "routers": routers, "entry": {"port": 23999}}));
    let config = &ProxiesConfig::of(&app);
    std::thread::scope(|scope| {
        for at in 0..ROUTERS {
            scope.spawn(move || (0..STEPS).for_each(|step| add_node(config, at, step)));
        }
        scope.spawn(|| {
            (0..STEPS).for_each(|step| RouterOutputs::sync(&app, &FleetCells::default(), &[], Some(&pools(step))).unwrap())
        });
        for at in 0..2 {
            let (desk, stops) = (ConsumerDesk::of(&app), ProxyStops::of(&app));
            scope.spawn(move || {
                (0..STEPS).for_each(|step| drop(desk.create(Some(&json!(format!("charlie-{at}-{step}"))), "").unwrap()))
            });
            scope.spawn(move || (0..STEPS).for_each(|step| drop(stops.stop(None, &format!("stop-{at}-{step}")).unwrap())));
        }
        scope.spawn(|| {
            (0..STEPS).for_each(|step| drop(config.set_route_policy("client-hotel", &json!({"priority": step})).unwrap()))
        });
    });
    let stored = config.load().unwrap();
    for at in 0..ROUTERS {
        let row = router(&stored, &format!("r{at}"));
        let wanted: Vec<String> = (0..STEPS).map(|step| format!("n{at}-{step}")).collect();
        assert_eq!(ids(&row["graph"]["nodes"]), wanted, "router r{at} keeps every node it was saved with");
        assert_eq!(ids(&row["outputs"]), ["cb:proton", "cb:sierra"], "and the outputs of the last rewrite");
    }
    let labels: BTreeSet<String> =
        stored["routes"].as_array().unwrap().iter().map(|row| Coerce::text(row.get("label"))).collect();
    let made = (0..2).flat_map(|at| (0..STEPS).map(move |step| format!("charlie-{at}-{step}")));
    assert_eq!(
        made.filter(|name| !labels.contains(name)).collect::<Vec<_>>(),
        Vec::<String>::new(),
        "every client made is there"
    );
    let stops: BTreeSet<String> = ids(&stored["stopRequests"]).into_iter().collect();
    let asked = (0..2).flat_map(|at| (0..STEPS).map(move |step| format!("stop-{at}-{step}")));
    assert_eq!(asked.filter(|id| !stops.contains(id)).collect::<Vec<_>>(), Vec::<String>::new(), "every stop asked is there");
    let hotel = stored["routes"].as_array().unwrap().iter().find(|row| row["id"] == json!("client-hotel")).unwrap();
    assert_eq!(hotel["priority"], json!(STEPS - 1), "the client's own setting is its last one");
}

#[test]
fn the_outputs_are_not_rewritten_out_of_pools_nobody_has_read() {
    let folder = TestFolder::new("proxies-pools-unread");
    let port = json!({"id": "r0", "rules": {"default": "cb:proton"}});
    let app = app_with(&folder, &json!({"routes": [hotel()], "routers": [port], "entry": {"port": 23999}}));
    let row = json!({"id": "s1", "kind": "account", "accountId": "key", "model": "m1"});
    let listed = json!({"pools": [{"id": "proton", "name": "Proton", "steps": [row]}]}).to_string();
    let pools = app.paths.cloud_providers_file.clone();
    std::fs::create_dir_all(pools.parent().unwrap()).unwrap();
    std::fs::write(&pools, &listed).unwrap();
    RouterOutputs::follow(&app);
    let before = look(&app);
    // The caravan starts again over a pools' file that does not read.
    std::fs::write(&pools, listed.replacen('{', "{,", 1)).unwrap();
    let app = TestApp::over(&folder.path, &[]);
    RouterOutputs::follow(&app);
    assert!(look(&app) == before, "the clients' file is not written: its routers hold the pools they held");
    let shown = TopologyState::of(&app).state(false).unwrap();
    assert_eq!(ids(&router(&shown, "r0")["outputs"]), ["cb:proton"], "and the board shows them as they are stored");
    std::fs::write(&pools, r#"{"pools": []}"#).unwrap();
    RouterOutputs::follow(&app);
    let stored = ProxiesConfig::of(&app).load().unwrap();
    assert_eq!(ids(&router(&stored, "r0")["outputs"]), [""; 0], "negative: a file that reads, and holds no pool, takes them off");
}

/// The one machine reports its one model, of no group; the write this starts is over.
fn machine_says(app: &App, state: &str) {
    let model = json!({"id": "m1", "caravan": {"state": state, "copies": []}});
    let report = json!({"host": {"id": "box", "name": "Box"}, "agentUrl": "http://127.0.0.1:8092", "llamaNodes": [], "entryModels": [model]});
    FleetReads::of(app).record(&report, false).unwrap();
    assert!(app.cells_follow.idle(Duration::from_secs(10)), "the report's own write ends");
}

/// The outputs of the router in the file on the disk, each by its id; the machine's model says whether the proxy refuses its requests as those of a model
/// that stands still.
fn filed(app: &App) -> Vec<String> {
    let file: Value = serde_json::from_slice(&std::fs::read(app.proxies.path()).unwrap()).unwrap();
    let outputs = router(&file, "r0")["outputs"].as_array().unwrap().clone();
    let said = |row: &Value| if row["stopped"] == json!(true) { "stopped".to_string() } else { "runs".to_string() };
    outputs.iter().map(|row| if row["upstreamType"] == "machine" { said(row) } else { Coerce::text(row.get("id")) }).collect()
}

/// The experiment on !1279: a model started while the clients' file did not read was refused after the file was repaired, for as long as nobody opened the
/// board. Nobody opens it here, and no report comes after the repair.
#[test]
fn a_model_started_while_the_clients_file_does_not_read_is_in_it_once_it_reads() {
    let folder = TestFolder::new("proxies-started-unread");
    let app = app_with(&folder, &json!({"routes": [hotel()], "routers": [{"id": "r0"}], "entry": {"port": 23999}}));
    machine_says(&app, "stopped");
    assert_eq!(filed(&app), ["stopped"]);
    let (whole, broken) = (std::fs::read(app.proxies.path()).unwrap(), br#"{"routes": [],}"#);
    std::fs::write(app.proxies.path(), broken).unwrap();
    machine_says(&app, "running");
    RouterOutputs::make_good(&app);
    assert_eq!(std::fs::read(app.proxies.path()).unwrap(), broken, "nobody writes over a file that does not read");
    std::fs::write(app.proxies.path(), whole).unwrap();
    RouterOutputs::make_good(&app);
    assert_eq!(filed(&app), ["runs"]);
}

/// The same with the pools' file broken at the start. The clients' file reads, so the model is in it at once, beside the pools its router held; and those
/// of the repaired file come by themselves too.
#[test]
fn a_model_started_while_nobody_has_read_the_pools_is_in_the_clients_file_at_once() {
    let folder = TestFolder::new("proxies-started-no-pools");
    let held = ProxiesConfig::pool_output(&json!({"id": "proton", "name": "proton"}));
    let port = json!({"id": "r0", "outputs": [held], "rules": {"default": "cb:proton"}});
    let app = app_with(&folder, &json!({"routes": [hotel()], "routers": [port], "entry": {"port": 23999}}));
    let pools = app.paths.cloud_providers_file.clone();
    let put = |id: &str| std::fs::write(&pools, json!({"pools": [{"id": id, "name": id, "steps": []}]}).to_string()).unwrap();
    std::fs::create_dir_all(pools.parent().unwrap()).unwrap();
    put("proton");
    machine_says(&app, "stopped");
    assert_eq!(filed(&app), ["stopped", "cb:proton"]);
    app.admin.save().unwrap();
    std::fs::write(&pools, r#"{"pools": [],}"#).unwrap();
    let app = TestApp::over(&folder.path, &[]);
    machine_says(&app, "running");
    assert_eq!(filed(&app), ["runs", "cb:proton"], "the pool stays, though nobody knows of it");
    let stored = ProxiesConfig::of(&app).load().unwrap();
    assert_eq!(router(&stored, "r0")["rules"]["default"], "cb:proton", "and the router's requests go to it as before");
    RouterOutputs::make_good(&app);
    put("sierra");
    RouterOutputs::make_good(&app);
    assert_eq!(filed(&app), ["runs", "cb:sierra"], "the pools of the repaired file");
}

/// An engine beside the builds moved to another port. Its report says so and no build of the machine changed, so the tick of an open board alone wrote the
/// port into the file: whether somebody looked at the board decided where the requests went.
#[test]
fn an_engine_s_new_port_is_in_the_clients_file_with_no_board_open() {
    let folder = TestFolder::new("proxies-engine-port");
    let app = app_with(&folder, &json!({"routers": [{"id": "r0"}]}));
    let ticks = || {
        app.admin.save_if_touched();
        BoardWatch::pass(&app);
    };
    let says = |port: u16| {
        let engine = json!({"kind": "ollama", "label": "Ollama", "state": "ok", "port": port, "models": [{"name": "m1"}]});
        let host = json!({"id": "box", "name": "Box", "ip": "10.0.0.5"});
        let report = json!({"host": host, "agentUrl": "http://10.0.0.5:8092", "llamaNodes": [], "engines": [engine]});
        FleetReads::of(&app).record(&report, false).unwrap();
        assert!(app.cells_follow.idle(Duration::from_secs(10)), "the report's own write ends");
        ticks();
    };
    says(11434);
    let (host, kind, model) = (json!("box"), json!("ollama"), json!("m1"));
    let hosts = FleetReads::of(&app).hosts();
    EngineOutputs::of(&app).set(&hosts, Some(&host), Some(&kind), Some(&model), true).unwrap();
    ticks();
    let port = || {
        let file: Value = serde_json::from_slice(&std::fs::read(app.proxies.path()).unwrap()).unwrap();
        router(&file, "r0")["outputs"][0]["upstreamPort"].clone()
    };
    assert_eq!(port(), 11434);
    says(11435);
    assert_eq!(port(), 11435, "with no board open");
    let before = look(&app);
    says(11435);
    assert!(look(&app) == before, "negative: the same report again writes nothing");
}

#[test]
fn writers_that_change_nothing_write_no_byte_and_keep_no_copy() {
    let folder = TestFolder::new("proxies-nothing-to-write");
    let graph = json!({"nodes": [{"id": "n1", "type": "failover"}]});
    let app =
        app_with(&folder, &json!({"routes": [hotel()], "routers": [{"id": "r0", "graph": graph}], "entry": {"port": 23999}}));
    let config = ProxiesConfig::of(&app);
    // The file as the controller writes it, its outputs in line with the board.
    config.set_policy(&json!({})).unwrap();
    RouterOutputs::sync(&app, &FleetCells::default(), &[], Some(&pools(0))).unwrap();
    let before = look(&app);
    RouterOutputs::sync(&app, &FleetCells::default(), &[], Some(&pools(0))).unwrap();
    let reading = config.read_payload();
    config.set_routers(&config.load_from(&reading).unwrap()["routers"], ProxyRevisions::of(&reading).get("routers")).unwrap();
    config.set_policy(&json!({})).unwrap();
    config.set_route_policy("client-hotel", &json!({})).unwrap();
    config.change(|_| Ok(())).unwrap();
    let after = look(&app);
    assert_eq!(after.1, before.1, "the file is not replaced");
    assert!(after.0 == before.0, "no byte written and no copy kept: {:?}", after.0.keys().collect::<Vec<_>>());
    config.set_route_policy("client-hotel", &json!({"label": "hotel two"})).unwrap();
    let renamed = look(&app);
    assert_ne!(renamed.1, before.1, "negative: a client renamed is written");
    assert!(
        renamed.0.keys().any(|name| name.contains(".bak-graph-")),
        "negative: and the file with a graph is kept beside it first"
    );
}

#[test]
fn a_watched_board_s_tick_on_a_fleet_with_no_outputs_writes_nothing() {
    let folder = TestFolder::new("proxies-no-outputs");
    let app = app_with(&folder, &json!({"routers": [{"id": "r0", "graph": {"nodes": [{"id": "n1", "type": "failover"}]}}]}));
    let config = ProxiesConfig::of(&app);
    config.set_policy(&json!({})).unwrap();
    let stored = config.read_payload();
    assert_eq!(
        (router(&stored, "r0")["outputs"].clone(), router(&stored, "r0")["rules"]["default"].clone()),
        (json!([]), json!("")),
        "a router with nothing to call is stored with no output and falls to none: none is made up for it (issue #114)"
    );
    app.board_watch.seen(app.now());
    let before = look(&app);
    (0..3).for_each(|_| BoardWatch::pass(&app));
    let after = look(&app);
    assert_eq!(after.1, before.1, "three ticks of a watched board do not replace the file");
    assert!(after.0 == before.0, "no byte written and no copy kept: {:?}", after.0.keys().collect::<Vec<_>>());
    let pool = PoolDesk::of(&app).create(Some(&json!("Proton")), None, None, None, None).unwrap();
    BoardWatch::pass(&app);
    let output = format!("cb:{}", Coerce::text(pool.get("id")));
    assert_eq!(
        ids(&router(&config.read_payload(), "r0")["outputs"]),
        [output],
        "negative: a pool that appears is written by the next tick"
    );
}

#[test]
fn a_version_is_of_the_stored_list() {
    let one = ProxyRevisions::of(&json!({"routes": [{"b": 1, "a": "ю"}], "routers": null}));
    let same = ProxyRevisions::of(&json!({"routes": [{"a": "ю", "b": 1}]}));
    assert_eq!(one, same);
    assert_ne!(one, ProxyRevisions::of(&json!({"routes": []})));
    assert_eq!(one.get("routes").unwrap().as_str().unwrap().len(), 16);
}

#[test]
fn cables_of_a_port_nobody_has_go() {
    let inputs = PortInputs::new(&[json!({"id": "client-1", "routerId": "r"})]);
    let router = json!({"graph": {"edges": [{"from": "in:client-1", "to": "out:x"}, {"from": "in:client-2", "to": "out:x"}, {"from": "rule:a", "to": "out:x"}], "inputs": {"client-1": {}, "client-2": {}}}});
    let cut = inputs.forget_absent(&router);
    assert_eq!(cut.get("graph").unwrap().get("edges").unwrap().as_array().unwrap().len(), 2);
    assert_eq!(cut.get("graph").unwrap().get("inputs"), Some(&json!({"client-1": {}})));
    assert_eq!(inputs.of_router("r"), ["client-1"]);
}

#[test]
fn keys_the_entry_cannot_tell_apart_are_refused() {
    let words = KeyAudit::enforce(&[json!({"apiKey": "abcdef", "label": "b"}), json!({"apiKey": "abcdef", "label": "a"})])
        .unwrap_err()
        .message;
    assert_eq!(words, "clients a, b share one key (…cdef) — the entry could not tell them apart; give each its own");
    assert_eq!(
        KeyAudit::enforce(&[json!({"label": "c"})]).unwrap_err().message,
        "client c has no key — it would have no way in; give it a key first"
    );
    assert!(KeyAudit::enforce(&[json!({"apiKey": "k", "label": "a"})]).is_ok());
}
