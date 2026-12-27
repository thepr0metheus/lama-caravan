//! The field a request goes with, and the new sign-in asked for beside it (issue #787). The provider and every token are made up.

use super::*;
use crate::clock::tests::HandClock;
use rules::{CloudAccounts, Credentials};
use serde_json::json;
use std::fs;
use std::io::BufRead;
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;

const NOW: i64 = 1_000_000;

/// A provider of tokens: who asked it, each by the token it asked with, and what it answers them, each in its turn and once the test says so.
struct Provider {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
    says: mpsc::Sender<String>,
}

impl Provider {
    fn new() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = format!("http://{}/token", listener.local_addr().unwrap());
        let (asked, (says, answers)) = (Arc::new(Mutex::new(Vec::new())), mpsc::channel::<String>());
        let (askers, answers) = (Arc::clone(&asked), Arc::new(Mutex::new(answers)));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let form = Self::form(&stream);
                let token = form.split("refresh_token=").nth(1).and_then(|rest| rest.split('&').next()).unwrap();
                askers.lock().unwrap().push(token.to_string());
                let answers = Arc::clone(&answers);
                // Another question may come while this one waits for its answer.
                std::thread::spawn(move || {
                    if let Ok(answer) = answers.lock().unwrap().recv() {
                        stream.write_all(answer.as_bytes()).unwrap();
                    }
                });
            }
        });
        Self { address, asked, says }
    }

    /// The whole form of a question: it may come after its head.
    fn form(stream: &TcpStream) -> String {
        let (mut source, mut length, mut line) = (BufReader::new(stream), 0, String::from("the head"));
        while !line.trim().is_empty() {
            line.clear();
            source.read_line(&mut line).unwrap();
            length = line.strip_prefix("Content-Length: ").map_or(length, |said| said.trim().parse().unwrap());
        }
        let mut form = vec![0; length];
        source.read_exact(&mut form).unwrap();
        String::from_utf8(form).unwrap()
    }

    /// Lets the next question have its answer.
    fn answers(&self, status: &str, body: &Value) {
        let body = body.to_string();
        let fields = format!("Content-Length: {}\r\nConnection: close", body.len());
        self.says.send(format!("HTTP/1.1 {status}\r\n{fields}\r\n\r\n{body}")).unwrap();
    }

    fn gives(&self, number: i64) {
        let tokens = json!({"access_token": format!("a{number}"), "refresh_token": format!("r{number}"), "expires_in": 3_600});
        self.answers("200 OK", &tokens);
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

/// The access of a proxy at `NOW` by the hands of its clock, over a document of the test's own.
struct Place {
    folder: PathBuf,
    provider: Provider,
    clock: Arc<HandClock>,
    drain: Arc<Drain>,
    access: Arc<ProviderAccess>,
}

impl Place {
    /// The sign-ins of the accounts `one` and `two` end so many seconds after `NOW`.
    fn new(name: &str, left: i64) -> Self {
        let folder = std::env::temp_dir().join(format!("caravan-access-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("provider-secrets.json");
        let sign_in = |refresh: &str| json!({"oauth": {"accessToken": "a0", "refreshToken": refresh, "expiresAt": NOW + left}});
        fs::write(&path, json!({"one": sign_in("r0"), "two": sign_in("s0"), "key": {"apiKey": "k"}}).to_string()).unwrap();
        let (clock, drain) = (HandClock::at(NOW as f64), Arc::new(Drain::kept_by(None)));
        let secrets = Arc::new(FollowedFile::new(path, Box::new(|_| {})));
        let access = Arc::new(ProviderAccess::new(secrets, None, clock.clone(), Arc::clone(&drain)));
        Self { folder, provider: Provider::new(), clock, drain, access }
    }

    /// What a request to `account` goes with.
    fn field(&self, account: &str) -> Result<Option<String>, String> {
        let mode = if account == "key" { "apiKey" } else { "oauth" };
        let said = json!({"id": account, "type": "custom", "authMode": mode,
            "oauthConfig": {"tokenUrl": self.provider.address, "clientId": "app"}});
        let provider = CloudAccounts::read(Some(&json!([said]))).provider(account, &Credentials::default()).unwrap();
        self.access.field_for(&provider).map(|field| field.map(|(_, said)| said)).map_err(|why| why.to_string())
    }

    fn one(&self) -> String {
        self.field("one").unwrap().unwrap()
    }

    /// Waits until the question asked beside a request has come to the provider: that one has the account's turn, whoever comes next stands for its answer.
    fn asks_beside(&self) {
        while self.drain.open() > 0 && self.provider.asked().is_empty() {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Waits until nobody asks for a new sign-in any more, and says who had asked.
    fn settled(&self) -> Vec<String> {
        while self.drain.open() > 0 {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.provider.asked()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let gone = fs::remove_dir_all(&self.folder);
        // A test that fails leaves a question under way, and that one may write here yet: the words of the failure are the ones to hear.
        assert!(gone.is_ok() || std::thread::panicking(), "{gone:?}");
    }
}

/// The provider has not answered yet, and holds nobody up: every request goes with the sign-in there is.
#[test]
fn a_request_goes_with_the_sign_in_there_is_while_the_new_one_is_asked_for_beside_it() {
    let place = Place::new("beside", 59);
    assert_eq!([(); 3].map(|()| place.one()), ["Bearer a0"; 3]);
    assert_eq!(place.drain.open(), 1, "one asks, and this process does not end before it has the answer");
    assert_eq!(place.field("two").unwrap().as_deref(), Some("Bearer a0"));
    assert_eq!(place.drain.open(), 2, "another account asks for its own");
    assert_eq!(place.field("key").unwrap().as_deref(), Some("Bearer k"));
    assert_eq!(place.drain.open(), 2, "negative: a key is asked for nowhere");
    place.provider.gives(1);
    place.provider.gives(1);
    let mut asked = place.settled();
    asked.sort_unstable();
    assert_eq!(asked, ["r0", "s0"], "each once");
    assert_eq!(place.one(), "Bearer a1", "the next request goes with the new one");
    assert_eq!(place.settled().len(), 2, "and nothing is asked for any more");
}

/// A provider that gives none is asked again, and not by every request. The answer that came late is no worse for it.
#[test]
fn a_new_sign_in_that_does_not_come_is_asked_for_again_a_while_later() {
    let place = Place::new("again", 59);
    for (at, asked) in [(0.0, 1), (1.0, 1), (13.0, 1), (1.0, 2), (0.0, 2), (14.0, 2), (1.0, 3)] {
        place.clock.step(at);
        let before = place.provider.asked().len();
        if asked > before {
            place.provider.answers("400 Bad Request", &json!({"error": "invalid_grant"}));
        }
        assert_eq!(place.one(), "Bearer a0");
        assert_eq!(place.settled().len(), asked, "{} s after the first", place.clock.epoch() - NOW as f64);
    }
    // 14 s are left of it by now.
    place.clock.step(15.0);
    place.provider.gives(1);
    assert_eq!(place.one(), "Bearer a1", "waited for");
    // Clocks set back do not keep the next one from being asked for.
    let place = Place::new("again-back", 59);
    place.clock.step(20.0);
    place.provider.answers("503 Service Unavailable", &json!({}));
    assert_eq!((place.one(), place.settled().len()), ("Bearer a0".to_string(), 1));
    place.clock.step(-15.0);
    place.provider.gives(1);
    assert_eq!((place.one(), place.settled().len()), ("Bearer a0".to_string(), 2));
}

/// One that is over, or about to be, is no field to go with: the request waits, and so does the end of this process.
#[test]
fn a_sign_in_with_no_time_left_is_waited_for_as_ever() {
    for left in [15, 1, 0, -100] {
        let place = Place::new(&format!("ended{left}"), left);
        std::thread::scope(|scope| {
            let requests = [(); 3].map(|()| scope.spawn(|| place.one()));
            let nobody_went = || requests.iter().all(|request| !request.is_finished());
            while nobody_went() && (place.provider.asked().is_empty() || place.drain.open() < 3) {
                std::thread::sleep(Duration::from_millis(2));
            }
            std::thread::sleep(Duration::from_millis(100));
            assert!(nobody_went(), "{left} s left: nobody goes before the answer");
            place.provider.gives(1);
            assert_eq!(requests.map(|request| request.join().unwrap()), ["Bearer a1"; 3], "{left} s left");
        });
        assert_eq!(place.settled(), ["r0"], "{left} s left: one question for all of them");
    }
}

/// The answer comes when the old one is over: whoever waited by then has it.
#[test]
fn a_new_sign_in_that_comes_late_is_of_the_request_that_waits_by_then() {
    for gives in [true, false] {
        let place = Place::new(&format!("late-{gives}"), 20);
        assert_eq!(place.one(), "Bearer a0");
        place.asks_beside();
        place.clock.step(20.0);
        let field = std::thread::scope(|scope| {
            let waits = scope.spawn(|| place.field("one"));
            while !waits.is_finished() && place.drain.open() < 2 {
                std::thread::sleep(Duration::from_millis(2));
            }
            // It stands for the answer by then: a failure from before it stood would not be its own.
            std::thread::sleep(Duration::from_millis(300));
            if gives {
                place.provider.gives(1);
            } else {
                place.provider.answers("400 Bad Request", &json!({}));
            }
            waits.join().unwrap()
        });
        let expected = if gives { Ok(Some("Bearer a1".to_string())) } else { Err("the renewal was refused: 400".to_string()) };
        assert_eq!((field, place.settled().len()), (expected, 1), "asked once, by the request before it");
    }
}
