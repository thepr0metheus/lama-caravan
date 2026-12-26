//! The two boards of LMArena over a server of the dataset that leaves questions unanswered. The models are made up.

use super::super::page::tests::Stand;
use super::super::sources::{Reading, Shortfall};
use super::Arena;
use crate::tests::StandIn;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// How long the reader waits for an answer here.
const PATIENCE: Duration = Duration::from_millis(700);

/// The dataset's server, one model on each board. `hangs` says of a board and of how many times it was asked for whether it stays silent.
fn dataset(hangs: impl Fn(&str, usize) -> bool + Send + Sync + 'static) -> StandIn {
    let asked: Mutex<HashMap<&str, usize>> = Mutex::default();
    StandIn::serving_at_once(move |head| {
        let (board, rating) = if head.contains("config=webdev&") { ("webdev", 1500.0) } else { ("text", 1400.0) };
        let nth = *asked.lock().unwrap().entry(board).and_modify(|times| *times += 1).or_insert(1);
        if hangs(board, nth) {
            std::thread::sleep(PATIENCE * 2);
            return Vec::new();
        }
        StandIn::answer("200 OK", "", Stand::board("otter-7b", rating).as_bytes())
    })
}

fn read(name: &str, hangs: impl Fn(&str, usize) -> bool + Send + Sync + 'static) -> (Stand, Result<Reading, Shortfall>) {
    let stand = Stand::of(name, &[], StandIn::table(Vec::new()), dataset(hangs));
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
fn a_board_that_does_not_answer_is_named_and_the_other_one_is_shown() {
    for (silent, other) in [("webdev", json!({"arena_elo": 1400.0})), ("text", json!({"arena_webdev": 1500.0}))] {
        let (stand, read) = read(&format!("arena-no-{silent}"), move |board, _| board == silent);
        let short = read.err().unwrap();
        assert!(short.words.starts_with(&format!("{silent} board: ")), "the source's state names it: {}", short.words);
        assert_eq!(short.words.matches(" board: ").count(), 1, "and the other one is not named: {}", short.words);
        assert_eq!(numbers(&short.rest.unwrap()), other);
        let asked = stand.outside.targets().iter().filter(|target| target.contains(&format!("config={silent}&"))).count();
        assert_eq!(asked, Arena::TRIES, "asked for three times, and then given up");
    }
}

#[test]
fn a_question_left_unanswered_once_is_asked_again() {
    let (stand, read) = read("arena-one-try", |_, nth| nth == 1);
    assert_eq!(numbers(&read.ok().unwrap()), json!({"arena_elo": 1400.0, "arena_webdev": 1500.0}));
    assert_eq!(stand.outside.targets().len(), 4, "each board twice");
}

#[test]
fn a_question_is_asked_three_times_ten_seconds_each_and_once_of_a_server_that_was_asked_too_much() {
    let tried = " (asked 3 times, 10 s each)";
    for (status, times, tail) in [("503 Service Unavailable", 3, tried), ("429 Too Many Requests", 1, "")] {
        let refuses = StandIn::serving_at_once(move |_| StandIn::answer(status, "", b"later"));
        let stand = Stand::of(&format!("arena-refused-{times}"), &[], StandIn::table(Vec::new()), refuses);
        let short = Arena::of(&stand.app).read().err().unwrap();
        let why = |board: &str| format!("{board} board: HTTP Error {}{tail}", status.replacen(' ', ": ", 1));
        assert_eq!(short.words, [why("text"), why("webdev")].join("; "));
        assert_eq!(stand.outside.targets().len(), 2 * times, "{status}: for each of the two boards");
    }
}

#[test]
fn with_no_board_at_all_there_is_no_reading_and_both_are_named() {
    let (_stand, read) = read("arena-no-board", |_, _| true);
    let short = read.err().unwrap();
    assert!(short.rest.is_none(), "the last good reading stays where it is");
    assert!(short.words.contains("text board: ") && short.words.contains("; webdev board: "), "{}", short.words);
}
