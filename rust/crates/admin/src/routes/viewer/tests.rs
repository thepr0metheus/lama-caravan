//! What an account that may only read gets to read: through the server and past its door, signed in with a password as a person is.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use crate::app::App;
use crate::routes::AllRoutes;
use crate::tests::{TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use serde_json::{Value, json};
use std::sync::Arc;

/// A controller with one administrator and one viewer.
struct Door {
    folder: TestFolder,
    app: Arc<App>,
    routes: RouteTable,
}

impl Door {
    const PASSWORD: &str = "a test password";

    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::over(&folder.path, &[]);
        for role in ["admin", "viewer"] {
            app.auth.create_user(role, Self::PASSWORD, role, 1_000).unwrap();
        }
        Self { folder, app, routes: AllRoutes::table().unwrap() }
    }

    /// The head and the body of the answer to `method target`, asked with `cookie`.
    fn ask(&self, cookie: &str, method: &str, target: &str, body: &str) -> (String, String) {
        let request = format!(
            "{method} {target} HTTP/1.1\r\nHost: board\r\nCookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let answer = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        (head.to_string(), body.to_string())
    }

    fn status(head: &str) -> u16 {
        head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap()
    }

    /// The cookie of a sign-in as `role`, taken where the sign-in page takes it.
    fn sign_in(&self, role: &str) -> String {
        let (head, body) =
            self.ask("", "POST", "/api/auth/login", &json!({"username": role, "password": Self::PASSWORD}).to_string());
        assert_eq!(Self::status(&head), 200, "{role} signs in: {body}");
        let set = head.lines().find_map(|line| line.strip_prefix("Set-Cookie: ")).unwrap();
        set.split(';').next().unwrap().to_string()
    }

    fn get(&self, cookie: &str, target: &str) -> (u16, Value) {
        let (head, body) = self.ask(cookie, "GET", target, "");
        (Self::status(&head), serde_json::from_str(&body).unwrap())
    }

    /// Each of `targets` is an administrator's: it answers one, and neither the viewer nor somebody who signed in with nothing.
    fn answers_an_administrator_alone(&self, targets: &[&str]) {
        let (admin, viewer) = (self.sign_in("admin"), self.sign_in("viewer"));
        assert_eq!(self.get(&viewer, "/api/settings/backups").0, 200, "the viewer is signed in, and reads what a viewer may");
        for target in targets {
            assert_eq!(self.get(&viewer, target), (403, json!({"error": "read-only account"})), "{target}");
            assert_eq!(self.get("", target), (401, json!({"error": "authentication required"})), "{target}: nobody signed in");
            let (status, said) = self.get(&admin, target);
            assert_eq!(status, 200, "{target}: an administrator is answered: {said}");
        }
    }
}

/// The settings file is an administrator's, with the keys in it and without: one rule for the address, whatever it is asked for.
#[test]
fn the_settings_file_is_an_administrator_s() {
    let targets = ["/api/settings/export?secrets=1", "/api/settings/export?secrets=0", "/api/settings/export"];
    Door::new("viewer-settings-file").answers_an_administrator_alone(&targets);
}

/// The text of a script stands in the form that changes a build, and a viewer changes none.
#[test]
fn the_text_of_a_script_is_an_administrator_s() {
    let door = Door::new("viewer-script-text");
    std::fs::write(door.folder.path.join("home/start.sh"), "echo a test script\n").unwrap();
    door.answers_an_administrator_alone(&["/api/script-preview?path=start.sh"]);
}
