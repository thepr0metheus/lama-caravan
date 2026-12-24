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
