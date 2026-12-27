//! No model outlives its deleted build for longer than its machine is silent (#772).

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use super::*;
use crate::domain::runner::CheckRun;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::reports::FleetReads;
use crate::fleet::server_cells::VariantRun;
use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
use crate::topology::server::TopologyServer;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const ID: &str = "c00000001";

/// A machine that answers a stop with `status` and `said`.
fn stopping(status: &str, said: Value) -> StandIn {
    let row = |path: &str, status: &str, said: Value| {
        (path.to_string(), status.to_string(), String::new(), said.to_string().into_bytes())
    };
    StandIn::table_whole(vec![row("/api/llama-node/stop", status, said)])
}

fn stops(machine: &StandIn) -> usize {
    machine.targets().iter().filter(|target| target.ends_with("/stop?addressed")).count()
}

/// The stops `machine` was asked for, once there are `most` of them, or half a second later: long enough to see one too many.
fn stops_within(machine: &StandIn, most: usize) -> usize {
    let until = Instant::now() + Duration::from_millis(500);
    while Instant::now() < until && stops(machine) <= most {
        std::thread::sleep(Duration::from_millis(10));
    }
    stops(machine)
}

/// The machine `box`, which a person calls "Night box", at `address`, with the build `ID` on it.
fn board(app: &App, address: &str) {
    app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        topology.hosts().insert("box".into(), json!({"id": "box", "name": "Box", "checksHostId": true, "agentUrl": address}));
        topology.named("clientAliases").insert("box".into(), json!("Night box"));
        topology.put_slot(ID, json!({"id": ID, "hostId": "box", "config": {"MODEL_FILE": "m.gguf"}}));
    });
}

/// A report of `box`, which answers at `address`: what it says of the build `id`.
fn report(address: &str, id: &str, node: Value) -> Value {
    let mut node = node;
    node["id"] = json!(id);
    json!({"host": {"id": "box", "name": "Box"}, "agentUrl": address, "checksHostId": true, "llamaNodes": [node]})
}

fn running() -> Value {
    json!({"running": true, "phase": "running", "port": 22001})
}

fn delete(app: &App) -> Value {
    CellOps::of(app).slot_delete(&json!({"cellId": ID})).unwrap()
}

/// The reader's Important 1 on !1302: a build of a machine switched off for good could be deleted by nothing. Its machine may be silent, off the
/// board, or refuse, and another may answer at its address: the build goes, and the answer says in the words of a page why its model may still run.
#[test]
fn a_build_goes_whatever_its_machine_says_and_the_answer_says_of_its_model() {
    let refuses = json!({"ok": false, "listenerPid": 7, "error": "port 22001 is held by an unrecognized process (pid 7)"});
    let other = json!({"error": "another machine", "scoutHostId": "far"});
    for (case, machine, key, words) in [
        ("stopped", Some(stopping("200 OK", json!({"ok": true, "pid": 7}))), None, ""),
        ("was not running", Some(stopping("200 OK", json!({"ok": true, "detail": "not running"}))), None, ""),
        ("refuses", Some(stopping("200 OK", refuses)), Some("cellDeletedRefused"), "pid 7"),
        (
            "fails",
            Some(stopping("500 Internal Server Error", json!({"error": "no room"}))),
            Some("cellDeletedRefused"),
            "no room",
        ),
        ("another machine at its address", Some(stopping("421 Misdirected Request", other)), Some("cellDeletedSilent"), "far"),
        ("silent", None, Some("cellDeletedSilent"), "unreachable"),
        ("off the board", None, Some("cellDeletedOffBoard"), "no scout has reported"),
    ] {
        let folder = TestFolder::new("deleted-runs-answer");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        board(&app, machine.as_ref().map_or("http://127.0.0.1:1", StandIn::address));
        if case == "off the board" {
            app.admin.saving(|doc| Topology::of(doc).hosts().clear());
        }
        let said = delete(&app);
        assert_eq!((&said["ok"], &said["removed"]), (&json!(true), &json!(true)), "{case}: {said}");
        assert!(app.admin.read(|doc| Topology::slots_in(doc).unwrap().is_empty()), "{case}: the record is gone");
        assert!(app.admin.change(|doc| Topology::of(doc).deleted(ID)), "{case}: and a late report cannot bring it back");
        match key {
            None => assert_eq!(said["stop"], json!({"ok": true}), "{case}"),
            Some(key) => {
                let stop = &said["stop"];
                assert_eq!((&stop["ok"], &stop["key"]), (&json!(false), &json!(key)), "{case}: {stop}");
                assert_eq!(stop["params"], json!({"name": "Night box"}), "{case}: the machine is called what the board calls it");
                assert!(
                    stop["error"].as_str().unwrap().contains(words),
                    "{case}: whoever reads the API is told the cause: {stop}"
                );
            }
        }
    }
}

/// A stop is waited for up to forty seconds, and while the record stands a start of the build is let through: the machine is asked once it is gone.
#[test]
fn a_machine_is_asked_to_stop_a_build_that_is_already_deleted() {
    let folder = TestFolder::new("deleted-runs-order");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (seen, gone) = (Arc::clone(&app), Arc::new(AtomicBool::new(false)));
    let kept = Arc::clone(&gone);
    let machine = StandIn::serving_at_once(move |head| {
        if head.starts_with("POST /api/llama-node/stop") {
            kept.store(seen.admin.read(|doc| Topology::deleted_and_gone(doc, ID)), Ordering::SeqCst);
        }
        StandIn::answer("200 OK", "", br#"{"ok": true}"#)
    });
    board(&app, machine.address());
    assert_eq!(delete(&app)["stop"], json!({"ok": true}));
    assert!(gone.load(Ordering::SeqCst), "the stop came while the record stood");
}

/// The reader's Important 2 on !1302: a start on its way when the build is deleted reaches the machine after the stop, and nothing on a page could
/// end that model. The machine's first report of it brings one more stop. A report gathered before the deletion brings one too, and does no harm: the
/// machine answers that nothing runs.
#[test]
fn a_start_that_outruns_the_deletion_is_ended_by_the_next_report() {
    let folder = TestFolder::new("deleted-runs-race");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let machine = stopping("200 OK", json!({"ok": true, "detail": "not running"}));
    board(&app, machine.address());
    assert_eq!(delete(&app)["stop"], json!({"ok": true}), "nothing ran yet");
    assert_eq!(stops(&machine), 1);
    FleetReads::of(&app).record(&report(machine.address(), ID, running()), false).unwrap();
    assert_eq!(stops_within(&machine, 2), 2, "asked at once, and once");
    assert!(app.admin.read(|doc| Topology::slots_in(doc).unwrap().is_empty()), "the report makes no record of it");
}

/// A check of the nominations runs a build with a number of passes of its own (#778), and what is kept of that run goes with the build's record: no group
/// and no check knows of the run any more, and the machine's next report brings its stop as any other's.
#[test]
fn a_run_a_check_asked_for_ends_with_its_deleted_build() {
    let folder = TestFolder::new("deleted-runs-check");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let machine = stopping("200 OK", json!({"ok": false, "error": "it does not end"}));
    board(&app, machine.address());
    drop(VariantRun::asked(&app, ID, CheckRun::Passes(3), || Ok(json!({"ok": true}))).unwrap());
    let says = || drop(FleetReads::of(&app).record(&report(machine.address(), ID, running()), false).unwrap());
    says();
    let node = app.admin.read(|doc| Topology::hosts_in(doc).unwrap()["box"]["llamaNodes"][0].clone());
    assert!(VariantRun::marked(&node).is_some(), "the run is the check's: {node}");
    assert_eq!(stops_within(&machine, 0), 0, "negative: its build is there");
    assert_eq!(delete(&app)["stop"]["key"], "cellDeletedRefused");
    says();
    assert_eq!(stops_within(&machine, 2), 2, "at the deletion, and by the next report");
}

/// Only the model of a deleted build is ended: deleted here, without a record, and named with a run. A model of another caravan, a build brought back
/// from a file of settings and one that does not run are left alone.
#[test]
fn only_a_running_build_that_was_deleted_and_has_no_record_is_stopped() {
    let slot = json!({"id": ID, "hostId": "box", "config": {}});
    for (case, deleted, record, node, asked) in [
        ("deleted, and runs", true, false, running(), 1),
        ("deleted, and loads its model", true, false, json!({"running": false, "phase": "loading"}), 1),
        ("deleted, and stands", true, false, json!({"running": false, "phase": "idle"}), 0),
        ("deleted, and failed", true, false, json!({"running": false, "phase": "error", "lastError": "no memory"}), 0),
        ("deleted, and its record is there again", true, true, running(), 0),
        ("nobody deleted it here", false, false, running(), 0),
        ("a build like any other", false, true, running(), 0),
    ] {
        let folder = TestFolder::new("deleted-runs-condition");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let machine = stopping("200 OK", json!({"ok": true}));
        board(&app, machine.address());
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            if deleted {
                topology.drop_slot(ID);
            } else {
                topology.slots().clear();
            }
            if record {
                topology.put_slot(ID, slot.clone());
            }
        });
        FleetReads::of(&app).record(&report(machine.address(), ID, node), false).unwrap();
        assert_eq!(stops_within(&machine, asked), asked, "{case}");
    }
}

/// The board's word of the build: the phase of its row, or none where the board has no row of it.
fn on_the_board(app: &App) -> Option<String> {
    let said = TopologyServer::of(app).state();
    let row = said["llamaServers"].as_array().unwrap().iter().find(|row| row["cellId"] == ID)?;
    Some(row["phase"].as_str().unwrap().to_string())
}

/// The board has a row of a deleted build only while a machine that is heard names it with a run: what holds a card is shown until it is stopped. A silent
/// machine named it in a report older than the deletion, and may stay silent for good. A heard one may go on naming a start that failed. Either row stood
/// on the board with nothing to take it away: the build has no record. The last word of a machine stands for every other build, as before.
#[test]
fn a_deleted_build_is_on_the_board_only_while_a_heard_machine_runs_it() {
    let slot = json!({"id": ID, "hostId": "box", "config": {"MODEL_FILE": "m.gguf"}});
    let loading = || json!({"running": false, "phase": "loading"});
    let failed = || json!({"running": false, "phase": "error", "lastError": "no memory"});
    // How long ago the machine was heard, seconds; none: not since the controller was started.
    let (just_now, long_ago, not_yet) = (Some(5), Some(181), None);
    for (case, deleted, record, node, heard, phase) in [
        ("deleted, and ran", true, false, running(), long_ago, None),
        ("deleted, and was loading its model", true, false, loading(), long_ago, None),
        ("deleted, and had failed", true, false, failed(), long_ago, None),
        ("deleted, and the controller was started again", true, false, running(), not_yet, None),
        ("deleted, and a heard machine names its failure", true, false, failed(), just_now, None),
        ("deleted, and runs on a heard machine", true, false, running(), just_now, Some("running")),
        ("deleted, and loads its model on a heard machine", true, false, loading(), just_now, Some("loading")),
        ("deleted, and its record is there again", true, true, running(), long_ago, Some("running")),
        ("nobody deleted it here", false, false, running(), long_ago, Some("running")),
        ("nobody deleted it here, and it failed", false, false, failed(), just_now, Some("error")),
        ("a build like any other", false, true, running(), long_ago, Some("running")),
    ] {
        let folder = TestFolder::new("deleted-runs-board");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        board(&app, "http://127.0.0.1:1");
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let mut host = report("http://127.0.0.1:1", ID, node);
            host["id"] = json!("box");
            host["ip"] = json!("127.0.0.1");
            if let Some(ago) = heard {
                host["lastSeen"] = json!(1_000 - ago);
            }
            topology.hosts().insert("box".into(), host);
            if deleted {
                topology.drop_slot(ID);
            } else {
                topology.slots().clear();
            }
            if record {
                topology.put_slot(ID, slot.clone());
            }
        });
        assert_eq!(on_the_board(&app).as_deref(), phase, "{case}");
    }
}

/// The rows the board has of the build: the machine each stands on, and its phase.
fn rows_of(app: &App) -> Vec<(String, String)> {
    let said = TopologyServer::of(app).state();
    let rows = said["llamaServers"].as_array().unwrap().iter().filter(|row| row["cellId"] == ID);
    rows.map(|row| (row["clientId"].as_str().unwrap().to_string(), row["phase"].as_str().unwrap().to_string())).collect()
}

/// A deleted build is told by its machine and its number together (#787). What the last report of another machine keeps of the same number, idle or older than
/// the deletion, took the row of the machine that runs it off the board: nothing on a page said what holds its card.
#[test]
fn what_another_machine_says_of_a_deleted_build_does_not_hide_the_one_that_runs_it() {
    let idle = || Some(json!({"running": false, "phase": "idle"}));
    let failed = || Some(json!({"running": false, "phase": "error", "lastError": "no memory"}));
    // How long ago a machine was heard, seconds.
    let (just_now, long_ago) = (5, 181);
    // Another deleted build. Each machine names it first, with a start that failed: it has no row, and hides none beside it.
    let other = "c0d0e0f0a";
    for (case, box_heard, twin, twin_heard, on_board) in [
        ("the other one is silent, and named it running", just_now, Some(running()), long_ago, vec!["box"]),
        ("the other one is silent, and named it idle", just_now, idle(), long_ago, vec!["box"]),
        ("the other one is heard, and it stands there", just_now, idle(), just_now, vec!["box"]),
        ("the other one is heard, and it failed there", just_now, failed(), just_now, vec!["box"]),
        ("the other one names no build at all", just_now, None, just_now, vec!["box"]),
        ("both run it", just_now, Some(running()), just_now, vec!["attic", "box"]),
        ("negative: both are silent", long_ago, Some(running()), long_ago, vec![]),
        ("negative: the one that ran it is silent, and it stands on the other", long_ago, idle(), just_now, vec![]),
    ] {
        // The machine that runs it stands first in the document, and last: a report that comes late moves neither.
        for order in [["attic", "box"], ["box", "attic"]] {
            let folder = TestFolder::new("deleted-runs-twin");
            let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
            board(&app, "http://127.0.0.1:1");
            app.admin.saving(|doc| {
                let mut topology = Topology::of(doc);
                topology.drop_slot(ID);
                topology.put_slot(other, json!({"id": other, "hostId": "box", "config": {}}));
                topology.drop_slot(other);
                topology.hosts().clear();
                for name in order {
                    let (heard, node) = if name == "box" { (box_heard, Some(running())) } else { (twin_heard, twin.clone()) };
                    let mut host = report("http://127.0.0.1:1", ID, json!({}));
                    match node {
                        Some(node) => host["llamaNodes"][0].as_object_mut().unwrap().extend(node.as_object().unwrap().clone()),
                        None => host["llamaNodes"] = json!([]),
                    }
                    let fell = json!({"id": other, "running": false, "phase": "error", "lastError": "no memory"});
                    host["llamaNodes"].as_array_mut().unwrap().insert(0, fell);
                    host["id"] = json!(name);
                    host["ip"] = json!("127.0.0.1");
                    host["lastSeen"] = json!(1_000 - heard);
                    topology.hosts().insert(name.into(), host);
                }
            });
            let mut rows = rows_of(&app);
            rows.sort();
            let expected: Vec<(String, String)> = on_board.iter().map(|name| (name.to_string(), "running".to_string())).collect();
            assert_eq!(rows, expected, "{case}, in the order {order:?}");
        }
    }
}

/// A machine that does not end it is asked again, but not at each of its reports: once a minute, for as long as it names the build running.
#[test]
fn a_machine_that_goes_on_naming_it_is_asked_again_after_a_minute() {
    let folder = TestFolder::new("deleted-runs-again");
    let clock = HandClock::at(1_000);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    let machine = stopping("200 OK", json!({"ok": false, "error": "it does not end"}));
    board(&app, machine.address());
    app.admin.saving(|doc| drop(Topology::of(doc).drop_slot(ID)));
    let says = |node: Value| drop(FleetReads::of(&app).record(&report(machine.address(), ID, node), false).unwrap());
    let idle = || json!({"running": false, "phase": "idle"});
    for (pass, node, asked, why) in [
        (0, running(), 1, "the first report that names it"),
        (59, running(), 1, "negative: a report within the minute"),
        (1, running(), 2, "a minute since it was asked"),
        (10, idle(), 2, "it ended"),
        (10, running(), 3, "and runs again: a first report anew"),
    ] {
        clock.pass(pass);
        says(node);
        assert_eq!(stops_within(&machine, asked), asked, "{why}");
    }
}

/// A stop lasts up to forty seconds, and the machine waits for the answer to its report: the report is answered first.
#[test]
fn a_report_does_not_wait_for_the_stop_it_leads_to() {
    let folder = TestFolder::new("deleted-runs-apart");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let (answered, first) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (seen, kept) = (Arc::clone(&answered), Arc::clone(&first));
    let machine = StandIn::serving_at_once(move |head| {
        let until = Instant::now() + Duration::from_secs(5);
        while head.starts_with("POST /api/llama-node/stop") && !seen.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        kept.store(seen.load(Ordering::SeqCst), Ordering::SeqCst);
        StandIn::answer("200 OK", "", br#"{"ok": true}"#)
    });
    board(&app, machine.address());
    app.admin.saving(|doc| drop(Topology::of(doc).drop_slot(ID)));
    FleetReads::of(&app).record(&report(machine.address(), ID, running()), false).unwrap();
    answered.store(true, Ordering::SeqCst);
    assert_eq!(stops_within(&machine, 1), 1);
    assert!(first.load(Ordering::SeqCst), "the report was taken before the stop was over");
}
