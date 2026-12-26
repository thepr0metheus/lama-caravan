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
