//! A run with a check's passes (#778): what the reports of its machine make of its record, what the build's own figures take of it, and the orders
//! the machine is given.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;
use crate::domain::runner::OtherPasses;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::reports::FleetReads;
use crate::fleet::start::ScoutStart;
use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
use std::sync::{Arc, Mutex};

const CELL: &str = "c0a1b2c3d";

/// One build of machine `box`, saved with two passes, on an engine ID whose line takes the build's own words.
fn fleet(name: &str) -> (TestFolder, Arc<App>, Arc<HandClock>) {
    let folder = TestFolder::new(&format!("variant-{name}"));
    let clock = HandClock::at(1_000);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    let command = "{home}/serve --host {host} --port {port} --model {model} {extra}";
    let row = json!({"number": "E1", "rowId": "r-00000000000000a1", "name": null, "engine": "sierra", "place": 1,
                     "version": {"kind": "exact", "value": "0.8.0"}, "launch": {"command": command, "health": "/health"}});
    let config = json!({"RUNNER": "sierra", "MODEL_FILE": "Org/M-GGUF/Q4/m.gguf", "EXTRA_ARGS": "--loop-passes 2"});
    app.admin.saving(|doc| {
        doc.insert("engineIds".to_string(), json!({"next": 2, "ids": [row]}));
        Topology::of(doc).put_slot(CELL, json!({"id": CELL, "hostId": "box", "engineId": "E1", "config": config}));
    });
    (folder, app, clock)
}

fn slot(app: &App) -> Value {
    app.admin.change(|doc| Topology::of(doc).slot(CELL))
}

/// The machine took a start with three passes.
fn asked(app: &App) {
    VariantRun::asked(app, CELL, CheckRun::Passes(3), || Ok(json!({"ok": true}))).unwrap();
}

/// The machine said that the run the slot keeps stopped.
fn stopped(app: &App) {
    VariantRun::now(app, CELL).unwrap().stopped(app, CELL);
}

/// A report of the machine that says `node` of the cell, or does not name it: the passes that node is marked with, and whether the slot keeps the run.
fn heard(app: &App, node: Option<&Value>) -> (Option<u32>, bool) {
    heard_up_for(app, None, node)
}

/// The same of a machine that says for how many seconds it is up itself.
fn heard_up_for(app: &App, seconds: Option<i64>, node: Option<&Value>) -> (Option<u32>, bool) {
    let mut node = node.cloned();
    if let Some(node) = &mut node {
        Coerce::put(node, "id", json!(CELL));
    }
    let nodes: Vec<Value> = node.into_iter().collect();
    let mut said = json!({"host": {"id": "box", "name": "box"}, "llamaNodes": nodes});
    if let Some(seconds) = seconds {
        Coerce::put(&mut said, "uptimeSec", json!(seconds));
    }
    FleetReads::of(app).record(&said, false).unwrap();
    says(app)
}

fn says(app: &App) -> (Option<u32>, bool) {
    app.admin.read(|doc| {
        let record = &doc["topology"]["hosts"]["box"];
        let marked = AssemblyRuns::node(record, CELL).and_then(VariantRun::marked);
        assert_eq!(VariantRun::marked(&record["llamaNode"]), marked, "the one node beside the list says it too");
        (marked.and_then(CheckRun::count), VariantRun::kept(&doc["topology"]["serverSlots"][CELL]).is_some())
    })
}

/// Process `pid`, up for so many seconds.
fn up(pid: i64, seconds: i64) -> Value {
    json!({"running": true, "phase": "running", "pid": pid, "uptimeSec": seconds})
}

/// The same with the note of a fall before it: its machine started it again.
fn again(pid: i64, seconds: i64) -> Value {
    let mut node = up(pid, seconds);
    Coerce::put(&mut node, "crash", json!({"count": 1, "at": "t1", "reason": "exit code 3", "failedInRow": 1}));
    node
}

fn fell(at: &str) -> Value {
    json!({"running": false, "phase": "error", "lastError": "exit code 3", "crash": {"count": 1, "at": at, "reason": "exit code 3"}})
}

/// Process `pid` got ready `at` in so many seconds, and what it held.
fn measured(pid: i64, at: i64, seconds: f64) -> Value {
    let mib = 1_000 * pid;
    let mut node = up(pid, 1);
    Coerce::put(
        &mut node,
        "ready",
        json!({"at": at, "healthSeconds": seconds, "vramMiB": [{"card": 0, "mib": mib}], "ramMiB": 100}),
    );
    Coerce::put(&mut node, "peak", json!({"ramMiB": mib, "ramAt": at, "vramMiB": [{"card": 0, "mib": mib, "at": at}]}));
    node
}

/// Trap 5 of #778: what a run with other passes took is no figure of the build, and its stop is no stop of the build's last run.
#[test]
fn a_run_with_a_check_s_passes_leaves_the_figures_of_its_build_as_they_were() {
    let (_folder, app, clock) = fleet("figures");
    let own = |app: &App| {
        let slot = slot(app);
        ["lastRun", "peak", "runs"].map(|key| slot[key].clone())
    };
    heard(&app, Some(&measured(41, 940, 4.0)));
    clock.pass(5);
    heard(&app, None);
    let before = own(&app);
    assert_eq!((&before[0]["healthSeconds"], &before[1]["ramMiB"]), (&json!(4.0), &json!(41_000)), "{before:?}");
    assert_eq!(before[2]["stoppedAt"], 1_005);
    let marks = |app: &App| app.admin.read(|doc| doc["topology"]["modelEngineIds"].clone());
    let marked = marks(&app);
    app.admin.saving(|doc| drop(Topology::of(doc).model_engines().shift_remove("Org")));
    asked(&app);
    clock.pass(5);
    assert_eq!(heard(&app, Some(&measured(42, 1_008, 90.0))), (Some(3), true));
    clock.pass(5);
    assert_eq!(heard(&app, None), (None, true));
    assert_eq!(own(&app), before, "neither its load nor its peak nor its stop");
    VariantRun::over(&app, CELL);
    clock.pass(5);
    assert_eq!(heard(&app, Some(&measured(43, 1_019, 5.0))), (None, false));
    let after = own(&app);
    assert_eq!(
        (&after[0]["healthSeconds"], &after[1]["ramMiB"]),
        (&json!(5.0), &json!(43_000)),
        "the next one is its own: {after:?}"
    );
    assert_eq!(after[2]["state"], "running");
    assert_eq!(marks(&app), marked, "and so is the mark of its model");
}

/// The record speaks of one run: it goes with the process that run began as, and no run after it is taken for a check's. Another process says that it is
/// over only once no report can be as late as that. Each row says, after so many seconds, what the machine says of the cell, the passes the record is
/// marked with, and whether the slot keeps the run.
#[test]
fn the_record_of_a_run_goes_with_its_process() {
    type Row = (u64, Option<Value>, Option<u32>, bool);
    let loading = || Some(json!({"running": false, "phase": "downloading"}));
    let ways: Vec<(&str, Vec<Row>)> = vec![
        (
            "its boot brought it up",
            vec![(5, Some(up(42, 4)), Some(3), true), (76, Some(up(42, 80)), Some(3), true), (1, Some(up(43, 1)), None, false)],
        ),
        ("and gave the number again", vec![(5, Some(up(42, 4)), Some(3), true), (300, Some(up(42, 10)), None, false)]),
        (
            "its watchdog ran the line again",
            vec![
                (5, Some(up(42, 4)), Some(3), true),
                (20, Some(again(43, 1)), Some(3), true),
                (300, Some(again(43, 301)), Some(3), true),
                (5, Some(up(44, 1)), None, false),
            ],
        ),
        (
            "a late report of the process that fell",
            vec![
                (5, Some(up(42, 4)), Some(3), true),
                (295, Some(up(42, 299)), Some(3), true),
                (5, Some(again(43, 1)), Some(3), true),
                (20, Some(up(42, 303)), Some(3), true),
                (5, Some(again(43, 26)), Some(3), true),
                (55, Some(up(44, 1)), None, false),
            ],
        ),
        (
            "a late report of the run before",
            vec![
                (5, Some(up(41, 900)), None, true),
                (5, Some(up(42, 3)), Some(3), true),
                (5, Some(up(41, 905)), Some(3), true),
                (100, Some(up(42, 108)), Some(3), true),
            ],
        ),
        (
            "late ones of a run nobody had named",
            vec![
                (5, Some(up(41, 1)), Some(3), true),
                (5, Some(up(42, 3)), Some(3), true),
                (5, Some(up(41, 2)), Some(3), true),
                (5, Some(up(42, 13)), Some(3), true),
                (300, Some(up(42, 313)), Some(3), true),
                // Nobody is sure of that run any more, and it is over with its stop alone.
                (5, Some(up(43, 1)), Some(3), true),
            ],
        ),
        (
            "the run before goes on",
            vec![(5, Some(up(41, 900)), None, true), (75, Some(up(41, 975)), None, true), (1, Some(up(41, 976)), None, false)],
        ),
        (
            "its files come first",
            vec![(5, loading(), Some(3), true), (400, loading(), Some(3), true), (5, Some(up(42, 1)), Some(3), true)],
        ),
        ("nobody started it", vec![(80, None, None, true), (1, None, None, false)]),
        (
            "a report missed it",
            vec![
                (5, Some(up(42, 4)), Some(3), true),
                (5, None, None, true),
                (60, Some(up(42, 69)), Some(3), true),
                (5, None, None, true),
                (60, None, None, true),
                (1, None, None, false),
            ],
        ),
        (
            "missed, and another came",
            vec![(5, Some(up(42, 4)), Some(3), true), (80, None, None, true), (5, Some(up(43, 1)), None, false)],
        ),
        (
            "it fell and stays down",
            vec![
                (5, Some(up(42, 4)), Some(3), true),
                (5, Some(fell("t1")), Some(3), true),
                (400, Some(fell("t1")), Some(3), true),
                (5, None, None, true),
            ],
        ),
        ("it failed between two reports", vec![(5, Some(fell("t1")), Some(3), true)]),
    ];
    for (at, (way, rows)) in ways.into_iter().enumerate() {
        let (_folder, app, clock) = fleet(&format!("process-{at}"));
        asked(&app);
        for (step, (seconds, node, passes, stays)) in rows.into_iter().enumerate() {
            clock.pass(seconds);
            assert_eq!(heard(&app, node.as_ref()), (passes, stays), "{way}, report {step}: {node:?}");
        }
    }
}

/// Another process comes in the place of the one named first, and no watchdog put it there. A late report named a run nobody had named, or the machine
/// rebooted and brought the build up by its saved line: with how many passes the new one runs nobody can say. The record goes over to it, says so, and
/// stays until the run is stopped. Each row says, after so many seconds, the process the machine names, the one the record has then, and whether anybody is
/// unsure of it. Then the run is stopped, and the late reports of each way, by a minute at most, are read without it.
#[test]
fn a_record_that_goes_over_to_another_process_is_unsure_until_the_stop() {
    type Row = (u64, Value, i64, bool);
    let first = || (5, up(42, 4), 42, false);
    let ways: Vec<(&str, Vec<Row>, Vec<Value>)> = vec![
        (
            "a boot, stopped more than 80 s after the asking",
            vec![first(), (55, up(42, 59), 42, false), (15, up(977, 1), 977, true), (10, up(977, 11), 977, true)],
            vec![up(42, 59), up(977, 11)],
        ),
        ("a boot 80 s after the asking", vec![(5, up(42, 7), 42, false), (75, up(977, 1), 977, true)], vec![]),
        ("a boot, and nobody stops it", vec![first(), (5, up(977, 1), 977, true), (300, up(977, 301), 977, true)], vec![]),
        (
            "a late one came first",
            vec![(5, up(41, 1), 41, false), (5, up(42, 3), 42, true), (5, up(41, 2), 42, true), (5, up(42, 13), 42, true)],
            vec![up(41, 2), up(42, 13)],
        ),
        (
            "a late one came amid",
            vec![first(), (5, up(41, 2), 41, true), (5, up(42, 14), 41, true), (75, up(42, 89), 42, true)],
            vec![up(42, 89)],
        ),
        (
            "its watchdog",
            vec![first(), (5, again(43, 1), 43, false), (5, up(42, 4), 43, false), (300, again(43, 306), 43, false)],
            vec![],
        ),
        (
            "its watchdog after a boot",
            vec![first(), (5, up(977, 1), 977, true), (5, again(978, 1), 978, true)],
            vec![up(42, 4), up(977, 1), again(978, 1)],
        ),
    ];
    for (at, (way, rows, late)) in ways.into_iter().enumerate() {
        let (_folder, app, clock) = fleet(&format!("unsure-{at}"));
        asked(&app);
        for (seconds, node, process, unsure) in rows {
            clock.pass(seconds);
            assert_eq!(heard(&app, Some(&node)), (Some(3), true), "{way}: {node}");
            let run = VariantRun::kept(&slot(&app)).unwrap();
            assert_eq!((run.process.unwrap().pid, run.unsure), (Some(process), unsure), "{way}: {node}");
        }
        stopped(&app);
        for node in late {
            clock.pass(1);
            assert_eq!(heard(&app, Some(&node)), (None, false), "{way}: {node}");
            let up =
                app.admin.read(|doc| AssemblyRuns::node(&doc["topology"]["hosts"]["box"], CELL).is_some_and(AssemblyRuns::up));
            assert!(!up, "{way}: a late word of {node}");
        }
    }
}

/// Issue #787: a machine that booted after it was asked for a run with a check's passes has no such run, whatever it names of the build. It brought the build up by
/// its saved line, whether it had named the check's run before or not. Each row says, after so many seconds, for how long the machine is up, what it says of the
/// cell, and whether anybody is unsure of the run then.
#[test]
fn a_run_of_a_machine_that_booted_after_the_asking_is_unsure() {
    type Row = (u64, Option<i64>, Value, bool);
    let first = || (5, Some(900), up(42, 4), false);
    let loading = json!({"running": false, "phase": "downloading"});
    let ways: Vec<(&str, Vec<Row>)> = vec![
        ("nobody had named one", vec![(60, Some(20), up(977, 5), true), (5, Some(25), up(977, 10), true)]),
        ("and it fell by its saved line", vec![(60, Some(20), fell("t1"), true)]),
        ("its files come first", vec![first(), (60, Some(20), loading, true)]),
        ("it fell, and its watchdog began it again", vec![first(), (60, Some(20), again(978, 1), true)]),
        ("the number came again within a minute", vec![first(), (40, Some(20), up(42, 5), true)]),
        ("a boot of the second before the asking", vec![(5, Some(5), up(42, 4), false), (60, Some(65), up(42, 64), false)]),
        ("a scout that does not say it", vec![(60, None, up(977, 5), false)]),
        ("a boot before the asking, said late", vec![(9, Some(5), up(42, 1), true)]),
    ];
    for (at, (way, rows)) in ways.into_iter().enumerate() {
        let (_folder, app, clock) = fleet(&format!("booted-{at}"));
        asked(&app);
        for (seconds, booted, node, unsure) in rows {
            clock.pass(seconds);
            assert_eq!(heard_up_for(&app, booted, Some(&node)), (Some(3), true), "{way}: {node}");
            assert_eq!(VariantRun::kept(&slot(&app)).unwrap().unsure, unsure, "{way}: {node}");
        }
    }
}

/// Issue #787: a machine may not say when a process began. Its watchdog puts another in the place of the one that fell five minutes after the asking, and a report
/// that comes 20 s late names the one that fell: the time in which a report may be late goes by the first word of the new one.
#[test]
fn a_late_report_of_a_machine_that_says_no_start_leaves_the_record_with_its_run() {
    let (_folder, app, clock) = fleet("no-start");
    let numbered = |pid: i64| json!({"running": true, "phase": "running", "pid": pid});
    let mut again = numbered(43);
    Coerce::put(&mut again, "crash", json!({"count": 1, "at": "t1", "reason": "exit code 3", "failedInRow": 1}));
    asked(&app);
    for (seconds, node, process) in
        [(5, numbered(42), 42), (295, numbered(42), 42), (5, again.clone(), 43), (20, numbered(42), 43), (55, again, 43)]
    {
        clock.pass(seconds);
        assert_eq!(heard(&app, Some(&node)), (Some(3), true), "{node}");
        let run = VariantRun::kept(&slot(&app)).unwrap();
        assert_eq!((run.process.unwrap().pid, run.unsure), (Some(process), false), "{node}");
    }
    clock.pass(6);
    assert_eq!(
        heard(&app, Some(&numbered(44))),
        (None, false),
        "no report can be as late as that: it is a run of the build's own"
    );
}

/// A record another version of the caravan wrote has no word of whether anybody is unsure of it, and reads as it was meant.
#[test]
fn a_record_without_a_word_of_doubt_is_read_as_sure() {
    let (_folder, app, clock) = fleet("no-word");
    asked(&app);
    clock.pass(5);
    heard(&app, Some(&up(42, 4)));
    let mut slot = slot(&app);
    let run = VariantRun::kept(&slot).unwrap();
    assert!(slot[VariantRun::FIELD].as_object_mut().unwrap().shift_remove("unsure").is_some());
    assert_eq!((VariantRun::kept(&slot), run.unsure), (Some(run), false));
}

/// The build ran by its own line, that run was stopped, and the machine was asked for one with a check's passes. A report sampled before that stop comes
/// after the asking. It says nothing of the cell as it is, whether the machine named the check's run by then or not: the record stays with that run,
/// and nothing of it is written down as the build's own. Each row says what the machine named before the stop, a report each second, and what the late
/// report says so many seconds after it was sampled, with the last of them.
#[test]
fn a_late_report_of_the_run_before_leaves_the_record_with_the_check_s_run() {
    let numbered = |pid: i64| json!({"running": true, "phase": "running", "pid": pid});
    let ways: Vec<(&str, Vec<Value>, Value, u64)> = vec![
        ("its process", vec![up(41, 60), measured(41, 940, 4.0)], up(41, 61), 5),
        ("its process, a second late", vec![up(41, 60)], up(41, 60), 1),
        ("its process, 59 s late", vec![up(41, 60)], up(41, 60), 59),
        ("its figures", vec![up(41, 1)], measured(41, 1_000, 4.0), 5),
        ("a young one", vec![up(41, 0)], up(41, 0), 30),
        ("one of a scout that says no uptime", vec![numbered(41)], numbered(41), 59),
        ("the one before it", vec![up(40, 60), up(41, 0)], up(40, 60), 40),
        ("its fall", vec![up(41, 60), fell("t1")], fell("t1"), 20),
    ];
    for (at, (way, own, late, after)) in ways.into_iter().enumerate() {
        for named in [false, true] {
            let (_folder, app, clock) = fleet(&format!("before-{at}-{named}"));
            for node in &own {
                clock.pass(1);
                heard(&app, Some(node));
            }
            // The machine is asked for its word as it confirms the stop, and for the next run at once. One that fell is stopped by nobody.
            if !own.last().is_some_and(AssemblyRuns::failed) {
                heard(&app, None);
            }
            asked(&app);
            let figures = |app: &App| ["lastRun", "peak", "runs"].map(|key| slot(app)[key].clone());
            let is = figures(&app);
            let stands = |app: &App| {
                let node = app.admin.read(|doc| AssemblyRuns::node(&doc["topology"]["hosts"]["box"], CELL).cloned());
                node.filter(AssemblyRuns::up).map(|node| node["pid"].clone())
            };
            if named {
                assert_eq!(heard(&app, Some(&up(42, 0))), (Some(3), true), "{way}");
            }
            clock.pass(after);
            assert_eq!(heard(&app, Some(&late)), (named.then_some(3), true), "{way}, named {named}");
            assert_eq!(stands(&app), named.then(|| json!(42)), "{way}, named {named}: the cell is as it was");
            clock.pass(1);
            let ready = app.now_whole() - 1;
            assert_eq!(heard(&app, Some(&measured(42, ready, 90.0))), (Some(3), true), "{way}, named {named}");
            assert_eq!(figures(&app), is, "{way}, named {named}: nothing of either run is the build's");
        }
    }
}

/// The run before was over 20 s before the asking, for its card came free no sooner. A report of it that comes after the asking is late by no more than one
/// may be: it is no word on the check's run, whether that one is named by then or not.
#[test]
fn a_late_report_of_a_run_that_ended_well_before_the_asking_is_known_too() {
    let (_folder, app, clock) = fleet("rested");
    let own = up(41, 1);
    heard(&app, Some(&own));
    clock.pass(1);
    heard(&app, None);
    clock.pass(20);
    asked(&app);
    let process = || VariantRun::kept(&slot(&app)).unwrap().process.and_then(|named| named.pid);
    for (node, passes, pid) in [(&own, None, None), (&up(42, 3), Some(3), Some(42)), (&own, Some(3), Some(42))] {
        clock.pass(5);
        assert_eq!((heard(&app, Some(node)), process()), ((passes, true), pid), "{node}");
    }
    assert!(!VariantRun::kept(&slot(&app)).unwrap().unsure);
}

/// One check of a build is over and the next asks for other passes: the run of the first is one before that of the second, and a late report of it no more
/// takes the record away than one of the build's own.
#[test]
fn a_late_report_of_the_last_check_s_run_is_no_word_on_the_next() {
    let (_folder, app, clock) = fleet("two-checks");
    asked(&app);
    clock.pass(5);
    assert_eq!(heard(&app, Some(&up(42, 4))), (Some(3), true));
    clock.pass(5);
    stopped(&app);
    heard(&app, None);
    VariantRun::asked(&app, CELL, CheckRun::Passes(4), || Ok(json!({"ok": true}))).unwrap();
    assert_eq!(heard(&app, Some(&up(42, 8))), (None, true));
    clock.pass(1);
    assert_eq!(heard(&app, Some(&up(43, 1))), (Some(4), true));
    clock.pass(30);
    assert_eq!(heard(&app, Some(&up(42, 9))), (Some(4), true));
    clock.pass(60);
    assert_eq!(heard(&app, Some(&up(43, 92))), (Some(4), true));
}

/// A start that comes to no process fails in the same words each time. Those words are the check's run's, and no late ones of the start before it: only
/// the note of a crash tells one fall from another.
#[test]
fn the_same_failure_again_is_heard_at_once() {
    let unmade = json!({"running": false, "phase": "error", "lastError": "no file"});
    let (_folder, app, clock) = fleet("same-words");
    heard(&app, Some(&unmade));
    asked(&app);
    clock.pass(1);
    assert_eq!(heard(&app, Some(&json!({"running": false, "phase": "loading"}))), (Some(3), true));
    clock.pass(1);
    assert_eq!(heard(&app, Some(&unmade)), (Some(3), true));
    let failed =
        app.admin.read(|doc| AssemblyRuns::node(&doc["topology"]["hosts"]["box"], CELL).is_some_and(AssemblyRuns::failed));
    assert!(failed, "the check hears that its model did not start");
}

/// A report sampled before the stop of a check's run comes after it, by when the slot keeps no such run. It is of that run still: nothing of it is
/// measured, marked or said to have fallen as the build's own. A run that comes after the stop is the build's from its first word. Each row says what
/// came before the stop, whether the machine was asked for the next run since, after how many seconds what report comes, and whether it is read.
#[test]
fn a_report_that_is_older_than_the_stop_of_a_check_s_run_says_nothing_of_the_build() {
    let loading = || json!({"running": false, "phase": "loading"});
    let unmade = |words: &str| json!({"running": false, "phase": "error", "lastError": words});
    type Row = (&'static str, Option<Value>, bool, i64, Value, bool);
    let ways: Vec<Row> = vec![
        ("its process", Some(up(42, 4)), false, 1, measured(42, 1_008, 90.0), false),
        ("its process, and the next is asked", Some(up(42, 4)), true, 1, measured(42, 1_008, 90.0), false),
        ("its process, 59 s late", Some(up(42, 4)), true, 59, up(42, 63), false),
        ("the next process", Some(up(42, 4)), true, 1, measured(43, 1_008, 5.0), true),
        ("a process nobody asked for", Some(up(42, 4)), false, 1, up(43, 1), true),
        ("its first process", None, false, 1, up(42, 1), false),
        ("the first process of the next", None, true, 1, up(42, 1), true),
        ("its files", Some(loading()), false, 1, loading(), false),
        ("the files of the next", Some(loading()), true, 1, loading(), true),
        ("its fall", Some(fell("t1")), false, 1, fell("t1"), false),
        ("its fall, and the next is asked", Some(fell("t1")), true, 1, fell("t1"), false),
        ("a fall nobody heard before the stop", Some(up(42, 4)), false, 1, fell("t1"), false),
        ("a fall of the next", Some(fell("t1")), true, 1, fell("t2"), true),
        ("a fall of the next, where it had none", Some(up(42, 4)), true, 1, fell("t1"), true),
        ("a start that came to no process", Some(unmade("no file")), true, 1, unmade("no file"), false),
        ("another word of one", Some(unmade("no file")), true, 1, unmade("no port"), true),
        ("a fall a minute after", Some(fell("t1")), false, 61, fell("t1"), true),
        ("the run before it", Some(up(42, 4)), false, 1, measured(41, 940, 4.0), false),
        ("the run before it, and the next is asked", Some(up(42, 4)), true, 1, up(41, 1), false),
        ("the run before it, where nobody named it", None, true, 1, up(41, 1), false),
        ("the number of that one a minute after", Some(up(42, 4)), true, 61, up(41, 1), true),
    ];
    for (at, (way, before, next, seconds, late, read)) in ways.into_iter().enumerate() {
        let (_folder, app, clock) = fleet(&format!("late-{at}"));
        heard(&app, Some(&measured(41, 940, 4.0)));
        clock.pass(1);
        heard(&app, None);
        asked(&app);
        clock.pass(5);
        if let Some(before) = &before {
            assert_eq!(heard(&app, Some(before)), (Some(3), true), "{way}");
        }
        let own = |app: &App| ["lastRun", "peak", "runs"].map(|key| slot(app)[key].clone());
        let is = own(&app);
        stopped(&app);
        let said = |app: &App| {
            let node = app.admin.read(|doc| AssemblyRuns::node(&doc["topology"]["hosts"]["box"], CELL).cloned());
            node.is_some_and(|node| AssemblyRuns::up(&node) || AssemblyRuns::failed(&node))
        };
        assert_eq!((says(&app), said(&app)), ((None, false), false), "{way}: the machine said that it stopped");
        if next {
            VariantRun::followed(&app, CELL);
        }
        clock.pass(u64::try_from(seconds).unwrap());
        assert_eq!(heard(&app, Some(&late)), (None, false), "{way}");
        assert_eq!((said(&app), own(&app) != is), (read, read), "{way}");
        clock.pass(1);
        heard(&app, None);
        let left = app.admin.read(|doc| doc["topology"]["hosts"]["box"].to_string().contains("checkStopped"));
        assert!(!left, "{way}: a younger report has no word of it");
    }
}

/// A run of the build's own that its machine names still as the check's comes and goes ends as it is heard.
#[test]
fn the_end_of_the_build_s_own_run_is_heard_past_a_check_s_run_nobody_named() {
    let (_folder, app, clock) = fleet("unnamed");
    heard(&app, Some(&measured(41, 940, 4.0)));
    asked(&app);
    stopped(&app);
    clock.pass(5);
    heard(&app, Some(&up(42, 2)));
    assert_eq!(slot(&app)["runs"]["state"], "running", "a late word of the check's run is no word on the own one");
    clock.pass(5);
    heard(&app, None);
    assert_eq!(slot(&app)["runs"], json!({"state": "stopped", "stoppedAt": 1_010}));
}

/// The failure a machine says of the start before is said until it takes the next one, and is no word on that one.
#[test]
fn the_failure_of_the_start_before_is_not_of_this_run() {
    let (_folder, app, clock) = fleet("fell-before");
    heard(&app, Some(&fell("t0")));
    asked(&app);
    clock.pass(1);
    assert_eq!(heard(&app, Some(&fell("t0"))), (None, true));
    clock.pass(1);
    assert_eq!(heard(&app, Some(&fell("t1"))), (Some(3), true), "it fell anew: this one did");
    clock.pass(1);
    assert_eq!(heard(&app, Some(&fell("t1"))), (Some(3), true));
}

/// A document of another day comes in the place of this one while the check goes on (#772).
#[test]
fn a_run_of_a_check_goes_over_into_the_document_of_another_day() {
    let (_folder, app, clock) = fleet("another-day");
    let day = app.admin.read(crate::store::base::Document::clone);
    asked(&app);
    clock.pass(5);
    heard(&app, Some(&up(42, 4)));
    let now = app.admin.read(crate::store::base::Document::clone);
    let passes = |doc: &crate::store::base::Document| {
        VariantRun::kept(&doc["topology"]["serverSlots"][CELL]).and_then(|run| run.run.count())
    };
    let (mut brought, mut back) = (day.clone(), now.clone());
    RunEngine::stay(&mut brought, &now, &BTreeSet::new());
    RunEngine::stay(&mut back, &day, &BTreeSet::new());
    assert_eq!((passes(&brought), passes(&back)), (Some(3), None));
}

/// What the machine is asked and what it answers.
#[derive(Default)]
struct Told {
    /// The orders: the path, and what was sent with it.
    orders: Vec<(String, Value)>,
    /// Its word on the next start, where it takes none: the status and the body.
    refusal: Option<(&'static str, Value)>,
    /// The process it runs.
    pid: Option<i64>,
    /// Whether the file of the controller said a check's run as the start was asked.
    on_disk: Vec<bool>,
    /// What somebody else does while it stops the cell next.
    amid_stop: Option<Box<dyn Fn() + Send>>,
}

/// The machine `box` with a scout that starts and stops its one cell, and starts it at its boot.
fn machine(app: &Arc<App>) -> (StandIn, Arc<Mutex<Told>>) {
    let told = Arc::new(Mutex::new(Told::default()));
    let (heard, file) = (Arc::clone(&told), app.paths.admin_state_file.clone());
    let scout = StandIn::scout("box", move |request| {
        let path = request.split_whitespace().nth(1).unwrap_or_default().split('?').next().unwrap_or_default().to_string();
        let body =
            request.split_once("\r\n\r\n").map_or(Value::Null, |(_, body)| serde_json::from_str(body).unwrap_or(Value::Null));
        let mut told = heard.lock().unwrap();
        let ok = |said: Value| StandIn::answer("200 OK", "Content-Type: application/json\r\n", said.to_string().as_bytes());
        if path != "/api/state" {
            told.orders.push((path.clone(), body));
        }
        match path.as_str() {
            "/api/state" => {
                let node =
                    told.pid.map(|pid| json!({"id": CELL, "running": true, "phase": "running", "pid": pid, "uptimeSec": 0}));
                let first = node.clone().unwrap_or_else(|| json!({"running": false, "phase": "idle"}));
                ok(json!({"host": {"id": "box", "name": "box"}, "controllerUrl": "http://controller.test", "autostart": [CELL],
                          "llamaNodes": node.into_iter().collect::<Vec<_>>(), "llamaNode": first}))
            }
            "/api/llama-node/start" => {
                told.on_disk.push(std::fs::read_to_string(&file).is_ok_and(|kept| kept.contains("variantRun")));
                if let Some((status, body)) = told.refusal.take() {
                    return StandIn::answer(status, "Content-Type: application/json\r\n", body.to_string().as_bytes());
                }
                told.pid = Some(told.pid.unwrap_or(40) + 1);
                ok(json!({"ok": true, "port": 22_100}))
            }
            "/api/llama-node/stop" => {
                told.pid = None;
                if let Some(does) = told.amid_stop.take() {
                    does();
                }
                ok(json!({"ok": true}))
            }
            _ => ok(json!({"ok": true, "autostart": [CELL]})),
        }
    });
    let report =
        json!({"host": {"id": "box", "name": "box"}, "agentUrl": scout.address(), "autostart": [CELL], "llamaNodes": []});
    FleetReads::of(app).record(&report, false).unwrap();
    (scout, told)
}

fn start(app: &App) -> Result<Value, AppError> {
    CellOps::of(app).start_passes(CELL, &OtherPasses { run: CheckRun::Passes(3), words: Some("--loop-passes 3".to_string()) })
}

/// The machine is given the line with the passes asked, and the build keeps the settings and the boot it had. The next start goes by the saved line.
#[test]
fn a_start_with_a_check_s_passes_changes_nothing_of_the_build() {
    let (_folder, app, _clock) = fleet("orders");
    let (_scout, told) = machine(&app);
    let kept = |app: &App| {
        let mut slot = slot(app);
        ["variantRun", "runs", "runsOn", "runSettings"].iter().for_each(|key| drop(Coerce::take(&mut slot, key)));
        slot
    };
    // The passes in the line of each order of `path`; the request a machine keeps for its boot is inside its order.
    let lines = |path: &str| -> Vec<String> {
        let told = told.lock().unwrap();
        let requests = told.orders.iter().filter(|(said, _)| said == path).map(|(_, body)| body.get("payload").unwrap_or(body));
        let line = |request: &Value| Coerce::text(request.get("command"));
        requests.map(|said| line(said).split("--loop-passes ").nth(1).unwrap_or("none").chars().take(1).collect()).collect()
    };
    let before = kept(&app);
    assert_eq!(start(&app).unwrap()["ok"], true);
    assert_eq!(lines("/api/llama-node/start"), ["3"]);
    assert_eq!(lines("/api/llama-node/autostart"), ["2"], "the machine keeps for its boot what it was started with last");
    assert_eq!(told.lock().unwrap().on_disk, [true], "a controller stopped as it asks leaves its word");
    assert_eq!(says(&app), (Some(3), true));
    let fields = AssemblyFields::read(&app.runners).unwrap();
    let of_check = slot(&app);
    let waits = app.admin.read(|doc| RunEngine::restart_pending(doc, &fields, &of_check));
    assert_eq!(waits, Some(false), "the check kept the saved settings");
    assert_eq!(kept(&app), before, "nothing of the build is written");
    let act = |action: &str| CellOps::of(&app).act(&json!({"cellId": CELL, "action": action}), true).unwrap();
    assert_eq!(act("restart")["ok"], true);
    assert_eq!(lines("/api/llama-node/start"), ["3", "2"], "a person's restart goes by the saved line");
    assert_eq!(says(&app), (None, false));
    start(&app).unwrap();
    assert_eq!(says(&app), (Some(3), true));
    assert_eq!(act("stop")["ok"], true);
    assert_eq!(says(&app), (None, false), "the run was stopped, and the slot keeps none");
    // Its machine would say of a start that the cell runs already: the check's run goes first.
    start(&app).unwrap();
    told.lock().unwrap().orders.clear();
    assert_eq!(act("start")["ok"], true);
    let asked: Vec<String> = told.lock().unwrap().orders.iter().map(|(path, _)| path.clone()).collect();
    assert_eq!(asked, ["/api/llama-node/stop", "/api/llama-node/start"]);
    assert_eq!((lines("/api/llama-node/start"), says(&app)), (vec!["2".to_string()], (None, false)));
    told.lock().unwrap().orders.clear();
    assert_eq!(act("start")["ok"], true);
    assert_eq!(
        lines("/api/llama-node/stop"),
        [] as [&str; 0],
        "negative: a run of the build's own is its machine's to refuse for"
    );
}

/// A machine that refused started nothing. One that did not answer may have, and its next reports say it.
#[test]
fn a_refused_start_leaves_no_record_and_an_unanswered_one_does() {
    let (_folder, app, clock) = fleet("refused");
    let (scout, told) = machine(&app);
    let refuse = |status, body: Value| told.lock().unwrap().refusal = Some((status, body));
    refuse("409 Conflict", json!({"error": "no room"}));
    assert!(start(&app).unwrap_err().message.contains("no room"));
    assert_eq!(says(&app), (None, false));
    refuse("200 OK", json!({"ok": false, "error": "no room"}));
    assert_eq!(start(&app).unwrap()["ok"], false);
    assert_eq!(says(&app), (None, false), "negative: an answer that says no is no start either");
    start(&app).unwrap();
    let run = VariantRun::kept(&slot(&app)).unwrap();
    clock.pass(5);
    refuse("409 Conflict", json!({"error": "it runs already", "underWay": true, "phase": "running"}));
    start(&app).unwrap_err();
    assert_eq!(VariantRun::kept(&slot(&app)), Some(run), "the run it refused for is the one of before");
    VariantRun::over(&app, CELL);
    drop(scout);
    start(&app).unwrap_err();
    assert!(says(&app).1, "nobody said that it did not start");
}

/// After the stop of a check's run the machine is asked for the next one, by the saved line and refused, or for another check. What falls then is that one,
/// and not the run that stopped.
#[test]
fn a_fall_after_the_next_start_was_asked_is_of_that_start() {
    // What the machine at `address` says of the cell next, and whether its record says that the cell fell.
    let falls = |app: &App, address: &str| {
        let mut node = fell("t1");
        Coerce::put(&mut node, "id", json!(CELL));
        let report = json!({"host": {"id": "box", "name": "box"}, "agentUrl": address, "llamaNodes": [node]});
        FleetReads::of(app).record(&report, false).unwrap();
        let failed = |doc: &crate::store::base::Document| {
            AssemblyRuns::node(&doc["topology"]["hosts"]["box"], CELL).is_some_and(AssemblyRuns::failed)
        };
        (says(app), app.admin.read(failed))
    };
    let (_folder, app, clock) = fleet("next-own");
    let (scout, told) = machine(&app);
    let act = |action: &str| CellOps::of(&app).act(&json!({"cellId": CELL, "action": action}), true);
    start(&app).unwrap();
    assert_eq!(act("stop").unwrap()["ok"], true);
    clock.pass(1);
    assert_eq!(falls(&app, scout.address()), ((None, false), false), "negative: nothing was asked since");
    told.lock().unwrap().refusal = Some(("409 Conflict", json!({"error": "no room"})));
    assert!(act("start").unwrap_err().message.contains("no room"));
    clock.pass(1);
    assert_eq!(falls(&app, scout.address()), ((None, false), true));

    let (_folder, app, clock) = fleet("next-check");
    asked(&app);
    clock.pass(1);
    assert_eq!(heard(&app, Some(&up(71, 1))), (Some(3), true));
    stopped(&app);
    asked(&app);
    clock.pass(1);
    assert_eq!(falls(&app, ""), ((Some(3), true), true));
}

/// The machine takes a few seconds over a stop, and a check asks for the build meanwhile. The end of that stop is no word on the run asked for since,
/// whether the one of before was a check's or the build's own: the record stays, and the stop of that run takes it away.
#[test]
fn a_stop_takes_away_the_record_of_the_run_it_was_asked_for_and_no_other() {
    for checked in [true, false] {
        let (_folder, app, clock) = fleet(&format!("stop-own-{checked}"));
        let (_scout, told) = machine(&app);
        if checked {
            start(&app).unwrap();
        }
        clock.pass(10);
        let (asks, passes) = (Arc::clone(&app), Arc::clone(&clock));
        told.lock().unwrap().amid_stop = Some(Box::new(move || {
            passes.pass(1);
            VariantRun::asked(&asks, CELL, CheckRun::Passes(4), || Ok(json!({"ok": true}))).unwrap();
            passes.pass(2);
        }));
        let stop = || ScoutStart::of(&app).stop(&json!({"hostId": "box", "cellId": CELL})).unwrap()["ok"].clone();
        assert_eq!(stop(), json!(true));
        let run = VariantRun::now(&app, CELL).unwrap();
        assert_eq!((run.run, run.at), (CheckRun::Passes(4), 1_011), "a check's before: {checked}");
        assert_eq!((stop(), VariantRun::now(&app, CELL)), (json!(true), None), "a check's before: {checked}");
    }
}

/// Trap 7 of #778: a run with a check's passes that fell is not brought back by its machine. The boot of a machine goes by the saved line, and so does the
/// watchdog of a scout that does not say the cell fell.
#[test]
fn its_machine_does_not_bring_back_a_run_of_a_check() {
    let (_folder, app, clock) = fleet("fell");
    let (_scout, _told) = machine(&app);
    let ops = CellOps::of(&app);
    start(&app).unwrap();
    clock.pass(5);
    heard(&app, Some(&fell("t1")));
    let said = ops.start_after_fall("box", CELL);
    assert_eq!((&said["ok"], &said["refused"]), (&json!(false), &json!(true)), "{said}");
    assert!(says(&app).1, "the word on that run stays till it is stopped");
    let boot = ops.start_request("box", CELL);
    assert!(boot["request"].to_string().contains("--loop-passes 2"), "{boot}");
    assert!(!says(&app).1);
    let after = ops.start_after_fall("box", CELL);
    assert!(after["request"].to_string().contains("--loop-passes 2"), "negative: a run of the build's own comes back: {after}");
}

#[test]
fn quiet_checks_disconnect_only_the_temporary_launch_with_or_without_other_passes() {
    for count in [None, Some(3)] {
        let (_folder, app, _clock) = fleet("quiet-orders");
        let (_scout, told) = machine(&app);
        let run = CheckRun::Quiet(count);
        let other = OtherPasses { run, words: None };
        let ask = || CellOps::of(&app).start_passes(CELL, &other);
        assert!(ask().is_err(), "the machine did not report a version");
        assert!(told.lock().unwrap().orders.is_empty());
        app.admin.saving(|doc| doc["topology"]["hosts"]["box"]["scoutVersion"] = json!("99.0.0"));
        ask().unwrap();
        assert_eq!(VariantRun::kept(&slot(&app)).unwrap().run, run);
        CellOps::of(&app).act(&json!({"cellId": CELL, "action": "restart"}), true).unwrap();
        let told = told.lock().unwrap();
        let mut starts = told.orders.iter().filter(|(path, _)| path == "/api/llama-node/start").map(|(_, body)| body);
        let quiet = starts.next().unwrap();
        assert_eq!(quiet["quietCheck"], true);
        let expected = if count.is_some() { "--loop-passes 3" } else { "--loop-passes 2" };
        assert!(Coerce::text(quiet.get("command")).contains(expected));
        let normal = starts.next().unwrap();
        assert!(normal.get("quietCheck").is_none());
        assert!(Coerce::text(normal.get("command")).contains("--loop-passes 2"));
        for (_, request) in told.orders.iter().filter(|(path, _)| path == "/api/llama-node/autostart") {
            assert!(request["payload"].get("quietCheck").is_none());
        }
    }
}
