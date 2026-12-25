//! What a scout does with a state that does not read: the runs of its cells are in that file, and a scout that wrote over it forgot every one of them.

use super::*;
use crate::tests::{HandClock, TestFolder};
use std::cell::Cell;

/// The folder's own disk, which fails as the test says.
#[derive(Default)]
struct HandDisk {
    /// How many reads fail before one comes.
    failures: Cell<u32>,
    /// Whether no file on it gets another name.
    is_fixed: bool,
}

impl StateDisk for HandDisk {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        match self.failures.get() {
            0 => std::fs::read(path),
            left => {
                self.failures.set(left - 1);
                Err(io::Error::other("the disk gave an error"))
            }
        }
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if self.is_fixed { Err(io::Error::other("the disk takes no change")) } else { std::fs::rename(from, to) }
    }
}

const WHOLE: &str = r#"{"cells": {"c1": {"port": 22011}}}"#;

/// A state file of this text in a folder of its own.
fn written(name: &str, text: &str) -> (TestFolder, PathBuf) {
    let folder = TestFolder::new(&format!("state-{name}"));
    let path = folder.path.join("state.json");
    std::fs::write(&path, text).unwrap();
    (folder, path)
}

/// The files of the folder, each by its name.
fn files(folder: &TestFolder) -> Vec<String> {
    let mut names: Vec<String> =
        std::fs::read_dir(&folder.path).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_state_that_does_not_read_is_kept_beside_and_never_written_over() {
    let (folder, path) = written("unread", r#"{"cells": {"c1": {"po"#);
    let state = ScoutState::load(&path, 7);
    assert_eq!((state.get("cells"), state.get("startedAt")), (None, Some(json!(7))), "an empty one begins");
    state.change(|doc| doc.insert("cells".into(), json!({"c2": {}})));
    assert_eq!(files(&folder), ["state.json", "state.json.unread"]);
    assert_eq!(std::fs::read_to_string(folder.path.join("state.json.unread")).unwrap(), r#"{"cells": {"c1": {"po"#);
    assert_eq!(ScoutState::load(&path, 8).get("cells"), Some(json!({"c2": {}})), "the next start reads the new one");

    std::fs::write(&path, "[]").unwrap();
    assert_eq!(ScoutState::load(&path, 9).get("cells"), None, "a list is no state");
    assert_eq!(
        files(&folder),
        ["state.json.unread", "state.json.unread-2"],
        "the one kept before is not in its way, nor lost by it"
    );
    assert_eq!(std::fs::read_to_string(folder.path.join("state.json.unread-2")).unwrap(), "[]");
}

#[test]
fn a_disk_that_fails_for_a_moment_is_asked_again() {
    let (folder, path) = written("moment", WHOLE);
    let (disk, clock) = (HandDisk { failures: Cell::new(3), ..HandDisk::default() }, HandClock::at(7));
    let state = ScoutState::open_on(&disk, &path, clock.clone());
    assert_eq!(state.get("cells"), Some(json!({"c1": {"port": 22011}})), "the cells are not forgotten for an error that passed");
    assert_eq!(files(&folder), ["state.json"]);
    assert_eq!(clock.monotonic(), 13.0, "three rests of two seconds");
}

#[test]
fn a_file_the_disk_never_gives_is_put_aside_after_ten_seconds() {
    let (folder, path) = written("lost", WHOLE);
    let (disk, clock) = (HandDisk { failures: Cell::new(u32::MAX), ..HandDisk::default() }, HandClock::at(7));
    let state = ScoutState::open_on(&disk, &path, clock.clone());
    assert_eq!(state.get("cells"), None);
    assert_eq!(clock.monotonic(), 17.0, "tried for so long, and no longer");
    assert_eq!(std::fs::read_to_string(folder.path.join("state.json.unread")).unwrap(), WHOLE, "it may yet read on another day");
}

/// A text nobody can read is as it is: waiting makes it no better, and the cells of the machine wait with the scout.
#[test]
fn a_text_that_does_not_read_is_not_waited_for_nor_is_a_file_that_is_not_there() {
    let (folder, path) = written("at-once", "{");
    let (disk, clock) = (HandDisk::default(), HandClock::at(7));
    ScoutState::open_on(&disk, &path, clock.clone());
    ScoutState::open_on(&disk, &folder.path.join("never.json"), clock.clone());
    assert_eq!(clock.monotonic(), 7.0);
    assert_eq!(files(&folder), ["state.json.unread"], "a first start has nothing to put aside");
}

#[test]
fn a_file_that_cannot_be_put_aside_is_not_written_over() {
    let (folder, path) = written("fixed", "{");
    let state = ScoutState::open_on(&HandDisk { is_fixed: true, ..HandDisk::default() }, &path, HandClock::at(7));
    state.change(|doc| doc.insert("cells".into(), json!({"c2": {}})));
    assert_eq!(state.get("cells"), Some(json!({"c2": {}})), "the run has its state all the same");
    assert_eq!((files(&folder), std::fs::read_to_string(&path).unwrap()), (vec!["state.json".to_string()], "{".to_string()));
}

/// Issue #781: a scout with no file left cannot write its state, and its cells start and stop meanwhile.
#[test]
fn what_the_disk_would_not_take_is_in_the_file_with_the_next_save_it_takes() {
    let (folder, path) = written("refused", WHOLE);
    let clock = HandClock::at(7);
    let state = ScoutState::open_on(&SystemDisk, &path, clock.clone());
    let holds = |key: &str, value: Value| state.change(|doc| drop(doc.insert(key.into(), value)));
    // A folder in the file's place: every save is refused.
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    holds("cells", json!({"c1": {"port": 22011}, "c2": {"port": 22012}}));
    holds("stopped", json!(["c3"]));
    assert!(state.refusals.lock().unwrap().is_told, "the log has it");
    assert_eq!(state.get("stopped"), Some(json!(["c3"])), "the run knows it all the same");
    assert_eq!(files(&folder), ["state.json"], "and leaves nothing of a refused save beside the file");

    std::fs::remove_dir(&path).unwrap();
    clock.pass(60);
    // The next beat, a minute later at the most, is a save too.
    holds("heartbeat", json!({"state": "ok"}));
    let next = ScoutState::load(&path, 8);
    let known = (next.get("cells"), next.get("stopped"));
    assert_eq!(known, (Some(json!({"c1": {"port": 22011}, "c2": {"port": 22012}})), Some(json!(["c3"]))));
    assert!(!state.refusals.lock().unwrap().is_told, "the log has that too");
}

/// Issue #781: a scout with a file or two left has a save refused and the next one taken, over and over. On a stand its log had eighteen lines of
/// that in three minutes.
#[test]
fn saves_refused_and_taken_by_turns_are_one_line_a_minute_and_the_last_line_is_true() {
    let refused = || Err(io::Error::from_raw_os_error(24));
    let said = |outcomes: &dyn Fn(u32) -> io::Result<()>| {
        let mut refusals = Refusals::default();
        let heard = |second: u32| refusals.words(&outcomes(second), f64::from(second)).map(|words| (second, words));
        (0..=300).step_by(5).filter_map(heard).collect::<Vec<_>>()
    };
    let lines = |said: &[(u32, String)]| said.iter().map(|(at, words)| (*at, words.contains("not saved"))).collect::<Vec<_>>();

    let by_turns = said(&|second| if second % 10 == 0 { refused() } else { Ok(()) });
    assert_eq!(lines(&by_turns), [(0, true), (65, false), (130, true), (195, false), (260, true)]);
    let taken = |refused: u32| format!("[state] saved, after {refused} saves that were refused");
    assert_eq!((&by_turns[1].1, &by_turns[3].1), (&taken(7), &taken(13)), "each counts from the one before it");

    let once = said(&|second| if second == 100 { refused() } else { Ok(()) });
    assert_eq!(lines(&once), [(100, true), (160, false)], "the last line is that it is saved");

    let (row, never) = (said(&|_| refused()), said(&|_| Ok(())));
    assert_eq!(
        (lines(&row), never),
        (vec![(0, true)], Vec::new()),
        "a row of refusals is one line, and saves that are taken are none"
    );
}

/// Where the models lie is known to the next scout by the file alone: this run may not know better than the file.
#[test]
fn what_the_next_scout_leans_on_changes_only_when_it_is_written_down() {
    let (folder, path) = written("settled", WHOLE);
    let state = ScoutState::load(&path, 7);
    let lies_in = |place: &str| state.settle(|doc| drop(doc.insert("cacheDir".into(), json!(place))));
    let next = || ScoutState::load(&path, 8).get("cacheDir");
    lies_in("/mnt/one").unwrap();
    assert_eq!((state.get("cacheDir"), next()), (Some(json!("/mnt/one")), Some(json!("/mnt/one"))));

    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let refused = lies_in("/mnt/two").unwrap_err();
    assert_eq!(refused.status, 500);
    assert!(refused.message.contains(&path.display().to_string()), "it names the file: {refused:?}");
    assert_eq!(state.get("cacheDir"), Some(json!("/mnt/one")));
    assert_eq!(files(&folder), ["state.json"], "no half of a file is left beside it");

    std::fs::remove_dir(&path).unwrap();
    lies_in("/mnt/two").unwrap();
    assert_eq!((state.get("cacheDir"), next()), (Some(json!("/mnt/two")), Some(json!("/mnt/two"))));
    assert_eq!(state.get("cells"), Some(json!({"c1": {"port": 22011}})), "and the rest is as it was");
}

#[test]
fn a_run_that_keeps_its_state_in_memory_alone_can_promise_the_next_one_nothing() {
    let (_folder, path) = written("unsettled", "{");
    let state = ScoutState::open_on(&HandDisk { is_fixed: true, ..HandDisk::default() }, &path, HandClock::at(7));
    let refused = state.settle(|doc| drop(doc.insert("cacheDir".into(), json!("/mnt/one")))).unwrap_err();
    assert!(refused.message.contains("in memory alone"), "{refused:?}");
    assert_eq!((state.get("cacheDir"), std::fs::read_to_string(&path).unwrap()), (None, "{".to_string()));
}
