#![allow(clippy::unwrap_used, clippy::panic, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::domain::machine_runs::{Process, Told};
use crate::domain::run_lines::Said;
use crate::hand_over::HandOver;
use crate::tests::{HandClock, TestApp, TestFolder};
use serde_json::json;
use std::sync::Arc;

/// A controller over a folder of its own, started at `at` as a release starts it: in the place of the one before, whose way out took under a second.
/// Its journal's file is read and written by the test's `pass`, not by a thread.
fn controller(folder: &TestFolder, at: u64) -> Arc<App> {
    TestApp::with_clock(&folder.path, &[(HandOver::VARIABLE, r#"{"wayOutMs": 900}"#)], HandClock::at(at))
}

/// The same started by the container, which hands nothing over.
fn by_the_container(folder: &TestFolder, at: u64) -> Arc<App> {
    TestApp::with_clock(&folder.path, &[], HandClock::at(at))
}

fn settled(cell: &str) -> Settled {
    Settled { name: format!("model of {cell}"), cards: Some(vec![0]), kept: true }
}

/// A process: its cell, its number, its start.
type Runs<'n> = (&'n str, i64, i64);

fn named(processes: &[Runs<'_>]) -> Vec<Named> {
    let process =
        |(cell, pid, from): &Runs<'_>| Process { cell: (*cell).to_string(), pid: Some(*pid), from: Some(*from), cards: None };
    processes.iter().map(|one| Named { cell: one.0.to_string(), process: Some(process(one)), told: Told::default() }).collect()
}

/// What the document says of them; nothing of a machine it does not know.
fn beside(processes: &[Runs<'_>], held: bool, settle: impl Fn(&str) -> Settled) -> Beside {
    let settled = processes.iter().map(|(cell, ..)| ((*cell).to_string(), settle(cell))).collect();
    Beside { settled, told: held.then(BTreeMap::new) }
}

/// Machine `box`, which the document knows, reports at `now` the processes it runs; none where the report is not taken.
fn says(app: &App, now: i64, processes: &[Runs<'_>]) -> Option<Followed> {
    RunJournal::of(app).follow("box", now, named(processes), beside(processes, true, settled))
}

fn hears(app: &App, now: i64, processes: &[Runs<'_>]) -> Followed {
    says(app, now, processes).unwrap()
}

fn pass(app: &App, now: i64) {
    RunJournal::of(app).pass(now, &[], false);
}

/// The way out: how many passes it took.
fn leaves(app: &App, now: i64) -> usize {
    1 + std::iter::repeat_with(|| RunJournal::of(app).pass(now, &[], true)).take_while(|more| *more).count()
}

/// What is known of `box`, of all time.
fn read(app: &App) -> RunsRead {
    RunJournal::of(app).read("box", 0)
}

/// The runs, as (cell, from, to).
fn runs(read: &RunsRead) -> Vec<(&str, Option<i64>, Option<i64>)> {
    read.runs.iter().map(|run| (run.cell.as_str(), run.from, run.end.map(|end| end.at))).collect()
}

/// The lines of the file.
fn on_disk(app: &App) -> Vec<RunLine> {
    let text = std::fs::read_to_string(&app.paths.run_journal_file).unwrap_or_default();
    text.lines().map(|line| RunLine::read(&serde_json::from_str(line).unwrap()).unwrap()).collect()
}

/// The same, each by its kind and its moment.
fn kinds(app: &App) -> Vec<(&'static str, i64)> {
    let kind = |said: &Said| match said {
        Said::Run(_, run) => {
            if run.end.is_some() {
                "over"
            } else {
                "run"
            }
        }
        Said::Silence(..) => "silence",
        Said::Since => "since",
        Said::Heard(_) => "heard",
        Said::Left(_) => "left",
    };
    on_disk(app).iter().map(|line| (kind(&line.said), line.at)).collect()
}

/// A file for a controller to begin with: `lines`, none for a torn one.
fn file(app: &App, lines: impl Iterator<Item = Option<RunLine>>) {
    let path = &app.paths.run_journal_file;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = lines.map(|line| line.map_or("{\"at\": 1100, \"kind\": \"ru\n".to_string(), |line| format!("{}\n", line.json())));
    std::fs::write(path, text.collect::<String>()).unwrap();
}

fn over(cell: &str, from: i64, to: i64) -> RunLine {
    let end = Some(End { at: to, heard: true, uncounted: None });
    let (cell, name) = (cell.to_string(), "Sierra-9B".to_string());
    let run = Run { id: from, cell, name, kept: true, cards: None, found: false, pid: None, from: Some(from), end };
    RunLine { at: to, said: Said::Run("box".to_string(), run) }
}

#[test]
fn what_a_report_says_is_known_at_once_and_goes_to_the_file_with_the_next_pass() {
    let folder = TestFolder::new("run-journal-once");
    let app = controller(&folder, 1_000);
    pass(&app, 1_000);
    assert_eq!(kinds(&app), [("since", 1_000)], "a file of its own, which says from when on it is whole");
    let mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&app.paths.run_journal_file).unwrap().permissions());
    assert_eq!(mode & 0o777, 0o600, "its owner's alone");
    assert_eq!(hears(&app, 1_000, &[("c1", 41, 900)]).began, BTreeMap::from([("c1".to_string(), 900)]));
    let followed = hears(&app, 1_060, &[("c2", 42, 1_050)]);
    let end = End { at: 1_050, heard: true, uncounted: None };
    assert_eq!(followed.ended, BTreeMap::from([("c1".to_string(), end)]));
    let known = read(&app);
    assert_eq!(runs(&known), [("c1", Some(900), Some(1_050)), ("c2", Some(1_050), None)]);
    assert_eq!((known.since, known.heard, known.failed), (1_000, 1_060, false));
    assert_eq!(kinds(&app).len(), 1, "no report writes");
    pass(&app, 1_061);
    let said = [("since", 1_000), ("run", 1_000), ("over", 1_060), ("run", 1_060)];
    assert_eq!(kinds(&app), said);
    pass(&app, 1_062);
    assert_eq!(kinds(&app), said, "negative: what is in the file is not written again");
    assert_eq!(read(&app), known);
}

#[test]
fn a_run_in_the_file_and_in_the_reports_before_it_is_read_is_one_run() {
    let folder = TestFolder::new("run-journal-late");
    let app = controller(&folder, 1_000);
    pass(&app, 1_000);
    hears(&app, 1_000, &[("c1", 41, 900), ("c2", 42, 950)]);
    leaves(&app, 1_060);
    let number = |app: &App, cell: &str| {
        let numbers = on_disk(app)
            .iter()
            .filter_map(|line| line.run().map(|(_, run)| run.clone()))
            .filter(|run| run.cell == cell)
            .map(|run| run.id)
            .collect::<Vec<_>>();
        (numbers[0], numbers.iter().all(|other| *other == numbers[0]))
    };
    let (first, second) = (number(&app, "c1"), number(&app, "c2"));
    // The next controller hears the machine twice before its thread has read the file.
    let app = controller(&folder, 1_070);
    let elsewhere = |cell: &str| Settled { name: format!("another model of {cell}"), ..settled(cell) };
    let journal = RunJournal::of(&app);
    for (now, processes) in [(1_075, vec![("c1", 41, 900), ("c3", 43, 1_065)]), (1_080, vec![("c1", 41, 900)])] {
        journal.follow("box", now, named(&processes), beside(&processes, true, elsewhere));
    }
    let unread = read(&app);
    assert_eq!((unread.failed, unread.since), (true, 1_070), "what was before it is not known yet, and it says so");
    assert_eq!(runs(&unread), [("c3", Some(1_065), Some(1_080)), ("c1", Some(900), None)], "and what it heard itself is");
    pass(&app, 1_081);
    let known = read(&app);
    assert_eq!(
        runs(&known),
        [("c2", Some(950), Some(1_065)), ("c3", Some(1_065), Some(1_080)), ("c1", Some(900), None)],
        "one run of each process, whoever heard it: the second ended before the third began on its card"
    );
    let names: Vec<&str> = known.runs.iter().map(|run| run.name.as_str()).collect();
    assert_eq!(names, ["model of c2", "another model of c3", "model of c1"], "called as they were when they began");
    assert_eq!((number(&app, "c1"), number(&app, "c2")), (first, second), "each under the number it had");
    assert_eq!((known.failed, known.since, known.gaps.len(), known.heard), (false, 1_000, 0, 1_080));
    assert_ne!(known.changes, unread.changes, "a page that asked before asks again");
    let next = controller(&folder, 1_090);
    pass(&next, 1_090);
    assert_eq!(runs(&read(&next)), runs(&known), "and the controller after it knows the same");
}

#[test]
fn a_file_that_does_not_read_is_asked_again_and_never_written_over() {
    let folder = TestFolder::new("run-journal-unread");
    let app = controller(&folder, 1_000);
    // A folder in the file's place: it can be neither read nor written.
    std::fs::create_dir_all(&app.paths.run_journal_file).unwrap();
    pass(&app, 1_000);
    hears(&app, 1_010, &[("c1", 41, 900)]);
    hears(&app, 1_070, &[]);
    pass(&app, 1_075);
    let held = read(&app);
    assert_eq!((held.failed, held.since), (true, 1_000), "a file that does not read is no empty one");
    assert_eq!(runs(&held), [("c1", Some(900), Some(1_070))], "and what this controller heard is known all the same");
    std::fs::remove_dir(&app.paths.run_journal_file).unwrap();
    file(&app, [over("c9", 500, 600)].into_iter().map(Some));
    pass(&app, 1_119);
    assert!(read(&app).failed, "a disk that refused is left alone for a minute");
    pass(&app, 1_135);
    let known = read(&app);
    assert_eq!((known.failed, known.since), (false, 600));
    assert_eq!(
        runs(&known),
        [("c9", Some(500), Some(600)), ("c1", Some(900), Some(1_070))],
        "the past, and what was heard since"
    );
    assert_eq!(
        kinds(&app),
        [("over", 600), ("run", 1_010), ("silence", 1_010), ("over", 1_070), ("heard", 1_135)],
        "its line, the two of the run and the silence between the two controllers"
    );
}

#[test]
fn what_a_disk_refused_is_written_once_it_takes_it() {
    let folder = TestFolder::new("run-journal-refused");
    let app = controller(&folder, 1_000);
    pass(&app, 1_000);
    let path = &app.paths.run_journal_file;
    std::fs::remove_file(path).unwrap();
    std::fs::create_dir(path).unwrap();
    hears(&app, 1_010, &[("c1", 41, 900)]);
    pass(&app, 1_011);
    hears(&app, 1_020, &[]);
    pass(&app, 1_020);
    assert_eq!(read(&app).runs.len(), 1, "it is known, whatever the disk does");
    std::fs::remove_dir(path).unwrap();
    pass(&app, 1_070);
    assert_eq!(kinds(&app), [], "left alone for a minute");
    pass(&app, 1_071);
    assert_eq!(
        kinds(&app),
        [("since", 1_000), ("over", 1_020), ("heard", 1_071)],
        "written anew, from the memory: a piece of a line may have been left"
    );
}

/// Issue #737, the review: six thousand runs waited for a disk with no room, and all of them went to the file at once.
#[test]
fn neither_the_memory_nor_the_file_grows_while_the_disk_refuses() {
    let folder = TestFolder::new("run-journal-bounds");
    let app = controller(&folder, 1_000);
    pass(&app, 1_000);
    let path = &app.paths.run_journal_file;
    std::fs::remove_file(path).unwrap();
    std::fs::create_dir(path).unwrap();
    let journal = RunJournal::of(&app);
    let waiting = || journal.known().waiting.as_ref().map(Vec::len);
    for second in 0..6_000 {
        let at = 1_010 + 10 * second;
        hears(&app, at, &[("c1", at, at)]);
        hears(&app, at + 5, &[]);
        // The disk refuses every pass it is asked in; a pass a thousand runs apart says as much as one a second.
        if second % 1_000 == 0 {
            pass(&app, at + 5);
        }
        assert!(waiting().is_none_or(|lines| lines <= Known::QUEUE), "{:?}", waiting());
    }
    let known = read(&app);
    assert_eq!(known.runs.len(), RunRecord::KEPT, "the newest of them");
    assert_eq!(known.since, known.runs[0].end.unwrap().at, "before the oldest that is left nobody can say what ran");
    std::fs::remove_dir(path).unwrap();
    pass(&app, 90_000);
    let written = on_disk(&app).len();
    assert!(written <= RunRecord::KEPT + 2, "{written}");
    let next = controller(&folder, 90_010);
    pass(&next, 90_010);
    assert_eq!((read(&next).since, runs(&read(&next))), (known.since, runs(&known)), "nothing the memory had is lost");
}

/// The disk takes lines at the end of the file and does not take another file in its place.
#[test]
fn a_full_file_that_cannot_be_replaced_grows_no_more_and_loses_nothing() {
    let folder = TestFolder::new("run-journal-full");
    let app = controller(&folder, 1_000);
    pass(&app, 1_000);
    // A folder where this thread would write the new file before it takes the old one's place (`AtomicFile`).
    let thread: String = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect();
    let name = format!("{}.{}.{thread}.tmp", app.paths.run_journal_file.file_name().unwrap().display(), std::process::id());
    let in_the_way = app.paths.run_journal_file.with_file_name(name);
    std::fs::create_dir(&in_the_way).unwrap();
    let mut most = 0;
    for second in 0..4_000 {
        let at = 1_010 + 2 * second;
        hears(&app, at, &[("c1", at, at)]);
        hears(&app, at + 1, &[]);
        if second % 200 == 199 {
            pass(&app, at + 1);
            most = most.max(on_disk(&app).len());
        }
    }
    assert!((5_000..=Known::CEILING).contains(&most), "it took what it had room for, and no more: {most}");
    std::fs::remove_dir(&in_the_way).unwrap();
    pass(&app, 90_000);
    let next = controller(&folder, 90_010);
    pass(&next, 90_010);
    assert_eq!((read(&next).since, read(&next).runs.len()), (1_000, 4_000), "every run is in the file once it can be replaced");
}

#[test]
fn a_file_that_cannot_be_written_anew_takes_no_line_past_its_ceiling() {
    let lines = |count: usize| (0..count).map(|at| Arc::new(over("c1", at as i64, at as i64 + 1))).collect::<Vec<_>>();
    let task = |held: usize, waiting: Option<usize>, anew: bool| {
        let mut memory = RunsMemory::begun(1_000, None);
        let known = memory.known.get_mut().unwrap();
        (known.unread, known.waiting, known.anew) = (None, waiting.map(lines), anew);
        let task = known.task(held, 1_000, false);
        task.map(|task| (task.anew.is_some(), task.more.map(|more| more.len())))
    };
    let full = Known::CEILING;
    for (held, waiting, anew, told, why) in [
        (10, Some(0), false, None, "nothing waits"),
        (10, Some(3), false, Some((false, Some(3))), "three lines at the end"),
        (full - 3, Some(3), false, Some((false, Some(3))), "they still have room"),
        (full - 2, Some(3), false, Some((true, None)), "they have none: written anew, or not at all"),
        (10, None, false, Some((true, None)), "more waited than are kept: only the memory has them all"),
        (10, Some(3), true, Some((true, Some(3))), "written anew for another reason, or at the end where it cannot be"),
        (full, Some(0), false, None, "negative: a full file nothing waits for"),
    ] {
        assert_eq!(task(held, waiting, anew), told, "{why}");
    }
}

#[test]
fn what_is_said_while_the_disk_writes_goes_with_the_next_pass() {
    let line = |at: i64| Arc::new(over("c1", at, at + 1));
    for (before, written, left) in [(2, true, Some(1)), (2, false, Some(3)), (1_001, true, Some(1)), (1_001, false, None)] {
        let mut memory = RunsMemory::begun(1_000, None);
        let known = memory.known.get_mut().unwrap();
        known.unread = None;
        known.wait(&(0..before).map(line).collect::<Vec<_>>());
        let task = known.task(10, 1_000, false).unwrap();
        known.wait(&[line(9_000)]);
        known.done(&task, (written, !written), 1_000);
        assert_eq!(known.waiting.as_ref().map(Vec::len), left, "{before} lines waited, written: {written}");
        assert_eq!(
            (known.anew, known.refused.is_some()),
            (!written, !written),
            "a write that failed may leave a piece of a line"
        );
    }
}

#[test]
fn a_damaged_file_is_written_anew_and_keeps_where_the_record_broke() {
    let folder = TestFolder::new("run-journal-damaged");
    let app = controller(&folder, 6_000);
    let lines = (1..=5_500).flat_map(|at| (at == 5_400).then_some(None).into_iter().chain([Some(over("c1", at - 1, at))]));
    file(&app, lines);
    pass(&app, 6_000);
    let known = read(&app);
    assert_eq!((known.since, known.failed), (5_400, false));
    let written = on_disk(&app);
    assert!(written.len() <= RunRecord::KEPT + 2, "at once, every line of it whole: {}", written.len());
    assert!(written.iter().any(|line| line.said == Said::Since && line.at == 5_400));
    hears(&app, 6_010, &[("c1", 41, 6_005)]);
    hears(&app, 6_015, &[]);
    leaves(&app, 6_016);
    let next = controller(&folder, 6_020);
    pass(&next, 6_020);
    assert_eq!(read(&next).since, 5_400, "what the torn line said is not known after a trim either");
    let short = TestFolder::new("run-journal-damaged-short");
    let app = controller(&short, 6_000);
    file(&app, [Some(over("c1", 1_000, 1_100)), None, Some(over("c1", 1_200, 1_300))].into_iter());
    pass(&app, 6_000);
    let mended = [("over", 1_100), ("since", 1_300), ("over", 1_300), ("heard", 6_000)];
    assert_eq!(kinds(&app), mended, "a file with room for a thousand lines more is mended too");
}

#[test]
fn a_file_longer_than_this_program_writes_is_read_from_its_end() {
    let folder = TestFolder::new("run-journal-long");
    let app = controller(&folder, 6_000);
    file(&app, [over("c1", 1_000, 1_100)].into_iter().map(Some));
    let mut text = std::fs::read(&app.paths.run_journal_file).unwrap();
    text.extend(std::iter::repeat_n(b'x', usize::try_from(RunJournal::MOST_BYTES).unwrap()));
    text.extend(format!("\n{}\n{}\n", over("c2", 2_000, 2_100).json(), over("c2", 2_200, 2_300).json()).into_bytes());
    std::fs::write(&app.paths.run_journal_file, text).unwrap();
    let end = JsonLines { path: &app.paths.run_journal_file }.read_end(RunJournal::MOST_BYTES).unwrap();
    assert_eq!((end.records.len(), end.unreadable, end.cut), (2, 0, true), "the piece of a line it begins in is no damaged line");
    pass(&app, 6_000);
    let known = read(&app);
    assert_eq!((known.since, runs(&known)), (2_100, vec![("c2", Some(2_000), Some(2_100)), ("c2", Some(2_200), Some(2_300))]));
    let long = std::fs::metadata(&app.paths.run_journal_file).unwrap().len();
    assert!(long < 2_000, "and is short again: {long}");
}

#[test]
fn the_file_is_told_every_ten_minutes_when_each_machine_was_heard() {
    let folder = TestFolder::new("run-journal-marks");
    let app = controller(&folder, 1_000);
    hears(&app, 1_000, &[]);
    pass(&app, 1_000);
    let marks = || kinds(&app).into_iter().filter(|(kind, _)| *kind == "heard").map(|(_, at)| at).collect::<Vec<_>>();
    let first = marks();
    for (now, told) in [(1_599, vec![]), (1_600, vec![1_600]), (2_199, vec![1_600]), (2_200, vec![1_600, 2_200])] {
        pass(&app, now);
        assert_eq!(marks()[first.len()..], told, "at {now}");
    }
    assert_eq!(leaves(&app, 2_201), 1);
    assert_eq!(marks().last(), Some(&2_201), "and on the way out, whenever that is");
    assert_eq!(says(&app, 2_202, &[("c1", 41, 2_202)]), None, "from then on no report is taken: no file would have it");
    pass(&app, 9_000);
    assert_eq!((kinds(&app).last(), leaves(&app, 9_000)), (Some(&("left", 2_201)), 1));
    assert_eq!(kinds(&app).last(), Some(&("left", 2_201)), "the last word is the last: the file is the next controller's");
    let next = controller(&folder, 2_210);
    pass(&next, 2_210);
    assert_eq!(
        kinds(&next).last(),
        Some(&("heard", 2_210)),
        "who takes it in hand at once, and vouches for nothing till its own end"
    );
}

/// Issue #737, the second review: what was heard while the disk took the last word was in no file, and nothing said so.
#[test]
fn a_controller_that_ends_writes_for_as_long_as_it_hears_something_new() {
    let folder = TestFolder::new("run-journal-last-word");
    let app = controller(&folder, 1_000);
    pass(&app, 1_000);
    hears(&app, 1_010, &[("c1", 41, 1_005)]);
    // A report comes during each of the first three writes. The third says nothing new of the runs, and is heard all the same.
    let (end, mut writes) = (Arc::downgrade(&app), 0);
    app.journal.runs.disk.takes(move || {
        writes += 1;
        let app = end.upgrade().unwrap();
        match writes {
            1 => drop(hears(&app, 1_020, &[("c2", 42, 1_015)])),
            2 => drop(hears(&app, 1_030, &[])),
            3 => drop(hears(&app, 1_040, &[])),
            _ => {}
        }
    });
    assert_eq!(leaves(&app, 1_050), 4);
    assert_eq!(says(&app, 1_055, &[("c3", 43, 1_051)]), None, "from then on no report is taken: no file would have it");
    let (word, mut said) = ([("heard", 1_050), ("left", 1_050)], vec![("since", 1_000)]);
    for lines in [vec![("run", 1_010)], vec![("over", 1_020), ("run", 1_020)], vec![("over", 1_030)], vec![]] {
        said.extend(lines.into_iter().chain(word));
    }
    assert_eq!(kinds(&app), said, "each write ends with the last word, and the last of them is one nothing came during");
    let heard =
        on_disk(&app).into_iter().rev().find_map(|line| if let Said::Heard(hosts) = line.said { Some(hosts) } else { None });
    assert_eq!(heard.unwrap()["box"], 1_040);
    let next = controller(&folder, 1_060);
    pass(&next, 1_060);
    hears(&next, 1_070, &[]);
    let known = read(&next);
    assert_eq!(runs(&known), [("c1", Some(1_005), Some(1_015)), ("c2", Some(1_015), Some(1_030))]);
    assert_eq!(known.gaps, [], "whatever was taken is there");
}

/// The first report to a controller whose file nobody vouches for: what the machine said before it is not known, however short a time ago.
#[test]
fn a_file_with_no_last_word_leaves_a_silence_before_the_next_report() {
    let gap = |from: i64, to: i64| vec![Gap { from, to, silent: Silent::Caravan }];
    let folder = TestFolder::new("run-journal-no-word");
    let app = controller(&folder, 1_000);
    let other = |app: &App, host: &str, now: i64, held: bool| {
        RunJournal::of(app).follow(host, now, Vec::new(), beside(&[], held, settled)).unwrap();
        RunJournal::of(app).read(host, 0).gaps
    };
    pass(&app, 1_000);
    hears(&app, 1_010, &[("c1", 41, 900)]);
    pass(&app, 1_011);
    // The power went. What it was told since is in no file.
    hears(&app, 1_020, &[]);
    let app = controller(&folder, 1_030);
    pass(&app, 1_030);
    assert_eq!(other(&app, "far", 1_031, true), gap(1_000, 1_031), "a machine the document knows and the file does not");
    assert_eq!(other(&app, "new", 1_032, false), [], "negative: one nobody knew of");
    leaves(&app, 1_035);
    assert_eq!(on_disk(&app).last().unwrap().said, Said::Left(["box".to_string()].into()), "`box` said nothing to this one");
    let app = controller(&folder, 1_040);
    pass(&app, 1_040);
    let ended = hears(&app, 1_045, &[]).ended;
    assert_eq!(ended["c1"], End { at: 1_010, heard: false, uncounted: None }, "at a moment nobody knows");
    assert_eq!((read(&app).gaps, other(&app, "far", 1_046, true)), (gap(1_010, 1_045), gap(1_000, 1_031)), "each its own, once");
    hears(&app, 1_050, &[]);
    leaves(&app, 1_055);
    let app = controller(&folder, 1_060);
    // This one is heard before it has read its file.
    hears(&app, 1_061, &[]);
    pass(&app, 1_062);
    assert_eq!(read(&app).gaps, gap(1_010, 1_045), "negative: a controller that said its last word leaves none");
}

/// Issue #737, the third review. The last word says nothing of the time after it: how long nobody listened is handed over, and this controller's own
/// start is added.
#[test]
fn a_last_word_is_believed_where_nobody_listened_for_less_than_three_seconds() {
    let ms = Duration::from_millis;
    for (way_out, took, believed) in [
        (Some(ms(900)), ms(1_000), true),
        (Some(ms(0)), ms(2_999), true),
        (Some(ms(2_999)), ms(0), true),
        (Some(ms(2_000)), ms(1_000), false),
        (Some(ms(3_000)), ms(0), false),
        (Some(ms(u64::MAX)), Duration::MAX, false),
        (None, ms(0), false),
    ] {
        let mut memory = RunsMemory::begun(1_000, way_out);
        let known = memory.known.get_mut().unwrap();
        known.listens(took);
        assert_eq!(Known::believes(known.unheard), believed, "{way_out:?} and {took:?}");
    }
    let said = [Some(ms(1_240)), Some(ms(3_400)), None].map(Known::trust);
    assert_eq!(
        said,
        [
            "nobody listened to the machines for 1240 ms: the last word of the controller before is believed (believed under 3000 ms)",
            "nobody listened to the machines for 3400 ms: a time with no data stands before the next report of each (believed under 3000 ms)",
            "nobody says for how long the machines were not listened to: a time with no data stands before the next report of each (believed under 3000 ms)",
        ]
    );
}

/// Issue #737, the third review. The clock was put back as the container started the next controller, and its first reports are of a time before the
/// last word of the file. Nothing can be drawn before them, and the mark on the machine waits for one that is later, whether the file was read before
/// the reports or after some of them.
#[test]
fn a_clock_put_back_takes_no_mark_off_a_machine() {
    let one: &[Runs<'_>] = &[("c1", 41, 900)];
    let two: &[Runs<'_>] = &[("c1", 41, 900), ("c2", 42, 1_008)];
    // What the machine reports and when; how many of the reports come before the file is read; till which one nobody knows what it did.
    for (reports, unread, to) in [
        (vec![(1_005, one), (1_020, one), (1_040, one)], 0, 1_040),
        (vec![(1_005, one), (1_020, one), (1_040, one)], 2, 1_040),
        (vec![(1_005, one), (1_010, two), (1_040, one)], 3, 1_040),
        (vec![(1_005, one), (1_010, one), (1_040, one), (1_050, one)], 3, 1_050),
    ] {
        let folder = TestFolder::new("run-journal-clock-back");
        let app = controller(&folder, 990);
        hears(&app, 1_020, one);
        leaves(&app, 1_020);
        let app = by_the_container(&folder, 1_000);
        for (at, (now, processes)) in reports.iter().enumerate() {
            if at == unread {
                pass(&app, *now);
            }
            hears(&app, *now, processes);
        }
        pass(&app, 1_060);
        let known = read(&app);
        assert_eq!(known.gaps, [Gap { from: 1_020, to, silent: Silent::Caravan }], "{unread} before the file is read");
        assert_eq!(runs(&known).last(), Some(&("c1", Some(900), None)), "and its run is one run");
        leaves(&app, 1_065);
        let next = controller(&folder, 1_070);
        pass(&next, 1_070);
        hears(&next, 1_080, one);
        assert_eq!(read(&next).gaps, known.gaps, "negative: a release leaves none of its own");
    }
}

#[test]
fn a_controller_that_ends_before_its_first_pass_reads_the_file_and_says_its_last_word() {
    let folder = TestFolder::new("run-journal-first-and-last");
    let app = controller(&folder, 1_000);
    assert_eq!((leaves(&app, 1_001), kinds(&app)), (1, vec![("since", 1_000), ("left", 1_001)]), "a file of its own, whole");
    let app = controller(&folder, 1_010);
    hears(&app, 1_011, &[("c1", 41, 900)]);
    assert_eq!(leaves(&app, 1_012), 1);
    let said = [("since", 1_000), ("left", 1_001), ("run", 1_011), ("heard", 1_012), ("left", 1_012)];
    assert_eq!(kinds(&app), said, "what it heard before it had read the file, and then the last word");
}

#[test]
fn a_machine_is_known_by_the_file_until_its_first_report_after_a_restart() {
    let folder = TestFolder::new("run-journal-restart");
    let app = controller(&folder, 1_000);
    hears(&app, 1_000, &[("c1", 41, 900)]);
    hears(&app, 1_170, &[("c1", 41, 900)]);
    leaves(&app, 1_175);
    // The release: the machine's next report comes within its three minutes.
    let app = controller(&folder, 1_180);
    pass(&app, 1_180);
    let known = read(&app);
    assert_eq!((runs(&known), known.heard), (vec![("c1", Some(900), None)], 1_170), "before its first report");
    hears(&app, 1_230, &[("c1", 41, 900)]);
    let known = read(&app);
    assert_eq!((runs(&known), known.gaps.len()), (vec![("c1", Some(900), None)], 0), "one run, and no time without data");
    // The controller stood for an hour: what ended meanwhile ended by the last report before.
    leaves(&app, 1_235);
    let app = controller(&folder, 4_835);
    pass(&app, 4_835);
    let followed = hears(&app, 4_840, &[]);
    assert_eq!(followed.ended["c1"], End { at: 1_230, heard: false, uncounted: None });
    let known = read(&app);
    assert_eq!(runs(&known), [("c1", Some(900), Some(1_230))]);
    assert_eq!(known.gaps, [Gap { from: 1_230, to: 4_840, silent: Silent::Caravan }], "it was not the machine that was silent");
    // The machine is off while the controller listens.
    hears(&app, 9_000, &[]);
    assert_eq!(read(&app).gaps.last(), Some(&Gap { from: 4_840, to: 9_000, silent: Silent::Machine }));
}

#[test]
fn a_silence_is_longer_than_a_report_speaks_and_begins_with_the_record() {
    let folder = TestFolder::new("run-journal-silence");
    let app = controller(&folder, 500);
    pass(&app, 500);
    let journal = RunJournal::of(&app);
    let far = |now: i64, held: bool, host: &str| {
        drop(journal.follow(host, now, Vec::new(), beside(&[], held, settled)));
        journal.read(host, 0).gaps
    };
    assert_eq!(far(680, true, "box"), [], "three minutes to the second");
    assert_eq!(far(861, true, "box"), [Gap { from: 680, to: 861, silent: Silent::Machine }]);
    assert_eq!(far(5_000, false, "new"), [], "negative: nobody knew of the machine");
    assert_eq!(
        far(5_000, true, "far"),
        [Gap { from: 500, to: 5_000, silent: Silent::Machine }],
        "one the document knew was silent all the while"
    );
    assert_eq!(journal.read("nobody", 0).heard, 500, "and one not heard yet is, from the beginning of the record on");
}

#[test]
fn two_reports_followed_in_the_other_order_move_no_moment_back() {
    let folder = TestFolder::new("run-journal-order");
    let app = controller(&folder, 1_000);
    hears(&app, 1_000, &[("c1", 41, 900)]);
    hears(&app, 1_020, &[("c1", 41, 900), ("c2", 42, 1_005)]);
    hears(&app, 1_010, &[("c1", 41, 900)]);
    let known = read(&app);
    assert_eq!(known.heard, 1_020);
    assert_eq!(runs(&known), [("c2", Some(1_005), Some(1_020)), ("c1", Some(900), None)], "it was there at the later one");
}

#[test]
fn a_stop_the_document_knows_of_ends_the_run_of_the_file() {
    let folder = TestFolder::new("run-journal-elsewhere");
    let app = controller(&folder, 1_000);
    hears(&app, 1_000, &[("c1", 41, 900), ("c2", 42, 950)]);
    leaves(&app, 1_010);
    let app = controller(&folder, 9_000);
    let stop = |cell: &str, at: i64| ("box".to_string(), cell.to_string(), at);
    RunJournal::of(&app).pass(9_000, &[stop("c1", 5_000), stop("c2", 9_000)], false);
    assert_eq!(
        runs(&read(&app)),
        [("c1", Some(900), Some(5_000)), ("c2", Some(950), None)],
        "negative: a stop this controller heard is in its own record"
    );
    let next = controller(&folder, 9_100);
    pass(&next, 9_100);
    assert_eq!(runs(&read(&next)).len(), 2, "and it is in the file");
    let known = RunJournal::of(&next).record();
    assert_eq!(known.last("box", "c1").unwrap().end.unwrap().at, 5_000);
}

#[test]
fn a_report_heard_long_before_the_file_is_read_is_let_go_and_leaves_a_mark() {
    let folder = TestFolder::new("run-journal-flood");
    let app = controller(&folder, 1_000);
    let path = &app.paths.run_journal_file;
    std::fs::create_dir_all(path).unwrap();
    pass(&app, 1_000);
    let reports = i64::try_from(Known::REPORTS).unwrap() + 5;
    for at in (0..reports).map(|report| 1_010 + 10 * report) {
        hears(&app, at, &[("c1", at, at)]);
    }
    std::fs::remove_dir(path).unwrap();
    pass(&app, 90_000);
    let known = read(&app);
    assert_eq!((known.failed, known.since), (false, 1_060), "the oldest report that is left");
    assert_eq!(known.runs.len(), Known::REPORTS);
    assert_eq!(kinds(&app)[0], ("since", 1_060), "in the file too");
}

#[test]
fn lines_said_by_several_machines_at_once_are_each_written_once() {
    let folder = TestFolder::new("run-journal-threads");
    let app = controller(&folder, 1_000);
    pass(&app, 1_000);
    std::thread::scope(|scope| {
        for machine in 0..4 {
            let app = &app;
            scope.spawn(move || {
                let host = format!("box{machine}");
                for at in (1_000..1_100).step_by(2) {
                    let hears = |now: i64, processes: &[Runs<'_>]| {
                        drop(RunJournal::of(app).follow(&host, now, named(processes), beside(processes, true, settled)));
                        pass(app, now);
                    };
                    hears(at, &[("c1", at, at)]);
                    hears(at + 1, &[]);
                }
            });
        }
    });
    pass(&app, 1_100);
    let written = kinds(&app).iter().filter(|(kind, _)| *kind == "over").count();
    assert_eq!(written, 200, "four machines, fifty runs each");
}

#[test]
fn a_line_of_an_older_shape_is_no_run() {
    let old = json!({"at": 1_200, "kind": "run", "hostId": "box", "cellId": "c1", "name": "Sierra-9B", "cards": [0], "from": 1_000, "to": 1_200});
    assert_eq!(RunLine::read(&old), None, "one with no number is of no release, and is not guessed at");
}

/// Two reports of one machine come at once: the document each of them asked first knows neither.
#[test]
fn two_reports_at_once_count_a_death_once() {
    let folder = TestFolder::new("run-journal-deaths");
    let app = controller(&folder, 1_000);
    pass(&app, 1_000);
    let told = |count: i64| Told { note: Some((count, Some(json!(count)))), fallen: true };
    let fell = |count: i64| Named { cell: "c1".to_string(), process: None, told: told(count) };
    let document =
        |count: i64| Beside { settled: BTreeMap::new(), told: Some(BTreeMap::from([("c1".to_string(), told(count))])) };
    let journal = RunJournal::of(&app);
    journal.follow("box", 1_010, vec![fell(2)], document(2));
    journal.follow("box", 1_020, vec![fell(3)], document(2));
    journal.follow("box", 1_020, vec![fell(3)], document(2));
    assert_eq!(runs(&read(&app)), [("c1", None, Some(1_020))], "one start died, though both said it was not known of");
}

/// The record of runs has a lock of its own, and is never followed under the document's: every test that sends a report goes by this rule.
#[test]
#[should_panic(expected = "RunsMemory.known under admin.json")]
fn the_record_of_runs_under_the_document_is_refused() {
    let folder = TestFolder::new("run-journal-locks");
    let app = controller(&folder, 1_000);
    app.admin.read(|_| read(&app));
}
