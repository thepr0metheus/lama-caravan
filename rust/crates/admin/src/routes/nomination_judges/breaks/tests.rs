//! A round when something breaks in the middle: a file somebody changed, a program stopped between two writes, another window at the worst moment.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the tests' own, and answers it compares itself")]

use super::stand::{JUDGES, Judge, PASSWORD, RULE, Stand, TRIAL};
use crate::domain::author::Author;
use crate::nominations::{Answers, Desk, Judging};
use crate::tests::Meanwhile;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

const FILE: &str = "nomination-judging.json";
const BOOK: &str = "nominations.json";

fn path(s: &Stand) -> PathBuf {
    s.app.paths.admin_state_file.with_file_name(FILE)
}

fn names(s: &Stand) -> (u16, Value) {
    s.owner("judges/names", json!({"nomination": "review", "password": PASSWORD}))
}

/// The three judges of the trial, done.
fn judged(name: &str) -> Stand {
    let s = Stand::answered(name);
    for (at, judge) in s.trial().iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
    }
    s
}

/// What somebody does to a round in the file.
type Edit = fn(&mut Value);
/// What ends a round from outside.
type End = fn(&Stand);

/// The file with `edit` made to its first round, read by a caravan that starts anew.
fn changed(s: Stand, edit: impl FnOnce(&mut Value)) -> Stand {
    let mut held: Value = serde_json::from_str(&s.file(FILE)).unwrap();
    edit(&mut held["rounds"][0]);
    std::fs::write(path(&s), held.to_string()).unwrap();
    s.restarted()
}

#[test]
fn a_file_that_does_not_read_stays_as_it_is_and_opens_nothing() {
    let s = judged("judges-unread");
    assert_eq!(names(&s).0, 200);
    for broken in ["{", "[]", r#"{"last": 1}"#, r#"{"last": 1, "rounds": [{"id": 1}]}"#] {
        std::fs::write(path(&s), broken).unwrap();
        let s = s.beside(s.again());
        let page = s.page(&s.admin);
        assert_eq!(page["judging"]["refused"]["key"], "answersUnread", "{broken}: {}", page["judging"]);
        let mark = &page["results"]["amber"][&s.task];
        assert_eq!(
            (&mark["mark"], mark.get("said")),
            (&json!("pending"), None),
            "{broken}: nobody can say whether the names were closed again"
        );
        assert_eq!(s.owner("judges/give", Stand::order(&["Dot"])).1["key"], "answersUnread", "{broken}");
        assert_eq!(names(&s).1["key"], "answersUnread", "{broken}");
        assert_eq!(std::fs::read_to_string(path(&s)).unwrap(), broken, "the file is somebody's to repair");
    }
}

/// Whoever knocks while the file does not read hears that alone, with a good key and with a made up one: neither what the file is called nor what is wrong with
/// it. The owner reads both on the page.
#[test]
fn a_judge_hears_of_a_broken_file_only_that_the_owner_has_to_look() {
    let s = Stand::answered("judges-door-broken");
    let key = s.trial()[0].key.clone();
    std::fs::write(path(&s), "{").unwrap();
    let s = s.restarted();
    let knock = |key: &str| s.call(&format!("Authorization: Bearer {key}"), "GET", "/api/judge/answers", None);
    let (status, told) = knock(&key);
    assert_eq!((status, told["error"].as_str().unwrap().contains("tell the owner")), (503, true), "{told}");
    assert_eq!(knock("judge-made-up"), (503, told.clone()));
    let refused = s.page(&s.admin)["judging"]["refused"].clone();
    let why = refused["params"]["why"].as_str().unwrap();
    assert!(refused.to_string().contains(FILE), "the owner is told all of it: {refused}");
    assert!(!why.is_empty() && !told.to_string().contains(why) && !told.to_string().contains("nomination"), "{told}");
}

/// Every round hangs on the lock of the answers. While their file does not read, nobody says that no password was ever made up, that the texts are gone or that a
/// key opens nothing; and with the file repaired every judge is where it was.
#[test]
fn a_round_outlives_a_file_of_the_answers_that_does_not_read() {
    let s = Stand::answered("judges-answers-unread");
    let judges = s.trial();
    assert_eq!(judges[0].judge(0).0, 200);
    let texts: Vec<Value> = judges.iter().map(|judge| json!({"name": judge.name, "text": judge.text})).collect();
    let (before, rounds) = (s.judging(), s.file(FILE));
    let file = s.app.paths.admin_state_file.with_file_name("nomination-answers.json");
    let whole = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, "{").unwrap();
    let s = s.restarted();
    let told = s.page(&s.admin)["judging"].clone();
    assert_eq!(
        (&told["refused"]["key"], &told["refused"]["params"]["file"]),
        (&json!("answersUnread"), &json!("nomination-answers.json"))
    );
    assert_eq!(told.get("of"), None, "and not that the models are to be asked again");
    assert_eq!(Judge::of(&s, &texts[1]).answers().0, 503);
    assert_eq!(s.owner("judges/give", Stand::order(&["Dot"])).1["key"], "answersUnread");
    assert_eq!(s.revoke(0).1["key"], "answersUnread");
    s.clock.pass(24 * 60 * 60 - 1);
    Judging::of(&s.app).sweep(s.app.now_whole()).unwrap();
    assert_eq!(s.file(FILE), rounds, "nothing of the rounds is touched");
    std::fs::write(&file, whole).unwrap();
    let s = s.restarted();
    assert_eq!(s.judging(), before);
    assert_eq!(Judge::of(&s, &texts[1]).judge(1).0, 200);
}

/// A book that does not read says of no model whether it wrote an answer. The judge is refused, and nobody lets it in by a guess.
#[test]
fn a_judge_does_not_begin_while_the_book_does_not_read() {
    let s = Stand::answered("judges-no-book");
    let key = s.give(Stand::order(&["Ada"]))[0].key.clone();
    let book = s.app.paths.admin_state_file.with_file_name(BOOK);
    let held = std::fs::read_to_string(&book).unwrap();
    let start = |s: &Stand| {
        let body = json!({"agent": "Ada", "model": "Velmora 3.8 27B"});
        s.call(&format!("Authorization: Bearer {key}"), "POST", "/api/judge/start", Some(&body))
    };
    std::fs::write(&book, "{").unwrap();
    let s = s.restarted();
    let (status, told) = start(&s);
    assert_eq!((status, told.to_string().contains("nominations")), (503, false), "{told}");
    assert!(!s.file(FILE).contains("\"named\""), "nothing of it was taken");
    std::fs::write(&book, held).unwrap();
    assert_eq!(start(&s.restarted()).0, 409, "once the book reads, the model is known for one of those that answered");
}

/// Somebody with the file in hand cannot give one answer the score of another, nor one judge the scores of the other.
#[test]
fn a_box_in_another_place_counts_for_nobody() {
    let moved: [(&str, Edit); 4] = [
        ("two scores of one judge", |round| {
            let (one, two) = (round["judges"][0]["scores"]["1"].take(), round["judges"][0]["scores"]["2"].take());
            round["judges"][0]["scores"]["1"] = two;
            round["judges"][0]["scores"]["2"] = one;
        }),
        ("a score of another judge", |round| {
            let other = round["judges"][1]["scores"]["1"].clone();
            round["judges"][0]["scores"]["1"] = other;
        }),
        ("the numbers of another judge", |round| {
            let other = round["judges"][1]["order"].clone();
            round["judges"][0]["order"] = other;
        }),
        ("a score that is no box", |round| round["judges"][0]["scores"]["1"] = json!("10")),
    ];
    for (what, edit) in moved {
        let s = changed(judged("judges-moved"), edit);
        let (status, told) = names(&s);
        assert_eq!((status, &told["broken"]), (200, &json!(["Ada"])), "{what}");
        let said = s.mark("ember")["said"].clone();
        assert_eq!(said.as_array().unwrap().iter().map(|line| &line["agent"]).collect::<Vec<_>>(), ["Ben", "Cyd"], "{what}");
    }
    let s = changed(judged("judges-moved-deal"), |round| round["deal"] = round["judges"][0]["order"].clone());
    let (status, refused) = names(&s);
    assert_eq!((status, &refused["key"]), (409, &json!("answersUnread")), "whose the answers are does not read: nobody guesses");
    assert_eq!(s.mark("ember")["mark"], "pending");
}

/// The answers were judged anew, and not one of the new judges reads in the file. The scores that stood there before are not given for nothing.
#[test]
fn a_round_that_says_nothing_takes_no_score_that_was_there() {
    let s = judged("judges-anew-unread");
    assert_eq!(names(&s).0, 200);
    let mut order = Stand::order(&["Dot"]);
    order["kind"] = json!("again");
    let dot = s.give(order).remove(0);
    assert_eq!((dot.start(json!("Moon 1")).0, dot.judge(0).0), (200, 200));
    let mut held: Value = serde_json::from_str(&s.file(FILE)).unwrap();
    let last = held["rounds"].as_array().unwrap().len() - 1;
    held["rounds"][last]["judges"][0]["scores"]["1"] = json!("no box");
    std::fs::write(path(&s), held.to_string()).unwrap();
    let s = s.restarted();
    let (status, refused) = names(&s);
    assert_eq!((status, &refused["key"]), (409, &json!("answersUnread")), "{refused}");
    assert_eq!(s.revoke(1).0, 200, "the owner goes on without it");
    assert_eq!((s.mark("ember")["mark"].clone(), s.mark("ember")["said"].as_array().unwrap().len()), (json!("no"), 3));
}

/// The book gone and begun anew: the category and its task are there again, under the same numbers. What the book held comes with the stand.
fn lost(s: Stand) -> (Stand, String) {
    let copy = s.file(BOOK);
    std::fs::remove_file(s.app.paths.admin_state_file.with_file_name(BOOK)).unwrap();
    s.clock.pass(60);
    let s = s.restarted();
    s.edit("save", json!({"id": "review", "name": "Tales", "meaning": "Tells a tale whole.", "check": "judges"}));
    let task = json!({"text": "Tell of a bridge.", "rule": RULE});
    let task = s.edit("tasks", json!({"nomination": "review", "add": [task]}))["ids"][0].clone();
    assert_eq!(task, json!(s.task), "the new book uses the number again");
    assert_eq!(s.judging().get("round"), None, "{}", s.judging());
    (s, copy)
}

/// The new book judged as well: one answer, one judge, a 3.
fn judged_anew(s: &Stand) {
    s.joins("amber", "Zorblax Uncensored");
    s.answers("amber", &s.task, "A tale of a bridge, told the 0th way.");
    let dot = s.give(Stand::order(&["Dot"])).remove(0);
    assert_eq!((dot.start(json!("Moon 1")).0, dot.answers().1["left"].clone()), (200, json!(1)));
    let line = json!([{"no": 1, "score": 3, "why": "No bridge is lit."}]);
    assert_eq!((dot.scores(&line).0, names(s).0), (200, 200));
    assert_eq!(s.mark("amber")["mean"], 3.0, "and not what was said of the former tale");
}

fn found(s: Stand, copy: String) -> Stand {
    std::fs::write(s.app.paths.admin_state_file.with_file_name(BOOK), copy).unwrap();
    s.restarted()
}

/// A lost book is begun anew, and its numbers with it. A round of the former one is not shown as one of the new, and stays for a copy of its book.
#[test]
fn a_round_of_a_lost_book_waits_for_a_copy_of_it() {
    let s = Stand::answered("judges-lost-book");
    let mut order = Stand::order(&JUDGES.map(|(name, _)| name));
    order["own"] = json!(true);
    let judges = s.give(order);
    for (judge, (_, model)) in judges.iter().zip(JUDGES) {
        assert_eq!(judge.start(json!(model)).0, 200);
    }
    assert_eq!(judges[0].judge(0).0, 200);
    let texts: Vec<Value> = judges.iter().map(|judge| json!({"name": judge.name, "text": judge.text})).collect();
    let (before, read) = (s.judging()["round"].clone(), judges[1].answers());
    let own = |s: &Stand| s.owner("judges/score", json!({"nomination": "review", "no": 1, "score": 5}));

    let (s, copy) = lost(s);
    for text in &texts {
        assert_eq!(Judge::of(&s, text).answers().0, 401);
    }
    let finish = s.owner("judges/finish", json!({"nomination": "review"}));
    assert_eq!((&finish.1["key"], &s.revoke(0).1["key"]), (&json!("judgesSeat"), &json!("judgesSeat")));
    assert_eq!((&own(&s).1["key"], &names(&s).1["key"]), (&json!("judgesSeat"), &json!("judgesClosed")));
    judged_anew(&s);
    s.edit("tasks", json!({"nomination": "review", "remove": [s.task]}));
    s.edit("delete", json!({"task": s.task}));

    let s = found(s, copy);
    assert_eq!(s.judging()["round"], before);
    assert_eq!(Judge::of(&s, &texts[1]).answers(), read, "the same answers under the same numbers");
    for (at, text) in texts.iter().enumerate().skip(1) {
        assert_eq!(Judge::of(&s, text).judge(at).0, 200);
    }
    assert_eq!((own(&s).0, s.owner("judges/finish", json!({"nomination": "review"})).0), (200, 200));
    assert_eq!((names(&s).0, s.mark("amber")["said"].as_array().unwrap().len()), (200, 3));
}

/// What was open or done in the former book stays too: the new one neither opens it nor lets it go.
#[test]
fn what_was_open_in_a_lost_book_is_open_with_its_copy() {
    let s = judged("judges-lost-names");
    let (_, told) = names(&s);
    let mut order = Stand::order(&["Dot", "Eve"]);
    order["kind"] = json!("more");
    let dot = &s.give(order)[0];
    assert_eq!((dot.start(json!("Moon 1")).0, dot.judge(0).0), (200, 200));

    let (s, copy) = lost(s);
    s.clock.pass(24 * 60 * 60);
    judged_anew(&s);
    assert_eq!(names(&s).1["tasks"][&s.task]["answers"].as_object().unwrap().len(), 1);

    let s = found(s, copy);
    assert_eq!(s.judging()["round"]["state"], "ended", "the day of the other judge is over, and the names are not open yet");
    assert_eq!(s.revoke(1).0, 200);
    assert_eq!(names(&s), (200, told));
}

/// The file of the rounds came back from a copy older than «forgot the password». Nothing opens what such a round holds: it is on no page, its keys are dead, and
/// it stands in nobody's way.
#[test]
fn a_round_of_a_forgotten_password_does_not_come_back_with_its_file() {
    let s = Stand::answered("judges-forgotten-copy");
    let judges = s.trial();
    assert_eq!(judges[0].judge(0).0, 200);
    let (copy, text) = (s.file(FILE), json!({"name": judges[1].name, "text": judges[1].text}));
    let lock = s.page(&s.admin)["answers"]["lock"].clone();
    assert_eq!(s.owner("answers/forget", json!({"lock": lock})).0, 200);
    std::fs::write(path(&s), copy).unwrap();

    let s = s.restarted();
    assert_eq!(s.page(&s.admin)["judging"], json!({"of": {}}));
    assert_eq!(Judge::of(&s, &text).answers().0, 401);
    assert_eq!(s.owner("answers/make", json!({"password": PASSWORD})).0, 200);
    s.answers("amber", &s.task, "A tale of a lamp, told once more.");
    assert_eq!(s.give(Stand::order(&["Dot"])).len(), 1);
    let held: Value = serde_json::from_str(&s.file(FILE)).unwrap();
    assert_eq!(held["rounds"].as_array().unwrap().len(), 1, "the former one is gone from the file");
}

/// A password cannot be forgotten by half. The answers go for good, so what comes after them is looked at first: a file that does not read refuses, and every
/// text is still there.
#[test]
fn a_password_is_not_forgotten_while_the_rounds_or_the_book_do_not_read() {
    for (file, key) in [(FILE, "answersUnread"), (BOOK, "nominationUnavailable")] {
        let s = Stand::answered("judges-forget-unread");
        s.trial();
        let lock = s.page(&s.admin)["answers"]["lock"].clone();
        let broken = s.app.paths.admin_state_file.with_file_name(file);
        let held = std::fs::read_to_string(&broken).unwrap();
        std::fs::write(&broken, &held[..held.len() / 2]).unwrap();
        let s = s.restarted();
        let (status, told) = s.owner("answers/forget", json!({"lock": lock}));
        assert_eq!((status >= 400, &told["key"]), (true, &json!(key)), "{file}: {told}");
        std::fs::write(&broken, held).unwrap();
        let s = s.restarted();
        assert_eq!(s.page(&s.admin)["answers"]["lock"], lock, "{file}");
        assert_eq!(s.judging()["round"]["state"], "on", "{file}: the judges go on");
    }
}

/// The caravan was stopped after the answers went and before the book heard of it. The spoiled answers in it are of the lock that is gone: the page counts none of
/// them, and no judge is promised one.
#[test]
fn spoiled_answers_of_a_forgotten_password_are_promised_to_nobody() {
    let s = Stand::answered("judges-half-forgotten");
    let lock = Answers::of(&s.app).name().unwrap();
    Answers::of(&s.app).forget(&lock).unwrap();
    let s = s.restarted();
    assert!(s.file(BOOK).contains("\"boxes\""), "the book was not told");
    assert_eq!(s.owner("answers/make", json!({"password": PASSWORD})).0, 200);
    s.answers("amber", &s.task, "A tale of a lamp, told once more.");
    assert_eq!(s.judging()["deals"]["waiting"], json!({"answers": 1, "spoiled": 0}));
    let judge = s.give(Stand::order(&["Ada"])).remove(0);
    assert_eq!(judge.start(json!("Star 6")).1["answers"], 1);
    assert_eq!(judge.answers().1["answers"].as_array().unwrap().len(), 1);
}

/// The caravan was stopped after the book took the scores and before the round was put away.
#[test]
fn an_opening_that_was_cut_off_is_done_once() {
    let s = judged("judges-cut-off");
    let before = s.file(FILE);
    let (_, told) = names(&s);
    let revision = s.page(&s.admin)["revision"].clone();
    std::fs::write(path(&s), before).unwrap();
    let s = s.restarted();
    assert_eq!(s.judging()["round"]["state"], "ended", "the file knows nothing of the opening");
    assert_eq!(names(&s), (200, told));
    let page = s.page(&s.admin);
    assert_eq!(
        (&page["revision"], page["judging"]["of"]["review"].get("round")),
        (&revision, None),
        "the book was not written twice"
    );
}

#[test]
fn a_deck_that_is_gone_is_told_as_that() {
    let s = Stand::answered("judges-deck");
    let judges = s.trial();
    let folder = s.app.paths.admin_state_file.with_file_name("nomination-judging");
    for deck in std::fs::read_dir(folder).unwrap() {
        std::fs::write(deck.unwrap().path(), "not a deck").unwrap();
    }
    let (status, refused) = judges[0].answers();
    assert_eq!(status, 409);
    assert!(refused["error"].as_str().unwrap().contains("no fault of yours"), "{refused}");
    assert_eq!(s.revoke(0).0, 200);

    let mut order = Stand::order(&[]);
    order["own"] = json!(true);
    assert!(s.give(order).is_empty(), "the owner alone judges, and no agent gets a text");
    std::fs::remove_dir_all(s.app.paths.admin_state_file.with_file_name("nomination-judging")).unwrap();
    let (status, refused) = s.owner("judges/mine", json!({"nomination": "review", "password": PASSWORD}));
    assert_eq!(
        (status, &refused["key"]),
        (409, &json!("judgesDeck")),
        "the owner reads what is wrong, and not that nothing is over yet"
    );
}

/// The three judges of the trial are done, and after them one more in a round of `kind`, unless that is the first round itself.
fn judged_again(name: &str, kind: &str) -> Stand {
    let s = judged(name);
    if kind != "waiting" {
        assert_eq!(names(&s).0, 200);
        let mut order = Stand::order(&["Dot"]);
        order["kind"] = json!(kind);
        let dot = s.give(order).remove(0);
        assert_eq!((dot.start(json!("Moon 2")).0, dot.judge(1).0), (200, 200));
    }
    s
}

/// Two windows open the same names at one time, and each has read the book before the other writes into it. No score goes by that, whatever kind the round is
/// of, and names asked for once more change nothing either.
#[test]
fn names_opened_in_two_windows_at_once_keep_every_score() {
    for (kind, judges) in [("waiting", 3), ("more", 4), ("again", 1)] {
        let s = judged_again(&format!("judges-two-names-{kind}"), kind);
        let other = s.beside(Arc::clone(&s.app));
        let hand = Meanwhile::before_a_change(move || {
            std::thread::scope(|scope| scope.spawn(|| assert_eq!(names(&other).0, 200)).join().unwrap());
            true
        });
        Judging::of(&s.app).names("review", PASSWORD, Author::Operator("operator"), 1_000).unwrap();
        drop(hand);
        let said = || TRIAL.map(|(person, _, _)| s.mark(person)["said"].as_array().map(Vec::len));
        assert_eq!(said(), [Some(judges); TRIAL.len()], "{kind}");
        let before = s.page(&s.admin)["revision"].clone();
        assert_eq!(names(&s).0, 200);
        assert_eq!((said(), s.page(&s.admin)["revision"].clone()), ([Some(judges); TRIAL.len()], before), "{kind}, once more");
    }
}

/// The file of the rounds is lost, and the scores in the book are not. The next round has a number none of them is of, and is opened as any other.
#[test]
fn a_round_after_a_lost_file_has_a_number_of_its_own() {
    let s = judged("judges-lost-rounds");
    assert_eq!(names(&s).0, 200);
    std::fs::remove_file(path(&s)).unwrap();
    let s = s.restarted();
    let mut order = Stand::order(&["Dot"]);
    order["kind"] = json!("again");
    let dot = s.give(order).remove(0);
    assert_eq!((dot.start(json!("Moon 2")).0, dot.judge(1).0, names(&s).0), (200, 200, 200));
    let said = s.mark("amber")["said"].clone();
    assert_eq!(said.as_array().unwrap().iter().map(|line| &line["agent"]).collect::<Vec<_>>(), ["Dot"]);
}

/// Two windows of the owner give the same answers: one round comes to be, and the other window hears of it.
#[test]
fn of_two_rounds_given_at_once_one_comes_to_be() {
    let s = Stand::answered("judges-two-windows");
    let app = Arc::clone(&s.app);
    let order = Stand::order(&["Ada"]);
    let user = "operator".to_string();
    let hand = Meanwhile::before_a_change(move || {
        let order = crate::nominations::Order::read(&order, &user).unwrap();
        Judging::of(&app).give(&order, PASSWORD, "http://caravan.test", 1_000).unwrap();
        true
    });
    let order = Stand::order(&["Ben"]);
    let mine = crate::nominations::Order::read(&order, "operator").unwrap();
    let refused = Judging::of(&s.app).give(&mine, PASSWORD, "http://caravan.test", 1_000).unwrap_err();
    drop(hand);
    assert_eq!(refused.status, 409);
    let judges = s.judging()["round"]["judges"].clone();
    assert_eq!(judges.as_array().unwrap().iter().map(|judge| &judge["name"]).collect::<Vec<_>>(), ["Ada"]);
    let decks = std::fs::read_dir(s.app.paths.admin_state_file.with_file_name("nomination-judging")).unwrap().count();
    assert_eq!(decks, 1, "and one deck");
}

/// A judge sends two scores at one time, and each request has read the file before the other writes into it. Both stand there.
#[test]
fn scores_of_one_judge_that_cross_are_both_kept() {
    let s = Stand::answered("judges-crossed-scores");
    let judge = s.trial().remove(0);
    let [first, second] = [1, 2].map(|no| json!({"scores": [{"no": no, "score": 5, "why": "a reason"}]}));
    let bearer = format!("Bearer {}", judge.key);
    let (app, key) = (Arc::clone(&s.app), bearer.clone());
    let hand = Meanwhile::before_a_change(move || {
        let send = || Desk::of(&app, &key).scores(&second, 1_000).unwrap();
        std::thread::scope(|scope| scope.spawn(send).join().unwrap());
        true
    });
    let told = Desk::of(&s.app, &bearer).scores(&first, 1_000).unwrap();
    drop(hand);
    assert_eq!(told, json!({"ok": true, "scored": 2, "left": 8}));
    let held: Value = serde_json::from_str(&s.file(FILE)).unwrap();
    let scores = &held["rounds"][0]["judges"][0]["scores"];
    assert!(scores["1"].is_string() && scores["2"].is_string(), "{scores}");
}

/// The disk took the round and not the answers its judges are to read. The owner is told so, no key is given, and the answers can be given again.
#[test]
fn a_round_whose_answers_were_not_written_does_not_stay() {
    let s = Stand::answered("judges-no-deck");
    let folder = s.app.paths.admin_state_file.with_file_name("nomination-judging");
    std::fs::write(&folder, "a file where the folder is to be").unwrap();
    let (status, told) = s.owner("judges/give", Stand::order(&["Ada"]));
    assert_eq!((status, told.get("texts")), (503, None), "{told}");
    let held: Value = serde_json::from_str(&s.file(FILE)).unwrap();
    assert_eq!((&held["rounds"], &s.judging()["round"]), (&json!([]), &Value::Null));
    std::fs::remove_file(&folder).unwrap();
    assert_eq!(s.give(Stand::order(&["Ada"])).len(), 1);
}

/// Between a judge's request and its write the round ends: by the owner's hand, or with the password.
#[test]
fn a_score_that_crosses_the_end_of_the_round_is_not_taken() {
    let ends: [(&str, End); 3] = [
        ("the keys are taken back", |s| assert_eq!(s.revoke(1).0, 200)),
        ("the owner goes on without it", |s| assert_eq!(s.owner("judges/finish", json!({"nomination": "review"})).0, 200)),
        ("the password is forgotten", |s| {
            let lock = s.page(&s.admin)["answers"]["lock"].clone();
            assert_eq!(s.owner("answers/forget", json!({"lock": lock})).0, 200);
        }),
    ];
    for (what, end) in ends {
        let s = Stand::answered("judges-crossed");
        let judges = s.trial();
        assert_eq!(judges[1].judge(1).0, 200);
        let key = judges[0].key.clone();
        let line = judges[0].lines(0).remove(0);
        let desk = Desk::of(&s.app, &format!("Bearer {key}"));
        let other = s.beside(Arc::clone(&s.app));
        let hand = Meanwhile::before_a_change(move || {
            // Another connection, and so another thread.
            std::thread::scope(|scope| scope.spawn(|| end(&other)).join().unwrap());
            true
        });
        let refused = desk.scores(&json!({"scores": [line]}), 1_000).unwrap_err();
        drop(hand);
        assert_eq!(refused.status, 401, "{what}");
        let held: Value = serde_json::from_str(&s.file(FILE)).unwrap();
        let scores = held["rounds"][0]["judges"][0]["scores"].as_object();
        assert!(scores.is_none_or(serde_json::Map::is_empty), "{what}");
    }
}
