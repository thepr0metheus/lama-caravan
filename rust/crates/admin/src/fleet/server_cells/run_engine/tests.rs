//! What a run goes on, kept from its first report, while its build is put on another engine ID under it (#760): the record itself, what the
//! run measured, the mark of its model, and the address its health is asked at.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

#[path = "tests/line/tests.rs"]
mod line;
#[path = "tests/loaded/tests.rs"]
mod loaded;
#[path = "tests/raised/tests.rs"]
mod raised;

use super::*;
use crate::fleet::cell_talk::CellTalk;
use crate::fleet::reports::FleetReads;
use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
use crate::topology::server::TopologyServer;
use std::sync::Arc;

const CELL: &str = "c0a1b2c3d";
const OLD: &str = "r-00000000000000a1";
const NEW: &str = "r-00000000000000a2";

/// One stopped build of an engine outside the program's code, on engine ID E1 (0.8.0). E2 is 0.10.0. Each says at its own address that it is ready.
fn fleet(name: &str) -> (TestFolder, Arc<App>, Arc<HandClock>) {
    let folder = TestFolder::new(name);
    let clock = HandClock::at(1_000);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    let row = |number: &str, key: &str, version: &str, health: &str, place: i64| {
        json!({"number": number, "rowId": key, "name": null, "engine": "sierra", "version": {"kind": "exact", "value": version},
               "place": place, "launch": {"command": "{home}/serve --host {host} --port {port} --model {model}", "health": health}})
    };
    app.admin.saving(|doc| {
        let rows = json!([row("E1", OLD, "0.8.0", "/old", 1), row("E2", NEW, "0.10.0", "/new", 2)]);
        doc.insert("engineIds".to_string(), json!({"next": 3, "ids": rows}));
        let config = json!({"RUNNER": "sierra", "MODEL_FILE": "Org/M-GGUF/Q4/m.gguf"});
        Topology::of(doc).put_slot(CELL, json!({"id": CELL, "hostId": "box", "engineId": "E1", "config": config}));
    });
    (folder, app, clock)
}

fn put_on(app: &App, number: &str) {
    app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot(CELL).unwrap(), "engineId", json!(number)));
}

fn slot(app: &App) -> Value {
    app.admin.change(|doc| Topology::of(doc).slot(CELL))
}

/// Whether the run of the build waits for a restart, by the document `doc`.
fn waits_in(app: &App, doc: &Document) -> Option<bool> {
    RunEngine::restart_pending(doc, &AssemblyFields::read(&app.runners).unwrap(), &doc["topology"]["serverSlots"][CELL])
}

fn waits(app: &App) -> Option<bool> {
    app.admin.read(|doc| waits_in(app, doc))
}

/// What its last run began on, by its engine and version: the prints of its settings beside them (`WEIGHS`, `RunLine`) are read by what they are kept for.
fn began(app: &App) -> Value {
    let mut run = slot(app)["runsOn"].clone();
    assert!(Coerce::take(&mut run, "weighs").is_some_and(|print| print.is_string()), "{run}");
    assert!(Coerce::take(&mut run, "line").is_some(), "{run}");
    run
}

/// The build's window from now on: with another one it takes another memory.
fn window(app: &App, size: &str) {
    app.admin.saving(|doc| Coerce::put(&mut Topology::of(doc).find_slot(CELL).unwrap()["config"], "CTX_SIZE", json!(size)));
}

/// A report of machine `box` that names the build as `said`, or does not name it.
fn heard(app: &App, said: Option<Value>) {
    heard_from(app, "box", said);
}

/// The same of machine `host`.
fn heard_from(app: &App, host: &str, said: Option<Value>) {
    let nodes: Vec<Value> = said
        .into_iter()
        .map(|mut node| {
            Coerce::put(&mut node, "id", json!(CELL));
            node
        })
        .collect();
    FleetReads::of(app).record(&json!({"host": {"id": host, "name": host}, "llamaNodes": nodes}), false).unwrap();
}

fn up(pid: i64) -> Option<Value> {
    Some(json!({"running": true, "phase": "running", "pid": pid}))
}

fn fell(at: &str) -> Option<Value> {
    Some(
        json!({"running": false, "phase": "error", "lastError": "exit code 3", "crash": {"count": 1, "at": at, "reason": "exit code 3"}}),
    )
}

/// The run of process `pid` got ready `at`, and what it held.
fn measured(pid: i64, at: i64) -> Option<Value> {
    let mut node = up(pid).unwrap();
    Coerce::put(
        &mut node,
        "ready",
        json!({"at": at, "healthSeconds": 4.0, "vramMiB": [{"card": 0, "mib": 9_000}], "ramMiB": 100}),
    );
    Coerce::put(&mut node, "peak", json!({"ramMiB": 120, "ramAt": at, "vramMiB": [{"card": 0, "mib": 9_100, "at": at}]}));
    Some(node)
}

/// Whether its last measurement and its peak are those of the build as it stands.
fn states(app: &App) -> (Value, Value) {
    let (fields, slot) = (AssemblyFields::read(&app.runners).unwrap(), slot(app));
    (RunMeasure::of(&fields, &slot)["state"].clone(), PeakKeep::of(&fields, &slot)["state"].clone())
}

/// The marks of its model.
fn marks(app: &App) -> Value {
    app.admin.read(|doc| doc["topology"]["modelEngineIds"]["Org"].clone())
}

#[test]
fn a_run_keeps_the_engine_id_it_began_on_when_its_build_is_put_on_another() {
    let (_folder, app, clock) = fleet("run-engine-kept");
    let on = |number: &str, key: &str, version: &str, at: i64| json!({"number": number, "rowId": key, "engine": "sierra", "version": version, "at": at});
    assert_eq!(slot(&app).get("runsOn"), None, "no run of it was heard");
    heard(&app, Some(json!({"running": false, "phase": "stopped"})));
    heard_from(&app, "far", up(7));
    assert_eq!(slot(&app).get("runsOn"), None, "negative: it stands stopped, and another machine's run is none of it");
    heard(&app, up(41));
    assert_eq!(began(&app), on("E1", OLD, "0.8.0", 1_000));
    put_on(&app, "E2");
    clock.pass(5);
    heard(&app, up(41));
    assert_eq!(began(&app), on("E1", OLD, "0.8.0", 1_000), "the same process goes on from the version it began on");
    clock.pass(5);
    heard(&app, up(42));
    assert_eq!(began(&app), on("E2", NEW, "0.10.0", 1_010), "another process between two reports is another start");
    clock.pass(5);
    heard(&app, None);
    assert_eq!(slot(&app)["runsOn"]["number"], "E2", "a stop leaves the word on the last run");
    put_on(&app, "E1");
    heard(&app, Some(json!({"running": false, "phase": "downloading"})));
    put_on(&app, "E2");
    clock.pass(5);
    heard(&app, up(43));
    assert_eq!(began(&app), on("E1", OLD, "0.8.0", 1_015), "a start on its way that got its process is one start");
}

/// A document of another day comes in the place of this one (#772, #787): what was heard of the run goes with its build, while that is on the same machine. What
/// that document says of the machine's cells that are no build of its stays.
#[test]
fn a_run_goes_over_into_the_document_of_another_day_as_it_was_heard() {
    const OTHER: &str = "c9a1b2c3d";
    let (_folder, app, _clock) = fleet("run-engine-another-day");
    let all = || app.admin.read(Document::clone);
    let run = |doc: &Document| {
        let (slot, record) = (&doc["topology"]["serverSlots"][CELL], &doc["topology"]["hosts"]["box"]);
        let pid = |cell: &str| AssemblyRuns::node(record, cell).map(|node| node["pid"].clone());
        (slot["runsOn"]["version"].clone(), slot["lastRun"]["at"].clone(), pid(CELL), pid(OTHER))
    };
    put_on(&app, "E2");
    heard(&app, None);
    let mut day = all();
    day["topology"]["hosts"]["box"]["llamaNodes"] = json!([{"id": OTHER, "running": true, "pid": 9}]);
    put_on(&app, "E1");
    heard(&app, measured(41, 95));
    let now = all();
    let (nobody, owed) = (BTreeSet::new(), BTreeSet::from([("box".to_string(), CELL.to_string())]));
    let mut brought = day.clone();
    RunEngine::stay(&mut brought, &now, &nobody);
    assert_eq!(waits_in(&app, &brought), Some(true));
    assert_eq!(run(&brought), (json!("0.8.0"), json!(95), Some(json!(41)), Some(json!(9))));
    assert_eq!(brought["topology"]["serverSlots"][CELL]["engineId"], "E2", "the build itself is the file's");
    for (restarts, measured) in [(&nobody, json!(95)), (&owed, Value::Null)] {
        let mut stands = now.clone();
        RunEngine::stay(&mut stands, &day, restarts);
        assert_eq!(waits_in(&app, &stands), None);
        let why = "one that ran on that day and stands now: it took that with those settings, unless the caravan owes it a start";
        assert_eq!(run(&stands), (Value::Null, measured, None, None), "{why}, {restarts:?}");
    }
    let mut elsewhere = day.clone();
    elsewhere["topology"]["serverSlots"][CELL]["hostId"] = json!("far");
    let mut deleted = day.clone();
    deleted["topology"]["serverSlots"].as_object_mut().unwrap().shift_remove(CELL);
    for doc in [elsewhere, deleted] {
        let mut brought = doc.clone();
        RunEngine::stay(&mut brought, &now, &owed);
        assert_eq!(brought, doc, "negative: the document has no such build on that machine");
    }
}

/// The first report after this caravan came in the place of one that kept no such word: a run that goes on is taken on the engine ID its build is on.
#[test]
fn a_run_from_before_this_was_kept_is_taken_on_the_engine_id_of_its_build() {
    let (_folder, app, _clock) = fleet("run-engine-before");
    heard(&app, up(41));
    app.admin.saving(|doc| Coerce::take(Topology::of(doc).find_slot(CELL).unwrap(), "runsOn"));
    heard(&app, up(41));
    assert_eq!(slot(&app)["runsOn"]["number"], "E1");
}

#[test]
fn a_start_that_failed_is_kept_with_the_engine_id_it_was_made_on() {
    let (_folder, app, _clock) = fleet("run-engine-failed");
    let number = || slot(&app)["runsOn"]["number"].clone();
    heard(&app, up(41));
    put_on(&app, "E2");
    heard(&app, fell("t1"));
    assert_eq!(number(), "E1", "the run that was up ended: it is the old version that fell");
    heard(&app, up(42));
    assert_eq!(number(), "E2", "started again after the fall");
    put_on(&app, "E1");
    heard(&app, None);
    heard(&app, fell("t2"));
    assert_eq!(number(), "E1", "a start that failed between two reports");
    put_on(&app, "E2");
    heard(&app, fell("t2"));
    assert_eq!(number(), "E1", "negative: the same fall said again is no other start");
    heard(&app, fell("t3"));
    assert_eq!(number(), "E2", "it fell anew: another start failed");
}

#[test]
fn what_a_run_measured_and_the_mark_of_its_model_go_by_the_engine_id_it_began_on() {
    let (_folder, app, _clock) = fleet("run-engine-measured");
    let marks = || marks(&app);
    let said = |app: &App| (slot(app)["lastRun"]["engine"].clone(), slot(app)["peak"]["engine"].clone(), states(app));
    heard(&app, up(41));
    put_on(&app, "E2");
    heard(&app, measured(41, 1_040));
    assert_eq!(said(&app), (json!("E1"), json!("E1"), (json!("stale"), json!("stale"))), "0.8.0 was measured, not 0.10.0");
    assert_eq!(slot(&app)["lastRun"]["began"], json!({"engine": "sierra", "version": "0.8.0"}));
    assert_eq!(marks()["E1"]["source"], "auto", "the model works on the version it ran on");
    assert_eq!(marks().get("E2"), None, "negative: nobody saw it work on the new one");
    heard(&app, measured(42, 1_090));
    assert_eq!(
        said(&app),
        (json!("E2"), json!("E2"), (json!("measured"), json!("measured"))),
        "the next start is the new version's"
    );
    assert_eq!(slot(&app)["lastRun"]["began"], json!({"engine": "sierra", "version": "0.10.0"}));
    assert_eq!(marks()["E2"]["source"], "auto");
}

#[test]
fn a_run_whose_engine_id_is_gone_marks_its_model_for_none() {
    let (_folder, app, _clock) = fleet("run-engine-gone");
    heard(&app, up(41));
    put_on(&app, "E2");
    app.admin.saving(|doc| EngineIds::remove(doc, &app.runners, &json!({"number": "E1"})).unwrap());
    heard(&app, measured(41, 1_040));
    assert_eq!(marks(&app), Value::Null, "it got ready on 0.8.0, and nobody saw it work on 0.10.0");
    assert_eq!(states(&app), (json!("stale"), json!("stale")), "nor is it what 0.10.0 takes");
}

/// A build with no engine ID is read on its engine's first one, and its run is still a run on none: its measurement stays its own.
#[test]
fn a_run_of_a_build_on_no_engine_id_is_kept_under_none() {
    let (_folder, app, _clock) = fleet("run-engine-none");
    app.admin.saving(|doc| Coerce::take(Topology::of(doc).find_slot(CELL).unwrap(), "engineId"));
    heard(&app, measured(41, 1_040));
    let kept = slot(&app)["runsOn"].clone();
    assert_eq!((kept["number"].clone(), kept["version"].clone()), (Value::Null, json!("0.8.0")), "{kept}");
    assert_eq!(states(&app), (json!("measured"), json!("measured")));
}

/// A freed number is given to the next engine ID (#708): a build that ran on the row before and is put on the new one was measured on the first.
#[test]
fn a_run_on_a_row_before_is_not_measured_for_the_row_its_number_went_to() {
    let (_folder, app, clock) = fleet("run-engine-number-again");
    heard(&app, measured(41, 1_040));
    assert_eq!(states(&app), (json!("measured"), json!("measured")), "on E1, 0.8.0");
    put_on(&app, "E2");
    let asked = json!({"engine": "sierra", "version": {"kind": "exact", "value": "0.12.0"}, "launch": {"command": "{home}/serve --model {model}", "health": "/newest"}});
    let given = app.admin.saving(|doc| {
        EngineIds::remove(doc, &app.runners, &json!({"number": "E1"})).unwrap();
        EngineIds::put(doc, &app.runners, &asked).unwrap()["engineId"]["number"].clone()
    });
    assert_eq!(given, "E1", "the condition of this pin: the number goes to 0.12.0");
    put_on(&app, "E1");
    assert_eq!(waits(&app), Some(true), "another row got E1");
    assert_eq!(states(&app), (json!("stale"), json!("stale")), "0.8.0 was measured, not 0.12.0");
    assert_eq!(RunMeasure::proved(&slot(&app)), Some(("sierra", "0.8.0")), "and is what the build is known to start on");
    clock.pass(5);
    heard(&app, measured(41, 1_040));
    assert_eq!(states(&app), (json!("stale"), json!("stale")), "nor by the next word of the same run");
    heard(&app, measured(42, 1_090));
    assert_eq!(states(&app), (json!("measured"), json!("measured")), "its first run on 0.12.0 is");

    // The number went to the new row while the run was loading: what it takes is measured after that, and is still what 0.8.0 took.
    let (_folder, app, _clock) = fleet("run-engine-number-while-loading");
    heard(&app, up(41));
    put_on(&app, "E2");
    app.admin.saving(|doc| {
        EngineIds::remove(doc, &app.runners, &json!({"number": "E1"})).unwrap();
        EngineIds::put(doc, &app.runners, &asked).unwrap();
    });
    put_on(&app, "E1");
    heard(&app, measured(41, 1_040));
    assert_eq!(states(&app), (json!("stale"), json!("stale")));
}

/// Attention point 1 of #760: the run answers where the version it began on says that it is ready, whatever the build is saved on now.
#[test]
fn a_run_is_asked_for_its_health_where_the_version_it_began_on_says_it() {
    let (_folder, app, clock) = fleet("run-engine-health");
    let scout = StandIn::serving_at_once(|request| {
        let old = request.split_whitespace().nth(1) == Some(&format!("/api/cell/{CELL}/old"));
        if old { StandIn::answer("200 OK", "", b"{\"status\": \"ok\"}") } else { StandIn::answer("404 Not Found", "", b"{}") }
    });
    heard(&app, up(41));
    app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        for (key, said) in [("agentUrl", json!(scout.address())), ("ip", json!("127.0.0.1"))] {
            Coerce::put(&mut topology.hosts()["box"], key, said);
        }
    });
    let ready = || {
        // The board remembers what a cell said of its health for 3 s.
        clock.pass(4);
        (CellTalk::of(&app).healthy(CELL, None), TopologyServer::of(&app).state()["llamaServers"][0]["modelReady"].clone())
    };
    assert_eq!(ready(), (true, json!(true)), "before the move");
    put_on(&app, "E2");
    assert_eq!(ready(), (true, json!(true)), "the process is the old version's still: it answers at its address");
    let key = |key: &str| app.admin.saving(|doc| doc["engineIds"]["ids"][0]["rowId"] = json!(key));
    key("r-00000000000000ff");
    assert_eq!(
        ready(),
        (false, json!(false)),
        "a caravan of before gave the number to another row, and that one is not asked for its address"
    );
    key(OLD);
    assert_eq!(ready(), (true, json!(true)));
    app.admin.saving(|doc| EngineIds::remove(doc, &app.runners, &json!({"number": "E1"})).unwrap());
    assert_eq!(ready(), (false, json!(false)), "the row it began on is gone: the build's own engine ID is all there is to go by");
}

/// #772. A new tab sees whether this process still runs the saved settings, even if they changed before readiness.
#[test]
fn the_board_compares_the_saved_settings_with_the_start() {
    let (_folder, app, _clock) = fleet("run-settings");
    let differs = || {
        app.admin.saving(|doc| Coerce::put(&mut Topology::of(doc).hosts()["box"], "ip", json!("127.0.0.1")));
        let row = &TopologyServer::of(&app).state()["llamaServers"][0];
        assert_eq!(row["cellId"], CELL);
        assert!(row.get("runSettings").is_none());
        row["restartPending"].clone()
    };
    let set = |size: &str| {
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let slot = topology.find_slot(CELL).unwrap();
            Coerce::put(slot, "values", json!({"window": size}));
        })
    };
    // The engine ID adds its runner to the displayed config. Only the saved record belongs in the comparison.
    app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let slot = topology.find_slot(CELL).unwrap();
        Coerce::take(&mut slot["config"], "RUNNER");
    });
    set("8192");
    heard(&app, Some(json!({"phase":"downloading"})));
    assert_eq!(differs(), json!(false));
    set("4096");
    heard(&app, measured(41, 1_123));
    assert_eq!(differs(), json!(true));
    set("8192");
    assert_eq!(differs(), json!(false));
    put_on(&app, "E2");
    assert_eq!(differs(), json!(true));
    heard(&app, up(42));
    assert_eq!(differs(), json!(false));
}

/// A direct start can finish reading its build before the machine first names the new run.
#[test]
fn a_save_before_the_first_report_does_not_change_the_settings_launched() {
    let (_folder, app, _clock) = fleet("run-before-report");
    let launched = slot(&app);
    let running = || Some(json!({"running":true,"phase":"running","pid":81,"port":28908}));
    let sent = RunEngine::of_sent(&app, &launched);
    put_on(&app, "E2");
    let moved = slot(&app);
    RunEngine::accepted(&app, ("box", CELL), sent, &json!(28908));
    assert_eq!(slot(&app), moved, "the late reply left the changed build whole");
    heard(&app, running());
    assert_eq!(waits(&app), Some(true));
    put_on(&app, "E1");
    heard(&app, running());
    assert_eq!(waits(&app), Some(false));
    put_on(&app, "E2");
    heard(&app, up(83));
    assert_eq!(waits(&app), Some(false));
}

/// Issue #787: the settings of a build were changed while it loaded, and what the run of the settings before took was kept as the measurement of the new
/// ones: an on-demand group planned by it.
#[test]
fn a_run_is_measured_for_the_settings_it_began_on() {
    const OTHER: &str = "c9a1b2c3d";
    let (all, none) = ((json!("measured"), json!("measured")), (json!("stale"), json!("stale")));
    let (_folder, app, _clock) = fleet("run-weighs");
    window(&app, "4096");
    app.admin.saving(|doc| {
        let mut other = Topology::of(doc).slot(CELL);
        Coerce::put(&mut other, "id", json!(OTHER));
        Topology::of(doc).put_slot(OTHER, other);
    });
    // Two builds of one machine load at once, and one of them is changed.
    let both = |mut first: Value, mut second: Value| {
        Coerce::put(&mut first, "id", json!(OTHER));
        Coerce::put(&mut second, "id", json!(CELL));
        let report = json!({"host": {"id": "box", "name": "box"}, "llamaNodes": [first, second]});
        FleetReads::of(&app).record(&report, false).unwrap();
    };
    let other = || {
        let fields = AssemblyFields::read(&app.runners).unwrap();
        RunMeasure::of(&fields, &app.admin.change(|doc| Topology::of(doc).slot(OTHER)))["state"].clone()
    };
    both(up(40).unwrap(), up(41).unwrap());
    window(&app, "8192");
    both(measured(40, 1_040).unwrap(), measured(41, 1_040).unwrap());
    assert_eq!((states(&app), other()), (none.clone(), json!("measured")), "4096 was measured, not 8192");
    window(&app, "4096");
    assert_eq!(states(&app), all, "put back, they are the settings that were measured");
    window(&app, "8192");
    heard(&app, up(41));
    assert_eq!(states(&app), none, "negative: the run that goes on says nothing of them");
    heard(&app, up(42));
    heard(&app, measured(42, 1_090));
    assert_eq!(states(&app), all, "the next run began on them");
}

/// Whatever a start was sent with is what its run began on, whichever comes first: the machine's report of the run or its answer to the start.
#[test]
fn settings_saved_between_a_start_and_the_first_word_of_its_run_are_not_measured_by_it() {
    for late in [false, true] {
        let (_folder, app, _clock) = fleet(&format!("run-weighs-sent-{late}"));
        window(&app, "4096");
        let sent = slot(&app);
        let leased = |mut node: Value| {
            Coerce::put(&mut node, "port", json!(28908));
            Some(node)
        };
        window(&app, "8192");
        if late {
            heard(&app, leased(up(41).unwrap()));
        }
        RunEngine::accepted(&app, ("box", CELL), RunEngine::of_sent(&app, &sent), &json!(28908));
        heard(&app, leased(measured(41, 1_040).unwrap()));
        assert_eq!(states(&app), (json!("stale"), json!("stale")), "the answer after the report: {late}");
        window(&app, "4096");
        assert_eq!(states(&app), (json!("measured"), json!("measured")), "{late}");
        assert_eq!(app.admin.read(|doc| doc["topology"].get("sentSettings").cloned()), None, "{late}: nothing waits any more");
    }
}

/// A start that came to no run leaves its word behind. A run on another port, or on the machine the build was moved to since, is not the one it was sent for.
#[test]
fn a_run_is_not_of_a_start_that_was_sent_to_another_place() {
    for (host, port) in [("box", 28909), ("far", 28908)] {
        let (_folder, app, _clock) = fleet(&format!("run-weighs-elsewhere-{host}"));
        window(&app, "4096");
        RunEngine::accepted(&app, ("box", CELL), RunEngine::of_sent(&app, &slot(&app)), &json!(28908));
        app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot(CELL).unwrap(), "hostId", json!(host)));
        window(&app, "8192");
        let mut run = measured(41, 1_040).unwrap();
        Coerce::put(&mut run, "port", json!(port));
        heard_from(&app, host, Some(run));
        assert_eq!(states(&app), (json!("measured"), json!("measured")), "{host}:{port}: for what was saved at its first report");
        assert_eq!(app.admin.read(|doc| doc["topology"].get("sentSettings").cloned()), None, "{host}:{port}: its word is over");
    }
}

/// A run a release before heard of first says nothing of its settings, and is measured for those of now, as it was then.
#[test]
fn a_run_that_does_not_say_its_settings_is_measured_for_those_of_now() {
    let (_folder, app, _clock) = fleet("run-weighs-unsaid");
    window(&app, "4096");
    heard(&app, up(41));
    app.admin.saving(|doc| Coerce::take(&mut Topology::of(doc).find_slot(CELL).unwrap()["runsOn"], "weighs"));
    window(&app, "8192");
    heard(&app, measured(41, 1_040));
    assert_eq!(states(&app), (json!("measured"), json!("measured")));
}

/// The settings a run began on go with it into the document of another day, and into a build that a move of the settings only wrote in other words.
#[test]
fn a_run_that_loads_keeps_its_settings_through_a_document_and_a_move() {
    let (_folder, app, _clock) = fleet("run-weighs-kept");
    let all = || app.admin.read(Document::clone);
    window(&app, "8192");
    heard(&app, None);
    let mut brought = all();
    window(&app, "4096");
    heard(&app, up(41));
    RunEngine::stay(&mut brought, &all(), &BTreeSet::new());
    app.admin.saving(|doc| *doc = brought);
    heard(&app, measured(41, 1_040));
    assert_eq!(states(&app), (json!("stale"), json!("stale")), "the settings of that day are not those it runs on");
    window(&app, "4096");
    assert_eq!(states(&app), (json!("measured"), json!("measured")));

    let fields = AssemblyFields::read(&app.runners).unwrap();
    let in_other_words = |window: &str| {
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let slot = topology.find_slot(CELL).unwrap();
            let before = slot.clone();
            Coerce::put(slot, "values", json!({"context": window}));
            RunMeasure::carried(&fields, slot, &before);
        });
    };
    heard(&app, up(42));
    in_other_words("4096");
    heard(&app, measured(42, 1_090));
    assert_eq!(states(&app), (json!("measured"), json!("measured")), "moved while it loaded: it runs the line it ran");
    app.admin.saving(|doc| Coerce::take(Topology::of(doc).find_slot(CELL).unwrap(), "values"));
    heard(&app, up(43));
    window(&app, "8192");
    in_other_words("8192");
    heard(&app, measured(43, 1_140));
    assert_eq!(states(&app), (json!("stale"), json!("stale")), "negative: changed before the move, they are not what it runs on");
}
