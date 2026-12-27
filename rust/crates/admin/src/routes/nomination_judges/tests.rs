//! The whole way of a round, as its owner, its judges and everybody else meet it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the test's own, and answers it compares itself")]

use super::stand::{JUDGES, Judge, PASSWORD, RULE, SPOILED, Stand, TRIAL};
use crate::nominations::Judging;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn tenth(mean: &Value) -> f64 {
    (mean.as_f64().unwrap() * 10.0).round() / 10.0
}

fn names(stand: &Stand) -> (u16, Value) {
    stand.owner("judges/names", json!({"nomination": "review", "password": PASSWORD}))
}

/// Nothing of `page` tells a score, a reason, or that some answers are spoiled.
fn tells_nothing(page: &Value, whom: &str) {
    let words = page.to_string();
    for told in ["\"said\"", "\"mean\"", "\"apart\"", "says of", "another tale", "judge-"] {
        assert!(!words.contains(told), "{whom} is told {told}: {words}");
    }
    for (person, marks) in page["results"].as_object().unwrap() {
        for mark in marks.as_object().unwrap().values() {
            assert_eq!((&mark["mark"], &mark["seconds"]), (&json!("pending"), &Value::Null), "{whom}: {person}");
        }
    }
}

#[test]
fn each_agent_gets_a_text_and_a_key_of_its_own() {
    let s = Stand::answered("judges-give");
    let refused = [
        (json!({"nomination": "review", "judges": ["Ada"], "language": "ru"}), 400, "nominationInvalid"),
        (Stand::order(&[]), 400, "nominationInvalid"),
        (Stand::order(&["  "]), 400, "nominationInvalid"),
        (Stand::order(&["Ada\nBen"]), 400, "nominationInvalid"),
        (Stand::order(&["Ada"; 13]), 400, "nominationInvalid"),
        (
            json!({"nomination": "review", "judges": ["Ada"], "language": "ru", "password": "another password"}),
            403,
            "answersWrong",
        ),
        (json!({"nomination": "code", "judges": ["Ada"], "language": "ru", "password": PASSWORD}), 409, "judgesNothing"),
        (json!({"nomination": "all", "judges": ["Ada"], "language": "ru", "password": PASSWORD}), 400, "nominationInvalid"),
    ];
    for (order, status, key) in refused {
        let (got, answer) = s.owner("judges/give", order.clone());
        assert_eq!((got, answer["key"].as_str()), (status, Some(key)), "{order}: {answer}");
        assert!(!answer.to_string().contains("password\":"), "{answer}");
    }
    let page = s.judging();
    assert_eq!((&page["waiting"], &page["deals"]["waiting"]), (&json!(8), &json!({"answers": 8, "spoiled": 2})));
    let judges = s.give(Stand::order(&["Ada", "Ben", "Cyd", "Clio"]));
    assert_eq!(judges.iter().map(|judge| &judge.key).collect::<BTreeSet<_>>().len(), 4, "four keys");
    for judge in &judges {
        assert!(judge.text.starts_with(&format!("{}, judge 10 answers", judge.name)), "{}", judge.text);
        assert!(judge.text.contains("http://caravan.test/api/judge/start") && judge.text.contains("Tales. Tells a tale whole."));
        assert!(judge.text.contains("one short reason in Russian"));
        let others = judges.iter().filter(|other| other.name != judge.name);
        assert!(others.into_iter().all(|other| !judge.text.contains(&other.key)), "nobody else's key");
        assert!(TRIAL.iter().all(|(_, name, _)| !judge.text.contains(name)), "no name of a model");
        assert!(!judge.text.contains(PASSWORD));
    }
    let round = s.judging()["round"].clone();
    assert_eq!(
        (&round["state"], &round["of"], &round["done"], &round["until"]),
        (&json!("on"), &json!(10), &json!(0), &json!(87_400))
    );
    assert_eq!(round["judges"][3], json!({"name": "Clio", "scored": 0, "done": false}));
    let again = s.owner("judges/give", Stand::order(&["Dot"]));
    assert_eq!((again.0, &again.1["key"]), (409, &json!("judgesOn")), "one round of a category at a time");
}

#[test]
fn a_key_that_was_taken_back_opens_nothing() {
    let s = Stand::answered("judges-revoke");
    let judges = s.give(Stand::order(&["Ada", "Ben"]));
    assert_eq!(judges[0].start(json!("Star 6")).0, 200);
    assert_eq!(judges[0].answers().0, 200);
    assert_eq!(s.revoke(0).0, 200);
    let stranger = s.call("Authorization: Bearer judge-made-up", "GET", "/api/judge/answers", None);
    assert_eq!(stranger.0, 401);
    for judge in &judges {
        assert_eq!(judge.answers(), stranger, "one answer to a key that is over and to one that never was");
        assert_eq!(judge.start(json!("Star 6")), stranger);
        assert_eq!(judge.scores(&json!([{"no": 1, "score": 5, "why": "late"}])), stranger);
    }
    assert_eq!(s.judging()["waiting"], 8, "the answers wait for judges again");
    assert_eq!(s.revoke(0).0, 409, "there is no round to take back");
    assert_eq!(std::fs::read_dir(s.app.paths.admin_state_file.with_file_name("nomination-judging")).unwrap().count(), 0);
}

/// The owner takes the keys back by what the page said. A judge that was done since is a question to the owner first, and no score goes without one.
#[test]
fn keys_are_not_taken_back_over_a_score_the_owner_was_not_told_of() {
    let s = Stand::answered("judges-revoke-since");
    let judges = s.trial();
    assert_eq!(judges[0].judge(0).0, 200);
    let held = s.file("nomination-judging.json");
    let since = |told: u64| {
        let (status, refused) = s.revoke(told);
        (status, refused["key"].clone(), refused["params"]["n"].clone())
    };
    assert_eq!(since(0), (409, json!("judgesSince"), json!("1")));
    let until = s.judging()["round"]["until"].clone();
    for done in [Value::Null, json!(-1), json!("1")] {
        let body = json!({"nomination": "review", "done": done, "until": until});
        let (status, refused) = s.owner("judges/revoke", body.clone());
        assert_eq!((status, &refused["params"]["field"]), (400, &json!("done")), "{body}");
    }
    assert_eq!(s.file("nomination-judging.json"), held, "nothing is changed");
    assert_eq!((judges[1].judge(1).0, judges[2].judge(2).0), (200, 200));
    assert_eq!(since(1), (409, json!("judgesSince"), json!("3")), "all are done, and the names can be opened");
    assert_eq!(s.judging()["round"]["state"], "ended");
    assert_eq!((s.revoke(3).0, &s.judging()["waiting"]), (200, &json!(8)));
}

#[test]
fn a_judge_says_who_it_is_before_it_reads() {
    let s = Stand::answered("judges-start");
    let judges = s.give(Stand::order(&["Ada", "ada", "Cyd"]));
    let (ada, twin, cyd) = (&judges[0], &judges[1], &judges[2]);
    assert_eq!(ada.answers().0, 409, "nobody reads without a name");
    assert_eq!(ada.scores(&json!([{"no": 1, "score": 5, "why": "blind"}])).0, 409);
    let start = |body: Value| ada.call("POST", "/api/judge/start", Some(&body)).0;
    assert_eq!(start(json!({"agent": "Ben", "model": "Star 6"})), 400, "a name the key was not made for");
    assert_eq!(start(json!({"agent": "Ada"})), 400, "a judge that is silent about its model is asked again");
    assert_eq!(start(json!({"agent": "Ada", "model": " "})), 400);
    assert_eq!(start(json!({"agent": "Ada", "model": "Velmora 3.8 27B"})), 409, "it wrote one of the answers");
    assert_eq!(
        s.judging()["round"]["judges"][0],
        json!({"name": "Ada", "scored": 0, "done": false}),
        "nothing of that was taken"
    );
    assert_eq!(
        ada.start(json!("Star 6")),
        (200, json!({"ok": true, "agent": "Ada", "model": "Star 6", "answers": 10, "scored": 0}))
    );
    assert_eq!(ada.start(json!("Star 6")).0, 200, "the same request once more");
    assert_eq!(ada.start(json!("Number 5")).0, 409, "one judge stays on one model");
    assert_eq!(ada.start(Value::Null).0, 409);
    assert_eq!(twin.start(json!("star-6")).0, 409, "one agent on one model is one judge");
    assert_eq!(twin.start(json!("Number 5")).0, 200, "on two models it is two");
    assert_eq!(cyd.start(Value::Null).0, 200, "it does not know its model, and says so");
    let told = s.judging()["round"]["judges"].clone();
    assert_eq!(
        told[2],
        json!({"name": "Cyd", "scored": 0, "done": false, "model": null}),
        "the page says that the model was not named"
    );
    assert_eq!(told[1]["model"], "Number 5");
}

/// A judge has five tries to name its model. With the fifth refusal its key is over as it is after a day, and the others go on without it. One that has said who
/// it is hears the same of every other model.
#[test]
fn a_judge_names_its_model_in_five_tries() {
    let s = Stand::answered("judges-tries");
    let judges = s.give(Stand::order(&["Ada", "Ben"]));
    let (ada, ben) = (&judges[0], &judges[1]);
    assert_eq!(ben.start(json!("Number 5")).0, 200);
    let another = ben.start(json!("Tale 5"));
    for (_, model, _) in TRIAL {
        assert_eq!(ben.start(json!(model)), another, "{model}");
    }
    for _ in 0..9 {
        assert_eq!(ada.start(json!(7)).0, 400, "a request that names no model is no try");
    }
    for (_, model, _) in &TRIAL[..5] {
        assert_eq!(ada.start(json!(model)).0, 409, "{model}");
    }
    assert_eq!((ada.start(json!("Star 6")).0, ada.answers().0), (401, 401));
    assert_eq!(s.judging()["round"]["judges"][0], json!({"name": "Ada", "scored": 0, "done": false, "out": true}));
    let held: Value = serde_json::from_str(&s.file("nomination-judging.json")).unwrap();
    assert_eq!(held["rounds"][0]["judges"][0].get("key"), None);
    assert_eq!((ben.judge(1).0, names(&s).0), (200, 200));
}

#[test]
fn a_judge_reads_the_answers_under_numbers_of_its_own_and_nothing_else() {
    let s = Stand::answered("judges-read");
    let judges = s.trial();
    let numbers: Vec<_> = judges.iter().map(Judge::numbers).collect();
    for one in &numbers {
        assert_eq!(one.keys().copied().collect::<Vec<_>>(), (1..=10).collect::<Vec<_>>());
        assert_eq!(one.values().collect::<BTreeSet<_>>().len(), 10, "eight answers and two spoiled");
    }
    for (at, one) in numbers.iter().enumerate() {
        for other in &numbers[at + 1..] {
            assert!(one.iter().all(|(no, whose)| other[no] != *whose), "no answer has one number with two judges");
        }
    }
    let (_, read) = judges[0].answers();
    assert_eq!((&read["task"], &read["rule"], &read["left"]), (&json!("Tell the tale of the lamp."), &json!(RULE), &json!(10)));
    for answer in read["answers"].as_array().unwrap() {
        let fields: Vec<_> = answer.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(fields, ["text", "no", "scored"], "a spoiled answer looks like any other: {answer}");
    }
    let words = read.to_string();
    for hidden in ["basalt", "20.5", "spoiled", "pending", "amber", "Zorblax", "Velmora", "seconds", "2026"] {
        assert!(!words.contains(hidden), "the judge is told {hidden}: {words}");
    }
    let key = format!("Authorization: Bearer {}", judges[0].key);
    for (method, path) in [
        ("GET", "/api/nominations"),
        ("GET", "/api/agent/nominations"),
        ("GET", "/api/judge/names"),
        ("POST", "/api/nominations/judges/names"),
        ("POST", "/api/nominations/answers/open"),
        ("GET", "/api/state"),
    ] {
        let (status, answer) = s.call(&key, method, path, (method == "POST").then_some(&json!({"nomination": "review"})));
        assert!([401, 403, 404].contains(&status), "{method} {path}: {status} {answer}");
    }
    for who in [&s.admin, &s.viewer, &s.agent] {
        assert_eq!(s.call(who, "GET", "/api/judge/answers", None).0, 401, "nor is anybody else a judge");
    }
}

/// Three tasks, and one of them is put away; a participant that is hidden, and an answer whose line of the file does not open. A judge reads what is asked, one
/// task at a time and each to its end.
#[test]
fn a_judge_reads_one_task_at_a_time_and_only_what_is_asked() {
    let s = Stand::answered("judges-tasks");
    let add = |text: &str| {
        let added = s.edit("tasks", json!({"nomination": "review", "add": [{"text": text, "rule": RULE}]}));
        added["ids"][0].as_str().unwrap().to_string()
    };
    let (door, away) = (add("Tell of the door."), add("Tell of the roof."));
    for task in [&door, &away] {
        for (at, (person, _, _)) in TRIAL.iter().enumerate() {
            s.answers(person, task, &format!("A tale of a door, told the {at}th way."));
        }
    }
    s.edit("tasks", json!({"nomination": "review", "remove": [away]}));
    s.edit("participants", json!({"participant": "heath", "hidden": true}));
    let path = s.app.paths.admin_state_file.with_file_name("nomination-answers.json");
    let mut held: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let line = format!("{door}@1000");
    assert!(held["texts"]["birch"][&line].is_string(), "{}", held["texts"]["birch"]);
    held["texts"]["amber"][&line] = held["texts"]["birch"][&line].clone();
    std::fs::write(&path, held.to_string()).unwrap();
    let s = s.restarted();

    let judge = &s.give(Stand::order(&["Ada"]))[0];
    assert_eq!(judge.start(json!("Star 6")).1["answers"], 15, "seven and two spoiled ones, then the six that open");
    let numbers = |read: &Value| -> Vec<u64> {
        read["answers"].as_array().unwrap().iter().map(|one| one["no"].as_u64().unwrap()).collect()
    };
    let put = |numbers: &[u64]| {
        judge.scores(&json!(numbers.iter().map(|no| json!({"no": no, "score": 5, "why": "so so"})).collect::<Vec<_>>()))
    };
    let (_, first) = judge.answers();
    assert_eq!((&first["task"], &first["taskNo"], &first["tasks"]), (&json!("Tell the tale of the lamp."), &json!(1), &json!(2)));
    assert_eq!(numbers(&first), (1..=9).collect::<Vec<_>>());
    assert_eq!(put(&[2]).1, json!({"ok": true, "scored": 1, "left": 14}));
    let (_, again) = judge.answers();
    assert_eq!((&again["taskNo"], &again["scored"]), (&json!(1), &json!(1)), "the task is not done yet");
    let scored = again["answers"].as_array().unwrap().iter().filter(|one| one["scored"] == true);
    assert_eq!(scored.map(|one| &one["no"]).collect::<Vec<_>>(), [&json!(2)]);
    assert_eq!(put(&[1, 3, 4, 5, 6, 7, 8, 9]).0, 200);
    let (_, second) = judge.answers();
    assert_eq!((&second["task"], &second["taskNo"], &second["left"]), (&json!("Tell of the door."), &json!(2), &json!(6)));
    assert_eq!(numbers(&second), (10..=15).collect::<Vec<_>>());
    assert!(!second.to_string().contains("told the 7th way"), "the hidden one is asked of nobody");
    assert_eq!(put(&[10, 11, 12, 13, 14, 15]).1["left"], 0);
    assert_eq!(names(&s).0, 200);
    let marks = &s.page(&s.admin)["results"];
    assert_eq!((&marks["birch"][&door]["mark"], &marks["amber"][&door]["mark"]), (&json!("no"), &json!("pending")));
}

#[test]
fn until_the_last_judge_is_done_nobody_learns_a_score_or_a_name() {
    let s = Stand::answered("judges-closed");
    let judges = s.trial();
    assert_eq!(judges[0].judge(0), (200, json!({"ok": true, "scored": 10, "left": 0})));
    assert_eq!(judges[1].judge(1).0, 200);
    let some: Vec<Value> = judges[2].lines(2).into_iter().take(3).collect();
    assert_eq!(judges[2].scores(&json!(some)), (200, json!({"ok": true, "scored": 3, "left": 7})));
    for (who, whom) in [(&s.admin, "the owner"), (&s.viewer, "a viewer"), (&s.agent, "an agent")] {
        tells_nothing(&s.page(who), whom);
    }
    let round = s.judging()["round"].clone();
    assert_eq!((&round["state"], &round["done"], &round["judges"][2]["scored"]), (&json!("on"), &json!(2), &json!(3)));
    let viewer = s.page(&s.viewer)["judging"]["of"]["review"].clone();
    assert_eq!(
        viewer,
        json!({"waiting": 8, "round": {"state": "on", "kind": "waiting", "judges": 3, "done": 2}}),
        "no judge, no «of 10», no spoiled one"
    );
    assert!(s.page(&s.agent).get("judging").is_none());
    for op in ["judges/names", "answers/open"] {
        let body = if op == "judges/names" {
            json!({"nomination": "review", "password": PASSWORD})
        } else {
            json!({"task": s.task, "participant": "amber", "password": PASSWORD})
        };
        assert_eq!(s.owner(op, body).0, 409, "{op}: the right password opens nothing yet");
    }
    let file = s.file("nomination-judging.json");
    for told in ["says of", "amber", "another tale", "Tell the tale", &judges[2].key, &judges[0].key] {
        assert!(!file.contains(told), "whoever holds the file reads {told}");
    }
    let held: Value = serde_json::from_str(&file).unwrap();
    let seats = held["rounds"][0]["judges"].as_array().unwrap();
    assert!(seats[0].get("key").is_none() && seats[1].get("key").is_none(), "what the key opened is gone with the last score");
    let sizes: BTreeSet<usize> = seats
        .iter()
        .flat_map(|seat| seat["scores"].as_object().unwrap().values())
        .map(|one| one.as_str().unwrap().len())
        .collect();
    assert_eq!(sizes.len(), 1, "a box does not tell by its size what is in it");
}

#[test]
fn the_names_open_with_the_scores_of_the_trial_figure_for_figure() {
    let s = Stand::answered("judges-trial");
    let judges = s.trial();
    for (at, judge) in judges.iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
    }
    assert_eq!(judges[0].answers().0, 401, "the key is dead after the last score");
    assert_eq!(s.judging()["round"]["state"], "ended");
    tells_nothing(&s.page(&s.admin), "the owner, before the password");
    let (status, told) = names(&s);
    assert_eq!(status, 200, "{told}");
    let table = [
        ("amber", 8.7, "yes", false),
        ("birch", 8.0, "yes", false),
        ("cedar", 8.0, "yes", false),
        ("dune", 7.0, "yes", false),
        ("ember", 6.3, "no", true),
        ("fjord", 4.7, "no", false),
        ("grove", 3.0, "no", false),
        ("heath", 1.0, "no", false),
    ];
    let page = s.page(&s.admin);
    for ((person, mean, mark, apart), (_, _, scores)) in table.into_iter().zip(TRIAL) {
        let row = &page["results"][person][&s.task];
        assert_eq!((tenth(&row["mean"]), row["mark"].as_str().unwrap(), row["apart"] == true), (mean, mark, apart), "{person}");
        assert_eq!(row["seconds"], 20.5, "the time is told with the name");
        let said: Vec<_> = row["said"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| (line["agent"].as_str().unwrap(), line["model"].as_str().unwrap(), line["score"].as_u64().unwrap()))
            .collect();
        assert_eq!(
            said,
            JUDGES.iter().zip(scores).map(|((name, model), score)| (*name, *model, score)).collect::<Vec<_>>(),
            "{person}"
        );
        let whole = &told["tasks"][&s.task]["answers"][person];
        assert_eq!(whole["said"][1]["why"], format!("Ben says of {person}"));
        assert!(whole["answer"]["text"].as_str().unwrap().contains("told the"), "{whole}");
    }
    for (at, (mean, (what, scores))) in [4.0, 2.0].into_iter().zip(SPOILED).enumerate() {
        let row = &told["tasks"][&s.task]["spoiled"][at];
        assert_eq!((tenth(&row["mean"]), &row["mark"]), (mean, &json!("no")), "{what}");
        assert!(row["answer"]["text"].as_str().unwrap().contains(what));
        assert_eq!(
            row["said"].as_array().unwrap().iter().map(|line| line["score"].as_u64().unwrap()).collect::<Vec<_>>(),
            scores
        );
    }
    let scores = &page["scores"]["review"]["scores"];
    assert_eq!((&scores[0]["state"], &scores[0]["solved"], &scores[7]["state"]), (&json!("yes"), &json!(1), &json!("no")));
    assert_eq!(names(&s).1, told, "opened once more it tells the same");
    let last = page["changes"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((&last["action"], &last["count"], &last["by"]["user"]), (&json!("judged"), &json!(8), &json!("operator")));
    assert_eq!(page["changes"].as_array().unwrap().iter().filter(|change| change["action"] == "judged").count(), 1);
    let undo = s.owner("undo", json!({"revision": page["revision"], "change": last["id"]}));
    assert_eq!(undo.0, 400, "nobody takes a score back by an undo");
    assert_eq!(
        s.owner("answers/open", json!({"task": s.task, "participant": "amber", "password": PASSWORD})).0,
        200,
        "the text is open with the name"
    );
    let viewer = s.page(&s.viewer);
    assert_eq!(
        viewer["results"]["amber"][&s.task]["said"][0],
        json!({"agent": "Ada", "model": "Star 6", "score": 8, "round": 1, "counts": true})
    );
    let agent = s.page(&s.agent);
    assert_eq!(agent["results"]["amber"][&s.task]["mark"], "yes");
    for (page, whom) in [(viewer, "a viewer"), (agent.clone(), "an agent")] {
        assert!(!page.to_string().contains("says of") && !page.to_string().contains("spoiled"), "{whom}");
    }
    assert!(
        !agent.to_string().contains("Star 6") && !agent.to_string().contains("\"mean\""),
        "an agent may judge tomorrow: it hears no score"
    );
}

/// Two of the trial's judges: the answer they parted over has passed, and the page says that they parted.
#[test]
fn two_judges_part_and_the_answer_passes() {
    let s = Stand::answered("judges-two");
    let judges = s.give(Stand::order(&["Ada", "Cyd"]));
    for (judge, at) in judges.iter().zip([0, 2]) {
        assert_eq!(judge.start(json!(JUDGES[at].1)).0, 200);
        assert_eq!(judge.judge(at).0, 200);
    }
    assert_eq!(names(&s).0, 200);
    let row = s.mark("ember");
    assert_eq!((&row["mean"], &row["mark"], &row["apart"]), (&json!(7.0), &json!("yes"), &json!(true)));
}

#[test]
fn a_list_of_scores_is_taken_whole_or_not_at_all() {
    let s = Stand::answered("judges-lists");
    let judge = &s.trial()[0];
    let good = json!({"no": 1, "score": 7, "why": "whole"});
    let long = "a".repeat(301);
    for bad in [
        json!({"no": 0, "score": 7, "why": "whole"}),
        json!({"no": 11, "score": 7, "why": "whole"}),
        json!({"no": 1, "score": 7, "why": "the same number"}),
        json!({"no": 2, "score": 11, "why": "whole"}),
        json!({"no": 2, "score": -1, "why": "whole"}),
        json!({"no": 2, "score": 7.5, "why": "whole"}),
        json!({"no": 2, "score": "7", "why": "whole"}),
        json!({"no": 2, "score": 7}),
        json!({"no": 2, "score": 7, "why": " \n "}),
        json!({"no": 2, "score": 7, "why": long}),
    ] {
        let (status, answer) = judge.scores(&json!([good, bad]));
        assert_eq!(status, 400, "{bad}");
        assert!(answer["error"].as_str().unwrap().starts_with("Score 2 of the list"), "{answer}");
    }
    for bad in [json!([]), json!("7"), json!(vec![good.clone(); 11])] {
        assert_eq!(judge.scores(&bad).0, 400);
    }
    assert_eq!(s.judging()["round"]["judges"][0]["scored"], 0, "none of them left a trace");
    assert_eq!(judge.scores(&json!([good])), (200, json!({"ok": true, "scored": 1, "left": 9})));
}

/// A connection broke and the judge says it again; then it thinks better of a score. What came last stands, and nothing is counted twice.
#[test]
fn a_score_sent_again_replaces_itself() {
    let s = Stand::answered("judges-again");
    let judges = s.give(Stand::order(&["Ada"]));
    let judge = &judges[0];
    assert_eq!(judge.start(json!("Star 6")).0, 200);
    let mut lines = judge.lines(0);
    let last = lines.pop().unwrap();
    assert_eq!(judge.scores(&json!(lines)), judge.scores(&json!(lines)), "the same request twice");
    let whose = judge.numbers()[&lines[0]["no"].as_u64().unwrap()];
    lines[0]["score"] = json!(10);
    lines[0]["why"] = json!("on a\nsecond   <b>thought</b>");
    assert_eq!(judge.scores(&json!([lines[0]])), (200, json!({"ok": true, "scored": 9, "left": 1})));
    assert_eq!(judge.scores(&json!([last])).0, 200);
    let (status, over) = judge.scores(&json!([last]));
    assert_eq!(status, 401);
    assert!(over["error"].as_str().unwrap().contains("your work is done"), "the judge learns that nothing is lost: {over}");
    let (_, told) = names(&s);
    let task = &told["tasks"][&s.task];
    let spoiled = SPOILED.iter().position(|(what, _)| *what == whose);
    let row = spoiled.map_or_else(|| &task["answers"][whose], |at| &task["spoiled"][at]);
    assert_eq!(
        (&row["said"][0]["score"], &row["said"][0]["why"]),
        (&json!(10), &json!("on a second <b>thought</b>")),
        "one line, and the page writes it as it is"
    );
}

#[test]
fn two_scores_at_once_are_both_kept() {
    let s = Stand::answered("judges-at-once");
    let judges = s.trial();
    let lines: Vec<Vec<Value>> = judges.iter().enumerate().map(|(at, judge)| judge.lines(at)).collect();
    std::thread::scope(|scope| {
        for (judge, lines) in judges.iter().zip(&lines) {
            let (left, right) = lines.split_at(5);
            for part in [left, right] {
                scope.spawn(move || assert_eq!(judge.scores(&json!(part)).0, 200));
            }
        }
    });
    assert_eq!((&s.judging()["round"]["state"], &s.judging()["round"]["done"]), (&json!("ended"), &json!(3)));
    assert_eq!(names(&s).0, 200);
    assert_eq!(tenth(&s.mark("amber")["mean"]), 8.7);
}

#[test]
fn whoever_is_not_done_is_left_out_and_comes_too_late() {
    let s = Stand::answered("judges-finish");
    let judges = s.trial();
    let finish = || s.finish(1);
    assert_eq!((finish().0, &finish().1["key"]), (409, &json!("judgesClosed")), "nobody is done: there is nothing to count");
    assert_eq!(judges[0].judge(0).0, 200);
    let late = judges[2].lines(2);
    assert_eq!(judges[2].scores(&json!(late[..9])).0, 200);
    assert_eq!(finish().0, 200);
    assert_eq!(judges[2].scores(&json!(late[9..])).0, 401, "a score that comes after it is not counted");
    assert_eq!(judges[1].start(json!("Number 5")).0, 401);
    let round = s.judging()["round"].clone();
    assert_eq!((&round["state"], &round["done"]), (&json!("ended"), &json!(1)));
    assert_eq!(round["judges"][2], json!({"name": "Cyd", "scored": 0, "done": false, "model": "Tale 5", "out": true}));
    assert_eq!(names(&s).0, 200);
    let said = s.mark("ember")["said"].clone();
    assert_eq!(said.as_array().unwrap().len(), 1, "the nine scores of the third are not told: {said}");
    assert_eq!(finish().0, 409);
}

/// The owner goes on without the rest by what the page said of them. A judge that was done since is a question to the owner first: it counts now, and the page named it
/// among those whose scores would go.
#[test]
fn nobody_is_left_out_over_a_judge_the_owner_was_not_told_of() {
    let s = Stand::answered("judges-finish-since");
    let judges = s.trial();
    assert_eq!((judges[0].judge(0).0, judges[1].judge(1).0), (200, 200));
    let held = s.file("nomination-judging.json");
    let since = s.finish(1);
    assert_eq!((since.0, &since.1["key"], &since.1["params"]["n"]), (409, &json!("judgesSince"), &json!("2")));
    let until = s.judging()["round"]["until"].clone();
    for done in [Value::Null, json!(-1), json!("2")] {
        let body = json!({"nomination": "review", "done": done, "until": until});
        let (status, refused) = s.owner("judges/finish", body.clone());
        assert_eq!((status, &refused["params"]["field"]), (400, &json!("done")), "{body}");
    }
    assert_eq!(s.file("nomination-judging.json"), held, "nothing is changed");
    let late = judges[2].lines(2);
    assert_eq!(judges[2].scores(&json!(late[..9])).0, 200);
    assert_eq!(s.finish(2).0, 200, "one more score of a judge that is not done asks nothing");
    assert_eq!(judges[2].scores(&json!(late[9..])).0, 401);
    let round = s.judging()["round"].clone();
    assert_eq!((&round["state"], &round["done"]), (&json!("ended"), &json!(2)));
    // Whoever is told that everybody is done has nobody to leave out.
    assert_eq!((s.finish(2).0, &s.finish(2).1["key"]), (409, &json!("judgesSeat")));
}

/// A day by the caravan's clock, and a restart does not make it longer.
#[test]
fn a_key_is_good_for_a_day_and_a_restart_does_not_prolong_it() {
    let s = Stand::answered("judges-day");
    let judges = s.trial();
    assert_eq!(judges[0].judge(0).0, 200);
    let keys: Vec<(String, String)> = judges.iter().map(|judge| (judge.name.clone(), judge.key.clone())).collect();
    drop(judges);
    s.clock.pass(24 * 60 * 60 - 1);
    let s = s.restarted();
    let read =
        |s: &Stand, at: usize| s.call(&format!("Authorization: Bearer {}", keys[at].1), "GET", "/api/judge/answers", None).0;
    assert_eq!(read(&s, 1), 200, "the last second of the day");
    s.clock.pass(1);
    assert_eq!(read(&s, 1), 401);
    assert_eq!(s.judging()["round"]["state"], "ended", "one was done in time");
    let marks = |s: &Stand| s.file("nomination-judging.json").matches("\"mark\"").count();
    assert_eq!(marks(&s), 2, "the file still knows two keys");
    Judging::of(&s.app).sweep(s.app.now_whole()).unwrap();
    assert_eq!(marks(&s), 0, "a minute later it does not");
    let s = s.restarted();
    assert_eq!(read(&s, 2), 401);
    assert_eq!(names(&s).0, 200);
    assert_eq!(s.mark("amber")["mean"], 8.0);
}

#[test]
fn a_day_in_which_nobody_was_done_leaves_the_answers_waiting() {
    let s = Stand::answered("judges-void");
    let judges = s.trial();
    s.clock.pass(24 * 60 * 60);
    assert_eq!((&s.judging()["round"]["state"], &s.judging()["waiting"]), (&json!("void"), &json!(8)));
    assert_eq!((names(&s).0, &names(&s).1["key"]), (409, &json!("judgesClosed")));
    let next = s.give(Stand::order(&["Dot"]));
    assert_eq!(next[0].start(json!("Moon 2")).0, 200, "the next round takes its place");
    assert_eq!(judges[0].answers().0, 401);
    assert_eq!(s.judging()["round"]["judges"].as_array().unwrap().len(), 1);
    let held: Value = serde_json::from_str(&s.file("nomination-judging.json")).unwrap();
    assert_eq!(held["rounds"].as_array().unwrap().len(), 1, "and the empty one is not kept beside it");
}

#[test]
fn a_changed_password_leaves_the_round_alone_and_a_forgotten_one_ends_it() {
    let s = Stand::answered("judges-password");
    let judges = s.trial();
    let next = "another password of the test";
    assert_eq!(judges[0].judge(0).0, 200);
    assert_eq!(s.owner("answers/change", json!({"password": PASSWORD, "next": next})).0, 200);
    assert_eq!(judges[1].judge(1).0, 200);
    assert_eq!(judges[2].judge(2).0, 200);
    let open = |password: &str| s.owner("judges/names", json!({"nomination": "review", "password": password}));
    assert_eq!(open(PASSWORD).0, 403);
    assert_eq!(open(next).0, 200, "what was shut before the change opens after it");
    assert_eq!(tenth(&s.mark("ember")["mean"]), 6.3);

    s.joins("ivy", "Fennic One");
    s.answers("ivy", &s.task, "A tale of a lamp, told by nobody yet.");
    let mut order = Stand::order(&["Dot"]);
    order["password"] = json!(next);
    let late = s.give(order);
    assert_eq!(late[0].start(json!("Moon 2")).0, 200);
    let lock = s.page(&s.admin)["answers"]["lock"].clone();
    assert_eq!(s.owner("answers/forget", json!({"lock": lock})).0, 200);
    assert_eq!(late[0].answers().0, 401, "its key is dead at once");
    assert_eq!(late[0].scores(&json!([{"no": 1, "score": 5, "why": "late"}])).0, 401);
    let page = s.page(&s.admin);
    assert_eq!(page["judging"]["of"], json!({}), "there is no round, and nothing waits");
    assert!(page["results"].get("ivy").is_none(), "its answer is no more: the model is to be asked again");
    assert_eq!(tenth(&page["results"]["ember"][&s.task]["mean"]), 6.3, "what the judges scored stays");
    assert_eq!(serde_json::from_str::<Value>(&s.file("nomination-judging.json")).unwrap()["rounds"], json!([]));
    assert!(!s.file("nominations.json").contains("\"boxes\""), "the spoiled answers were shut with the same lock");
    assert_eq!(s.owner("answers/make", json!({"password": PASSWORD})).0, 200);
    assert_eq!(late[0].answers().0, 401, "and a new password does not bring it back");
    assert_eq!((names(&s).0, &names(&s).1["key"]), (409, &json!("judgesClosed")));
}

/// While the judges read, a model was asked again: its score was given to a text that is there no more. The new one waits for judges of its own.
#[test]
fn a_score_belongs_to_the_text_it_was_given_to() {
    let s = Stand::answered("judges-replaced");
    let judges = s.trial();
    for (at, judge) in judges.iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
    }
    s.answers("amber", &s.task, "Another tale altogether.");
    s.edit("results", json!({"participant": "birch", "results": [{"task": s.task, "mark": "timeout", "seconds": 60}]}));
    assert_eq!(names(&s).0, 200);
    assert_eq!((&s.mark("amber")["mark"], s.mark("amber").get("said")), (&json!("pending"), None));
    assert_eq!(s.mark("birch")["mark"], "timeout");
    assert_eq!(tenth(&s.mark("ember")["mean"]), 6.3);
    assert_eq!(s.judging()["waiting"], 1);
}

/// A model was asked again and its new text found no room in the file: the text there is the one before. No judge gets it, and a judge who had it already has
/// scored what the mark no longer tells of.
#[test]
fn a_text_of_the_mark_before_goes_to_no_judge_and_brings_no_score() {
    let s = Stand::answered("judges-older-text");
    s.answers_without_room("amber");
    let page = s.judging();
    assert_eq!((&page["waiting"], &page["lost"]), (&json!(7), &json!(1)));
    assert_eq!(page["deals"]["waiting"], json!({"answers": 7, "spoiled": 2}));
    let judges = s.trial();
    assert!(judges[0].numbers().values().all(|whose| *whose != "amber"));

    s.answers_without_room("birch");
    for (at, judge) in judges.iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200, "the judges go on with what they were dealt");
    }
    assert_eq!(names(&s).0, 200);
    for person in ["amber", "birch"] {
        assert_eq!((&s.mark(person)["mark"], s.mark(person).get("said")), (&json!("pending"), None), "{person}");
    }
    assert_eq!(tenth(&s.mark("ember")["mean"]), 6.3);
    assert_eq!((s.judging().get("waiting"), &s.judging()["lost"]), (None, &json!(2)));
}

/// A task put away comes back with what its judges said, and a participant that is hidden has its scores when it is shown. What is deleted for good takes
/// everything with it.
#[test]
fn a_task_put_away_and_a_participant_hidden_meanwhile_keep_their_scores() {
    let s = Stand::answered("judges-put-away");
    let judges = s.trial();
    let away = s.edit("tasks", json!({"nomination": "review", "remove": [s.task]}))["revision"].clone();
    s.edit("participants", json!({"participant": "heath", "hidden": true}));
    for (at, judge) in judges.iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200, "the judges go on with what they were dealt");
    }
    assert_eq!(names(&s).0, 200);
    let undo = s.owner("undo", json!({"revision": s.page(&s.admin)["revision"], "change": away}));
    assert_eq!(undo.0, 409, "somebody's work came after it: the task is brought back by its own button");
    s.edit("tasks", json!({"nomination": "review", "restore": [s.task]}));
    assert_eq!(tenth(&s.mark("amber")["mean"]), 8.7);
    assert_eq!(s.mark("heath"), Value::Null);
    s.edit("participants", json!({"participant": "heath", "hidden": false}));
    assert_eq!(s.mark("heath")["mean"], 1.0);

    s.edit("tasks", json!({"nomination": "review", "remove": [s.task]}));
    s.edit("delete", json!({"task": s.task}));
    assert_eq!(
        serde_json::from_str::<Value>(&s.file("nomination-judging.json")).unwrap()["rounds"],
        json!([]),
        "no score is left of it"
    );
}

#[test]
fn judging_anew_closes_the_names_and_puts_new_scores_in_the_place_of_the_old() {
    let s = Stand::answered("judges-anew");
    for (at, judge) in s.trial().iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
    }
    assert_eq!(names(&s).0, 200);
    let page = s.judging();
    assert_eq!(
        (page.get("waiting"), &page["opened"], &page["deals"]["again"]),
        (None, &json!(true), &json!({"answers": 8, "spoiled": 2}))
    );
    let order = |judges: &[&str], kind: &str| {
        let mut order = Stand::order(judges);
        order["kind"] = json!(kind);
        order
    };
    let revoked = s.give(order(&["Dot"], "again"));
    tells_nothing(&s.page(&s.admin), "the owner, once the names are closed again");
    assert_eq!(s.owner("answers/open", json!({"task": s.task, "participant": "amber", "password": PASSWORD})).0, 409);
    assert_eq!(names(&s).0, 409);
    assert_eq!(s.revoke(0).0, 200);
    assert_eq!(tenth(&s.mark("amber")["mean"]), 8.7, "the keys are back, and the old scores with them");
    let why = names(&s).1["tasks"][&s.task]["answers"]["amber"]["said"][0]["why"].clone();
    assert_eq!(why, "Ada says of amber", "and the reasons, which stand in the round they were given in");
    assert_eq!(revoked[0].answers().0, 401);

    let anew = s.give(order(&["Dot"], "again"));
    assert_eq!(anew[0].start(json!("Moon 2")).0, 200);
    assert_eq!(anew[0].judge(1).0, 200);
    assert_eq!(names(&s).0, 200);
    let row = s.mark("amber");
    assert_eq!((&row["mean"], row["said"].as_array().unwrap().len(), &row["said"][0]["agent"]), (&json!(9.0), 1, &json!("Dot")));
    let rounds = serde_json::from_str::<Value>(&s.file("nomination-judging.json")).unwrap()["rounds"].clone();
    assert_eq!(rounds.as_array().unwrap().len(), 1, "the round whose every score was replaced is gone");
}

/// What a round that judges everything anew takes away for nothing is told before it is given: the scores of a hidden participant, and those of an answer whose
/// text is gone. So many answers are without a score in the end, and no more: an answer that had none loses none, and a task nobody can be asked about keeps
/// its own.
#[test]
fn a_round_anew_tells_how_many_answers_lose_their_scores_for_nothing() {
    let s = Stand::answered("judges-stripped");
    let door = json!({"nomination": "review", "add": [{"text": "Tell of the door.", "rule": RULE}]});
    let door = s.edit("tasks", door)["ids"][0].as_str().unwrap().to_string();
    for (at, person) in ["amber", "birch"].iter().enumerate() {
        s.answers(person, &door, &format!("A tale of a door, told the {at}th way."));
    }
    for (at, judge) in s.trial().iter().enumerate() {
        assert_eq!((judge.judge(at).0, judge.judge(at).0), (200, 200), "a task at a time");
    }
    assert_eq!(names(&s).0, 200);
    let deals = || s.judging()["deals"].clone();
    assert_eq!(deals()["again"], json!({"answers": 10, "spoiled": 2}), "there is nothing to say");
    s.edit("participants", json!({"participant": "heath", "hidden": true}));
    let nine = json!({"answers": 9, "spoiled": 2});
    assert_eq!(deals(), json!({"again": {"answers": 9, "spoiled": 2, "stripped": 1}, "more": nine}));

    let lock = s.page(&s.admin)["answers"]["lock"].clone();
    assert_eq!(s.owner("answers/forget", json!({"lock": lock})).0, 200);
    assert_eq!(s.owner("answers/make", json!({"password": PASSWORD})).0, 200);
    assert_eq!(deals(), Value::Null, "no text is left, and no round can be given");
    s.answers("amber", &s.task, "A tale of a lamp, told the 0th way once more.");
    s.joins("ivory", "Nimbrel 3");
    s.book(|book| book["results"]["ivory"][&s.task] = json!({"mark": "pending", "seconds": 1, "version": "7"}));
    assert_eq!(deals()["again"], json!({"answers": 1, "spoiled": 0, "stripped": 7}));
    let scored = |task: &str| {
        let page = s.page(&s.admin);
        page["results"].as_object().unwrap().values().filter(|marks| marks[task]["said"].is_array()).count()
    };
    assert_eq!((scored(&s.task), scored(&door)), (6, 2), "the page shows no hidden one");
    let mut order = Stand::order(&["Dot"]);
    order["kind"] = json!("again");
    let dot = &s.give(order)[0];
    assert_eq!((dot.start(json!("Moon 1")).0, dot.judge(0).0, names(&s).0), (200, 200, 200));
    s.edit("participants", json!({"participant": "heath", "hidden": false}));
    assert_eq!((scored(&s.task), scored(&door)), (1, 2), "of eight answers to the first task one has a score now");
}

#[test]
fn a_judge_added_later_counts_with_the_others() {
    let s = Stand::answered("judges-more");
    let two = s.give(Stand::order(&["Ada", "Ben"]));
    for (at, judge) in two.iter().enumerate() {
        assert_eq!(judge.start(json!(JUDGES[at].1)).0, 200);
        assert_eq!(judge.judge(at).0, 200);
    }
    assert_eq!(names(&s).0, 200);
    assert_eq!(s.mark("amber")["mean"], 8.5);
    let mut order = Stand::order(&["Cyd"]);
    order["kind"] = json!("more");
    let third = s.give(order);
    assert_eq!(third[0].start(json!("Tale 5")).0, 200);
    assert_eq!(s.mark("amber")["mean"], 8.5, "the names stay open while the third reads");
    assert_eq!(third[0].judge(2).0, 200);
    assert_eq!(
        s.mark("amber")["said"].as_array().unwrap().len(),
        2,
        "and what the third said is closed until the password opens it"
    );
    let (_, told) = names(&s);
    assert_eq!(tenth(&s.mark("ember")["mean"]), 6.3);
    let whys: Vec<_> =
        told["tasks"][&s.task]["answers"]["amber"]["said"].as_array().unwrap().iter().map(|line| line["why"].clone()).collect();
    assert_eq!(whys, ["Ada says of amber", "Ben says of amber", "Cyd says of amber"], "the reasons of both rounds");
    assert_eq!(told["tasks"][&s.task]["spoiled"][0]["said"].as_array().unwrap().len(), 3);
}

/// One more participant than there were: two of its three judges scored it, so it is not compared, and nobody's mean moved.
#[test]
fn a_newcomer_waits_until_the_same_judges_have_scored_it() {
    let s = Stand::answered("judges-newcomer");
    for (at, judge) in s.trial().iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
    }
    assert_eq!(names(&s).0, 200);
    s.joins("ivy", "Fennic One");
    s.answers("ivy", &s.task, "A tale of a lamp, told by a newcomer.");
    assert_eq!(s.judging()["deals"]["waiting"], json!({"answers": 1, "spoiled": 2}));
    let score = |at: usize| {
        let judge = &s.give(Stand::order(&[JUDGES[at].0]))[0];
        assert_eq!(judge.start(json!(JUDGES[at].1)).0, 200);
        let (_, read) = judge.answers();
        let lines: Vec<Value> =
            read["answers"].as_array().unwrap().iter().map(|one| json!({"no": one["no"], "score": 6, "why": "so so"})).collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(judge.scores(&json!(lines)).0, 200);
        assert_eq!(names(&s).0, 200);
    };
    score(0);
    score(1);
    let row = s.mark("ivy");
    assert_eq!((&row["mark"], row["said"].as_array().unwrap().len(), row.get("mean")), (&json!("pending"), 2, None));
    assert_eq!(tenth(&s.mark("ember")["mean"]), 6.3);
    score(2);
    assert_eq!((&s.mark("ivy")["mean"], &s.mark("ivy")["mark"]), (&json!(6.0), &json!("no")));
    assert_eq!(tenth(&s.mark("ember")["mean"]), 6.3);
}

#[test]
fn the_owner_judges_too_and_reads_no_name() {
    let s = Stand::answered("judges-own");
    let mut order = Stand::order(&["Ada"]);
    order["own"] = json!(true);
    let ada = &s.give(order)[0];
    assert_eq!(ada.start(json!("Star 6")).0, 200);
    assert_eq!(ada.judge(0).0, 200);
    let mine = || s.owner("judges/mine", json!({"nomination": "review", "password": PASSWORD}));
    assert_eq!(s.owner("judges/mine", json!({"nomination": "review", "password": "another password"})).0, 403);
    let (status, read) = mine();
    assert_eq!((status, &read["of"], &read["tasks"][0]["rule"]), (200, &json!(10), &json!(RULE)));
    let answers = read["tasks"][0]["answers"].as_array().unwrap().clone();
    assert!(
        answers.iter().all(|one| one["score"].is_null())
            && !read.to_string().contains("Zorblax")
            && !read.to_string().contains("amber")
    );
    let put = |no: &Value, score: u64| s.owner("judges/score", json!({"nomination": "review", "no": no, "score": score}));
    let points = Stand::points(1);
    for (at, one) in answers.iter().enumerate() {
        let whose = Stand::whose(one["text"].as_str().unwrap());
        assert_eq!(put(&one["no"], points[whose]), (200, json!({"ok": true, "scored": at + 1, "left": 9 - at})));
        if at == 0 {
            assert_eq!(
                mine().1["tasks"][0]["answers"][0]["score"],
                points[whose],
                "back at the first answer the owner sees what was pressed"
            );
        }
    }
    assert_eq!(put(&json!(1), 5).0, 409, "after the last one the seat is gone");
    assert_eq!(names(&s).0, 200);
    let said = s.mark("amber")["said"].clone();
    assert_eq!(said[1], json!({"agent": "operator", "model": null, "score": 9, "own": true, "round": 1, "counts": true}));
    assert_eq!(s.mark("amber")["mean"], 8.5);
}

#[test]
fn only_the_owner_orders_judges_and_no_key_is_in_a_file() {
    let s = Stand::answered("judges-roles");
    for op in ["give", "finish", "revoke", "names", "mine", "score"] {
        let path = format!("/api/nominations/judges/{op}");
        let body = Stand::order(&["Ada"]);
        assert_eq!(s.call(&s.viewer, "POST", &path, Some(&body)).0, 403, "a viewer: {op}");
        assert_eq!(s.call("X-No: one", "POST", &path, Some(&body)).0, 401, "nobody: {op}");
        assert!([401, 403].contains(&s.call(&s.agent, "POST", &path, Some(&body)).0), "an agent: {op}");
    }
    let judges = s.trial();
    for (at, judge) in judges.iter().enumerate() {
        judge.judge(at);
    }
    s.app.agent_access.save_audit(None);
    s.app.admin.save().unwrap();
    let mut folders = vec![s.folder.path.clone()];
    let mut files = BTreeMap::new();
    while let Some(folder) = folders.pop() {
        for path in std::fs::read_dir(folder).unwrap().map(|one| one.unwrap().path()) {
            if path.is_dir() {
                folders.push(path);
            } else {
                files.insert(path.clone(), String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned());
            }
        }
    }
    assert!(files.len() > 3);
    for (path, held) in files {
        for secret in judges.iter().map(|judge| judge.key.as_str()).chain([PASSWORD, "says of", "another tale"]) {
            assert!(!held.contains(secret), "{}: {secret}", path.display());
        }
    }
}

/// The spoiled answers come with the task, and the page tells nobody that they are there but the owner, as a number.
#[test]
fn a_spoiled_answer_comes_with_its_task_and_is_told_to_nobody() {
    let s = Stand::new("judges-spoiled");
    s.edit("save", json!({"id": "review", "check": "judges"}));
    let tasks = |who: &str, path: &str, add: Value| {
        let revision = s.page(&s.admin)["revision"].clone();
        s.call(who, "POST", path, Some(&json!({"revision": revision, "nomination": "review", "add": [add]})))
    };
    let whole = json!({"text": "Tell a tale.", "rule": RULE, "spoiled": ["A tale with two words of another tale."]});
    let agent = |add: Value| tasks(&s.agent, "/api/agent/nominations/tasks", add);
    let (status, refused) = agent(whole.clone());
    assert_eq!((status, &refused["key"]), (409, &json!("answersNoPassword")), "nothing shuts it yet");
    assert_eq!(s.owner("answers/make", json!({"password": PASSWORD})).0, 200);
    for bad in [
        json!({"text": "Tell a tale.", "rule": RULE}),
        json!({"text": "Tell a tale.", "spoiled": ["one"]}),
        json!({"text": "Tell a tale.", "rule": RULE, "spoiled": []}),
        json!({"text": "Tell a tale.", "rule": RULE, "spoiled": [" "]}),
        json!({"text": "Tell a tale.", "rule": RULE, "spoiled": "one"}),
        json!({"text": "Tell a tale.", "rule": RULE, "spoiled": vec!["one"; 6]}),
        json!({"text": "Tell a tale.", "rule": RULE, "answer": "7", "spoiled": ["one"]}),
    ] {
        assert_eq!(agent(bad.clone()).0, 400, "{bad}");
    }
    assert_eq!(agent(whole).0, 200);
    assert_eq!(
        tasks(&s.admin, "/api/nominations/tasks", json!({"text": "By hand.", "rule": RULE})).0,
        200,
        "a person may do without"
    );
    for who in [&s.admin, &s.viewer, &s.agent] {
        assert!(!s.page(who).to_string().contains("spoiled"), "{who}: {}", s.page(who));
    }
    let book = s.file("nominations.json");
    assert!(book.contains("\"spoiled\"") && !book.contains("another tale"), "it is there, and shut");
    let id = s.page(&s.admin)["tasks"].as_object().unwrap().keys().next().unwrap().clone();
    s.joins("amber", "Zorblax Uncensored");
    let yes = json!({"revision": s.page(&s.admin)["revision"], "participant": "amber", "results": [{"task": id, "mark": "yes", "seconds": 1}]});
    let (status, refused) = s.call(&s.agent, "POST", "/api/agent/nominations/results", Some(&yes));
    assert_eq!((status, &refused["error"]), (400, &json!("Item 1: judges mark the answers to this task, by its rule")));
}

/// A long answer loses its middle, a model's and a spoiled one by one rule: neither the fields nor the lengths tell a judge which is which.
#[test]
fn a_long_spoiled_answer_is_cut_like_a_long_one_of_a_model() {
    let s = Stand::answered("judges-long");
    let long = |letter: &str, bytes: usize| letter.repeat(bytes / letter.len());
    let add = |spoiled: &str| {
        let revision = s.page(&s.admin)["revision"].clone();
        let task = json!({"text": "Tell a long tale.", "rule": RULE, "spoiled": [{"text": spoiled, "what": "One letter for a whole tale"}]});
        s.owner("tasks", json!({"revision": revision, "nomination": "review", "add": [task]}))
    };
    assert_eq!(add(&long("ж", 64 * 1024 + 2)).0, 400, "64 KiB are the most");
    let (status, added) = add(&long("ж", 40 * 1024));
    assert_eq!(status, 200, "{added}");
    s.answers("amber", added["ids"][0].as_str().unwrap(), &long("ю", 40 * 1024));
    let judge = &s.give(Stand::order(&["Ada"]))[0];
    assert_eq!((judge.start(json!("Star 6")).0, judge.judge(0).0), (200, 200));
    let (_, read) = judge.answers();
    let looks = |answer: &Value| {
        let length = |field: &str| answer[field].as_str().map(|text| text.chars().count());
        let fields: Vec<_> = answer.as_object().unwrap().keys().cloned().collect();
        (fields, length("text"), length("tail"), answer["cut"].clone())
    };
    let answers = read["answers"].as_array().unwrap();
    assert_eq!((answers.len(), looks(&answers[0])), (2, looks(&answers[1])));
    assert_eq!(looks(&answers[0]).2, Some(8 * 1024), "the end of it is there: {:?}", looks(&answers[0]));
    let fields = ["text", "tail", "cut", "no", "scored"];
    assert_eq!(looks(&answers[0]).0, fields, "neither says what was done to one of them");
    let letters: BTreeSet<_> = answers.iter().filter_map(|answer| answer["text"].as_str()?.chars().next()).collect();
    assert_eq!(letters, BTreeSet::from(['ж', 'ю']));
}

/// A name in an answer would tell whose it is, and so would the thoughts before it.
#[test]
fn a_model_that_names_itself_is_read_without_the_name() {
    let s = Stand::answered("judges-unnamed");
    s.answers(
        "amber",
        &s.task,
        "<think>I am Zorblax, so I begin.</think>I, ZORBLAX-uncensored, tell of a lamp, told the 0th way.",
    );
    let judges = s.give(Stand::order(&["Ada"]));
    assert_eq!(judges[0].start(json!("Star 6")).0, 200);
    let (_, read) = judges[0].answers();
    let texts: Vec<&str> = read["answers"].as_array().unwrap().iter().map(|one| one["text"].as_str().unwrap()).collect();
    assert!(texts.contains(&"I, ▇▇▇, tell of a lamp, told the 0th way."), "{texts:?}");
    assert!(!s.page(&s.admin)["answers"].to_string().contains("Zorblax"));
}

/// A question left open in one window ends the round it was asked about, and none given since: with as many judges done, nothing else would tell the two apart (#787).
#[test]
fn a_question_about_a_round_ends_no_later_one() {
    let s = Stand::answered("judges-new-round");
    let about = |op: &str, until: &Value| {
        let (status, refused) = s.owner(&format!("judges/{op}"), json!({"nomination": "review", "done": 1, "until": until}));
        (status, refused["key"].clone())
    };
    assert_eq!(s.trial()[0].judge(0).0, 200);
    let asked = s.judging()["round"]["until"].clone();
    assert_eq!(s.revoke(1).0, 200);
    for op in ["finish", "revoke"] {
        assert_eq!(about(op, &asked), (409, json!("judgesSeat")), "{op}: no round is there");
    }
    s.clock.pass(1);
    assert_eq!(s.trial()[0].judge(0).0, 200);
    let held = s.file("nomination-judging.json");
    for op in ["finish", "revoke"] {
        assert_eq!(about(op, &asked), (409, json!("judgesAnew")), "{op}: another round is there");
        for until in [Value::Null, json!(asked.to_string()), json!(0.5)] {
            assert_eq!(about(op, &until), (400, json!("nominationStale")), "{op} of {until}");
        }
        // A window of the program before this one names no round.
        assert_eq!(s.owner(&format!("judges/{op}"), json!({"nomination": "review", "done": 1})).0, 400);
    }
    assert_eq!(s.file("nomination-judging.json"), held, "nothing is changed");
    assert_eq!(s.finish(1).0, 200);
    assert_eq!(about("revoke", &asked), (409, json!("judgesAnew")), "it is over, and still another one");
    assert_eq!(names(&s).0, 200);
    assert_eq!(about("revoke", &asked), (409, json!("judgesSeat")), "a round whose names are open is ended by nobody");
}
