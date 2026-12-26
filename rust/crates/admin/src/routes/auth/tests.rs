//! The sign-ins as the page reads and closes them (#768): through the server, the way a browser asks.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use crate::app::App;
use crate::routes::AllRoutes;
use crate::store::auth::AuthStore;
use crate::tests::{HandClock, Meanwhile, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use net::Sha256;
use serde_json::{Value, json};
use std::sync::Arc;

const OVERVIEW: &str = "/api/auth/overview";
const CLOSE: &str = "/api/auth/sessions/revoke";
const LOGIN: &str = "/api/auth/login";
const SETUP: &str = "/api/auth/setup";
const DAY: u64 = 24 * 3600;
const MAC: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/19.0 Safari/605.1.15";
const PHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/19.0 Mobile/15E148 Safari/604.1";

/// A controller with one administrator and one viewer, and a clock in the test's hand.
struct SignIns {
    folder: TestFolder,
    clock: Arc<HandClock>,
    app: Arc<App>,
    routes: RouteTable,
}

impl SignIns {
    const OPERATOR: i64 = 1;
    const OBSERVER: i64 = 2;

    fn new(name: &str) -> Self {
        let stand = Self::with_nobody(name);
        stand.app.auth.create_user("operator", "a test password", "admin", 1_000).unwrap();
        stand.app.auth.create_user("observer", "a test password", "viewer", 1_000).unwrap();
        stand
    }

    /// The same controller with no account yet.
    fn with_nobody(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let clock = HandClock::at(1_000_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        Self { folder, clock, app, routes: AllRoutes::table().unwrap() }
    }

    /// A sign-in of account `user` made now by what calls itself `agent`: the cookie it holds.
    fn sign_in(&self, user: i64, agent: &str) -> String {
        let token = self.app.auth.create_session(user, "local", agent, self.app.now_whole()).unwrap();
        format!("{}={token}", AuthStore::SESSION_COOKIE)
    }

    /// What the list calls the sign-in that holds `cookie`.
    fn id(cookie: &str) -> String {
        let token = cookie.split_once('=').unwrap().1;
        Sha256::of(token.as_bytes()).chars().take(12).collect()
    }

    /// The head and the body of the answer to `method path`, asked with `cookie`.
    fn answer(&self, method: &str, path: &str, cookie: &str, body: Option<&Value>) -> (String, Value) {
        let body = body.map_or_else(String::new, Value::to_string);
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let response = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        (head.to_string(), serde_json::from_str(body).unwrap())
    }

    fn call(&self, method: &str, path: &str, cookie: &str, body: Option<&Value>) -> (u16, Value) {
        let (head, said) = self.answer(method, path, cookie, body);
        (head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap(), said)
    }

    /// The sign-ins as the page that holds `cookie` reads them.
    fn listed(&self, cookie: &str) -> Vec<Value> {
        let (status, said) = self.call("GET", OVERVIEW, cookie, None);
        assert_eq!(status, 200, "{said}");
        said["sessions"].as_array().unwrap().clone()
    }

    /// The ids of `rows` whose `field` is `wanted`, in the order of the letters.
    fn those(rows: &[Value], field: &str, wanted: &Value) -> Vec<String> {
        let mut ids: Vec<String> =
            rows.iter().filter(|row| row.get(field) == Some(wanted)).map(|row| row["id"].as_str().unwrap().to_string()).collect();
        ids.sort();
        ids
    }

    fn ids(cookies: &[&String]) -> Vec<String> {
        let mut ids: Vec<String> = cookies.iter().map(|cookie| Self::id(cookie)).collect();
        ids.sort();
        ids
    }
}

#[test]
fn the_list_marks_the_sign_in_the_request_came_from_and_no_other() {
    let stand = SignIns::new("sign-ins-current");
    let (mac, phone) = (stand.sign_in(SignIns::OPERATOR, MAC), stand.sign_in(SignIns::OPERATOR, PHONE));
    let observer = stand.sign_in(SignIns::OBSERVER, MAC);
    let all = [&mac, &phone, &observer];
    for own in all {
        let rows = stand.listed(own);
        let others: Vec<&String> = all.into_iter().filter(|cookie| *cookie != own).collect();
        assert_eq!(SignIns::those(&rows, "current", &json!(true)), [SignIns::id(own)]);
        assert_eq!(
            SignIns::those(&rows, "current", &json!(false)),
            SignIns::ids(&others),
            "negative: each other one is said not to be it"
        );
    }
}

#[test]
fn a_sign_in_says_its_device_and_says_nothing_where_the_device_is_not_known() {
    let stand = SignIns::new("sign-ins-device");
    let own = stand.sign_in(SignIns::OPERATOR, MAC);
    let device_of = |agent: &str| {
        let made = SignIns::id(&stand.sign_in(SignIns::OPERATOR, agent));
        let rows = stand.listed(&own);
        rows.into_iter().find(|row| row["id"] == made).unwrap().as_object().unwrap().get("device").cloned()
    };
    let browser = |name: &str| Some(json!({"kind": "browser", "name": name}));
    let script = |name: &str| Some(json!({"kind": "script", "name": name}));
    assert_eq!(device_of(MAC), browser("Mac"));
    assert_eq!(device_of(PHONE), browser("iPhone"), "its line names Mac OS X too");
    assert_eq!(device_of("python-requests/2.32.3"), script("Python"));
    for agent in ["", "Mozilla/5.0", "Mozilla/5.0 (compatible; SomethingNew/1.0)", "нечто"] {
        assert_eq!(device_of(agent), Some(Value::Null), "negative: {agent:?} names no device, and no guess is made");
    }
}

/// The accounts' file as the release before this one leaves it: the line of the browser is kept there whole up to 160 letters, and only the answer
/// cut it. So a sign-in made before is named at once, and the file needs no move.
#[test]
fn a_sign_in_made_before_this_release_says_its_device_too() {
    let mut stand = SignIns::new("sign-ins-before");
    let own = stand.sign_in(SignIns::OPERATOR, PHONE);
    let file = stand.app.paths.auth_db.with_file_name("auth.json");
    let kept: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let fields: Vec<&String> = kept["sessions"][0].as_object().unwrap().keys().collect();
    assert_eq!(fields, ["tokenHash", "userId", "createdAt", "expiresAt", "lastSeen", "ip", "ua"], "a sign-in is kept as it was");
    let before = json!({"tokenHash": Sha256::of(b"a token of before"), "userId": 1, "createdAt": 900_000, "expiresAt": 2_000_000,
        "lastSeen": 990_000, "ip": "local", "ua": MAC});
    let mut document = kept;
    document["sessions"].as_array_mut().unwrap().push(before);
    std::fs::write(&file, document.to_string()).unwrap();
    stand.app = TestApp::with_clock(&stand.folder.path, &[], stand.clock.clone());
    let rows = stand.listed(&own);
    let of_before = rows.iter().find(|row| row["createdAt"] == 900_000).unwrap();
    assert_eq!(of_before.get("device"), Some(&json!({"kind": "browser", "name": "Mac"})));
    assert_eq!((of_before.get("current"), of_before.get("old")), (Some(&json!(false)), Some(&json!(false))));
}

/// A page that is open asks by itself, and each of its requests is a visit: whatever it asks, its sign-in is not one nobody used.
#[test]
fn a_sign_in_is_old_after_a_week_without_a_visit_and_an_open_page_visits() {
    let stand = SignIns::new("sign-ins-old");
    let (own, left, open) =
        (stand.sign_in(SignIns::OPERATOR, MAC), stand.sign_in(SignIns::OPERATOR, PHONE), stand.sign_in(SignIns::OBSERVER, MAC));
    stand.clock.pass(7 * DAY - 1);
    assert_eq!(stand.call("GET", "/api/settings/backups", &open, None).0, 200);
    assert_eq!(
        SignIns::those(&stand.listed(&own), "old", &json!(true)),
        Vec::<String>::new(),
        "negative: a second short of a week"
    );
    stand.clock.pass(1);
    let rows = stand.listed(&own);
    assert_eq!(SignIns::those(&rows, "old", &json!(true)), [SignIns::id(&left)]);
    assert_eq!(SignIns::those(&rows, "old", &json!(false)), SignIns::ids(&[&own, &open]));
}

/// The button closes the sign-ins its page showed old, by their ids. One that came back between the look and the press stays, and so does one the
/// page did not show, though it is old too.
#[test]
fn the_old_sign_ins_named_are_closed_but_for_one_that_came_back() {
    let stand = SignIns::new("sign-ins-close-old");
    let (own, left) = (stand.sign_in(SignIns::OPERATOR, MAC), stand.sign_in(SignIns::OPERATOR, PHONE));
    let (back, unnamed) = (stand.sign_in(SignIns::OBSERVER, MAC), stand.sign_in(SignIns::OBSERVER, PHONE));
    stand.clock.pass(8 * DAY);
    assert_eq!(SignIns::those(&stand.listed(&own), "old", &json!(true)), SignIns::ids(&[&left, &back, &unnamed]));
    assert_eq!(stand.call("GET", "/api/settings/backups", &back, None).0, 200, "it came back");
    let named = json!({"old": [SignIns::id(&left), SignIns::id(&back), SignIns::id(&own), "000000000000"]});
    let (status, said) = stand.call("POST", CLOSE, &own, Some(&named));
    assert_eq!(
        (status, said),
        (200, json!({"ok": true, "revoked": 1, "kept": [SignIns::id(&back), SignIns::id(&own)]})),
        "one that is gone already is neither closed nor kept"
    );
    let rows = stand.listed(&own);
    let mut left_now: Vec<String> = rows.iter().map(|row| row["id"].as_str().unwrap().to_string()).collect();
    left_now.sort();
    assert_eq!(left_now, SignIns::ids(&[&own, &back, &unnamed]));
    assert_eq!(stand.call("GET", OVERVIEW, &left, None).0, 401, "the closed one is out");
}

/// Whoever closes a sign-in means it for good: a device that was lost comes in by it no more, after the controller starts anew too.
#[test]
fn a_closed_old_sign_in_stays_closed_after_a_restart() {
    let mut stand = SignIns::new("sign-ins-closed-restart");
    let left = stand.sign_in(SignIns::OPERATOR, PHONE);
    stand.clock.pass(8 * DAY);
    let own = stand.sign_in(SignIns::OPERATOR, MAC);
    let (status, said) = stand.call("POST", CLOSE, &own, Some(&json!({"old": [SignIns::id(&left)]})));
    assert_eq!((status, &said["revoked"]), (200, &json!(1)), "{said}");
    stand.app = TestApp::with_clock(&stand.folder.path, &[], stand.clock.clone());
    assert_eq!(stand.call("GET", OVERVIEW, &left, None).0, 401);
    assert_eq!(stand.listed(&own).len(), 1, "negative: the one that was not closed is in");
}

#[test]
fn a_list_of_old_sign_ins_that_is_no_list_closes_nothing() {
    let stand = SignIns::new("sign-ins-close-odd");
    let (own, left) = (stand.sign_in(SignIns::OPERATOR, MAC), stand.sign_in(SignIns::OPERATOR, PHONE));
    stand.clock.pass(8 * DAY);
    for odd in [json!(true), json!("all"), json!([1]), json!({"id": SignIns::id(&left)}), Value::Null] {
        let (status, said) = stand.call("POST", CLOSE, &own, Some(&json!({"old": odd})));
        assert_eq!(status, 400, "{odd}: {said}");
        assert!(said["error"].as_str().unwrap().contains("old is the list of ids"), "{odd}: {said}");
    }
    assert_eq!(stand.call("POST", CLOSE, &own, Some(&json!({"old": []}))), (200, json!({"ok": true, "revoked": 0, "kept": []})));
    assert_eq!(stand.listed(&own).len(), 2, "negative: nobody was closed");
}

/// A viewer closes no sign-in, whatever its request says: the store is as it was.
#[test]
fn a_viewer_closes_no_sign_in() {
    let stand = SignIns::new("sign-ins-viewer");
    let (own, observer) = (stand.sign_in(SignIns::OPERATOR, MAC), stand.sign_in(SignIns::OBSERVER, PHONE));
    stand.clock.pass(8 * DAY);
    let old = json!({"old": [SignIns::id(&own)]});
    for body in [old, json!({"others": true}), json!({"id": SignIns::id(&own)})] {
        assert_eq!(stand.call("POST", CLOSE, &observer, Some(&body)).0, 403, "{body}");
    }
    assert_eq!(stand.listed(&observer).len(), 2);
}

/// There is no way back in without an administrator, and a viewer is none (#768). The page hears it as it hears the refusal to demote the last one.
#[test]
fn the_last_administrator_is_not_deleted_though_a_viewer_is_there() {
    let stand = SignIns::new("sign-ins-last-admin");
    let own = stand.sign_in(SignIns::OPERATOR, MAC);
    let ask = |body: &Value| stand.call("POST", "/api/auth/users", &own, Some(body));
    let demote = ask(&json!({"action": "set-role", "username": "operator", "role": "viewer"}));
    assert_eq!((demote.0, &demote.1["error"]), (400, &json!("cannot demote the last admin")));
    let (status, said) = ask(&json!({"action": "delete", "username": "operator"}));
    assert_eq!((status, &said["error"]), (400, &json!("cannot delete the last admin")), "{said}");
    assert_eq!(stand.listed(&own).len(), 1, "the operator is still in");
    assert_eq!(ask(&json!({"action": "delete", "username": "observer"})).0, 200, "negative: a viewer goes");
}

/// A settings import comes between the look at a password and the writing of its sign-in (#768). Nobody is signed in: the browser gets no cookie, and the person
/// reads what a wrong password reads. The same request with no import in between signs the person in.
#[test]
fn a_sign_in_that_an_import_overtook_is_answered_as_a_wrong_password() {
    let stand = SignIns::new("sign-ins-import");
    let enter = |password: &str| stand.answer("POST", LOGIN, "", Some(&json!({"username": "operator", "password": password})));
    let cookie_of = |head: &str| {
        let set = head.lines().find_map(|line| line.strip_prefix("Set-Cookie: "));
        set.and_then(|set| set.split(';').next()).map(str::to_string)
    };
    let mut imported = stand.app.auth.document().unwrap();
    imported["users"][0]["username"] = json!("imported");

    let (wrong, told_wrong) = enter("another password");
    assert!(wrong.starts_with("HTTP/1.1 401 "), "{wrong}");
    let (entered, _) = enter("a test password");
    let (_, who) = stand.call("GET", OVERVIEW, &cookie_of(&entered).unwrap(), None);
    assert_eq!((&who["user"], &who["role"]), (&json!("operator"), &json!("admin")), "negative: no import, and the person is in");

    let app = Arc::clone(&stand.app);
    let import = Meanwhile::before_a_change(move || {
        app.auth.replace_document(imported.as_object().unwrap().clone()).unwrap();
        true
    });
    let (overtaken, told) = enter("a test password");
    drop(import);
    assert!(overtaken.starts_with("HTTP/1.1 401 "), "{overtaken}");
    assert_eq!((told, cookie_of(&overtaken)), (told_wrong, None));
    assert_eq!(stand.app.auth.document().unwrap()["sessions"], json!([]), "nobody is signed in to the accounts that came");
}

/// The first account is created in one step (#772).
#[test]
fn the_first_account_is_created_in_one_step() {
    let stand = SignIns::with_nobody("first-account");
    let ask = |name: &str| stand.call("POST", SETUP, "", Some(&json!({"username": name, "password": "a test password"})));
    // The other's account is made ready beforehand: a password takes its time to work out, and a question has 10 s.
    let accounts = || stand.app.auth.document().unwrap().as_object().unwrap().clone();
    let nobody = accounts();
    stand.app.auth.create_user("operator", "a test password", "", 1_000).unwrap();
    let one = accounts();
    stand.app.auth.replace_document(nobody).unwrap();
    let app = Arc::clone(&stand.app);
    let meanwhile = Meanwhile::before_a_change(move || {
        app.auth.replace_document(one.clone()).unwrap();
        true
    });
    let told = ask("another");
    drop(meanwhile);
    let there_is_one = (409, json!({"error": "auth is already enabled"}));
    assert_eq!(told, there_is_one);
    assert_eq!(ask("another"), there_is_one, "and so is one that comes later");
    let names: Vec<Value> = stand.app.auth.list_users().unwrap().into_iter().map(|row| row["username"].clone()).collect();
    assert_eq!(names, ["operator"]);
}
