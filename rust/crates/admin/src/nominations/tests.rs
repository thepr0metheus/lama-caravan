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
