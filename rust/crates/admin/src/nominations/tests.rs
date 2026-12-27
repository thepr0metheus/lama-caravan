use super::*;
use serde_json::json;

#[test]
fn new_questions_wait_and_eighty_percent_rounds_up() {
    let mut book = Book::initial();
    assert_eq!(Book::rows(&book["nominations"]).count(), 12);
    for n in 1..=12 {
        let id = n.to_string();
        book["tasks"][&id] = json!({"id":id,"nomination":"code"});
        if n <= 11 {
            book["results"]["p"][&id] = json!({"mark":if n<=8 {"yes"} else {"no"},"seconds":2.0});
        }
    }
    let people = json!({"p":{"id":"p"}});
    let page = Scores::of(&book, &people).page();
    for id in ["all", "code"] {
        let row = &page[id];
        assert_eq!(row["total"], 11);
        assert_eq!(row["fresh"], 1);
        assert_eq!(row["need"], 9);
        assert_eq!(row["scores"][0]["state"], "no");
        assert_eq!(row["scores"][0]["seconds"], 2.0);
    }
    book["tasks"]["11"]["removed"] = json!(true);
    assert_eq!(Scores::of(&book, &people).page()["all"]["passed"], 1);
}

#[test]
fn pairs_compare_only_questions_both_were_asked() {
    let mut book = Book::initial();
    book["tasks"] = json!({"a":{"id":"a","nomination":"code"},"b":{"id":"b","nomination":"code"}});
    book["results"] = json!({"p":{"a":{"mark":"no"},"b":{"mark":"yes"}},"q":{"a":{"mark":"yes","version":"old"}}});
    let people = json!({"p":{"id":"p","passes":0},"q":{"id":"q","passes":2,"version":"new"}});
    let row = Scores::of(&book, &people).page()["code"].clone();
    assert_eq!(row["pairs"][0]["delta"], 1);
    assert_eq!(row["pairs"][0]["repeated"], "q");
    assert_eq!(row["pairs"][0]["common"], 1);
    assert_eq!(row["scores"][1]["state"], "part");
    assert_eq!(row["scores"][1]["stale"], true);
}

#[test]
fn the_book_survives_a_restart_and_refuses_a_broken_file() -> Result<(), Box<dyn std::error::Error>> {
    let dir = crate::tests::TestFolder::new("nominations-book");
    let path = dir.path.join("nominations.json");
    let clock = crate::tests::HandClock::at(100);
    let open = || Store::independent(path.clone(), clock.as_ref());
    Book::edit(&open(), |book| {
        book["revision"] = json!(3);
        Ok(Value::Null)
    })
    .map_err(|e| e.message)?;
    assert_eq!(Book::read(&open()).map_err(|e| e.message)?["revision"], 3);
    for broken in ["{}", "{", "{\"wrong\":true}"] {
        std::fs::write(&path, broken)?;
        let store = open();
        assert_eq!(Book::edit(&store, |_| Ok(Value::Null)).unwrap_err().status, 503);
        assert_eq!(std::fs::read_to_string(&path)?, broken);
    }
    Ok(())
}
#[test]
fn one_batch_one_revision_one_undo_and_no_generated_text() -> Result<(), AppError> {
    let mut b = Book::initial();
    let builds = json!({"a":{"id":"p","file":"fiction/blue","engine":"toy","passes":0,"version":"2","auto":true}});
    let change = |b: &mut Value, op, body: Value| Change::apply(b, &builds, op, &body, Author::Operator("tester"), 123);
    let tasks = json!({"revision":0,"nomination":"code","add":[{"text":"One?"},{"text":"Two?"}]});
    let mut bad = tasks.clone();
    bad["add"][1]["text"] = json!("");
    assert_eq!(change(&mut b, "tasks", bad).unwrap_err().answer()["params"]["index"], "2");
    let added = change(&mut b, "tasks", tasks.clone())?;
    assert_eq!(change(&mut b, "tasks", tasks).unwrap_err().status, 409);
    let task = &added["ids"][0];
    let mut results = json!({"revision":1,"participant":"p","results":[{"task":task,"mark":"yes","seconds":1}]});
    results["results"][0]["answer"] = json!("fictional rejected text");
    assert_eq!(change(&mut b, "results", results.clone()).unwrap_err().status, 400);
    assert!(!b.to_string().contains("fictional rejected text"));
    change(&mut b, "results", json!({"revision":1,"participant":"p","results":[{"task":task,"mark":"yes","seconds":1}]}))?;
    assert_eq!(b["results"]["p"][task.as_str().ok_or_else(Book::unavailable)?]["version"], "2");
    assert_eq!(change(&mut b, "undo", json!({"revision":2,"change":1})).unwrap_err().status, 409);
    change(&mut b, "tasks", json!({"revision":2,"nomination":"code","remove":[task],"add":[{"text":"Three?"}]}))?;
    change(&mut b, "undo", json!({"revision":3,"change":3}))?;
    assert_eq!(Book::rows(&b["tasks"]).count(), 2);
    assert_eq!(Scores::of(&b, &Book::people(&b, &builds)).page()["all"]["passed"], 1);
    change(&mut b, "tasks", json!({"revision":4,"nomination":"code","remove":[task]}))?;
    change(&mut b, "delete", json!({"revision":5,"task":task}))?;
    assert!(!b.to_string().contains("One?"));
    assert!(change(&mut b, "undo", json!({"revision":6,"change":5})).is_err());
    Ok(())
}

/// A model is asked again at the very moment the names are opened. Its new answer has a mark of its own, and no score of the former text is put beside it.
#[test]
fn a_score_is_not_put_beside_an_answer_that_came_meanwhile() -> Result<(), AppError> {
    let mut b = Book::initial();
    let mark = |seconds: u64| json!({"mark":"pending","seconds":seconds,"version":"7"});
    b["tasks"]["t1-1"] = json!({"id":"t1-1","nomination":"code","rule":"It is whole."});
    b["results"] = json!({"p":{"t1-1":mark(3)},"q":{"t1-1":mark(4)}});
    let line = json!({"agent":"Ada","model":"Star 6","score":8,"round":1});
    let scored = |person: &str| judging::Scored {
        person: person.to_owned(),
        task: "t1-1".to_owned(),
        mark: mark(3),
        said: vec![line.clone()],
    };
    let answers = vec![scored("p"), scored("q")];
    let judged =
        judging::Judged { nomination: "code".to_owned(), round: 1, anew: false, tasks: vec!["t1-1".to_owned()], answers };
    Change::judged(&mut b, &judged, Author::Operator("tester"), 5)?;
    assert_eq!(b["results"]["p"]["t1-1"]["said"], json!([line]));
    assert_eq!(b["results"]["q"]["t1-1"], mark(4), "the mark of 4 s is not the one that was read");
    Ok(())
}

/// A round takes from an answer only what was said before it: all of it where everything is judged anew, and otherwise what its own judges had said. Of its own
/// scores it takes none, and none of a later round, however many windows open it and however late.
#[test]
fn a_round_takes_only_what_was_said_before_it() -> Result<(), AppError> {
    let line = |agent: &str, score: u64, round: u64| json!({"agent":agent,"model":"Star 6","score":score,"round":round});
    let mark = |said: &Value| json!({"mark":"pending","seconds":3,"version":"7","said":said});
    let (old, own, later) = ([line("Ada", 8, 1), line("Ben", 3, 1)], line("Ada", 4, 2), line("Cyd", 5, 3));
    for (what, anew, held, left) in [
        ("one more judge", false, json!(old), json!([old[1], own])),
        ("everything anew", true, json!(old), json!([own])),
        ("opened by two windows", true, json!([own]), json!([own])),
        ("opened after the next round", true, json!([later]), json!([later])),
    ] {
        let mut b = Book::initial();
        b["tasks"]["t1-1"] = json!({"id":"t1-1","nomination":"code","rule":"It is whole."});
        b["results"] = json!({"p":{"t1-1":mark(&held)}});
        // What the window read before the password was counted.
        let read = mark(&json!(old));
        let scored = judging::Scored { person: "p".to_owned(), task: "t1-1".to_owned(), mark: read, said: vec![own.clone()] };
        let judged = judging::Judged {
            nomination: "code".to_owned(),
            round: 2,
            anew,
            tasks: vec!["t1-1".to_owned()],
            answers: vec![scored],
        };
        Change::judged(&mut b, &judged, Author::Operator("tester"), 5)?;
        assert_eq!(b["results"]["p"]["t1-1"]["said"], left, "{what}");
    }
    Ok(())
}

/// The answers' file lets a text go by this list alone. A task that can come back is not on it, and nobody is told it but the disk.
#[test]
fn the_book_names_the_tasks_it_deleted_for_good() -> Result<(), AppError> {
    let mut b = Book::initial();
    let change = |b: &mut Value, op, mut body: Value| {
        body["revision"] = b["revision"].clone();
        Change::apply(b, &json!({}), op, &body, Author::Operator("tester"), 123)
    };
    let ids = ["t1-1", "t2-1", "t3-1"];
    for text in ["One?", "Two?", "Three?"] {
        change(&mut b, "tasks", json!({"nomination":"code","add":[{"text":text}]}))?;
    }
    change(&mut b, "undo", json!({"change":3}))?;
    change(&mut b, "tasks", json!({"nomination":"code","remove":[ids[0], ids[1]]}))?;
    assert!(Book::erased(&b).is_empty(), "one put away and one whose adding was undone");
    change(&mut b, "delete", json!({"task":ids[0]}))?;
    assert_eq!(Book::erased(&b), ["t1-1@123".to_owned()].into(), "the number and its time: another book has the same numbers");
    let said = change(&mut b, "delete", json!({"nomination":"code"}))?;
    assert_eq!(said["change"]["removed"], 1);
    let all = ids.map(|id| format!("{id}@123")).into();
    assert_eq!(Book::erased(&b), all, "with their nomination: the undone one, and the one deleted before");
    for told in [said, Book::page(&b, &json!({}), false)["changes"].clone()] {
        assert!(!told.to_string().contains(ids[1]), "{told}");
    }
    Ok(())
}

#[test]
fn undoing_the_first_marks_restores_an_empty_results_map() -> Result<(), AppError> {
    let mut book = Book::initial();
    let builds = json!({"a":{"id":"p","file":"Blue/default/x","engine":"toy","passes":0,"auto":true}});
    book["tasks"]["t"] = json!({"id":"t","nomination":"code"});
    let who = Author::Operator("tester");
    Change::apply(
        &mut book,
        &builds,
        "results",
        &json!({"revision":0,"participant":"p","results":[{"task":"t","mark":"no"}]}),
        who,
        10,
    )?;
    Change::apply(&mut book, &builds, "undo", &json!({"revision":1,"change":1}), Author::Operator("tester"), 11)?;
    assert_eq!(book["results"], json!({}));
    assert_eq!(book["participants"], json!({}));
    Ok(())
}

#[test]
fn manual_builtin_participant_replaces_automatic_even_when_hidden() -> Result<(), AppError> {
    let mut book = Book::initial();
    let mut builds = json!({});
    for (cell, file, passes, built) in
        [("a", "Sky-Loop4/blue", None, true), ("b", "Lake/green", Some(0), false), ("c", "Sea-VarLoop/red", Some(3), false)]
    {
        let mut build =
            json!({"file":file,"engine":"toy","thinking":null,"cell":cell,"passes":passes,"builtIn":built,"auto":true});
        build["id"] = Builds::key(&build);
        builds[cell] = build;
    }
    let add = |book: &mut Value, body: Value| Change::apply(book, &builds, "participants", &body, Author::Operator("tester"), 10);
    let first = add(&mut book, json!({"revision":0,"cell":"a","passes":2,"builtIn":true}))?;
    add(&mut book, json!({"revision":1,"cell":"b","passes":3,"builtIn":true}))?;
    let people = Book::people(&book, &builds);
    assert_eq!(Book::rows(&people).count(), 3);
    assert_eq!(Book::rows(&people).filter(|p| p["builtIn"] == true).count(), 2);
    add(&mut book, json!({"revision":2,"participant":first["participant"],"hidden":true}))?;
    assert_eq!(Book::rows(&Book::people(&book, &builds)).filter(|p| p["hidden"] != true).count(), 2);
    add(&mut book, json!({"revision":3,"cell":"c","passes":0}))?;
    let people = Book::people(&book, &builds);
    assert_eq!(Book::rows(&people).count(), 4);
    assert_eq!(Book::rows(&people).filter(|p| p["cell"] == "c").count(), 2);
    Ok(())
}

#[test]
fn variant_keeps_its_build_and_only_pairs_matching_reasoning() -> Result<(), rules::AppError> {
    let mut book = Book::initial();
    let mut builds =
        json!({"a":{"file":"toy","engine":"blue","cell":"a","thinking":true,"passes":0,"passChoices":[2],"auto":true}});
    builds["a"]["id"] = Builds::key(&builds["a"]);
    for (revision, reasoning, passes) in
        [(0, json!(null), 0), (1, json!("long"), 2), (2, json!("short"), 0), (3, json!("long"), 0)]
    {
        let b = json!({"revision":revision,"cell":"a","passes":passes,"reasoning":reasoning});
        let reply = Change::apply(&mut book, &builds, "participants", &b, Author::Operator("tester"), 10)?;
        if revision == 0 {
            assert_eq!(reply["participant"], builds["a"]["id"]);
        }
    }
    let page = Book::page(&book, &builds, false);
    assert_eq!(Book::rows(&page["participants"]).count(), 4);
    assert!(Book::rows(&page["participants"]).all(|p| p["buildGone"] == false && p["thinking"] == true));
    let pairs = &page["scores"]["all"]["pairs"];
    assert_eq!(pairs.as_array().map(Vec::len), Some(1));
    let plain = pairs[0]["plain"].as_str().ok_or_else(Book::unavailable)?;
    assert_eq!(page["participants"][plain]["reasoning"], "long");
    Ok(())
}

#[test]
fn agent_brief_uses_visible_words_and_creates_or_replaces() -> Result<(), AppError> {
    let mut book = Book::initial();
    book["tasks"]["t1"] = json!({"id":"t1","nomination":"code"});
    let words = json!({"name":"Green","meaning":"Check leaves","count":1});
    let new = Book::brief(&book, &words, "http://local")?;
    let text = new["text"].as_str().ok_or_else(Book::unavailable)?;
    assert!(text.contains("/api/agent/nominations/save") && text.contains("Check leaves"));
    assert!(!text.contains("The person's wish:"));
    let mut old = words;
    old["wish"] = json!("Make it harder");
    old["nomination"] = json!("code");
    old["replace"] = json!(["t1"]);
    let replace = Book::brief(&book, &old, "http://local")?;
    let text = replace["text"].as_str().ok_or_else(Book::unavailable)?;
    assert!(text.contains("The person's wish: Make it harder"));
    assert!(text.contains("Green") && text.contains("Check leaves") && text.contains("\"replace\"") && text.contains("\"t1\""));
    old["nomination"] = json!("logic");
    assert!(Book::brief(&book, &old, "http://local").is_err());
    Ok(())
}

#[test]
fn agent_gets_an_english_name_and_meaning_unless_renamed() {
    let mut book = Book::initial();
    book["nominations"]["count"]["name"] = json!("Yellow");
    let data = Book::page(&book, &json!({}), true);
    assert_eq!(data["nominations"]["count"]["name"], "Yellow");
    assert_eq!(data["nominations"]["code"]["name"], "Code");
    assert!(Book::rows(&data["nominations"]).all(|n| n["meaning"].is_string()));
    assert!(Book::page(&book, &json!({}), false)["nominations"]["code"]["name"].is_null());
}

/// Judges score by a rule and the caravan compares with the right answer, so a task has the one its category is checked by and never both. An agent brings
/// answers spoiled on purpose as well: without them nobody sees which judge sleeps.
#[test]
fn a_task_has_what_its_category_is_checked_by() -> Result<(), AppError> {
    let mut book = Book::initial();
    let agent = Author::Agent { id: "a1", name: "Scribe" };
    let send = |book: &mut Value, op: &str, mut body: Value, who: Author<'_>| {
        body["revision"] = book["revision"].clone();
        Change::apply(book, &json!({}), op, &body, who, 10)
    };
    for wrong in [json!("people"), json!(null), json!(true)] {
        let refused = send(&mut book, "save", json!({"id": "code", "check": wrong}), Author::Operator("tester")).unwrap_err();
        assert_eq!(refused.answer()["params"]["field"], "check", "{wrong}");
    }
    let refused = send(&mut book, "save", json!({"id": "all", "check": "judges"}), Author::Operator("tester")).unwrap_err();
    assert_eq!(refused.answer()["params"]["field"], "check", "the overall row has no tasks of its own");
    send(&mut book, "save", json!({"id": "text", "name": "Texts", "check": "judges"}), Author::Operator("tester")).unwrap_err();
    let made = send(&mut book, "save", json!({"name": "Texts", "check": "judges"}), agent)?;
    let judged = made["change"]["categories"][0].as_str().unwrap_or_default().to_string();
    assert_eq!(book["nominations"][&judged]["check"], "judges");
    let cases = [
        ("code", json!({"answer": "7"}), None, None),
        ("code", json!({}), None, None),
        ("code", json!({"rule": "10: short"}), Some("rule"), Some("rule")),
        ("code", json!({"spoiled": ["box"]}), Some("spoiled"), Some("spoiled")),
        (&judged, json!({"rule": "10: short", "spoiled": ["box"]}), None, None),
        (&judged, json!({"rule": "10: short"}), None, Some("spoiled")),
        (&judged, json!({"spoiled": ["box"]}), Some("rule"), Some("rule")),
        (&judged, json!({"answer": "7"}), Some("answer"), Some("answer")),
        (&judged, json!({"rule": "10: short", "answer": "7"}), Some("answer"), Some("answer")),
        (&judged, json!({"rule": "а".repeat(2_001)}), Some("rule"), Some("rule")),
    ];
    for (nomination, mut task, person, scribe) in cases {
        task["text"] = json!("Say it.");
        for (who, wrong) in [(Author::Operator("tester"), person), (agent, scribe)] {
            let sent = send(&mut book, "tasks", json!({"nomination": nomination, "add": [task]}), who);
            assert_eq!(sent.is_err(), wrong.is_some(), "{task} of {who:?}");
            if let Err(refused) = sent {
                assert!(refused.message.contains(wrong.unwrap_or("?")), "{} says nothing of {wrong:?}", refused.message);
            }
        }
    }
    Ok(())
}

/// What waits for judges is neither solved nor failed, and compares with nothing. A person may still say that a model was silent or was not asked.
#[test]
fn an_answer_that_waits_is_neither_solved_nor_failed() -> Result<(), AppError> {
    let mut book = Book::initial();
    let builds = json!({"a": {"id": "p", "file": "Blue/default/x", "engine": "toy", "passes": 0, "auto": true},
                        "b": {"id": "q", "file": "Blue/default/x", "engine": "toy", "passes": 2, "auto": true}});
    book["tasks"] = json!({"t1": {"id": "t1", "nomination": "code", "rule": "10: short", "spoiled": ["box"]},
                           "t2": {"id": "t2", "nomination": "code", "rule": "10: long"}});
    book["results"] = json!({"p": {"t1": {"mark": "pending", "seconds": 3}}, "q": {"t1": {"mark": "yes"}}});
    let page = Book::page(&book, &builds, false);
    let row = &page["scores"]["code"];
    let of = |id: &str| row["scores"].as_array().into_iter().flatten().find(|score| score["participant"] == id).cloned();
    let waits = of("p").ok_or_else(Book::unavailable)?;
    assert_eq!(waits["state"], "wait");
    assert_eq!((&waits["asked"], &waits["waiting"], &waits["solved"]), (&json!(0), &json!(1), &json!(0)));
    assert_eq!(waits["seconds"], Value::Null, "its time is told when its mark is");
    assert_eq!((&row["total"], &row["fresh"], &row["tried"], &row["best"]), (&json!(1), &json!(1), &json!(1), &json!("q")));
    assert_eq!(row["pairs"][0]["common"], 0);
    let task = &page["tasks"]["t1"];
    assert_eq!(
        (&task["asked"], &task["waiting"], &task["solved"], &task["fresh"]),
        (&json!(1), &json!(1), &json!(1), &json!(false))
    );
    for agent in [true, false] {
        let told = Book::page(&book, &builds, agent).to_string();
        assert!(!told.contains("spoiled") && !told.contains("box"), "that a task has spoiled answers is nobody's to read here");
    }
    let mark = |book: &mut Value, mark: &str| {
        let body = json!({"revision": book["revision"], "participant": "p", "results": [{"task": "t1", "mark": mark}]});
        Change::apply(book, &builds, "results", &body, Author::Operator("tester"), 10)
    };
    for by_hand in ["yes", "no"] {
        let refused = mark(&mut book, by_hand).unwrap_err();
        assert!(refused.message.contains("judges mark the answers to this task"), "{}", refused.message);
    }
    assert_eq!(mark(&mut book, "pending").unwrap_err().answer()["error"].as_str().map(|said| said.contains("mark")), Some(true));
    mark(&mut book, "timeout")?;
    assert_eq!(
        Book::page(&book, &builds, false)["scores"]["code"]["scores"][1]["state"],
        "no",
        "a silent model answered nothing"
    );
    Ok(())
}

/// The text for the agent asks for what the category is checked by, and only there for spoiled answers.
#[test]
fn an_agent_is_asked_for_rules_where_judges_check() -> Result<(), AppError> {
    let mut book = Book::initial();
    book["nominations"]["logic"]["check"] = json!("judges");
    let brief = |b: Value| -> Result<String, AppError> {
        // absent-ok: a text that is no text fails the asserts under it.
        Ok(Book::brief(&book, &b, "http://local")?["text"].as_str().unwrap_or_default().to_string())
    };
    for judged in [json!({"nomination": "logic", "count": 2}), json!({"name": "Texts", "check": "judges", "count": 2})] {
        let text = brief(judged)?;
        for word in [
            "\"rule\"",
            "\"spoiled\":[{\"text\":",
            "\"what\":",
            "from 0 to 10",
            "from 1 to 5",
            "tell nobody about them",
            "in the language of the task",
        ] {
            assert!(text.contains(word), "{word} is missing: {text}");
        }
        assert!(!text.contains("\"answer\"") && !text.contains("write questions and reference answers"), "{text}");
    }
    assert!(brief(json!({"name": "Texts", "check": "judges", "count": 2}))?.contains("\"check\":\"judges\""));
    for compared in [json!({"nomination": "code", "count": 2}), json!({"name": "Sums", "check": "answer", "count": 2})] {
        let text = brief(compared)?;
        assert!(
            text.contains("\"answer\"") && !text.contains("spoiled") && !text.contains("\"rule\"") && !text.contains("\"what\""),
            "{text}"
        );
    }
    assert!(brief(json!({"name": "Texts", "check": "people", "count": 2})).is_err());
    Ok(())
}

#[test]
fn checks_read_the_answer_line_like_the_original_checks() {
    use super::checks::Reply;
    for (text, key, mark) in [
        ("work\n**ANSWER: 7**\n", "7", "yes"),
        ("ANSWER: -48 minutes", "-48", "yes"),
        ("ANSWER: 6ц", "6", "yes"),
        ("ANSWER: 2,035,801", "2035801", "yes"),
        ("ANSWER: (38, 'question')", "38 question", "yes"),
        ("ANSWER: [4, 19]", "4 19", "yes"),
        ("final answer : Blue  SKY.", "blue sky", "yes"),
        (r"ANSWER: $\boxed{41}$", "41", "yes"),
        (r"ANSWER: \text{GOOD}", "`<good>`", "yes"),
        ("ANSWER: TFTF", "TLTL", "yes"),
        ("ANSWER: 8\nANSWER: 7\nmore", "7", "yes"),
        ("ANSWER: 7\nANSWER: 2", "7", "no"),
        ("ANSWER: 7.1", "7", "no"),
        ("ANSWER: 42 apples", "43", "no"),
        ("ANSWER: off", "oll", "no"),
        ("ANSWER: 1,23", "123", "no"),
        ("ANSWER:   ", "7", "format"),
        ("**ANSWER:**", "7", "format"),
        ("7", "7", "format"),
        // A sign is a part of the answer (#793), and markup is what stands around it.
        ("ANSWER: >5", "5", "no"),
        ("ANSWER: x>5", "x<5", "no"),
        ("ANSWER: 2*3", "23", "no"),
        ("ANSWER: x > 5", "x>5", "yes"),
        ("ANSWER: <", "<", "yes"),
        ("ANSWER: <", ">", "no"),
        ("ANSWER: *", "*", "yes"),
        ("**ANSWER: ***", "*", "yes"),
        ("ANSWER: `*`.", "*", "yes"),
        ("ANSWER: `$`", "$", "yes"),
        ("ANSWER: (", ",", "no"),
        ("ANSWER: <5>", "5", "yes"),
        ("ANSWER: **7** *apples*", "7", "yes"),
        ("**ANSWER:** **7**.", "7", "yes"),
        ("**ANSWER: 7**.", "7", "yes"),
        ("ANSWER: <value>", "5", "format"),
        ("ANSWER: **", "5", "format"),
        // Bold type that began before the word, or that nobody closed, leaves its signs at an edge of the value. The right answer that has them is met first.
        ("**Result: ANSWER: 7**", "7", "yes"),
        ("**Итог: ANSWER: 7**", "7", "yes"),
        ("**✅ ANSWER: 7**", "7", "yes"),
        ("**[ANSWER: 7]**", "7", "yes"),
        ("**`ANSWER: 7`**", "7", "yes"),
        ("**\"ANSWER: 7\"**", "7", "yes"),
        ("**This is my ANSWER: 7**", "7", "yes"),
        ("**Correct ANSWER:** 7", "7", "yes"),
        ("**Result: ANSWER: 7.**", "7", "yes"),
        ("_Result: ANSWER: 7_", "7", "yes"),
        ("** ANSWER: 7 **", "7", "yes"),
        ("**ANSWER:** 7 **", "7", "yes"),
        ("**ANSWER: **7****", "7", "yes"),
        ("***ANSWER:** 7*", "7", "yes"),
        ("ANSWER: ** 7 **", "7", "yes"),
        ("ANSWER: **7", "7", "yes"),
        ("ANSWER: 7**", "7", "yes"),
        ("**Result: ANSWER: >7**", "7", "no"),
        ("**Result: ANSWER: <value>**", "7", "format"),
        ("ANSWER: **kwargs", "**kwargs", "yes"),
        ("**ANSWER: **kwargs**", "**kwargs", "yes"),
        ("**Result: ANSWER: **kwargs**", "**kwargs", "yes"),
        ("ANSWER: kwargs", "**kwargs", "no"),
        ("*ANSWER:* a*", "a*", "yes"),
        ("ANSWER: __init__", "init", "no"),
        // A word after a number is a unit, unless it makes another number of it (#793).
        ("ANSWER: 5 км", "5", "yes"),
        ("ANSWER: 5km", "5", "yes"),
        ("ANSWER: 300 K", "300", "yes"),
        ("ANSWER: 5k", "5", "no"),
        ("ANSWER: 300K", "300", "yes"),
        ("ANSWER: 64B", "64", "yes"),
        ("ANSWER: 3T", "3", "yes"),
        ("ANSWER: 5M", "5", "yes"),
        ("ANSWER: 5 million", "5", "no"),
        ("ANSWER: 5 тыс.", "5", "no"),
        ("ANSWER: 5万", "5", "no"),
        ("ANSWER: 5 Million", "5 million", "yes"),
        // `F` stands for a lie in a row of them, and as one letter it is a choice of its own (#793).
        ("ANSWER: F", "L", "no"),
        ("ANSWER: F", "F", "yes"),
        ("ANSWER: FT", "LT", "yes"),
        // Brackets and commas may be left out on either side, and are not another kind of brackets (#793).
        ("ANSWER: 1, 2", "(1, 2)", "yes"),
        ("ANSWER: 1 2", "[1,2]", "yes"),
        ("ANSWER: (1,2)", "(1, 2)", "yes"),
        ("ANSWER: 2, 1", "(1, 2)", "no"),
        ("ANSWER: [1, 2]", "(1, 2)", "no"),
        // A thought is no answer, and a reply that was cut off has none (#793).
        ("Is it so? The answer: 7 fits.\nNow the second condi", "7", "format"),
        ("answer: 7\nBut the second condi", "7", "format"),
        ("Maybe answer: 7", "7", "format"),
        ("<think>\nANSWER: 7\nNow the second condi", "7", "format"),
        ("[THINK]ANSWER: 7", "7", "format"),
        ("ANSWER: 8\n</think>\nANSWER: 7", "7", "yes"),
        ("work\n**Final answer: 7**", "7", "yes"),
        ("work\nFinal answer:\n7", "7", "yes"),
        ("So the ANSWER: 7", "7", "yes"),
        // The word in capitals is the line that was asked for, whatever stands under it, and at the very end also in thoughts that nobody closed.
        ("FINAL ANSWER: 7\n\nI checked it twice.", "7", "yes"),
        ("**My final ANSWER: 7**\n\nI checked it twice.", "7", "yes"),
        ("FINAL_ANSWER: 7", "7", "yes"),
        ("<think>\nlong\nANSWER: 7", "7", "yes"),
        ("ANSWER: 8\n<think>\nNo.\nANSWER: 7\n", "7", "yes"),
        ("The tag <think> opens it.\nANSWER: 7", "7", "yes"),
        ("<think>\nso the answer: 7", "7", "format"),
        ("<think>\nANSWER: 7</think>", "7", "format"),
        // The same answer in other print: the stars closed before the colon, a wide colon, the brackets of a formula, the minus and the quotation marks of a book, a space before `%`.
        ("**ANSWER**: 7", "7", "yes"),
        ("work\n**ANSWER**: **7**\nmore", "7", "yes"),
        ("**ANSWER**: **kwargs", "**kwargs", "yes"),
        ("**Final Answer**: 7", "7", "yes"),
        ("ANSWER：7", "7", "yes"),
        ("**ANSWER：** 7", "7", "yes"),
        (r"ANSWER: \(7\)", "7", "yes"),
        (r"**ANSWER: \( 7 \)**", "7", "yes"),
        (r"ANSWER: \[\boxed{7}\]", "7", "yes"),
        (r"ANSWER: \(\d+\)", r"\(\d+\)", "yes"),
        (r"ANSWER: (\d+)", r"\(\d+\)", "no"),
        (r"ANSWER: \d+", r"\(\d+\)", "no"),
        ("ANSWER: −3", "-3", "yes"),
        ("ANSWER: −3 °", "3", "no"),
        ("ANSWER: 3", "-3", "no"),
        ("ANSWER: 50 %", "50%", "yes"),
        ("ANSWER: 50%", "50 %", "yes"),
        ("ANSWER: 7%3", "7 % 3", "yes"),
        ("ANSWER: 50 %", "50", "no"),
        ("ANSWER: «Париж»", "Париж", "yes"),
        ("ANSWER: „Paris“.", "paris", "yes"),
        ("ANSWER: ‘Paris’", "Paris", "yes"),
        ("ANSWER: «", "«", "yes"),
        ("ANSWER: «", "»", "format"),
        ("ANSWER: \"", "'", "format"),
    ] {
        assert_eq!(Reply::mark(text, Some(key)).unwrap(), mark, "{text} against {key}");
    }
    assert_eq!(Reply::mark("A spring poem", None).unwrap(), "pending");
}

#[test]
fn checks_choose_only_matching_group_members_and_unanswered_tasks() {
    use super::checks::Plan;
    let mut book = Book::initial();
    book["tasks"] = json!({"a":{"id":"a","nomination":"code","text":"Solve","answer":"1"},
      "b":{"id":"b","nomination":"code","text":"Solve","answer":"2"},"c":{"id":"c","nomination":"code","text":"Solve","rule":"Details"},
      "d":{"id":"d","nomination":"code","text":"Solve","answer":"3","removed":true}});
    book["results"]["p"] = json!({"a":{"mark":"no","seconds":12},"b":{"mark":"skip"}});
    let builds = json!({"x":{"cell":"x","id":"p","file":"Blue","engine":"one","auto":true,"passes":0},
        "y":{"cell":"y","id":"q","file":"Red","engine":"one","auto":true,"passes":0}});
    book["participants"] = json!({"r":{"id":"r","file":"Gone","engine":"one","passes":0},
      "s":{"id":"s","file":"Blue","engine":"one","passes":2}});
    let plan = Plan::of(&book, &book, &builds, &[], None, &|_, _| true);
    assert_eq!(plan.offers["r"]["reason"], "group");
    assert_eq!(plan.offers["s"]["reason"], "variant");
    assert_eq!(plan.offers["p"]["seconds"], 15.0, "its answer and the pause after it");
    assert_eq!(plan.offers["q"]["seconds"], 45.0, "nobody timed it: the pause is in the number");
    assert_eq!(plan.fresh().len(), 3);
    assert_eq!(plan.fresh()[0], json!(["p", "b", "x"]));
    let start = json!({"participants":["p"],"nominations":["code"]});
    assert!(plan.selected(&book, &start).is_err());
    assert_eq!(plan.selected(&book, &json!({"participants":["p"],"task":"a"})).unwrap(), vec![json!(["p", "a", "x"])]);
}

#[test]
fn checks_pause_at_seven_and_need_another_night_after_stop() {
    use super::checks::Night;
    let mut run = json!({"enabled":true});
    for hour in [0, 1, 7, 23] {
        assert!(!Night::at("2026-03-02", hour).due(&run));
    }
    assert!(Night::at("2026-03-02", 2).due(&run));
    run["lastNight"] = json!("2026-03-02");
    assert!(!Night::at("2026-03-02", 6).due(&run));
    assert!(Night::at("2026-03-03", 2).due(&run));
}

#[test]
fn checks_send_one_user_message_and_cancel_a_silent_model() {
    use super::checks::Question;
    let body = Question::body("Print a fruit", None, false);
    assert_eq!(body, json!({"messages":[{"role":"user","content":"Print a fruit"}]}));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1/chat/completions", listener.local_addr().unwrap());
    let peer = std::thread::spawn(move || {
        use std::io::Read;
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
        let mut sent = Vec::new();
        stream.read_to_end(&mut sent).unwrap();
        assert!(String::from_utf8(sent).unwrap().ends_with(&body.to_string()));
    });
    let started = std::time::Instant::now();
    let result = Question::send(
        &os::clock::SystemClock::new(),
        &plumbing::HttpClient::new(),
        &url,
        &[],
        &Question::body("Print a fruit", None, false),
        0.25,
        &|| true,
    );
    assert_eq!(result.unwrap_err(), "timeout");
    assert!(started.elapsed().as_secs_f64() < 2.0);
    peer.join().unwrap();
}

#[test]
fn checks_only_send_new_tasks_to_a_participant_with_results() {
    use super::checks::Plan;
    let mut book = Book::initial();
    for id in ["a", "b", "new"] {
        book["tasks"][id] = json!({"id":id,"nomination":"code","answer":"1","text":"One"});
    }
    book["results"] = json!({"p":{"a":{"mark":"yes"}},"q":{"b":{"mark":"no"}}});
    let builds = json!({"x":{"id":"p","cell":"x","auto":true,"file":"Sky"},"y":{"id":"q","cell":"y","auto":true,"file":"Leaf"}});
    let plan = Plan::of(&book, &book, &builds, &[], None, &|_, _| true);
    assert_eq!(
        plan.fresh(),
        vec![json!(["p", "b", "x"]), json!(["p", "new", "x"]), json!(["q", "a", "y"]), json!(["q", "new", "y"])]
    );
}

#[test]
fn checks_keep_the_exact_version_of_the_build_that_answered() -> Result<(), AppError> {
    let mut book = Book::initial();
    book["tasks"]["t"] = json!({"id":"t","nomination":"code","text":"Print a tree","answer":"cedar"});
    let mut builds = json!({"first":{"id":"p","file":"Blue","engine":"toy","passes":0,"cell":"first","version":"old"}});
    book["participants"]["p"] = builds["first"].clone();
    builds["next"] =
        json!({"id":"p","file":"Blue","engine":"toy","passes":0,"cell":"next","auto":true,"version":"lab-v2.7.4-build17"});
    book["check"] = json!({"state":"running","done":0,"queue":[["p","t","next"]]});
    let body = json!({"revision":0,"participant":"p","results":[{"task":"t","mark":"yes","seconds":2}]});
    Change::apply(&mut book, &builds, "checked", &body, Author::Operator("tester"), 123)?;
    assert_eq!(book["results"]["p"]["t"]["version"], "lab-v2.7.4-build17");
    assert_eq!(book["revision"], 0);
    let edit = json!({"id":"code","revision":0,"name":"Programming"});
    Change::apply(&mut book, &builds, "save", &edit, Author::Operator("someone"), 124)?;
    let again = json!({"revision":1,"participant":"p","results":[{"task":"t","mark":"no"}]});
    Change::apply(&mut book, &builds, "checked", &again, Author::Operator("tester"), 125)?;
    assert_eq!(book["revision"], 1);
    let changes = book["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 3);
    assert_ne!(changes[0]["id"], changes[1]["id"]);
    assert_eq!(book["results"]["p"]["t"]["mark"], "no");
    Ok(())
}

#[test]
fn checks_choose_a_saved_build_before_a_temporary_launch() {
    use super::checks::Plan;
    let mut book = Book::initial();
    let mut builds = json!({"a":{"cell":"a","id":"p","file":"Blue","engine":"toy","passes":0,"auto":true,"passChoices":[2,3,4]}});
    let person = json!({"id":"r","file":"Blue","engine":"toy","passes":3});
    book["participants"]["r"] = person.clone();
    let offer = |builds: &Value| Plan::of(&book, &book, builds, &[], None, &|_, _| true).offers["r"].clone();
    assert_eq!(offer(&builds)["cell"], "a");
    builds["b"] = person;
    builds["b"]["auto"] = json!(true);
    builds["b"]["cell"] = json!("b");
    assert_eq!(offer(&builds)["cell"], "b");
    builds["b"]["auto"] = json!(false);
    builds["a"]["passChoices"] = json!([2]);
    assert_eq!(offer(&builds)["reason"], "variant");
}

/// Two builds of one file on two versions of its engine are one participant. The page names the version of one of them and compares the marks with it, so its check
/// goes to a build of that version, and to another one only where no such build can be asked (#787).
#[test]
fn a_check_goes_to_the_version_of_the_page_and_its_mark_is_not_outdated() -> Result<(), AppError> {
    use super::checks::Plan;
    let build = |cell: &str, version: &str| json!({"id":"p","file":"Blue","engine":"toy","passes":0,"cell":cell,"auto":true,"version":version});
    let mut builds = json!({"first":build("first", "v1"),"second":build("second", "v2")});
    let mut book = Book::initial();
    book["tasks"]["t"] = json!({"id":"t","nomination":"code","text":"Print a tree","answer":"cedar"});
    book["participants"]["p"] = builds["second"].clone();
    book["results"]["p"]["t"] = json!({"mark":"no","version":"v0"});
    let offer = |book: &Value, builds: &Value, can: bool| {
        Plan::of(book, book, builds, &[], None, &|_, _| can).offers["p"]["cell"].clone()
    };
    let page = |book: &Value, builds: &Value| {
        let page = Book::page(book, builds, false);
        (page["participants"]["p"]["version"].clone(), page["scores"]["all"]["scores"][0]["stale"].clone())
    };
    assert_eq!(page(&book, &builds), (json!("v2"), json!(true)));
    assert_eq!(offer(&book, &builds, true), "second", "the version of the page, and not the first of the two");
    // With other passes on its line it does not run as the participant did, and the other one does: the page names that one, and the check goes there (#792).
    builds["second"]["passes"] = json!(2);
    assert_eq!((page(&book, &builds).0, offer(&book, &builds, true)), (json!("v1"), json!("first")));
    builds["second"]["passes"] = json!(0);
    builds["second"]["checkRefusal"] = json!("logFile");
    assert_eq!(offer(&book, &builds, true), "first", "it cannot be asked as it is");
    // A third one of its version has other passes on its line: it goes by a start of the check's own, and its version goes before the line of the first.
    let mut three = builds.clone();
    three["third"] = build("third", "v2");
    three["third"]["passes"] = json!(2);
    assert_eq!(offer(&book, &three, true), "third");
    assert_eq!(offer(&book, &three, false), "first", "it takes no other number");
    builds["second"]["checkRefusal"] = Value::Null;
    builds["second"]["auto"] = json!(false);
    assert_eq!(offer(&book, &builds, true), "first", "it is in no group any more");
    book["tasks"]["u"] = json!({"id":"u","nomination":"code","text":"Print a river","answer":"Ob"});
    book["check"] = json!({"state":"running","done":0,"queue":[["p","t","first"],["p","u","first"]]});
    let mut said = Value::Null;
    for (done, task) in ["t", "u"].iter().enumerate() {
        book["check"]["done"] = json!(done);
        let body = json!({"revision":0,"participant":"p","results":[{"task":task,"mark":"yes","seconds":2}]});
        said = Change::apply(&mut book, &builds, "checked", &body, Author::Operator("tester"), 123)?;
        assert_eq!(page(&book, &builds), (json!("v1"), json!(false)), "{task}: the page names the version that answered");
    }
    book["check"] = json!({"state":"done"});
    let undo = json!({"revision":0,"change":said["change"]["id"]});
    Change::apply(&mut book, &builds, "undo", &undo, Author::Operator("tester"), 124)?;
    assert_eq!(page(&book, &builds), (json!("v2"), json!(true)), "an undo brings back all of it");
    Ok(())
}

#[test]
fn checks_with_a_password_keep_the_reply_and_accept_a_task_for_judges() {
    use super::{
        Answers,
        checks::{Checks, Reply},
    };
    let folder = crate::tests::TestFolder::new("check-ready");
    let app = crate::tests::TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(1000));
    let password = "Spruce forest in May";
    let text = "An invented response.\nANSWER: 8";
    let answers = Answers::of(&app);
    answers.make(password).unwrap();
    Book::edit(&app.nominations, |b| {
        b["tasks"]["j"] = json!({"id":"j","nomination":"code","text":"Write a poem","rule":"A rhyme"});
        b["tasks"]["t"] = json!({"id":"t","nomination":"code","text":"Count eight","answer":"8"});
        Ok(Value::Null)
    })
    .unwrap();
    let book = Book::read(&app.nominations).unwrap();
    let builds = json!({"a":{"id":"p","cell":"a","file":"Blue","engine":"toy","passes":0,"auto":true}});
    let page = Checks::page(&app, &book, &book, &builds);
    assert_eq!(page["answersReady"], true);
    assert_eq!(page["newCount"], 2);
    assert_eq!(Reply::mark("A spring poem", None).unwrap(), "pending");
    answers.keep("p", "t", text).unwrap();
    assert_eq!(answers.shown(password, "t", Some("p")).unwrap()["p"]["text"], text);
    assert!(!Book::read(&app.nominations).unwrap().to_string().contains("invented response"));
}

#[test]
fn checks_do_not_offer_passes_the_saved_launch_cannot_take() {
    use super::checks::Checks;
    let folder = crate::tests::TestFolder::new("check-unavailable-line");
    let app = crate::tests::TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(1000));
    let mut book = Book::initial();
    book["tasks"]["t"] = json!({"id":"t","text":"Two and two","answer":"4","nomination":"count"});
    book["participants"]["r"] = json!({"id":"r","file":"Blue","engine":"toy","passes":3});
    let builds = json!({"a":{"id":"p","cell":"a","file":"Blue","engine":"toy","auto":true,"explicitPasses":true,"passes":0,"passChoices":[2,3,4]}});
    let page = Checks::page(&app, &book, &book, &builds);
    assert_eq!(page["offers"]["r"]["reason"], "variant");
    assert_eq!(page["offers"]["r"]["newCount"], 0);
    assert_eq!(page["newCount"], 1);
}

#[test]
fn checks_repeat_pending_without_a_text_after_restart_and_skip_tasks_without_a_rule() {
    use super::{
        Answers,
        checks::{Checks, Plan},
    };
    let folder = crate::tests::TestFolder::new("check-after-mark");
    {
        let app = crate::tests::TestApp::over(&folder.path, &[]);
        Answers::of(&app).make("Another invented phrase").unwrap();
        Book::edit(&app.nominations, |book| {
            book["tasks"] = json!({"a":{"id":"a","nomination":"code","text":"First","answer":"3"},
                "b":{"id":"b","nomination":"code","text":"Second","rule":"A rhyme"},
                "c":{"id":"c","nomination":"code","text":"Third"}});
            book["results"]["p"] = json!({"a":{"mark":"yes"},"b":{"mark":"pending"}});
            book["check"] = json!({"state":"running","done":2});
            Ok(Value::Null)
        })
        .unwrap();
    }
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    Checks::recover(&app);
    let book = Book::read(&app.nominations).unwrap();
    assert_eq!(book["check"]["state"], "restarted");
    let builds = json!({"x":{"id":"p","cell":"x","auto":true,"file":"Toy"}});
    let plan = Plan::page(&app, &book, &book, &builds);
    assert_eq!(plan.fresh(), vec![json!(["p", "b", "x"])]);
    assert!(plan.selected(&book, &json!({"participants":["p"],"task":"c"})).is_err());
    assert_eq!(plan.selected(&book, &json!({"participants":["p"],"nominations":["code"]})).unwrap().len(), 2);
    Answers::of(&app).keep("p", "b", "A poem").unwrap();
    assert!(Plan::page(&app, &book, &book, &builds).fresh().is_empty());
}

#[test]
fn checks_retry_only_unjudged_pending_tasks_after_the_texts_are_gone() {
    use super::{Answers, checks::Plan};
    let folder = crate::tests::TestFolder::new("judged-pending");
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    Answers::of(&app).make("The river flows under a bridge").unwrap();
    let builds = json!({"x":{"id":"p","cell":"x","auto":true,"file":"Toy"}});
    let mut book = json!({"tasks":{"t":{"id":"t","nomination":"code","text":"Write a poem","rule":"A rhyme"}},
        "results":{"p":{"t":{"mark":"pending","said":[]}}}});
    let retry = Plan::page(&app, &book, &book, &builds);
    assert_eq!(retry.fresh(), vec![json!(["p", "t", "x"])]);
    book["results"]["p"]["t"]["said"] = json!([{"score":8}]);
    let judged = Plan::page(&app, &book, &book, &builds);
    assert!(judged.fresh().is_empty());
    assert_eq!(judged.offers["p"]["newCount"], 0);
    assert_eq!(judged.count, 0);
}

#[test]
fn checks_commit_before_keeping_and_a_full_store_does_not_take_the_mark() {
    use super::{
        Answers,
        checks::{Checks, Reply},
    };
    let folder = crate::tests::TestFolder::new("check-refusal");
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    let builds = json!({"x":{"id":"p","cell":"x","auto":true,"file":"Toy","version":"v2"}});
    let task = json!({"id":"t","nomination":"code","text":"Count","answer":"8"});
    Book::edit(&app.nominations, |book| {
        book["tasks"]["t"] = task.clone();
        book["check"] = json!({"state":"running","done":0,"queue":[["p","t","x"]],"user":"tester"});
        Ok(Value::Null)
    })
    .unwrap();
    let before = json!({"id":"t","nomination":"code","text":"Other","answer":"8"});
    let old = Reply { mark: "yes", seconds: 1.0, text: None };
    assert!(Checks::record(&app, &builds, "p", "t", &before, old, |_| Ok(())).is_err());
    assert_eq!(Book::read(&app.nominations).unwrap()["check"]["done"], 0);
    let answers = Answers::of(&app);
    answers.make("Seven silver spruces").unwrap();
    answers.keep("p", "t", "Last answer").unwrap();
    let reply = Reply { mark: "yes", seconds: 3.0, text: Some("ANSWER: 8".to_owned()) };
    Checks::record(&app, &builds, "p", "t", &task, reply, |text| {
        let book = Book::read(&app.nominations).unwrap();
        assert_eq!(book["results"]["p"]["t"]["mark"], "yes");
        assert!(!answers.current(&book, "p", "t"));
        assert_eq!(text, "ANSWER: 8");
        Err("full")
    })
    .unwrap();
    let book = Book::read(&app.nominations).unwrap();
    assert_eq!(book["results"]["p"]["t"]["mark"], "yes");
    assert_eq!(book["check"]["done"], 1);
    assert_eq!(Checks::page(&app, &book, &book, &builds)["offers"]["p"]["refused"], "full");
}

#[test]
fn checks_cannot_undo_over_a_person_who_edited_a_completed_mark_during_the_run() -> Result<(), AppError> {
    let mut book = Book::initial();
    book["check"] = json!({"state":"running","done":0,"queue":[["p","a","x"],["p","b","x"]]});
    let builds = json!({"x":{"id":"p","cell":"x","file":"toy","auto":true}});
    let put = |book: &mut Value, op: &str, id: &str, mark: &str| {
        let body = json!({"revision":book["revision"],"participant":"p","results":[{"task":id,"mark":mark}]});
        Change::apply(book, &builds, op, &body, Author::Operator("tester"), 123)
    };
    for id in ["a", "b"] {
        book["tasks"][id] = json!({"id":id,"nomination":"code","text":"Count","answer":"4"});
    }
    let first = put(&mut book, "checked", "a", "yes")?;
    put(&mut book, "results", "a", "no")?;
    book["check"]["done"] = json!(1);
    put(&mut book, "checked", "b", "yes")?;
    book["check"]["state"] = json!("done");
    let undo = json!({"change":first["change"]["id"],"revision":1});
    assert_eq!(Change::apply(&mut book, &builds, "undo", &undo, Author::Operator("tester"), 124).unwrap_err().status, 409);
    assert_eq!(book["results"]["p"]["a"]["mark"], "no");
    Ok(())
}

#[test]
fn checks_leave_edits_between_answers_in_place_for_undo() -> Result<(), AppError> {
    let builds = json!({"x":{"id":"p","cell":"x","file":"toy","auto":true},"y":{"id":"q","cell":"y","file":"toy2","auto":true}});
    for (op, edit) in [
        ("tasks", json!({"nomination":"code","remove":["a"]})),
        ("tasks", json!({"nomination":"code","replace":[{"task":"a","text":"New","answer":"7"}]})),
        ("participants", json!({"participant":"p","hidden":true})),
        ("results", json!({"participant":"p","results":[{"task":"a","mark":"no"}]})),
    ] {
        let mut book = Book::initial();
        for id in ["a", "b"] {
            book["tasks"][id] = json!({"id":id,"nomination":"code","text":"Count","answer":"4"});
        }
        book["check"] = json!({"state":"running","done":0,"queue":[["p","a","x"],["q","b","y"]]});
        let apply = |book: &mut Value, action: &str, mut body: Value| {
            body["revision"] = book["revision"].clone();
            Change::apply(book, &builds, action, &body, Author::Operator("tester"), 123)
        };
        apply(&mut book, "checked", json!({"participant":"p","results":[{"task":"a","mark":"yes"}]}))?;
        let first = book["changes"][0].clone();
        let original_tasks = book["tasks"].clone();
        apply(&mut book, op, edit)?;
        book["check"]["done"] = json!(1);
        apply(&mut book, "checked", json!({"participant":"q","results":[{"task":"b","mark":"yes"}]}))?;
        assert_eq!(book["changes"][0], first, "{op}");
        assert_eq!(book["check"]["history"], 3);
        for state in ["running", "scheduled", "stopping", "done"] {
            let mut now = book.clone();
            now["check"]["state"] = json!(state);
            let last = &Book::page(&now, &builds, false)["nominations"]["code"]["last"];
            if state == "done" {
                assert_eq!(last["id"], 3);
                let mut prior = now.clone();
                apply(&mut prior, "undo", json!({"change":3}))?;
                assert_eq!(prior["results"]["p"], book["results"]["p"]);
                assert!(prior["results"]["q"]["b"].is_null());
                assert_eq!(prior["tasks"], book["tasks"]);
                assert_eq!(prior["participants"]["p"], book["participants"]["p"]);
            } else {
                if op != "participants" {
                    assert_eq!(last["id"], 2);
                }
                assert_eq!(apply(&mut now, "undo", json!({"change":3})).unwrap_err().status, 400);
            }
            apply(&mut now, "undo", json!({"change":2}))?;
            assert_eq!(now["results"]["p"]["a"]["mark"], "yes");
            assert_eq!(now["results"]["q"]["b"]["mark"], "yes");
            assert_ne!(now["participants"]["p"]["hidden"], true);
            assert_eq!(now["tasks"], original_tasks);
        }
    }
    Ok(())
}

#[test]
fn checks_joint_undo_restores_the_first_previous_mark() -> Result<(), AppError> {
    let mut book = Book::initial();
    let builds = json!({"x":{"id":"p","cell":"x","file":"toy","auto":true}});
    book["check"] = json!({"state":"running","done":0,"queue":[["p","a","x"]]});
    book["results"]["p"]["a"] = json!({"mark":"timeout"});
    for (id, mark) in [("a", "no"), ("a", "yes"), ("b", "yes")] {
        book["tasks"][id] = json!({"id":id,"nomination":"code","text":"Count","answer":"4"});
        let body = json!({"revision":0,"participant":"p","results":[{"task":id,"mark":mark}]});
        Change::apply(&mut book, &builds, "checked", &body, Author::Operator("tester"), 123)?;
    }
    assert_eq!(book["changes"].as_array().unwrap().len(), 1);
    assert_eq!(book["changes"][0]["count"], 3);
    book["check"]["state"] = json!("done");
    Change::apply(&mut book, &builds, "undo", &json!({"revision":0,"change":1}), Author::Operator("tester"), 124)?;
    assert_eq!(book["results"]["p"], json!({"a":{"mark":"timeout"}}));
    Ok(())
}

/// The entry of a check says of how many participants and tasks its marks are: eight models at one task are not eight tasks. A check of one participant is told by its
/// name, and so are its tasks by the number of the marks.
#[test]
fn checks_say_how_many_participants_and_tasks_they_were_of() -> Result<(), AppError> {
    let builds = json!({"x":{"id":"p","cell":"x","file":"toy","auto":true},"y":{"id":"q","cell":"y","file":"toy2","auto":true}});
    let mut book = Book::initial();
    for id in ["a", "b", "c"] {
        book["tasks"][id] = json!({"id":id,"nomination":"code","text":"Count","answer":"4"});
    }
    book["check"] =
        json!({"state":"running","done":0,"queue":[["p","a","x"],["p","b","x"],["q","a","y"],["q","b","y"],["p","c","x"]]});
    let steps = [
        ("p", "a", (json!("p"), json!(1), Value::Null, Value::Null)),
        ("p", "b", (json!("p"), json!(2), Value::Null, Value::Null)),
        ("q", "a", (Value::Null, json!(3), json!(2), json!(2))),
        ("q", "b", (Value::Null, json!(4), json!(2), json!(2))),
        ("p", "c", (Value::Null, json!(5), json!(2), json!(3))),
    ];
    for (person, task, said) in steps {
        let body = json!({"revision":0,"participant":person,"results":[{"task":task,"mark":"yes"}]});
        Change::apply(&mut book, &builds, "checked", &body, Author::Operator("tester"), 123)?;
        let last = Change::public(&book["changes"][0]);
        assert_eq!(
            (last["participant"].clone(), last["count"].clone(), last["people"].clone(), last["tasks"].clone()),
            said,
            "{person} {task}"
        );
    }
    assert_eq!(book["changes"].as_array().map(Vec::len), Some(1));
    Ok(())
}

#[test]
fn checks_recheck_visibility_and_a_new_mark_before_recording() -> Result<(), AppError> {
    use super::checks::{Checks, Reply};
    let folder = crate::tests::TestFolder::new("late-check");
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    let builds = json!({"x":{"id":"p","cell":"x","auto":true,"file":"toy"}});
    let t = json!({"id":"t","nomination":"code","text":"Count","answer":"4"});
    for (hidden, daily, refusal) in [(true, false, Some("hidden")), (false, true, Some("answered")), (false, false, None)] {
        Book::edit(&app.nominations, |b| {
            b["check"] = json!({"state":"running","daily":daily,"done":0,"user":"tester","queue":[["p","t","x"]]});
            b["tasks"]["t"] = t.clone();
            b["participants"]["p"] = builds["x"].clone();
            b["participants"]["p"]["hidden"] = json!(hidden);
            b["results"]["p"]["t"] = json!({"mark":"yes"});
            Ok(Value::Null)
        })?;
        let reply = Reply { mark: "no", seconds: 1., text: None };
        let result = Checks::record(&app, &builds, "p", "t", &t, reply, |_| panic!("no text"));
        assert_eq!(result.err(), refusal);
        let book = Book::read(&app.nominations)?;
        assert_eq!(book["results"]["p"]["t"]["mark"], if refusal.is_some() { "yes" } else { "no" });
    }
    Ok(())
}

#[test]
fn checks_mark_only_the_last_answer_as_replaced() -> Result<(), AppError> {
    use super::checks::{Checks, Reply};
    let folder = crate::tests::TestFolder::new("checks-two-answers");
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    let builds = json!({"x":{"id":"p","cell":"x","auto":true,"file":"toy"}});
    let answers = Answers::of(&app);
    answers.make("A road beyond a small town").unwrap();
    Book::edit(&app.nominations, |b| {
        b["check"] = json!({"state":"running","done":0,"user":"tester","queue":[["p","a","x"],["p","b","x"]]});
        for task in ["a", "b"] {
            b["tasks"][task] = json!({"id":task,"nomination":"code","text":"Count","answer":"4"});
        }
        Ok(Value::Null)
    })?;
    for task in ["a", "b"] {
        let reply = Reply { mark: "yes", seconds: 1., text: Some("ANSWER: 4".into()) };
        let question = &Book::read(&app.nominations)?["tasks"][task];
        Checks::record(&app, &builds, "p", task, question, reply, |text| answers.keep("p", task, text)).unwrap();
    }
    let book = Book::read(&app.nominations)?;
    for task in ["a", "b"] {
        assert!(answers.current(&book, "p", task));
    }
    Ok(())
}

/// A new release comes in the place of this program just as a mark is written (#790). A mark whose text is lost would have its task asked again, so the program leaves
/// with both or with neither.
#[test]
fn a_check_is_handed_over_with_the_text_of_its_last_mark() {
    use super::checks::{Checks, Reply};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    let folder = crate::tests::TestFolder::new("handed-with-text");
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    let builds = json!({"x":{"id":"p","cell":"x","auto":true,"file":"toy"}});
    let answers = Answers::of(&app);
    answers.make("A road beyond a small town").unwrap();
    Book::edit(&app.nominations, |b| {
        b["check"] = json!({"state":"running","number":1,"done":0,"user":"tester","queue":[["p","a","x"],["p","b","x"]]});
        for task in ["a", "b"] {
            b["tasks"][task] = json!({"id":task,"nomination":"code","text":"Write a poem","rule":"A rhyme"});
        }
        Ok(Value::Null)
    })
    .unwrap();
    let read = || Book::read(&app.nominations).unwrap();
    let record = |task: &str, meanwhile: &dyn Fn()| {
        let reply = Reply { mark: "pending", seconds: 1., text: Some("A poem".into()) };
        let keep = |text: &str| {
            meanwhile();
            answers.keep("p", task, text)
        };
        Checks::record(&app, &builds, "p", task, &read()["tasks"][task], reply, keep).unwrap();
    };
    // A third of a second: whoever does not wait for the other is long done by then.
    let long = || std::thread::sleep(Duration::from_millis(300));
    let (whole, left) = (AtomicBool::new(false), AtomicBool::new(false));
    std::thread::scope(|threads| {
        record("a", &|| {
            threads.spawn(|| {
                Checks::handing_over(&app, || {
                    whole.store(answers.current(&read(), "p", "a"), Ordering::Release);
                    threads.spawn(|| record("b", &|| ()));
                    long();
                    assert!(read()["results"]["p"]["b"].is_null(), "no mark is written as the program leaves");
                    left.store(true, Ordering::Release);
                });
            });
            long();
            assert!(!left.load(Ordering::Acquire), "the program waits for the text");
        });
    });
    assert!(whole.load(Ordering::Acquire));
    assert_eq!(read()["check"]["handed"], 1);
}

/// The time of an answer that waits for judges is told with the names. The plan of a check says how long a participant takes, and it is no way around that.
#[test]
fn checks_tell_no_time_of_an_answer_whose_judges_are_not_done() {
    use super::checks::Checks;
    let folder = crate::tests::TestFolder::new("shut-times");
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    let builds = json!({"x":{"cell":"x","id":"p","file":"Blue","engine":"one","auto":true,"passes":0}});
    let mut book = Book::initial();
    book["tasks"] = json!({"a":{"id":"a","nomination":"code","text":"Count","answer":"4"},
        "b":{"id":"b","nomination":"code","text":"Tell","rule":"It is whole."}});
    let waits = json!({"mark":"pending","seconds":20});
    let scored = json!({"mark":"pending","seconds":20,"said":[{"agent":"Ada","model":"Star","score":9,"round":1}]});
    for (marks, seconds, estimated) in [
        (json!({"a":{"mark":"yes","seconds":4},"b":waits}), 7.0, false),
        (json!({"b":waits}), 45.0, true),
        (json!({"a":{"mark":"yes","seconds":4},"b":scored}), 15.0, false),
    ] {
        book["results"]["p"] = marks;
        let seen = Judging::of(&app).seen(book.clone(), false, 0);
        let offer = &Checks::page(&app, &book, &seen, &builds)["offers"]["p"];
        assert_eq!((&offer["seconds"], &offer["estimated"]), (&json!(seconds), &json!(estimated)), "{}", book["results"]);
    }
}

/// Judges may be done in the middle of a check. Their scores are a row of their own, and the check goes on in a new one. Each of its rows is taken back alone,
/// and one whose answers were scored is not: the scores would go with it.
#[test]
fn checks_go_on_in_a_new_row_after_the_judges_were_done() -> Result<(), AppError> {
    let builds = json!({"x":{"id":"p","cell":"x","file":"toy","auto":true}});
    let line = json!({"agent":"Ada","model":"Star 6","score":8,"round":1});
    for (task, refused) in [("a", Some(409)), ("old", None)] {
        let mut book = Book::initial();
        for id in ["a", "b", "old"] {
            book["tasks"][id] = json!({"id":id,"nomination":"code","text":"Tell","rule":"It is whole."});
        }
        book["participants"]["p"] = json!({"id":"p","file":"toy"});
        book["results"]["p"]["old"] = json!({"mark":"pending","seconds":9});
        book["check"] = json!({"state":"running","done":0,"queue":[["p","a","x"],["p","b","x"]]});
        let apply = |book: &mut Value, op: &str, mut body: Value| {
            body["revision"] = book["revision"].clone();
            Change::apply(book, &builds, op, &body, Author::Operator("tester"), 123)
        };
        apply(&mut book, "checked", json!({"participant":"p","results":[{"task":"a","mark":"pending"}]}))?;
        let mark = book["results"]["p"][task].clone();
        let scored = judging::Scored { person: "p".to_owned(), task: task.to_owned(), mark, said: vec![line.clone()] };
        let tasks = vec![task.to_owned()];
        let judged = judging::Judged { nomination: "code".to_owned(), round: 1, anew: false, tasks, answers: vec![scored] };
        Change::judged(&mut book, &judged, Author::Operator("tester"), 124)?;
        apply(&mut book, "checked", json!({"participant":"p","results":[{"task":"b","mark":"pending"}]}))?;
        let rows: Vec<_> = book["changes"].as_array().into_iter().flatten().map(|c| json!([c["id"], c["action"]])).collect();
        assert_eq!(json!(rows), json!([[1, "results"], [2, "judged"], [3, "results"]]), "{task}");

        book["check"]["state"] = json!("done");
        // Nobody takes the scores back.
        assert_eq!(apply(&mut book, "undo", json!({"change":2})).unwrap_err().status, 400, "{task}");
        apply(&mut book, "undo", json!({"change":3}))?;
        assert!(book["results"]["p"]["b"].is_null(), "{task}");
        assert_eq!(book["results"]["p"][task]["said"], json!([line]), "{task}");
        assert_eq!(apply(&mut book, "undo", json!({"change":1})).err().map(|e| e.status), refused, "{task}");
        assert_eq!(book["results"]["p"]["a"].is_null(), refused.is_none(), "{task}");
        assert_eq!(book["results"]["p"][task]["said"], json!([line]), "{task}");
    }
    Ok(())
}
