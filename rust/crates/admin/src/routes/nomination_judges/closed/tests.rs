//! What waits until the names of a round are open: an undo of a mark its judges score, and the texts of its answers.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the tests' own, and answers it compares itself")]

use super::stand::{Judge, PASSWORD, RULE, Stand, TRIAL};
use crate::domain::author::Author;
use crate::nominations::{Answers, Change};
use crate::tests::Meanwhile;
use serde_json::{Value, json};
use std::sync::Arc;

const BOOK: &str = "nominations.json";
const TEXTS: &str = "nomination-answers.json";
const ROUNDS: &str = "nomination-judging.json";
/// Why an undo waits: the judges are at work, or they are done and the names are closed.
const WORKING: &str = "judgesWorking";
const DONE: &str = "judgesDone";
/// What ends a round before anybody is done.
type End = fn(&Stand);

fn names(s: &Stand) -> (u16, Value) {
    s.owner("judges/names", json!({"nomination": "review", "password": PASSWORD}))
}

/// Adds `task` to the category `nomination`. Its number.
fn asked(s: &Stand, nomination: &str, task: Value) -> String {
    s.edit("tasks", json!({"nomination": nomination, "add": [task]}))["ids"][0].as_str().unwrap().to_string()
}

/// A task whose answers the caravan compares with the right one, and the text of amber's.
fn counted(s: &Stand) -> String {
    let task = asked(s, "code", json!({"text": "How much is 2 + 2?", "answer": "4"}));
    Answers::of(&s.app).keep("amber", &task, "ANSWER: 4").unwrap();
    task
}

/// The row of the history a change of the owner's leaves.
fn row(s: &Stand, op: &str, body: Value) -> Value {
    s.edit(op, body)["change"]["id"].clone()
}

/// The same for a mark put by hand.
fn marked(s: &Stand, person: &str, task: &str, mark: &str) -> Value {
    row(s, "results", json!({"participant": person, "results": [{"task": task, "mark": mark, "seconds": 60}]}))
}

/// The one row a check of the models leaves for all the `answers` it wrote down: who answered which task, and with what mark.
fn checked(s: &Stand, answers: &[(&str, &str, &str)]) -> Value {
    s.book(|book| {
        let queue: Vec<Value> = answers.iter().map(|(person, task, _)| json!([person, task, "build"])).collect();
        book["check"] = json!({"state": "running", "done": 0, "queue": queue});
        for (person, task, mark) in answers {
            let result = json!({"task": task, "mark": mark, "seconds": 20});
            let body = json!({"revision": book["revision"], "participant": person, "results": [result]});
            Change::apply(book, &json!({}), "checked", &body, Author::Operator("operator"), 1_000).unwrap();
        }
        book["check"]["state"] = json!("done");
    });
    s.page(&s.admin)["changes"].as_array().unwrap().last().unwrap()["id"].clone()
}

/// Presses «Undo» at the row `change`; «Redo» where that is the row of an undo.
fn undo(s: &Stand, change: &Value) -> (u16, Value) {
    s.owner("undo", json!({"revision": s.page(&s.admin)["revision"], "change": change}))
}

/// The same press, refused for the reason `key`. Neither the book nor the texts have a letter changed by it. What the refusal says besides.
fn refused(s: &Stand, change: &Value, key: &str) -> Value {
    let held = || [BOOK, TEXTS].map(|name| s.file(name));
    let before = held();
    let (status, told) = undo(s, change);
    assert_eq!((status, &told["key"]), (409, &json!(key)), "{told}");
    assert_eq!(held(), before, "{key}");
    told["params"].clone()
}

/// The same, refused for the round of the stand's own category.
fn waits(s: &Stand, change: &Value, key: &str) {
    assert_eq!(refused(s, change, key), json!({"nomination": "review"}));
}

/// The tasks whose texts the owner's page says are closed. Nobody else is told of a text at all.
fn closed(s: &Stand) -> Value {
    assert_eq!(s.page(&s.viewer)["judging"].get("closed"), None);
    assert_eq!(s.page(&s.agent).get("judging"), None);
    s.page(&s.admin)["judging"]["closed"].clone()
}

/// What the password opens of the answers to `task`: `person`'s own, or all of them.
fn text(s: &Stand, task: &str, person: Option<&str>) -> (u16, Value) {
    let mut body = json!({"task": task, "password": PASSWORD});
    if let Some(person) = person {
        body["participant"] = json!(person);
    }
    let (status, mut told) = s.owner("answers/open", body);
    (status, if status == 200 { told["answers"].take() } else { told["key"].take() })
}

/// What the judges of the trial gave each participant, as the page has it.
fn scores(s: &Stand) -> [Vec<u64>; TRIAL.len()] {
    TRIAL.map(|(person, _, _)| {
        let mark = s.mark(person);
        mark["said"].as_array().into_iter().flatten().map(|line| line["score"].as_u64().unwrap()).collect()
    })
}

/// Every score of the trial in its place.
fn all_there(s: &Stand) {
    assert_eq!(scores(s), TRIAL.map(|(_, _, scores)| scores.to_vec()));
    assert_eq!(s.judging().get("lost"), None);
}

/// The row of a check with an answer of the round among others, and the row of an undo from before the round. Neither is undone until the names are open,
/// and the round comes to its end with every score. A mark put by hand meanwhile is undone after that as ever.
#[test]
fn an_undo_waits_until_the_names_are_open() {
    let s = Stand::answered("closed-undo");
    let task = counted(&s);
    let check = checked(&s, &[("amber", &task, "yes"), ("birch", &s.task, "pending")]);
    let (status, told) = undo(&s, &marked(&s, "cedar", &s.task, "timeout"));
    assert_eq!(status, 200, "no round, and nothing to wait for: {told}");
    let undone = told["change"]["id"].clone();
    s.answers("cedar", &s.task, "A tale of a lamp, told the 2th way.");
    for (at, judge) in s.trial().iter().enumerate() {
        for change in [&check, &undone] {
            waits(&s, change, WORKING);
        }
        assert_eq!(judge.judge(at).0, 200);
    }
    for change in [&check, &undone] {
        waits(&s, change, DONE);
    }
    assert_eq!(names(&s).0, 200);
    all_there(&s);
}

/// One check may write down answers of two categories, in either order. The one named is the one whose judges are at work: there is something to be done
/// about that one.
#[test]
fn a_change_with_marks_of_two_rounds_waits_for_both() {
    let s = Stand::answered("closed-two");
    s.edit("save", json!({"id": "front", "check": "judges"}));
    let page = asked(&s, "front", json!({"text": "Draw the lamp.", "rule": RULE}));
    s.answers("amber", &page, "A page with a lamp on it.");
    let checks = [
        checked(&s, &[("birch", &s.task, "pending"), ("amber", &page, "pending")]),
        checked(&s, &[("dune", &page, "pending"), ("cedar", &s.task, "pending")]),
    ];
    let mut order = Stand::order(&["Dot"]);
    order["nomination"] = json!("front");
    let dot = &s.give(order)[0];
    assert_eq!(dot.start(json!("Moon 2")).0, 200);
    for (at, judge) in s.trial().iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
    }
    for check in &checks {
        assert_eq!(refused(&s, check, WORKING), json!({"nomination": "front"}));
    }
    assert_eq!(dot.scores(&json!([{"no": 1, "score": 9, "why": "whole"}])).0, 200);
    for check in &checks {
        assert!(["front", "review"].contains(&refused(&s, check, DONE)["nomination"].as_str().unwrap()));
    }
}

/// A mark somebody puts while the judges are at work stands, and is undone when the names are open.
#[test]
fn a_mark_put_meanwhile_is_undone_after_the_names_are_open() {
    let s = Stand::answered("closed-hand");
    let judges = s.trial();
    let hand = marked(&s, "birch", &s.task, "timeout");
    waits(&s, &hand, WORKING);
    for (at, judge) in judges.iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
    }
    waits(&s, &hand, DONE);
    assert_eq!(names(&s).0, 200);
    assert_eq!(s.mark("birch")["mark"], "timeout");
    let (status, told) = undo(&s, &hand);
    assert_eq!((status, &s.mark("birch")["mark"]), (200, &json!("pending")), "{told}");
}

/// What puts no mark of the round back is undone and done again while its judges are at work, the list of its own tasks among it. No score goes by that.
#[test]
fn an_undo_of_anything_else_waits_for_nobody() {
    let s = Stand::answered("closed-others");
    let task = counted(&s);
    let judges = s.trial();
    let later = asked(&s, "review", json!({"text": "Tell of the door.", "rule": RULE}));
    let mark = |task: &str, mark: &str| json!({"participant": "amber", "results": [{"task": task, "mark": mark}]});
    for (op, body) in [
        ("results", mark(&task, "yes")),
        ("results", mark(&later, "timeout")),
        ("participants", json!({"participant": "amber", "name": "Another name"})),
        ("save", json!({"id": "review", "meaning": "Tells it whole."})),
        ("tasks", json!({"nomination": "review", "remove": [s.task]})),
    ] {
        let mut change = row(&s, op, body);
        for press in ["undone", "done again", "undone once more"] {
            let (status, told) = undo(&s, &change);
            assert_eq!(status, 200, "{op}, {press}: {told}");
            change = told["change"]["id"].clone();
        }
    }
    for (at, judge) in judges.iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
    }
    assert_eq!(names(&s).0, 200);
    all_there(&s);
}

/// A round nobody finished in its day has no score to keep, and one whose keys were taken back is no round any more.
#[test]
fn a_round_without_a_score_holds_no_undo() {
    let ends: [End; 2] = [|s| s.clock.pass(24 * 60 * 60), |s| assert_eq!(s.revoke(0).0, 200)];
    for end in ends {
        let s = Stand::answered("closed-void");
        let change = marked(&s, "birch", &s.task, "timeout");
        s.trial();
        waits(&s, &change, WORKING);
        end(&s);
        assert_eq!(closed(&s), Value::Null);
        let (status, told) = undo(&s, &change);
        assert_eq!(status, 200, "{told}");
    }
}

/// An undo waits for a round of any kind. Where one more judge joins the others the names stay open, and the texts with them; judged anew, both are closed.
#[test]
fn an_undo_waits_for_one_more_judge_and_for_a_round_anew() {
    for (kind, told, shut) in [("more", 200, false), ("again", 409, true)] {
        let s = Stand::answered(&format!("closed-{kind}"));
        for (at, judge) in s.trial().iter().enumerate() {
            assert_eq!(judge.judge(at).0, 200);
        }
        assert_eq!(names(&s).0, 200);
        let change = marked(&s, "heath", &s.task, "timeout");
        let mut order = Stand::order(&["Dot"]);
        order["kind"] = json!(kind);
        let dot = &s.give(order)[0];
        assert_eq!(dot.start(json!("Moon 2")).0, 200);
        let read = |person| text(&s, &s.task, Some(person)).0;
        let tasks = if shut { json!([s.task]) } else { Value::Null };
        waits(&s, &change, WORKING);
        assert_eq!((["amber", "heath"].map(read), closed(&s)), ([told; 2], tasks.clone()), "{kind}, at work");
        assert_eq!(dot.judge(1).0, 200);
        waits(&s, &change, DONE);
        assert_eq!((["amber", "heath"].map(read), closed(&s)), ([told; 2], tasks), "{kind}, done");
        assert_eq!(names(&s).0, 200);
        assert_eq!(undo(&s, &change).0, 200, "{kind}");
    }
}

/// The texts of a round are closed whatever the mark, for one participant and for all, and the page is told so. All of them are read when the names are open;
/// those of a task outside the round are read as ever.
#[test]
fn the_texts_of_a_round_are_closed_whatever_the_mark() {
    let s = Stand::answered("closed-texts");
    let task = counted(&s);
    marked(&s, "amber", &task, "yes");
    assert_eq!(closed(&s), Value::Null, "nobody judges");
    let judges = s.trial();
    marked(&s, "birch", &s.task, "timeout");
    let shut = |when: &str| {
        assert_eq!(closed(&s), json!([s.task]), "{when}");
        for person in ["amber", "birch"] {
            assert_eq!(text(&s, &s.task, Some(person)), (409, json!("answersPending")), "{when}: {person}");
        }
        let (status, told) = text(&s, &s.task, None);
        let waiting = told.as_object().unwrap().values().filter(|one| **one == json!({"pending": true})).count();
        assert_eq!((status, waiting), (200, TRIAL.len()), "{when}: {told}");
        assert_eq!(text(&s, &task, Some("amber")).1["amber"]["text"], "ANSWER: 4", "{when}");
    };
    shut("at work");
    for (at, judge) in judges.iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
    }
    shut("done");
    assert_eq!(names(&s).0, 200);
    assert_eq!(closed(&s), Value::Null);
    let told = text(&s, &s.task, None).1;
    assert_eq!(told["birch"], json!({"text": "A tale of a lamp, told the 1th way.", "remarked": true}));
    assert_eq!(told["birch"], text(&s, &s.task, Some("birch")).1["birch"]);
    assert_eq!(told["amber"], json!({"text": "A tale of a lamp, told the 0th way."}));
}

/// The names are closed again while the password is being counted: the text is not told, whatever its mark.
#[test]
fn a_text_waits_for_a_round_given_a_moment_ago() {
    let s = Stand::answered("closed-crossed");
    marked(&s, "birch", &s.task, "timeout");
    assert_eq!(Answers::of(&s.app).shown(PASSWORD, &s.task, Some("birch")).unwrap()["birch"]["remarked"], true);
    let other = s.beside(Arc::clone(&s.app));
    let hand = Meanwhile::before_a_change(move || {
        // Another connection, and so another thread.
        let give = || assert_eq!(other.owner("judges/give", Stand::order(&["Ada"])).0, 200);
        std::thread::scope(|scope| scope.spawn(give).join().unwrap());
        true
    });
    let told = Answers::of(&s.app).shown(PASSWORD, &s.task, Some("birch"));
    drop(hand);
    assert_eq!(told.unwrap_err().answer()["key"], "answersPending");
}

/// The row of a check that wrote birch's answer down: its undo takes the answer from the judges.
fn answer_of_a_check(s: &Stand) -> Value {
    s.book(|book| book["results"]["birch"][&s.task] = json!({"mark": "timeout", "seconds": 60}));
    checked(s, &[("birch", &s.task, "pending")])
}

/// Another window takes answers out of the book while the password of a deal is counted (#793). Those are dealt that are in the book after that; of a category that is there no more nothing is.
#[test]
fn an_answer_taken_away_as_the_others_are_dealt_goes_to_no_judge() {
    let s = Stand::answered("closed-undo-first");
    let change = answer_of_a_check(&s);
    let other = s.beside(Arc::clone(&s.app));
    let hand = Meanwhile::before_a_change(move || {
        // Another connection, and so another thread.
        let press = || assert_eq!(undo(&other, &change).0, 200, "nobody judges yet");
        std::thread::scope(|scope| scope.spawn(press).join().unwrap());
        true
    });
    let judge = s.give(Stand::order(&["Ada"])).remove(0);
    drop(hand);
    assert_eq!((s.mark("birch")["mark"].clone(), judge.start(json!("Star 6")).0), (json!("timeout"), 200));
    let whose: Vec<&str> = judge.numbers().into_values().collect();
    assert!(!whose.contains(&"birch") && whose.len() == TRIAL.len() + 1, "{whose:?}");

    let s = Stand::answered("closed-delete-first");
    let other = s.beside(Arc::clone(&s.app));
    let hand = Meanwhile::before_a_change(move || {
        let press = || drop(other.edit("delete", json!({"nomination": "review"})));
        std::thread::scope(|scope| scope.spawn(press).join().unwrap());
        true
    });
    let (status, told) = s.owner("judges/give", Stand::order(&["Ada"]));
    drop(hand);
    assert_eq!((status, told.get("texts")), (400, None), "{told}");
}

/// The answers are dealt after somebody pressed «Undo», and before that change is in the book (#793): it hears that the judges are at work, and their answers stay.
#[test]
fn an_undo_hears_of_a_round_given_a_moment_ago() {
    let s = Stand::answered("closed-deal-first");
    let change = answer_of_a_check(&s);
    let other = s.beside(Arc::clone(&s.app));
    let hand = Meanwhile::before_a_change(move || {
        std::thread::scope(|scope| scope.spawn(|| drop(other.give(Stand::order(&["Ada"])))).join().unwrap());
        true
    });
    waits(&s, &change, WORKING);
    drop(hand);
    assert_eq!(s.mark("birch")["mark"], "pending");
}

/// The turn of a deal lasts until its round is in the file (#793): an undo pressed a moment before that waits for it.
#[test]
fn an_undo_waits_while_a_round_is_written() {
    let s = Stand::answered("closed-turn");
    let change = answer_of_a_check(&s);
    let (told, hears) = std::sync::mpsc::channel();
    let mut other = Some((s.beside(Arc::clone(&s.app)), change, told));
    let mut moments = 0;
    let hand = Meanwhile::before_a_change(move || {
        // First the deal asks for its turn, and then it writes the round.
        moments += 1;
        if moments < 2 {
            return false;
        }
        if let Some((other, change, told)) = other.take() {
            std::thread::spawn(move || told.send(undo(&other, &change)));
            // For so long it could slip by.
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        true
    });
    s.give(Stand::order(&["Ada"]));
    drop(hand);
    let (status, told) = hears.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
    assert_eq!((status, &told["key"], &s.mark("birch")["mark"]), (409, &json!(WORKING), &json!("pending")), "{told}");
}

/// A lost book is begun anew, and its numbers with it. A round of the former one closes nothing in the new.
#[test]
fn a_round_of_a_lost_book_closes_nothing_in_the_new() {
    let s = Stand::answered("closed-lost");
    s.trial();
    std::fs::remove_file(s.app.paths.admin_state_file.with_file_name(BOOK)).unwrap();
    s.clock.pass(60);
    let s = s.restarted();
    s.edit("save", json!({"id": "review", "name": "Tales", "check": "judges"}));
    let task = asked(&s, "review", json!({"text": "Tell of a bridge.", "rule": RULE}));
    assert_eq!(task, s.task, "the new book uses the number again");
    s.joins("amber", "Zorblax Uncensored");
    s.answers("amber", &task, "A tale of a bridge.");
    let change = marked(&s, "amber", &task, "timeout");
    assert_eq!((text(&s, &task, Some("amber")).0, closed(&s)), (200, Value::Null));
    let (status, told) = undo(&s, &change);
    assert_eq!(status, 200, "{told}");
}

/// While the rounds do not read nobody can tell which tasks are in one, and every task with a rule is taken for such. Whatever has no such task in it is
/// undone and read as ever. The rounds hang on the file of the texts too, and an undo waits for that one as well.
#[test]
fn while_the_rounds_do_not_read_every_task_with_a_rule_waits() {
    for broken in [ROUNDS, TEXTS] {
        let s = Stand::answered("closed-unread");
        let task = counted(&s);
        let [other, own] = [marked(&s, "amber", &task, "yes"), marked(&s, "birch", &s.task, "timeout")];
        let name = row(&s, "participants", json!({"participant": "cedar", "name": "Another name"}));
        std::fs::write(s.app.paths.admin_state_file.with_file_name(broken), "{").unwrap();
        let s = s.restarted();
        assert_eq!(refused(&s, &own, "answersUnread")["file"], broken);
        assert_eq!(closed(&s), json!([s.task]));
        for change in [&other, &name] {
            let (status, told) = undo(&s, change);
            assert_eq!(status, 200, "{broken}: {told}");
        }
        if broken == ROUNDS {
            assert_eq!(text(&s, &s.task, Some("birch")), (409, json!("answersPending")));
            assert_eq!(text(&s, &task, Some("amber")).1["amber"]["text"], "ANSWER: 4");
        }
    }
}

/// The plan of a check stands on the page too, and says how long a participant takes: of an answer whose names are closed it tells no time.
#[test]
fn a_plan_tells_no_time_of_an_answer_before_the_names_are_open() {
    let s = Stand::answered("closed-times");
    let time = || {
        let offer = s.page(&s.admin)["check"]["offers"]["amber"].clone();
        (offer["seconds"].clone(), offer["estimated"].clone())
    };
    let unknown = (json!(45.0), json!(true));
    assert_eq!(time(), unknown, "waits for judges");
    for (at, judge) in s.trial().iter().enumerate() {
        assert_eq!(time(), unknown, "at work");
        assert_eq!(judge.judge(at).0, 200);
    }
    assert_eq!(time(), unknown, "done");
    assert_eq!(names(&s).0, 200);
    assert_eq!(time(), (json!(23.5), json!(false)), "the answer and the pause of the check after it");
}

/// What a check still has to ask goes by the book of the file: an answer with scores is not asked again, though a round anew has closed them and its text is of
/// another mark.
#[test]
fn a_plan_asks_no_scored_answer_again_while_its_names_are_closed() {
    let s = Stand::answered("closed-plan");
    let cell = "c12345678";
    s.app.admin.change(|doc| {
        let slots =
            json!({cell: {"config": {"RUNNER": "llama-server", "MODEL_FILE": "Lake/default/blue.gguf", "EXTRA_ARGS": ""}}});
        let groups = json!({"g1": {"hostId": "test", "cellIds": [cell]}});
        doc.insert("topology".to_string(), json!({"onDemandGroups": groups, "serverSlots": slots}));
    });
    let build = s.page(&s.admin)["builds"][cell]["id"].as_str().unwrap().to_string();
    let left = || {
        let check = s.page(&s.admin)["check"].clone();
        (check["newCount"].clone(), check["offers"][&build]["newCount"].clone())
    };
    assert_eq!(left(), (json!(1), json!(1)), "nobody asked it yet");
    s.answers(&build, &s.task, "A tale of a lamp by a lake.");
    let scored = |judge: &Judge<'_>| {
        let count = judge.answers().1["answers"].as_array().unwrap().len();
        let lines: Vec<Value> = (1..=count).map(|no| json!({"no": no, "score": 8, "why": "whole"})).collect();
        assert_eq!(judge.scores(&json!(lines)).0, 200);
    };
    let judge = |kind: &str| {
        let mut order = Stand::order(&["Dot"]);
        order["kind"] = json!(kind);
        let dot = s.give(order).remove(0);
        assert_eq!(dot.start(json!("Moon 2")).0, 200);
        dot
    };
    scored(&judge("waiting"));
    assert_eq!(names(&s).0, 200);
    let hand = marked(&s, &build, &s.task, "timeout");
    assert_eq!(undo(&s, &hand).0, 200);
    let again = judge("again");
    let seen = || s.page(&s.admin)["results"][&build][&s.task].clone();
    assert_eq!((&seen()["mark"], seen().get("said")), (&json!("pending"), None), "the names are closed again");
    assert_eq!(left(), (json!(0), json!(0)));
    scored(&again);
    assert_eq!(left(), (json!(0), json!(0)), "done");
}
