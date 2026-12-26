//! What the strip reads: the versions, how the moved builds do, what is hidden.

use super::*;
use crate::fleet::start_refusal::StartRefusal;

fn states(yard: &Yard) -> Vec<String> {
    yard.told()["last"]["builds"].as_array().unwrap().iter().map(|build| Coerce::text(build.get("state"))).collect()
}

/// A report of machine `box` that names build `cell` as `said`.
pub(super) fn heard(yard: &Yard, cell: &str, said: Value) {
    reported(yard, vec![(cell, said)]);
}

/// A report of machine `box` that names each of `builds` as it is said.
pub(super) fn reported(yard: &Yard, builds: Vec<(&str, Value)>) {
    let named = |(cell, mut node): (&str, Value)| {
        Coerce::put(&mut node, "id", json!(cell));
        node
    };
    let nodes: Vec<Value> = builds.into_iter().map(named).collect();
    let list = yard.app.admin.change(|doc| Topology::of(doc).hosts()["box"]["installedEngines"].clone());
    let report =
        json!({"host": {"id": "box", "name": "Box"}, "scoutVersion": "2.80.0", "installedEngines": list, "llamaNodes": nodes});
    FleetReads::of(&yard.app).record(&report, false).unwrap();
}

pub(super) fn ready(pid: i64, at: i64) -> Value {
    json!({"running": true, "phase": "running", "pid": pid, "ready": {"at": at, "healthSeconds": 2.0, "vramMiB": [], "ramMiB": 10}})
}

#[test]
fn each_version_says_its_engine_ids_its_folders_and_who_is_on_it() {
    let yard = Yard::new("moves-told");
    yard.app.admin.saving(|doc| {
        // A folder nobody named an engine ID for, and an engine ID whose folder no machine has.
        let mut topology = Topology::of(doc);
        let list = topology.hosts()["box"]["installedEngines"].as_array_mut().unwrap();
        list.push(json!({"engine": "sierra", "version": "0.7.0", "state": "installed", "path": "/x/0.7.0", "sizeBytes": 70}));
        doc["engineIds"]["ids"].as_array_mut().unwrap().push(Yard::id("E4", "0.5.0", 4));
        doc["engineIds"]["next"] = json!(5);
    });
    let told = yard.told();
    let id = |number: &str| json!({"number": number, "rowId": Yard::key(number), "name": null, "offers": 0, "refusal": null});
    let folder = |bytes: i64| json!({"hostId": "box", "name": "Box", "online": true, "state": "installed", "bytes": bytes});
    let build = |cell: &str, name: &str, number: &str| json!({"cellId": cell, "name": name, "hostId": "box", "running": false, "number": number});
    assert_eq!(
        yard.version("0.8.0"),
        json!({"version": "0.8.0", "ids": [id("E1")], "folders": [folder(300)],
               "builds": [build(NIGHT, "Night shift", "E1"), build(DAY, "Day shift", "E1")], "runs": [], "named": [], "left": []})
    );
    assert_eq!(
        yard.version("0.7.0"),
        json!({"version": "0.7.0", "ids": [], "folders": [folder(70)], "builds": [], "runs": [], "named": [], "left": []})
    );
    assert_eq!(
        yard.version("0.5.0"),
        json!({"version": "0.5.0", "ids": [id("E4")], "folders": [], "builds": [], "runs": [], "named": [], "left": []})
    );
    assert_eq!((told["last"].clone(), told["removal"].clone(), told["hidden"].clone()), (Value::Null, Value::Null, Value::Null));
    yard.clock.pass(100_000);
    assert_eq!(yard.version("0.8.0")["folders"][0]["online"], json!(false), "a machine that says nothing for a day is off");
}

/// Attention point 4: an engine ID of the package's version stands on the version its package pins, with those that name that version themselves.
#[test]
fn an_engine_id_of_the_package_stands_on_the_version_it_pins() {
    let yard = Yard::new("moves-told-package");
    let pin = yard.app.runners.plan("moonshine").unwrap().version().to_string();
    yard.app.admin.saving(|doc| {
        let ids = doc["engineIds"]["ids"].as_array_mut().unwrap();
        ids.push(json!({"number": "E4", "name": null, "engine": "moonshine", "version": {"kind": "package"}, "place": 4}));
        ids.push(
            json!({"number": "E5", "name": null, "engine": "moonshine", "version": {"kind": "exact", "value": pin}, "place": 5}),
        );
        doc["engineIds"]["next"] = json!(6);
    });
    let said = yard.moves().state().unwrap();
    let engine = said["engines"].as_array().unwrap().iter().find(|engine| engine["engine"] == "moonshine").unwrap();
    let versions = engine["versions"].as_array().unwrap();
    assert_eq!(
        (versions.len(), versions[0]["version"].as_str(), versions[0]["ids"].as_array().unwrap().len()),
        (1, Some(pin.as_str()), 2)
    );
}

/// «Started» is a run that got ready on the new version: not the process that goes on from the old one, whenever it gets ready, and not a run of the
/// new version from before the move.
#[test]
fn a_build_is_started_once_it_got_ready_on_the_new_version() {
    let yard = Yard::new("moves-started");
    yard.put_on(DAY, "E2");
    heard(&yard, DAY, ready(40, 90));
    assert_eq!(yard.slot(DAY)["lastRun"]["engine"], "E2", "the condition: it ran on the new version once");
    yard.put_on(DAY, "E1");
    heard(&yard, NIGHT, json!({"running": true, "phase": "loading", "pid": 41}));
    yard.moved(&[NIGHT, DAY]);
    assert_eq!(states(&yard), ["waits", "waits"]);
    heard(&yard, NIGHT, ready(41, 95));
    assert_eq!(states(&yard), ["waits", "waits"], "the process of before the move got ready: it is the old version");
    assert_eq!(yard.version("0.8.0")["runs"][0]["cellId"], NIGHT, "and holds the old version's folder");
    yard.clock.pass(5);
    heard(&yard, NIGHT, ready(42, 100));
    assert_eq!(states(&yard), ["started", "waits"]);
    heard(
        &yard,
        NIGHT,
        json!({"running": false, "phase": "error", "lastError": "exit code 3", "crash": {"count": 1, "at": "t1", "reason": "exit code 3"}}),
    );
    assert_eq!(states(&yard), ["started", "waits"], "it got ready there once");
}

/// A start that failed there, said by whoever knows: the machine, the start refused before it, the on-demand group. What failed before the move says
/// nothing of the new version.
#[test]
fn a_build_that_did_not_start_is_said_with_why() {
    let fall = |at: &str| json!({"running": false, "phase": "error", "lastError": "no such flag", "crash": {"count": 1, "at": at, "reason": "x"}});
    let refusal = AppError::with_status("no room on the card", 409).said("cardFull", [("card", "0")]);
    let yard = Yard::new("moves-failed");
    heard(&yard, NIGHT, fall("t1"));
    yard.change(DAY, |slot| StartRefusal::keep(slot, &refusal, 4_990));
    yard.app.on_demand.swaps().entry("g1".to_string()).or_default().record_failure(
        DAWN,
        "it did not get ready".to_string(),
        4_990.0,
    );
    yard.moved(&[NIGHT, DAY, DAWN]);
    assert_eq!(states(&yard), ["waits", "waits", "waits"], "all three failed on the old version");
    yard.clock.pass(10);
    heard(&yard, NIGHT, fall("t2"));
    yard.change(DAY, |slot| StartRefusal::keep(slot, &refusal, 5_010));
    yard.app.on_demand.swaps().entry("g1".to_string()).or_default().record_failure(
        DAWN,
        "it did not get ready".to_string(),
        5_010.0,
    );
    let builds = yard.told()["last"]["builds"].clone();
    assert_eq!(states(&yard), ["failed", "failed", "failed"]);
    assert_eq!(builds[0]["why"], json!({"error": "no such flag"}));
    assert_eq!(
        (builds[1]["why"]["key"].clone(), builds[1]["why"]["error"].clone()),
        (json!("cardFull"), json!("no room on the card"))
    );
    assert_eq!(builds[2]["why"], json!({"error": "it did not get ready"}));
}

/// It fell in a group that did not let its machine bring it back. The machine writes that behind the reason, in English and by numbers: the strip says the reason.
#[test]
fn a_fall_in_a_group_is_said_by_its_reason_alone() {
    let yard = Yard::new("moves-fell-in-group");
    yard.moved(&[NIGHT]);
    yard.clock.pass(10);
    let down = format!("the on-demand group g1 has no place for {NIGHT} now");
    let refused = json!({"error": down, "key": "onDemandStartAfterFall", "params": {"cell": NIGHT, "group": "g1"}});
    let note = json!({"count": 1, "at": "t1", "gaveUp": true, "reason": "no such flag", "refused": refused});
    let words = format!("no such flag — not restarting it: {down}");
    heard(&yard, NIGHT, json!({"running": false, "phase": "error", "lastError": words, "crash": note}));
    assert_eq!(states(&yard), ["failed"]);
    assert_eq!(yard.told()["last"]["builds"][0]["why"], json!({"error": "no such flag"}));
}

/// A move made in steps counts each build from its own step: what came of the first ones is not forgotten as the last one goes, and what failed on the old
/// version between the steps — or in the very second of its own — is no word of the new version.
#[test]
fn each_build_is_counted_from_the_moment_it_was_moved() {
    let refusal = AppError::with_status("no room on the card", 409).said("cardFull", [("card", "0")]);
    let yard = Yard::new("moves-steps");
    yard.put_on(NEW, "E1");
    let group_failed = |cell: &str, at: f64| {
        let mut swaps = yard.app.on_demand.swaps();
        swaps.entry("g1".to_string()).or_default().record_failure(cell, "it did not get ready".to_string(), at);
    };
    group_failed(NIGHT, 5_000.0);
    yard.moved(&[NIGHT, DAY, DAWN]);
    assert_eq!(states(&yard), ["waits", "waits", "waits"]);
    yard.clock.pass(10);
    let fall = json!({"running": false, "phase": "error", "lastError": "no such flag", "crash": {"count": 1, "at": "t1", "reason": "x"}});
    heard(&yard, NIGHT, fall);
    yard.change(DAY, |slot| StartRefusal::keep(slot, &refusal, 5_010));
    group_failed(DAWN, 5_010.0);
    group_failed(NEW, 5_010.0);
    yard.clock.pass(50);
    yard.moved(&[NEW]);
    assert_eq!(states(&yard), ["failed", "failed", "failed", "waits"]);
}

/// It ran on the new version once and fell, was put back on the old one by hand, and is moved now: that fall is no word of this move.
#[test]
fn a_fall_there_from_before_the_move_is_not_the_move_s() {
    let yard = Yard::new("moves-fell-before");
    yard.put_on(DAY, "E2");
    heard(
        &yard,
        DAY,
        json!({"running": false, "phase": "error", "lastError": "no such flag", "crash": {"count": 1, "at": "t1", "reason": "x"}}),
    );
    assert_eq!(yard.slot(DAY)["runsOn"]["number"], "E2", "the condition: its start on the new version failed");
    yard.put_on(DAY, "E1");
    yard.clock.pass(10);
    yard.moved(&[DAY]);
    assert_eq!(states(&yard), ["waits"]);
}

/// A record of a machine that waits for a person names no engine and starts nothing: it is no build of the engine that a build without settings runs.
#[test]
fn a_record_that_waits_is_no_build_of_any_version() {
    use crate::fleet::server_cells::KeptCells;
    let yard = Yard::new("moves-record-waits");
    let engine = crate::domain::runner::RunnerRegistry::runner_id(&crate::domain::build_fields::BuildFields::new());
    yard.app.admin.saving(|doc| {
        let mut first = Yard::id("E4", "1.0.0", 4);
        (first["engine"], first["launch"]) = (json!(engine), Value::Null);
        doc["engineIds"]["ids"].as_array_mut().unwrap().push(first);
        doc["engineIds"]["next"] = json!(5);
    });
    let request = json!({"config": {"RUNNER": "sierra"}, "modelPath": "m.gguf", "engineId": "E999"});
    KeptCells::of(&yard.app).adopt("box", Some(&json!({"c9a1b2c3d": request}))).unwrap();
    assert!(KeptCells::waits(&yard.slot("c9a1b2c3d")), "the condition: it waits: {}", yard.slot("c9a1b2c3d"));
    let said = yard.moves().state().unwrap();
    let engine = said["engines"].as_array().unwrap().iter().find(|one| one["engine"] == json!(engine)).unwrap();
    assert_eq!(engine["versions"][0]["builds"], json!([]));
}

/// The builds that went from a version and have not started elsewhere yet: with its folder gone, one that does not start has no way back.
#[test]
fn a_version_names_the_builds_that_went_from_it_and_did_not_start_yet() {
    let yard = Yard::new("moves-left");
    let left = |version: &str| yard.left(version);
    let runs = |version: &str| yard.version(version)["runs"].as_array().unwrap().len();
    // Its machine measures no run: that it got ready nobody says.
    heard(&yard, DAWN, json!({"running": true, "phase": "running", "pid": 39}));
    yard.put_on(DAWN, "E2");
    assert_eq!((runs("0.6.0"), left("0.6.0").len()), (1, 0), "its process goes on from the old one: that is said of it, once");
    heard(&yard, DAWN, json!({"running": false}));
    assert_eq!((runs("0.6.0"), left("0.6.0")), (0, vec![DAWN.to_string()]), "put there by hand after it ran on the old one");
    yard.app.admin.saving(|doc| {
        let mut other = Yard::id("E4", "1.0.0", 4);
        other["engine"] = json!("tango");
        doc["engineIds"]["ids"].as_array_mut().unwrap().push(other);
        doc["engineIds"]["next"] = json!(5);
    });
    yard.put_on(DAWN, "E4");
    assert_eq!(left("0.6.0"), Vec::<String>::new(), "of another engine now: no start of it here is waited for");
    yard.moved(&[NIGHT, DAY]);
    assert_eq!(left("0.8.0"), [NIGHT, DAY], "neither ran since this is kept: the move says it");
    yard.clock.pass(5);
    heard(&yard, NIGHT, ready(42, 100));
    assert_eq!(left("0.8.0"), [DAY]);
}

/// The fall `at` of a build that did not get ready.
fn fall(at: &str) -> Value {
    json!({"running": false, "phase": "error", "lastError": "exit code 3", "crash": {"count": 1, "at": at, "reason": "exit code 3"}})
}

/// Version `version` of the engine whole on the machine.
fn install(yard: &Yard, version: &str) {
    let row =
        json!({"engine": "sierra", "version": version, "state": "installed", "path": format!("/x/{version}"), "sizeBytes": 300});
    yard.app.admin.saving(|doc| Topology::of(doc).hosts()["box"]["installedEngines"].as_array_mut().unwrap().push(row));
}

/// The version a build last got ready on is the only one it is known to start on. It fell on the new one: the line that said so is put away, or the
/// builds are moved on, and the version it worked on still names it, until it gets ready elsewhere.
#[test]
fn a_version_names_the_builds_that_last_got_ready_on_it() {
    let yard = Yard::new("moves-left-ready");
    heard(&yard, NIGHT, ready(40, 90));
    yard.moved(&[NIGHT]);
    yard.clock.pass(5);
    heard(&yard, NIGHT, json!({"running": false}));
    heard(&yard, NIGHT, fall("t1"));
    assert_eq!(
        (states(&yard), yard.left("0.8.0")),
        (vec!["failed".to_string()], vec![NIGHT.to_string()]),
        "the condition: it fell there"
    );
    let stamp = yard.told()["stamp"].clone();
    yard.moves().strip(&json!({"engine": "sierra", "close": stamp})).unwrap();
    assert_eq!((yard.told()["last"].clone(), yard.left("0.8.0")), (Value::Null, vec![NIGHT.to_string()]), "«✕» on the line");
    install(&yard, "0.12.0");
    yard.app.admin.saving(|doc| {
        doc["engineIds"]["ids"].as_array_mut().unwrap().push(Yard::id("E4", "0.12.0", 4));
        doc["engineIds"]["next"] = json!(5);
    });
    yard.moves().go(&yard.request_to(Yard::seen("E4", "0.12.0"), &[NIGHT])).unwrap();
    assert_eq!(yard.left("0.8.0"), [NIGHT], "moved on to a newer version: it never worked on the one between");
    yard.clock.pass(5);
    heard(&yard, NIGHT, fall("t2"));
    assert_eq!(yard.left("0.8.0"), [NIGHT], "it fell on that one too");
    heard(&yard, NIGHT, ready(42, 200));
    assert_eq!((yard.left("0.8.0"), yard.left("0.10.0")), (Vec::new(), Vec::new()), "negative: it got ready on the newest");
}

/// Two engines may have a version of one name: a build that came from the other one, and last got ready there, did not leave this one's.
#[test]
fn a_build_that_last_got_ready_on_a_version_of_that_name_of_another_engine_left_nothing_here() {
    let yard = Yard::new("moves-left-other-engine");
    yard.app.admin.saving(|doc| {
        let mut tango = Yard::id("E4", "0.8.0", 4);
        tango["engine"] = json!("tango");
        doc["engineIds"]["ids"].as_array_mut().unwrap().push(tango);
        doc["engineIds"]["next"] = json!(5);
    });
    yard.put_on(NIGHT, "E4");
    heard(&yard, NIGHT, ready(40, 90));
    heard(&yard, NIGHT, json!({"running": false}));
    yard.put_on(NIGHT, "E2");
    yard.clock.pass(5);
    heard(&yard, NIGHT, fall("t1"));
    let run = yard.slot(NIGHT);
    assert_eq!(
        (&run["runsOn"]["engine"], &run["lastRun"]["began"]),
        (&json!("sierra"), &json!({"engine": "tango", "version": "0.8.0"})),
        "the condition"
    );
    assert_eq!(yard.left("0.8.0"), Vec::<String>::new());
}

/// «Reassign…» puts another version under the same engine ID: what a build last got ready on is kept by the version, not by the number.
#[test]
fn a_build_that_fell_on_the_version_its_engine_id_was_reassigned_to_still_left_the_old_one() {
    let yard = Yard::new("moves-left-reassigned");
    install(&yard, "0.12.0");
    heard(&yard, NIGHT, ready(40, 90));
    heard(&yard, NIGHT, json!({"running": false}));
    let reassign = |version: &str| {
        yard.app.admin.saving(|doc| doc["engineIds"]["ids"][0]["version"]["value"] = json!(version));
    };
    reassign("0.12.0");
    yard.clock.pass(5);
    heard(&yard, NIGHT, fall("t1"));
    assert_eq!(yard.slot(NIGHT)["runsOn"]["version"], "0.12.0", "the condition: its last run began on the new one");
    assert_eq!((yard.left("0.8.0"), yard.left("0.12.0")), (vec![NIGHT.to_string()], Vec::new()));
    heard(&yard, NIGHT, ready(41, 200));
    assert_eq!(yard.left("0.8.0"), Vec::<String>::new(), "negative: it got ready on the new one");
    heard(&yard, NIGHT, json!({"running": false}));
    reassign("0.14.0");
    yard.clock.pass(5);
    heard(&yard, NIGHT, fall("t2"));
    assert_eq!((yard.left("0.12.0"), yard.left("0.8.0")), (vec![NIGHT.to_string()], Vec::new()), "and so with the next one");
}

/// A build put elsewhere by hand after the move is no more counted, one whose old engine ID is gone has no way back, and both are said.
#[test]
fn a_moved_build_says_whether_it_can_go_back() {
    let yard = Yard::new("moves-way-back");
    yard.moved(&[NIGHT, DAY, DAWN]);
    yard.put_on(DAY, "E3");
    yard.app.admin.saving(|doc| {
        crate::domain::engine_ids::EngineIds::remove(doc, &yard.app.runners, &json!({"number": "E1"})).unwrap();
        Topology::of(doc).slots().shift_remove(DAWN);
    });
    let builds = yard.told()["last"]["builds"].clone();
    let said = |at: usize| (builds[at]["state"].clone(), builds[at]["back"].clone(), builds[at]["held"]["key"].clone());
    assert_eq!(said(0), (json!("waits"), json!(false), json!("engineMoveIdGone")));
    assert_eq!(said(1), (json!("elsewhere"), json!(false), Value::Null));
    assert_eq!((said(2), builds[2]["name"].clone()), ((json!("gone"), json!(false), Value::Null), json!("Dawn shift")));
}

/// An offer hidden by a person stays hidden for everybody, until it is shown again; a result is put away by whoever saw that very result.
#[test]
fn an_offer_is_hidden_and_a_result_is_put_away() {
    let yard = Yard::new("moves-strip");
    yard.app.admin.saving(|doc| {
        // Two engines more: one by its folder alone, one by its engine ID alone.
        let folder = json!({"engine": "tango", "version": "1.0.0", "state": "installed", "path": "/x/1.0.0", "sizeBytes": 7});
        Topology::of(doc).hosts()["box"]["installedEngines"].as_array_mut().unwrap().push(folder);
        let mut id = Yard::id("E4", "2.0.0", 4);
        id["engine"] = json!("victor");
        doc["engineIds"]["ids"].as_array_mut().unwrap().push(id);
        doc["engineIds"]["next"] = json!(5);
    });
    let empty = yard.text();
    let strip = |body: Value| yard.moves().strip(&body);
    strip(json!({"engine": "sierra", "hide": "0.10.0"})).unwrap();
    strip(json!({"engine": "tango", "hide": "1.0.0"})).unwrap();
    strip(json!({"engine": "victor", "hide": "2.0.0"})).unwrap();
    assert_eq!(yard.told()["hidden"], "0.10.0");
    strip(json!({"hide": null})).unwrap();
    assert_eq!((yard.told()["hidden"].clone(), yard.text() == empty), (Value::Null, true), "and no word of it stays");
    let seen = yard.moved(&[NIGHT])["stamp"].clone();
    yard.clock.pass(5);
    let stamp = yard.moved(&[DAY])["stamp"].clone();
    assert_eq!(Yard::refusal(strip(json!({"engine": "sierra", "close": seen}))).1, "engineMoveOver", "another move is said now");
    strip(json!({"engine": "sierra", "close": stamp})).unwrap();
    assert_eq!(yard.told()["last"], Value::Null);
    let before = yard.text();
    let nobody = json!({"engine": "zulu", "hide": "0.10.0"});
    for wrong in [json!({}), json!({"engine": "sierra"}), json!({"engine": "sierra", "hide": "../x"}), nobody] {
        assert_eq!(strip(wrong.clone()).unwrap_err().status, 400, "{wrong}");
    }
    assert_eq!(yard.text(), before, "an engine that is nowhere leaves no word in the document");
}

/// The word of the versions that went stands until somebody puts it away, hides the offer or moves builds again: then it is another matter's turn. Whoever
/// puts away one removal does not put away the next one.
#[test]
fn the_result_of_a_removal_goes_with_what_comes_after_it() {
    let yard = Yard::new("moves-removal-said");
    let went = |at: i64| {
        let removal = json!({"at": at, "done": [{"version": "0.5.0", "bytes": 7}], "left": []});
        yard.app.admin.saving(|doc| doc.insert("engineMoves".to_string(), json!({"sierra": {"removal": removal}})));
        yard.told()["stamp"].clone()
    };
    let removal = || yard.told()["removal"].clone();
    let (first, second) = (went(4_000), went(4_500));
    let close = |stamp: &Value| yard.moves().strip(&json!({"engine": "sierra", "close": stamp}));
    assert_eq!(Yard::refusal(close(&first)).1, "engineMoveOver");
    assert_eq!(removal()["at"], 4_500);
    close(&second).unwrap();
    assert_eq!(removal(), Value::Null);
    went(4_000);
    yard.moves().strip(&json!({"engine": "sierra", "hide": "0.10.0"})).unwrap();
    assert_eq!(removal(), Value::Null);
    went(4_000);
    yard.moved(&[NIGHT]);
    assert_eq!(removal(), Value::Null);
}
