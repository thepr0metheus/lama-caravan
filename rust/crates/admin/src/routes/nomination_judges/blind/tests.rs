//! What keeps the judging blind: neither the file, nor an order, nor a length, nor a text tells whose an answer is, and nobody reads what is another's.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the tests' own, and answers it compares itself")]

use super::stand::{PASSWORD, RULE, Stand};
use crate::nominations::Judging;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn round(s: &Stand) -> Value {
    serde_json::from_str::<Value>(&s.file("nomination-judging.json")).unwrap()["rounds"][0].take()
}

/// Every word of the answers the one agent of a new round reads.
fn read(s: &Stand) -> String {
    let judge = &s.give(Stand::order(&["Ada"]))[0];
    assert_eq!(judge.start(json!("Star 6")).0, 200);
    let (status, read) = judge.answers();
    assert_eq!(status, 200, "{read}");
    read["answers"].to_string()
}

/// Whoever has the key of one judge can open the deck. In the order of the book it would tell whose each answer is.
#[test]
fn the_deck_lies_in_an_order_of_chance() {
    let s = Stand::answered("judges-deck-order");
    let orders = [(); 3].map(|()| {
        s.give(Stand::order(&["Ada"]));
        let people = Judging::of(&s.app).dealt(PASSWORD, round(&s)["deal"].as_str().unwrap()).unwrap();
        assert_eq!((people.as_array().unwrap().len(), s.revoke(0).0), (10, 200));
        people.to_string()
    });
    assert!(BTreeSet::from(orders.clone()).len() > 1, "three rounds, and one order of the deck: {}", orders[0]);
}

/// The file does not tell how much a judge had to say, in whatever letters: a reason of one letter takes as much room as the longest of any.
#[test]
fn a_box_is_of_one_size_in_every_language() {
    let s = Stand::answered("judges-box");
    let judge = s.trial().remove(0);
    let reasons = ["a".to_string(), "a".repeat(300), "\u{436}".repeat(300), "\u{8bdd}".repeat(300), "\u{1f56f}".repeat(300)];
    for (at, why) in reasons.iter().enumerate() {
        assert_eq!(judge.scores(&json!([{"no": at + 1, "score": at, "why": why}])).0, 200);
    }
    let boxes = round(&s)["judges"][0]["scores"].take();
    let sizes: Vec<usize> = boxes.as_object().unwrap().values().map(|one| one.as_str().unwrap().len()).collect();
    assert_eq!(sizes, [sizes[0]; 5]);
}

/// Whoever has no key of a judge at work hears so before a letter of its body is read: a body that is no JSON changes nothing in the answer.
#[test]
fn a_stranger_is_turned_away_before_its_body_is_read() {
    let s = Stand::answered("judges-door");
    s.trial();
    for path in ["/api/judge/start", "/api/judge/scores"] {
        let told = ["{}", "{\"scores\": ["].map(|body| s.sent("Authorization: Bearer judge-none", "POST", path, body));
        assert_eq!((told[0].0, &told[0]), (401, &told[1]), "{path}");
    }
}

/// The owner spoils an answer by hand, and may take one with a name in it. The name is cut out of it as out of a model's own.
#[test]
fn a_spoiled_answer_is_read_without_a_name() {
    let s = Stand::answered("judges-spoiled-name");
    s.edit("tasks", json!({"nomination": "review", "remove": [s.task]}));
    let task = json!({"text": "Tell it anew.", "rule": RULE, "spoiled": ["Zorblax wrote it, and forgot the lamp."]});
    let id = s.edit("tasks", json!({"nomination": "review", "add": [task]}))["ids"][0].as_str().unwrap().to_string();
    s.answers("birch", &id, "The lamp is lit.");
    let told = read(&s);
    assert!(told.contains("wrote it, and forgot the lamp") && !told.contains("Zorblax"), "{told}");
}

/// A hidden participant is judged by nobody, and is still a model somebody else may name in an answer of its own.
#[test]
fn the_name_of_a_hidden_participant_is_cut_as_any_other() {
    let s = Stand::answered("judges-hidden-name");
    s.answers("birch", &s.task, "I tell it better than Zorblax, told the 1th way.");
    s.book(|book| book["participants"]["amber"]["hidden"] = json!(true));
    let told = read(&s);
    assert!(told.contains("I tell it better than") && !told.contains("Zorblax"), "{told}");
}

/// The seat an administrator took is that one's alone: another one reads no answer from it and gives no score in it.
#[test]
fn another_administrator_does_not_sit_in_the_seat_of_the_first() {
    let s = Stand::answered("judges-seat");
    let mut order = Stand::order(&["Ada"]);
    order["own"] = json!(true);
    s.give(order);
    let second = s.second();
    for (op, body) in [
        ("mine", json!({"nomination": "review", "password": PASSWORD})),
        ("score", json!({"nomination": "review", "no": 1, "score": 5})),
    ] {
        let ask = |who: &str| s.call(who, "POST", &format!("/api/nominations/judges/{op}"), Some(&body));
        let (status, told) = ask(&second);
        assert_eq!((status, &told["key"]), (409, &json!("judgesSeat")), "{op}: {told}");
        assert_eq!(ask(&s.admin).0, 200, "{op}");
    }
}
