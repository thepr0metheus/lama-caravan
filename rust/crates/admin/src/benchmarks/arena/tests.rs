//! WebDev Arena over a server of the dataset that leaves questions unanswered. The models are made up.

use super::super::sources::Reading;
use super::super::tests::Stand;
use super::Arena;
use crate::tests::StandIn;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::Duration;

/// How long the reader waits for an answer here.
const PATIENCE: Duration = Duration::from_millis(700);

/// Simulate a server that does not answer some of the requests.
fn read(name: &str, hangs: impl Fn(usize) -> bool + Send + Sync + 'static) -> (Stand, Result<Reading, String>) {
    let asked = Mutex::new(0);
    let dataset = StandIn::serving_at_once(move |head| {
        assert!(head.contains("config=webdev&"));
        let nth = {
            let mut n = asked.lock().unwrap();
            *n += 1;
            *n
        };
        if hangs(nth) {
            std::thread::sleep(PATIENCE * 2);
            return Vec::new();
        }
        StandIn::answer("200 OK", "", Stand::board("otter-7b", 1500.0).as_bytes())
    });
    let stand = Stand::of(name, &[], StandIn::table(Vec::new()), dataset);
    let read = Arena { app: &stand.app, patience: PATIENCE }.read();
    (stand, read)
}

/// The one model's numbers, each under its key.
fn numbers(reading: &Reading) -> Value {
    let row =
        |row: &super::SourceRow| row.values.iter().map(|(key, said)| (key.clone(), said["value"].clone())).collect::<Vec<_>>();
    Value::Object(reading.rows.iter().flat_map(row).collect())
}

#[test]
fn arena_requests_only_webdev() {
    let (stand, read) = read("arena-webdev-only", |_| false);
    assert_eq!(numbers(&read.unwrap()), json!({"arena_webdev": 1500.0}));
    assert_eq!(stand.outside.targets().len(), 1);
}

#[test]
fn a_question_left_unanswered_once_is_asked_again() {
    let (stand, read) = read("arena-one-try", |nth| nth == 1);
    assert_eq!(numbers(&read.ok().unwrap()), json!({"arena_webdev": 1500.0}));
    assert_eq!(stand.outside.targets().len(), 2, "the WebDev board twice");
}

#[test]
fn a_question_is_asked_three_times_ten_seconds_each_and_once_of_a_server_that_was_asked_too_much() {
    let tried = " (asked 3 times, 10 s each)";
    for (status, times, tail) in [("503 Service Unavailable", 3, tried), ("429 Too Many Requests", 1, "")] {
        let refuses = StandIn::serving_at_once(move |_| StandIn::answer(status, "", b"later"));
        let stand = Stand::of(&format!("arena-refused-{times}"), &[], StandIn::table(Vec::new()), refuses);
        let short = Arena::of(&stand.app).read().err().unwrap();
        let why = format!("HTTP Error {}{tail}", status.replacen(' ', ": ", 1));
        assert_eq!(short, why);
        assert_eq!(stand.outside.targets().len(), times, "{status}");
    }
}

#[test]
fn a_silent_site_exhausts_its_retries() {
    let (stand, result) = read("arena-unavailable", |_| true);
    assert!(result.is_err());
    assert_eq!(stand.outside.targets().len(), Arena::TRIES);
}
