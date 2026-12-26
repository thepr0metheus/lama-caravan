//! The room for the copies of an assembly that joins an on-demand group, sought for as long as somebody asks about it (issue #763): an ask is
//! answered within its seconds, nothing is promised and nothing comes before one hears that there is room, and what nobody asks about ends.

use super::{A, B, C, NEW, Rig, disk_at, work_of};
use crate::cells::Cells;
use crate::errors::AppError;
use crate::models::held::{Arrival, Asked};
use crate::models::relocate::FileMove;
use crate::models::{CacheKeeper, ModelFetcher, Wanted};
use crate::refused::Refused;
use crate::tests::{HeldController, Soon, StandIn, TestCells, TestFolder};
use os::clock::Clock;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::{fs, thread};

const MODEL: &[u8] = &[b'x'; 5000];
const LARGER: &[u8] = &[b'x'; 10_000];
const GIB: u64 = 1 << 30;
/// A model that is a folder.
const FOLDER: &str = "org/whole";

/// A machine whose fast disk is full. One copy lies there, of before the receipts: it may go once its bytes are compared with the library's, and
/// then there is room for one model. The controller holds that comparison half way.
struct FullDisk {
    controller: HeldController,
    rig: Rig,
    work: PathBuf,
}

impl FullDisk {
    fn new(name: &str) -> Self {
        let files = [(A, MODEL), (B, MODEL), (C, MODEL), (NEW, MODEL), ("org/whole/weights.bin", &MODEL[..2000])];
        let listing = json!({"files": [{"path": "weights.bin", "size": 2000}], "links": [], "size": 2000});
        let controller = HeldController::of(&files).with_listing(FOLDER, &listing);
        controller.holds(A, 1000);
        let rig = Rig::new(name);
        rig.config.set("controllerUrl", json!(controller.address()));
        CacheKeeper::pair(&rig.keeper, &rig.work);
        let work = work_of(&rig, "work");
        rig.disks.has(&work, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
        rig.disks.gives_back(&work.join(A), 5000);
        let full = Self { controller, rig, work };
        full.lies(A);
        full
    }

    /// The model `file` lies on the fast disk, as this scout brought it.
    fn lies(&self, file: &str) {
        let path = self.work.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, MODEL).unwrap();
        self.rig.work_models.downloaded.add(&path);
    }

    /// An old copy of `file` that gives its room back once it goes.
    fn an_old_copy(&self, file: &str) {
        self.lies(file);
        self.rig.disks.gives_back(&self.work.join(file), 5000);
    }

    /// The disk has room for so many bytes; below zero it lacks them.
    fn has_room_for(&self, bytes: i64) {
        let free = ModelFetcher::LEFT_FREE.checked_add_signed(bytes).unwrap();
        self.rig.disks.has(&self.work, Some(disk_at("/data", free)));
    }

    /// The copy of `file` came from the library at `address` for an assembly that left its group since.
    fn brings(&self, file: &str, hints: &Value, address: &str) {
        self.rig.config.set("controllerUrl", json!(address));
        self.has_room_for(20_000);
        self.finds(file, hints);
        Soon::until("the copies", || !self.is_busy());
        self.rig.work.let_go("c1");
    }

    /// The controller asks for the copy of `file` for the assembly c1, to be answered within these seconds; `None`: a controller of before.
    fn asks(&self, file: &str, within: Option<f64>) -> Result<Value, AppError> {
        self.asks_of(file, 5000, within)
    }

    /// The same of a file of this size.
    fn asks_of(&self, file: &str, size: u64, within: Option<f64>) -> Result<Value, AppError> {
        self.asks_with(file, &json!({ file: {"size": size} }), within)
    }

    /// The same with these hints.
    fn asks_with(&self, file: &str, hints: &Value, within: Option<f64>) -> Result<Value, AppError> {
        self.rig.work.hold_and_bring("c1", &[file.to_string()], Some(hints), within)
    }

    /// What the asks of a controller come to, each answered at once: there is room, and the copies come.
    fn finds(&self, file: &str, hints: &Value) -> Value {
        let mut answer = Value::Null;
        Soon::until("the room", || {
            answer = self.asks_with(file, hints, Some(0.0)).unwrap();
            answer.get("needBytes").is_some()
        });
        answer
    }

    /// The refusal they come to, and the seconds that passed by the machine's clock.
    fn refuses(&self, file: &str, hints: &Value) -> (AppError, f64) {
        let began = self.rig.clock.monotonic();
        let mut refusal = None;
        Soon::until("the refusal", || {
            refusal = self.asks_with(file, hints, Some(0.0)).err();
            refusal.is_some()
        });
        (refusal.unwrap(), self.rig.clock.monotonic() - began)
    }

    /// What it hears at once.
    fn hears(&self, file: &str) -> Value {
        self.asks(file, Some(0.0)).unwrap()
    }

    fn stands_half_way(&self) {
        Soon::until("the old copy half compared", || self.hears(B)["checking"]["doneBytes"] == 1000);
    }

    /// Whether nobody reads the old copy any more within half a minute, sooner than a look nobody asks about ends.
    fn comparison_ends(&self) -> bool {
        let until = self.rig.clock.monotonic() + 30.0;
        Soon::comes(|| {
            if self.rig.clock.monotonic() < until {
                self.rig.clock.pass(1);
            }
            self.controller.abandoned() == [A]
        })
    }

    fn is_busy(&self) -> bool {
        !self.rig.work.arrivals.lock().unwrap().is_empty()
    }

    /// The files the shelf holds for the groups, by the assembly.
    fn held(&self) -> Value {
        self.rig.work.held_facts()["cells"].clone()
    }

    fn left(&self) -> Vec<&'static str> {
        [A, B, C].into_iter().filter(|file| self.work.join(file).exists()).collect()
    }

    /// Whether a start of another assembly would find room for the model `file`.
    fn fits(&self, file: &str) -> bool {
        let wanted = Wanted::default();
        self.rig.work_models.reserve(&[file.to_string()], &[(file.to_string(), 5000)].into(), file, &wanted).is_ok()
    }
}

/// No thread of a test goes on after it.
impl Drop for FullDisk {
    fn drop(&mut self) {
        self.rig.work.let_go("c1");
    }
}

#[test]
fn an_ask_is_answered_within_its_seconds_and_says_which_copy_is_compared() {
    let full = FullDisk::new("search-answer");
    full.stands_half_way();
    let (answer, seconds) = thread::scope(|scope| {
        let ask = scope.spawn(|| {
            let began = full.rig.clock.monotonic();
            (full.asks(B, Some(3.0)), full.rig.clock.monotonic() - began)
        });
        Soon::until("an answer", || {
            full.rig.clock.pass(1);
            full.hears(B);
            ask.is_finished()
        });
        ask.join().unwrap()
    });
    assert!(seconds >= 3.0, "answered after {seconds} s of the 3 it names");
    let checking = json!({"file": A, "shelf": "work", "doneBytes": 1000, "bytes": 5000});
    assert_eq!(answer.unwrap(), json!({"cellId": "c1", "checking": checking}));
    assert_eq!((full.held(), full.left()), (json!([]), vec![A]), "nothing is promised, and nothing went");
    assert_eq!(full.controller.sent(), [A], "nor did anything come");
}

#[test]
fn an_ask_hears_of_the_room_the_moment_it_is_found_and_the_copies_come() {
    let full = FullDisk::new("search-found");
    let answer = thread::scope(|scope| {
        let _held = full.controller.held();
        let ask = scope.spawn(|| full.asks(B, Some(3.0)));
        Soon::until("the comparison", || full.controller.sent() == [A]);
        full.controller.lets_all_go();
        // The clock stands: its seconds are never over.
        ask.join().unwrap()
    });
    assert_eq!(answer.unwrap(), json!({"cellId": "c1", "needBytes": 5000, "files": 1}));
    assert_eq!(full.held(), json!([{"cell": "c1", "files": [B]}]));
    Soon::until("the copies", || !full.is_busy());
    assert_eq!((full.left(), full.controller.sent()), (vec![B], vec![A.to_string(), B.to_string()]));
}

#[test]
fn a_room_found_between_two_asks_is_kept_for_the_next_and_nothing_comes_before_it() {
    let full = FullDisk::new("search-kept");
    full.stands_half_way();
    full.controller.holds(B, 1000);
    full.controller.lets_go(A);
    Soon::until("the old copy gone", || full.left().is_empty());
    full.rig.clock.pass(59);
    assert!(!full.fits(C), "the room is this assembly's");
    assert_eq!((full.held(), full.controller.sent()), (json!([]), vec![A.to_string()]), "nobody heard of it yet");
    Soon::until("the answer", || full.hears(B) == json!({"cellId": "c1", "needBytes": 5000, "files": 1}));
    full.rig.clock.pass(600);
    assert!(!full.fits(C), "taken, it is the group's for as long as the copies come");
    full.controller.lets_all_go();
    Soon::until("the copies", || !full.is_busy());
    assert_eq!((full.held(), full.left()), (json!([{"cell": "c1", "files": [B]}]), vec![B]));
}

#[test]
fn a_look_nobody_asks_about_ends_in_a_minute() {
    let full = FullDisk::new("search-left");
    full.stands_half_way();
    for _ in 0..3 {
        for seconds in [30, 29] {
            full.rig.clock.pass(seconds);
            // Long enough for a look that nobody asks about to end, and its comparison with it.
            thread::sleep(Wanted::LOOK * 10);
        }
        assert_eq!(full.hears(B)["checking"]["doneBytes"], 1000, "each ask is good for a minute more");
    }
    assert!(full.controller.abandoned().is_empty());
    full.rig.clock.pass(61);
    assert!(full.comparison_ends(), "nobody reads the old copy any more");
    Soon::until("the end of the look", || !full.is_busy());
    assert_eq!((full.held(), full.left()), (json!([]), vec![A]));
}

#[test]
fn a_room_nobody_asks_about_goes_back_in_a_minute() {
    let full = FullDisk::new("search-forgotten");
    full.stands_half_way();
    full.controller.lets_all_go();
    Soon::until("the old copy gone", || full.left().is_empty());
    full.rig.clock.pass(61);
    assert!(full.fits(C));
    Soon::until("the end of the search", || !full.is_busy());
    assert_eq!((full.held(), full.controller.sent()), (json!([]), vec![A.to_string()]));
    assert_eq!(full.hears(B), json!({"cellId": "c1", "checking": {}}), "an ask that comes later begins anew");
}

/// A start of another assembly asked for room meanwhile, and waits for a second old copy to be compared: it comes after the group.
#[test]
fn a_start_that_came_later_does_not_hold_up_the_copies() {
    let full = FullDisk::new("search-later");
    full.lies(NEW);
    full.rig.disks.gives_back(&full.work.join(NEW), 5000);
    full.controller.holds(NEW, 1000);
    full.stands_half_way();
    thread::scope(|scope| {
        let _held = full.controller.held();
        let start = scope.spawn(|| full.fits(C));
        full.controller.lets_go(A);
        Soon::until("the comparison for the start", || full.controller.sent() == [A, NEW]);
        // The two go on side by side once the first copy is read: the start may be at its second before the old copy went for the group.
        Soon::until("the room", || full.hears(B) == json!({"cellId": "c1", "needBytes": 5000, "files": 1}));
        Soon::until("the copies", || !full.is_busy());
        assert_eq!((full.left(), full.controller.sent()), (vec![B], [A, NEW, B].map(str::to_string).to_vec()));
        assert!(!start.is_finished(), "its own copy is compared still");
        full.controller.lets_all_go();
        assert!(start.join().unwrap());
    });
}

/// An earlier plan answers for the files of a later one only when it brings every one of them.
#[test]
fn a_start_that_shares_one_file_with_an_earlier_one_needs_room_for_its_others() {
    let full = FullDisk::new("search-shared");
    fs::remove_file(full.work.join(A)).unwrap();
    let models = &full.rig.work_models;
    let first = models.reserve(&[B.into()], &[(B.to_string(), 5000)].into(), B, &Wanted::default()).unwrap();
    let asks = |files: &[&str]| {
        let writes = files.iter().map(|file| ((*file).to_string(), 5000)).collect();
        models.reserve(&files.iter().map(|file| (*file).to_string()).collect::<Vec<_>>(), &writes, "it", &Wanted::default())
    };
    assert!(asks(&[B]).is_ok(), "it waits for the same copy");
    assert!(asks(&[B, C]).is_err());
    drop(first);
}

/// The look heard already that nobody asks, and has not said so yet: whoever took it up again would hear that it was stopped.
#[test]
fn an_ask_that_comes_as_the_minute_runs_out_begins_a_look_anew() {
    let full = FullDisk::new("search-late");
    full.stands_half_way();
    let mut book = full.rig.work.arrivals.lock().unwrap();
    full.rig.clock.pass(61);
    thread::sleep(Wanted::LOOK * 20);
    let asked = Asked { files: vec![B.into()], hints: Some(json!({ B: {"size": 5000} })) };
    full.rig.work.seek(&mut book, "c1", &asked, vec![B.into()]).unwrap();
    drop(book);
    full.stands_half_way();
    full.controller.lets_all_go();
    Soon::until("the room", || full.hears(B).get("needBytes").is_some());
    Soon::until("the copies", || !full.is_busy());
    assert_eq!(full.left(), [B]);
}

#[test]
fn what_is_read_of_another_copy_meanwhile_is_no_progress_of_this_one() {
    let full = FullDisk::new("search-progress");
    full.stands_half_way();
    full.lies(C);
    let asked = full.controller.heard();
    let other = || full.rig.work.hold_and_bring("c2", &[NEW.into()], Some(&json!({ NEW: {"size": 5000} })), Some(0.0));
    other().unwrap();
    // The old copy and the new one are asked about, and the first bytes of the new one are read.
    Soon::until("the look at the other copy", || full.controller.heard() == asked + 3);
    thread::sleep(Wanted::LOOK * 10);
    assert_eq!(full.hears(B)["checking"], json!({"file": A, "shelf": "work", "doneBytes": 1000, "bytes": 5000}));
    full.rig.work.let_go("c2");
}

#[test]
fn an_ask_for_other_files_takes_the_place_of_the_first() {
    let full = FullDisk::new("search-changed");
    full.stands_half_way();
    assert_eq!(full.hears(C)["checking"]["doneBytes"], 1000, "the settings of the assembly name another model now");
    thread::sleep(Wanted::LOOK * 10);
    assert!(full.is_busy(), "the first look ends, and this one goes on");
    full.controller.lets_all_go();
    Soon::until("the room", || full.hears(C).get("needBytes").is_some());
    Soon::until("the copies", || !full.is_busy());
    assert_eq!((full.held(), full.left()), (json!([{"cell": "c1", "files": [C]}]), vec![C]), "the first took no room of it");
    assert_eq!(full.controller.sent(), [A, C]);
}

#[test]
fn an_assembly_let_go_ends_the_look_for_it() {
    let full = FullDisk::new("search-let-go");
    full.stands_half_way();
    assert_eq!(full.rig.work.let_go("c1"), Some(false), "nothing was promised to it yet");
    assert!(!full.is_busy());
    assert!(full.comparison_ends());
    assert_eq!((full.held(), full.left()), (json!([]), vec![A]));
}

/// Not even every old copy together makes the room: it is said at once, and none is read for it.
#[test]
fn a_shelf_that_stays_full_says_so_once_with_its_figures_and_keeps_its_older_promise() {
    let full = FullDisk::new("search-refused");
    full.rig.work.hold("c1", &[C.into()]).unwrap();
    let asks = |within| full.rig.work.hold_and_bring("c1", &[B.into()], Some(&json!({ B: {"size": 40 * GIB} })), within);
    full.rig.disks.has(&full.work, Some(disk_at("/data", 21 * GIB)));
    let began = full.rig.clock.monotonic();
    for within in [Some(0.0), None] {
        let mut refusal = None;
        Soon::until("the refusal", || {
            refusal = asks(within).err();
            refusal.is_some()
        });
        let refusal = refusal.unwrap();
        assert_eq!(refusal.status, 409);
        assert!(refusal.message.starts_with("no room for the copies of c1: it takes 40.0 GiB"), "{refusal}");
        let said = refusal.said.unwrap();
        assert_eq!(said.key, "modelDiskNoRoom");
        let figures = [("free", "21.0"), ("missing", "39.0"), ("need", "40.0"), ("reserve", "20")];
        assert_eq!(said.params, figures.map(|(name, figure)| (name.to_string(), figure.to_string())).into());
        assert!(!full.is_busy(), "asked {within:?}: whoever asks again has the machine look again");
        assert_eq!((full.held(), full.left()), (json!([{"cell": "c1", "files": [C]}]), vec![A]));
    }
    assert!(full.controller.sent().is_empty(), "the old copy was read for nothing");
    assert_eq!(full.rig.clock.monotonic(), began, "every question was answered: there is nothing to rest for");
}

#[test]
fn the_files_a_start_brought_meanwhile_need_no_room() {
    let full = FullDisk::new("search-start");
    full.stands_half_way();
    full.lies(B);
    assert_eq!(full.hears(B), json!({"cellId": "c1", "needBytes": 0, "files": 1}));
    assert_eq!((full.held(), full.is_busy()), (json!([{"cell": "c1", "files": [B]}]), false));
    assert!(full.comparison_ends(), "no old copy need go for it");
}

/// It was taken out of its group while they came, and put into another: the same files go on coming, and they are held again.
#[test]
fn copies_on_their_way_are_taken_for_the_next_group_too() {
    let full = FullDisk::new("search-again");
    full.controller.holds(B, 1000);
    full.controller.lets_go(A);
    Soon::until("the room", || full.hears(B).get("needBytes").is_some());
    assert_eq!(full.rig.work.let_go("c1"), Some(true));
    assert_eq!(full.hears(B), json!({"cellId": "c1", "needBytes": 5000, "files": 1}));
    assert_eq!(full.held(), json!([{"cell": "c1", "files": [B]}]));
    full.controller.lets_all_go();
    Soon::until("the copies", || !full.is_busy());
    assert_eq!((full.left(), full.controller.sent()), (vec![B], vec![A.to_string(), B.to_string()]));
}

/// Were the new ones not to come, the assembly would go on with the old.
#[test]
fn the_files_an_assembly_read_before_stay_until_the_new_ones_came() {
    let full = FullDisk::new("search-replaced");
    full.lies(C);
    full.rig.disks.gives_back(&full.work.join(C), 5000);
    full.rig.work.hold("c1", &[C.into()]).unwrap();
    full.controller.holds(B, 1000);
    full.controller.lets_go(A);
    Soon::until("the room", || full.hears(B).get("needBytes").is_some());
    assert_eq!(full.held(), json!([{"cell": "c1", "files": [B]}]));
    assert!(!full.fits(NEW), "nothing goes for a start meanwhile");
    full.controller.lets_all_go();
    Soon::until("the copies", || !full.is_busy());
    assert_eq!(full.left(), [B, C]);
}

#[test]
fn two_asks_at_once_find_one_room() {
    let full = FullDisk::new("search-two");
    thread::scope(|scope| {
        let _held = full.controller.held();
        let asks: Vec<_> = (0..2).map(|_| scope.spawn(|| full.asks(B, Some(3.0)))).collect();
        full.stands_half_way();
        full.controller.lets_all_go();
        for ask in asks {
            assert!(ask.join().unwrap().is_ok());
        }
    });
    Soon::until("the copies", || !full.is_busy());
    assert_eq!((full.left(), full.controller.sent()), (vec![B], vec![A.to_string(), B.to_string()]), "each file was read once");
}

/// It asks once, and tells its person what it heard: three quarters of a minute, and the comparison goes on for the next press.
#[test]
fn a_controller_of_before_is_answered_as_it_was() {
    let full = FullDisk::new("search-before");
    let refusal = thread::scope(|scope| {
        let _held = full.controller.held();
        let ask = scope.spawn(|| full.asks(B, None));
        Soon::until("the comparison", || full.controller.sent() == [A]);
        full.rig.clock.pass(44);
        thread::sleep(Wanted::LOOK * 10);
        assert!(!ask.is_finished(), "its seconds are not over");
        full.rig.clock.pass(1);
        let refusal = ask.join().unwrap().unwrap_err();
        for _ in 0..20 {
            full.rig.clock.pass(10);
            thread::sleep(Wanted::LOOK);
        }
        assert!(full.controller.abandoned().is_empty(), "the comparison goes on without it");
        refusal
    });
    assert_eq!((refusal.message.as_str(), refusal.status), ("model comparison in progress, check again", 409));
    let mut answer = Value::Null;
    Soon::until("the room", || full.asks(B, None).map(|said| answer = said).is_ok());
    assert_eq!(answer, json!({"cellId": "c1", "needBytes": 5000, "files": 1}));
    Soon::until("the copies", || !full.is_busy());
    assert_eq!((full.left(), full.controller.sent()), (vec![B], vec![A.to_string(), B.to_string()]));
}

/// The controller went back to its older release while the machine looked for the room.
#[test]
fn an_ask_of_a_controller_of_before_takes_the_place_of_the_look() {
    let full = FullDisk::new("search-back");
    full.stands_half_way();
    let answer = thread::scope(|scope| {
        let _held = full.controller.held();
        let ask = scope.spawn(|| full.asks(B, None));
        let is_its = || matches!(full.rig.work.arrivals.lock().unwrap().get("c1"), Some(Arrival::Checking));
        Soon::until("its own look", is_its);
        full.controller.lets_all_go();
        ask.join().unwrap()
    });
    assert_eq!(answer.unwrap(), json!({"cellId": "c1", "needBytes": 5000, "files": 1}));
    Soon::until("the copies", || !full.is_busy());
    assert_eq!((full.left(), full.controller.sent()), (vec![B], vec![A.to_string(), B.to_string()]), "compared once");
}

#[test]
fn the_request_itself_names_the_seconds_and_a_word_taken_back_ends_the_look() {
    let folder = TestFolder::new("search-request");
    let controller = HeldController::of(&[(B, MODEL)]);
    controller.is_mute();
    let rig = TestCells::of(&folder, controller.address());
    rig.cells.work_keeper.set_work(&json!(folder.path.join("work").to_string_lossy()), &Value::Null).unwrap();
    let asks = |within: Value| {
        let asked = json!({"cellId": "c1", "cellKind": "command", "modelFiles": [B], "inPlace": {B: {"size": 5000}},
            "workFolder": true, "answerWithin": within});
        Cells::hold_shelf(&rig.cells, asked.as_object().unwrap().clone()).unwrap()
    };
    // The one that has it looked for hears of it no sooner than it lets go of the book.
    assert_eq!(asks(json!(0)), json!({"cellId": "c1", "checking": {}}));
    assert_eq!(rig.cells.let_shelf_go(&json!({"cellId": "c1"})).unwrap(), json!({"cellId": "c1", "held": false}));
    assert!(rig.cells.work_keeper.arrivals.lock().unwrap().is_empty());
    assert_eq!(asks(json!(0)), json!({"cellId": "c1", "checking": {}}), "it is looked for anew");
    assert_eq!(asks(json!(3)), json!({"cellId": "c1", "needBytes": 5000, "files": 1}));
    controller.lets_all_go();
    Soon::until("the copies", || rig.cells.work_keeper.arrivals.lock().unwrap().is_empty());
    // A controller of before names none: here is all it asks for.
    assert_eq!(asks(Value::Null), json!({"cellId": "c1", "needBytes": 0, "files": 1}));
}

/// The controller is restarted for a new release while the machine reads the old copy: that is no word on it, and none on the room.
#[test]
fn a_controller_restarted_amid_the_comparison_does_not_end_the_look() {
    let mut full = FullDisk::new("search-restart");
    full.stands_half_way();
    let again = HeldController::of(&[(A, MODEL), (B, MODEL)]);
    full.rig.config.set("controllerUrl", json!(again.address()));
    // The first one goes, and every connection to it breaks.
    full.controller = again;
    Soon::until("the room", || full.hears(B).get("needBytes").is_some());
    Soon::until("the copies", || !full.is_busy());
    assert_eq!((full.left(), full.controller.sent()), (vec![B], vec![A.to_string(), B.to_string()]), "compared anew");
}

/// Each file of this library breaks off at its third byte whenever it is read whole.
fn breaks_off(head: &str) -> Vec<u8> {
    let part = |status: &str, length: usize, body: &str| {
        format!("HTTP/1.1 {status}\r\nX-Caravan-Source: revision\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}")
    };
    let last = head.split("Range: bytes=0-").nth(1).and_then(|said| said.split("\r\n").next());
    let said = match last {
        Some("0") => part("206 Partial Content\r\nContent-Range: bytes 0-0/5000", 1, "x"),
        Some(_) => part("206 Partial Content\r\nContent-Range: bytes 0-1/5000", 2, "xx"),
        None => part("200 OK", 5000, "xx"),
    };
    said.into_bytes()
}

/// Whichever way a library leaves a question open, the look is taken anew, four times in all; and the refusal does not say that the shelf is full.
#[test]
fn a_library_that_does_not_answer_is_no_full_shelf() {
    let nobody = Refused::new();
    let (entry, breaks) = (StandIn::serving(|_| StandIn::answer("502 Bad Gateway", b"")), StandIn::serving(breaks_off));
    let ways = [
        ("nobody", format!("http://{}", nobody.address())),
        ("entry", entry.address().to_string()),
        ("breaks", breaks.address().to_string()),
    ];
    for (name, address) in ways {
        let full = FullDisk::new(&format!("search-{name}"));
        full.rig.config.set("controllerUrl", json!(address));
        let began = full.rig.clock.monotonic();
        let mut refusal = None;
        Soon::until("the refusal", || {
            refusal = full.asks(B, Some(0.0)).err();
            refusal.is_some()
        });
        let (refusal, seconds) = (refusal.unwrap(), full.rig.clock.monotonic() - began);
        assert_eq!((refusal.status, refusal.said.map(|said| said.key)), (409, Some("modelLibrarySilent")), "{name}");
        assert!((50.0..51.0).contains(&seconds), "{name}: it rests as a copy does between its tries, not {seconds} s");
        assert_eq!((full.held(), full.left(), full.is_busy()), (json!([]), vec![A], false), "{name}");
    }
}

// What has to come, and how much of it.

const A_FOLDER: fn() -> Value = || json!({ FOLDER: {"dir": true} });

/// The library's file grew between two asks: the room found for the smaller one is no answer about the larger.
#[test]
fn a_file_that_grew_between_two_asks_is_looked_for_anew() {
    for copies in [1, 2] {
        let full = FullDisk::new("search-grew");
        if copies == 2 {
            full.an_old_copy(C);
        }
        full.stands_half_way();
        full.controller.lets_go(A);
        Soon::until("the first old copy gone", || !full.left().contains(&A));
        // Nobody heard of that room yet.
        full.controller.has(B, LARGER);
        let grown = json!({ B: {"size": 10_000} });
        if copies == 1 {
            let refusal = full.refuses(B, &grown).0;
            assert!(refusal.message.contains("missing 5000 bytes"), "{refusal}");
            assert_eq!((full.held(), full.is_busy()), (json!([]), false));
        } else {
            assert_eq!(full.finds(B, &grown), json!({"cellId": "c1", "needBytes": 10_000, "files": 1}));
            Soon::until("the copies", || !full.is_busy());
            assert_eq!((full.left(), fs::read(full.work.join(B)).unwrap()), (vec![B], LARGER.to_vec()));
        }
    }
}

/// What is asked of the library before any room can be weighed, the make-up of a folder or the length of a file nobody named it of, is asked by the
/// look: an ask is answered in its seconds whatever the library does, and the question ends with the look.
#[test]
fn the_sizes_are_asked_for_by_the_look_and_not_by_the_ask() {
    for (file, hints) in [(B, json!({})), (FOLDER, A_FOLDER())] {
        for comes in [true, false] {
            let full = FullDisk::new("search-sizes");
            full.controller.is_mute();
            thread::scope(|scope| {
                let _held = full.controller.held();
                let ask = scope.spawn(|| full.asks_with(file, &hints, Some(0.0)));
                assert!(Soon::comes(|| ask.is_finished()), "{file}: its seconds are over, and it waits for the library");
                assert_eq!(ask.join().unwrap().unwrap(), json!({"cellId": "c1", "checking": {}}), "{file}");
                Soon::until("the question", || full.controller.heard() == 1);
                if comes {
                    full.controller.lets_all_go();
                    full.finds(file, &hints);
                    Soon::until("the copies", || !full.is_busy());
                    assert!(full.work.join(file).exists(), "{file}");
                } else {
                    assert_eq!(full.rig.work.let_go("c1"), Some(false));
                    Soon::until("the end of the question", || full.controller.abandoned().len() == 1);
                }
            });
        }
    }
}

/// A folder that is here whole is taken as a file that is: nothing comes. A library that answers with an error says nothing against it.
#[test]
fn a_folder_that_is_here_needs_no_room() {
    let full = FullDisk::new("search-folder");
    full.controller.lets_all_go();
    assert!(full.finds(FOLDER, &A_FOLDER())["needBytes"].as_u64() > Some(2000), "its file, and the mark of the folder");
    Soon::until("the copies", || !full.is_busy());
    let sent = full.controller.sent();
    let entry = StandIn::serving(|_| StandIn::answer("502 Bad Gateway", b""));
    for address in [full.controller.address(), entry.address()] {
        full.rig.work.let_go("c1");
        full.rig.config.set("controllerUrl", json!(address));
        assert_eq!(full.finds(FOLDER, &A_FOLDER()), json!({"cellId": "c1", "needBytes": 0, "files": 1}), "{address}");
        assert_eq!((full.held(), full.is_busy()), (json!([{"cell": "c1", "files": [FOLDER]}]), false));
    }
    assert_eq!(full.controller.sent(), sent, "nothing came again");
}

/// One of the files is here, and the library is slow to say what the other holds: whoever needs room meanwhile does not get it for the one that is here.
#[test]
fn what_is_here_of_the_files_stays_while_the_library_is_asked_about_the_rest() {
    let full = FullDisk::new("search-here-stays");
    let _held = full.controller.held();
    full.controller.lets_go(A);
    full.controller.is_silent(FOLDER);
    let files = [A.to_string(), FOLDER.to_string()];
    let answer = full.rig.work.hold_and_bring("c1", &files, Some(&A_FOLDER()), Some(0.0)).unwrap();
    assert_eq!(answer, json!({"cellId": "c1", "checking": {}}));
    Soon::until("the question", || full.controller.heard() == 1);
    assert!(!full.fits(C), "a start of another assembly");
    assert_eq!(full.left(), [A]);
}

/// Nobody says what has to come: that is a silent library too. A refusal of its own would begin a new look with every ask.
#[test]
fn a_library_that_does_not_say_what_has_to_come_is_a_silent_one() {
    let nobody = Refused::new();
    let answers = |status: &'static str, body: &'static [u8]| StandIn::serving(move |_| StandIn::answer(status, body));
    // Held to the end of the test: a server that is let go gives its port back, and the next test's server takes it.
    let (entry, token) = (answers("502 Bad Gateway", b""), answers("401 Unauthorized", b"{}"));
    let (nonsense, unlisted) = (answers("200 OK", b"<html>"), answers("200 OK", b"{}"));
    let ways = [
        ("nobody", format!("http://{}", nobody.address())),
        ("entry", entry.address().to_string()),
        // It does not know the machine by its token: no word on the file.
        ("token", token.address().to_string()),
        ("nonsense", nonsense.address().to_string()),
        ("no listing", unlisted.address().to_string()),
    ];
    for (name, address) in ways {
        for (file, hints) in [(FOLDER, A_FOLDER()), (B, json!({}))] {
            if file == B && ["nonsense", "no listing"].contains(&name) {
                continue;
            }
            let full = FullDisk::new("search-unsaid");
            full.rig.config.set("controllerUrl", json!(address));
            let (refusal, seconds) = full.refuses(file, &hints);
            let key = refusal.said.as_ref().map(|said| said.key);
            assert_eq!((refusal.status, key), (409, Some("modelLibrarySilent")), "{name}, {file}: {refusal}");
            assert!((50.0..51.0).contains(&seconds), "{name}, {file}: {seconds} s");
            assert_eq!((full.held(), full.left(), full.is_busy()), (json!([]), vec![A], false), "{name}, {file}");
        }
    }
}

/// The settings of the assembly name another model while the copy of the former one comes. Nobody ends that copy: the assembly waits for it, and the
/// room of the new one is looked for then.
#[test]
fn an_ask_for_other_files_waits_for_the_former_ones_to_come() {
    // Another model, and the same one, which grew in the library meanwhile.
    for (file, size) in [(C, 5000), (B, 10_000)] {
        let full = FullDisk::new("search-coming");
        full.controller.holds(B, 1000);
        full.controller.lets_go(A);
        full.finds(B, &json!({ B: {"size": 5000} }));
        Soon::until("the copy under way", || full.controller.sent().contains(&B.to_string()));
        full.controller.has(B, LARGER);
        for within in [0.0, 3.0] {
            let answer = full.asks_of(file, size, Some(within)).unwrap();
            assert_eq!(answer, json!({"cellId": "c1", "checking": {"coming": true}}), "{file}");
        }
        assert_eq!(full.held(), json!([{"cell": "c1", "files": [B]}]), "{file}: what was promised stands until then");
        let before = full.asks_of(C, 5000, None).unwrap_err();
        assert_eq!(before.status, 409);
        assert!(before.message.starts_with("the copies of c1 are already coming"), "a controller of before: {before}");
        full.rig.disks.has(&full.work, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 10_000)));
        full.controller.lets_all_go();
        assert_eq!(full.finds(file, &json!({ file: {"size": size} })), json!({"cellId": "c1", "needBytes": size, "files": 1}));
        Soon::until("the copies", || !full.is_busy());
        assert_eq!(fs::metadata(full.work.join(file)).unwrap().len(), size);
        assert_eq!(full.held(), json!([{"cell": "c1", "files": [file]}]));
    }
}

/// The others are here already: there is nothing to wait for. The former ones go on coming, held for nobody.
#[test]
fn an_ask_for_other_files_that_are_here_does_not_wait() {
    let full = FullDisk::new("search-coming-here");
    full.controller.holds(B, 1000);
    full.controller.lets_go(A);
    full.finds(B, &json!({ B: {"size": 5000} }));
    full.lies(C);
    assert_eq!(full.asks(C, Some(0.0)).unwrap(), json!({"cellId": "c1", "needBytes": 0, "files": 1}));
    full.controller.lets_all_go();
    Soon::until("the former copies", || !full.is_busy());
    assert_eq!((full.held(), full.left()), (json!([{"cell": "c1", "files": [C]}]), vec![B, C]));
}

// The refusals a person meets.

/// Each has a key, so that a page says it in the reader's language, and names the file it is about: by its name in the library, or by its place here
/// where somebody has to look at it. It is said at once: nothing of it passes by itself.
#[test]
fn a_refusal_of_the_look_names_itself_and_its_file() {
    let inside = format!("{B}/mine.bin");
    const GONE: &str = "org/gone";
    let folder = |name: &str| json!({ name: {"dir": true} });
    let refused = |status: &'static str| Some(StandIn::serving(move |_| StandIn::answer(status, b"{}")));
    // The file or the folder, what lies in its place, the library where it is another, and what the refusal says.
    let cases = [
        (GONE, json!({}), None, None, "modelFileNotInLibrary", "size unknown for org/gone"),
        (GONE, folder(GONE), None, None, "modelFileNotInLibrary", "does not list the model folder org/gone: HTTP 404"),
        (FOLDER, folder(FOLDER), None, refused("413 Content Too Large"), "modelFolderNotListed", "org/whole: HTTP 413"),
        (FOLDER, folder(FOLDER), None, refused("409 Conflict"), "modelFolderNotListed", "org/whole: HTTP 409"),
        (FOLDER, folder(FOLDER), None, refused("403 Forbidden"), "modelFolderNotListed", "org/whole: HTTP 403"),
        (B, json!({ B: {"size": 5000} }), Some(B), None, "modelFileNotOurs", "b-Q4.gguf is there and was not downloaded"),
        (FOLDER, folder(FOLDER), Some("org/whole/mine.bin"), None, "modelFileNotOurs", "org/whole is there and was not"),
        (B, json!({ B: {"size": 5000} }), Some(inside.as_str()), None, "modelFileAndFolder", "b-Q4.gguf: a file and a folder"),
        (FOLDER, folder(FOLDER), Some(FOLDER), None, "modelFileAndFolder", "org/whole: a file and a folder"),
    ];
    for (file, hints, lies, library, key, words) in cases {
        let full = FullDisk::new("search-said");
        full.controller.lets_all_go();
        if let Some(there) = lies {
            fs::create_dir_all(full.work.join(there).parent().unwrap()).unwrap();
            fs::write(full.work.join(there), b"by hand").unwrap();
        }
        if let Some(library) = &library {
            full.rig.config.set("controllerUrl", json!(library.address()));
        }
        let (refusal, seconds) = full.refuses(file, &hints);
        assert!(refusal.message.contains(words), "{key}: {refusal}");
        let said = refusal.said.unwrap();
        assert_eq!((refusal.status, said.key, seconds), (409, key, 0.0), "{words}");
        let named = if lies.is_some() { full.work.join(file).display().to_string() } else { file.to_string() };
        assert_eq!(said.params, [("file".to_string(), named)].into(), "{words}");
        assert_eq!((full.held(), full.left().contains(&A), full.is_busy()), (json!([]), true, false), "{words}");
    }
}

/// A controller of before, and a start, hear them as they always did.
#[test]
fn a_controller_of_before_hears_the_refusals_it_knows() {
    let full = FullDisk::new("search-said-before");
    let gone = full.asks_with("org/gone", &json!({ "org/gone": {"dir": true} }), None).unwrap_err();
    assert_eq!((gone.status, gone.message.as_str()), (502, "the controller does not list the model folder org/gone: HTTP 404"));
    let unknown = full.asks_with("org/gone", &json!({}), None).unwrap_err();
    assert_eq!((unknown.status, unknown.message.as_str()), (409, "model download failed: size unknown for org/gone"));
    assert!(unknown.said.is_none(), "it cannot tell a library without the file from one that does not answer");
}

/// The folder of the models is being moved to another disk: nothing is looked for until that is over.
#[test]
fn a_folder_on_the_move_is_a_refusal_with_a_key() {
    let full = FullDisk::new("search-moving");
    let (over, is_over) = std::sync::mpsc::channel::<()>();
    let elsewhere = full.rig.folder.path.join("elsewhere");
    let files = FileMove { from: full.work.clone(), to: elsewhere.clone(), names: Vec::new() };
    let until_it_is_over = Box::new(move || {
        assert!(is_over.recv().is_err());
        Ok(())
    });
    full.rig.work_models.start_move(files, until_it_is_over).unwrap();
    let refusal = full.asks(B, Some(0.0)).unwrap_err();
    drop(over);
    let words = format!("the SSD cache is moving to {}: try again when it is done", elsewhere.display());
    assert_eq!((refusal.status, refusal.message), (409, words));
    assert_eq!(refusal.said.map(|said| (said.key, said.params)), Some(("modelFolderMoving", [].into())));
    Soon::until("the end of the move", || !full.rig.work_models.relocation.is_moving());
    full.controller.lets_all_go();
    full.finds(B, &json!({ B: {"size": 5000} }));
}

// The room, and a library that says nothing.

/// A model larger than the whole disk can give is refused at once, with its figures: no old copy the library says nothing about would save it.
#[test]
fn a_model_too_large_for_the_disk_is_refused_at_once_whatever_the_library_does() {
    let nobody = Refused::new();
    let (entry, breaks) = (StandIn::serving(|_| StandIn::answer("502 Bad Gateway", b"")), StandIn::serving(breaks_off));
    let ways = [
        ("nobody", format!("http://{}", nobody.address())),
        ("entry", entry.address().to_string()),
        ("breaks", breaks.address().to_string()),
    ];
    for (name, address) in ways {
        // The old copies give 5000 bytes each. One byte more than all of them, and there is nothing to wait for.
        for (copies, size) in [(1, 5000), (1, 5001), (2, 10_000), (2, 10_001)] {
            let full = FullDisk::new("search-large");
            if copies == 2 {
                full.an_old_copy(C);
            }
            full.rig.config.set("controllerUrl", json!(address));
            let (refusal, seconds) = full.refuses(B, &json!({ B: {"size": size} }));
            let key = refusal.said.as_ref().map(|said| said.key);
            let named = format!("{name}, {copies} old copies, {size} bytes, after {seconds} s: {refusal}");
            if size % 5000 == 0 {
                assert_eq!((refusal.status, key), (409, Some("modelLibrarySilent")), "{named}");
                assert!((50.0..51.0).contains(&seconds), "{named}");
            } else {
                assert_eq!((refusal.status, key, seconds), (409, Some("modelDiskNoRoom"), 0.0), "{named}");
                assert!(refusal.message.contains("missing 1 bytes"), "{named}");
            }
            assert_eq!(full.left().len(), copies, "{named}");
        }
    }
}

/// Another look ended with its question open while this one went on: that is no word on the copies this one asked about.
#[test]
fn a_question_another_look_left_open_is_none_of_this_one() {
    const FIRST: &str = "org/0/q4/0-Q4.gguf";
    let full = FullDisk::new("search-other-look");
    // Each begins as the library's file does and ends as another, which the library lets nobody delete.
    let lies = |file: &str| {
        full.lies(file);
        fs::write(full.work.join(file), [&MODEL[1..], b"y"].concat()).unwrap();
    };
    lies(A);
    full.stands_half_way();
    lies(FIRST);
    full.controller.has(FIRST, MODEL);
    let asked = full.controller.heard();
    let this = || full.rig.work.hold_and_bring("c2", &[NEW.into()], Some(&json!({ NEW: {"size": 5000} })), Some(0.0));
    this().unwrap();
    // One is asked about and begun, and the other is asked about: what its first bytes say is known.
    Soon::until("this look", || full.controller.heard() == asked + 3);
    full.rig.work.let_go("c1");
    assert!(full.comparison_ends(), "nobody asks about the first one any more");
    let began = full.rig.clock.monotonic();
    full.controller.lets_all_go();
    let mut refusal = None;
    Soon::until("the refusal", || {
        refusal = this().err();
        refusal.is_some()
    });
    let refusal = refusal.unwrap();
    assert_eq!(refusal.said.as_ref().map(|said| said.key), Some("modelDiskNoRoom"), "{refusal}");
    assert!(refusal.message.contains("missing 5000 bytes"), "{refusal}");
    assert_eq!(full.rig.clock.monotonic(), began, "it rests for no question of its own");
}

/// The library fell silent, or answered with an error, just as an old copy was about to go: it is asked again after a rest.
#[test]
fn a_library_silent_at_the_last_question_is_asked_again() {
    for (name, broken) in [("silence", Vec::new()), ("error", StandIn::answer("502 Bad Gateway", b""))] {
        let asked = AtomicUsize::new(0);
        let library = StandIn::serving(move |head| {
            // The first question about the old copy is answered, and the second one, the last before it goes, is not.
            let is_about_it = head.contains("Range: bytes=0-0\r\n") && head.contains(A);
            if is_about_it && asked.fetch_add(1, Ordering::SeqCst) == 1 { broken.clone() } else { serves(head) }
        });
        let full = FullDisk::new("search-last");
        full.rig.config.set("controllerUrl", json!(library.address()));
        let began = full.rig.clock.monotonic();
        full.finds(B, &json!({ B: {"size": 5000} }));
        assert_eq!(full.rig.clock.monotonic() - began, 5.0, "{name}: one rest");
        Soon::until("the copies", || !full.is_busy());
        assert_eq!(full.left(), [B], "{name}");
    }
}

/// Just as one of the two old copies that are to go is asked about for the last time, a start takes the other. There is a third one, which the library
/// had not spoken of: it is asked about again, and makes the room.
#[test]
fn a_copy_a_start_takes_at_the_last_moment_leaves_the_question_of_another_open() {
    const THIRD: &str = "org/z/q4/z-Q4.gguf";
    let full = FullDisk::new("search-taken");
    full.an_old_copy(C);
    full.an_old_copy(THIRD);
    full.has_room_for(-5000);
    let (models, start) = (Arc::clone(&full.rig.work_models), Arc::new(Mutex::new(None)));
    let (taken, first, third) = (Arc::clone(&start), AtomicUsize::new(0), AtomicUsize::new(0));
    let library = StandIn::serving(move |head| {
        let asks_about = |file: &str| head.contains("Range: bytes=0-0\r\n") && head.contains(file);
        if asks_about(A) && first.fetch_add(1, Ordering::SeqCst) == 1 {
            *taken.lock().unwrap() = models.reserve(&[C.to_string()], &BTreeMap::new(), "a start", &Wanted::default()).ok();
        }
        let is_unsaid = asks_about(THIRD) && third.fetch_add(1, Ordering::SeqCst) == 0;
        if is_unsaid { StandIn::answer("502 Bad Gateway", b"") } else { serves(head) }
    });
    full.rig.config.set("controllerUrl", json!(library.address()));
    let began = full.rig.clock.monotonic();
    full.finds(B, &json!({ B: {"size": 5000} }));
    assert_eq!(full.rig.clock.monotonic() - began, 5.0, "one rest");
    assert!(start.lock().unwrap().is_some(), "the start has its file");
    Soon::until("the copies", || !full.is_busy());
    assert_eq!((full.left(), full.work.join(THIRD).exists()), (vec![B, C], false));
}

/// Of a copy that is a folder nobody asks further than the first file that keeps it. Where the library failed to answer about that one, the folder is
/// asked about again, for all of its files; where the answer is no help, the folder stays, and nobody waits for a word on the others.
#[test]
fn a_folder_is_as_open_as_the_file_that_keeps_it() {
    let listing =
        json!({"files": [{"path": "a.bin", "size": 5000}, {"path": "b.bin", "size": 5000}], "links": [], "size": 10_000})
            .to_string();
    let answers = move |head: &str| {
        if head.contains("/api/models/folder") { StandIn::answer("200 OK", listing.as_bytes()) } else { serves(head) }
    };
    let whole = StandIn::serving(answers.clone());
    for (status, is_open) in [("502 Bad Gateway", true), ("404 Not Found", false)] {
        let full = FullDisk::new("search-open-folder");
        full.brings(FOLDER, &A_FOLDER(), whole.address());
        full.rig.disks.gives_back(&full.work.join(FOLDER), 10_000);
        full.has_room_for(-5000);
        let (answers, asked) = (answers.clone(), AtomicUsize::new(0));
        let library = StandIn::serving(move |head| {
            let is_first = head.contains("a.bin") && asked.fetch_add(1, Ordering::SeqCst) == 0;
            if is_first { StandIn::answer(status, b"") } else { answers(head) }
        });
        full.rig.config.set("controllerUrl", json!(library.address()));
        let began = full.rig.clock.monotonic();
        let key = if is_open {
            full.finds(B, &json!({ B: {"size": 5000} }));
            None
        } else {
            full.refuses(B, &json!({ B: {"size": 5000} })).0.said.map(|said| said.key)
        };
        let rested = full.rig.clock.monotonic() - began;
        assert_eq!((key, rested), if is_open { (None, 5.0) } else { (Some("modelDiskNoRoom"), 0.0) }, "{status}");
        assert_eq!(full.work.join(FOLDER).exists(), !is_open, "{status}");
    }
}

/// Somebody wrote into an old copy: it stays, whatever the library would say of it. So a silent one is not waited for on its account.
#[test]
fn a_copy_somebody_wrote_into_is_no_question_to_a_silent_library() {
    let full = FullDisk::new("search-theirs");
    let library = StandIn::serving(serves);
    full.brings(C, &json!({ C: {"size": 5000} }), library.address());
    fs::write(full.work.join(C), [b'y'; 5000]).unwrap();
    // The other old copy gives half of what is needed.
    full.has_room_for(-5000);
    let nobody = Refused::new();
    full.rig.config.set("controllerUrl", json!(format!("http://{}", nobody.address())));
    let (refusal, rested) = full.refuses(B, &json!({ B: {"size": 5000} }));
    assert_eq!((refusal.said.map(|said| said.key), rested), (Some("modelDiskNoRoom"), 0.0));
    assert_eq!(full.left(), [A, C]);
}

/// Each file of this library is `MODEL`.
fn serves(head: &str) -> Vec<u8> {
    let last = head.split("Range: bytes=0-").nth(1).and_then(|said| said.split("\r\n").next()?.parse::<usize>().ok());
    let (status, body) = match last {
        Some(last) => (format!("206 Partial Content\r\nContent-Range: bytes 0-{last}/5000"), &MODEL[..=last]),
        None => ("200 OK".to_string(), MODEL),
    };
    StandIn::answer(&format!("{status}\r\nX-Caravan-Source: revision"), body)
}
