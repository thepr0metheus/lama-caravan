//! The builds of an engine put on another engine ID in one write.

use super::*;

fn plan(yard: &Yard) -> Value {
    yard.moves().preview(&json!({"engine": "sierra", "to": Yard::seen("E2", "0.10.0")})).unwrap()
}

#[test]
fn a_preview_says_what_each_build_loses_and_repeats_and_writes_nothing() {
    let yard = Yard::new("moves-preview");
    let runs = |cell: &str| json!([{"id": cell, "running": true, "phase": "running", "pid": 41}]);
    yard.app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        Coerce::put(&mut topology.hosts()["box"], "llamaNodes", runs(DAY));
        // A machine the build is not on says that it runs there: no run of this build.
        let mut far = Yard::machine("Far", &[]);
        Coerce::put(&mut far, "llamaNodes", runs(NIGHT));
        topology.hosts().insert("far".to_string(), far);
    });
    let (before, writes) = (yard.text(), yard.writes());
    let said = plan(&yard);
    let build = |cell: &str, name: &str, from: Value| json!({"cellId": cell, "hostId": "box", "name": name, "from": from, "running": false, "silent": null, "starts": false, "cardFit": null, "lost": [], "woken": [], "same": null, "refused": null});
    let mut night = build(NIGHT, "Night shift", Yard::seen("E1", "0.8.0"));
    night["lost"] = json!([{"alias": "u-kv", "name": "KV kind", "value": "q8_0", "known": false}]);
    let mut day = build(DAY, "Day shift", Yard::seen("E1", "0.8.0"));
    day["running"] = json!(true);
    day["same"] = json!({"cellId": NEW, "name": "New shift", "stands": true});
    let dawn = build(DAWN, "Dawn shift", Yard::seen("E3", "0.6.0"));
    let to = Yard::seen("E2", "0.10.0");
    assert_eq!(said, json!({"ok": true, "engine": "sierra", "to": to, "takesSettings": true, "builds": [night, day, dawn]}));
    assert_eq!(yard.text(), before);
    assert_eq!(yard.writes(), writes);
}

/// What a silent machine runs is not known, and nothing starts there: the window of the move says that, and not what it would restart (#772).
#[test]
fn a_preview_names_the_machine_that_is_silent() {
    let yard = Yard::new("moves-preview-silent");
    let silent = || plan(&yard)["builds"].as_array().unwrap().iter().map(|row| row["silent"].clone()).collect::<Vec<_>>();
    assert_eq!(silent(), [Value::Null, Value::Null, Value::Null]);
    yard.clock.pass(yard.app.paths.host_report_ttl as u64 + 1);
    assert_eq!(silent(), ["Box", "Box", "Box"]);
}

/// Attention point 1: 3 builds in one write, each with the settings the new version takes. Nothing else of the document changes.
#[test]
fn the_builds_go_in_one_write_with_what_the_new_version_takes() {
    let yard = Yard::new("moves-go");
    let (before, writes) = (yard.app.admin.read(Clone::clone), yard.writes());
    let request = yard.request(&[NIGHT, DAY, DAWN]);
    let said = yard.moves().go(&request).unwrap();
    assert_eq!(yard.writes(), writes + 1);
    for (cell, values) in [(NIGHT, json!({"u-ctx": "4096"})), (DAY, json!({"u-ctx": "8192"})), (DAWN, json!({"u-ctx": "2048"}))] {
        let mut wanted = before["topology"]["serverSlots"][cell].clone();
        (wanted["engineId"], wanted["values"], wanted["updatedAt"]) = (json!("E2"), values, json!(5_000));
        assert_eq!(yard.slot(cell), wanted);
    }
    let mut after = yard.app.admin.read(Clone::clone);
    let kept = after.remove("engineMoves").unwrap();
    for cell in [NIGHT, DAY, DAWN] {
        after["topology"]["serverSlots"][cell] = before["topology"]["serverSlots"][cell].clone();
    }
    assert_eq!(Value::Object(after), Value::Object(before), "nothing beside the three builds and the word of the move");
    let night = json!({"cellId": NIGHT, "name": "Night shift", "from": Yard::seen("E1", "0.8.0"), "at": 5_000, "dropped": {"u-kv": "q8_0"}, "ready": null, "updatedAt": 200});
    assert_eq!(kept["sierra"]["last"]["builds"][0], night);
    assert_eq!(said, yard.moves().state().unwrap(), "the answer is the strip as it stands now");
}

/// The builds of the engine's last move, each with the number it came from, and the moment that move is called by.
fn last(told: &Value) -> (Value, Vec<(String, String)>) {
    let from = |build: &Value| (Coerce::text(build.get("cellId")), Coerce::text(build["from"].get("number")));
    (told["last"]["at"].clone(), told["last"]["builds"].as_array().unwrap().iter().map(from).collect())
}

/// One build moved for a trial and the rest after it are one move: the second adds to the first, and a build moved twice is there once, from where it
/// stood the last time.
#[test]
fn a_second_move_to_the_same_engine_id_adds_to_the_first() {
    let yard = Yard::new("moves-rest");
    let from = |cell: &str, number: &str| (cell.to_string(), number.to_string());
    yard.moved(&[DAY]);
    assert_eq!(yard.slot(NIGHT)["engineId"], "E1", "a build none asked for stays where it is");
    yard.clock.pass(60);
    assert_eq!(last(&yard.moved(&[NIGHT])), (json!(5_060), vec![from(DAY, "E1"), from(NIGHT, "E1")]));
    yard.put_on(DAY, "E3");
    yard.clock.pass(60);
    assert_eq!(last(&yard.moved(&[DAY])), (json!(5_120), vec![from(NIGHT, "E1"), from(DAY, "E3")]));
}

/// A move to another engine ID is another move, and takes the place of the one before.
#[test]
fn a_move_to_another_engine_id_takes_the_place_of_the_last() {
    let yard = Yard::new("moves-another");
    yard.moved(&[DAY]);
    let build = json!({"cellId": DAWN, "rowId": Yard::key("E3"), "lost": [], "same": null});
    let asked = json!({"engine": "sierra", "to": Yard::seen("E1", "0.8.0"), "newest": "0.10.0", "builds": [build]});
    yard.moves().go(&asked).unwrap();
    assert_eq!(last(&yard.told()), (json!(5_000), vec![(DAWN.to_string(), "E3".to_string())]));
}

/// Attention point 11: between the window and its press somebody changed something. Every case names the build, and nothing is written.
#[test]
fn a_move_is_refused_whole_when_a_build_is_not_what_was_seen() {
    type Change = fn(&Yard);
    let cases: [(&str, Change, &str); 7] = [
        ("put on another engine ID", |yard| yard.put_on(DAWN, "E1"), "Dawn shift (c2a1b2c3d)"),
        ("put on the very version", |yard| yard.put_on(DAWN, "E2"), "Dawn shift (c2a1b2c3d)"),
        (
            "given a setting it would lose",
            |yard| yard.change(DAWN, |slot| slot["values"]["u-kv"] = json!("f16")),
            "Dawn shift (c2a1b2c3d)",
        ),
        (
            "became another's twin",
            |yard| yard.change(DAWN, |slot| slot["values"] = json!({"u-ctx": "8192"})),
            "Dawn shift (c2a1b2c3d)",
        ),
        ("deleted", |yard| assert!(ServerCells::of(&yard.app).delete_slot(DAWN)), DAWN),
        (
            "lost its values",
            |yard| yard.change(DAWN, |slot| drop(slot.as_object_mut().unwrap().remove("values"))),
            "Dawn shift (c2a1b2c3d)",
        ),
        (
            "its engine ID became another row",
            |yard| yard.app.admin.saving(|doc| doc["engineIds"]["ids"][2]["rowId"] = json!("r-00000000000000ff")),
            "Dawn shift (c2a1b2c3d)",
        ),
    ];
    for (at, (why, change, name)) in cases.into_iter().enumerate() {
        let yard = Yard::new(&format!("moves-changed-{at}"));
        let request = yard.request(&[NIGHT, DAWN]);
        change(&yard);
        let before = yard.text();
        let (status, key, params) = Yard::refusal(yard.moves().go(&request));
        assert_eq!((status, key, params["build"].as_str()), (409, "engineMoveChanged", name), "{why}");
        assert_eq!(yard.text(), before, "{why}: the other build stays too");
    }
}

/// The version they go to is no more what the window showed, or cannot take builds now.
#[test]
fn a_move_is_refused_when_the_engine_id_it_goes_to_cannot_take_builds() {
    type Change = fn(&mut Value);
    let offer = |words: Value| {
        let mut offer = json!({"alias": "u-kv", "state": "waiting"});
        Coerce::extend(&mut offer, &words);
        offer
    };
    let command = offer(json!({"command": {"words": ["--kv", "{v}"], "choices": ["f16"]}}));
    let mut declined = command.clone();
    declined["state"] = json!("declined");
    let none = offer(json!({"none": "this engine keeps its talk in one kind"}));
    let cases: [(&str, Change, Option<&str>); 3] = [
        ("another version", |row| row["version"]["value"] = json!("0.11.0"), Some("engineMoveTargetGone")),
        ("another row", |row| row["rowId"] = json!("r-00000000000000ff"), Some("engineMoveTargetGone")),
        ("another name", |row| row["name"] = json!("fast"), None),
    ];
    for (at, (why, change, wanted)) in cases.into_iter().enumerate() {
        let yard = Yard::new(&format!("moves-target-{at}"));
        let request = yard.request(&[DAY]);
        yard.app.admin.saving(|doc| change(&mut doc["engineIds"]["ids"][1]));
        let said = yard.moves().go(&request);
        match wanted {
            Some(key) => assert_eq!(Yard::refusal(said).1, key, "{why}"),
            None => assert!(said.is_ok(), "negative: {why}"),
        }
    }
    for (at, (offers, waits)) in
        [(json!([command]), true), (json!([none]), false), (json!([declined]), false)].into_iter().enumerate()
    {
        let yard = Yard::new(&format!("moves-offers-{at}"));
        let request = yard.request(&[DAY]);
        yard.app.admin.saving(|doc| doc["engineIds"]["ids"][1]["commandOffers"] = offers);
        let (went, seen) = (yard.moves().go(&request), yard.moves().preview(&request));
        if waits {
            assert_eq!(Yard::refusal(went).1, "engineMoveOffersWait", "a command waits for a person");
            assert_eq!(Yard::refusal(seen).1, "engineMoveOffersWait", "and its window says so too");
        } else {
            assert!(went.is_ok(), "negative: an offer of no command, and one a person answered, are nothing to take: {went:?}");
        }
    }
    let yard = Yard::new("moves-adapter");
    let request = yard.request(&[DAY]);
    yard.app
        .admin
        .saving(|doc| doc["engineIds"]["ids"][1]["launch"]["command"] = json!("{adapter}/run.sh --port {port} --model {model}"));
    let refused = yard.moves().go(&request).unwrap_err();
    assert_eq!(
        (refused.status, refused.message.as_str()),
        (409, "launch command of E2 uses {adapter}, but no adapter is attached")
    );
    assert_eq!(yard.slot(DAY)["engineId"], "E1");
}

/// A build that cannot go is said with why, and the rest go without it.
#[test]
fn a_build_that_cannot_go_is_named_with_why() {
    let yard = Yard::new("moves-cannot");
    let refused = |yard: &Yard, cell: &str| {
        let said = plan(yard);
        said["builds"].as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap()["refused"].clone()
    };
    yard.app.admin.saving(|doc| {
        Topology::of(doc).hosts().insert("far".to_string(), Yard::machine("Far", &["0.8.0"]));
        Coerce::put(Topology::of(doc).find_slot(DAY).unwrap(), "hostId", json!("far"));
        let clash = json!({"id": "u-size", "name": "Size", "comment": "Another word for the window.", "group": ParamGroups::SEED[0], "place": 3,
                           "role": null, "template": {"type": "text"}, "commands": {"E2": {"words": ["--context", "{v}"]}, "E3": {"words": ["--size", "{v}"]}}});
        doc["paramEntries"]["u-size"] = clash;
    });
    yard.change(DAWN, |slot| slot["values"]["u-size"] = json!("big"));
    yard.change(NIGHT, |slot| drop(slot.as_object_mut().unwrap().remove("values")));
    let far = refused(&yard, DAY);
    assert_eq!(
        (far["key"].clone(), far["params"].clone()),
        (json!("engineVersionNotThere"), json!({"version": "0.10.0", "host": "Far"}))
    );
    assert_eq!(refused(&yard, DAWN)["key"], "trainFlags", "two of its settings write one flag there");
    assert_eq!(refused(&yard, NIGHT)["key"], "buildStartNeedsValues", "it keeps no values yet");
}

/// Two IDs of one version are not old to each other, and a build of another engine is not this one's.
#[test]
fn only_builds_of_the_engine_on_another_version_are_offered() {
    let yard = Yard::new("moves-one-version");
    yard.app.admin.saving(|doc| {
        let ids = doc["engineIds"]["ids"].as_array_mut().unwrap();
        ids.push(Yard::id("E4", "0.10.0", 4));
        let mut other = Yard::id("E5", "0.8.0", 5);
        other["engine"] = json!("tango");
        ids.push(other);
        doc["engineIds"]["next"] = json!(6);
    });
    yard.put_on(DAY, "E4");
    yard.put_on(DAWN, "E5");
    let said = plan(&yard);
    let cells: Vec<Value> = said["builds"].as_array().unwrap().iter().map(|row| row["cellId"].clone()).collect();
    assert_eq!(cells, [json!(NIGHT)]);
}

/// Two builds that differ by their version alone become one build there: the second says so.
#[test]
fn two_builds_that_become_one_are_said() {
    let yard = Yard::new("moves-twins");
    yard.change(DAWN, |slot| slot["values"] = json!({"u-ctx": "16384"}));
    yard.change(DAY, |slot| slot["values"] = json!({"u-ctx": "16384"}));
    let said = plan(&yard);
    let same = |cell: &str| said["builds"].as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap()["same"].clone();
    assert_eq!(same(DAY), Value::Null);
    assert_eq!(same(DAWN), json!({"cellId": DAY, "name": "Day shift", "stands": false}));
    yard.moved(&[DAY, DAWN]);

    let yard = Yard::new("moves-twin-elsewhere");
    yard.change(NEW, |slot| slot["hostId"] = json!("far"));
    let said = plan(&yard);
    let day = said["builds"].as_array().unwrap().iter().find(|row| row["cellId"] == DAY).unwrap();
    assert_eq!(day["same"], Value::Null, "negative: the same build of another machine is another one");
}

/// What decides whether a setting goes along is what writes it: a value the new version's command does not take is lost as one it has no command for,
/// and one no version writes is no matter of a move.
#[test]
fn a_value_is_lost_where_the_new_version_does_not_take_it_and_kept_where_no_version_writes_it() {
    let yard = Yard::new("moves-choice");
    yard.app.admin.saving(|doc| {
        doc["paramEntries"]["u-kv"]["commands"]["E2"] = json!({"words": ["--kv-kind", "{v}"], "choices": ["f16"]});
        doc["paramEntries"]["u-idle"] = json!({"id": "u-idle", "name": "Idle", "comment": "No version writes it.", "group": ParamGroups::SEED[0],
                                               "place": 3, "role": null, "template": {"type": "text"}, "commands": {}});
    });
    yard.change(NIGHT, |slot| slot["values"]["u-idle"] = json!("word"));
    yard.change(DAY, |slot| slot["values"]["u-kv"] = json!("f16"));
    let said = plan(&yard);
    let lost = |at: usize| said["builds"][at]["lost"].clone();
    assert_eq!(lost(0), json!([{"alias": "u-kv", "name": "KV kind", "value": "q8_0", "known": true}]));
    assert_eq!(lost(1), json!([]), "negative: the value it takes");
    yard.moved(&[NIGHT, DAY]);
    assert_eq!(yard.slot(NIGHT)["values"], json!({"u-ctx": "4096", "u-idle": "word"}));
    assert_eq!(yard.slot(DAY)["values"], json!({"u-ctx": "8192", "u-kv": "f16"}));
}

/// An engine ID's own line that names no `{commands}` writes none of its builds' settings, whatever words the dictionary has for the ID: on a version whose line
/// writes them they all begin to act.
#[test]
fn what_the_old_line_never_wrote_begins_to_act_on_a_version_whose_line_writes_it() {
    let yard = Yard::new("moves-bare-line");
    let woken = |cell: &str| {
        let said = plan(&yard);
        said["builds"].as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap()["woken"].clone()
    };
    let window = |value: &str| json!([{"alias": "u-ctx", "name": "Window", "value": value}]);
    assert_eq!((woken(NIGHT), woken(DAY), woken(DAWN)), (json!([]), json!([]), json!([])), "negative: both lines write it");
    let seen_silent = yard.request(&[DAY]);
    let line = json!("{home}/serve --host {host} --port {port} --model {model}");
    yard.app.admin.saving(|doc| doc["engineIds"]["ids"][0]["launch"]["command"] = line);
    assert_eq!((woken(NIGHT), woken(DAY), woken(DAWN)), (window("4096"), window("8192"), json!([])), "E3 writes it as before");
    let (status, key, _) = Yard::refusal(yard.moves().go(&seen_silent));
    assert_eq!((status, key), (409, "engineMoveChanged"), "its asker saw no setting begin");
    let before = yard.slot(DAY);
    yard.moved(&[DAY]);
    assert_eq!(yard.slot(DAY)["values"], json!({"u-ctx": "8192"}));
    yard.moves().back(&json!({"engine": "sierra", "at": yard.told()["last"]["at"]})).unwrap();
    assert_eq!(yard.slot(DAY), before, "and it goes back as it was");
}

/// On a version whose line names no `{commands}` a build loses every setting that acts now. The window names each, and the move remembers them for the way back
/// as it does any other. A build without settings goes there as it is. Why they are lost is said of the version and not of a setting: the command it has there
/// is written by nothing (#760).
#[test]
fn a_version_whose_line_writes_no_setting_takes_none_of_them() {
    let yard = Yard::new("moves-to-a-bare-line");
    yard.app
        .admin
        .saving(|doc| doc["engineIds"]["ids"][1]["launch"]["command"] = json!("{home}/serve --port {port} --model {model}"));
    yard.change(DAWN, |slot| slot["values"] = json!({}));
    let lost = |alias: &str, name: &str, value: &str| json!({"alias": alias, "name": name, "value": value, "known": false});
    let said = plan(&yard);
    let commands = yard.app.admin.read(|doc| doc["paramEntries"]["u-ctx"]["commands"].clone());
    assert_eq!((&said["takesSettings"], &commands["E2"]), (&json!(false), &json!({"words": ["--context", "{v}"]})));
    let of = |cell: &str| {
        let row = said["builds"].as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap();
        (row["lost"].clone(), row["refused"].clone())
    };
    assert_eq!(of(NIGHT), (json!([lost("u-ctx", "Window", "4096"), lost("u-kv", "KV kind", "q8_0")]), Value::Null));
    assert_eq!(of(DAY), (json!([lost("u-ctx", "Window", "8192")]), Value::Null));
    assert_eq!(of(DAWN), (json!([]), Value::Null));
    let cells = [NIGHT, DAY, DAWN];
    let before = cells.map(|cell| yard.slot(cell));
    yard.moved(&cells);
    assert_eq!(cells.map(|cell| yard.slot(cell)["values"].clone()), [json!({}), json!({}), json!({})]);
    yard.moves().back(&json!({"engine": "sierra", "at": yard.told()["last"]["at"]})).unwrap();
    assert_eq!(cells.map(|cell| yard.slot(cell)), before);
}

/// An engine an agent installed may take no settings on any version. Its builds keep none, and a move writes none into them.
#[test]
fn a_build_that_keeps_no_settings_goes_and_comes_back_without_them() {
    let yard = Yard::new("moves-no-settings");
    for at in [0, 1] {
        let line = json!("{home}/serve --port {port} --model {model}");
        yard.app.admin.saving(|doc| doc["engineIds"]["ids"][at]["launch"]["command"] = line);
    }
    yard.change(DAY, |slot| drop(slot.as_object_mut().unwrap().remove("values")));
    let before = yard.slot(DAY);
    yard.moved(&[DAY]);
    assert_eq!((yard.slot(DAY)["engineId"].clone(), yard.slot(DAY).get("values")), (json!("E2"), None));
    yard.moves().back(&json!({"engine": "sierra", "at": yard.told()["last"]["at"]})).unwrap();
    assert_eq!(yard.slot(DAY), before);
}

/// A line that writes none is seen on an engine of the registry too, whose builds keep their settings on whatever line. Where neither line writes them a build goes with them as it is.
#[test]
fn a_line_that_writes_no_setting_is_seen_on_an_engine_of_the_registry_too() {
    const GUEST: &str = "c4a1b2c3d";
    let yard = Yard::new("moves-to-a-bare-line-basalt");
    yard.app.admin.saving(|doc| {
        for (number, version, place) in [("E4", "0.8.0", 4), ("E5", "0.9.0", 5)] {
            let mut row = Yard::id(number, version, place);
            row["engine"] = json!("basalt");
            doc["engineIds"]["ids"].as_array_mut().unwrap().push(row);
            doc["paramEntries"]["u-ctx"]["commands"][number] = json!({"words": ["--ctx", "{v}"]});
        }
        doc["engineIds"]["next"] = json!(6);
        let mut topology = Topology::of(doc);
        let list = topology.hosts()["box"]["installedEngines"].as_array_mut().unwrap();
        for version in ["0.8.0", "0.9.0"] {
            list.push(json!({"engine": "basalt", "version": version, "state": "installed", "path": format!("/x/{version}"), "sizeBytes": 1}));
        }
        let config = json!({"RUNNER": "basalt", "MODEL_FILE": "Org/M-GGUF/Q4/m.gguf"});
        let guest = json!({"id": GUEST, "hostId": "box", "engineId": "E4", "label": "Guest", "config": config, "values": {"u-ctx": "8192"}});
        topology.put_slot(GUEST, guest);
    });
    let turns = || {
        let said = yard.moves().preview(&json!({"engine": "basalt", "to": Yard::seen("E5", "0.9.0")})).unwrap();
        let row = said["builds"].as_array().unwrap().iter().find(|row| row["cellId"] == GUEST).unwrap().clone();
        assert_eq!(row["refused"], Value::Null);
        (said["takesSettings"].clone(), row["lost"].clone(), row["woken"].clone())
    };
    let bare = |at: usize| {
        let line = json!("{home}/serve --port {port} --model {model}");
        yard.app.admin.saving(|doc| doc["engineIds"]["ids"][at]["launch"]["command"] = line);
    };
    assert_eq!(turns(), (json!(true), json!([]), json!([])), "negative: both lines write it");
    bare(4);
    let lost = json!([{"alias": "u-ctx", "name": "Window", "value": "8192", "known": false}]);
    assert_eq!(turns(), (json!(false), lost, json!([])));
    bare(3);
    assert_eq!(turns(), (json!(false), json!([]), json!([])), "neither line writes it: nothing is lost and nothing begins");
    let builds = json!([{"cellId": GUEST, "rowId": Yard::key("E4"), "lost": [], "woken": [], "same": null}]);
    yard.moves().go(&json!({"engine": "basalt", "to": Yard::seen("E5", "0.9.0"), "newest": "0.9.0", "builds": builds})).unwrap();
    let slot = yard.slot(GUEST);
    assert_eq!((slot["engineId"].clone(), slot["values"].clone()), (json!("E5"), json!({"u-ctx": "8192"})));
}

/// A value the build holds for nothing on the old version begins to act on the new one, which has a command for it: nothing is lost, and the model starts with a
/// word it never had. The window says it before the move, so it is a part of what its asker saw. One that writes on both, or on neither, is no news.
#[test]
fn a_value_that_begins_to_act_on_the_new_version_is_said_and_goes_along() {
    let yard = Yard::new("moves-woken");
    yard.app.admin.saving(|doc| {
        let alias = |id: &str, name: &str, kind: Value, commands: Value| {
            json!({"id": id, "name": name, "comment": "Only one of the versions has it.", "group": ParamGroups::SEED[0], "place": 9, "role": null,
                   "template": kind, "commands": commands})
        };
        let switch = |on: Value, off: Value| json!({"on": on, "off": off});
        doc["paramEntries"]["u-fast"] = alias("u-fast", "Fast path", json!({"type": "number", "integer": true}), json!({"E2": {"words": ["--fast", "{v}"]}}));
        // «off» is said by nothing on the old version, and by a word on the new one.
        let kinds = json!({"E1": switch(json!(["--mmap"]), json!([])), "E2": switch(json!(["--mmap"]), json!(["--no-mmap"]))});
        doc["paramEntries"]["u-map"] = alias("u-map", "Mapped file", json!({"type": "boolean"}), kinds);
        let aux = json!({"E2": {"words": ["--aux", "{v}"], "places": {"card": [], "ram": ["--aux", "{v}"], "ssd": []}}});
        doc["paramEntries"]["u-aux"] = alias("u-aux", "Second file", json!({"type": "file", "extensions": [".gguf"]}), aux);
    });
    let woken = |cell: &str| {
        let said = plan(&yard);
        let row = said["builds"].as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap().clone();
        (row["woken"].clone(), row["lost"].clone())
    };
    yard.change(DAY, |slot| slot["values"] = json!({"u-ctx": "4096", "u-map": true}));
    assert_eq!(woken(DAY), (json!([]), json!([])), "negative: it writes on both");
    let seen_silent = yard.request(&[DAY]);
    yard.change(DAY, |slot| slot["values"] = json!({"u-ctx": "4096", "u-fast": "3", "u-map": false}));
    let begins = json!([{"alias": "u-fast", "name": "Fast path", "value": "3"}, {"alias": "u-map", "name": "Mapped file", "value": false}]);
    assert_eq!(woken(DAY), (begins, json!([])));
    let placed = json!({"place": "ram", "value": "/models/aux.gguf"});
    yard.change(NIGHT, |slot| slot["values"] = json!({"u-ctx": "4096", "u-aux": placed}));
    let begins = json!([{"alias": "u-aux", "name": "Second file", "value": placed}]);
    assert_eq!(woken(NIGHT), (begins, json!([])), "a file with a place of its own");
    let before = yard.text();
    let (status, key, _) = Yard::refusal(yard.moves().go(&seen_silent));
    assert_eq!((status, key, yard.text() == before), (409, "engineMoveChanged", true), "its asker saw no setting begin");
    yard.moved(&[DAY]);
    assert_eq!(yard.slot(DAY)["values"], json!({"u-ctx": "4096", "u-fast": "3", "u-map": false}));
    assert_eq!(yard.told()["last"]["builds"][0]["back"], json!(true));
    // The move took nothing off the build. What a person takes off it on the new version stays off on the way back.
    yard.change(DAY, |slot| slot["values"] = json!({"u-ctx": "4096"}));
    yard.moves().back(&json!({"engine": "sierra", "at": yard.told()["last"]["at"]})).unwrap();
    assert_eq!((yard.slot(DAY)["engineId"].clone(), yard.slot(DAY)["values"].clone()), (json!("E1"), json!({"u-ctx": "4096"})));
}

/// A build of before the engine IDs names none. It starts on the first one of its engine, and so needs that version; a move takes a build from an
/// engine ID and back to it, and this one has none to go back to.
#[test]
fn a_build_that_names_no_engine_id_stands_on_the_first_one_and_is_not_offered() {
    let yard = Yard::new("moves-unnamed");
    yard.app
        .admin
        .saving(|doc| (doc["engineIds"]["ids"][0]["place"], doc["engineIds"]["ids"][1]["place"]) = (json!(1), json!(2)));
    yard.change(NIGHT, |slot| drop(slot.as_object_mut().unwrap().remove("engineId")));
    let cells: Vec<Value> = plan(&yard)["builds"].as_array().unwrap().iter().map(|row| row["cellId"].clone()).collect();
    assert_eq!(cells, [json!(DAY), json!(DAWN)]);
    let night = json!({"cellId": NIGHT, "name": "Night shift", "hostId": "box", "running": false, "number": null});
    assert_eq!(yard.version("0.8.0")["builds"][0], night);
}

/// Check 7 of the note: a build of an on-demand group answers its first request after the move. What its last run took is another version's figure, so the
/// group weighs nothing: the build goes on the card of its settings, else back on the one the group put it on last. One that has neither is said before the
/// move, by the group's own rule.
#[test]
fn a_build_of_an_on_demand_group_has_a_card_after_the_move_or_says_before_it_that_it_has_none() {
    use crate::domain::aliases::AliasRoles;
    use crate::domain::assembly::AssemblyFields;
    use crate::fleet::on_demand::OnDemandGroups;
    use crate::fleet::server_cells::RunMeasure;
    let yard = Yard::new("moves-group");
    let far = "c4a1b2c3d";
    yard.app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let gpu = |index: u32| json!({"index": index, "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": 32_607, "memoryFreeMiB": 32_607});
        Coerce::put(&mut topology.hosts()["box"], "gpus", json!([gpu(0), gpu(1)]));
        let mut other = topology.slot(NIGHT);
        (other["id"], other["label"]) = (json!(far), json!("Far shift"));
        topology.put_slot(far, other);
        // The group holds GPU 1. The settings of the first three name GPU 0, where nobody of the group goes.
        for (at, (cell, card)) in [(NIGHT, 0), (far, 0), (DAY, 0), (DAWN, 1)].into_iter().enumerate() {
            let slot = topology.find_slot(cell).unwrap();
            Coerce::put(&mut slot["config"], "MODEL_NAME", json!(format!("shift-{at}")));
            Coerce::put(&mut slot["config"], "ENV", json!(format!("CUDA_VISIBLE_DEVICES={card}")));
        }
        Coerce::put(topology.find_slot(NIGHT).unwrap(), "onDemandCard", json!(1));
        let group = json!({"hostId": "box", "cards": [1], "cellIds": [NIGHT, far, DAWN], "sliceMinutes": 5, "waitSeconds": 60, "on": true});
        topology.named("onDemandGroups").insert("g11111111".to_string(), group);
    });
    let settings = json!({"by": "settings", "fixed": "its last run was not measured as it stands", "fixedReason": "unmeasured", "needMiB": null,
                          "takes": [1], "refused": [], "words": null});
    let mut nowhere = settings.clone();
    nowhere["takes"] = json!([]);
    nowhere["refused"] = json!([{"card": 1, "reason": "settings", "setCard": 0}]);
    nowhere["words"] = json!(format!(
        "{far} runs on GPU 0 by its settings, which is no card of the group (GPU 1), and is not moved: its last run was not measured as it stands"
    ));
    // On the version it stands on `far` is measured, and so goes where it fits. That is no figure of the version it goes to.
    let ready = json!({"at": 4_000, "healthSeconds": 3.0, "vramMiB": [{"card": 1, "mib": 9_000}], "ramMiB": 500});
    yard.app.admin.saving(|doc| {
        let fields = AssemblyFields::read(&yard.app.runners).unwrap().placed_by(&AliasRoles::of(doc, &yard.app.runners).unwrap());
        RunMeasure::follow(&mut Topology::of(doc), &fields, "box", &json!({"llamaNodes": [{"id": far, "ready": ready}]}));
    });
    let groups = || OnDemandGroups::of(&yard.app).list("box").unwrap()["groups"][0]["cells"].clone();
    assert_eq!((&groups()[1]["cardFit"]["by"], &groups()[1]["cardFit"]["takes"]), (&json!("lastRun"), &json!([1])));
    let said = plan(&yard);
    let fit =
        |cell: &str| said["builds"].as_array().unwrap().iter().find(|row| row["cellId"] == cell).unwrap()["cardFit"].clone();
    assert_eq!((fit(NIGHT), fit(far), fit(DAY), fit(DAWN)), (settings.clone(), nowhere, Value::Null, settings));
    yard.moved(&[NIGHT, DAWN]);
    let goes = |at: usize| groups()[at]["goes"].clone();
    assert_eq!((goes(0), goes(2)), (json!({"card": 1, "reason": "free"}), json!({"card": 1, "reason": "free"})));
}

/// Attention point 2: the start a machine keeps for its boot goes with its build to the new version, and back with it. One of a build that is not on
/// autostart is not made.
#[test]
fn a_start_kept_for_a_boot_is_made_anew_for_a_moved_build() {
    use crate::tests::StandIn;
    let yard = Yard::new("moves-boot");
    let mut state = json!({"controllerUrl": "http://controller", "host": {"id": "box", "name": "Box"}, "scoutVersion": "2.80.0", "autostart": [DAY]});
    Coerce::put(&mut state, "installedEngines", Yard::machine("Box", &["0.6.0", "0.8.0", "0.10.0"])["installedEngines"].clone());
    let row = |path: &str, body: &Value| (path.to_string(), "200 OK".to_string(), String::new(), body.to_string().into_bytes());
    let scout = StandIn::table_whole(vec![
        row("/api/state", &state),
        row("/api/pairing", &json!({"hostId":"box"})),
        row("/api/llama-node/autostart", &json!({"ok": true, "autostart": [DAY]})),
    ]);
    yard.app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        Coerce::put(&mut topology.hosts()["box"], "agentUrl", json!(scout.address()));
        Coerce::put(&mut topology.hosts()["box"], "autostart", json!([DAY]));
    });
    yard.moved(&[NIGHT, DAY]);
    assert_eq!(
        scout.targets(),
        ["/api/state", "/api/pairing", "/api/llama-node/autostart"],
        "the one build it starts at its boot"
    );
    let sent = scout.asked().pop().unwrap();
    assert!(sent.contains(DAY) && sent.contains("engines/sierra/0.10.0"), "{sent}");
    yard.moves().back(&json!({"engine": "sierra", "at": 5_000})).unwrap();
    assert_eq!(scout.targets().len(), 6, "asked again: {:?}", scout.targets());
    let sent = scout.asked().pop().unwrap();
    assert!(sent.contains(DAY) && sent.contains("engines/sierra/0.8.0"), "{sent}");
}
