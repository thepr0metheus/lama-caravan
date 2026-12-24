//! A move taken back.

use super::*;

fn back(yard: &Yard, cells: Option<&[&str]>) -> Value {
    let at = yard.told()["last"]["at"].clone();
    let mut body = json!({"engine": "sierra", "at": at});
    if let Some(cells) = cells {
        Coerce::put(&mut body, "cells", json!(cells));
    }
    yard.moves().back(&body).unwrap()
}

/// The key of why build `cell` did not go back.
fn why(answer: &Value, cell: &str) -> Value {
    answer["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["cellId"] == cell)
        .map_or(Value::Null, |row| row["why"]["key"].clone())
}

/// The document after a move and its way back is the document before them, to the byte: the engine IDs, the settings the move took off, the moment they
/// were saved, and no word of the move.
#[test]
fn a_move_taken_back_leaves_the_document_it_found() {
    let yard = Yard::new("moves-back");
    yard.change(DAWN, |slot| drop(slot.as_object_mut().unwrap().remove("updatedAt")));
    let before = yard.text();
    yard.moved(&[NIGHT, DAY, DAWN]);
    assert_ne!(yard.text(), before, "the condition: they were moved");
    yard.clock.pass(600);
    let writes = yard.writes();
    let answer = back(&yard, None);
    assert_eq!((answer["returned"].clone(), answer["skipped"].clone()), (json!([NIGHT, DAY, DAWN]), json!([])));
    assert_eq!(yard.text(), before);
    assert_eq!(yard.writes(), writes + 1);
}

/// A move made in two steps goes back as one, and each build gets the moment it was saved at before its own step.
#[test]
fn a_move_made_in_steps_goes_back_whole() {
    let yard = Yard::new("moves-back-steps");
    let before = yard.text();
    yard.moved(&[NIGHT]);
    yard.clock.pass(60);
    yard.moved(&[DAY, DAWN]);
    yard.clock.pass(60);
    assert_eq!(back(&yard, None)["returned"], json!([NIGHT, DAY, DAWN]));
    assert_eq!(yard.text(), before);
}

/// One build goes back and the others stay: the move is there for them still.
#[test]
fn one_build_goes_back_alone() {
    let yard = Yard::new("moves-back-one");
    yard.moved(&[NIGHT, DAY]);
    let answer = back(&yard, Some(&[NIGHT]));
    assert_eq!(answer["returned"], json!([NIGHT]));
    assert_eq!((yard.slot(NIGHT)["engineId"].clone(), yard.slot(DAY)["engineId"].clone()), (json!("E1"), json!("E2")));
    assert_eq!(yard.told()["last"]["builds"].as_array().unwrap().len(), 1);
}

/// Builds named in any other way than as a list take nothing back: read as «all of them», a fault of a script would put back more than it asked for.
#[test]
fn builds_that_are_not_a_list_take_nothing_back() {
    let yard = Yard::new("moves-back-odd");
    yard.moved(&[NIGHT, DAY]);
    let before = yard.text();
    for odd in [json!(NIGHT), json!(null), json!([]), json!([NIGHT, 7]), json!({"cellId": NIGHT})] {
        let refused = yard.moves().back(&json!({"engine": "sierra", "at": 5_000, "cells": odd})).unwrap_err();
        assert_eq!((refused.status, refused.message.as_str()), (400, "cells must name the builds to put back"), "{odd}");
    }
    assert_eq!(yard.text(), before);
}

/// What a person changed after the move stays: another setting, a name, and a value given anew for the very setting the move took off.
#[test]
fn what_a_person_changed_since_stays() {
    let yard = Yard::new("moves-back-edited");
    yard.moved(&[NIGHT, DAY]);
    yard.clock.pass(60);
    yard.change(NIGHT, |slot| {
        (slot["label"], slot["values"]["u-ctx"], slot["updatedAt"]) = (json!("Late shift"), json!("6144"), json!(5_060));
    });
    yard.change(DAY, |slot| slot["values"]["u-kv"] = json!("f16"));
    yard.clock.pass(60);
    assert_eq!(back(&yard, None)["skipped"], json!([]));
    let night = yard.slot(NIGHT);
    assert_eq!(night["values"], json!({"u-ctx": "6144", "u-kv": "q8_0"}), "its new window and the kind of KV cache it lost");
    assert_eq!(
        (night["label"].clone(), night["updatedAt"].clone()),
        (json!("Late shift"), json!(5_120)),
        "saved after the move: not as it was"
    );
    assert_eq!(yard.slot(DAY)["values"]["u-kv"], "f16");

    let yard = Yard::new("moves-back-given-anew");
    yard.moved(&[NIGHT]);
    yard.change(NIGHT, |slot| slot["values"]["u-kv"] = json!("f16"));
    back(&yard, None);
    assert_eq!(yard.slot(NIGHT)["values"]["u-kv"], "f16", "the value given since, not the one the move took off");
}

/// A build put by hand on another engine ID, and one deleted, are no more the move's: each is named, and the third goes back.
#[test]
fn a_build_somebody_put_elsewhere_is_left_where_it_is() {
    let yard = Yard::new("moves-back-elsewhere");
    yard.moved(&[NIGHT, DAY, DAWN]);
    yard.put_on(DAY, "E3");
    assert!(ServerCells::of(&yard.app).delete_slot(DAWN));
    let answer = back(&yard, None);
    assert_eq!(answer["returned"], json!([NIGHT]));
    assert_eq!((why(&answer, DAY), why(&answer, DAWN)), (json!("engineMoveBuildElsewhere"), json!("engineMoveBuildGone")));
    assert_eq!(answer["skipped"][1]["name"], "Dawn shift", "named though it is deleted");
    assert_eq!(yard.slot(DAY)["engineId"], "E3");
    let last = yard.told()["last"].clone();
    let stay: Vec<Value> = last["builds"].as_array().unwrap().iter().map(|build| build["cellId"].clone()).collect();
    assert_eq!(stay, [json!(DAY), json!(DAWN)], "the strip goes on saying which did not go back");
}

/// The engine ID the move put it on was deleted, its number given to another version and the build put on that one by hand: it stands on the number the
/// move said, and not where the move put it.
#[test]
fn a_build_on_another_row_of_the_same_number_is_elsewhere() {
    let yard = Yard::new("moves-back-number");
    yard.moved(&[NIGHT]);
    yard.app.admin.saving(|doc| doc["engineIds"]["ids"][1]["rowId"] = json!("r-00000000000000ff"));
    let told = yard.told()["last"]["builds"][0].clone();
    assert_eq!(
        (told["state"].clone(), told["back"].clone(), told["held"].clone()),
        (json!("elsewhere"), json!(false), Value::Null)
    );
    assert_eq!(why(&back(&yard, None), NIGHT), "engineMoveBuildElsewhere");
    assert_eq!(yard.slot(NIGHT)["engineId"], "E2");
}

/// The engine ID it stood on is looked for by its row: deleted, its number may be another row's already (#708), and that is not its place.
#[test]
fn a_build_goes_back_to_the_row_it_stood_on_and_not_to_its_number() {
    let yard = Yard::new("moves-back-row");
    yard.moved(&[DAWN]);
    yard.app.admin.saving(|doc| {
        crate::domain::engine_ids::EngineIds::remove(doc, &yard.app.runners, &json!({"number": "E3"})).unwrap();
        let said = json!({"engine": "sierra", "version": {"kind": "exact", "value": "0.6.0"},
                          "launch": {"command": "{home}/serve --port {port} --model {model} {commands}", "health": "/health"}});
        let made = crate::domain::engine_ids::EngineIds::put(doc, &yard.app.runners, &said).unwrap();
        assert_eq!(made["engineId"]["number"], "E3", "the condition: the number is given again");
    });
    let answer = back(&yard, None);
    assert_eq!((answer["returned"].clone(), why(&answer, DAWN)), (json!([]), json!("engineMoveIdGone")));
    assert_eq!(yard.slot(DAWN)["engineId"], "E2");
    assert_eq!(answer["engines"], yard.moves().state().unwrap()["engines"]);
}

/// An engine ID that goes by its package names the version the package pins, and another release of the caravan may pin another one. The row is the same:
/// nobody put the build on another engine ID, and it goes back from such a row and back to it — to the version the package pins by then, which the strip
/// says. A row of one version is another place once it names another.
#[test]
fn a_row_that_goes_by_its_package_is_the_same_row_when_the_package_pins_another_version() {
    const GUEST: &str = "c4a1b2c3d";
    let yard = Yard::new("moves-back-package");
    let pin = yard.app.runners.plan("moonshine").unwrap().version().to_string();
    let (by_package, by_version) = (json!({"kind": "package"}), json!({"kind": "exact", "value": "9.9.9"}));
    yard.app.admin.saving(|doc| {
        for (number, version, place) in [("E4", &by_package, 4), ("E5", &by_version, 5)] {
            let row = json!({"number": number, "rowId": Yard::key(number), "name": null, "engine": "moonshine", "version": version, "place": place});
            doc["engineIds"]["ids"].as_array_mut().unwrap().push(row);
        }
        doc["engineIds"]["next"] = json!(6);
        let mut topology = Topology::of(doc);
        let list = topology.hosts()["box"]["installedEngines"].as_array_mut().unwrap();
        for version in [pin.as_str(), "9.9.9"] {
            list.push(json!({"engine": "moonshine", "version": version, "state": "installed", "path": format!("/x/{version}"), "sizeBytes": 1}));
        }
        let config = json!({"RUNNER": "moonshine", "MOONSHINE_MODEL": "en"});
        topology.put_slot(GUEST, json!({"id": GUEST, "hostId": "box", "engineId": "E4", "label": "Guest", "config": config}));
    });
    let told = || {
        let said = yard.moves().state().unwrap();
        said["engines"].as_array().unwrap().iter().find(|engine| engine["engine"] == "moonshine").cloned().unwrap()
    };
    let last = || told()["last"].clone();
    let go = |from: &str, to: &str, version: &str| {
        let builds = json!([{"cellId": GUEST, "rowId": Yard::key(from), "lost": [], "woken": [], "same": null}]);
        let to = json!({"number": to, "rowId": Yard::key(to), "version": version});
        yard.moves().go(&json!({"engine": "moonshine", "to": to, "newest": "9.9.9", "builds": builds})).unwrap();
    };
    // The move was made while the package pinned another version: that one is written of it.
    let pinned_then = |at: &str| {
        yard.app.admin.saving(|doc| *doc["engineMoves"]["moonshine"]["last"].pointer_mut(at).unwrap() = json!("0.0.9"));
    };
    let back = || yard.moves().back(&json!({"engine": "moonshine", "at": last()["at"]})).unwrap()["returned"].clone();

    go("E4", "E5", "9.9.9");
    pinned_then("/builds/0/from/version");
    let build = last()["builds"][0].clone();
    assert_eq!(
        (build["state"].clone(), build["back"].clone(), build["held"].clone()),
        (json!("waits"), json!(true), Value::Null)
    );
    assert_eq!(build["from"], json!({"number": "E4", "rowId": Yard::key("E4"), "version": pin}), "the version it goes back to");
    let versions = told()["versions"].clone();
    let pinned = versions.as_array().unwrap().iter().find(|one| one["version"] == pin.as_str()).unwrap();
    assert_eq!(pinned["left"][0]["cellId"], GUEST, "without this version it has no way back");
    assert_eq!((back(), yard.slot(GUEST)["engineId"].clone()), (json!([GUEST]), json!("E4")));

    yard.put_on(GUEST, "E5");
    go("E5", "E4", &pin);
    pinned_then("/to/version");
    let build = last()["builds"][0].clone();
    assert_eq!((build["state"].clone(), build["back"].clone()), (json!("waits"), json!(true)), "nobody put it elsewhere");
    assert_eq!((back(), yard.slot(GUEST)["engineId"].clone()), (json!([GUEST]), json!("E5")));

    // A window that saw another version of the row moves nothing: the person has not seen this one.
    let old = json!({"number": "E4", "rowId": Yard::key("E4"), "version": "0.0.9"});
    let refused = Yard::refusal(yard.moves().preview(&json!({"engine": "moonshine", "to": old})));
    assert_eq!((refused.0, refused.1), (409, "engineMoveTargetGone"));

    // Negative: E5 names another version by a hand.
    yard.put_on(GUEST, "E4");
    go("E4", "E5", "9.9.9");
    yard.app.admin.saving(|doc| doc["engineIds"]["ids"][4]["version"]["value"] = json!(pin));
    assert_eq!(last()["builds"][0]["state"], "elsewhere");
}

/// A version the machine no more has takes no build back: it would not start there.
#[test]
fn a_build_does_not_go_back_to_a_version_its_machine_lost() {
    let yard = Yard::new("moves-back-folder");
    yard.moved(&[NIGHT]);
    yard.app.admin.saving(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), Yard::machine("Box", &["0.10.0"]));
    });
    assert_eq!(why(&back(&yard, None), NIGHT), "engineVersionNotThere");
    assert_eq!(yard.slot(NIGHT)["engineId"], "E2");
}

/// The strip promises a way back by the very rule that takes a build back. A setting the move took off is deleted since, or takes its value no more: the
/// build has no way back while it is so, and the strip and the answer say why in the same words. One given a value anew goes back with that.
#[test]
fn a_build_whose_setting_cannot_come_back_is_promised_no_way_back() {
    use crate::domain::aliases::Aliases;
    let yard = Yard::new("moves-back-values");
    yard.moved(&[NIGHT, DAY]);
    let promised = |at: usize| {
        let build = yard.told()["last"]["builds"][at].clone();
        (build["back"].clone(), build["held"].clone())
    };
    let takes = |kinds: Value| yard.app.admin.saving(|doc| doc["paramEntries"]["u-kv"]["commands"]["E1"]["choices"] = kinds);
    let free = (json!(true), Value::Null);
    assert_eq!((promised(0), promised(1)), (free.clone(), free.clone()));
    takes(json!(["f16"]));
    let (goes, held) = promised(0);
    let said = json!({"version": "0.8.0", "name": "KV kind", "value": "q8_0"});
    assert_eq!((goes, held["key"].clone(), held["params"].clone()), (json!(false), json!("engineMoveNotTaken"), said));
    assert_eq!(promised(1), free, "negative: the other one lost nothing");
    yard.change(NIGHT, |slot| slot["values"]["u-kv"] = json!("f16"));
    assert_eq!(promised(0), free, "a value given since, which it takes");
    yard.change(NIGHT, |slot| drop(slot["values"].as_object_mut().unwrap().remove("u-kv")));
    let answer = back(&yard, None);
    assert_eq!((answer["returned"].clone(), answer["skipped"][0]["why"].clone()), (json!([DAY]), held));
    takes(json!(["f16", "q8_0"]));
    assert_eq!(promised(0), free);
    yard.app.admin.saving(|doc| Aliases::remove(doc, &yard.app.runners, &json!({"id": "u-kv"})).unwrap());
    let (goes, held) = promised(0);
    let why = (held["key"].clone(), held["params"].clone());
    assert_eq!((goes, why), (json!(false), (json!("engineMoveValueGone"), json!({"value": "q8_0"}))));
    assert_eq!(back(&yard, None)["skipped"][0]["why"], held);
}

/// The launch line of the engine ID it stood on lost its `{commands}` since: the build goes back there with everything it had, and its settings lie in it until
/// the line writes them again.
#[test]
fn a_build_goes_back_with_its_settings_on_a_line_that_writes_none() {
    let yard = Yard::new("moves-back-bare-line");
    let (night, day) = (yard.slot(NIGHT), yard.slot(DAY));
    yard.moved(&[NIGHT, DAY]);
    yard.app
        .admin
        .saving(|doc| doc["engineIds"]["ids"][0]["launch"]["command"] = json!("{home}/serve --port {port} --model {model}"));
    let last = yard.told()["last"]["builds"].clone();
    assert_eq!((last[0]["back"].clone(), last[1]["back"].clone()), (json!(true), json!(true)));
    assert_eq!(back(&yard, None)["returned"], json!([NIGHT, DAY]));
    assert_eq!((yard.slot(NIGHT), yard.slot(DAY)), (night, day), "the one the move took off too");

    // Its settings were let go on the new version: the one the move took off is still its own.
    yard.app.admin.saving(|doc| doc["engineIds"]["ids"][0] = Yard::id("E1", "0.8.0", 2));
    yard.moved(&[NIGHT]);
    yard.change(NIGHT, |slot| drop(slot.as_object_mut().unwrap().remove("values")));
    yard.app
        .admin
        .saving(|doc| doc["engineIds"]["ids"][0]["launch"]["command"] = json!("{home}/serve --port {port} --model {model}"));
    assert_eq!(back(&yard, None)["returned"], json!([NIGHT]));
    assert_eq!(yard.slot(NIGHT)["values"], json!({"u-kv": "q8_0"}));
}

/// Somebody else moved the builds again, or put the result away: what this page would take back is not what it shows.
#[test]
fn a_way_back_of_another_move_is_refused() {
    let yard = Yard::new("moves-back-other");
    yard.moved(&[NIGHT]);
    yard.clock.pass(5);
    yard.moved(&[DAY]);
    let before = yard.text();
    assert_eq!(Yard::refusal(yard.moves().back(&json!({"engine": "sierra", "at": 5_000}))).1, "engineMoveOver");
    assert_eq!(yard.text(), before);
}
