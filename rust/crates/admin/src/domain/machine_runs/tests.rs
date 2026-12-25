#![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

use super::super::run_lines::{Gap, RunLine, Said};
use super::super::run_record::RunRecord;
use super::*;
use serde_json::json;
use std::cell::Cell;
use std::sync::Arc;

fn process(cell: &str, pid: i64, from: i64) -> Process {
    Process { cell: cell.to_string(), pid: Some(pid), from: Some(from), cards: None }
}

fn found(cell: &str, pid: i64, from: i64, cards: &[u32]) -> Process {
    Process { cards: Some(cards.to_vec()), ..process(cell, pid, from) }
}

/// A report heard at `at`, the one before it at `before`.
fn report(before: i64, at: i64, processes: &[Process]) -> RunReport {
    RunReport { at, before, silent: None, processes: processes.to_vec(), falls: Vec::new() }
}

/// What the settings say of every cell here: its own name, and card 0.
fn settled(cell: &str) -> Settled {
    Settled { name: format!("model of {cell}"), cards: Some(vec![0]), kept: true }
}

/// The record of a machine heard at 1000, which runs `processes`.
fn heard(processes: &[Process]) -> RunRecord {
    let mut record = RunRecord::begun(0);
    record.follow("box", &report(1_000, 1_000, processes), settled);
    record
}

/// The machine's next report, and the lines it leaves.
fn next(record: &mut RunRecord, before: i64, at: i64, processes: &[Process]) -> Vec<Arc<RunLine>> {
    record.follow("box", &report(before, at, processes), settled)
}

/// The runs that ended, as (cell, from, to).
fn ended(lines: &[Arc<RunLine>]) -> Vec<(&str, Option<i64>, Option<i64>)> {
    let runs = lines.iter().filter_map(|line| line.run()).map(|(_, run)| run);
    runs.filter(|run| run.end.is_some()).map(|run| (run.cell.as_str(), run.from, run.end.map(|end| end.at))).collect()
}

/// The runs that go on, as (cell, from).
fn open(record: &RunRecord) -> Vec<(&str, Option<i64>)> {
    record.open("box").map(|run| (run.cell.as_str(), run.from)).collect()
}

#[test]
fn a_process_every_report_names_is_one_run() {
    let mut record = heard(&[process("c1", 41, 900)]);
    assert_eq!((open(&record), record.changes("box")), (vec![("c1", Some(900))], 1), "it began");
    for (before, at) in [(1_000, 1_060), (1_060, 1_120)] {
        assert_eq!(next(&mut record, before, at, &[process("c1", 41, 900)]), []);
    }
    assert_eq!(record.changes("box"), 1, "negative: reports that say the same change nothing");
    // The start is the report's moment less its uptime: a report that was long on its way puts it later, a clock put right wherever it likes.
    for from in [905, 600] {
        assert_eq!(
            next(&mut record, 1_120, 1_180, &[process("c1", 41, from)]),
            [],
            "it says that it began before the last report"
        );
    }
    assert_eq!(open(&record), [("c1", Some(900))], "the same process, and its first word on when it began");
}

#[test]
fn a_run_gone_from_a_report_ended_by_then() {
    let mut record = heard(&[process("c1", 41, 900)]);
    let began = record.open("box").next().unwrap().clone();
    let lines = next(&mut record, 1_000, 1_060, &[]);
    let over = Run { end: Some(End { at: 1_060, heard: true, uncounted: None }), ..began };
    assert_eq!(
        lines,
        [Arc::new(RunLine { at: 1_060, said: Said::Run("box".to_string(), over) })],
        "its line, whole, under its number"
    );
    assert_eq!((open(&record), record.changes("box")), (vec![], 2));
}

#[test]
fn a_run_ended_before_the_next_one_on_its_card_began() {
    let end = |cards: &[u32], from: i64| {
        let mut record = heard(&[process("c1", 41, 900)]);
        let lines = next(&mut record, 1_000, 1_060, &[found("c2", 42, from, cards)]);
        assert_eq!(open(&record), [("c2", Some(from))]);
        ended(&lines).first().unwrap().2.unwrap()
    };
    assert_eq!(end(&[0], 1_050), 1_050, "another assembly took its card");
    assert_eq!(end(&[1], 1_050), 1_060, "negative: one on another card says nothing of it");
    assert_eq!(end(&[0], 500), 1_060, "negative: one that began before the last report did not follow it");
    // Both moments are reckoned from a report and an uptime, and each may be a second off.
    let mut record = heard(&[process("c1", 41, 1_000)]);
    let lines = next(&mut record, 1_000, 1_060, &[process("c1", 42, 999)]);
    assert_eq!(ended(&lines), [("c1", Some(1_000), Some(1_000))], "no run ends before it began");
}

#[test]
fn a_process_is_told_by_its_number_and_its_start() {
    // (what the first report names, what the next one names, whether that is another process, why); the reports at 1000 and at 1060.
    let unnumbered = |from: i64| Process { pid: None, ..process("c1", 0, from) };
    let unstarted = |pid: i64| Process { from: None, ..process("c1", pid, 0) };
    let unsaid = Process { pid: None, from: None, ..process("c1", 0, 0) };
    for (was, is, another, why) in [
        (process("c1", 41, 1_000), process("c1", 42, 1_002), true, "another number, two seconds on"),
        (process("c1", 41, 1_000), process("c1", 41, 1_002), false, "one number, and one start as near as two reports put it"),
        (process("c1", 41, 400), process("c1", 41, 1_001), true, "a number given out again right after the last report"),
        (process("c1", 41, 400), process("c1", 41, 1_030), true, "and later"),
        (
            process("c1", 41, 400),
            process("c1", 41, 900),
            false,
            "a start before the last report: it was there, and a clock moved",
        ),
        (unnumbered(400), unnumbered(401), false, "no number: the start says it"),
        (unnumbered(400), unnumbered(1_030), true, "no number, and a start after the last report"),
        (process("c1", 41, 400), unnumbered(400), false, "a number no more said"),
        (unstarted(41), unstarted(42), true, "no start: the number says it"),
        (unstarted(41), unstarted(41), false, "no start, one number"),
        (unstarted(41), process("c1", 41, 400), false, "a start said at last, of before the last report"),
        (unstarted(41), process("c1", 41, 1_001), false, "and as near to it as two reports put it"),
        (unstarted(41), process("c1", 41, 1_030), true, "a start said at last, and after the last report: it was not there"),
        (
            unsaid.clone(),
            unsaid.clone(),
            false,
            "neither: a scout that says none tells no restart, and the cell is all there is to go by",
        ),
        (process("c1", 41, 400), unsaid, false, "neither any more"),
    ] {
        let mut record = heard(&[was]);
        let lines = next(&mut record, 1_000, 1_060, &[is]);
        assert_eq!((ended(&lines).len(), record.open("box").count()), (usize::from(another), 1), "{why}");
    }
}

/// A scout that lost sight of a process names it again: one run, whole.
#[test]
fn a_run_a_report_missed_goes_on() {
    let again = |is: Process| {
        let mut record = heard(&[process("c1", 41, 900)]);
        next(&mut record, 1_000, 1_005, &[]);
        assert_eq!(record.runs("box", 0).len(), 1, "it is over, for all that is known");
        next(&mut record, 1_005, 1_010, &[is]);
        let runs = record.runs("box", 0);
        (runs.len(), runs.iter().filter(|run| run.end.is_none()).count(), record.last("box", "c1").is_some())
    };
    assert_eq!(again(process("c1", 41, 901)), (1, 1, false), "it goes on, and has no last run");
    assert_eq!(again(process("c1", 42, 901)), (2, 1, true), "negative: another number is another process");
    assert_eq!(again(process("c1", 41, 1_006)), (2, 1, true), "negative: another start");
    let unsaid = Process { pid: None, from: None, ..process("c1", 0, 0) };
    assert_eq!(again(unsaid), (2, 1, true), "negative: nothing says that it is the same one");
}

#[test]
fn a_run_the_machine_was_silent_in_goes_on_and_one_that_is_gone_ended_at_the_last_report() {
    let silent = |processes: &[Process]| RunReport { silent: Some(Silent::Machine), ..report(1_000, 5_000, processes) };
    let gap = Gap { from: 1_000, to: 5_000, silent: Silent::Machine };
    let silence = Arc::new(RunLine { at: 5_000, said: Said::Silence("box".to_string(), gap) });
    let mut record = heard(&[process("c1", 41, 900)]);
    let lines = record.follow("box", &silent(&[process("c1", 41, 900)]), settled);
    assert_eq!(lines, std::slice::from_ref(&silence), "one run, and the silence beside it");
    assert_eq!((open(&record), record.changes("box")), (vec![("c1", Some(900))], 2), "the strip draws the silence");
    let mut record = heard(&[process("c1", 41, 900)]);
    let lines = record.follow("box", &silent(&[process("c1", 41, 4_000)]), settled);
    assert_eq!(
        ended(&lines),
        [("c1", Some(900), Some(1_000))],
        "the machine came back with another process: the run is known to its last report"
    );
    let end = record.last("box", "c1").unwrap().end.unwrap();
    assert!(!end.heard, "and nobody heard it end");
    assert_eq!(lines.last(), Some(&silence));
    assert_eq!(open(&record), [("c1", Some(4_000))]);
}

/// What the scout's count of `c1` says: from `was` to `is`, `c1` named fallen or not.
fn count(was: i64, is: i64, fallen: bool) -> Vec<Falls> {
    vec![Falls { cell: "c1".to_string(), was, is, died: usize::try_from(is - was).unwrap(), was_fallen: true, fallen }]
}

#[test]
fn a_start_that_died_between_two_reports_is_a_run_of_no_known_start() {
    let died = |falls: Vec<Falls>, processes: &[Process]| RunReport { falls, ..report(1_000, 1_060, processes) };
    let mut record = heard(&[process("c1", 41, 900)]);
    let lines = record.clone().follow("box", &died(count(0, 1, true), &[]), settled);
    assert_eq!(ended(&lines), [("c1", Some(900), Some(1_060))], "the death of the run that was heard is no other run");
    let lines = record.follow("box", &died(count(0, 3, false), &[process("c1", 44, 1_055)]), settled);
    let unheard = ("c1", None, Some(1_055));
    assert_eq!(
        ended(&lines),
        [("c1", Some(900), Some(1_055)), unheard, unheard],
        "two starts began and died, and a third one runs"
    );
    let lines = heard(&[]).follow("box", &died(count(0, 1, true), &[]), settled);
    assert_eq!(ended(&lines), [("c1", None, Some(1_060))], "a start that failed at once is one run");
}

/// The scout names a cell fallen as its process is gone, and counts the death at its watchdog's next pass.
#[test]
fn a_death_counted_after_the_report_of_it_is_of_the_run_that_is_over() {
    // The counts the reports after the first one say, each a minute after the one before, and the processes they name.
    let runs = |reports: &[(Vec<Falls>, Option<Process>)]| {
        let mut record = heard(&[process("c1", 41, 900)]);
        for ((falls, named), minute) in reports.iter().cloned().zip(1..) {
            let at = 1_000 + 60 * minute;
            let named: Vec<Process> = named.into_iter().collect();
            record.follow("box", &RunReport { falls, ..report(at - 60, at, &named) }, settled);
        }
        record.runs("box", 0).iter().map(|run| (run.from, run.end.map(|end| end.at))).collect::<Vec<_>>()
    };
    let first = (Some(900), Some(1_060));
    assert_eq!(runs(&[(count(0, 0, true), None), (count(0, 1, true), None)]), [first], "counted by the next report");
    assert_eq!(
        runs(&[(count(2, 2, true), None), (count(2, 2, true), None), (count(2, 3, true), None)]),
        [first],
        "and by the one after, with deaths of before in the count"
    );
    assert_eq!(
        runs(&[(count(0, 0, true), None), (count(0, 2, true), None)]),
        [first, (None, Some(1_120))],
        "the second of two is of a start nobody heard"
    );
    assert_eq!(
        runs(&[(count(0, 0, true), None), (count(0, 1, true), None), (count(1, 2, true), None)]),
        [first, (None, Some(1_180))],
        "negative: a death once told is told: the next one is another's"
    );
    let anew = Some(process("c1", 42, 1_100));
    assert_eq!(
        runs(&[
            (count(0, 0, true), None),
            (count(0, 0, false), anew.clone()),
            (count(0, 1, true), None),
            (count(1, 2, true), None)
        ]),
        [first, (Some(1_100), Some(1_180)), (None, Some(1_240))],
        "negative: started by hand before it was counted, it is counted no more, and waits for no count"
    );
    assert_eq!(
        runs(&[(count(0, 0, false), None), (count(0, 1, true), None)]),
        [first, (None, Some(1_120))],
        "negative: a run that was stopped did not die"
    );
    let cleared = vec![Falls { was_fallen: false, ..count(0, 1, true).remove(0) }];
    assert_eq!(
        runs(&[(count(0, 0, true), None), (count(0, 0, false), None), (cleared, None)]),
        [first, (None, Some(1_180))],
        "negative: somebody stopped the cell before the scout counted: that death is counted no more, and the next one is another's"
    );
}

#[test]
fn the_scout_s_count_says_how_many_processes_died() {
    let node = |count: i64, at: &str| json!({"crash": {"count": count, "at": at}});
    let none = json!({"crash": {}});
    for (before, after, died, why) in [
        (None, none.clone(), 0, "no death"),
        (None, node(1, "a"), 1, "the first"),
        (Some(none), node(2, "b"), 2, "two since"),
        (Some(node(2, "b")), node(2, "b"), 0, "negative: the note of before is no death"),
        (Some(node(2, "b")), node(3, "c"), 1, "one more"),
        (Some(node(1, "a")), node(1, "b"), 1, "a start by hand began the count anew, and that start died"),
        (Some(node(3, "a")), node(1, "b"), 1, "the same after three"),
        (None, node(1_000_000, "a"), 20, "negative: no machine makes that many starts between two reports"),
        (None, node(-4, "a"), 0, "negative: less than none"),
    ] {
        let before = before.map(|node| Told::of(&node, false)).unwrap_or_default();
        assert_eq!(Falls::of("c1", &before, &Told::of(&after, true)).died, died, "{why}");
    }
    let falls = Falls::of("c1", &Told::of(&node(2, "b"), false), &Told::of(&node(3, "c"), true));
    assert_eq!((falls.was, falls.is, falls.was_fallen, falls.fallen), (2, 3, false, true));
    let none = Falls { cell: "c1".to_string(), was: 0, is: 0, died: 0, was_fallen: false, fallen: false };
    assert_eq!(Falls::of("c1", &Told::default(), &Told::default()), none);
}

#[test]
fn a_node_is_a_run_while_its_process_is_there() {
    let node = |running: bool, phase: &str| json!({"running": running, "phase": phase, "pid": 41, "startedAt": 900});
    assert_eq!(Process::of("c1", &node(true, "running"), None), Some(process("c1", 41, 900)));
    assert_eq!(Process::of("c1", &node(false, "downloading"), None), None, "negative: files copied before a start are no run");
    assert_eq!(Process::of("c1", &node(false, "error"), None), None, "negative: a process that died is gone");
    let unsaid = Process::of("c1", &json!({"running": true, "pid": 0}), None);
    assert_eq!(
        unsaid,
        Some(Process { cell: "c1".to_string(), pid: None, from: None, cards: None }),
        "what is not said is not made up"
    );
}

#[test]
fn a_run_stands_on_the_cards_its_machine_found_it_on() {
    let cards = |record: &RunRecord| record.open("box").next().unwrap().cards.clone().unwrap();
    let mut record = heard(&[process("c1", 41, 900)]);
    assert_eq!(cards(&record), [0], "until its machine finds it on a card, where its settings put it");
    next(&mut record, 1_000, 1_060, &[found("c1", 41, 900, &[2])]);
    assert_eq!(
        (cards(&record), record.changes("box")),
        (vec![2], 2),
        "found elsewhere: the settings were not what it started with"
    );
    next(&mut record, 1_060, 1_120, &[found("c1", 41, 900, &[1])]);
    assert_eq!((cards(&record), record.changes("box")), (vec![1, 2], 3), "all the cards it was found on");
    for process in [found("c1", 41, 900, &[2]), process("c1", 41, 900)] {
        next(&mut record, 1_120, 1_180, &[process]);
    }
    assert_eq!((cards(&record), record.changes("box")), (vec![1, 2], 3), "negative: a card it let go of is still one it ran on");
}

#[test]
fn a_run_is_called_as_it_was_when_it_began_or_as_the_first_record_of_its_assembly_calls_it() {
    let (asked, kept) = (Cell::new(0), Cell::new(0));
    let settle = |_: &str| {
        asked.set(asked.get() + 1);
        Settled { name: format!("record {}", kept.get()), cards: Some(vec![kept.get()]), kept: kept.get() > 0 }
    };
    let mut record = RunRecord::begun(0);
    let mut hears = |at: i64, processes: &[Process]| {
        record.follow("box", &report(at - 60, at, processes), settle);
        let said = |cell: &str| {
            let run = record.open("box").find(|run| run.cell == cell).unwrap();
            (run.name.clone(), run.cards.clone().unwrap())
        };
        (said("c1"), said("c2"), record.changes("box"))
    };
    let both = [process("c1", 41, 900), found("c2", 42, 900, &[7])];
    let nobody = |card: u32| ("record 0".to_string(), vec![card]);
    assert_eq!(hears(1_000, &both), (nobody(0), nobody(7), 1), "its scout had it before this controller");
    assert_eq!(hears(1_060, &both), (nobody(0), nobody(7), 1), "negative: nobody keeps a record of it yet");
    kept.set(1);
    let one = |card: u32| ("record 1".to_string(), vec![card]);
    assert_eq!(
        hears(1_120, &both),
        (one(1), one(7), 2),
        "called so; a card its machine found it on is not the settings' to move"
    );
    kept.set(2);
    let before = asked.get();
    assert_eq!(hears(1_180, &both), (one(1), one(7), 2), "negative: another model saved while it runs is not what it runs");
    assert_eq!(asked.get(), before, "and nobody is asked");
}
