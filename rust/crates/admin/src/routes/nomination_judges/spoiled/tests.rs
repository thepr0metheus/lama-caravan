//! What was done to an answer spoiled on purpose (#779): the agent that wrote it says so beside the text, the owner reads it with the open names, and nobody else at all.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the tests' own, and answers it compares itself")]

use super::stand::{JUDGES, Judge, PASSWORD, RULE, Stand};
use crate::nominations::Answers;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const WHAT: &str = "Two words of another tale are put in";

fn names(s: &Stand) -> Value {
    let (status, told) = s.owner("judges/names", json!({"nomination": "review", "password": PASSWORD}));
    assert_eq!(status, 200, "{told}");
    told
}

/// The caravan with a judged category, and a task in it that `spoiled` comes with; one participant has answered it.
fn told(name: &str, spoiled: Value) -> (Stand, String) {
    let s = Stand::new(name);
    assert_eq!(s.owner("answers/make", json!({"password": PASSWORD})).0, 200);
    s.edit("save", json!({"id": "review", "name": "Tales", "meaning": "Tells a tale whole.", "check": "judges"}));
    let add = json!([{"text": "Tell the tale of the lamp.", "rule": RULE, "spoiled": spoiled}]);
    let task = s.edit("tasks", json!({"nomination": "review", "add": add}))["ids"][0].as_str().unwrap().to_string();
    s.joins("amber", "Zorblax Uncensored");
    s.answers("amber", &task, "A tale of a lamp, told the 0th way.");
    (s, task)
}

/// Gives every answer the judge reads the score of 5.
fn scored(judge: &Judge<'_>) -> Value {
    let (status, read) = judge.answers();
    assert_eq!(status, 200, "{read}");
    let lines: Vec<Value> =
        read["answers"].as_array().unwrap().iter().map(|one| json!({"no": one["no"], "score": 5, "why": "so so"})).collect();
    assert_eq!(judge.scores(&json!(lines)).0, 200);
    read
}

#[test]
fn what_was_done_to_an_answer_is_told_with_the_names_and_to_the_owner_alone() {
    let spoiled = json!([
        "A tale as it was sent before.",
        {"text": "A tale of a lamp and a stove.", "what": WHAT},
        {"text": "A tale without an end."},
    ]);
    let (s, task) = told("spoiled-what", spoiled);
    let mut order = Stand::order(&["Ada"]);
    order["own"] = json!(true);
    let ada = &s.give(order)[0];
    let started = ada.start(json!("Star 6"));
    assert_eq!(started.0, 200);
    let mine = s.owner("judges/mine", json!({"nomination": "review", "password": PASSWORD}));
    assert_eq!((mine.0, mine.1["tasks"][0]["answers"].as_array().unwrap().len()), (200, 4));
    let read = scored(ada);
    let fields: BTreeSet<Vec<&String>> =
        read["answers"].as_array().unwrap().iter().map(|one| one.as_object().unwrap().keys().collect()).collect();
    assert_eq!(fields.len(), 1, "an answer that says more than the others is no model's: {fields:?}");
    let silent = |whom: &str| {
        for (who, page) in [("the owner", s.page(&s.admin)), ("a viewer", s.page(&s.viewer)), ("an agent", s.page(&s.agent))] {
            assert!(!page.to_string().contains("another tale"), "{whom}: {who} is told {page}");
        }
        for file in ["nominations.json", "nomination-judging.json", "nomination-answers.json"] {
            assert!(!s.file(file).contains("another tale"), "{whom}: {file}");
        }
    };
    silent("the judges are at work");
    for (whom, said) in [
        ("a judge", &read),
        ("a judge that begins", &started.1),
        ("the owner who judges", &mine.1),
        ("the text of a judge", &json!(ada.text)),
    ] {
        assert!(!said.to_string().contains("another tale") && !said.to_string().contains("\"what\""), "{whom}: {said}");
    }
    assert_eq!(s.finish(1).0, 200);
    let told = names(&s);
    let answers: Vec<_> = told["tasks"][&task]["spoiled"].as_array().unwrap().iter().map(|row| row["answer"].clone()).collect();
    assert_eq!(
        answers,
        [
            json!({"text": "A tale as it was sent before."}),
            json!({"text": "A tale of a lamp and a stove.", "what": WHAT}),
            json!({"text": "A tale without an end."}),
        ]
    );
    silent("the names are open");
}

/// A box shut before anybody could say what was done holds the text alone. It opens as it did, beside one that says it.
#[test]
fn a_spoiled_answer_kept_before_there_was_such_a_word_opens_without_it() {
    let (s, task) = told("spoiled-former", json!([{"text": "A tale of a lamp and a stove.", "what": WHAT}, "two"]));
    let former = Answers::of(&s.app).shut("spoiled", &json!({"text": "A tale as it was kept before."}));
    let former = former.map_err(|refusal| refusal.told()).unwrap();
    s.book(|book| book["tasks"][&task]["spoiled"]["boxes"][1] = json!(former));
    let ada = &s.give(Stand::order(&["Ada"]))[0];
    assert_eq!(ada.start(json!("Star 6")).0, 200);
    let read = scored(ada);
    assert!(read["answers"].as_array().unwrap().iter().any(|one| one["text"] == "A tale as it was kept before."), "{read}");
    let told = names(&s);
    let answers: Vec<_> = told["tasks"][&task]["spoiled"].as_array().unwrap().iter().map(|row| &row["answer"]).collect();
    assert_eq!(
        answers,
        [&json!({"text": "A tale of a lamp and a stove.", "what": WHAT}), &json!({"text": "A tale as it was kept before."})]
    );
}

/// A word of what was done is short, and an answer is nothing but its text and that word.
#[test]
fn a_spoiled_answer_is_a_text_or_a_text_with_a_word_of_what_was_done() {
    let (s, _) = told("spoiled-shapes", json!(["one"]));
    let add = |who: &str, path: &str, one: &Value| {
        let revision = s.page(&s.admin)["revision"].clone();
        let task = json!({"text": "Tell a tale.", "rule": RULE, "spoiled": [one]});
        s.call(who, "POST", path, Some(&json!({"revision": revision, "nomination": "review", "add": [task]})))
    };
    let long = "ж".repeat(121);
    let refused = [
        (json!({"what": WHAT}), "nominationInvalid", "spoiled"),
        (json!({"text": " ", "what": WHAT}), "nominationInvalid", "spoiled"),
        (json!({"text": ["one"], "what": WHAT}), "nominationInvalid", "spoiled"),
        (json!({"text": "a".repeat(64 * 1024 + 1), "what": WHAT}), "nominationInvalid", "spoiled"),
        (json!({"text": "one", "what": " "}), "nominationInvalid", "what"),
        (json!({"text": "one", "what": 2}), "nominationInvalid", "what"),
        (json!({"text": "one", "what": null}), "nominationInvalid", "what"),
        (json!({"text": "one", "what": long}), "nominationLimit", "what"),
        (json!({"text": "one", "why": WHAT}), "nominationInvalid", "fields"),
        (json!(["one"]), "nominationInvalid", "spoiled"),
        (json!(1), "nominationInvalid", "spoiled"),
    ];
    let before = s.file("nominations.json");
    for (one, key, field) in &refused {
        for (who, path) in [(&s.admin, "/api/nominations/tasks"), (&s.agent, "/api/agent/nominations/tasks")] {
            let (status, answer) = add(who, path, one);
            assert_eq!(
                (status, answer["key"].as_str(), answer["params"]["field"].as_str()),
                (400, Some(*key), Some(*field)),
                "{one}: {answer}"
            );
        }
    }
    assert_eq!(s.file("nominations.json"), before, "nothing of a refused task is there");
    for one in [json!({"text": "one", "what": "ж".repeat(120)}), json!({"text": "one"}), json!("one")] {
        assert_eq!(add(&s.agent, "/api/agent/nominations/tasks", &one).0, 200, "{one}");
    }
}

/// In «Check of the judges» the judges stand as in the rows over it, whoever was heard in which round: one who judged again stands there where the rows put it.
#[test]
fn the_judges_of_a_spoiled_answer_stand_as_in_the_rows() {
    let (s, task) = told("spoiled-order", json!(["one", "two"]));
    let round = |kind: &str, judges: &[(&str, &str)]| {
        let mut order = Stand::order(&judges.iter().map(|(name, _)| *name).collect::<Vec<_>>());
        order["kind"] = json!(kind);
        for (judge, (_, model)) in s.give(order).iter().zip(judges) {
            assert_eq!(judge.start(json!(model)).0, 200);
            scored(judge);
        }
        let told = names(&s);
        let of = |row: &Value| {
            row["said"].as_array().unwrap().iter().map(|line| line["agent"].as_str().unwrap().to_string()).collect::<Vec<_>>()
        };
        let rows = &told["tasks"][&task];
        let spoiled: Vec<_> = rows["spoiled"].as_array().unwrap().iter().map(of).collect();
        (of(&rows["answers"]["amber"]), spoiled)
    };
    let [ada, ben, cyd] = JUDGES;
    let (rows, spoiled) = round("waiting", &[cyd, ada, ben]);
    assert_eq!(
        (rows, spoiled),
        (vec!["Cyd".to_string(), "Ada".into(), "Ben".into()], vec![vec!["Cyd".to_string(), "Ada".into(), "Ben".into()]; 2])
    );
    let (rows, spoiled) = round("more", &[("Dot", "Moon 1"), cyd]);
    assert_eq!(rows, ["Ada", "Ben", "Dot", "Cyd"], "Cyd is heard anew");
    assert_eq!(spoiled, vec![rows; 2]);
    // One more model comes, and the same judges read it in another order. The rows of the first answers stay as they are, though the book has the new one before
    // them: it was tried on another task once.
    s.joins("birch", "Mirwen-Tokka 40B");
    s.book(|book| {
        let first = book["results"]["amber"].take();
        book["results"] = json!({"birch": {}, "amber": first});
    });
    s.answers("birch", &task, "A tale of a lamp, told the 1th way.");
    let (rows, spoiled) = round("waiting", &[ben, cyd, ("Dot", "Moon 1"), ada]);
    assert_eq!(rows, ["Ada", "Ben", "Dot", "Cyd"]);
    assert_eq!(spoiled, vec![rows; 2], "as the row of the model that was there first has them");
}
