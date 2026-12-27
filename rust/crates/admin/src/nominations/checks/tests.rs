use super::*;
use crate::tests::HandClock;

#[test]
fn checks_stopping_during_the_window_skips_the_rest_of_that_night() {
    let mut run = json!({"state":"running","enabled":true});
    let night = Night::at("2026-04-01", 3);
    Checks::stop(&mut run, &night);
    assert_eq!(run["state"], "stopping");
    run["state"] = json!("stopped");
    assert!(!night.due(&run));
    assert!(Night::at("2026-04-02", 3).due(&run));
}

#[test]
fn checks_confirm_the_seat_after_an_answer_or_a_disconnect() {
    use os::clock::Clock;
    let clock = HandClock::at(100);
    let reply = || Ok(("ANSWER: yes".to_owned(), 1.0));
    let mark = |value, seat| Checks::settled(clock.as_ref(), value, Some("yes"), false, &|| seat).map(|r| r.mark);
    let start = clock.monotonic();
    assert_eq!(mark(reply(), false), Err("retry"));
    assert_eq!(clock.monotonic() - start, 3.0);
    assert_eq!(mark(reply(), true), Ok("yes"));
    let before = clock.monotonic();
    assert_eq!(mark(Err("machine"), false), Err("retry"));
    assert_eq!(clock.monotonic() - before, 3.0);
    assert_eq!(mark(Err("model"), true), Err("model"));
}

#[test]
fn checks_count_failures_without_counting_a_mark_or_skipping_the_next_person() {
    let mut run = json!({"done":0,"queue":[["a","1"],["a","2"],["a","3"],["a","4"],["a","5"],["b","1"]]});
    let mut streak = 0;
    Checks::skip(&mut run, "a", "task", &mut streak);
    assert_eq!(Checks::current(&run), Some(&json!(["a", "2"])));
    for _ in 0..3 {
        Checks::skip(&mut run, "a", "model", &mut streak);
    }
    assert_eq!(run["missed"]["a"]["model"], 3);
    assert_eq!(run["missed"]["a"]["remaining"], 1);
    assert_eq!(run["done"], 0);
    assert_eq!(run["skipped"], 5);
    assert_eq!(run["missed"]["a"]["task"], 1);
    assert_eq!(Checks::current(&run), Some(&json!(["b", "1"])));
}

#[test]
fn checks_retry_a_crash_once_per_task_and_live_requests_do_not_use_the_retry() {
    let ask = |events: &[&'static str]| {
        let mut events = events.iter();
        Checks::attempt(|| match *events.next().expect("too many tries") {
            "answer" => Ok(()),
            other => Err(other),
        })
    };
    assert_eq!(ask(&["fell", "retry", "retry", "answer"]), Ok(()));
    assert_eq!(ask(&["retry", "fell", "retry", "fell"]), Err("model"));
    assert_eq!(ask(&["model"]), Err("model"));
    assert_eq!(ask(&["yield"]), Err("yield"));
    for broken in [1, 3] {
        let mut queue = vec![json!(["a", "1"]); 8];
        queue.push(json!(["b", "1"]));
        let mut run = json!({"queue":queue,"done":0});
        let mut streak = 0;
        while let Some(item) = Checks::current(&run) {
            let person = item[0].as_str().unwrap().to_owned();
            let task = run["done"].as_u64().unwrap() + run["skipped"].as_u64().unwrap_or(0);
            if person == "a" && (1..=broken).contains(&task) {
                let word = ask(&["fell", "fell"]).unwrap_err();
                Checks::skip(&mut run, &person, word, &mut streak);
            } else {
                run["done"] = json!(run["done"].as_u64().unwrap() + 1);
                streak = 0;
            }
        }
        assert_eq!(run["missed"]["a"]["model"], broken);
        assert_eq!(run["done"], if broken == 1 { 8 } else { 2 });
    }
}

#[test]
fn checks_drop_an_already_answered_task_without_a_failure() {
    let mut run = json!({"daily":true,"queue":[["p","1","a"],["p","2","a"]],"total":2,"done":0,"skipped":0,"missed":{}});
    let mut streak = 1;
    Checks::skip(&mut run, "p", "answered", &mut streak);
    assert_eq!(Checks::current(&run), Some(&json!(["p", "2", "a"])));
    assert_eq!(run["total"], 1);
    assert_eq!(run["skipped"], 0);
    assert_eq!(run["missed"], json!({}));
}

#[test]
fn checks_nightly_queue_drops_a_mark_added_after_planning_before_asking_the_machine() {
    let folder = crate::tests::TestFolder::new("nightly-already-answered");
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    Book::edit(&app.nominations, |b| {
        b["check"] =
            json!({"state":"running","daily":true,"queue":[["p","t","absent"]],"total":1,"skipped":0,"done":0,"missed":{}});
        b["results"]["p"]["t"] = json!({"mark":"yes"});
        Ok(Value::Null)
    })
    .unwrap();
    Checks::tick(&app);
    for _ in 0..400 {
        let run = &Book::read(&app.nominations).unwrap()["check"];
        if run["state"] == "done" {
            assert_eq!(run["total"], 0);
            assert_eq!(run["skipped"], 0);
            assert_eq!(run["missed"], json!({}));
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the already answered item is still in the queue");
}

#[test]
fn checks_take_a_loop_inside_the_file_for_the_build_whose_line_names_no_count() {
    let person = json!({"file":"Blue","engine":"toy","thinking":true,"passes":3,"builtIn":true});
    let build =
        json!({"cell":"a","auto":true,"file":"Blue","engine":"toy","thinking":true,"passes":0,"builtIn":false,"passChoices":[]});
    let with = |row: &Value, said: &Value| {
        let mut row = row.clone();
        said.as_object().unwrap().iter().for_each(|(k, v)| row[k] = v.clone());
        row
    };
    let (taken, variant, group) = (json!({"cell":"a"}), json!({"reason":"variant"}), json!({"reason":"group"}));
    for (of_person, of_build, expected) in [
        (json!({}), json!({}), &taken),
        (json!({}), json!({"passes":null}), &taken),
        // The number is said by the line, or by a switch of the engine.
        (json!({}), json!({"explicitPasses":true}), &variant),
        (json!({}), json!({"passes":2}), &variant),
        (json!({}), json!({"engine":"other"}), &group),
        (json!({}), json!({"file":"Green"}), &group),
        (json!({}), json!({"thinking":false}), &group),
        // An engine with a choice is told the number, as before.
        (json!({"passes":5}), json!({"passChoices":[2,3,4]}), &variant),
        (json!({"builtIn":false}), json!({}), &variant),
        // Nobody named the count.
        (json!({"passes":null}), json!({}), &variant),
        (json!({"reasoning":"long"}), json!({}), &variant),
        // The file's name tells of the loop: whatever the line says, as before.
        (json!({}), json!({"builtIn":true,"passes":null}), &taken),
        (json!({}), json!({"builtIn":true,"passes":null,"explicitPasses":true}), &taken),
    ] {
        let (person, build) = (with(&person, &of_person), with(&build, &of_build));
        assert_eq!(Plan::offer(&person, &json!({"a":build}), &|_, _| true), *expected, "{person} {build}");
    }
}

/// Which build answers, the number of passes alone says: the cell its participant has now is nothing to it (#792).
#[test]
fn checks_ask_the_same_build_whatever_cell_the_participant_has() {
    let build = |cell: &str, passes: u64, auto: bool| json!({"cell":cell,"file":"Sky","engine":"toy","passes":passes,"passChoices":[3],"auto":auto});
    for (passes, former, a, b, asked) in [
        (0, "a", build("a", 3, true), build("b", 0, true), "b"),
        (3, "gone", build("a", 0, true), build("b", 3, true), "b"),
        (3, "a", build("a", 0, true), build("b", 3, true), "b"),
        // The one that runs so is in no group: the other one is started with that number.
        (3, "b", build("a", 0, true), build("b", 3, false), "a"),
    ] {
        let builds = json!({"a":a,"b":b});
        let people = Book::people(&json!({"participants":{"p":build(former, passes, false)}}), &builds);
        assert_eq!(Plan::offer(&people["p"], &builds, &|_, _| true)["cell"], asked, "{passes} passes, tested in {former}");
    }
}

/// What the page is told of a check of two models (#784): `p` answered one task in 12 s, nobody timed `q`.
struct TwoModels {
    _folder: crate::tests::TestFolder,
    app: std::sync::Arc<App>,
}

impl TwoModels {
    fn new(name: &str) -> Self {
        let folder = crate::tests::TestFolder::new(name);
        let app = crate::tests::TestApp::over(&folder.path, &[]);
        Self { _folder: folder, app }
    }

    fn told(&self, run: Value) -> Value {
        self.page(&Self::book(run))
    }

    /// The tasks `a` and `b` are of one category, `c` and `d` of another.
    fn book(run: Value) -> Value {
        let mut book = Book::initial();
        for (id, nomination) in [("a", "count"), ("b", "count"), ("c", "code"), ("d", "code")] {
            book["tasks"][id] = json!({"id": id, "nomination": nomination, "text": "Solve", "answer": "1"});
        }
        book["results"]["p"] = json!({"a": {"mark": "yes", "seconds": 12}});
        book["check"] = run;
        book
    }

    fn page(&self, book: &Value) -> Value {
        let build = |cell: &str, id: &str, file: &str| json!({"cell": cell, "id": id, "file": file, "engine": "one", "auto": true, "passes": 0});
        let builds = json!({"x": build("x", "p", "Blue"), "y": build("y", "q", "Red")});
        Checks::page(&self.app, book, book, &builds)
    }

    fn run(state: &str, queue: &Value, done: u64, skipped: u64) -> Value {
        json!({"state": state, "queue": queue, "total": queue.as_array().map(Vec::len), "done": done, "skipped": skipped})
    }
}

#[test]
fn checks_tell_who_is_left_and_how_long_by_the_queue_itself() {
    let two = TwoModels::new("check-left");
    let queue = json!([["p", "b", "x"], ["p", "c", "x"], ["p", "d", "x"], ["q", "a", "y"], ["q", "c", "y"]]);
    let left = |state, done, skipped| two.told(TwoModels::run(state, &queue, done, skipped))["left"].clone();
    // An answer of `p` takes its 12 s and the pause after it, a task of `q` 45 s with its pause.
    let (p, q) = (12 + Checks::PAUSE.as_secs(), 45);
    for (state, done, skipped, people, seconds) in [
        ("running", 0, 0, 2, 3 * p + 2 * q),
        ("running", 1, 0, 2, 2 * p + 2 * q),
        // The rest of `p` was passed over.
        ("running", 1, 2, 1, 2 * q),
        ("running", 3, 1, 1, q),
        ("running", 4, 1, 0, 0),
        ("scheduled", 0, 0, 2, 3 * p + 2 * q),
    ] {
        assert_eq!(left(state, done, skipped), json!({"people": people, "seconds": seconds}), "{state} {done}+{skipped}");
    }
    for state in ["idle", "stopping", "stopped", "restarted", "done", "failed"] {
        assert_eq!(left(state, 1, 0), Value::Null, "{state}");
    }
    let gone = json!([["r", "a", "z"], ["q", "a", "y"]]);
    let left = two.told(TwoModels::run("running", &gone, 0, 0))["left"].clone();
    assert_eq!(left, json!({"people": 1, "seconds": q}), "a participant with no build is to be passed over");
}

/// The bar of a check to come tells what the nightly line beside it tells (#784): whoever was hidden since is to be passed over, and so is a task that was taken off. The one at work is
/// counted while it has a task left.
#[test]
fn checks_leave_out_what_is_to_be_passed_over() {
    let two = TwoModels::new("check-away");
    let queue = json!([["p", "b", "x"], ["q", "a", "y"], ["q", "b", "y"], ["q", "c", "y"], ["q", "d", "y"], ["q", "e", "y"]]);
    let p = 12 + Checks::PAUSE.as_secs();
    for (state, done, hidden, removed, people, seconds) in [
        ("scheduled", 0, "", "", 2, p + 5 * 45),
        ("scheduled", 0, "q", "", 1, p),
        ("scheduled", 0, "p q", "", 0, 0),
        ("running", 1, "q", "", 0, 0),
        ("running", 2, "q", "", 1, 0),
        ("scheduled", 0, "", "c d e", 2, p + 2 * 45),
        ("scheduled", 0, "", "b", 1, 4 * 45),
        ("running", 2, "", "c d", 1, 2 * 45),
        ("running", 2, "", "b c d e", 0, 0),
    ] {
        let mut book = TwoModels::book(TwoModels::run(state, &queue, done, 0));
        book["tasks"]["e"] = json!({"id": "e", "nomination": "code", "text": "Solve", "answer": "1"});
        for id in hidden.split_whitespace() {
            book["participants"][id] = json!({"id": id, "hidden": true});
        }
        for task in removed.split_whitespace() {
            book["tasks"][task]["removed"] = json!(true);
        }
        let left = two.page(&book)["left"].clone();
        assert_eq!(
            left,
            json!({"people": people, "seconds": seconds}),
            "{state} {done}, hidden «{hidden}», taken off «{removed}»"
        );
    }
}

#[test]
fn checks_tell_the_night_by_what_nobody_asked_yet() {
    let two = TwoModels::new("check-due");
    // `p` has an answer to one task of the four.
    let due = json!({"people": 2, "seconds": 3 * 15 + 4 * 45});
    let idle = two.told(json!({"enabled": true}));
    assert_eq!((&idle["due"], &idle["left"], &idle["newCount"]), (&due, &Value::Null, &json!(7)));
    // A nightly run that broke off in the morning keeps no queue: the next night asks what is new then.
    let broken = two.told(json!({"state": "scheduled", "daily": true, "queue": null, "total": 9, "done": 2, "skipped": 0}));
    assert_eq!((&broken["left"], &broken["step"]), (&due, &Value::Null));
}

#[test]
fn checks_number_a_task_within_its_category() {
    let two = TwoModels::new("check-step");
    // The queue of a night goes by the tasks, and may leave a category and come back to it.
    let queue = json!([["p", "b", "x"], ["p", "c", "x"], ["p", "d", "x"], ["q", "a", "y"], ["q", "c", "y"], ["q", "b", "y"]]);
    for (done, skipped, nomination, at, of) in [
        (0, 0, "count", 1, 1),
        (1, 0, "code", 1, 2),
        (2, 0, "code", 2, 2),
        (3, 0, "count", 1, 2),
        (4, 0, "code", 1, 1),
        (5, 0, "count", 2, 2),
        // What was passed over is behind as an answer is.
        (1, 1, "code", 2, 2),
        (1, 2, "count", 1, 2),
        (2, 3, "count", 2, 2),
    ] {
        let told = two.told(TwoModels::run("running", &queue, done, skipped));
        let expected = (&json!(nomination), &json!({"at": at, "of": of}));
        assert_eq!((&told["nomination"], &told["step"]), expected, "after {done}+{skipped}");
    }
    assert_eq!(two.told(TwoModels::run("done", &Value::Null, 6, 0))["step"], Value::Null);
}

/// A window stands open for a while, and whoever it offered may be asked no more. It is told why, by the very words the page has over such a participant (#787).
#[test]
fn a_check_is_refused_by_the_word_the_page_has_for_it() {
    const PAGE: &str = include_str!("../../../../../../static/js/nomination-check.js");
    let book = TwoModels::book(json!({}));
    let mut plan = Plan::of(&book, &book, &json!({}), &[], None, &|_, _| true);
    let mut refused = |offer: Value| {
        plan.offers["q"] = offer;
        plan.offers["p"] = json!({"cell": "x"});
        let refused = plan.selected(&book, &json!({"participants": ["p", "q"], "task": "a"})).expect_err("nobody to ask");
        (refused.status, refused.said.map(|said| said.key))
    };
    for (reason, key) in [
        ("off", "nomGroupOff"),
        ("group", "nomNoGroup"),
        ("variant", "nomNoVariant"),
        ("logFile", "nomOwnLog"),
        ("quietScout", "nomQuietScout"),
    ] {
        assert!(PAGE.contains(&format!("{reason}:\"{key}\"")), "the page says {reason} by other words");
        assert_eq!(refused(json!({"cell": "y", "reason": reason})), (409, Some(key)), "{reason}");
    }
    // Nobody marked it, and its build left the group: no row of it is on the page any more.
    assert_eq!(refused(Value::Null), (409, Some("nomNoGroup")));
}
