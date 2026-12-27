//! What a run its machine began by itself goes on (#793). It asks this controller first, and goes by the answer. Where nobody answers, its watchdog starts the
//! process that fell as it ran, whatever is saved since.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;

/// A node its watchdog looked at after `falls` falls, the last of them at `t<falls>`.
fn after(falls: i64, mut node: Value) -> Option<Value> {
    Coerce::put(
        &mut node,
        "crash",
        json!({"count": falls, "at": format!("t{falls}"), "reason": "exit code 3", "failedInRow": 1}),
    );
    Some(node)
}

/// The run of process `pid` that its watchdog started after `falls` falls.
fn raised(pid: i64, falls: i64) -> Option<Value> {
    after(falls, up(pid).unwrap())
}

/// The process fell and its watchdog has not looked at that: `falls` were before.
fn just_fell(falls: i64) -> Option<Value> {
    let node = json!({"running": false, "phase": "error", "lastError": "exit code 3", "crashed": true});
    if falls == 0 { Some(node) } else { after(falls, node) }
}

/// The build ran on a window of 4096 and engine ID E1, and 8192 and E2 are saved since.
fn changed(name: &str) -> (TestFolder, Arc<App>, Arc<HandClock>) {
    let (folder, app, clock) = fleet(name);
    window(&app, "4096");
    heard(&app, up(41));
    window(&app, "8192");
    put_on(&app, "E2");
    assert_eq!(waits(&app), Some(true));
    clock.pass(300);
    (folder, app, clock)
}

fn on(number: &str, key: &str, version: &str, at: i64) -> Value {
    json!({"number": number, "rowId": key, "engine": "sierra", "version": version, "at": at})
}

fn told(app: &App, host: &str) {
    RunEngine::told(app, (host, CELL), RunEngine::of_sent(app, &slot(app)));
}

#[test]
fn a_process_its_machine_raised_while_nobody_answered_runs_on_what_it_ran_on() {
    // The machine was silent all along, or its word of the fall came before the silence: with what its watchdog makes of the fall, or before it looked.
    let falls: [&[Option<Value>]; 4] =
        [&[], &[after(1, fell("t1").unwrap())], &[just_fell(0)], &[just_fell(0), after(1, fell("t1").unwrap())]];
    for (at, words) in falls.iter().enumerate() {
        let (_folder, app, clock) = changed(&format!("run-raised-{at}"));
        words.iter().for_each(|word| heard(&app, word.clone()));
        heard(&app, raised(42, 1));
        assert_eq!(waits(&app), Some(true), "{at}: 8192 is saved, and it runs on 4096");
        assert_eq!(began(&app), on("E1", OLD, "0.8.0", 1_300), "{at}");
        // It fell and was raised once more between two reports.
        clock.pass(60);
        heard(&app, raised(43, 2));
        assert_eq!((waits(&app), began(&app)), (Some(true), on("E1", OLD, "0.8.0", 1_360)), "{at}");
        // What it takes is kept for the settings it runs on.
        put_on(&app, "E1");
        heard(&app, measured(43, 1_370).map(|node| after(2, node).unwrap()));
        assert_eq!(states(&app), (json!("stale"), json!("stale")), "{at}: 8192 was never measured");
        window(&app, "4096");
        assert_eq!(
            (waits(&app), states(&app)),
            (Some(false), (json!("measured"), json!("measured"))),
            "{at}: put back, nothing waits"
        );
    }
}

#[test]
fn a_machine_that_was_answered_starts_by_the_settings_saved_then() {
    let (_folder, app, clock) = changed("run-raised-told");
    told(&app, "box");
    // Saved after the answer: the start does not have it.
    window(&app, "16384");
    heard(&app, after(1, fell("t1").unwrap()));
    heard(&app, raised(42, 1));
    assert_eq!((waits(&app), began(&app)), (Some(true), on("E2", NEW, "0.10.0", 1_300)));
    window(&app, "8192");
    assert_eq!(waits(&app), Some(false), "it runs on what it was told");
    assert_eq!(app.admin.read(|doc| doc["topology"].get("sentSettings").cloned()), None, "the answer is over with its run");
    // The next time nobody answers: as it ran, and that is what it was told.
    window(&app, "4096");
    clock.pass(60);
    heard(&app, raised(43, 2));
    assert_eq!((waits(&app), began(&app)), (Some(true), on("E2", NEW, "0.10.0", 1_360)));
    window(&app, "8192");
    assert_eq!(waits(&app), Some(false));
}

/// A machine that lost its power starts the build by the request it kept, and the last save is in it.
#[test]
fn a_run_of_a_boot_nobody_answered_is_of_the_settings_saved_now() {
    let (_folder, app, _clock) = changed("run-raised-boot");
    heard(&app, up(42));
    assert_eq!((waits(&app), began(&app)), (Some(false), on("E2", NEW, "0.10.0", 1_300)), "no fall is counted: nobody raised it");
}

#[test]
fn a_raised_run_nothing_is_kept_of_is_taken_by_the_settings_saved_now() {
    let (_folder, app, _clock) = fleet("run-raised-unknown");
    window(&app, "4096");
    heard(&app, raised(42, 1));
    assert_eq!((waits(&app), began(&app)), (Some(false), on("E1", OLD, "0.8.0", 1_000)));
}

/// The answer is of one build on one machine.
#[test]
fn what_one_machine_was_told_of_a_build_says_nothing_of_another() {
    const OTHER: &str = "c9a1b2c3d";
    let (_folder, app, _clock) = changed("run-raised-other");
    app.admin.saving(|doc| {
        let mut other = Topology::of(doc).slot(CELL);
        Coerce::put(&mut other, "id", json!(OTHER));
        Topology::of(doc).put_slot(OTHER, other);
    });
    told(&app, "far");
    RunEngine::told(&app, ("box", OTHER), RunEngine::of_sent(&app, &slot(&app)));
    let node = |id: &str| {
        let mut node = raised(42, 1).unwrap();
        Coerce::put(&mut node, "id", json!(id));
        node
    };
    let report = json!({"host": {"id": "box", "name": "box"}, "llamaNodes": [node(OTHER), node(CELL)]});
    FleetReads::of(&app).record(&report, false).unwrap();
    let number = |id: &str| app.admin.change(|doc| Topology::of(doc).slot(id))["runsOn"]["number"].clone();
    assert_eq!((number(OTHER), number(CELL)), (json!("E2"), json!("E1")));
    assert_eq!(waits(&app), Some(true));
}
