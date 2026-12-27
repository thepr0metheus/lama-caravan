//! A settings file loaded while builds run (#787). It says which builds there are and how each starts next. What their processes began on the machines said, and no load starts or
//! stops one.

use super::*;
use crate::fleet::engine_moves::BuildOn;
use crate::settings::SettingsBundle;

/// The first build of the list; it stands.
const FIRST: &str = "c00000001";
/// One of another machine, on E1.
const FAR: &str = "c9a1b2c3d";

/// The caravan of `fleet` with a build before `CELL` in the list and one of machine `far`; `CELL` ran on E2 with a window of 4096 on the day of the file: it is that file's word.
fn of_another_day(name: &str, then: Option<Value>) -> (TestFolder, Arc<App>, Arc<HandClock>, Value) {
    let (folder, app, clock) = fleet(name);
    app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let ours = topology.slots().shift_remove(CELL).unwrap();
        for (id, host) in [(FIRST, "box"), (FAR, "far")] {
            let mut slot = ours.clone();
            Coerce::put(&mut slot, "id", json!(id));
            Coerce::put(&mut slot, "hostId", json!(host));
            topology.put_slot(id, slot);
        }
        topology.put_slot(CELL, ours);
    });
    saved_on(&app, "E2", "4096");
    heard(&app, then);
    let file = SettingsBundle::of(&app).export(false).unwrap();
    (folder, app, clock, file)
}

/// `CELL` is saved on engine ID `number` with this window.
fn saved_on(app: &App, number: &str, window: &str) {
    put_on(app, number);
    app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot(CELL).unwrap(), "values", json!({"window": window})));
}

fn load(app: &App, file: &Value) {
    SettingsBundle::of(app).apply(file, "").unwrap();
}

/// What the caravan says of `cell`: the version its next start takes, the one its process began on and whether it runs, as /engines and a move of the engine read them; and whether
/// the page asks for a restart.
fn says(app: &App, cell: &str) -> (String, Option<String>, bool, Value) {
    app.admin.saving(|doc| {
        for (_, record) in Topology::of(doc).hosts().iter_mut() {
            Coerce::put(record, "ip", json!("127.0.0.1"));
        }
    });
    let (next, ran, up) = app.admin.read(|doc| {
        let build = BuildOn::all(doc, &app.runners).unwrap().into_iter().find(|build| build.cell == cell).unwrap();
        (build.version.unwrap(), build.ran.and_then(|run| run.version), build.up)
    });
    let state = TopologyServer::of(app).state();
    let rows: Vec<&Value> = state["llamaServers"].as_array().unwrap().iter().filter(|row| row["cellId"] == cell).collect();
    assert_eq!(rows.len(), 1, "{cell}: {rows:?}");
    assert_eq!(rows[0]["phase"] != "stopped", up, "the page and /engines agree on whether {cell} runs: {}", rows[0]["phase"]);
    (next, ran, up, rows[0]["restartPending"].clone())
}

fn told(next: &str, ran: &str, pending: Value) -> (String, Option<String>, bool, Value) {
    (next.to_string(), Some(ran.to_string()), true, pending)
}

/// The file has the build on 0.10.0. Its process is one of 0.8.0 with a window of 8192, whatever the build did on the day of the file: the page asks for a restart and /engines names
/// 0.8.0, from the load on, before its machine says a word.
#[test]
fn a_process_goes_on_from_what_it_began_on_whatever_file_is_loaded() {
    for (at, then) in [None, measured(7, 60), fell("t0")].into_iter().enumerate() {
        let (_folder, app, clock, file) = of_another_day(&format!("loaded-runs-{at}"), then);
        saved_on(&app, "E1", "8192");
        heard(&app, measured(41, 95));
        heard_from(&app, "far", up(7));
        load(&app, &file);
        assert_eq!(says(&app, CELL), told("0.10.0", "0.8.0", json!(true)), "{at}: the machine has not said a word since");
        assert_eq!(states(&app), (json!("stale"), json!("stale")), "{at}: a window of 8192 was measured, not one of 4096");
        for _ in 0..2 {
            clock.pass(5);
            heard(&app, measured(41, 95));
            assert_eq!(says(&app, CELL), told("0.10.0", "0.8.0", json!(true)), "{at}: the same process, named again");
            assert_eq!(states(&app), (json!("stale"), json!("stale")), "{at}");
        }
        heard(&app, measured(42, 120));
        assert_eq!(says(&app, CELL), told("0.10.0", "0.10.0", json!(false)), "{at}: started again, it runs what the file says");
        assert_eq!(states(&app), (json!("measured"), json!("measured")), "{at}");
    }
}

/// The build stands now, whatever the file says of its day: the page asks for no restart of it, and says when it stopped last. What a run took is the file's word with its settings.
#[test]
fn a_build_that_stands_is_not_started_by_a_file_of_a_day_when_it_ran() {
    for (at, then) in [measured(7, 60), fell("t0")].into_iter().enumerate() {
        let (_folder, app, clock, file) = of_another_day(&format!("loaded-stands-{at}"), then);
        let was = states(&app);
        saved_on(&app, "E1", "8192");
        heard(&app, measured(41, 95));
        clock.pass(5);
        heard(&app, None);
        load(&app, &file);
        for _ in 0..2 {
            let (next, _, up, pending) = says(&app, CELL);
            assert_eq!((next.as_str(), up, pending), ("0.10.0", false, Value::Null), "{at}");
            assert_eq!(states(&app), was, "{at}: the measurement of the file's settings");
            assert_eq!(
                AssemblyRuns::last_stop(&slot(&app)),
                json!({"state": "known", "at": 1_005}),
                "{at}: its last stop is of now"
            );
            clock.pass(5);
            heard(&app, None);
        }
        heard(&app, up(42));
        assert_eq!(says(&app, CELL), told("0.10.0", "0.10.0", json!(false)), "{at}: its next start is the file's");
    }
}

/// A start was sent and the machine has not named its process yet, when a file is loaded: the process runs what was sent. A start of the file's own day is nobody's by now.
#[test]
fn a_start_the_machine_has_not_named_yet_is_of_what_was_sent() {
    let running = |port: i64| Some(json!({"running": true, "phase": "running", "pid": 81, "port": port}));
    let sent = |app: &App| RunEngine::accepted(app, ("box", CELL), RunEngine::of_sent(app, &slot(app)), &json!(28_908));
    let (_folder, app, _clock, file) = of_another_day("loaded-unnamed", None);
    saved_on(&app, "E1", "8192");
    sent(&app);
    load(&app, &file);
    heard(&app, running(28_908));
    assert_eq!(says(&app, CELL), told("0.10.0", "0.8.0", json!(true)), "sent on 0.8.0 with a window of 8192");

    let (_folder, app, _clock, _) = of_another_day("loaded-unnamed-then", None);
    sent(&app);
    let file = SettingsBundle::of(&app).export(false).unwrap();
    saved_on(&app, "E1", "8192");
    heard(&app, running(28_908));
    heard(&app, None);
    load(&app, &file);
    saved_on(&app, "E1", "2048");
    heard(&app, running(28_908));
    assert_eq!(
        says(&app, CELL),
        told("0.8.0", "0.8.0", json!(false)),
        "negative: a start of today on the port of the one of that day"
    );
}

/// The reason a start was refused on the file's day is none of a build that runs now, and the one of now stays with a build that stands.
#[test]
fn the_reason_a_start_was_refused_is_of_now() {
    let refuse = |app: &App, words: &str| {
        let error = AppError::with_status(words, 409);
        app.admin.saving(|doc| StartRefusal::keep(Topology::of(doc).find_slot(CELL).unwrap(), &error, 1_000));
    };
    let said = |app: &App| slot(app).get("startRefusal").map(|said| said["error"].clone());
    let (_folder, app, _clock, _) = of_another_day("loaded-refusal", None);
    refuse(&app, "no room on that day");
    let file = SettingsBundle::of(&app).export(false).unwrap();
    heard(&app, up(41));
    load(&app, &file);
    heard(&app, up(41));
    assert_eq!(said(&app), None, "it runs");
    heard(&app, None);
    refuse(&app, "no room now");
    load(&app, &file);
    assert_eq!(said(&app), Some(json!("no room now")));
}

/// A group reads its running assembly where it put it, not where it stood on the day of the file. One the file has in no group stands where its settings say, and one whose group
/// had other cards on that day where the file says: its next start goes on a card of that group.
#[test]
fn a_running_assembly_stays_on_the_card_its_group_put_it_on() {
    let group = |cells: Value, cards: Value| {
        json!({"g1": {"id": "g1", "hostId": "box", "sliceMinutes": 1, "waitSeconds": 10, "createdAt": 100, "cards": cards,
                      "cellIds": cells, "on": true}})
    };
    let puts = |app: &App, cells: Value, cards: Value, card: Value| {
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            topology.raw().insert(OnDemandGroups::SECTION.to_string(), group(cells, cards));
            let slot = topology.find_slot(CELL).unwrap();
            if card.is_null() {
                drop(Coerce::take(slot, OnDemandGroups::PLACED))
            } else {
                Coerce::put(slot, OnDemandGroups::PLACED, card)
            }
        });
    };
    let (ours, none, both) = (json!([CELL]), json!([]), json!([0, 1]));
    for (why, then, now, node, left) in [
        ("it runs on another card since", (&ours, &both, json!(0)), (&ours, &both, json!(1)), up(41), json!(1)),
        ("it runs by its settings, in no group", (&ours, &both, json!(0)), (&none, &both, json!(null)), up(41), json!(null)),
        ("the file has it in no group", (&none, &both, json!(null)), (&ours, &both, json!(1)), up(41), json!(null)),
        ("negative: it stands", (&ours, &both, json!(0)), (&ours, &both, json!(1)), None, json!(0)),
        (
            "its group of the file has another card",
            (&ours, &json!([0]), json!(0)),
            (&ours, &json!([1]), json!(1)),
            up(41),
            json!(0),
        ),
        ("that group put it nowhere yet", (&ours, &json!([0]), json!(null)), (&ours, &json!([1]), json!(1)), up(41), json!(null)),
        ("it runs on a pair", (&ours, &both, json!(0)), (&ours, &both, json!([0, 1])), up(41), json!([0, 1])),
        (
            "one card of its pair is not of that group",
            (&ours, &json!([0]), json!(0)),
            (&ours, &both, json!([0, 1])),
            up(41),
            json!(0),
        ),
    ] {
        let (_folder, app, _clock, _) = of_another_day("loaded-card", None);
        puts(&app, then.0.clone(), then.1.clone(), then.2);
        let file = SettingsBundle::of(&app).export(false).unwrap();
        puts(&app, now.0.clone(), now.1.clone(), now.2);
        heard(&app, node);
        load(&app, &file);
        assert_eq!(slot(&app).get(OnDemandGroups::PLACED).cloned().unwrap_or(Value::Null), left, "{why}");
    }
}

/// A caravan put up anew knows the builds and their runs by the file alone. Its machine's first report names the process of the file's day, or another.
#[test]
fn a_new_caravan_takes_the_runs_of_the_file() {
    let (_before, old, _clock, _) = of_another_day("loaded-anew-before", None);
    saved_on(&old, "E1", "8192");
    heard(&old, up(41));
    saved_on(&old, "E2", "4096");
    let file = SettingsBundle::of(&old).export(false).unwrap();
    let anew = |name: &str| {
        let folder = TestFolder::new(name);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(2_000));
        load(&app, &file);
        assert_eq!(says(&app, CELL), told("0.10.0", "0.8.0", json!(true)), "before the first report");
        (folder, app)
    };
    let (_folder, app) = anew("loaded-anew");
    heard(&app, up(41));
    assert_eq!(says(&app, CELL), told("0.10.0", "0.8.0", json!(true)), "the process of the file's day");
    let (_folder, app) = anew("loaded-anew-another");
    heard(&app, up(42));
    assert_eq!(says(&app, CELL), told("0.10.0", "0.10.0", json!(false)), "negative: another process");
}

/// A build deleted since the file's day comes back with it. Of its process, where one goes on, the file knows while it is the one of that day.
#[test]
fn a_build_that_comes_back_with_the_file_has_the_run_of_its_day_while_that_goes_on() {
    let (_folder, app, _clock, _) = of_another_day("loaded-comes-back", None);
    saved_on(&app, "E1", "8192");
    heard(&app, up(41));
    saved_on(&app, "E2", "4096");
    let file = SettingsBundle::of(&app).export(false).unwrap();
    for (now, said) in [
        (up(41), (String::from("0.10.0"), Some(String::from("0.8.0")), true, json!(true))),
        (up(42), told("0.10.0", "0.10.0", json!(false))),
        (None, (String::from("0.10.0"), Some(String::from("0.8.0")), false, Value::Null)),
    ] {
        app.admin.saving(|doc| drop(Topology::of(doc).drop_slot(CELL)));
        heard(&app, now.clone());
        load(&app, &file);
        let before = says(&app, CELL);
        assert_eq!(before.2, now.is_some(), "{now:?}: whether it runs, before the machine says a word");
        heard(&app, now.clone());
        assert_eq!(says(&app, CELL), said, "{now:?}");
    }
}

/// A file with no word of the machines, or of the builds, takes nothing of theirs and makes none.
#[test]
fn a_file_without_builds_brings_no_run() {
    let (_folder, app, _clock, mut file) = of_another_day("loaded-empty", None);
    heard(&app, up(41));
    for cut in ["serverSlots", "hosts", "topology"] {
        let content = file["files"]["admin-state"]["content"].as_object_mut().unwrap();
        if cut == "topology" {
            content.shift_remove(cut)
        } else {
            content["topology"].as_object_mut().unwrap().shift_remove(cut)
        };
        load(&app, &file);
        assert!(app.admin.read(|doc| Topology::slots_in(doc).is_none_or(Document::is_empty)), "{cut}");
    }
}
