#![allow(clippy::unwrap_used, clippy::panic, reason = "a test may stop where it found something wrong")]

use super::super::machine_runs::Process;
use super::super::run_lines::Silent;
use super::*;
use serde_json::json;

fn line(at: i64, said: Said) -> RunLine {
    RunLine { at, said }
}

/// A run of `cell` on machine `box`, whole; its number is its start.
fn run(cell: &str, from: i64, to: Option<i64>) -> Run {
    let end = to.map(|at| End { at, heard: true, uncounted: None });
    let (cell, name) = (cell.to_string(), "Sierra-9B".to_string());
    Run { id: from, cell, name, kept: true, cards: Some(vec![0]), found: true, pid: Some(from), from: Some(from), end }
}

fn ran(cell: &str, from: i64, to: i64) -> RunLine {
    line(to, Said::Run("box".to_string(), run(cell, from, Some(to))))
}

fn begins(cell: &str, from: i64) -> RunLine {
    line(from, Said::Run("box".to_string(), run(cell, from, None)))
}

/// What `lines` say together, none for one nobody can read; and how many those are.
fn read(lines: &[Option<RunLine>]) -> (RunRecord, usize) {
    read_after(lines, true)
}

/// The same; `believed`: whether the next controller listened soon after the last of them was said.
fn read_after(lines: &[Option<RunLine>], believed: bool) -> (RunRecord, usize) {
    let json: Vec<Option<Value>> = lines.iter().map(|line| line.as_ref().map(RunLine::json)).collect();
    RunRecord::read(json.iter().map(Option::as_ref), 7_000, believed)
}

fn of(lines: &[RunLine]) -> RunRecord {
    read(&lines.iter().cloned().map(Some).collect::<Vec<_>>()).0
}

/// The record a controller that reads the whole file of `record` begins with.
fn next(record: &RunRecord) -> RunRecord {
    let whole: Vec<RunLine> = record.whole(9_000).iter().map(|line| (**line).clone()).collect();
    of(&whole)
}

/// The runs of `box`, as (cell, start, end).
fn runs(record: &RunRecord) -> Vec<(String, Option<i64>, Option<i64>)> {
    record.runs("box", 0).iter().map(|run| (run.cell.clone(), run.from, run.end.map(|end| end.at))).collect()
}

#[test]
fn the_record_is_whole_from_its_beginning_or_from_the_line_after_one_nobody_can_read() {
    let since = |at: i64| Some(line(at, Said::Since));
    let some = |line: RunLine| Some(line);
    for (lines, begins, unread, why) in [
        (vec![], 7_000, 0, "a file with no line begins with its controller"),
        (vec![since(1_000), some(ran("c1", 1_100, 1_200))], 1_000, 0, "the line that says so"),
        (
            vec![some(ran("c1", 1_100, 1_200)), some(ran("c1", 1_250, 1_300))],
            1_200,
            0,
            "the beginning is not there: the oldest line left",
        ),
        (
            vec![since(1_000), some(ran("c1", 1_100, 1_200)), since(1_400), some(ran("c1", 1_450, 1_500))],
            1_400,
            0,
            "it was begun anew",
        ),
        (vec![since(1_000), None, some(ran("c1", 1_100, 1_200))], 1_200, 1, "a torn line before the second"),
        (
            vec![since(1_000), some(ran("c1", 1_100, 1_200)), None],
            1_000,
            1,
            "a torn line at the end: the power went, and the next report says the rest",
        ),
        (vec![None], 7_000, 1, "and nothing else"),
    ] {
        let (record, unreadable) = read(&lines);
        assert_eq!((record.since(), unreadable), (begins, unread), "{why}");
    }
    let strange = json!({"at": 1_250, "kind": "moved"});
    let (first, last) = (line(1_000, Said::Since).json(), ran("c1", 1_250, 1_300).json());
    let (record, unreadable) = RunRecord::read([&first, &strange, &last].into_iter().map(Some), 7_000, true);
    assert_eq!((record.since(), unreadable), (1_300, 1), "a kind of a later release is not guessed at");
}

#[test]
fn the_last_line_of_a_run_is_what_is_known_of_it() {
    let first = begins("c1", 1_000);
    let mut learnt = run("c1", 1_000, None);
    learnt.cards = Some(vec![0, 1]);
    let learnt = line(1_060, Said::Run("box".to_string(), learnt));
    let record = of(&[line(900, Said::Since), first.clone(), begins("c2", 1_010), learnt.clone()]);
    assert_eq!(runs(&record), [("c2".to_string(), Some(1_010), None), ("c1".to_string(), Some(1_000), None)], "each is one run");
    assert_eq!(record.open("box").last().unwrap().cards, Some(vec![0, 1]));
    let record = of(&[first.clone(), learnt.clone(), ran("c1", 1_000, 1_200)]);
    assert_eq!(runs(&record), [("c1".to_string(), Some(1_000), Some(1_200))], "it is over");
    assert_eq!(record.last("box", "c1").unwrap().from, Some(1_000));
    let record = of(&[first, ran("c1", 1_000, 1_200), learnt]);
    assert_eq!(runs(&record), [("c1".to_string(), Some(1_000), None)], "a report had missed it, and it goes on");
    assert!(record.last("box", "c1").is_none());
    let record = of(&[ran("c1", 1_000, 1_200), ran("c1", 1_300, 1_400), ran("c1", 1_300, 1_450)]);
    assert_eq!(
        runs(&record),
        [("c1".to_string(), Some(1_000), Some(1_200)), ("c1".to_string(), Some(1_300), Some(1_450))],
        "said to be over twice"
    );
}

#[test]
fn a_run_said_by_the_file_goes_on_with_all_that_was_known_of_it() {
    let known = run("c1", 1_000, None);
    let mut record = of(&[line(900, Said::Since), line(1_005, Said::Run("box".to_string(), known.clone()))]);
    let process = Process { cell: "c1".to_string(), pid: Some(1_000), from: Some(1_001), cards: None };
    let report = RunReport { at: 1_060, before: 1_005, silent: None, processes: vec![process], falls: Vec::new() };
    let nobody = |_: &str| -> Settled { panic!("nothing of a run that goes on is asked anew") };
    assert_eq!(record.follow("box", &report, nobody), []);
    assert_eq!(record.open("box").collect::<Vec<_>>(), [&known]);
    let gone = RunReport { at: 1_120, before: 1_060, processes: Vec::new(), ..report };
    record.follow("box", &gone, nobody);
    let over = Run { end: Some(End { at: 1_120, heard: true, uncounted: None }), ..known };
    assert_eq!(record.last("box", "c1"), Some(&over));
    let report = RunReport {
        at: 1_180,
        before: 1_120,
        processes: vec![Process { cell: "c1".to_string(), pid: Some(3), from: None, cards: None }],
        ..gone
    };
    let settle = |_: &str| Settled { name: "Tango-4B".to_string(), cards: None, kept: true };
    record.follow("box", &report, settle);
    assert_eq!(record.open("box").next().unwrap().id, 1_001, "a new run has a number of its own, the next one");
}

#[test]
fn a_full_record_lets_its_oldest_runs_go_and_says_from_when_on_it_is_whole() {
    let kept = i64::try_from(RunRecord::KEPT).unwrap();
    let mut lines = vec![line(1, Said::Since), ran("c9", 2, 3), begins("c5", 4)];
    lines.extend((10..10 + kept).map(|at| ran("c1", at - 1, at)));
    let record = of(&lines);
    assert_eq!(record.runs("box", 0).len(), RunRecord::KEPT + 1, "the oldest went, and the one that goes on is none of them");
    assert_eq!(record.since(), 10, "before the oldest that is left nobody can say that nothing ran");
    assert_eq!(record.last("box", "c9").unwrap().from, Some(2), "an assembly that stopped long ago still says its last run");
    let next = next(&record);
    assert_eq!((next.since(), runs(&next)), (record.since(), runs(&record)), "and so it is for the next controller");
    assert_eq!(next.last("box", "c9").unwrap().from, Some(2));
    assert_eq!(next.open("box").next().unwrap().cell, "c5");
}

/// Issue #737, the review: written anew, a file said that it was whole from its oldest line on, past the one that did not read.
#[test]
fn a_file_written_anew_keeps_where_the_record_broke() {
    let mut lines: Vec<Option<RunLine>> = (1..=5_500).map(|at| Some(ran("c1", at - 1, at))).collect();
    lines.insert(5_399, None);
    let (record, unread) = read(&lines);
    assert_eq!((record.since(), unread), (5_400, 1));
    let known = record.runs("box", 0).len();
    let next = next(&record);
    assert_eq!(
        (next.since(), next.runs("box", 0).len()),
        (5_400, known),
        "what is known of before is still there, and still not all of it"
    );
    let mut anew = record;
    anew.begins_anew(5_000);
    assert_eq!(anew.since(), 5_400, "negative: a mark never moves the beginning back");
}

/// Issue #737: a run may go on for days, and the line of its start is older than those of the runs that ended meanwhile.
#[test]
fn whichever_line_of_a_file_written_anew_does_not_read_nothing_before_it_is_taken_for_whole() {
    let (goes_on, too) = (begins("c5", 4), begins("c6", 35));
    let lines = [line(1, Said::Since), goes_on, ran("c1", 10, 20), ran("c2", 25, 30), too, ran("c1", 36, 40)];
    for (since, order) in [(1, [1, 4, 20, 30, 35, 40, 9_000]), (33, [4, 20, 30, 33, 35, 40, 9_000])] {
        let mut record = of(&lines);
        record.begins_anew(since);
        let whole = record.whole(9_000);
        let said: Vec<i64> = whole.iter().map(|line| line.at).collect();
        assert_eq!(said, order, "in the order they were said, and its beginning among them");
        for (at, torn) in whole.iter().enumerate().take(whole.len() - 1) {
            let left = |(other, line): (usize, &Arc<RunLine>)| (other != at).then(|| (**line).clone());
            let (next, unread) = read(&whole.iter().enumerate().map(left).collect::<Vec<_>>());
            assert_eq!(unread, 1);
            assert!(next.since() > torn.at, "whole from {} on, and the line said at {} is not there", next.since(), torn.at);
            assert!(next.since() >= since, "whole from {} on, and it was from {since} on", next.since());
        }
    }
}

#[test]
fn the_runs_and_the_silences_are_said_of_their_machine_and_of_the_time_asked() {
    let gap = |from: i64, to: i64| Gap { from, to, silent: Silent::Machine };
    let silence = |host: &str, gap: Gap| line(gap.to, Said::Silence(host.to_string(), gap));
    let far = line(1_300, Said::Run("far".to_string(), Run { id: 5, ..run("c1", 1_000, Some(1_300)) }));
    let record = of(&[
        silence("box", gap(1_000, 1_300)),
        silence("far", gap(1_000, 1_400)),
        far,
        ran("c1", 1_310, 1_400),
        silence("box", gap(2_000, 2_300)),
        begins("c2", 2_310),
    ]);
    assert_eq!(record.gaps("box", 1_300), [gap(1_000, 1_300), gap(2_000, 2_300)]);
    assert_eq!(record.gaps("box", 1_301), [gap(2_000, 2_300)]);
    assert_eq!(runs(&record).len(), 2);
    let cells = |after: i64| record.runs("box", after).iter().map(|run| run.cell.clone()).collect::<Vec<_>>();
    assert_eq!((cells(1_400), cells(1_401)), (vec!["c1".to_string(), "c2".to_string()], vec!["c2".to_string()]));
    assert_eq!((record.last("far", "c1").unwrap().from, record.last("nobody", "c1")), (Some(1_000), None));
    assert_eq!((record.heard("box"), record.heard("far"), record.heard("nobody")), (Some(2_310), Some(1_400), None));
}

#[test]
fn the_file_says_when_each_machine_was_last_heard() {
    assert_eq!(RunRecord::begun(1_000).mark(1_100), None, "nobody was");
    let heard = |at: i64, hosts: [(&str, i64); 3]| {
        line(at, Said::Heard(hosts.into_iter().map(|(host, at)| (host.to_string(), at)).collect()))
    };
    let word = heard(1_500, [("box", 1_490), ("far", 1_100), ("off", 1_200)]);
    let mut record = of(&[ran("c1", 1_000, 1_200), word.clone(), left(1_500, &["off"])]);
    assert_eq!(record.mark(1_600), Some(RunLine { at: 1_600, ..word }));
    record.catch_up(&of(&[heard(1_700, [("box", 1_450), ("far", 1_650), ("off", 1_660)])]));
    assert_eq!((record.heard("box"), record.heard("far")), (Some(1_490), Some(1_650)), "the later of the two");
    assert_eq!(
        (record.heard("off"), record.misses("off")),
        (Some(1_200), true),
        "a silence is to be drawn before its next report, from the last word on it here"
    );
}

/// The last word of a controller: `missed` are the machines it does not vouch for.
fn left(at: i64, missed: &[&str]) -> RunLine {
    line(at, Said::Left(missed.iter().map(|host| (*host).to_string()).collect()))
}

/// Another release ran for a while, or the power took the last lines: the document heard what the journal did not.
#[test]
fn a_stop_the_document_heard_after_the_journal_ends_the_run_it_knows() {
    let mark = line(1_500, Said::Heard(BTreeMap::from([("box".to_string(), 1_500)])));
    let closed = || of(&[ran("c2", 1_000, 1_100), begins("c1", 1_200), mark.clone(), left(1_500, &[])]);
    let mut record = closed();
    assert_eq!(record.stopped_since("box", "c2", 1_500), None);
    assert!(!record.misses("box"), "negative: a stop of before the journal's last word on the machine is in it");
    let over = record.stopped_since("box", "c1", 1_600).unwrap();
    assert_eq!((over.at, over.run().unwrap().1.from), (1_500, Some(1_200)), "said as of the journal's last word");
    assert_eq!(record.last("box", "c1").unwrap().end, Some(End { at: 1_600, heard: true, uncounted: None }));
    assert_eq!(record.heard("box"), Some(1_500), "and nobody says that the machine was heard till then");
    assert!(record.misses("box"), "whatever else it said till then is not here");
    let mut record = closed();
    assert_eq!(record.stopped_since("box", "c2", 1_700), None, "a run of it nobody wrote down");
    assert!(record.misses("box") && !record.knows("box", 1_700));
    assert_eq!(record.last("box", "c2").unwrap().from, Some(1_000), "the one written down is the last the record knows");
    assert_eq!((record.stopped_since("far", "c3", 1_050), record.misses("far")), (None, false), "before the record began");
    assert_eq!((record.stopped_since("far", "c3", 1_700), record.misses("far")), (None, true), "a machine it knows nothing of");
}

/// Issue #737, the second review: a controller may have heard more than its file says, and only its last word says that it did not.
#[test]
fn a_record_vouches_for_what_its_last_line_vouches_for() {
    let hosts = BTreeMap::from([("box".to_string(), 1_500), ("far".to_string(), 1_100)]);
    let (since, heard) = (line(900, Said::Since), line(1_500, Said::Heard(hosts)));
    let some = |lines: &[&RunLine]| lines.iter().map(|line| Some((*line).clone())).collect::<Vec<_>>();
    let (word, but_far, run) = (left(1_510, &[]), left(1_510, &["far"]), begins("c1", 1_520));
    let torn = [some(&[&since, &heard, &word]), vec![None]].concat();
    for (lines, believed, missed, why) in [
        (vec![], true, [false; 3], "a file with no line: nobody ended without a word"),
        (vec![], false, [false; 3], "nor is there a word to believe"),
        (some(&[&since, &heard, &word]), true, [false; 3], "all that was heard is above"),
        (some(&[&since, &heard, &word]), false, [true; 3], "and nobody knows for how long the machines were not heard after it"),
        (some(&[&since, &heard, &but_far]), true, [false, true, false], "but for a machine that said nothing to that controller"),
        (some(&[&since, &heard]), true, [true; 3], "it ended with no last word, and may have heard any machine"),
        (some(&[&since, &heard, &word, &run]), true, [true; 3], "another controller went on, and said none"),
        (torn, true, [true; 3], "or not the whole of it"),
    ] {
        let (mut record, _) = read_after(&lines, believed);
        assert_eq!(["box", "far", "new"].map(|host| record.misses(host)), missed, "{why}");
        let RunLine { at, said } = record.left(1_600);
        let named: Vec<&str> =
            ["box", "far"].into_iter().zip(missed).filter_map(|(host, missed)| missed.then_some(host)).collect();
        assert_eq!((at, said), (1_600, left(1_600, &named).said), "and it says no more itself: {why}");
        for (at, here) in [(1_500, missed[0] && !lines.is_empty()), (1_600, false)] {
            let report = RunReport { at, before: 1_500, silent: None, processes: Vec::new(), falls: Vec::new() };
            record.follow("box", &report, |_| panic!("nothing begins"));
            let now = ["box", "far", "new"].map(|host| record.misses(host));
            assert_eq!(now, [here, missed[1], missed[2]], "till its report later than the file knows, at {at}: {why}");
        }
    }
}

#[test]
fn a_record_knows_what_a_machine_did_while_it_was_heard() {
    let gap = Gap { from: 1_200, to: 1_300, silent: Silent::Caravan };
    let record = of(&[
        ran("c9", 800, 900),
        line(1_000, Said::Since),
        line(1_300, Said::Silence("box".to_string(), gap)),
        line(1_600, Said::Heard(BTreeMap::from([("box".to_string(), 1_500)]))),
    ]);
    for (at, knows, why) in [
        (999, false, "before the record began"),
        (1_000, true, "as it began"),
        (1_200, true, "the last report before the silence"),
        (1_201, false, "nobody heard it then"),
        (1_299, false, "nor then"),
        (1_300, true, "the first report after it"),
        (1_500, true, "its last report"),
        (1_501, false, "it was not heard since"),
    ] {
        assert_eq!(record.knows("box", at), knows, "at {at}: {why}");
    }
    assert!(!record.knows("far", 1_200), "a machine nobody heard");
}

#[test]
fn the_last_runs_of_assemblies_long_deleted_go_too() {
    let most = i64::try_from(RunRecord::LASTS).unwrap();
    let record = of(&(0..=most).map(|cell| ran(&format!("c{cell}"), 1_000 + cell, 1_001 + cell)).collect::<Vec<_>>());
    assert_eq!(record.last.len(), RunRecord::LASTS);
    assert!(record.last("box", "c0").is_none() && record.last("box", "c1").is_some(), "the one that ran longest ago");
}
