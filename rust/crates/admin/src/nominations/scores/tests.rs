//! The rows of a category judges check. The scores are those of the trial of 25.12.2026 (#779), the names are made up, and so are the times: whoever has a lower
//! mean is often the faster one.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a failed test stops at the violated invariant")]

use super::*;

/// What each participant came to, the mean as a reader of the marks has it: the sum of the scores over their number.
const TRIAL: [(&str, f64, &str, f64); 8] = [
    ("amber", 26.0 / 3.0, "yes", 5.5),
    ("birch", 8.0, "yes", 19.0),
    ("cedar", 8.0, "yes", 8.0),
    ("dune", 7.0, "yes", 2.2),
    ("ember", 19.0 / 3.0, "no", 3.7),
    ("fjord", 14.0 / 3.0, "no", 3.0),
    ("grove", 3.0, "no", 1.6),
    ("heath", 1.0, "no", 19.0),
];

/// A mark judges gave, as everybody but an agent reads it.
fn judged(mean: f64, seconds: f64) -> Value {
    json!({"mark": if mean >= 7.0 { "yes" } else { "no" }, "mean": mean, "seconds": seconds})
}

fn late() -> Value {
    json!({"mark": "timeout", "seconds": 60.0})
}

fn waiting() -> Value {
    json!({"mark": "pending", "seconds": null})
}

/// The rows of the category «tale», which judges check, of the overall one and of «code», which has right answers. `marks` are of each participant, a mark for each
/// task in turn, and the tasks are those of both categories at once.
fn rows(marks: &[(&str, Vec<Value>)]) -> Value {
    let mut book = Book::initial();
    book["nominations"]["tale"] = json!({"id": "tale", "order": 12, "check": "judges"});
    let mut people = json!({});
    for (person, own) in marks {
        people[person] = json!({"id": person});
        for (at, mark) in own.iter().enumerate() {
            for category in ["tale", "code"] {
                let id = format!("{category}-{at}");
                book["tasks"][&id] = json!({"id": id, "nomination": category});
                book["results"][person][&id] = mark.clone();
            }
        }
    }
    Scores::of(&book, &people).page()
}

/// The participants of a row in their order, each with its mean.
fn order(row: &Value) -> Vec<(&str, Option<f64>)> {
    row["scores"].as_array().unwrap().iter().map(|s| (s["participant"].as_str().unwrap(), s["mean"].as_f64())).collect()
}

fn names(row: &Value) -> Vec<&str> {
    order(row).into_iter().map(|(person, _)| person).collect()
}

#[test]
fn the_rows_go_by_the_solved_then_by_the_mean_then_by_the_time() {
    // The book has them in another order than the rows are to be in.
    let marks: Vec<_> = TRIAL.iter().rev().map(|(person, mean, _, seconds)| (*person, vec![judged(*mean, *seconds)])).collect();
    let page = rows(&marks);
    let row = &page["tale"];
    let means = [8.7, 8.0, 8.0, 7.0, 6.3, 4.7, 3.0, 1.0].map(Some);
    let people = ["amber", "cedar", "birch", "dune", "ember", "fjord", "grove", "heath"];
    assert_eq!(order(row), people.into_iter().zip(means).collect::<Vec<_>>());
    assert_eq!(row["best"], "amber", "the fastest who solved it is dune");
    assert_eq!((&row["passed"], &row["scores"][3]["state"]), (&json!(4), &json!("yes")));
}

/// A category with right answers has no mean, whatever its marks hold, and neither has the overall row: both go by the solved and the time, as they did.
#[test]
fn no_other_row_has_a_mean_or_goes_by_one() {
    let marks: Vec<_> = TRIAL.iter().map(|(person, mean, _, seconds)| (*person, vec![judged(*mean, *seconds)])).collect();
    let page = rows(&marks);
    for id in ["all", "code"] {
        assert!(!page[id].to_string().contains("mean"), "{id}: {}", page[id]);
        assert_eq!(names(&page[id]), ["dune", "amber", "cedar", "birch", "grove", "fjord", "ember", "heath"], "{id}");
        assert_eq!(page[id]["best"], "dune");
    }
}

/// More solved tasks go before a higher mean. A task without scores is in no mean: neither one that waits for its judges nor one the model was late with.
#[test]
fn a_mean_is_of_the_tasks_that_have_one() {
    let page = rows(&[
        ("amber", vec![judged(10.0, 1.0), judged(9.0, 1.0), late()]),
        ("birch", vec![judged(26.0 / 3.0, 9.0), judged(25.0 / 3.0, 9.0), waiting()]),
        ("cedar", vec![judged(7.0, 30.0), judged(7.0, 30.0), judged(8.0, 30.0)]),
        ("dune", vec![waiting(), waiting(), waiting()]),
        ("ember", vec![late(), late(), late()]),
        ("fjord", vec![judged(0.0, 60.0), judged(0.0, 60.0), judged(0.0, 60.0)]),
    ]);
    let row = &page["tale"];
    let whole =
        [("cedar", Some(7.3)), ("amber", Some(9.5)), ("birch", Some(8.5)), ("fjord", Some(0.0)), ("ember", None), ("dune", None)];
    assert_eq!(order(row), whole, "whom no judge has scored stands after everybody they did");
    let amber = &row["scores"][1];
    assert_eq!((&amber["solved"], &amber["asked"]), (&json!(2), &json!(3)));
    assert_eq!((&row["scores"][2]["waiting"], row["scores"][4].get("mean")), (&json!(1), None));
}

/// Two means a person reads as one are one, and the time decides: 8,67 and 8,7 are both «8,7».
#[test]
fn means_that_are_equal_on_the_screen_are_equal() {
    let page = rows(&[
        ("amber", vec![judged(8.7, 9.0)]),
        ("birch", vec![judged(26.0 / 3.0, 3.0)]),
        ("cedar", vec![judged(8.64, 1.0)]),
        // Thirds put together: 8,25 in one order of the tasks, and a hair under it in another.
        ("dune", vec![judged(25.0 / 3.0, 9.0), judged(25.0 / 3.0, 9.0), judged(25.0 / 3.0, 9.0), judged(8.0, 9.0)]),
        ("ember", vec![judged(8.0, 3.0), judged(25.0 / 3.0, 3.0), judged(25.0 / 3.0, 3.0), judged(25.0 / 3.0, 3.0)]),
    ]);
    let whole = [("ember", Some(8.3)), ("dune", Some(8.3)), ("birch", Some(8.7)), ("amber", Some(8.7)), ("cedar", Some(8.6))];
    assert_eq!(order(&page["tale"]), whole);
}

/// The window of the participants and the one that deletes tasks have to know of the results of whoever is hidden. The rows and the counts of a category do not (#793).
#[test]
fn a_hidden_participant_says_what_it_keeps_and_nothing_else_tells_of_it() {
    let mut book = Book::initial();
    for (id, removed) in [("old", false), ("new", false), ("shut", false), ("off", true), ("passed", false)] {
        book["tasks"][id] = json!({"id": id, "nomination": "code", "removed": removed});
    }
    let mark = |mark: &str, version: &str| json!({"mark": mark, "seconds": 2.0, "version": version});
    book["results"]["amber"] = json!({"old": mark("yes", "b1"), "new": mark("no", "b2"), "shut": waiting(), "off": mark("yes", "b0"), "passed": {"mark": "skip"}});
    book["results"]["birch"] = json!({"passed": {"mark": "skip"}});
    book["results"]["dune"] = json!({"old": mark("yes", "b2")});
    let person = |id: &str, hidden: bool| json!({"id": id, "file": id, "engine": "river", "passes": 0, "hidden": hidden});
    book["participants"] = json!({"amber": person("amber", true), "birch": person("birch", true), "cedar": person("cedar", true), "dune": person("dune", false)});
    let build = |id: &str| json!({"cell": id, "file": id, "engine": "river", "version": "b2", "passes": 0});
    let builds = json!({"amber": build("amber"), "dune": build("dune")});
    let page = Book::page(&book, &builds, false);
    let kept = |id: &str| page["participants"][id].get("kept").cloned();
    let amber =
        json!({"solved": 1, "asked": 2, "waiting": 1, "stale": true, "old": ["b1"], "tasks": ["new", "off", "old", "shut"]});
    let mut told = kept("amber").unwrap();
    told["tasks"].as_array_mut().unwrap().sort_by_key(|id| id.as_str().unwrap().to_owned());
    assert_eq!(told, amber, "what it did in the tasks there are, and every task it has a mark in");
    assert_eq!(
        [kept("birch"), kept("cedar"), kept("dune")],
        [None, None, None],
        "a task passed over is no mark, and who is not hidden stands in the rows"
    );
    assert_eq!(names(&page["scores"]["all"]), ["dune"]);
    assert_eq!((&page["tasks"]["old"]["asked"], &page["tasks"]["new"]["fresh"]), (&json!(1), &json!(true)));
    let agent = Book::page(&book, &builds, true);
    assert!(!agent.to_string().contains("amber") && !agent.to_string().contains("kept"), "an agent is not told that it is there");
}
