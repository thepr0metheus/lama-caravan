//! A restart is asked for where a save changed the line its build starts by, not a field of it (#787).

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use crate::app::App;
use crate::domain::aliases::Aliases;
use crate::domain::assembly::AssemblyFields;
use crate::domain::engine_ids::EngineIds;
use crate::domain::param_groups::ParamGroups;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::reports::FleetReads;
use crate::fleet::server_cells::RunEngine;
use crate::settings::SettingsBundle;
use crate::store::topology::Topology;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::topology::server::TopologyServer;
use rules::Coerce;
use serde_json::{Value, json};
use std::sync::Arc;

const CELL: &str = "c0a1b2c3d";

/// The machine `box` with one build, on one of three engine IDs. E1 is of a runner of the program, whose builds start from the commands of their aliases. E2 is an
/// ID with a line of its own that takes those commands, E3 one whose line takes none.
fn fleet(name: &str) -> (TestFolder, Arc<App>) {
    let folder = TestFolder::new(name);
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    app.admin.saving(|doc| {
        let first = EngineIds::ensure_for_engine(doc, &app.runners, "llama-server").unwrap();
        assert_eq!(first.number, "E1");
        let own = |number: &str, key: &str, line: &str, place: i64| {
            json!({"number": number, "rowId": key, "name": null, "engine": "sierra", "version": {"kind": "exact", "value": "0.8.0"},
                   "place": place, "launch": {"command": format!("{{home}}/serve --port {{port}} --model {{model}}{line}"), "health": "/health"}})
        };
        // The seeded IDs of the other engines go: what a test reads of the document is these three.
        let seeded = doc["engineIds"]["ids"].as_array().unwrap().iter().find(|row| row["number"] == "E1").cloned().unwrap();
        let rows = [seeded, own("E2", "r-00000000000000b2", " {commands}", 2), own("E3", "r-00000000000000b3", "", 3)];
        doc.insert("engineIds".to_string(), json!({"next": 4, "ids": rows}));
        let groups: serde_json::Map<String, Value> =
            ParamGroups::seed_rows().into_iter().map(|row| (row["id"].as_str().unwrap().to_string(), row)).collect();
        doc.insert("paramGroups".to_string(), json!({"groups": groups, "order": ParamGroups::SEED}));
        let alias = |place: i64, name: &str, template: Value, command: Value| {
            json!({"id": name, "name": name, "comment": "as its command says", "group": ParamGroups::SEED[0], "place": place, "role": null, "template": template,
                   "commands": {"E1": command, "E2": command, "E3": command}})
        };
        let switch = json!({"type": "boolean"});
        doc.insert(
            "paramEntries".to_string(),
            json!({
                "u-ctx": alias(1, "u-ctx", json!({"type": "number", "integer": true}), json!({"words": ["--ctx", "{v}"]})),
                "u-lock": alias(2, "u-lock", switch.clone(), json!({"on": ["--lock"], "off": []})),
                "u-flash": alias(3, "u-flash", switch, json!({"on": ["--flash"], "off": ["--no-flash"]})),
            }),
        );
        assert_eq!(Aliases::rows(doc, &app.runners).map(|(rows, unread)| (rows.len(), unread)), Ok((3, 0)), "an alias that does not read writes no word");
    });
    (folder, app)
}

/// A build on engine ID `number` with these fields beside its model, and these values.
fn build(number: &str, fields: Value, values: Option<Value>) -> Value {
    let runner = if number == "E1" { "llama-server" } else { "sierra" };
    let mut config = json!({"RUNNER": runner, "MODEL_FILE": "Org/M-GGUF/Q4/m.gguf"});
    Coerce::fields(&fields).into_iter().for_each(|(key, value)| Coerce::put(&mut config, &key, value));
    let mut slot = json!({"id": CELL, "hostId": "box", "engineId": number, "config": config});
    if let Some(values) = values {
        Coerce::put(&mut slot, "values", values);
    }
    slot
}

/// One on its values.
fn of(number: &str, fields: Value, values: Value) -> Value {
    build(number, fields, Some(values))
}

/// Builds with everything a print of their run is made of, and the print release 2.2.92 kept of each: written by its program, never by this one.
fn kept_by_2_2_92() -> Vec<(&'static str, Value, &'static str)> {
    let ctx = || json!({"u-ctx": "8192"});
    let placed = json!({"MEMORY_CEILING_GB": "16", "ENV": "A=1", "DEVICE": "CUDA1,CUDA0"});
    let (named, off) = (json!({"MODEL_NAME": "night"}), json!({"u-ctx": "8192", "u-lock": false}));
    vec![
        ("no value", of("E1", json!({}), json!({})), "cb219a96f100069ae802206df0cf17dd36acb1ca6e6eff6959307a650a3bacb7"),
        ("a value", of("E1", json!({}), ctx()), "8bf26da94a733b7e8c99a9969dbcdc57851ec9f303d778eb0732357cca518bab"),
        (
            "a switch without a word for off, said off",
            of("E1", json!({}), off.clone()),
            "967349ff7ae54d71fab6dbd66010824ceffd020d329e2abe0c49fabbd4fe221d",
        ),
        (
            "the same, said on",
            of("E1", json!({}), json!({"u-ctx": "8192", "u-lock": true})),
            "bfe24f6f86110694cd04ead6aa49012547e6edbf1ffe7cda2cc74362bff0567e",
        ),
        (
            "a switch with a word for off, said off",
            of("E1", json!({}), json!({"u-ctx": "8192", "u-flash": false})),
            "487b5af822e0539977aba43b4aeb9f3f8f57a33c6145a97403b91df57caee464",
        ),
        (
            "the metrics said on",
            of("E1", json!({"ENABLE_METRICS": "1"}), ctx()),
            "b1fe66d670df2bcdf0abe6caa12081441b2233ba2bd55fcaf98c357c3a4006af",
        ),
        (
            "the metrics said off",
            of("E1", json!({"ENABLE_METRICS": "0"}), ctx()),
            "d459bc18c727315fc4b2354fe1e82cb15d2e85d0ab758cbf0dc60bf6d532b203",
        ),
        (
            "fields of before its move",
            of("E1", json!({"CTX_SIZE": "4096", "ENABLE_MLOCK": "0"}), ctx()),
            "84c7af62300d792880713bec1697da6c83bec7b784a2de6412eb0dcc11b3bd9f",
        ),
        (
            "a ceiling, an environment and cards",
            of("E1", placed, ctx()),
            "4e62be627df32d16179ddfb52acca54e5bda72ca50321ea60e3f452c4a78a1ca",
        ),
        (
            "a train",
            of("E1", json!({"trainLayout": {"projector": "ram"}}), ctx()),
            "2cf8bb7e3df43582283e76a3ae4e708ce6d3f56c37440389c99923643a608a86",
        ),
        (
            "a value of no alias",
            of("E1", json!({}), json!({"u-gone": "7"})),
            "d5a699aa57379e164524d45b433fdb80dc41f4d42947dd1e90995b64cf980ed1",
        ),
        (
            "on its fields",
            build("E1", json!({"CTX_SIZE": "4096", "ENABLE_METRICS": "1", "ENABLE_MLOCK": "0"}), None),
            "0dc5b01cfb93331d1e6e7157bd9b3ea5edffd2dc0726f9839b86cecec1437035",
        ),
        (
            "a line of its own",
            of("E2", named.clone(), off.clone()),
            "9c8413efc3ac9dd9139a6f6545911269940ade88699bc9846c70ab83a004f97f",
        ),
        ("a line that takes no value", of("E3", named, off), "043faa376c995c720b3e02abb3257dbc7ae77fa0e783ac6cc3ae966aa113bcd5"),
    ]
}

/// The build is saved as `slot`, after another one: it is not the first of the document. What was kept of its run stays, as every save leaves it.
fn saved(app: &App, slot: &Value) {
    app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let before = topology.find_slot(CELL).cloned().unwrap_or_default();
        let mut now = slot.clone();
        for key in RunEngine::HEARD {
            before.get(key).into_iter().for_each(|said| Coerce::put(&mut now, key, said.clone()));
        }
        topology.put_slot(
            "c00000001",
            json!({"id": "c00000001", "hostId": "box", "engineId": "E3", "config": {}, "values": {"u-lock": true}}),
        );
        topology.put_slot(CELL, now);
    });
}

/// The machine's report: the process `pid` runs, or none does.
fn heard(app: &App, pid: Option<i64>) {
    let node = json!({"id": CELL, "running": pid.is_some(), "phase": if pid.is_some() { "running" } else { "idle" }, "pid": pid, "port": 28908});
    let host = json!({"id": "box", "name": "box", "ip": "127.0.0.1"});
    FleetReads::of(app).record(&json!({"host": host, "llamaNodes": [node]}), false).unwrap();
}

/// What the board says of a restart.
fn waits(app: &App) -> Value {
    app.admin.saving(|doc| Coerce::put(&mut Topology::of(doc).hosts()["box"], "ip", json!("127.0.0.1")));
    let state = TopologyServer::of(app).state();
    let row = state["llamaServers"].as_array().unwrap().iter().find(|row| row["cellId"] == CELL).unwrap().clone();
    assert!(["runSettings", "runsOn"].iter().all(|key| row.get(key).is_none()), "the prints stay on the controller");
    row["restartPending"].clone()
}

/// The run of the build in process 41, as release 2.2.92 left it in the document when it was replaced: `print` of its settings, and no word of its line.
fn left_running(app: &App, slot: &Value, print: &str) {
    saved(app, slot);
    heard(app, Some(41));
    app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let slot = topology.find_slot(CELL).unwrap();
        assert!(["line", "weighs"].iter().all(|key| Coerce::take(&mut slot["runsOn"], key).is_some()));
        Coerce::put(slot, "runSettings", json!(print));
    });
}

/// The records of 2.2.92 name their settings by a print of its own rule. No run it left waits for a restart by the new program: not before its machine reports, not after.
#[test]
fn no_run_of_the_release_before_waits_for_a_restart_by_the_new_one() {
    for (case, slot, print) in kept_by_2_2_92() {
        let (_folder, app) = fleet("run-line-before");
        left_running(&app, &slot, print);
        assert_eq!(waits(&app), json!(false), "{case}: the first page of the new release");
        for _ in 0..2 {
            heard(&app, Some(41));
            assert_eq!(waits(&app), json!(false), "{case}: its machine reported");
        }
        assert_eq!(
            app.admin.read(|doc| doc["topology"]["serverSlots"][CELL]["runSettings"].clone()),
            print,
            "{case}: a way back to 2.2.92"
        );
    }
    // One that did wait goes on waiting, and is no longer asked for once the settings it runs on are back.
    let (_folder, app) = fleet("run-line-waited");
    let [(_, first, print), (_, second, _)] = [0, 1].map(|at| kept_by_2_2_92()[at].clone());
    left_running(&app, &second, print);
    heard(&app, Some(41));
    assert_eq!(waits(&app), json!(true), "it waited in 2.2.92");
    saved(&app, &first);
    assert_eq!(waits(&app), json!(false));
}

/// Release 2.2.92 put back for a day hears a run of its own and writes of it what it knows to write: the version, and the print of the settings. The line of the
/// run before is not this one's: with the settings of that run saved again, the page of the new release said that nothing waits, over a process that runs on others.
#[test]
fn a_release_put_back_leaves_no_line_of_the_run_before_it() {
    let (_folder, app) = fleet("run-line-put-back");
    let [first, second] = ["8192", "4096"].map(|ctx| of("E1", json!({}), json!({"u-ctx": ctx})));
    let slot = || app.admin.read(|doc| doc["topology"]["serverSlots"][CELL].clone());
    saved(&app, &first);
    heard(&app, Some(41));
    let before = slot();
    saved(&app, &second);
    heard(&app, Some(42));
    app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let slot = topology.find_slot(CELL).unwrap();
        let run = slot["runsOn"].clone();
        let anew: Value =
            ["number", "rowId", "engine", "version", "at"].iter().map(|key| (key.to_string(), run[key].clone())).collect();
        let left =
            json!({"config": slot["config"], "values": slot["values"], "runSettings": slot["runSettings"], "runsOn": anew});
        *slot = before;
        Coerce::extend(slot, &left);
    });
    assert_eq!(waits(&app), json!(false), "the condition: it runs what is saved");
    saved(&app, &first);
    for _ in 0..2 {
        assert_eq!(waits(&app), json!(true), "its process runs on the second one");
        heard(&app, Some(42));
    }
    saved(&app, &second);
    assert_eq!(waits(&app), json!(false));
}

/// Two builds whose lines are one: a save that makes one of the other changes a field, and no word of the line.
fn of_one_line() -> Vec<(&'static str, Value, Value)> {
    let on_llama = |fields: Value, values: Value| of("E1", fields, values);
    let ctx = || json!({"u-ctx": "8192"});
    vec![
        (
            "a switch without a word for off",
            on_llama(json!({}), ctx()),
            on_llama(json!({}), json!({"u-ctx": "8192", "u-lock": false})),
        ),
        (
            "the same on a line of the engine ID's own",
            of("E2", json!({}), ctx()),
            of("E2", json!({}), json!({"u-ctx": "8192", "u-lock": false})),
        ),
        (
            "the metrics, which the start says by itself",
            on_llama(json!({}), ctx()),
            on_llama(json!({"ENABLE_METRICS": "1"}), ctx()),
        ),
        (
            "the server's page, which the start leaves out by itself",
            on_llama(json!({}), ctx()),
            on_llama(json!({"ENABLE_WEBUI": "0"}), ctx()),
        ),
        (
            "a value of an alias that is gone",
            on_llama(json!({}), ctx()),
            on_llama(json!({}), json!({"u-ctx": "8192", "u-gone": "7"})),
        ),
        ("a field of before its move to values", on_llama(json!({"CTX_SIZE": "4096"}), ctx()), on_llama(json!({}), ctx())),
        (
            "an empty line and a space in its environment",
            on_llama(json!({"ENV": "A=1,B=2"}), ctx()),
            on_llama(json!({"ENV": "A=1\n\n B=2,"}), ctx()),
        ),
        ("a note in an environment of nothing", on_llama(json!({}), ctx()), on_llama(json!({"ENV": "# none"}), ctx())),
        (
            "spaces between its own words",
            on_llama(json!({"EXTRA_ARGS": "--seed 1"}), ctx()),
            on_llama(json!({"EXTRA_ARGS": "--seed   1"}), ctx()),
        ),
    ]
}

/// A save that leaves the line as it was asks for nothing, there and back, whatever the run was started by: the caravan's own start, one its machine made, or release 2.2.92.
#[test]
fn a_save_that_leaves_the_line_as_it_was_asks_for_no_restart() {
    for (case, one, other) in of_one_line() {
        for (was, is) in [(&one, &other), (&other, &one)] {
            for by in ["its machine", "2.2.92", "the caravan, heard after the save", "the caravan, heard before its answer"] {
                let (_folder, app) = fleet("run-line-same");
                match by {
                    "its machine" => {
                        saved(&app, was);
                        heard(&app, Some(41));
                    }
                    "2.2.92" => {
                        let print = RunEngine::restart_print(&AssemblyFields::read(&app.runners).unwrap(), was);
                        left_running(&app, was, &print);
                        heard(&app, Some(41));
                    }
                    _ => {
                        saved(&app, was);
                        heard(&app, None);
                        let sent = RunEngine::of_sent(&app, was);
                        if by == "the caravan, heard before its answer" {
                            heard(&app, Some(41));
                        }
                        saved(&app, is);
                        RunEngine::accepted(&app, ("box", CELL), sent, &json!(28908));
                        heard(&app, Some(41));
                    }
                }
                assert_ne!(waits(&app), json!(true), "{case}, started by {by}");
                saved(&app, is);
                assert_eq!(waits(&app), json!(false), "{case}, started by {by}");
                heard(&app, Some(41));
                assert_eq!(waits(&app), json!(false), "{case}, started by {by}: its machine reported again");
                // The next start is of the build as it is saved.
                heard(&app, Some(42));
                assert_eq!(waits(&app), json!(false), "{case}, started by {by}: a new process");
            }
        }
    }
}

/// Every save that says another line asks for a restart, and the line brought back asks for none.
#[test]
fn a_save_that_says_another_line_asks_for_a_restart() {
    let ctx = || json!({"u-ctx": "8192"});
    let first = || of("E1", json!({}), ctx());
    for (case, was, is) in [
        ("a number", first(), of("E1", json!({}), json!({"u-ctx": "4096"}))),
        ("a value taken away", first(), of("E1", json!({}), json!({}))),
        ("a switch without a word for off, said on", first(), of("E1", json!({}), json!({"u-ctx": "8192", "u-lock": true}))),
        ("a switch with a word for off, said off", first(), of("E1", json!({}), json!({"u-ctx": "8192", "u-flash": false}))),
        ("no metrics", first(), of("E1", json!({"ENABLE_METRICS": "0"}), ctx())),
        ("the server's page", first(), of("E1", json!({"ENABLE_WEBUI": "1"}), ctx())),
        ("its slots", first(), of("E1", json!({"ENABLE_SLOTS": "1"}), ctx())),
        ("another model", first(), of("E1", json!({"MODEL_FILE": "Org/M-GGUF/Q8/m.gguf"}), ctx())),
        ("a projector", first(), of("E1", json!({"MMPROJ_FILE": "Org/M-GGUF/mmproj.gguf"}), ctx())),
        ("another card", of("E1", json!({"DEVICE": "CUDA0"}), ctx()), of("E1", json!({"DEVICE": "CUDA1"}), ctx())),
        ("another environment", of("E1", json!({"ENV": "A=1"}), ctx()), of("E1", json!({"ENV": "A=2"}), ctx())),
        (
            "another order of its environment",
            of("E1", json!({"ENV": "A=1,A=2"}), ctx()),
            of("E1", json!({"ENV": "A=2,A=1"}), ctx()),
        ),
        ("a ceiling", first(), of("E1", json!({"MEMORY_CEILING_GB": "16"}), ctx())),
        ("its own words", first(), of("E1", json!({"EXTRA_ARGS": "--seed 1"}), ctx())),
        ("a part of the train", first(), of("E1", json!({"trainLayout": {"projector": "ram"}}), ctx())),
        ("another engine ID", first(), of("E2", json!({}), ctx())),
        ("a switch on a line of the engine ID's own", of("E2", json!({}), ctx()), of("E2", json!({}), json!({"u-lock": true}))),
        ("a name on such a line", of("E2", json!({}), ctx()), of("E2", json!({"MODEL_NAME": "night"}), ctx())),
        (
            "a field of a build that starts from its fields",
            build("E1", json!({"CTX_SIZE": "4096"}), None),
            build("E1", json!({"CTX_SIZE": "8192"}), None),
        ),
    ] {
        let (_folder, app) = fleet("run-line-other");
        saved(&app, &was);
        heard(&app, Some(41));
        assert_eq!(waits(&app), json!(false), "{case}: started");
        saved(&app, &is);
        assert_eq!(waits(&app), json!(true), "{case}");
        heard(&app, Some(41));
        assert_eq!(waits(&app), json!(true), "{case}: a report of the same process settles nothing");
        saved(&app, &was);
        assert_eq!(waits(&app), json!(false), "{case}: brought back");
    }
}

/// The answer of a save says of a restart what the board's row says next, before the page has read the board again.
#[test]
fn the_answer_of_a_save_says_whether_the_run_waits_for_a_restart() {
    let (_folder, app) = fleet("run-line-answer");
    let of_ctx = |values: Value| of("E1", json!({}), values);
    let save = |values: Value| {
        let slot = of_ctx(values);
        let body = json!({"cellId": CELL, "config": slot["config"], "engineId": "E1", "values": slot["values"]});
        let answer = CellOps::of(&app).save_config(&body, "").unwrap();
        assert_eq!(answer["restartPending"], waits(&app), "the board's row says the same");
        answer["restartPending"].clone()
    };
    saved(&app, &of_ctx(json!({"u-ctx": "8192"})));
    heard(&app, None);
    assert_eq!(save(json!({"u-ctx": "4096"})), Value::Null, "it stands: there is nothing to restart");
    assert_eq!(save(json!({"u-ctx": "8192"})), Value::Null);
    heard(&app, Some(41));
    assert_eq!(save(json!({"u-ctx": "8192", "u-lock": false})), json!(false), "another field, and the line it began by");
    assert_eq!(save(json!({"u-ctx": "4096"})), json!(true));
    assert_eq!(save(json!({"u-ctx": "8192"})), json!(false), "brought back");
    app.admin.saving(|doc| drop(Coerce::take(Topology::of(doc).find_slot(CELL).unwrap(), "runSettings")));
    assert_eq!(save(json!({"u-ctx": "4096"})), Value::Null, "nobody kept what the run began by");
}

/// A run nobody kept the settings of says nothing of a restart: the page goes by what it saw itself. So does a build that stands.
#[test]
fn a_run_nothing_is_kept_of_says_nothing_of_a_restart() {
    let (_folder, app) = fleet("run-line-none");
    let slot = of("E1", json!({}), json!({"u-ctx": "8192"}));
    saved(&app, &slot);
    heard(&app, None);
    assert_eq!(waits(&app), Value::Null, "it stands");
    heard(&app, Some(41));
    app.admin.saving(|doc| drop(Coerce::take(Topology::of(doc).find_slot(CELL).unwrap(), "runSettings")));
    heard(&app, Some(41));
    assert_eq!(waits(&app), Value::Null, "a run of before anything was kept");
}

/// The settings of a run are its own whatever /params says since: a word given to a switch there changes the line of the next start, and no build was saved. As it was.
#[test]
fn an_alias_changed_under_a_run_asks_for_nothing() {
    let (_folder, app) = fleet("run-line-alias");
    let slot = of("E1", json!({}), json!({"u-ctx": "8192", "u-lock": false}));
    saved(&app, &slot);
    heard(&app, Some(41));
    app.admin.saving(|doc| doc["paramEntries"]["u-lock"]["commands"]["E1"]["off"] = json!(["--no-lock"]));
    assert_eq!(waits(&app), json!(false));
    saved(&app, &of("E1", json!({}), json!({"u-ctx": "4096", "u-lock": false})));
    assert_eq!(waits(&app), json!(true), "a save is weighed by the words of now");
    saved(&app, &of("E1", json!({}), json!({"u-ctx": "8192"})));
    assert_eq!(waits(&app), json!(false), "the line the run began by, without the switch");
}

/// A settings file is weighed as a save is: by the line its build starts, against the run that goes on.
#[test]
fn a_settings_file_that_says_the_line_of_the_run_asks_for_nothing() {
    let runs = of("E1", json!({}), json!({"u-ctx": "8192"}));
    let of_the_file = |values: Value| of("E1", json!({}), values);
    for (values, asks) in [(json!({"u-ctx": "8192", "u-lock": false}), false), (json!({"u-ctx": "4096"}), true)] {
        let (_folder, app) = fleet("run-line-file");
        saved(&app, &of_the_file(values.clone()));
        heard(&app, Some(7));
        let file = SettingsBundle::of(&app).export(false).unwrap();
        saved(&app, &runs);
        heard(&app, Some(41));
        SettingsBundle::of(&app).apply(&file, "").unwrap();
        assert_eq!(waits(&app), json!(asks), "{values}");
        heard(&app, Some(41));
        assert_eq!(waits(&app), json!(asks), "{values}: its machine reported");
    }
}
