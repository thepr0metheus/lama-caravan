//! What is shut stays shut, and the file is never left in pieces.
#![allow(clippy::unwrap_used, reason = "a failed test stops at the violated invariant")]

use super::*;
use crate::domain::author::Author;
use crate::nominations::Change;
use crate::tests::{Meanwhile, TestApp, TestFolder};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const PASSWORD: &str = "made up for a test";
const NEXT: &str = "made up after it";
const ANSWER: &str = "Twelve of them, and the thirteenth was never sent.\nANSWER: 12";

/// A controller whose file holds what the test puts in it, and whose book asks every task the tests answer.
struct Stand {
    folder: TestFolder,
    app: Arc<App>,
    /// The time of its clock, later with every start.
    at: i64,
}

impl Stand {
    /// No password yet.
    fn new(name: &str) -> Self {
        Self::begun(TestFolder::new(name))
    }

    fn begun(folder: TestFolder) -> Self {
        let app = TestApp::over(&folder.path, &[]);
        let ids = ["t", "u", "old"].into_iter().map(str::to_string).chain((0..20).map(|at| format!("t{at}")));
        Book::edit(&app.nominations, |book| {
            ids.for_each(|id| book["tasks"][&id] = json!({"id": id, "nomination": "code", "at": 10}));
            Ok(Value::Null)
        })
        .unwrap();
        Self { folder, app, at: 10 }
    }

    /// A change of the book by its own rules, and what it answered. Nothing tells the answers of it.
    fn book(&self, op: &str, mut body: Value) -> Value {
        let builds = json!({"a": {"id": "p", "file": "fiction/blue", "engine": "toy", "passes": 0, "auto": true}});
        Book::edit(&self.app.nominations, |book| {
            body["revision"] = book["revision"].clone();
            Change::apply(book, &builds, op, &body, Author::Operator("tester"), self.at)
        })
        .unwrap()
    }

    /// A new task of the book: its number.
    fn asked(&self, text: &str) -> String {
        self.book("tasks", json!({"nomination": "code", "add": [{"text": text}]}))["ids"][0].as_str().unwrap().to_string()
    }

    /// The task put away and then deleted for good, as a person does it: what the last of the two answered.
    fn erased(&self, task: &str) -> Value {
        self.book("tasks", json!({"nomination": "code", "remove": [task]}));
        self.book("delete", json!({"task": task}))
    }

    /// The password made up.
    fn shut(name: &str) -> Self {
        let stand = Self::new(name);
        stand.answers().make(PASSWORD).unwrap();
        stand
    }

    /// The file as somebody left it, read by a start.
    fn holding(name: &str, text: &str) -> Self {
        let folder = TestFolder::new(name);
        std::fs::write(Self::new_in(&folder), text).unwrap();
        Self::begun(folder)
    }

    fn new_in(folder: &TestFolder) -> PathBuf {
        let state = folder.path.join("data/state");
        std::fs::create_dir_all(&state).unwrap();
        state.join(AnswerFile::NAME)
    }

    /// The same file under a program that has just started.
    fn again(self) -> Self {
        let app = TestApp::over(&self.folder.path, &[]);
        Self { app, at: self.at + 1, ..self }
    }

    fn answers(&self) -> Answers<'_> {
        Answers::of(&self.app)
    }

    fn path(&self) -> PathBuf {
        self.folder.path.join("data/state").join(AnswerFile::NAME)
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.path()).unwrap()
    }

    /// What `run` comes to while the disk does not take the file: a folder stands in its place. Closed to writing, the folder it lies in would stop everyone but
    /// root, and the pipeline runs the tests as root.
    fn refused<Said>(&self, run: impl FnOnce(Answers<'_>) -> Said) -> Said {
        let (path, aside) = (self.path(), self.path().with_extension("aside"));
        std::fs::rename(&path, &aside).unwrap();
        std::fs::create_dir(&path).unwrap();
        let said = run(self.answers());
        std::fs::remove_dir(&path).unwrap();
        std::fs::rename(&aside, &path).unwrap();
        said
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.text()).unwrap()
    }

    /// Whose texts the file holds, and to what question of any book.
    fn kept(&self) -> String {
        let held = self.json();
        let rows = Answers::rows(held.as_object().unwrap()).map(|(person, question, _)| format!("{person} {question}"));
        rows.collect::<Vec<_>>().join(", ")
    }

    /// What the page says is kept, of the questions the book asks now.
    fn listed(&self) -> Value {
        self.answers().page(&Book::read(&self.app.nominations).unwrap())["kept"].take()
    }

    fn opened(&self, password: &str, task: &str) -> Value {
        self.answers().unlock(password).unwrap().answers(task, None).unwrap()
    }
}

fn word<R>(refused: Result<R, Refusal>) -> &'static str {
    refused.err().unwrap().word()
}

#[test]
fn an_answer_goes_in_without_the_password_and_comes_out_only_with_it() {
    let stand = Stand::new("answers-one");
    let answers = stand.answers();
    assert!(!answers.ready());
    assert_eq!(answers.keep("p", "t", ANSWER), Err("password"));
    assert_eq!(word(answers.unlock(PASSWORD)), "password");
    assert!(!stand.path().exists(), "a refusal writes nothing");
    answers.make(PASSWORD).unwrap();
    assert!(answers.ready());
    assert_eq!(word(answers.make(NEXT)), "made", "a second window");
    answers.keep("p", "t", ANSWER).unwrap();
    answers.keep("q", "t", "ANSWER: 13").unwrap();
    let stand = stand.again();
    let unlocked = stand.answers().unlock(PASSWORD).unwrap();
    assert_eq!(unlocked.answers("t", None).unwrap(), json!({"p": {"text": ANSWER}, "q": {"text": "ANSWER: 13"}}));
    assert_eq!(unlocked.answers("t", Some("q")).unwrap(), json!({"q": {"text": "ANSWER: 13"}}), "one count, another question");
    assert_eq!(unlocked.answers("other", None).unwrap(), json!({}));
    assert_eq!(word(stand.answers().unlock("Made up for a test")), "wrong");
    let held = stand.text();
    for secret in [PASSWORD, ANSWER, "Twelve", "ANSWER"] {
        for hidden in [secret.to_string(), net::Base64Std::encode(secret.as_bytes())] {
            assert!(!held.contains(hidden.trim_end_matches('=')), "{hidden} is in the file");
        }
    }
    assert_eq!(std::fs::metadata(stand.path()).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn a_new_answer_takes_the_place_of_the_old_one() {
    let stand = Stand::shut("answers-last");
    stand.answers().keep("p", "t", "first").unwrap();
    stand.answers().keep("p", "u", "stays").unwrap();
    stand.answers().keep("p", "t", "second").unwrap();
    assert_eq!(stand.opened(PASSWORD, "t"), json!({"p": {"text": "second"}}));
    assert_eq!(stand.json()["texts"]["p"].as_object().unwrap().len(), 2);
}

#[test]
fn another_password_locks_the_key_anew_and_touches_no_answer() {
    let stand = Stand::shut("answers-change");
    let answers = stand.answers();
    answers.keep("p", "t", ANSWER).unwrap();
    let before = stand.json();
    assert_eq!(word(answers.change("not it", NEXT)), "wrong");
    assert_eq!(stand.json(), before);
    answers.change(PASSWORD, NEXT).unwrap();
    let after = stand.json();
    assert_eq!(after["texts"], before["texts"]);
    assert_eq!(after["lock"]["open"], before["lock"]["open"]);
    assert_ne!(after["lock"]["shut"], before["lock"]["shut"]);
    answers.keep("p", "u", "later").unwrap();
    assert_eq!(word(answers.unlock(PASSWORD)), "wrong");
    assert_eq!(stand.opened(NEXT, "t"), json!({"p": {"text": ANSWER}}));
    assert_eq!(stand.opened(NEXT, "u"), json!({"p": {"text": "later"}}));
}

#[test]
fn a_forgotten_password_takes_every_text_with_it() {
    let stand = Stand::shut("answers-forget");
    let answers = stand.answers();
    answers.keep("p", "t", ANSWER).unwrap();
    let seen = answers.held().unwrap().name();
    assert_eq!(word(answers.forget("another lock")), "made");
    assert!(answers.ready());
    answers.forget(&seen).unwrap();
    assert!(!answers.ready());
    assert_eq!(stand.json(), json!({}));
    assert_eq!(answers.keep("p", "t", ANSWER), Err("password"));
    assert_eq!(word(answers.forget(&seen)), "password");
    let stand = stand.again();
    stand.answers().make(NEXT).unwrap();
    assert_ne!(stand.answers().held().unwrap().name(), seen, "a lock of its own");
    assert_eq!(word(stand.answers().forget(&seen)), "made", "the window that saw the old lock");
    assert_eq!(stand.opened(NEXT, "t"), json!({}));
}

#[test]
fn a_line_moved_to_another_name_or_question_does_not_open_there() {
    let stand = Stand::shut("answers-moved");
    for (person, task) in [("p", "t"), ("q", "t"), ("p", "u"), ("s", "t"), ("s", "u")] {
        stand.answers().keep(person, task, &format!("{person} to {task}")).unwrap();
    }
    let mut held = stand.json();
    held["texts"]["q"]["t@10"] = held["texts"]["p"]["t@10"].clone();
    held["texts"]["p"]["u@10"] = json!("bm8gYm94");
    held["texts"]["r"] = json!({"t@10": held["texts"]["p"]["t@10"], "u@10": "not base64!"});
    held["texts"]["s"]["u@10"] = held["texts"]["s"]["t@10"].clone();
    let stand = Stand::holding("answers-moved-in", &held.to_string());
    let broken = json!({"broken": true});
    assert_eq!(stand.opened(PASSWORD, "t"), json!({"p": {"text": "p to t"}, "q": broken, "r": broken, "s": {"text": "s to t"}}));
    assert_eq!(
        stand.opened(PASSWORD, "u"),
        json!({"p": broken, "r": broken, "s": broken}),
        "their own answer to another task too"
    );
}

/// The judges' grades and who stands behind a number are shut with the same key. A box opens for what it was shut for, and for nothing else.
#[test]
fn a_box_opens_only_for_what_it_was_shut_for() {
    let stand = Stand::shut("answers-purpose");
    let answers = stand.answers();
    let grade = json!({"person": "p", "question": "t@10", "text": "9 of 10"});
    let line = answers.shut("grade", &grade).unwrap();
    assert!(!line.contains("9 of 10"));
    assert_ne!(line, answers.shut("grade", &grade).unwrap(), "two boxes of the same words are not alike");
    answers.keep("q", "t", ANSWER).unwrap();
    let mut held = stand.json();
    held["texts"]["p"] = json!({"t@10": line});
    let stand = Stand::holding("answers-purpose-in", &held.to_string());
    let unlocked = stand.answers().unlock(PASSWORD).unwrap();
    assert_eq!(unlocked.read("grade", &line).unwrap(), grade);
    assert_eq!(unlocked.read("who", &line), None);
    assert_eq!(unlocked.read("grade", held["texts"]["q"]["t@10"].as_str().unwrap()), None, "an answer is no grade");
    assert_eq!(
        unlocked.answers("t", None).unwrap(),
        json!({"q": {"text": ANSWER}, "p": {"broken": true}}),
        "a grade is no answer"
    );
    assert_eq!(word(Stand::new("answers-purpose-no").answers().shut("grade", &grade)), "password");
}

/// The count is over, and another window forgets the password and makes up a new one before the answers are asked for.
#[test]
fn an_opened_lock_gives_nothing_shut_under_another_password() {
    let stand = Stand::shut("answers-between");
    let answers = stand.answers();
    answers.keep("p", "t", ANSWER).unwrap();
    let unlocked = answers.unlock(PASSWORD).unwrap();
    answers.forget(&unlocked.name).unwrap();
    assert_eq!(word(unlocked.answers("t", None)), "password");
    answers.make(NEXT).unwrap();
    answers.keep("p", "t", "new").unwrap();
    assert_eq!(word(unlocked.answers("t", None)), "password", "not a broken line: another lock's");
}

/// The password is forgotten in another window while an answer is being shut, and while the password is being changed.
#[test]
fn what_began_over_a_forgotten_lock_writes_nothing() {
    for change in [false, true] {
        let stand = Stand::shut(if change { "answers-amid-change" } else { "answers-amid-keep" });
        let app = Arc::clone(&stand.app);
        let hand = Meanwhile::before_a_change(move || {
            Answers::of(&app).forget(&Answers::of(&app).held().unwrap().name()).unwrap();
            true
        });
        let refused = if change {
            word(stand.answers().change(PASSWORD, NEXT))
        } else {
            stand.answers().keep("p", "t", ANSWER).unwrap_err()
        };
        drop(hand);
        assert_eq!(refused, "password");
        assert_eq!(stand.json(), json!({}));
    }
}

/// A new check puts its mark while the password is being counted: the answer waits for its judges by the time it could be shown.
#[test]
fn a_mark_put_during_the_count_shuts_the_answer() {
    let stand = Stand::shut("answers-amid-count");
    let answers = stand.answers();
    answers.keep("p", "t", ANSWER).unwrap();
    assert_eq!(answers.shown(PASSWORD, "t", None).unwrap(), json!({"p": {"text": ANSWER}}));
    let app = Arc::clone(&stand.app);
    let hand = Meanwhile::before_a_change(move || {
        Book::edit(&app.nominations, |book| {
            book["results"]["p"]["t"] = json!({"mark": "pending"});
            Ok(Value::Null)
        })
        .unwrap();
        true
    });
    assert_eq!(answers.shown(PASSWORD, "t", None).unwrap(), json!({"p": {"pending": true}}));
    drop(hand);
}

/// The caravan was stopped after it wrote the book and before it wrote the answers: nothing told them of the deleted task.
#[test]
fn the_text_of_a_deleted_task_goes_with_the_next_write_whatever_it_is_for() {
    let stand = Stand::shut("answers-stopped");
    let (t, u) = (stand.asked("One?"), stand.asked("Two?"));
    for (person, task) in [("p", &t), ("p", &u), ("q", &t)] {
        stand.answers().keep(person, task, ANSWER).unwrap();
    }
    stand.erased(&t);
    stand.book("tasks", json!({"nomination": "code", "remove": [u]}));
    let stand = stand.again();
    assert_eq!(stand.kept(), format!("p {t}@10, p {u}@10, q {t}@10"), "a look changes nothing");
    stand.answers().change(PASSWORD, NEXT).unwrap();
    assert_eq!(stand.kept(), format!("p {u}@10"), "a task that can come back keeps its text");
    assert_eq!(stand.opened(NEXT, &u), json!({"p": {"text": ANSWER}}));
}

/// The file of the book was lost and a new one begun, or a copy of yesterday was put in its place. Neither knows the task, and nobody has deleted it. The
/// owner goes on with that book past the change that made the task, and then puts the right one back: the answer is there.
#[test]
fn a_book_that_does_not_know_a_task_takes_no_text_of_it() {
    for (name, copied) in [("answers-new-book", false), ("answers-old-copy", true)] {
        let stand = Stand::shut(name);
        let path = stand.path().with_file_name("nominations.json");
        stand.asked("One?");
        let copy = std::fs::read(&path).unwrap();
        let task = stand.asked("Two?");
        stand.answers().keep("p", &task, ANSWER).unwrap();
        let right = std::fs::read(&path).unwrap();
        if copied { std::fs::write(&path, copy) } else { std::fs::remove_file(&path) }.unwrap();
        let stand = stand.again();
        for at in 0..5 {
            let said = stand.book("save", json!({"id": "code", "name": format!("Name {at}")}));
            stand.answers().follow(&said);
        }
        let own = stand.asked("Three?");
        stand.answers().keep("q", &own, ANSWER).unwrap();
        assert_eq!(stand.kept(), format!("p {task}@10, q {own}@11"), "{name}");
        stand.answers().follow(&stand.erased(&own));
        assert_eq!(stand.kept(), format!("p {task}@10"), "{name}: only what the owner deleted in it");
        std::fs::write(&path, right).unwrap();
        let stand = stand.again();
        assert_eq!(stand.opened(PASSWORD, &task), json!({"p": {"text": ANSWER}}), "{name}");
    }
}

/// A lost book is begun anew and counts its tasks from one again. An answer to the first question of the old book is no answer to the first one of the new,
/// and neither takes the other's place.
#[test]
fn an_old_answer_does_not_stand_under_a_new_question_of_the_same_number() {
    let stand = Stand::shut("answers-same-number");
    let path = stand.path().with_file_name("nominations.json");
    let task = stand.asked("One?");
    stand.answers().keep("p", &task, ANSWER).unwrap();
    let right = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let stand = stand.again();
    assert_eq!(stand.asked("Another?"), task);
    assert_eq!(stand.opened(PASSWORD, &task), json!({}), "as if there were none");
    assert_eq!(stand.listed(), json!({}));
    stand.answers().keep("p", &task, "to another").unwrap();
    assert_eq!(stand.opened(PASSWORD, &task), json!({"p": {"text": "to another"}}));
    assert_eq!(stand.listed(), json!({"p": [task]}));
    let page = stand.answers().page(&Book::read(&stand.app.nominations).unwrap());
    assert_eq!(page["texts"], 2, "a password forgotten takes both");
    stand.answers().follow(&stand.erased(&task));
    assert_eq!(stand.kept(), format!("p {task}@10"), "the owner deleted the new one alone");
    std::fs::write(&path, right).unwrap();
    assert_eq!(stand.again().opened(PASSWORD, &task), json!({"p": {"text": ANSWER}}));
}

/// The book is damaged: it says nothing of the tasks. No text goes, and an answer to nobody knows what is refused.
#[test]
fn a_book_that_does_not_read_takes_no_text_and_brings_none() {
    let stand = Stand::shut("answers-bad-book");
    assert_eq!(stand.answers().keep("p", "unknown", ANSWER), Err("task"));
    stand.answers().keep("p", "t", ANSWER).unwrap();
    std::fs::write(stand.path().with_file_name("nominations.json"), "{").unwrap();
    let stand = Stand { app: TestApp::over(&stand.folder.path, &[]), ..stand };
    stand.answers().follow(&json!({"revision": 1}));
    assert_eq!(stand.answers().keep("q", "u", ANSWER), Err("task"));
    stand.answers().change(PASSWORD, NEXT).unwrap();
    assert_eq!(stand.kept(), "p t@10");
}

/// The book has changed, and the disk does not take the answers' file. The page says it at once, and the next write brings it to the disk.
#[test]
fn what_the_disk_did_not_take_comes_with_the_next_write() {
    let stand = Stand::shut("answers-gone");
    let answers = stand.answers();
    let (t, u) = (stand.asked("One?"), stand.asked("Two?"));
    answers.keep("p", &t, ANSWER).unwrap();
    answers.keep("p", &u, ANSWER).unwrap();
    stand.erased(&t);
    let marked = stand.book("results", json!({"participant": "p", "results": [{"task": u, "mark": "yes"}]}));
    stand.refused(|answers| answers.follow(&marked));
    assert_eq!(stand.listed(), json!({"p": [u]}));
    assert_eq!(stand.kept(), format!("p {t}@10, p {u}@10"));
    answers.keep("q", &u, ANSWER).unwrap();
    assert_eq!(stand.kept(), format!("p {u}@10, q {u}@10"));
    assert_eq!(stand.json()["remarked"], json!({"p": {format!("{u}@10"): true}}), "the answer of another adds no line there");
    let stand = stand.again();
    assert_eq!(stand.opened(PASSWORD, &u), json!({"p": {"text": ANSWER, "remarked": true}, "q": {"text": ANSWER}}));
}

/// Somebody wrote into the file by hand. It is JSON, and one line of it is not ours. The page says that nothing was changed, and a mark put in the book, or a
/// task deleted for good, changes nothing in the file either.
#[test]
fn a_change_of_the_book_leaves_a_file_that_is_not_ours_as_it_is() {
    let stand = Stand::shut("answers-by-hand");
    let task = stand.asked("One?");
    for person in ["p", "q"] {
        stand.answers().keep(person, &task, ANSWER).unwrap();
    }
    let mut held = stand.json();
    let line = held["texts"]["q"][format!("{task}@10")].take();
    held["texts"]["q"] = json!([line, line, line]);
    std::fs::write(stand.path(), held.to_string()).unwrap();
    let (stand, before) = (stand.again(), held.to_string());
    assert_eq!(word(stand.answers().change(PASSWORD, NEXT)), "unread");
    let marked = stand.book("results", json!({"participant": "p", "results": [{"task": task, "mark": "yes"}]}));
    stand.answers().follow(&marked);
    assert_eq!(stand.text(), before, "a mark of the one whose line is ours");
    stand.answers().follow(&stand.erased(&task));
    assert_eq!(stand.text(), before, "the task deleted for good");
}

/// The name says without a password whether the lines shut a while ago still open: the check of the models keeps such lines of its own.
#[test]
fn the_lock_keeps_its_name_until_it_is_forgotten() {
    let stand = Stand::new("answers-name");
    let answers = stand.answers();
    assert_eq!(answers.name(), None);
    answers.make(PASSWORD).unwrap();
    let first = answers.name().unwrap();
    answers.change(PASSWORD, NEXT).unwrap();
    assert_eq!(answers.name().unwrap(), first, "what was shut opens as before");
    answers.forget(&first).unwrap();
    assert_eq!(answers.name(), None);
    answers.make(PASSWORD).unwrap();
    assert_ne!(answers.name().unwrap(), first);
    assert_eq!(Stand::holding("answers-name-unread", "{").answers().name(), None);
}

#[test]
fn a_password_is_as_long_as_an_account_s() {
    let stand = Stand::new("answers-short");
    let answers = stand.answers();
    let refused = answers.make("7 signs").unwrap_err().told();
    assert_eq!((refused.status, refused.said.as_ref().unwrap().key), (400, "answersShort"));
    assert!(refused.message.contains('8') && !refused.message.contains("7 signs"), "{}", refused.message);
    assert!(!answers.ready());
    answers.make("восемь ю").unwrap();
    assert_eq!(word(answers.change("восемь ю", "семь зн")), "short", "in characters, not in bytes");
}

#[test]
fn the_texts_have_a_room_of_their_own_and_no_more() {
    let made = Stand::shut("answers-room").json();
    let mut held = made.clone();
    held["texts"] = json!({"p": {"old@10": "x".repeat(Answers::ROOM - 200)}});
    let stand = Stand::holding("answers-room-in", &held.to_string());
    assert_eq!(stand.answers().keep("p", "t", ANSWER), Err("full"));
    assert_eq!(stand.json(), held, "what was there stays");
    stand.answers().keep("p", "old", ANSWER).unwrap();
    stand.answers().keep("p", "t", ANSWER).unwrap();
    assert_eq!(stand.json()["texts"]["p"].as_object().unwrap().len(), 2, "the room is there again");
}

/// The halves of the lock are one pair, and the file says so itself: whichever of them is another one, nothing is shut with it and nothing opened. Another
/// order of the fields is the same lock.
#[test]
fn a_lock_whose_halves_were_not_written_together_is_not_read() {
    let stand = Stand::shut("answers-mark");
    stand.answers().keep("p", "t", ANSWER).unwrap();
    let made = stand.json();
    let other = Stand::shut("answers-mark-other").json();
    for place in ["/lock/open", "/lock/shut", "/lock/shut/salt", "/lock/shut/nonce", "/lock/shut/data", "/lock/mark"] {
        let mut held = made.clone();
        *held.pointer_mut(place).unwrap() = other.pointer(place).unwrap().clone();
        let stand = Stand::holding("answers-mark-in", &held.to_string());
        let answers = stand.answers();
        assert!(!answers.ready(), "{place}");
        assert_eq!(answers.keep("p", "u", ANSWER), Err("unread"), "{place}");
        assert_eq!(answers.page(&json!({}))["refused"]["key"], "answersUnread", "{place}");
        assert_eq!(stand.json(), held, "{place}: the file stays as it is");
    }
    let mut turned = made.clone();
    let shut = made["lock"]["shut"].as_object().unwrap().iter().rev();
    turned["lock"]["shut"] = Value::Object(shut.map(|(name, said)| (name.clone(), said.clone())).collect());
    assert_ne!(turned.to_string(), made.to_string());
    assert_eq!(Stand::holding("answers-mark-turned", &turned.to_string()).opened(PASSWORD, "t"), json!({"p": {"text": ANSWER}}));
}

/// A lock an older caravan wrote has no mark. It is read as it was, and gets one from the first password that opens it.
#[test]
fn a_lock_of_an_older_caravan_is_marked_when_a_password_opens_it() {
    let made = Stand::shut("answers-older").json();
    let mut held = made.clone();
    held["lock"].as_object_mut().unwrap().shift_remove("mark").unwrap();
    let stand = Stand::holding("answers-older-in", &held.to_string());
    stand.answers().keep("p", "t", ANSWER).unwrap();
    assert_eq!(word(stand.answers().unlock("not it")), "wrong");
    assert_eq!(stand.json()["lock"], held["lock"], "nobody has shown yet that the two are a pair");
    assert_eq!(stand.opened(PASSWORD, "t"), json!({"p": {"text": ANSWER}}));
    assert_eq!(stand.json()["lock"], made["lock"], "the mark a new lock has");
    assert_eq!(stand.opened(PASSWORD, "t"), json!({"p": {"text": ANSWER}}), "and it opens as before");
}

#[test]
fn an_open_key_somebody_put_in_place_of_ours_is_said() {
    let stand = Stand::shut("answers-put");
    let mut held = stand.json();
    held["lock"]["open"] = json!(net::Base64Std::encode(&[7; 32]));
    // Of a lock with no mark the password tells it.
    held["lock"].as_object_mut().unwrap().shift_remove("mark").unwrap();
    let stand = Stand::holding("answers-put-in", &held.to_string());
    let refused = stand.answers().unlock(PASSWORD).err().unwrap();
    assert_eq!(refused.told().status, 409);
    assert!(refused.told().message.contains("not a pair"), "{refused:?}");
    assert_eq!(word(stand.answers().change(PASSWORD, NEXT)), "unread", "the wrong key is not carried on under a new password");
    assert_eq!(stand.json(), held);
}

#[test]
fn a_file_that_is_not_ours_to_read_stays_as_it_is() {
    let made = Stand::shut("answers-whole").json();
    let with = |place: &str, said: Value| {
        let mut held = made.clone();
        *held.pointer_mut(place).unwrap() = said;
        held.to_string()
    };
    let list = |name: &str, said: Value| {
        let mut file = made.clone();
        file[name] = said;
        file.to_string()
    };
    for (at, text) in [
        "{".to_string(),
        "[]".to_string(),
        r#"{"texts": {}}"#.to_string(),
        with("/lock", json!(5)),
        with("/lock/open", json!("c2hvcnQ=")),
        with("/lock/shut", json!({"enc": "another"})),
        list("texts", json!({"p": {"t@10": 5}})),
        list("remarked", json!(5)),
        list("remarked", json!({"p": {"t@10": "yes"}})),
    ]
    .iter()
    .enumerate()
    {
        let stand = Stand::holding(&format!("answers-unread-{at}"), text);
        let answers = stand.answers();
        assert!(!answers.ready(), "{text}");
        assert_eq!(answers.keep("p", "t", ANSWER), Err("unread"), "{text}");
        for refused in [
            answers.make(PASSWORD),
            answers.change(PASSWORD, NEXT),
            answers.forget("any"),
            answers.unlock(PASSWORD).map(|_| ()),
            answers.shut("a line", &json!(1)).map(|_| ()),
        ] {
            let told = refused.unwrap_err().told();
            assert_eq!((told.status, told.said.unwrap().key), (409, "answersUnread"), "{text}");
        }
        assert_eq!(&stand.text(), text);
    }
}

#[test]
fn one_password_is_counted_at_a_time_and_nobody_waits() {
    let stand = Stand::shut("answers-busy");
    let answers = stand.answers();
    let counting = Counting::begun(&stand.app.answers).unwrap();
    assert_eq!(word(answers.unlock(PASSWORD)), "busy");
    assert_eq!(word(answers.change(PASSWORD, NEXT)), "busy");
    assert_eq!(word(answers.make(PASSWORD)), "busy");
    answers.keep("p", "t", ANSWER).unwrap();
    assert!(answers.ready());
    drop(counting);
    assert_eq!(word(answers.make(PASSWORD)), "made");
    assert_eq!(word(answers.unlock("not it")), "wrong");
    assert_eq!(stand.opened(PASSWORD, "t"), json!({"p": {"text": ANSWER}}), "a refusal lets the next one in");
}

#[test]
fn a_long_answer_keeps_its_beginning_and_its_end() {
    let most = Answers::MOST;
    let whole = "ы".repeat(most / 2);
    assert_eq!(Answers::words("p", "t@10", &whole), json!({"person": "p", "question": "t@10", "text": whole}));
    let long = format!("начало {} конец", "ы".repeat(most));
    let words = Answers::words("p", "t@10", &long);
    let (head, tail) = (words["text"].as_str().unwrap(), words["tail"].as_str().unwrap());
    assert!(head.len() + tail.len() <= most && head.len() + tail.len() > most - 8, "{} and {}", head.len(), tail.len());
    assert!(long.starts_with(head) && long.ends_with(tail) && tail.ends_with(" конец"));
    let cut = words["cut"].as_u64().unwrap() as usize;
    assert_eq!(head.chars().count() + cut + tail.chars().count(), long.chars().count());
    let stand = Stand::shut("answers-long");
    stand.answers().keep("p", "t", &long).unwrap();
    assert_eq!(stand.opened(PASSWORD, "t"), json!({"p": {"text": head, "tail": tail, "cut": cut}}));
}

#[test]
fn a_disk_that_does_not_take_the_file_leaves_what_was_there() {
    let stand = Stand::shut("answers-disk");
    stand.answers().keep("p", "t", "before").unwrap();
    assert_eq!(stand.refused(|answers| answers.keep("p", "t", ANSWER)), Err("write"));
    assert_eq!(stand.refused(|answers| answers.change(PASSWORD, NEXT)).unwrap_err().told().status, 503);
    let lock = stand.answers().name().unwrap();
    assert_eq!(
        stand.refused(|answers| answers.forget(&lock)).unwrap_err().told().status,
        503,
        "nobody is told that the texts are gone"
    );
    assert_eq!(stand.opened(PASSWORD, "t"), json!({"p": {"text": "before"}}));
    assert_eq!(stand.again().opened(PASSWORD, "t"), json!({"p": {"text": "before"}}));
}

/// Answers come in, one window opens them and another changes the password, all at once. Whoever is refused is told, and the file opens whole afterwards.
#[test]
fn two_windows_and_a_check_at_once_leave_the_file_whole() {
    let stand = Stand::shut("answers-windows");
    let refused = Mutex::new(Vec::new());
    let tell = |said: Result<(), Refusal>| {
        if let Err(refusal) = said {
            refused.lock().unwrap().push(refusal.word());
        }
    };
    std::thread::scope(|scope| {
        for person in ["p", "q"] {
            let answers = stand.answers();
            scope.spawn(move || {
                for task in 0..20 {
                    answers.keep(person, &format!("t{task}"), &format!("{person} {task}")).unwrap();
                }
            });
        }
        scope.spawn(|| tell(stand.answers().change(PASSWORD, NEXT)));
        scope.spawn(|| tell(stand.answers().unlock(PASSWORD).map(|_| ())));
    });
    let refused = refused.into_inner().unwrap();
    assert!(refused.iter().all(|word| ["busy", "wrong"].contains(word)), "{refused:?}");
    let stand = stand.again();
    let key = stand.answers().held().unwrap();
    let key = key.key(NEXT).or_else(|_| key.key(PASSWORD)).unwrap();
    for (person, texts) in stand.json()["texts"].as_object().unwrap() {
        assert_eq!(texts.as_object().unwrap().len(), 20);
        for (task, sealed) in texts.as_object().unwrap() {
            let words = Lock::unboxed(&key, Answers::ANSWER, sealed.as_str().unwrap()).unwrap();
            assert_eq!(words["text"], format!("{person} {}", task.trim_start_matches('t').trim_end_matches("@10")));
        }
    }
}
