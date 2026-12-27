//! A caravan whose category «Tales» is judged: eight participants answered one task, two answers more are spoiled on purpose. The scores are those of the
//! trial of 25.12.2026; the names and the texts are made up.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the tests' own")]

use crate::app::App;
use crate::nominations::{Answers, Book};
use crate::routes::AllRoutes;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) const PASSWORD: &str = "a password made up for a test";
/// The participants by their number in the book, their names, and what the three judges of the trial gave each.
pub(super) const TRIAL: [(&str, &str, [u64; 3]); 8] = [
    ("amber", "Zorblax Uncensored", [8, 9, 9]),
    ("birch", "Mirwen-Tokka 40B", [8, 8, 8]),
    ("cedar", "Velmora3.8-27B", [8, 8, 8]),
    ("dune", "Quillon Air", [7, 7, 7]),
    ("ember", "Brindex VarPulse", [9, 5, 5]),
    ("fjord", "Tavolin 2 Mini", [5, 4, 5]),
    ("grove", "Brindex VarPulse 9B", [3, 3, 3]),
    ("heath", "Ossifer-Kodo", [1, 1, 1]),
];
/// The spoiled answers and what the same judges gave them.
pub(super) const SPOILED: [(&str, [u64; 3]); 2] =
    [("two words of another tale", [4, 4, 4]), ("a paragraph is missing", [2, 2, 2])];
pub(super) const JUDGES: [(&str, &str); 3] = [("Ada", "Star 6"), ("Ben", "Number 5"), ("Cyd", "Tale 5")];
pub(super) const RULE: &str = "Five paragraphs, and the lamp is lit in the last one.";

/// The controller with an administrator, a viewer, and an agent that may write the tasks and the marks.
pub(super) struct Stand {
    pub folder: Arc<TestFolder>,
    pub app: Arc<App>,
    pub clock: Arc<HandClock>,
    routes: RouteTable,
    pub admin: String,
    pub viewer: String,
    pub agent: String,
    /// The task of the category.
    pub task: String,
}

impl Stand {
    pub fn new(name: &str) -> Self {
        let folder = Arc::new(TestFolder::new(name));
        let clock = HandClock::at(1_000);
        let app = Self::app(&folder, &clock);
        app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        app.auth.create_user("observer", "a test password", "viewer", 1_000).unwrap();
        let cookie = |id| format!("Cookie: caravan_session={}", app.auth.create_session(id, "local", "test", 1_000).unwrap());
        let (admin, viewer) = (cookie(1), cookie(2));
        let routes = AllRoutes::table().unwrap();
        let mut stand = Self { folder, app, clock, routes, admin, viewer, agent: String::new(), task: String::new() };
        stand.agent = stand.writer();
        stand
    }

    fn app(folder: &TestFolder, clock: &Arc<HandClock>) -> Arc<App> {
        let outside = [("CARAVAN_OUTSIDE_URL", "http://127.0.0.1:1"), ("CARAVAN_HUB_URL", "http://127.0.0.1:1")];
        TestApp::with_clock(&folder.path, &outside, Arc::<HandClock>::clone(clock))
    }

    /// One more account that may do all the owner may, by its cookie.
    pub fn second(&self) -> String {
        self.app.auth.create_user("second", "a test password", "admin", 1_000).unwrap();
        let accounts = self.app.auth.document().unwrap();
        let own = accounts["users"].as_array().unwrap().iter().find(|user| user["username"] == "second").unwrap();
        let session = self.app.auth.create_session(own["id"].as_i64().unwrap(), "local", "test", 1_000).unwrap();
        format!("Cookie: caravan_session={session}")
    }

    /// The caravan started anew over the same folder.
    pub fn again(&self) -> Arc<App> {
        Self::app(&self.folder, &self.clock)
    }

    /// The caravan stopped and started again.
    pub fn restarted(mut self) -> Self {
        self.app = self.again();
        self
    }

    /// Another hand over `app`, a caravan of this very folder, with the same accounts.
    pub fn beside(&self, app: Arc<App>) -> Self {
        Self {
            folder: Arc::clone(&self.folder),
            app,
            clock: Arc::clone(&self.clock),
            routes: AllRoutes::table().unwrap(),
            admin: self.admin.clone(),
            viewer: self.viewer.clone(),
            agent: self.agent.clone(),
            task: self.task.clone(),
        }
    }

    /// The same with the password made up, the category judged, its task there and every participant's answer waiting.
    pub fn answered(name: &str) -> Self {
        let mut stand = Self::new(name);
        assert_eq!(stand.owner("answers/make", json!({"password": PASSWORD})), (200, json!({"ok": true})));
        stand.edit("save", json!({"id": "review", "name": "Tales", "meaning": "Tells a tale whole.", "check": "judges"}));
        let spoiled: Vec<String> = SPOILED.iter().map(|(what, _)| format!("A tale of a lamp: {what}.")).collect();
        let task = json!({"text": "Tell the tale of the lamp.", "rule": RULE, "spoiled": spoiled});
        stand.task = stand.edit("tasks", json!({"nomination": "review", "add": [task]}))["ids"][0].as_str().unwrap().to_string();
        for (at, (person, name, _)) in TRIAL.iter().enumerate() {
            stand.joins(person, name);
            let task = stand.task.clone();
            stand.answers(person, &task, &format!("A tale of a lamp, told the {at}th way."));
        }
        stand
    }

    pub fn joins(&self, person: &str, name: &str) {
        let row =
            json!({"id": person, "name": name, "file": format!("{name}/{name}-Q4_K_M.gguf"), "engine": "basalt", "passes": 0});
        self.book(|book| book["participants"][person] = row);
    }

    /// What the check of the models does with an answer nothing is compared with: it keeps the text and marks the answer as waiting.
    pub fn answers(&self, person: &str, task: &str, text: &str) {
        Answers::of(&self.app).keep(person, task, text).unwrap();
        self.book(|book| {
            book["results"][person][task] = json!({"mark": "pending", "seconds": 20.5, "version": "7", "testedAt": "2026-12-25"})
        });
    }

    /// The same where the new text finds no room: the mark is another one, and the text is of the one before.
    pub fn answers_without_room(&self, person: &str) {
        self.edit("results", json!({"participant": person, "results": [{"task": self.task, "mark": "timeout", "seconds": 60}]}));
        self.book(|book| {
            book["results"][person][&self.task] =
                json!({"mark": "pending", "seconds": 30, "version": "7", "testedAt": "2026-12-26"});
        });
    }

    pub fn book(&self, edit: impl FnOnce(&mut Value)) {
        let done = Book::edit(&self.app.nominations, |book| {
            edit(book);
            Ok(Value::Null)
        });
        done.unwrap();
    }

    fn writer(&self) -> String {
        let ask = |body: Value| self.call(&self.admin, "POST", "/api/auth/agents", Some(&body)).1;
        let id = ask(json!({"action": "create", "name": "Scribe"}))["account"]["id"].clone();
        let token = ask(json!({"action": "issue", "id": id, "revision": 1, "expiresAt": 9_000_000}))["token"].clone();
        let grants = json!([{"action": "nominations.write", "target": {}}, {"action": "nominations.results", "target": {}}]);
        ask(json!({"action": "set-grants", "id": id, "revision": 2, "grants": grants}));
        format!("Authorization: Bearer {}", token.as_str().unwrap())
    }

    /// The status, and the body: a JSON one, or its words.
    pub fn call(&self, who: &str, method: &str, path: &str, body: Option<&Value>) -> (u16, Value) {
        self.sent(who, method, path, &body.map_or_else(String::new, Value::to_string))
    }

    /// The same for a body in its letters, which may be no JSON at all.
    pub fn sent(&self, who: &str, method: &str, path: &str, body: &str) -> (u16, Value) {
        let length = body.len();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: caravan.test\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n{who}\r\nConnection: close\r\n\r\n{body}"
        );
        let answer = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        let status = head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap_or_else(|_| json!(body)))
    }

    pub fn owner(&self, op: &str, body: Value) -> (u16, Value) {
        self.call(&self.admin, "POST", &format!("/api/nominations/{op}"), Some(&body))
    }

    /// The owner goes on without the judges who are not done, told that `done` are.
    pub fn finish(&self, done: u64) -> (u16, Value) {
        self.owner("judges/finish", json!({"nomination": "review", "done": done, "until": self.until()}))
    }

    /// The owner takes the keys back, told that `done` judges are done.
    pub fn revoke(&self, done: u64) -> (u16, Value) {
        self.owner("judges/revoke", json!({"nomination": "review", "done": done, "until": self.until()}))
    }

    /// The end of the round on the owner's page, by which both requests name it; of one that was there before, where the page shows none now.
    fn until(&self) -> i64 {
        self.judging()["round"]["until"].as_i64().unwrap_or(1)
    }

    /// A change of the book by the administrator, on the revision it stands at.
    pub fn edit(&self, op: &str, mut body: Value) -> Value {
        body["revision"] = Book::read(&self.app.nominations).unwrap()["revision"].clone();
        let (status, answer) = self.owner(op, body);
        assert_eq!(status, 200, "{op}: {answer}");
        answer
    }

    /// What `who` reads of the nominations: a person's page, or an agent's.
    pub fn page(&self, who: &str) -> Value {
        let path = if who == self.agent { "/api/agent/nominations" } else { "/api/nominations" };
        let (status, page) = self.call(who, "GET", path, None);
        assert_eq!(status, 200, "{page}");
        page
    }

    /// What the owner's page says of the judges of the category.
    pub fn judging(&self) -> Value {
        self.page(&self.admin)["judging"]["of"]["review"].clone()
    }

    pub fn mark(&self, person: &str) -> Value {
        self.page(&self.admin)["results"][person][&self.task].clone()
    }

    pub fn order(names: &[&str]) -> Value {
        json!({"nomination": "review", "judges": names, "language": "ru", "password": PASSWORD})
    }

    /// Gives the round `order` to its judges and brings the key of each out of its text.
    pub fn give(&self, order: Value) -> Vec<Judge<'_>> {
        let (status, given) = self.owner("judges/give", order);
        assert_eq!(status, 200, "{given}");
        given["texts"].as_array().unwrap().iter().map(|text| Judge::of(self, text)).collect()
    }

    /// The three judges of the trial, each of whom has said who it is.
    pub fn trial(&self) -> Vec<Judge<'_>> {
        let judges = self.give(Self::order(&JUDGES.map(|(name, _)| name)));
        for (judge, (_, model)) in judges.iter().zip(JUDGES) {
            assert_eq!(judge.start(json!(model)).0, 200);
        }
        judges
    }

    /// The answer behind a text the judges read: a participant's number, or what is spoiled in it.
    pub fn whose(text: &str) -> &'static str {
        let spoiled = SPOILED.iter().find(|(what, _)| text.contains(what)).map(|(what, _)| *what);
        let told = |at: usize| text.contains(&format!("told the {at}th way"));
        spoiled.unwrap_or_else(|| TRIAL.iter().enumerate().find(|(at, _)| told(*at)).unwrap().1.0)
    }

    /// What judge `at` of the trial gave each answer.
    pub fn points(at: usize) -> BTreeMap<&'static str, u64> {
        TRIAL
            .iter()
            .map(|(person, _, scores)| (*person, scores[at]))
            .chain(SPOILED.iter().map(|(what, scores)| (*what, scores[at])))
            .collect()
    }

    pub fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.app.paths.admin_state_file.with_file_name(name)).unwrap()
    }
}

/// A judge of the stand with the key its text holds.
pub(super) struct Judge<'stand> {
    stand: &'stand Stand,
    pub name: String,
    pub text: String,
    pub key: String,
}

impl<'stand> Judge<'stand> {
    pub fn of(stand: &'stand Stand, given: &Value) -> Self {
        let text = given["text"].as_str().unwrap().to_string();
        let key = text.split("Authorization: Bearer ").nth(1).unwrap().split_whitespace().next().unwrap().to_string();
        Self { stand, name: given["name"].as_str().unwrap().to_string(), text, key }
    }

    pub fn call(&self, method: &str, path: &str, body: Option<&Value>) -> (u16, Value) {
        self.stand.call(&format!("Authorization: Bearer {}", self.key), method, path, body)
    }

    pub fn start(&self, model: Value) -> (u16, Value) {
        self.call("POST", "/api/judge/start", Some(&json!({"agent": self.name, "model": model})))
    }

    pub fn answers(&self) -> (u16, Value) {
        self.call("GET", "/api/judge/answers", None)
    }

    pub fn scores(&self, scores: &Value) -> (u16, Value) {
        self.call("POST", "/api/judge/scores", Some(&json!({"scores": scores})))
    }

    /// The numbers of this judge and whose answer stands under each, as the text tells the test and nobody else.
    pub fn numbers(&self) -> BTreeMap<u64, &'static str> {
        let (status, read) = self.answers();
        assert_eq!(status, 200, "{read}");
        read["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| (one["no"].as_u64().unwrap(), Stand::whose(one["text"].as_str().unwrap())))
            .collect()
    }

    /// The lines of judge `at` of the trial under this judge's own numbers.
    pub fn lines(&self, at: usize) -> Vec<Value> {
        let points = Stand::points(at);
        self.numbers()
            .into_iter()
            .map(|(no, whose)| json!({"no": no, "score": points[whose], "why": format!("{} says of {whose}", self.name)}))
            .collect()
    }

    /// Scores every answer as judge `at` of the trial did.
    pub fn judge(&self, at: usize) -> (u16, Value) {
        self.scores(&json!(self.lines(at)))
    }
}
