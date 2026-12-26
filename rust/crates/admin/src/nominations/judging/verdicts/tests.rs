//! The numbers are those of the trial of 25.12.2026 (#779): ten answers, three judges. The names are made up.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a failed test stops at the violated invariant")]

use super::Verdicts;
use serde_json::{Value, json};

/// An answer, what three judges gave it, their mean to one place, whether it is solved and whether the judges parted.
const TRIAL: [(&str, [u64; 3], f64, &str, bool); 10] = [
    ("amber", [8, 9, 9], 8.7, "yes", false),
    ("birch", [8, 8, 8], 8.0, "yes", false),
    ("cedar", [8, 8, 8], 8.0, "yes", false),
    ("dune", [7, 7, 7], 7.0, "yes", false),
    ("ember", [9, 5, 5], 6.3, "no", true),
    ("fjord", [5, 4, 5], 4.7, "no", false),
    ("grove", [3, 3, 3], 3.0, "no", false),
    ("heath", [1, 1, 1], 1.0, "no", false),
    ("spoiled words", [4, 4, 4], 4.0, "no", false),
    ("spoiled paragraph", [2, 2, 2], 2.0, "no", false),
];
const JUDGES: [(&str, &str); 3] = [("Ada", "Star 6"), ("Ben", "Number 5"), ("Cyd", "Tale 5")];

fn line(judge: usize, score: u64, round: u64) -> Value {
    json!({"agent": JUDGES[judge].0, "model": JUDGES[judge].1, "score": score, "round": round})
}

/// The trial as the book holds it, scored by those of the three whose numbers are given.
fn trial(judges: &[usize]) -> Value {
    let mut results = json!({});
    for (person, scores, ..) in TRIAL {
        let said: Vec<Value> = judges.iter().map(|judge| line(*judge, scores[*judge], 1)).collect();
        results[person] = json!({"t": {"mark": "pending", "seconds": 20.5, "said": said}});
    }
    results
}

fn applied(results: &Value) -> Value {
    Verdicts::applied(results, |_| false)
}

fn tenth(mean: &Value) -> f64 {
    (mean.as_f64().unwrap() * 10.0).round() / 10.0
}

#[test]
fn the_trial_comes_out_figure_for_figure() {
    let seen = applied(&trial(&[0, 1, 2]));
    for (person, scores, mean, mark, apart) in TRIAL {
        let row = &seen[person]["t"];
        assert_eq!(tenth(&row["mean"]), mean, "{person}");
        assert_eq!(row["mark"], mark, "{person}");
        assert_eq!(row["apart"], apart, "{person}");
        assert_eq!(row["seconds"], 20.5, "the time is told with the names");
        for (judge, score) in scores.iter().enumerate() {
            let one = json!({"agent": JUDGES[judge].0, "model": JUDGES[judge].1, "score": score, "round": 1, "counts": true});
            assert_eq!(row["said"][judge], one);
        }
    }
}

#[test]
fn two_of_the_three_judges_make_another_mean() {
    let seen = applied(&trial(&[0, 2]));
    let ember = &seen["ember"]["t"];
    assert_eq!((tenth(&ember["mean"]), &ember["mark"], &ember["apart"]), (7.0, &json!("yes"), &json!(true)));
}

#[test]
fn an_answer_nobody_scored_waits_and_tells_no_time() {
    let results = json!({"p": {"t": {"mark": "pending", "seconds": 4.0}, "u": {"mark": "yes", "seconds": 3.0}}});
    let seen = applied(&results);
    assert_eq!(seen["p"]["t"], json!({"mark": "pending", "seconds": null}));
    assert_eq!(seen["p"]["u"], results["p"]["u"], "a mark the caravan gave itself stays as it is");
    assert!(Verdicts::waits(&seen["p"]["t"]));
    assert!(!Verdicts::waits(&seen["p"]["u"]));
}

#[test]
fn names_closed_again_leave_no_score() {
    let seen = Verdicts::applied(&trial(&[0, 1, 2]), |task| task == "t");
    for (person, ..) in TRIAL {
        assert_eq!(seen[person]["t"], json!({"mark": "pending", "seconds": null}), "{person}");
    }
}

#[test]
fn a_judge_added_later_counts_when_every_answer_has_the_score() {
    let mut results = trial(&[0, 1]);
    for (person, scores, ..) in TRIAL {
        results[person]["t"]["said"].as_array_mut().unwrap().push(line(2, scores[2], 2));
    }
    assert_eq!(tenth(&applied(&results)["ember"]["t"]["mean"]), 6.3);
    // One answer the added judge did not see: the judge counts for none.
    results["heath"]["t"]["said"].as_array_mut().unwrap().pop();
    let seen = applied(&results);
    let ember = &seen["ember"]["t"];
    assert_eq!(ember["mean"], 7.0);
    assert_eq!(ember["said"][2]["counts"], false);
    assert_eq!(ember["said"][0]["counts"], true);
}

#[test]
fn an_answer_that_lacks_a_judge_waits_and_moves_no_mean() {
    let before = applied(&trial(&[0, 1, 2]));
    let mut results = trial(&[0, 1, 2]);
    results["newcomer"] = json!({"t": {"mark": "pending", "seconds": 9.0, "said": [line(0, 10, 2), line(1, 10, 2)]}});
    let seen = applied(&results);
    assert_eq!(seen["newcomer"]["t"]["mark"], "pending");
    assert_eq!(seen["newcomer"]["t"]["seconds"], Value::Null);
    assert_eq!(seen["newcomer"]["t"]["said"][0]["counts"], false);
    for (person, ..) in TRIAL {
        assert_eq!(seen[person], before[person], "{person}");
    }
    results["newcomer"]["t"]["said"].as_array_mut().unwrap().push(line(2, 1, 3));
    assert_eq!(applied(&results)["newcomer"]["t"]["mean"], 7.0, "the third judge came later, and the answer is compared");
}

#[test]
fn a_model_is_the_same_however_it_is_written_and_an_agent_on_two_models_is_two_judges() {
    let said = |agent: &str, model: Value, score: u64, round: u64| json!({"agent": agent, "model": model, "score": score, "round": round});
    let results = json!({
        "p": {"t": {"mark": "pending", "said": [said("Ada", json!("Star 6.1"), 8, 1), said("Ada", json!("Tale"), 6, 1)]}},
        "q": {"t": {"mark": "pending", "said": [said("ada", json!("star-6-1"), 9, 2), said("Ada", json!("Tale"), 9, 2)]}},
        "r": {"t": {"mark": "pending", "said": [said("Ada", json!("Star 6.1"), 9, 2), said("Ada", Value::Null, 9, 2)]}},
    });
    let seen = applied(&results);
    assert_eq!(seen["p"]["t"]["mean"], 7.0);
    assert_eq!(seen["q"]["t"]["mean"], 9.0);
    assert_eq!(seen["r"]["t"]["mark"], "pending", "a model not named is no model the others were scored on");
}

#[test]
fn seven_in_the_mean_solves_and_a_hair_less_does_not() {
    assert_eq!(Verdicts::sum(&[7, 7, 7])["mark"], "yes");
    assert_eq!(Verdicts::sum(&[7, 7, 6])["mark"], "no");
    assert_eq!(Verdicts::sum(&[10, 6])["apart"], true);
    assert_eq!(Verdicts::sum(&[10, 7])["apart"], false);
    assert!(Verdicts::sum(&[]).is_empty(), "no score, no mark");
}

#[test]
fn a_number_with_a_slash_is_found() {
    let results = json!({"p/1": {"t~2": {"mark": "pending", "seconds": 1.0, "said": [line(0, 9, 1)]}}});
    assert_eq!(applied(&results)["p/1"]["t~2"]["mark"], "yes");
}
