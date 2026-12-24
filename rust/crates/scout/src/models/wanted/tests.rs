//! What a stop does to the work under way (issue #763): the copying, the comparing and every wait of the start end within seconds, and what
//! somebody else needs goes on. The controller holds its files where a test wants the work to stand, and the clock is the test's.

use super::{A, B, C, FILES, Rig, S1, S2, WHOLE, disk_at, listing, versioned, work_of};
use crate::models::reservations::{RoomAsked, RoomFor};
use crate::models::{CacheKeeper, Caller, ModelFetcher, Patience, Wanted};
use crate::tests::{HeldController, Soon, StandIn};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

/// A file of the library, long enough to stand half way.
const MODEL: &[u8] = &[b'x'; 5000];

/// The start of a cell which the test stops: what `CellTable::caller` says of it, in the test's hand.
struct Start {
    stands: Arc<AtomicBool>,
    looks: Arc<AtomicUsize>,
    caller: Caller,
}

impl Start {
    fn of(cell: &str) -> Self {
        let (stands, looks) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicUsize::new(0)));
        let (seen, looked) = (Arc::clone(&stands), Arc::clone(&looks));
        let wanted = Wanted::while_it(move || {
            let stands = seen.load(Ordering::SeqCst);
            looked.fetch_add(1, Ordering::SeqCst);
            stands
        });
        Self { stands, looks, caller: Caller { cell: cell.to_string(), wanted } }
    }

    fn falls(&self) {
        self.stands.store(false, Ordering::SeqCst);
    }

    /// Stopped, and its work has seen it: the seconds it goes on for are counted from here.
    fn stop(&self) {
        self.falls();
        self.looks_again();
    }

    /// Whether whoever works for it asked twice more: what the first of the two answers led to is done by the second.
    fn looks_again(&self) -> bool {
        let before = self.looks.load(Ordering::SeqCst);
        Soon::comes(|| self.looks.load(Ordering::SeqCst) >= before + 3)
    }
}

fn weighs(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |meta| meta.len())
}

fn rig_of(name: &str, controller: &HeldController) -> Rig {
    let rig = Rig::new(name);
    rig.config.set("controllerUrl", json!(controller.address()));
    rig
}

fn names(files: &[&str]) -> Vec<String> {
    files.iter().map(|file| (*file).to_string()).collect()
}

#[test]
fn a_stopped_start_s_copy_ends_in_seconds_and_leaves_no_unfinished_file() {
    let controller = HeldController::of(&[(A, MODEL)]);
    controller.holds(A, 1000);
    let rig = rig_of("stop-copy", &controller);
    let (local, temporary) = (rig.cache.join(A), rig.cache.join(A).with_extension("tmp"));
    let start = Start::of("c1");
    thread::scope(|scope| {
        let _held = controller.held();
        let work = scope.spawn(|| rig.models.fetch_all(&names(&[A]), true, &start.caller, None));
        Soon::until("a copy under way", || weighs(&temporary) == 1000);
        start.stop();
        controller.holds(A, 3000);
        rig.clock.pass(2);
        assert!(
            start.looks_again() && !work.is_finished(),
            "for the seconds in which its cell may be started again the copy waits"
        );
        assert_eq!(weighs(&temporary), 1000, "and takes no more of the disk");
        rig.clock.pass(2);
        let ended = Soon::comes(|| work.is_finished() && controller.abandoned() == [A]);
        controller.lets_all_go();
        assert!(ended, "then it ends, and lets go of the controller");
        assert!(work.join().unwrap().is_err(), "a stopped start has no files");
    });
    assert!(!temporary.exists() && !local.exists(), "the unfinished file goes, and no model takes its name");
    assert!(!rig.cache.join("org").exists(), "nor are the folders made for it left");
    assert!(rig.written_down().is_empty(), "nor its name on the record: {:?}", rig.written_down());
    assert_eq!(controller.sent(), [A], "nothing is asked for again");
}

#[test]
fn a_cell_stopped_and_started_again_goes_on_with_the_same_copy() {
    // A cell that keeps its models, and one that brings them anew at each start.
    for keeps in [true, false] {
        let controller = HeldController::of(&[(A, MODEL)]);
        controller.holds(A, 1000);
        let heard: Arc<Mutex<Vec<Map<String, Value>>>> = Arc::default();
        let sink = Arc::clone(&heard);
        let rig = Rig::with_progress("stop-again", || false, Arc::new(move |_, fields| sink.lock().unwrap().push(fields)));
        rig.config.set("controllerUrl", json!(controller.address()));
        let temporary = rig.cache.join(A).with_extension("tmp");
        let downloading = || heard.lock().unwrap().iter().filter(|said| said.get("phase") == Some(&json!("downloading"))).count();
        let (stopped, again) = (Start::of("c1"), Start::of("c1"));
        thread::scope(|scope| {
            let _held = controller.held();
            let old = scope.spawn(|| rig.models.fetch_all(&names(&[A]), keeps, &stopped.caller, None));
            Soon::until("a copy under way", || weighs(&temporary) == 1000);
            stopped.stop();
            rig.clock.pass(2);
            let new = scope.spawn(|| rig.models.fetch_all(&names(&[A]), keeps, &again.caller, None));
            Soon::until("the copy under way on the new start's card", || downloading() == 2);
            rig.clock.pass(60);
            controller.holds(A, 2000);
            let goes_on = Soon::comes(|| weighs(&temporary) == 2000);
            controller.lets_all_go();
            assert!(goes_on, "the start that came needs the file, however long ago the other was stopped");
            assert_eq!(new.join().unwrap().unwrap(), [rig.cache.join(A).display().to_string()]);
            drop(old.join().unwrap());
        });
        assert_eq!(controller.sent(), [A], "keeps its models: {keeps} — one copy, not two");
        assert_eq!(fs::read(rig.cache.join(A)).unwrap(), MODEL);
    }
}

#[test]
fn a_file_another_start_names_comes_whole_and_the_stopped_start_goes_no_further() {
    let controller = HeldController::of(&[(A, MODEL), (B, MODEL), (C, MODEL)]);
    controller.holds(A, 1000);
    controller.holds(B, 1000);
    let rig = rig_of("stop-shared", &controller);
    let half = |file: &str| weighs(&rig.cache.join(file).with_extension("tmp")) == 1000;
    let (stopped, other) = (Start::of("c1"), Start::of("c2"));
    thread::scope(|scope| {
        let _held = controller.held();
        let first = scope.spawn(|| rig.models.fetch_all(&names(&[A, C]), true, &stopped.caller, None));
        Soon::until("the first start's copy under way", || half(A));
        // The other start stands at its own file: it has not come to the one the first start copies, and will.
        let second = scope.spawn(|| rig.models.fetch_all(&names(&[B, A]), true, &other.caller, None));
        Soon::until("the other start's copy under way", || half(B));
        stopped.stop();
        rig.clock.pass(60);
        controller.lets_go(A);
        let ended = Soon::comes(|| first.is_finished());
        let whole = weighs(&rig.cache.join(A));
        controller.lets_all_go();
        assert!(ended && first.join().unwrap().is_err(), "the stopped start leaves with the file somebody else needs");
        assert_eq!(whole, 5000, "which came whole");
        assert_eq!(second.join().unwrap().unwrap().len(), 2);
    });
    assert_eq!(controller.sent(), [A, B], "each file once, and none of the stopped start's own");
}

#[test]
fn a_file_a_group_asked_for_comes_whole_after_the_stop_of_the_start_that_brought_it() {
    let controller = HeldController::of(&[(A, MODEL)]);
    controller.holds(A, 1000);
    let rig = rig_of("stop-group", &controller);
    let local = work_of(&rig, "work").join(A);
    let start = Start::of("c1");
    thread::scope(|scope| {
        let _held = controller.held();
        let work = scope.spawn(|| rig.work_models.fetch_all(&names(&[A]), true, &start.caller, None));
        Soon::until("a copy under way", || weighs(&local.with_extension("tmp")) == 1000);
        rig.work.hold_and_bring("c2", &names(&[A]), Some(&json!({ A: {"size": 5000} })), None).unwrap();
        start.stop();
        rig.clock.pass(60);
        controller.lets_go(A);
        drop(work.join().unwrap());
    });
    Soon::until("the group's copies", || rig.work.arrivals.lock().unwrap().is_empty());
    assert_eq!(fs::read(&local).unwrap(), MODEL);
    assert_eq!(controller.sent(), [A]);
}

#[test]
fn a_stopped_start_gives_its_room_back_at_once() {
    let rig = Rig::new("stop-room");
    rig.disks.has_free(&rig.cache, ModelFetcher::LEFT_FREE + 10);
    let start = Start::of("c1");
    // Its own thread holds the plan until it has seen the stop.
    let _plan = rig.models.reserve(&names(&[A]), &[(A.to_string(), 7)].into(), A, &start.caller.wanted).unwrap();
    let another = || rig.models.reserve(&names(&[B]), &[(B.to_string(), 5)].into(), B, &Wanted::default());
    let of_no_start = || rig.models.before_write(&rig.cache.join(C), 5, C, &|| true);
    assert!(another().is_err() && of_no_start().is_err(), "7 bytes of the 10 are promised to the first start");
    start.falls();
    assert!(another().is_ok() && of_no_start().is_ok(), "and are free the moment it is stopped");
}

#[test]
fn no_room_is_foretold_while_a_stopped_start_is_still_at_work() {
    let rig = Rig::new("stop-preview");
    CacheKeeper::pair(&rig.keeper, &rig.work);
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 10)));
    let query = json!({"shelf": "cache", "path": "/data", "files": [B], "needBytes": 4});
    let preview = || rig.keeper.preview(&rig.work, query.as_object().unwrap());
    let start = Start::of("c1");
    let at_work = rig.models.reserve(&names(&[A]), &[(A.to_string(), 7)].into(), A, &start.caller.wanted).unwrap();
    start.falls();
    assert_eq!(preview().unwrap_err().status, 409, "its unfinished file is not gone yet");
    drop(at_work);
    assert_eq!(preview().unwrap()["possible"], true);
}

/// The last question before a copy goes takes seconds: whoever came first may be stopped meanwhile, and then the room is there without it.
#[test]
fn no_copy_goes_for_a_start_that_was_stopped_while_the_controller_answered() {
    let first = Start::of("c1");
    let (stands, questions) = (Arc::clone(&first.stands), AtomicUsize::new(0));
    let controller = StandIn::serving(move |head| {
        if head.contains("bytes=0-0") && questions.fetch_add(1, Ordering::SeqCst) == 1 {
            stands.store(false, Ordering::SeqCst);
        }
        versioned(head)
    });
    let rig = Rig::new("stop-last-question").with_controller(&controller);
    CacheKeeper::pair(&rig.keeper, &rig.work);
    rig.models.ensure(A, &super::fetch()).unwrap();
    let free = || Some(ModelFetcher::LEFT_FREE + if rig.cache.join(A).exists() { 4 } else { 8 });
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 4)));
    let _at_work = rig.models.reserve(&names(&[B]), &[(B.to_string(), 4)].into(), B, &first.caller.wanted).unwrap();
    assert!(super::asks_room(&rig, C, 4, &free).is_ok());
    assert_eq!(rig.left(), [A]);
    assert!(!first.caller.wanted.still(), "the first start was stopped by the answer");
}

/// The cell is saved with another model and started again: the half of the first goes in a moment, and what it held is room enough.
#[test]
fn a_stopped_start_s_half_goes_before_any_whole_copy_does() {
    let controller = HeldController::of(&[(A, MODEL), (B, MODEL), (C, MODEL)]);
    let rig = rig_of("stop-half-first", &controller);
    CacheKeeper::pair(&rig.keeper, &rig.work);
    rig.models.ensure(C, &super::fetch()).unwrap();
    controller.holds(A, 1000);
    let (stopped, again) = (Start::of("c1"), Start::of("c1"));
    let half = rig.cache.join(A).with_extension("tmp");
    thread::scope(|scope| {
        let _held = controller.held();
        let old = scope.spawn(|| rig.models.fetch_all(&names(&[A]), true, &stopped.caller, None));
        Soon::until("a copy under way", || weighs(&half) == 1000);
        rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 4000)));
        stopped.stop();
        let new = scope.spawn(|| rig.models.fetch_all(&names(&[B]), true, &again.caller, None));
        assert!(again.looks_again(), "the new start waits for the room of the old one's half");
        rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 5000)));
        rig.clock.pass(4);
        assert!(old.join().unwrap().is_err());
        assert!(new.join().unwrap().is_ok());
    });
    assert_eq!(rig.left(), [B, C], "the whole copy stays: there was room without it");
}

#[test]
fn a_stop_is_heard_in_the_rest_between_two_tries() {
    let start = Start::of("c1");
    let stands = Arc::clone(&start.stands);
    // The connection breaks at each try; the stop comes as the first rest begins.
    let controller = StandIn::serving(|_| b"HTTP/1.1 200 OK\r\nContent-Length: 5000\r\nConnection: close\r\n\r\nGGUF".to_vec());
    let rig = Rig::with_progress(
        "stop-rest",
        || false,
        Arc::new(move |_, fields| {
            if fields.get("downloadingFile").and_then(Value::as_str).is_some_and(|said| said.contains("retry 1 in 5s")) {
                stands.store(false, Ordering::SeqCst);
            }
        }),
    )
    .with_controller(&controller);
    let hints = json!({ A: {"size": 5000} });
    thread::scope(|scope| {
        let work = scope.spawn(|| rig.models.fetch_all(&names(&[A]), true, &start.caller, Some(&hints)));
        Soon::until("the first rest", || !start.stands.load(Ordering::SeqCst));
        assert!(start.looks_again(), "it looks whether to go on");
        rig.clock.pass(4);
        assert!(work.join().unwrap().is_err());
    });
    assert_eq!(controller.asked().len(), 1, "no second try");
    assert!(!rig.cache.join(A).with_extension("tmp").exists());
}

#[test]
fn a_start_that_waits_for_another_s_copy_leaves_the_moment_it_is_stopped() {
    let controller = HeldController::of(&[(A, MODEL)]);
    controller.holds(A, 1000);
    let heard: Arc<Mutex<BTreeSet<String>>> = Arc::default();
    let sink = Arc::clone(&heard);
    let report = move |cell: &str, fields: Map<String, Value>| {
        if fields.get("phase") == Some(&json!("downloading")) {
            sink.lock().unwrap().insert(cell.to_string());
        }
    };
    let rig = Rig::with_progress("stop-waiting", || false, Arc::new(report));
    rig.config.set("controllerUrl", json!(controller.address()));
    let temporary = rig.cache.join(A).with_extension("tmp");
    let (writes, waits) = (Start::of("c1"), Start::of("c2"));
    thread::scope(|scope| {
        let _held = controller.held();
        let first = scope.spawn(|| rig.models.fetch_all(&names(&[A]), true, &writes.caller, None));
        Soon::until("a copy under way", || weighs(&temporary) == 1000);
        let second = scope.spawn(|| rig.models.fetch_all(&names(&[A]), true, &waits.caller, None));
        Soon::until("the second start at the copy of the first", || heard.lock().unwrap().contains("c2"));
        waits.falls();
        let left = Soon::comes(|| second.is_finished());
        let stands = weighs(&temporary);
        controller.lets_all_go();
        assert!(left && second.join().unwrap().is_err(), "it waits for nobody's copy any more");
        assert_eq!(stands, 1000, "and the copy it waited for goes on");
        assert!(first.join().unwrap().is_ok());
    });
    assert_eq!(controller.sent(), [A]);
}

#[test]
fn a_stop_is_heard_while_the_controller_says_nothing() {
    // Before the size of a file is said, and before its copy begins.
    for mute in [true, false] {
        let controller = HeldController::of(&[(A, MODEL)]);
        if mute {
            controller.is_mute()
        } else {
            controller.is_silent(A)
        }
        let said = Arc::new(AtomicUsize::new(0));
        let sink = Arc::clone(&said);
        let counts = move |_: &str, _| {
            sink.fetch_add(1, Ordering::SeqCst);
        };
        let rig = Rig::with_progress("stop-silent", || false, Arc::new(counts));
        rig.config.set("controllerUrl", json!(controller.address()));
        let start = Start::of("c1");
        thread::scope(|scope| {
            let _held = controller.held();
            let work = scope.spawn(|| rig.models.fetch_all(&names(&[A]), true, &start.caller, None));
            Soon::until("the question", || if mute { controller.heard() == 1 } else { controller.sent() == [A] });
            start.falls();
            let ended = Soon::comes(|| {
                rig.clock.pass(1);
                work.is_finished()
            });
            controller.lets_all_go();
            assert!(ended && work.join().unwrap().is_err(), "mute: {mute}");
        });
        assert_eq!(said.load(Ordering::SeqCst), usize::from(!mute), "the whole of a stopped start is no word for the card");
        assert!(!rig.cache.join("org").exists(), "nothing of it is left");
    }
}

#[test]
fn a_start_stopped_before_its_files_are_looked_at_says_nothing_and_asks_for_nothing() {
    let controller = HeldController::of(&[(A, MODEL)]);
    let said = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&said);
    let counts = move |_: &str, _| {
        sink.fetch_add(1, Ordering::SeqCst);
    };
    let rig = Rig::with_progress("stop-before", || false, Arc::new(counts));
    rig.config.set("controllerUrl", json!(controller.address()));
    let start = Start::of("c1");
    start.falls();
    assert!(rig.models.fetch_all(&names(&[A]), true, &start.caller, Some(&json!({ A: {"size": 5000} }))).is_err());
    assert_eq!((said.load(Ordering::SeqCst), controller.heard()), (0, 0));
}

#[test]
fn a_stopped_copy_of_a_folder_keeps_its_whole_files_and_the_next_start_goes_on_from_them() {
    let weights = format!("{WHOLE}/model-00001.safetensors");
    let files = folder_files();
    let files: Vec<(&str, &[u8])> = files.iter().map(|(path, bytes)| (path.as_str(), *bytes)).collect();
    let controller = HeldController::of(&files).with_listing(WHOLE, &listing());
    controller.holds(&weights, 4);
    let rig = rig_of("stop-folder", &controller);
    let part = rig.cache.join(format!("{WHOLE}.part"));
    let hints = json!({ WHOLE: {"dir": true} });
    let start = Start::of("c1");
    thread::scope(|scope| {
        let _held = controller.held();
        let work = scope.spawn(|| rig.models.fetch_all(&names(&[WHOLE]), true, &start.caller, Some(&hints)));
        Soon::until("the weights under way", || weighs(&part.join("model-00001.safetensors.tmp")) == 4);
        start.stop();
        rig.clock.pass(4);
        let ended = Soon::comes(|| work.is_finished());
        controller.lets_all_go();
        assert!(ended && work.join().unwrap().is_err());
    });
    assert_eq!(fs::read(part.join("config.json")).unwrap(), FILES[0].1, "a file that came whole stays");
    assert!(!part.join("model-00001.safetensors.tmp").exists(), "and the unfinished one goes");
    assert!(!rig.cache.join(WHOLE).exists(), "half a folder is no model");
    let again = rig.models.fetch_all(&names(&[WHOLE]), true, &Start::of("c1").caller, Some(&hints)).unwrap();
    assert_eq!(again, [rig.cache.join(WHOLE).display().to_string()]);
    let asked = controller.sent();
    let times = |rel: &str| asked.iter().filter(|path| **path == format!("{WHOLE}/{rel}")).count();
    assert_eq!((times("config.json"), times("model-00001.safetensors"), times("blobs/abc")), (1, 2, 1));
}

/// The files of the model folder `WHOLE` under their names in the library.
fn folder_files() -> Vec<(String, &'static [u8])> {
    FILES.iter().map(|(rel, bytes)| (format!("{WHOLE}/{rel}"), *bytes)).collect()
}

#[test]
fn a_folder_another_start_needs_comes_whole_with_no_file_asked_for_twice() {
    let files = folder_files();
    let files: Vec<(&str, &[u8])> = files.iter().map(|(path, bytes)| (path.as_str(), *bytes)).collect();
    let weights = format!("{WHOLE}/model-00001.safetensors");
    let controller = HeldController::of(&files).with_listing(WHOLE, &listing());
    controller.holds(&weights, 4);
    let rig = rig_of("stop-folder-shared", &controller);
    let half = rig.cache.join(format!("{WHOLE}.part/model-00001.safetensors.tmp"));
    let hints = json!({ WHOLE: {"dir": true} });
    let (stopped, other) = (Start::of("c1"), Start::of("c2"));
    thread::scope(|scope| {
        let _held = controller.held();
        let first = scope.spawn(|| rig.models.fetch_all(&names(&[WHOLE]), true, &stopped.caller, Some(&hints)));
        Soon::until("the weights under way", || weighs(&half) == 4);
        // A start that keeps no copies: it takes the folder that came whole all the same.
        let second = scope.spawn(|| rig.models.fetch_all(&names(&[WHOLE]), false, &other.caller, Some(&hints)));
        assert!(other.looks_again(), "the other start waits for its turn");
        stopped.stop();
        rig.clock.pass(60);
        controller.lets_all_go();
        assert!(first.join().unwrap().is_err(), "the stopped start brings the folder for the other, and goes no further");
        assert_eq!(second.join().unwrap().unwrap(), [rig.cache.join(WHOLE).display().to_string()]);
    });
    let mut asked = controller.sent();
    asked.sort();
    let mut all: Vec<&str> = files.iter().map(|(path, _)| *path).collect();
    all.sort_unstable();
    assert_eq!(asked, all, "each file came once");
}

#[test]
fn a_stopped_copy_of_a_split_model_keeps_its_whole_parts() {
    let controller = HeldController::of(&[(S1, MODEL), (S2, MODEL)]);
    controller.holds(S2, 1000);
    let rig = rig_of("stop-split", &controller);
    let second = rig.cache.join(S2).with_extension("tmp");
    let start = Start::of("c1");
    thread::scope(|scope| {
        let _held = controller.held();
        let work = scope.spawn(|| rig.models.fetch_all(&names(&[S1]), true, &start.caller, None));
        Soon::until("the second part under way", || weighs(&second) == 1000);
        start.stop();
        rig.clock.pass(4);
        let ended = Soon::comes(|| work.is_finished());
        controller.lets_all_go();
        assert!(ended && work.join().unwrap().is_err());
    });
    assert_eq!((rig.left(), rig.written_down()), (names(&[S1]), names(&[S1])));
}

/// The new start of a cell writes on the card the old one wrote on: one that finishes the file under way for it says nothing more there.
#[test]
fn a_stopped_start_says_nothing_of_its_own_whole_on_the_card_of_the_next() {
    let controller = HeldController::of(&[(A, MODEL), (B, MODEL)]);
    controller.holds(A, 1000);
    controller.holds(B, 1000);
    let heard: Arc<Mutex<Vec<Map<String, Value>>>> = Arc::default();
    let sink = Arc::clone(&heard);
    let rig = Rig::with_progress("stop-card", || false, Arc::new(move |_, fields| sink.lock().unwrap().push(fields)));
    rig.config.set("controllerUrl", json!(controller.address()));
    let half = |file: &str| weighs(&rig.cache.join(file).with_extension("tmp")) == 1000;
    let (stopped, again) = (Start::of("c1"), Start::of("c1"));
    thread::scope(|scope| {
        let _held = controller.held();
        let old = scope.spawn(|| rig.models.fetch_all(&names(&[A]), true, &stopped.caller, None));
        Soon::until("a copy under way", || half(A));
        let new = scope.spawn(|| rig.models.fetch_all(&names(&[A, B]), true, &again.caller, None));
        Soon::until("the new start's whole", || {
            heard.lock().unwrap().iter().any(|said| said.get("totalBytes") == Some(&json!(10000)))
        });
        stopped.stop();
        let said_before = heard.lock().unwrap().len();
        controller.lets_go(A);
        Soon::until("the new start at its second file", || half(B));
        drop(old.join().unwrap());
        let said = heard.lock().unwrap().split_off(said_before);
        controller.lets_all_go();
        assert!(said.iter().all(|words| words.get("totalBytes") == Some(&json!(10000))), "{said:?}");
        assert!(new.join().unwrap().is_ok());
    });
}

/// What a copy under way said on the cards: the cell, and the whole it was counted in.
type Said = Arc<Mutex<Vec<(String, u64)>>>;

/// The starts' own words at their two ends are not of it.
fn copying_said(name: &str, controller: &HeldController) -> (Rig, Said) {
    let heard = Said::default();
    let sink = Arc::clone(&heard);
    let report = move |cell: &str, fields: Map<String, Value>| {
        if let (true, Some(whole)) =
            (fields.contains_key("downloadBytesPerSec"), fields.get("totalBytes").and_then(Value::as_u64))
        {
            sink.lock().unwrap().push((cell.to_string(), whole));
        }
    };
    let rig = Rig::with_progress(name, || false, Arc::new(report));
    rig.config.set("controllerUrl", json!(controller.address()));
    (rig, heard)
}

/// Its cell may be starting with another model by now, whose bar is that model's.
#[test]
fn the_card_of_a_stopped_start_hears_nothing_more_of_a_file_somebody_else_needs() {
    let controller = HeldController::of(&[(A, MODEL)]);
    controller.holds(A, 1000);
    let (rig, heard) = copying_said("stop-card-quiet", &controller);
    let (stopped, other) = (Start::of("c1"), Start::of("c2"));
    let told = |cell: &str| heard.lock().unwrap().iter().filter(|(name, _)| name == cell).count();
    thread::scope(|scope| {
        let _held = controller.held();
        let first = scope.spawn(|| rig.models.fetch_all(&names(&[A]), true, &stopped.caller, None));
        Soon::until("the copy on the first card", || told("c1") == 1);
        let second = scope.spawn(|| rig.models.fetch_all(&names(&[A]), true, &other.caller, None));
        Soon::until("the copy on the second card", || told("c2") == 1);
        stopped.stop();
        controller.lets_all_go();
        assert!(first.join().unwrap().is_err() && second.join().unwrap().is_ok());
    });
    assert_eq!((told("c1"), told("c2")), (1, 2), "the end of the copy is said to the one who waits for it");
}

/// A group brings an assembly's file, and the assembly itself is started with one file more: its card counts in the start's whole.
#[test]
fn a_card_two_bring_files_for_counts_in_the_whole_of_the_one_who_came_last() {
    let controller = HeldController::of(&[(A, MODEL), (B, MODEL)]);
    controller.holds(A, 1000);
    controller.holds(B, 1000);
    let (rig, heard) = copying_said("card-of-two", &controller);
    let said = || heard.lock().unwrap().iter().map(|(_, whole)| *whole).collect::<Vec<_>>();
    thread::scope(|scope| {
        let _held = controller.held();
        let group = scope.spawn(|| rig.models.fetch_all(&names(&[A]), true, &Caller::always("c1"), None));
        Soon::until("the group's copy", || said() == [5000]);
        let start = scope.spawn(|| rig.models.fetch_all(&names(&[A, B]), true, &Caller::always("c1"), None));
        Soon::until("the start at the same copy", || said() == [5000, 10000]);
        controller.lets_go(A);
        assert!(group.join().unwrap().is_ok());
        let after = said();
        controller.lets_all_go();
        assert!(
            after.len() > 2 && after.iter().skip(1).all(|whole| *whole == 10000),
            "one word of each step, and of one whole: {after:?}"
        );
        assert!(start.join().unwrap().is_ok());
    });
}

#[test]
fn a_start_stopped_while_room_is_made_for_it_takes_no_copy_more() {
    // The answer with which the stop comes: A is asked about, B is, A once more before it goes, B once more.
    for (at, left) in [(1, &[A, B][..]), (2, &[A, B]), (3, &[A, B]), (4, &[B])] {
        let start = Start::of("c1");
        let (stands, questions) = (Arc::clone(&start.stands), Arc::new(AtomicUsize::new(0)));
        let count = Arc::clone(&questions);
        let controller = StandIn::serving(move |head| {
            if head.contains("bytes=0-0") && count.fetch_add(1, Ordering::SeqCst) + 1 == at {
                stands.store(false, Ordering::SeqCst);
            }
            versioned(head)
        });
        let rig = Rig::new("stop-making-room").with_controller(&controller);
        CacheKeeper::pair(&rig.keeper, &rig.work);
        for file in [A, B] {
            rig.models.ensure(file, &super::fetch()).unwrap();
        }
        rig.disks.has(&rig.cache, Some(disk_at("/data", 0)));
        let gone = |file: &str| if rig.cache.join(file).exists() { 0 } else { 4 };
        let patience = Patience { until: f64::MAX, go_on: start.caller.wanted.go_on() };
        let file = rig.cache.join(C);
        let asked = RoomAsked { label: C, what: RoomFor::File(&file, 8), patience: &patience };
        let refused = rig.models.room_maker.get().unwrap()(&asked, &|| Some(ModelFetcher::LEFT_FREE + gone(A) + gone(B)));
        assert!(refused.is_err(), "stopped with answer {at}");
        assert_eq!(rig.left(), left, "stopped with answer {at}");
        assert_eq!(questions.load(Ordering::SeqCst), at, "and nothing more is asked");
    }
}

/// The room was there when the start asked for it, and somebody else took it before its file came.
#[test]
fn a_stop_is_heard_while_a_file_about_to_be_written_waits_for_room() {
    let controller = HeldController::of(&[(A, MODEL), (B, MODEL)]);
    controller.holds(A, 1000);
    controller.is_silent(B);
    let rig = crowded("stop-before-write", &controller);
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 5000)));
    let start = Start::of("c1");
    thread::scope(|scope| {
        let _held = controller.held();
        let work = scope.spawn(|| rig.models.fetch_all(&names(&[B]), true, &start.caller, None));
        Soon::until("the file asked for", || controller.sent() == [B]);
        rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
        controller.lets_go(B);
        Soon::until("an old copy compared for its room", || controller.sent() == [B, A]);
        start.falls();
        let ended = Soon::comes(|| {
            rig.clock.pass(1);
            work.is_finished()
        });
        controller.lets_all_go();
        assert!(ended && work.join().unwrap().is_err());
    });
    assert_eq!(rig.left(), [A]);
}

/// A machine with no room for a copy, and one copy on it of before the receipts: whoever wants room has that copy compared, byte by byte.
fn crowded(name: &str, controller: &HeldController) -> Rig {
    let rig = rig_of(name, controller);
    CacheKeeper::pair(&rig.keeper, &rig.work);
    rig.ours(A, MODEL);
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
    rig
}

/// A stopped start may be at work for long yet, at a file somebody else needs: it is waited for a moment, and room is made.
#[test]
fn room_is_made_though_a_stopped_start_does_not_end() {
    let controller = HeldController::of(&[(A, MODEL), (B, MODEL), (C, MODEL)]);
    let rig = rig_of("stop-at-work", &controller);
    CacheKeeper::pair(&rig.keeper, &rig.work);
    rig.models.ensure(A, &super::fetch()).unwrap();
    let stopped = Start::of("c1");
    let _at_work = rig.models.reserve(&names(&[B]), &[(B.to_string(), 5000)].into(), B, &stopped.caller.wanted).unwrap();
    stopped.falls();
    rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
    rig.disks.gives_back(&rig.cache.join(A), 5000);
    thread::scope(|scope| {
        let start = scope.spawn(|| rig.models.fetch_all(&names(&[C]), true, &Caller::always("c2"), None));
        let began = Soon::comes(|| {
            rig.clock.pass(1);
            start.is_finished()
        });
        assert!(began && start.join().unwrap().is_ok());
    });
    assert_eq!(rig.left(), [C]);
}

/// The first of two starts wants the room of one copy, and both of them the room of two. The first needs nothing of what the second waits for.
#[test]
fn a_start_does_not_wait_for_the_room_of_one_that_came_after_it() {
    const D: &str = "org/d/q4/d-Q4.gguf";
    let controller = HeldController::of(&[(A, MODEL), (B, MODEL), (C, MODEL), (D, MODEL)]);
    controller.holds(A, 1000);
    controller.holds(C, 1000);
    let rig = crowded("room-in-turn", &controller);
    rig.ours(C, MODEL);
    rig.disks.gives_back(&rig.cache.join(A), 5000);
    let probes_of = |file: &str| controller.probed().iter().filter(|path| *path == file).count();
    thread::scope(|scope| {
        let _held = controller.held();
        let first = scope.spawn(|| rig.models.fetch_all(&names(&[B]), true, &Caller::always("c1"), None));
        Soon::until("the first copy compared", || controller.sent() == [A]);
        let second = scope.spawn(|| rig.models.fetch_all(&names(&[D]), true, &Caller::always("c2"), None));
        Soon::until("the second start at the same copy", || probes_of(A) == 2);
        controller.lets_go(A);
        let whole = Soon::comes(|| first.is_finished());
        let waits = Soon::comes(|| controller.sent().contains(&C.to_string())) && !second.is_finished();
        controller.lets_all_go();
        assert!(whole && first.join().unwrap().is_ok(), "the first start has the room of the first copy");
        assert!(waits, "while the second still waits for the other one");
        drop(second.join().unwrap());
    });
}

/// A copy may be proven good to go while another start comes for it.
#[test]
fn a_start_takes_no_copy_a_later_one_came_for() {
    let controller = HeldController::of(&[(A, MODEL), (B, MODEL)]);
    controller.holds(A, 1000);
    let rig = crowded("room-pinned", &controller);
    rig.disks.gives_back(&rig.cache.join(A), 5000);
    thread::scope(|scope| {
        let _held = controller.held();
        let first = scope.spawn(|| rig.models.fetch_all(&names(&[B]), true, &Caller::always("c1"), None));
        Soon::until("the copy compared", || controller.sent() == [A]);
        let _reads = rig.models.reserve(&names(&[A]), &[].into(), A, &Wanted::default()).unwrap();
        controller.lets_all_go();
        assert!(first.join().unwrap().is_err(), "there is no other copy to go");
    });
    assert_eq!(rig.left(), [A]);
}

#[test]
fn a_comparison_nobody_waits_for_any_more_ends() {
    let controller = HeldController::of(&[(A, MODEL), (B, MODEL)]);
    controller.holds(A, 1000);
    let rig = crowded("stop-comparison", &controller);
    let start = Start::of("c1");
    thread::scope(|scope| {
        let _held = controller.held();
        let work = scope.spawn(|| rig.models.fetch_all(&names(&[B]), true, &start.caller, None));
        Soon::until("a comparison under way", || controller.sent() == [A]);
        start.falls();
        let left = Soon::comes(|| work.is_finished());
        let goes_on = controller.abandoned().is_empty();
        let ended = Soon::comes(|| {
            rig.clock.pass(1);
            controller.abandoned() == [A]
        });
        controller.lets_all_go();
        assert!(left && work.join().unwrap().is_err(), "the stopped start waits for no comparison");
        assert!(goes_on, "which goes on for the seconds in which the cell may be started again");
        assert!(ended, "and then ends, with the library's file half read");
    });
    assert_eq!(rig.left(), [A], "a copy half compared is no copy to take");
}

#[test]
fn a_comparison_another_start_waits_for_goes_on_and_serves_it() {
    let controller = HeldController::of(&[(A, MODEL), (B, MODEL), (C, MODEL)]);
    controller.holds(A, 1000);
    let rig = crowded("stop-comparison-shared", &controller);
    // It makes room for both, on the disk of its blocks.
    rig.disks.allocation(&rig.cache.join(A), 10_000);
    let (stopped, other) = (Start::of("c1"), Start::of("c2"));
    thread::scope(|scope| {
        let _held = controller.held();
        let first = scope.spawn(|| rig.models.fetch_all(&names(&[B]), true, &stopped.caller, None));
        Soon::until("a comparison under way", || controller.sent() == [A]);
        let second = scope.spawn(|| rig.models.fetch_all(&names(&[C]), true, &other.caller, None));
        let probes = || controller.probed().iter().filter(|file| *file == A).count();
        Soon::until("the second start at the same copy", || probes() == 2);
        let waits = other.looks_again();
        stopped.falls();
        drop(first.join().unwrap());
        rig.clock.pass(60);
        controller.lets_go(A);
        let refused = second.join().unwrap();
        controller.lets_all_go();
        assert!(waits, "the second start waits for the comparison, and asks itself whether to");
        // The disk of this test has no more room for the copy that went: what counts is that the proof was there to take it by.
        assert!(refused.is_err());
    });
    assert_eq!(
        (controller.sent(), controller.abandoned()),
        (names(&[A]), Vec::<String>::new()),
        "one comparison, read to its end"
    );
    assert!(!rig.cache.join(A).exists(), "and the start that stayed made room by it");
}
