//! Who opens an answer, who does not even hear that there is one, and what becomes of a text when its task or its mark changes.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the test's own, and answers it compares itself")]

use crate::app::App;
use crate::domain::author::Author;
use crate::nominations::{Answers, Book, Change};
use crate::routes::AllRoutes;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use net::Base64Std;
use plumbing::Log;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

const PAGE: &str = "/api/nominations";
const PASSWORD: &str = "a password made up for a test";
const TEXT: &str = "The seventh lamp was never lit.\nANSWER: 7";

/// The controller with an administrator, a viewer and an agent that holds both rights over the nominations; two participants, and three tasks in two
/// categories.
struct Stand {
    folder: TestFolder,
    app: Arc<App>,
    routes: RouteTable,
    admin: String,
    viewer: String,
    agent: String,
}

impl Stand {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let outside = [("CARAVAN_OUTSIDE_URL", "http://127.0.0.1:1"), ("CARAVAN_HUB_URL", "http://127.0.0.1:1")];
        let app = TestApp::with_clock(&folder.path, &outside, HandClock::at(1_000));
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        app.auth.create_user("observer", "a test password", "viewer", 1_000).unwrap();
        let cookie = |id| format!("Cookie: caravan_session={}", app.auth.create_session(id, "local", "test", 1_000).unwrap());
        let (admin, viewer) = (cookie(1), cookie(2));
        let mut stand = Self { folder, routes: AllRoutes::table().unwrap(), app, admin, viewer, agent: String::new() };
        stand.agent = stand.writer();
        Book::edit(&stand.app.nominations, |book| {
            for id in ["p", "q"] {
                book["participants"][id] = json!({"id": id, "name": format!("Person {id}")});
            }
            for (id, category) in [("t1", "code"), ("t2", "code"), ("t3", "logic")] {
                book["tasks"][id] = json!({"id": id, "nomination": category, "text": format!("Question {id}?"), "at": 900});
                for person in ["p", "q"] {
                    book["results"][person][id] = json!({"mark": "no", "seconds": 1});
                }
            }
            Ok(Value::Null)
        })
        .unwrap();
        stand
    }

    /// The same with the password made up and every answer kept.
    fn full(name: &str) -> Self {
        let stand = Self::new(name);
        assert_eq!(stand.admin("answers/make", json!({"password": PASSWORD})), (200, json!({"ok": true})));
        for (person, task) in stand.pairs() {
            Answers::of(&stand.app).keep(person, task, &format!("{person} {task}: {TEXT}")).unwrap();
        }
        stand
    }

    fn pairs(&self) -> [(&'static str, &'static str); 6] {
        [("p", "t1"), ("p", "t2"), ("p", "t3"), ("q", "t1"), ("q", "t2"), ("q", "t3")]
    }

    fn writer(&self) -> String {
        let ask = |body: Value| self.call(&self.admin, "POST", "/api/auth/agents", Some(body)).1;
        let id = ask(json!({"action": "create", "name": "Scribe"}))["account"]["id"].clone();
        let token = ask(json!({"action": "issue", "id": id, "revision": 1, "expiresAt": 9_000}))["token"].clone();
        let grants = json!([{"action": "nominations.write", "target": {}}, {"action": "nominations.results", "target": {}}]);
        ask(json!({"action": "set-grants", "id": id, "revision": 2, "grants": grants}));
        format!("Authorization: Bearer {}", token.as_str().unwrap())
    }

    /// The status, and the body: a JSON one, or its words.
    fn call(&self, who: &str, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let body = body.map_or_else(String::new, |body| body.to_string());
        let length = body.len();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n{who}\r\nConnection: close\r\n\r\n{body}"
        );
        let answer = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap_or_else(|_| json!(body)))
    }

    fn admin(&self, op: &str, body: Value) -> (u16, Value) {
        self.call(&self.admin, "POST", &format!("{PAGE}/{op}"), Some(body))
    }

    /// The answers the administrator is shown for the right password, or the whole refusal.
    fn open(&self, mut asked: Value) -> (u16, Value) {
        asked["password"] = json!(PASSWORD);
        let (status, mut said) = self.admin("answers/open", asked);
        (status, if status == 200 { said["answers"].take() } else { said })
    }

    /// A change of the book by the administrator, on the revision it stands at.
    fn edit(&self, op: &str, mut body: Value) -> u64 {
        body["revision"] = Book::read(&self.app.nominations).unwrap()["revision"].clone();
        let (status, answer) = self.admin(op, body);
        assert_eq!(status, 200, "{op}: {answer}");
        answer["revision"].as_u64().unwrap()
    }

    fn page(&self, who: &str) -> Value {
        self.call(who, "GET", PAGE, None).1
    }

    /// What the page says is kept, in one line for each participant.
    fn kept(&self) -> String {
        let kept = self.page(&self.admin)["answers"]["kept"].clone();
        let line =
            |tasks: &Value| tasks.as_array().unwrap().iter().map(|task| task.as_str().unwrap()).collect::<Vec<_>>().join(" ");
        kept.as_object()
            .unwrap()
            .iter()
            .map(|(person, tasks)| format!("{person}: {}", line(tasks)))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// What gives each of `words` away in a text: the word as it is, and in base64 at any of its three places.
fn signs(words: &[&str]) -> Vec<String> {
    let hidden = |word: &str, at: usize| {
        let whole = Base64Std::encode(&[&vec![b' '; at], word.as_bytes()].concat());
        let (from, end) = ((at * 4).div_ceil(3), (at + word.len()) * 4 / 3);
        whole[from..end].to_string()
    };
    words.iter().flat_map(|word| std::iter::once((*word).to_string()).chain((0..3).map(|at| hidden(word, at)))).collect()
}

/// Every file under `folder` that holds one of `words`.
fn told(folder: &Path, words: &[&str]) -> Vec<String> {
    let signs = signs(words);
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for one in std::fs::read_dir(next).unwrap() {
            let path = one.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let held = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
            found.extend(signs.iter().filter(|sign| held.contains(*sign)).map(|sign| format!("{}: {sign}", path.display())));
        }
    }
    found
}

#[test]
fn an_administrator_opens_and_nobody_else_is_let_to_the_door() {
    let s = Stand::full("answers-http");
    let ask = json!({"password": PASSWORD, "task": "t1"});
    for op in ["make", "open", "change", "forget"] {
        let path = format!("{PAGE}/answers/{op}");
        assert_eq!(s.call(&s.viewer, "POST", &path, Some(ask.clone())).0, 403, "a viewer: {op}");
        assert_eq!(s.call("X-No: one", "POST", &path, Some(ask.clone())).0, 401, "nobody: {op}");
        let agent = s.call(&s.agent, "POST", &path, Some(ask.clone()));
        assert!([401, 403].contains(&agent.0), "an agent: {op}: {agent:?}");
        let own = s.call(&s.agent, "POST", &format!("/api/agent/nominations/answers/{op}"), Some(ask.clone()));
        assert!([401, 403, 404].contains(&own.0), "an agent at an address of its own: {op}: {own:?}");
        assert!(!agent.1.to_string().contains("lamp") && !own.1.to_string().contains("lamp"));
    }
    let text = |person: &str| json!({"text": format!("{person} t1: {TEXT}")});
    assert_eq!(s.open(json!({"task": "t1"})), (200, json!({"p": text("p"), "q": text("q")})));
    assert_eq!(s.open(json!({"task": "t1", "participant": "q"})), (200, json!({"q": text("q")})));
}

#[test]
fn a_viewer_and_an_agent_see_the_marks_and_no_word_of_the_answers() {
    let s = Stand::full("answers-roles");
    let page = s.page(&s.admin);
    let lock = page["answers"]["lock"].as_str().unwrap();
    assert_eq!(s.kept(), "p: t1 t2 t3, q: t1 t2 t3");
    let boxes = std::fs::read_to_string(s.app.paths.admin_state_file.with_file_name("nomination-answers.json")).unwrap();
    let boxes: Value = serde_json::from_str(&boxes).unwrap();
    let agent = s.call(&s.agent, "GET", "/api/agent/nominations", None).1;
    for (who, page) in [("a viewer", s.page(&s.viewer)), ("an agent", agent)] {
        assert_eq!(page["results"]["p"]["t1"]["mark"], "no", "{who}");
        assert_eq!(page["tasks"]["t1"]["asked"], 2, "{who}");
        assert!(page.get("answers").is_none(), "{who}: {}", page["answers"]);
        let words = page.to_string();
        for said in [lock, boxes["texts"]["p"]["t1@900"].as_str().unwrap(), "lamp"] {
            assert!(!words.contains(said), "{who} is told {said}");
        }
    }
    assert!(!page.to_string().contains(boxes["texts"]["p"]["t1@900"].as_str().unwrap()), "not even the page gets a shut one");
}

/// What nobody is to find where the answers are not opened.
const SECRETS: [&str; 4] = [PASSWORD, "another password of the test", TEXT, "The seventh lamp"];

#[test]
fn neither_the_password_nor_an_answer_is_in_any_file_or_refusal() {
    let s = Stand::full("answers-nowhere");
    let next = SECRETS[1];
    assert_eq!(s.admin("answers/open", json!({"password": PASSWORD, "task": "t1"})).0, 200);
    let refusals = [
        (s.admin("answers/open", json!({"password": next, "task": "t1"})), 403, "answersWrong"),
        (s.admin("answers/make", json!({"password": next})), 409, "answersMade"),
        (s.admin("answers/change", json!({"password": next, "next": PASSWORD})), 403, "answersWrong"),
        (s.admin("answers/open", json!({"password": PASSWORD, "task": "t1", "text": TEXT})), 400, "nominationInvalid"),
        (s.admin("answers/open", json!({"password": [PASSWORD], "task": "t1"})), 400, "nominationInvalid"),
        (s.admin("answers/make", json!({"password": ""})), 400, "nominationInvalid"),
        (s.admin("answers/make", json!({"password": "7 signs"})), 400, "answersShort"),
    ];
    for ((status, answer), wanted, key) in refusals {
        assert_eq!((status, answer["key"].as_str().unwrap()), (wanted, key), "{answer}");
        assert!(![PASSWORD, next, "lamp"].iter().any(|word| answer.to_string().contains(word)), "{answer}");
    }
    assert_eq!(s.admin("answers/change", json!({"password": PASSWORD, "next": next})).0, 200);
    s.app.agent_access.save_audit(None);
    s.app.admin.save().unwrap();
    assert_eq!(told(&s.folder.path, &SECRETS), Vec::<String>::new());
    std::fs::write(s.folder.path.join("data/leak.log"), format!("x{}", Base64Std::encode(format!("ab{TEXT}").as_bytes())))
        .unwrap();
    assert!(!told(&s.folder.path, &[TEXT]).is_empty(), "negative: this search finds a text in base64");
    Log::line(ASKED);
}

/// The last word of the test above in the log.
const ASKED: &str = "all of it was asked";

/// The test above once more, in a process of its own and with its words not caught: what the controller said to its log while it was asked all that.
#[test]
fn neither_the_password_nor_an_answer_is_in_the_log() {
    let (_, tests) = module_path!().split_once("::").unwrap();
    let test = format!("{tests}::neither_the_password_nor_an_answer_is_in_any_file_or_refusal");
    let ran = Command::new(std::env::current_exe().unwrap()).args([&test, "--exact", "--nocapture"]).output().unwrap();
    let log = String::from_utf8_lossy(&[ran.stdout, ran.stderr].concat()).into_owned();
    assert!(ran.status.success() && log.contains(ASKED), "it was not asked, or its log was not read: {log}");
    assert_eq!(signs(&SECRETS).into_iter().filter(|sign| log.contains(sign)).collect::<Vec<_>>(), Vec::<String>::new());
}

/// Nothing goes by itself. What can come back keeps its texts, and only what is deleted for good lets them go.
#[test]
fn a_text_goes_only_with_a_task_that_is_deleted_for_good() {
    let s = Stand::full("answers-follow");
    let all = "p: t1 t2 t3, q: t1 t2 t3";
    s.edit("save", json!({"id": "code", "hidden": true}));
    s.edit("save", json!({"id": "code", "hidden": false}));
    s.edit("participants", json!({"participant": "q", "hidden": true}));
    s.edit("participants", json!({"participant": "q", "hidden": false}));
    let removed = s.edit("tasks", json!({"nomination": "code", "remove": ["t1"]}));
    s.edit("tasks", json!({"nomination": "code", "replace": [{"task": "t2", "text": "A harder one?"}]}));
    assert_eq!(s.kept(), all, "a removed task keeps its texts");
    s.edit("undo", json!({"change": removed}));
    assert_eq!(s.kept(), all);
    s.edit("delete", json!({"task": "t2"}));
    assert_eq!(s.kept(), "p: t1 t3, q: t1 t3");
    s.edit("delete", json!({"nomination": "logic"}));
    assert_eq!(s.kept(), "p: t1, q: t1");
    assert_eq!(s.open(json!({"task": "t2"})), (200, json!({})));
    let file = std::fs::read_to_string(s.app.paths.admin_state_file.with_file_name("nomination-answers.json")).unwrap();
    let held = |task: &str| file.contains(&format!("\"{task}@900\""));
    assert_eq!(["t1", "t2", "t3"].map(held), [true, false, false], "the disk lets them go too: {file}");
}

/// An adding undone can be done again, and the task comes back with its number: it is not deleted for good.
#[test]
fn a_task_whose_adding_was_undone_keeps_its_text() {
    let s = Stand::full("answers-undone");
    let added = s.edit("tasks", json!({"nomination": "code", "add": [{"text": "And one more?"}]}));
    let task = format!("t{added}-1");
    Answers::of(&s.app).keep("p", &task, TEXT).unwrap();
    let undone = s.edit("undo", json!({"change": added}));
    assert!(s.page(&s.admin)["tasks"].get(&task).is_none());
    s.edit("undo", json!({"change": undone}));
    assert_eq!(s.open(json!({"task": task})), (200, json!({"p": {"text": TEXT}})));
}

/// An agent marks one answer itself, and the operator takes that back. The text is of neither mark any more, and says so.
#[test]
fn a_text_under_a_mark_somebody_put_anew_says_so() {
    let s = Stand::full("answers-remarked");
    let revision = Book::read(&s.app.nominations).unwrap()["revision"].clone();
    let marks = json!({"revision": revision, "participant": "p", "results": [{"task": "t2", "mark": "yes"}]});
    let said = s.call(&s.agent, "POST", "/api/agent/nominations/results", Some(marks));
    assert_eq!(said.0, 200, "{}", said.1);
    let text = |person: &str| json!({"text": format!("{person} t2: {TEXT}")});
    let mut old = text("p");
    old["remarked"] = json!(true);
    assert_eq!(s.kept(), "p: t1 t2 t3, q: t1 t2 t3");
    assert_eq!(s.open(json!({"task": "t2"})), (200, json!({"p": old, "q": text("q")})));
    assert!(s.open(json!({"task": "t1"})).1["p"].get("remarked").is_none());
    Answers::of(&s.app).keep("p", "t2", "a new try").unwrap();
    assert_eq!(s.open(json!({"task": "t2", "participant": "p"})), (200, json!({"p": {"text": "a new try"}})));
    s.edit("undo", json!({"change": said.1["revision"]}));
    assert_eq!(s.open(json!({"task": "t2", "participant": "p"})).1, json!({"p": {"text": "a new try", "remarked": true}}));
}

/// The rows of a check stand in the history while the book keeps its revision, so the rows after them run ahead of it. A mark put then is found by its own row.
#[test]
fn a_text_says_so_after_a_check_of_the_models_too() {
    let s = Stand::full("answers-after-check");
    let checked = Book::edit(&s.app.nominations, |book| {
        book["check"] = json!({"state": "running", "done": 0, "queue": [["q", "t1", "build"]]});
        let marks = json!({"revision": book["revision"], "participant": "q", "results": [{"task": "t1", "mark": "yes"}]});
        Change::apply(book, &json!({}), "checked", &marks, Author::Operator("operator"), 1_000)
    })
    .unwrap();
    let revision = s.edit("results", json!({"participant": "p", "results": [{"task": "t2", "mark": "yes"}]}));
    assert_eq!(checked["change"]["id"], revision, "the row of the check has the number of the next revision");
    let remarked = |task: &str| s.open(json!({"task": task, "participant": "p"})).1["p"]["remarked"].clone();
    assert_eq!(["t1", "t2"].map(remarked), [Value::Null, json!(true)]);
}

/// Whose answer waits for the judges nobody is told until they are done. The owner is nobody here too.
#[test]
fn an_answer_that_waits_for_its_judges_stays_shut() {
    let s = Stand::full("answers-pending");
    let mark = |mark: &str| {
        Book::edit(&s.app.nominations, |book| {
            book["results"]["p"]["t1"]["mark"] = json!(mark);
            Ok(Value::Null)
        })
        .unwrap();
    };
    mark("pending");
    let (status, refused) = s.open(json!({"task": "t1", "participant": "p"}));
    assert_eq!((status, &refused["key"]), (409, &json!("answersPending")));
    assert!(!refused.to_string().contains("lamp"));
    let q = json!({"text": format!("q t1: {TEXT}")});
    assert_eq!(s.open(json!({"task": "t1"})), (200, json!({"p": {"pending": true}, "q": q})));
    assert_eq!(s.open(json!({"task": "t1", "participant": "q"})), (200, json!({"q": q})));
    mark("no");
    assert_eq!(s.open(json!({"task": "t1", "participant": "p"})).0, 200, "the judges are done");
}

#[test]
fn a_change_that_is_refused_takes_no_text() {
    let s = Stand::full("answers-refused");
    assert_eq!(s.admin("tasks", json!({"revision": 9, "nomination": "code", "remove": ["t1"]})).0, 409);
    let marks = json!({"revision": 9, "participant": "p", "results": [{"task": "t2", "mark": "yes"}]});
    assert_eq!(s.call(&s.agent, "POST", "/api/agent/nominations/results", Some(marks)).0, 409);
    assert_eq!(s.kept(), "p: t1 t2 t3, q: t1 t2 t3");
}

#[test]
fn a_forgotten_password_leaves_the_marks() {
    let s = Stand::full("answers-forgotten");
    let before = s.page(&s.admin);
    let lock = before["answers"]["lock"].clone();
    assert_eq!(s.admin("answers/forget", json!({"lock": "another"})).1["key"], "answersMade");
    assert_eq!(s.admin("answers/forget", json!({"lock": lock})), (200, json!({"ok": true})));
    let after = s.page(&s.admin);
    assert_eq!(after["answers"], json!({"lock": null, "kept": {}, "texts": 0}));
    assert_eq!(after["results"], before["results"]);
    assert_eq!(after["revision"], before["revision"]);
    assert_eq!(s.admin("answers/open", json!({"password": PASSWORD, "task": "t1"})).1["key"], "answersNoPassword");
}

#[test]
fn a_page_is_told_why_the_file_does_not_read() {
    let folder = TestFolder::new("answers-page-unread");
    let state = folder.path.join("data/state");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("nomination-answers.json"), "{").unwrap();
    let app = TestApp::over(&folder.path, &[]);
    let said = Answers::of(&app).page(&Book::read(&app.nominations).unwrap());
    assert_eq!((&said["lock"], &said["kept"]), (&Value::Null, &json!({})));
    assert_eq!(said["refused"]["key"], "answersUnread");
    assert_eq!(said["refused"]["params"]["file"], "nomination-answers.json");
    assert!(!said["refused"]["params"]["why"].as_str().unwrap().is_empty());
}
