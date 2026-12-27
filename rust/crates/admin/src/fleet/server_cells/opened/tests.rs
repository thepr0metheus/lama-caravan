//! Two tabs over one build: a save typed over what somebody else changed since writes nothing (#787).

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::reports::FleetReads;
use crate::tests::{HandClock, OwnerAliases, TestApp, TestFolder};
use crate::topology::server::TopologyServer;
use std::sync::{Arc, Barrier};

const CELL: &str = "c0a1b2c3d";

/// The machine `box` with two builds, and the engine IDs E1 (a runner of the program, on alias commands) and `own` (a line of its own that takes them).
/// The build of the test is the second of the document: the first is of the same model with other words.
fn fleet(name: &str, slot: &Value) -> (TestFolder, Arc<App>, String) {
    let folder = TestFolder::new(name);
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let host = json!({"id": "box", "name": "box", "ip": "127.0.0.1"});
    FleetReads::of(&app).record(&json!({"host": host, "llamaNodes": []}), false).unwrap();
    let own = app.admin.saving(|doc| {
        OwnerAliases::put(doc, &app.runners);
        assert_eq!(EngineIds::ensure_for_engine(doc, &app.runners, "llama-server").unwrap().number, "E1");
        let next = doc["engineIds"]["next"].as_i64().unwrap();
        let own = json!({"number": format!("E{next}"), "rowId": "r-00000000000000b2", "name": null, "engine": "sierra",
            "version": {"kind": "exact", "value": "0.8.0"}, "place": next,
            "launch": {"command": "{home}/serve --port {port} --model {model} {commands}", "health": "/health"}});
        doc["engineIds"]["ids"].as_array_mut().unwrap().push(own);
        doc["engineIds"]["next"] = json!(next + 1);
        let mut topology = Topology::of(doc);
        Coerce::put(&mut topology.hosts()["box"], "ip", json!("127.0.0.1"));
        // The place of a part is held to the cards the machine has.
        Coerce::put(&mut topology.hosts()["box"], "gpus", json!([{"index": 0, "name": "card a"}, {"index": 1, "name": "card b"}]));
        topology.put_slot(
            "c00000001",
            json!({"id": "c00000001", "hostId": "box", "engineId": "E1", "values": {"context": "512"}, "config": {"MODEL_FILE": "Org/M-GGUF/Q4/m.gguf"}}),
        );
        let mut slot = slot.clone();
        Coerce::put(&mut slot, "id", json!(CELL));
        Coerce::put(&mut slot, "hostId", json!("box"));
        topology.put_slot(CELL, slot);
        format!("E{next}")
    });
    (folder, app, own)
}

/// A build on values: a window, two conversations at a time and a ceiling of its memory. It reads pictures on its card.
fn on_values() -> Value {
    json!({"engineId": "E1", "cacheModels": true, "values": {"context": "8192", "parallel": "2"},
        "config": {"RUNNER": "llama-server", "MODEL_FILE": "Org/M-GGUF/Q4/m.gguf", "MEMORY_CEILING_GB": "24", "ENV": "A=1", "DEVICE": "CUDA0",
            "MMPROJ_FILE": "Org/M-GGUF/eyes.gguf", "OFFLOAD_MMPROJ": "1"}})
}

/// What a page keeps of the build it opened: the record in the board's row, carried through the language of the page (`BuildEdit.recorded`, build-edit.js).
fn opened(app: &App) -> Value {
    fn carried(said: &Value) -> Value {
        match said {
            // JSON.parse and JSON.stringify know one kind of number: 24.0 goes on as 24.
            Value::Number(number) if number.as_f64().is_some_and(|n| n.fract() == 0.0) => json!(number.as_f64().unwrap() as i64),
            Value::Array(list) => list.iter().map(carried).collect(),
            Value::Object(map) => map.iter().map(|(key, said)| (key.clone(), carried(said))).collect(),
            other => other.clone(),
        }
    }
    let state = TopologyServer::of(app).state();
    let row = state["llamaServers"].as_array().unwrap().iter().find(|row| row["cellId"] == CELL).unwrap();
    let mut config = row["slotConfig"].clone();
    Coerce::take(&mut config, "roleWords");
    let (values, number) = (row.get("slotValues").cloned().unwrap_or_default(), Coerce::text(row.get("engineId")));
    json!({"config": carried(&config), "values": carried(&values), "engineId": number, "cacheModels": row["cacheModels"]})
}

/// The request of a save: record `sent`, typed over `read` where a page says it.
fn request(sent: &Value, read: Option<&Value>) -> Value {
    let mut body = json!({"cellId": CELL, "config": sent["config"], "cacheModels": sent["cacheModels"]});
    // As submitRemoteLlamaStart (remote-cells.js) sends them: neither where the page has none.
    for (key, said) in [("engineId", sent["engineId"].as_str().unwrap() != ""), ("values", !sent["values"].is_null())] {
        said.then(|| Coerce::put(&mut body, key, sent[key].clone()));
    }
    read.into_iter().for_each(|read| Coerce::put(&mut body, OpenedBuild::FIELD, read.clone()));
    body
}

fn saves(app: &App, sent: &Value, read: Option<&Value>) -> Result<Value, AppError> {
    CellOps::of(app).save_config(&request(sent, read), "")
}

/// `record` with `said` over the word `key` of its part `part`: the hand of one tab.
fn with(record: &Value, part: &str, key: &str, said: Value) -> Value {
    let mut next = record.clone();
    let place = if key.is_empty() { &mut next } else { &mut next[part] };
    let key = if key.is_empty() { part } else { key };
    if said.is_null() {
        drop(Coerce::take(place, key))
    } else {
        Coerce::put(place, key, said)
    }
    next
}

fn topology_of(app: &App) -> Value {
    app.admin.read(|doc| doc["topology"].clone())
}

/// The two tabs of #787: both opened the build, the first changed one thing of it and pressed «Apply», then the second did with another word of its own.
/// Nothing of the second is written, whatever the first changed, and the refusal names that.
#[test]
fn a_save_over_a_change_somebody_made_since_writes_nothing_and_names_it() {
    let name_of = |app: &App, id: &str| {
        let rows = app.admin.read(|doc| Aliases::rows(doc, &app.runners).unwrap().0);
        rows.iter().find(|alias| alias.id == id).unwrap().name.clone()
    };
    let rows: [(&str, &str, &str, Value, &str); 9] = [
        ("a value", "values", "parallel", json!("4"), "@parallel"),
        ("a value more", "values", "threads", json!("6"), "@threads"),
        ("a value less", "values", "parallel", Value::Null, "@parallel"),
        ("a field", "config", "MEMORY_CEILING_GB", json!("30"), "MEMORY_CEILING_GB"),
        ("a field less", "config", "ENV", Value::Null, "ENV"),
        ("a field more", "config", "MODEL_NAME", json!("night"), "MODEL_NAME"),
        ("the cache", "cacheModels", "", json!(false), "cacheModels"),
        ("the train", "config", "trainLayout", json!({"projector": 0}), "trainLayout"),
        ("the engine ID", "engineId", "", json!("own"), "engineId own"),
    ];
    for (at, (what, part, key, said, named)) in rows.into_iter().enumerate() {
        let (_folder, app, own) = fleet(&format!("opened-since-{at}"), &on_values());
        let said = if said == "own" { json!(own) } else { said };
        let read = opened(&app);
        saves(&app, &with(&read, part, key, said), Some(&read))
            .unwrap_or_else(|refused| panic!("{what}: the first tab: {refused:?}"));
        let before = topology_of(&app);
        let refused = saves(&app, &with(&read, "values", "context", json!("4096")), Some(&read)).unwrap_err();
        let answer = refused.answer();
        let named = named.strip_prefix('@').map_or_else(|| named.replace("own", &own), |id| name_of(&app, id));
        assert_eq!((refused.status, &answer["key"]), (409, &json!("buildChangedMeanwhile")), "{what}: {answer}");
        // A save onto an ID with a line of its own cleans the fields by another runner: more than the ID may be named.
        let fields = answer["params"]["fields"].as_str().unwrap();
        assert!(fields == named || (part == "engineId" && fields.starts_with(&named)), "{what}: {fields}, not {named}");
        assert!(answer["error"].as_str().unwrap().contains(fields), "{what}: an agent reads the same names: {answer}");
        assert_eq!(topology_of(&app), before, "{what}: nothing of the second tab is written");
        assert_ne!(opened(&app), read, "{what}: the condition — the first tab's word is kept");
    }
}

/// What else is wrong with the save of the second tab is judged over settings nobody keeps any more: it is told of the change before that.
#[test]
fn a_save_refused_for_its_own_words_is_told_of_the_change_first() {
    let wrongs = [
        ("a value of no alias", "values", "no-such-alias", json!("1")),
        ("a card the machine does not have", "config", "trainLayout", json!({"projector": 7})),
    ];
    for (at, (what, part, key, wrong)) in wrongs.into_iter().enumerate() {
        let (_folder, app, _) = fleet(&format!("opened-wrong-{at}"), &on_values());
        let read = opened(&app);
        let sent = with(&read, part, key, wrong);
        let alone = saves(&app, &sent, Some(&read)).unwrap_err().answer();
        assert_ne!(alone["key"], "buildChangedMeanwhile", "{what}: the condition: it is refused where nobody changed a thing");
        saves(&app, &with(&read, "values", "parallel", json!("4")), Some(&read)).unwrap();
        let before = topology_of(&app);
        let refused = saves(&app, &sent, Some(&read)).unwrap_err();
        assert_eq!((refused.status, &refused.answer()["key"]), (409, &json!("buildChangedMeanwhile")), "{what}: {refused:?}");
        let now = opened(&app);
        let again = saves(&app, &with(&now, part, key, sent[part][key].clone()), Some(&now)).unwrap_err().answer();
        assert_eq!(again["key"], alone["key"], "{what}: typed over what is kept now, it is refused for itself");
        assert_eq!(
            saves(&app, &sent, None).unwrap_err().answer()["key"],
            alone["key"],
            "{what}: so is an agent's, which reads nothing"
        );
        assert_eq!(topology_of(&app), before, "{what}: nothing is written");
    }
}

/// Of a build nobody changed since, every save goes through, whatever the build: a row of the board is one record, not two that differ by their spelling.
#[test]
fn a_build_of_every_kind_is_saved_by_what_its_page_read() {
    let model = json!({"RUNNER": "llama-server", "MODEL_FILE": "Org/M-GGUF/Q4/m.gguf"});
    let mut placed = on_values()["config"].clone();
    Coerce::put(&mut placed, "trainLayout", json!({"projector": 0}));
    let kinds: [(&str, Value); 9] = [
        ("values", on_values()),
        ("no value yet", json!({"engineId": "E1", "values": {}, "config": model})),
        ("a word of its roles kept with the fields", {
            let mut slot = on_values();
            slot["config"]["roleWords"] = json!({"context": {"value": "7"}});
            slot
        }),
        ("fields of before the engine IDs", json!({"config": {"MODEL_FILE": "Org/M-GGUF/Q4/m.gguf", "CTX_SIZE": "4096"}})),
        ("fields with their reasons", json!({"engineId": "E1", "config": model, "valuesRefused": ["no alias for CTX_SIZE"]})),
        (
            "numbers and switches",
            json!({"engineId": "E1", "values": {"context": 8192.0, "jinja": true, "temperature": 0.25},
            "config": {"MODEL_FILE": "Org/M-GGUF/Q4/m.gguf", "MEMORY_CEILING_GB": 24.0, "PORTS": [1.0, 2.5]}}),
        ),
        ("a train", json!({"engineId": "E1", "values": {"context": "4096"}, "config": placed})),
        ("an empty engine ID", json!({"engineId": "", "values": {"context": "4096"}, "config": model})),
        ("no fields at all", json!({"engineId": "E1", "values": {}, "config": {}})),
    ];
    for (at, (what, slot)) in kinds.into_iter().enumerate() {
        let (_folder, app, _) = fleet(&format!("opened-kind-{at}"), &slot);
        let read = opened(&app);
        let mut sent = with(&read, "config", "MODEL_NAME", json!("night"));
        if sent["values"].is_null() {
            sent["values"] = json!({"context": "4096"});
        }
        let answer = saves(&app, &sent, Some(&read)).unwrap_or_else(|refused| panic!("{what}: {refused:?} over {read}"));
        assert_eq!(opened(&app)["config"]["MODEL_NAME"], "night", "{what}: the condition — it is written");
        assert_eq!(answer["saved"], opened(&app), "{what}: the answer says the build as the board does");
        // The page goes on from the answer, before the board is read again.
        saves(&app, &with(&answer["saved"], "values", "context", json!("2048")), Some(&answer["saved"]))
            .unwrap_or_else(|refused| panic!("{what}: the next save: {refused:?}"));
        assert_eq!(saves(&app, &sent, Some(&read)).unwrap_err().status, 409, "{what}: a tab that did not hear of the two");
    }
}

/// An agent and a page of before the release say nothing of what they read, and a cell not made yet has nobody's words in it: they save as they did.
#[test]
fn a_save_that_says_nothing_of_what_it_read_writes_as_it_did() {
    let (_folder, app, _) = fleet("opened-unsaid", &on_values());
    let read = opened(&app);
    saves(&app, &with(&read, "values", "parallel", json!("4")), Some(&read)).unwrap();
    for (at, unsaid) in [None, Some(Value::Null)].iter().enumerate() {
        let window = json!((4096 + at).to_string());
        saves(&app, &with(&read, "values", "context", window.clone()), unsaid.as_ref()).unwrap();
        assert_eq!(
            opened(&app)["values"],
            json!({"context": window, "parallel": "2"}),
            "the record goes in whole, as it is sent"
        );
    }
    let before = topology_of(&app);
    for (what, wrong) in [
        ("a word", json!("E1")),
        ("a list", json!([])),
        ("no fields in it", json!({"values": {}, "engineId": "E1", "cacheModels": true})),
        ("fields that are no object", json!({"config": "A=1"})),
    ] {
        let refused = saves(&app, &with(&read, "values", "context", json!("1024")), Some(&wrong)).unwrap_err();
        assert_eq!(refused.status, 400, "{what}: {refused:?}");
        assert!(refused.message.contains("read must hold config"), "{what}: {refused:?}");
        assert_eq!(topology_of(&app), before, "{what}: nothing is written");
    }
}

/// The answer of a save was lost on its way, and the person pressed once more: what is kept is their own word, not another hand's. The same goes for two people
/// who said the same.
#[test]
fn a_save_that_says_what_is_kept_already_goes_through() {
    let (_folder, app, _) = fleet("opened-twice", &on_values());
    let read = opened(&app);
    let sent = with(&with(&read, "values", "context", json!("4096")), "config", "MEMORY_CEILING_GB", json!("30"));
    let first = saves(&app, &sent, Some(&read)).unwrap();
    let again = saves(&app, &sent, Some(&read)).unwrap();
    assert_eq!((&first["saved"], &first["cellId"]), (&again["saved"], &again["cellId"]));
    let more = with(&sent, "values", "parallel", json!("3"));
    assert_eq!(
        saves(&app, &more, Some(&read)).unwrap_err().status,
        409,
        "negative: a word more, and it is typed over what the page did not read"
    );
}

/// Two presses at one time, typed over one reading: one is written, the other is told. So it is for the word that stands beside the settings too.
#[test]
fn of_two_saves_at_once_over_one_reading_one_is_written() {
    for (at, (part, key, words)) in
        [("values", "context", [json!("4096"), json!("2048")]), ("config", "MEMORY_CEILING_GB", [json!("30"), json!("31")])]
            .into_iter()
            .enumerate()
    {
        let (_folder, app, _) = fleet(&format!("opened-race-{at}"), &on_values());
        for turn in 0..12 {
            let read = opened(&app);
            let start = Barrier::new(2);
            let said = |hand: usize| {
                // The one tab turns the cache over beside its word, the other leaves it.
                let mut sent = with(&read, part, key, json!(format!("{}{}", words[hand].as_str().unwrap(), turn % 2)));
                sent["cacheModels"] = json!((hand == 0) != read["cacheModels"].as_bool().unwrap());
                start.wait();
                saves(&app, &sent, Some(&read)).map(|answer| answer["saved"].clone())
            };
            let (one, other) = std::thread::scope(|scope| {
                let one = scope.spawn(|| said(0));
                let other = scope.spawn(|| said(1));
                (one.join().unwrap(), other.join().unwrap())
            });
            let (written, refused) = if one.is_ok() { (one, other) } else { (other, one) };
            assert_eq!(refused.unwrap_err().status, 409, "{part}, turn {turn}: the second of them");
            assert_eq!(written.unwrap(), opened(&app), "{part}, turn {turn}: the first of them is whole");
        }
    }
}

/// A build deleted after its settings were opened is gone: it is not «changed», and it is not made again.
#[test]
fn a_build_deleted_since_is_told_as_gone() {
    let (_folder, app, _) = fleet("opened-deleted", &on_values());
    let read = opened(&app);
    let body = request(&with(&read, "values", "context", json!("4096")), Some(&read));
    let ops = CellOps::of(&app);
    let target = ops.save_target(&body).unwrap();
    assert!(ServerCells::of(&app).delete_slot(CELL), "the condition: deleted between the reading of the request and its write");
    let refused = ops.save_to(&body, "", &target).unwrap_err();
    assert_eq!((refused.status, &refused.answer()["key"]), (404, &json!("cellGone")), "{refused:?}");
    assert!(app.admin.read(|doc| Topology::slots_in(doc).unwrap().get(CELL).is_none()));
}
