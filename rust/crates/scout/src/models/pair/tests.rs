//! Which copies go when room is needed, by what the library says of each (issue #763). The one thing here that can cost the owner a model is a copy
//! let go that no library has: every "nobody can tell" is a case of its own, and each has the same copy beside it, let go once it was told.

use super::{A, B, C, FOLDER, NEW, Rig, S1, disk_at, work_of};
use crate::errors::AppError;
use crate::models::files::OneSpaceJson;
use crate::models::member::Goes;
use crate::models::recovery::Candidate;
use crate::models::reservations::Plan;
use crate::models::{CacheKeeper, Caller, Fetch, ModelFetcher, Resolved, Wanted};
use crate::tests::{HandClock, Soon, StandIn, pieces_of};
use os::clock::Clock;
use rules::Unpaired;
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[path = "../last_copy/place/tests.rs"]
mod last_copy_place_tests;
#[path = "../last_copy/tests.rs"]
mod last_copy_tests;
#[path = "../last_copy/ways/tests.rs"]
mod last_copy_ways_tests;
#[path = "../leaving/tests.rs"]
mod leaving_tests;
#[path = "../library_folder/tests.rs"]
mod library_folder_tests;
#[path = "../own_copy/tests.rs"]
mod own_copy_tests;
#[path = "../parts/tests.rs"]
mod parts_tests;

const FIRST: &str = "goes-first";

/// A file of the library: its bytes, its mark, and the word on a copy of other bytes. A controller of before says no word at all.
#[derive(Clone, Default)]
struct File {
    bytes: Vec<u8>,
    mark: String,
    word: Option<&'static str>,
    /// Whether the controller says that it lies there as it is for good, though it has no header to prove itself whole by.
    settled: bool,
    /// Whether it was written there a moment ago.
    written: bool,
    /// Whether a piece of it does not read.
    unread: bool,
}

type During = Box<dyn FnOnce(&mut Said) + Send>;

/// What the controller says, to be changed as a test goes.
#[derive(Default)]
struct Said {
    files: BTreeMap<String, File>,
    /// The word on a copy no library has a file for, and the assemblies it stays for.
    lost: BTreeMap<String, (&'static str, Vec<&'static str>)>,
    /// What comes back in place of every answer.
    instead: Option<Vec<u8>>,
    /// What comes back in place of a file's bytes: for a part of it, or for the whole.
    read_as: Option<(bool, Vec<u8>)>,
    /// Done before the question of a copy with this number is answered.
    during: BTreeMap<usize, During>,
    /// Done once that answer is made, and before anybody hears it.
    on_its_way: BTreeMap<usize, During>,
    questions: usize,
    /// The folders it lists, each as it says them.
    listings: BTreeMap<String, Value>,
    /// The paths it answers with an error of its own.
    broken: BTreeSet<String>,
    /// How many seconds of this clock each answer takes it.
    slow: Option<(Arc<HandClock>, u64)>,
}

/// The controller with its library.
struct Library {
    said: Arc<Mutex<Said>>,
    controller: StandIn,
}

impl Library {
    fn new() -> Self {
        let said = Arc::new(Mutex::new(Said::default()));
        let answers = Arc::clone(&said);
        let controller = StandIn::serving(move |head| Self::answer(&mut answers.lock().unwrap(), head));
        Self { said, controller }
    }

    fn answer(said: &mut Said, head: &str) -> Vec<u8> {
        let query = head.split_whitespace().nth(1).and_then(|target| target.split_once("path=")).map_or("", |(_, query)| query);
        if let Some((clock, seconds)) = &said.slow {
            clock.pass(*seconds);
        }
        if head.starts_with("GET /api/models/folder?") && said.instead.is_none() {
            return match said.listings.get(query) {
                Some(listing) => StandIn::answer("200 OK", listing.to_string().as_bytes()),
                None => StandIn::answer("404 Not Found", b""),
            };
        }
        let asked = query.strip_suffix("&pairOnly=1").unwrap_or(query);
        let (path, copy) = asked.split_once("&copyBytes=").map_or((asked, None), |(path, bytes)| (path, Some(bytes)));
        if copy.is_none() {
            return Self::says(said, head, path, copy);
        }
        said.questions += 1;
        let number = said.questions;
        if let Some(act) = said.during.remove(&number) {
            act(said);
        }
        let answer = Self::says(said, head, path, copy);
        if let Some(act) = said.on_its_way.remove(&number) {
            act(said);
        }
        answer
    }

    fn says(said: &Said, head: &str, path: &str, copy: Option<&str>) -> Vec<u8> {
        if let Some(instead) = &said.instead {
            return instead.clone();
        }
        if let Some((_, answer)) = said.read_as.as_ref().filter(|(part, _)| copy.is_none() && *part == head.contains("Range:")) {
            return answer.clone();
        }
        if said.broken.contains(path) {
            return StandIn::answer("500 Internal Server Error", b"");
        }
        let Some(file) = said.files.get(path) else {
            return match (copy, said.lost.get(path)) {
                (Some(_), Some((word, by))) => {
                    let body = json!({"ok": false, "error": "no library has it", "unpaired": word, "neededBy": by});
                    StandIn::answer("404 Not Found", body.to_string().as_bytes())
                }
                _ => StandIn::answer("404 Not Found", b""),
            };
        };
        let mut said = String::new();
        if let Some((copy, word)) = copy.zip(file.word) {
            let mut says = |field: &str, word: &str| said.push_str(&format!("{field}: {word}\r\n"));
            says("X-Caravan-Unpaired", word);
            says("X-Caravan-At-Rest", if file.written { "no" } else { "yes" });
            if file.settled {
                says("X-Caravan-Settled", "yes");
            }
            if copy == file.bytes.len().to_string() && !file.written && !file.unread {
                says("X-Caravan-Pieces", &pieces_of(&file.bytes));
            }
        }
        let range = head.split("Range: bytes=").nth(1).and_then(|said| said.split("\r\n").next()?.split_once('-'));
        let all = file.bytes.len();
        if all == 0 && range.is_some() {
            return StandIn::answer("416 Range Not Satisfiable\r\nContent-Range: bytes */0", b"");
        }
        let (status, from, end) = match range {
            Some((from, to)) => {
                let (from, to) = (from.parse::<usize>().unwrap(), to.parse::<usize>().unwrap_or(all).min(all - 1));
                (format!("206 Partial Content\r\nContent-Range: bytes {from}-{to}/{all}"), from, to + 1)
            }
            None => ("200 OK".to_string(), 0, all),
        };
        let mut out = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nX-Caravan-Source: {}\r\n{said}Connection: close\r\n\r\n",
            end - from,
            file.mark
        )
        .into_bytes();
        out.extend_from_slice(&file.bytes[from..end]);
        out
    }

    fn change<T>(&self, change: impl FnOnce(&mut Said) -> T) -> T {
        change(&mut self.said.lock().unwrap())
    }

    /// It has the file `path` of these bytes, under this mark; a copy of other bytes may go.
    fn has(&self, path: &str, bytes: &[u8], mark: &str) {
        let file = File { bytes: bytes.to_vec(), mark: mark.to_string(), word: Some(FIRST), ..File::default() };
        self.change(|said| said.files.insert(path.to_string(), file));
    }

    /// No library has the file `path`, and this is the word on a copy of it.
    fn lost(&self, path: &str, word: &'static str, by: &[&'static str]) {
        self.change(|said| {
            said.files.remove(path);
            said.lost.insert(path.to_string(), (word, by.to_vec()));
        });
    }

    /// Before it answers the question of a copy with this number, counted from here.
    fn before(&self, number: usize, act: impl FnOnce(&mut Said) + Send + 'static) {
        self.change(|said| said.during.insert(said.questions + number, Box::new(act)));
    }

    /// Once it answered the question of a copy with this number, counted from here, and before anybody hears the answer.
    fn after(&self, number: usize, act: impl FnOnce(&mut Said) + Send + 'static) {
        self.change(|said| said.on_its_way.insert(said.questions + number, Box::new(act)));
    }

    /// The questions of a copy so far.
    fn questions(&self) -> usize {
        self.change(|said| said.questions)
    }

    /// How long each copy asked about was said to be.
    fn copies(&self) -> BTreeMap<String, String> {
        let said = |head: String| {
            let (path, bytes) = head.split_whitespace().nth(1)?.split_once("path=")?.1.split_once("&copyBytes=")?;
            Some((path.to_string(), bytes.split('&').next()?.to_string()))
        };
        self.controller.asked().into_iter().filter_map(said).collect()
    }

    /// How often a file was read to its end.
    fn read_whole(&self) -> usize {
        self.controller.asked().iter().filter(|head| !head.contains("Range:")).count()
    }
}

/// A question the library hangs on.
struct Hang {
    over: std::sync::mpsc::Sender<()>,
    /// Whether the hang was over by the test's word, and not by its own end.
    left: Arc<Mutex<Option<bool>>>,
    said: Arc<Mutex<Said>>,
}

impl Hang {
    /// Whoever asked had gone by now, with no answer.
    fn was_left(self) {
        self.over.send(()).unwrap();
        let _answered = self.said.lock().unwrap();
        assert_eq!(*self.left.lock().unwrap(), Some(true), "the answer was waited for");
    }
}

/// A machine whose fast disk has nothing to spare: what goes gives its room back.
struct Machine {
    rig: Rig,
    library: Library,
}

impl Machine {
    fn new(name: &str) -> Self {
        let library = Library::new();
        let rig = Rig::new(&format!("pair-{name}")).with_controller(&library.controller);
        rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
        Self { rig, library }
    }

    /// A copy of this scout's, which ran at `last`, by this many seconds of the clock; never, for none.
    fn copy(&self, rel: &str, bytes: &[u8], last: Option<u64>) -> PathBuf {
        let path = self.rig.ours(rel, bytes);
        self.rig.disks.gives_back(&path, bytes.len() as u64);
        if let Some(last) = last {
            let entry = json!({"cell": format!("ran-{last}"), "files": [rel], "ok": true, "at": last, "lastRun": last});
            self.rig.state.change(|doc| {
                let log = doc.entry("modelUse".to_string()).or_insert_with(|| json!([]));
                log.as_array_mut().unwrap().push(entry);
            });
        }
        path
    }

    /// The same, came by a download of the library's file: its mark is written down.
    fn brought(&self, rel: &str, bytes: &[u8], mark: &str, last: Option<u64>) -> PathBuf {
        let path = self.copy(rel, bytes, last);
        self.library.has(rel, bytes, mark);
        self.marked(&path, mark);
        path
    }

    /// The file is known to be the library's under this mark.
    fn marked(&self, path: &Path, mark: &str) {
        self.rig.models.remember_source(path, ModelFetcher::identity(path).map(|local| (mark.to_string(), local)));
    }

    /// The same machine with its scout started again: it knows what it wrote down, and the disk is as full as before.
    fn restarted(self) -> Self {
        let Self { rig: Rig { folder, .. }, library } = self;
        let rig = Rig::from_folder(folder, || false, Arc::new(|_, _| {})).with_controller(&library.controller);
        rig.disks.has(&rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
        rig.models.downloaded.paths().iter().for_each(|path| rig.disks.gives_back(path, ModelFetcher::size_of(path)));
        Self { rig, library }
    }

    /// A machine with one copy that is a folder of two files, as the library has it.
    fn with_folder(name: &str) -> Self {
        Self::with_folder_of(name, &[("config.json", b"conf"), ("weights.bin", b"data")])
    }

    /// The same of these files.
    fn with_folder_of(name: &str, files: &[(&str, &[u8])]) -> Self {
        let machine = Self::new(name);
        for (rel, bytes) in files {
            machine.library.has(&format!("{FOLDER}/{rel}"), bytes, "one");
            machine.rig.put(&format!("{FOLDER}/{rel}"), bytes);
        }
        let listed: Vec<Value> = files.iter().map(|(rel, bytes)| json!({"path": rel, "size": bytes.len()})).collect();
        let size: usize = files.iter().map(|(_, bytes)| bytes.len()).sum();
        let listing = json!({"path": FOLDER, "files": listed, "links": [], "size": size});
        machine.rig.put(&format!("{FOLDER}/{}", ModelFetcher::FOLDER_MARK), OneSpaceJson::text(&listing).unwrap().as_bytes());
        let folder = machine.rig.cache.join(FOLDER);
        machine.rig.models.downloaded.add(&folder);
        machine.rig.disks.gives_back(&folder, size as u64);
        machine
    }

    /// Room for a file of `bytes` that is not here.
    fn needs(&self, bytes: u64) -> Result<(), String> {
        self.rig.keeper.make_room(bytes, NEW, &|| self.rig.models.disk_free())
    }

    /// The estimate of the same.
    fn estimate(&self, bytes: u64) -> Value {
        self.asks(bytes).unwrap()
    }

    /// The words it is refused with.
    fn refusal(&self, bytes: u64) -> String {
        self.asks(bytes).unwrap_err().to_string()
    }

    fn asks(&self, bytes: u64) -> Result<Value, AppError> {
        let asked = json!({"shelf": "cache", "path": "/data", "files": [NEW], "needBytes": bytes});
        self.rig.keeper.preview(&self.rig.work, asked.as_object().unwrap())
    }

    /// The library hangs on the question with this number: 50 seconds go by, and no answer comes until the hang is over.
    fn hangs_at(&self, number: usize) -> Hang {
        let (over, waits) = std::sync::mpsc::channel();
        let left = Arc::new(Mutex::new(None));
        let (clock, noted) = (Arc::clone(&self.rig.clock), Arc::clone(&left));
        self.library.before(number, move |_| {
            clock.pass(50);
            *noted.lock().unwrap() = Some(waits.recv_timeout(Duration::from_secs(20)).is_ok());
        });
        Hang { over, left, said: Arc::clone(&self.library.said) }
    }

    /// The files an estimate would take, each with why.
    fn goes(&self, bytes: u64) -> Vec<(String, Value)> {
        let rows = self.estimate(bytes)["candidates"].as_array().unwrap().clone();
        rows.iter().map(|row| (row["file"].as_str().unwrap().to_string(), row["why"].clone())).collect()
    }

    /// Nothing may go for a file of 4 bytes, and nothing goes.
    fn stays(&self, rel: &str, why: &str) {
        let told = self.needs(4);
        assert!(self.rig.cache.join(rel).exists(), "{rel} went: {why}");
        assert!(told.is_err(), "{why}: {told:?}");
    }

    /// The marks written down, each by its file.
    fn marks(&self) -> BTreeMap<String, String> {
        let written = self.rig.state.get("modelDownloadSources").unwrap_or_else(|| json!({}));
        let of = |(path, row): (&String, &Value)| {
            let rel = PathBuf::from(path).strip_prefix(&self.rig.cache).unwrap().display().to_string();
            (rel, row["source"].as_str().unwrap().to_string())
        };
        written.as_object().unwrap().iter().map(of).collect()
    }

    fn plan(&self, files: &[&str]) -> Arc<Plan> {
        let files: Vec<String> = files.iter().map(|file| (*file).to_string()).collect();
        self.rig.models.reserve(&files, &BTreeMap::new(), "start", &Wanted::default()).unwrap()
    }
}

#[test]
fn what_the_library_replaced_or_lost_goes_before_what_it_has() {
    let machine = Machine::new("order");
    machine.brought(A, b"same", "one", Some(1));
    machine.copy(B, b"lost", Some(3));
    machine.library.lost(B, FIRST, &[]);
    machine.copy(C, b"mine", Some(2));
    machine.library.has(C, b"mine and more", "one");
    let whole: Vec<(String, Value)> =
        [(C, json!("other")), (B, json!("gone")), (A, Value::Null)].map(|(file, why)| (file.into(), why)).into();
    for (count, left) in [(1, vec![A, B]), (2, vec![A]), (3, vec![])] {
        assert_eq!(machine.goes(4 * count), whole[count as usize - 1..count as usize], "the estimate names the next one");
        machine.needs(4 * count).unwrap();
        assert_eq!(machine.rig.left(), left, "room for {count}");
    }
    assert!(machine.needs(16).unwrap_err().contains("missing 4 bytes"));
}

#[test]
fn only_the_word_that_lets_a_copy_go_lets_it_go() {
    let machine = Machine::new("words");
    machine.copy(A, b"lost", None);
    machine.copy(B, b"mine", None);
    machine.library.has(B, b"your", "one");
    let says = |word: Option<&'static str>| {
        machine.library.change(|said| {
            said.lost = word.map(|word| (A.to_string(), (word, Vec::new()))).into_iter().collect();
            said.files.get_mut(B).unwrap().word = word;
        });
    };
    let keeps = [Unpaired::Waits, Unpaired::Needed, Unpaired::Moved, Unpaired::Unknown].map(Unpaired::word);
    for word in keeps.into_iter().chain(["Goes-First", "goes", ""]).map(Some).chain([None]) {
        says(word);
        machine.stays(A, &format!("no library has it: {word:?}"));
        machine.stays(B, &format!("the library has another: {word:?}"));
    }
    says(Some(FIRST));
    machine.needs(8).unwrap();
    assert!(machine.rig.left().is_empty(), "negative: the same copies with the word");
}

/// By its name and size the controller tells a file that moved from one that is lost.
#[test]
fn a_question_of_a_copy_says_how_long_the_copy_is() {
    let machine = Machine::new("bytes");
    machine.copy(A, b"lost", None);
    machine.copy(B, b"longer", None);
    machine.estimate(0);
    let said = |rel: &str, bytes: &str| (rel.to_string(), bytes.to_string());
    assert_eq!(machine.library.copies(), BTreeMap::from([said(A, "4"), said(B, "6")]));
}

#[test]
fn an_answer_that_does_not_read_or_none_at_all_lets_nothing_go() {
    let machine = Machine::new("doubts");
    machine.copy(A, b"lost", None);
    machine.library.lost(A, FIRST, &[]);
    machine.copy(B, b"mine", None);
    machine.library.has(B, b"your", "one");
    let part = |head: &str| {
        format!("HTTP/1.1 206 Partial Content\r\nContent-Length: 1\r\nX-Caravan-Unpaired: {FIRST}\r\n{head}\r\n\r\ny")
    };
    let whole =
        format!("HTTP/1.1 200 OK\r\nContent-Length: 4\r\nX-Caravan-Source: one\r\nX-Caravan-Unpaired: {FIRST}\r\n\r\nyour");
    for (why, instead) in [
        ("the connection is closed with no word", Vec::new()),
        ("a program of before, or another", StandIn::answer("404 Not Found", b"<html>nothing here</html>")),
        ("a word in no 404", StandIn::answer("500 Server Error", br#"{"unpaired": "goes-first"}"#)),
        ("the proxy of a controller that is down", StandIn::answer("502 Bad Gateway", b"")),
        ("the scout's key is refused", StandIn::answer("401 Unauthorized", b"")),
        ("a file with no mark", part("Content-Range: bytes 0-0/5\r\n").into_bytes()),
        ("a file with an empty mark", part("X-Caravan-Source: \r\nContent-Range: bytes 0-0/5\r\n").into_bytes()),
        ("a file of an unsaid size", part("X-Caravan-Source: one\r\n").into_bytes()),
        ("a part nobody asked for", part("X-Caravan-Source: one\r\nContent-Range: bytes 1-1/5\r\n").into_bytes()),
        ("the whole file for one byte of it", whole.into_bytes()),
    ] {
        machine.library.change(|said| said.instead = Some(instead));
        machine.stays(A, why);
        machine.stays(B, why);
    }
    machine.library.change(|said| said.instead = None);
    machine.needs(8).unwrap();
    assert!(machine.rig.left().is_empty(), "negative: the same copies once it answers");
}

/// The library names a file of the same size, and does not give it as it said: nobody compared the two.
#[test]
fn a_copy_nobody_could_compare_stays() {
    let machine = Machine::new("unread");
    machine.copy(A, b"same", None);
    machine.library.has(A, b"same", "one");
    let answer = |status: &str, mark: &str, body: &str| {
        let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nX-Caravan-Source: {mark}\r\n", body.len());
        format!("{head}Connection: close\r\n\r\n{body}").into_bytes()
    };
    let part = |range: &str| format!("206 Partial Content\r\nContent-Range: bytes {range}");
    for (why, is_part, bytes) in [
        ("its first bytes are refused", true, answer("500 Server Error", "one", "")),
        ("another part of it came", true, answer(&part("2-3/4"), "one", "me")),
        ("a part of a file of another size came", true, answer(&part("0-1/5"), "one", "SA")),
        ("another file came, under another mark", true, answer(&part("0-1/4"), "two", "SA")),
        ("the rest of it is refused", false, answer("500 Server Error", "one", "")),
        ("a file of another size came", false, answer("200 OK", "one", "SAME!")),
        ("another whole file came, under another mark", false, answer("200 OK", "two", "SAME")),
    ] {
        machine.library.change(|said| said.read_as = Some((is_part, bytes)));
        machine.stays(A, why);
        assert_eq!(machine.estimate(4)["unpaired"], json!([]), "{why}: and nobody says that the library has another file");
    }
    machine.library.change(|said| said.read_as = None);
    machine.needs(4).unwrap();
    assert!(machine.rig.left().is_empty(), "negative: the library gives it");
}

#[test]
fn a_difference_past_the_first_bytes_is_found_and_that_copy_goes_first() {
    let machine = Machine::new("late");
    machine.brought(A, b"same", "one", None);
    machine.copy(B, b"minE", Some(7));
    machine.library.has(B, b"mine", "one");
    assert_eq!(machine.goes(4), [(A.to_string(), Value::Null)], "the one that never ran");
    assert_eq!(machine.library.read_whole(), 0, "there is room enough without the other: it is not read");
    let begun = machine.estimate(4);
    assert_eq!((&begun["unpaired"], &begun["alike"]), (&json!([]), &json!(1)), "nobody knows yet, and it is said so");
    let answer = machine.estimate(8);
    let of = |rows: &str| answer[rows].as_array().unwrap().iter().map(|row| row["file"].clone()).collect::<Vec<_>>();
    assert_eq!((of("candidates"), of("unpaired")), (vec![json!(B), json!(A)], vec![json!(B)]), "found, it is told at once");
    assert_eq!(answer["alike"], json!(0), "read to its end");
    assert_eq!(machine.library.read_whole(), 1);
    assert_eq!(machine.goes(4), [(B.to_string(), json!("other"))], "what was found is remembered");
    assert_eq!(machine.library.read_whole(), 1);
}

#[test]
fn a_new_mark_over_the_same_bytes_is_the_same_file_and_is_written_down_by_a_start() {
    let machine = Machine::new("mark");
    machine.brought(A, b"same", "one", None);
    machine.library.has(A, b"same", "two");
    assert_eq!(machine.goes(4), [(A.to_string(), Value::Null)], "a disk of the library got another number: an ordinary copy");
    assert_eq!(machine.library.read_whole(), 1);
    assert_eq!(machine.marks()[A], "one", "an estimate writes nothing");
    assert!(machine.needs(8).is_err(), "a start that needs more than there is");
    assert_eq!(machine.marks()[A], "two");
    machine.library.has(A, b"SAME", "three");
    assert_eq!(machine.goes(4), [(A.to_string(), json!("other"))], "negative: other bytes under a new mark");
}

#[test]
fn a_start_writes_down_what_it_compared_of_the_copies_that_stay_too() {
    let machine = Machine::new("mark-stays");
    // Two bytes: the first ones are all there are, and tell the whole of it.
    for (rel, last) in [(A, 1), (B, 2)] {
        machine.brought(rel, b"ab", "one", Some(last));
        machine.library.has(rel, b"ab", "two");
    }
    machine.needs(2).unwrap();
    assert_eq!(
        machine.marks(),
        BTreeMap::from([(B.to_string(), "two".to_string())]),
        "the mark of the copy that went went with it"
    );
}

#[test]
fn a_copy_with_no_mark_gets_one_by_a_start_and_its_next_look_reads_nothing_whole() {
    let machine = Machine::new("markless");
    let path = machine.copy(A, b"same", None);
    machine.library.has(A, b"same", "one");
    // It only begins as the library's file does, and may not go: the start read both, and found no room after all.
    machine.copy(B, b"mine", None);
    machine.library.has(B, b"mind", "one");
    machine.library.change(|said| said.files.get_mut(B).unwrap().word = Some(Unpaired::Waits.word()));
    assert!(machine.needs(8).is_err());
    assert_eq!(machine.marks(), BTreeMap::from([(A.to_string(), "one".to_string())]));
    assert_eq!(machine.library.read_whole(), 2);
    let machine = machine.restarted();
    machine.needs(4).unwrap();
    assert!(!path.exists());
    assert_eq!(machine.library.read_whole(), 2, "a scout started again goes by the mark");
}

/// Neither a start nor an estimate waits for a reading to say that there is no room whatever it finds.
#[test]
fn copies_that_do_not_make_the_room_all_together_are_not_read() {
    let machine = Machine::new("out-of-reach");
    let paths = [A, B, C].map(|rel| {
        machine.library.has(rel, b"same", "one");
        machine.copy(rel, b"same", None)
    });
    machine.rig.cells.held.lock().unwrap().push(paths[2].display().to_string());
    machine.copy(S1, b"lost", None);
    machine.library.lost(S1, Unpaired::Needed.word(), &["box:c1"]);
    let both = [A, B].map(|rel| (rel.to_string(), Value::Null));
    assert!(machine.needs(9).unwrap_err().contains("missing 1 bytes"));
    let told = machine.estimate(9);
    assert_eq!((&told["possible"], &told["missingBytes"]), (&json!(false), &json!(1)));
    assert_eq!((machine.goes(9), machine.library.read_whole()), (both.to_vec(), 0));
    assert_eq!((machine.goes(8), machine.library.read_whole()), (both.to_vec(), 2), "read where it may make the room");
}

/// It is no copy to count any more, and its room is there: whoever counts by an older measure hears of too little room.
#[test]
fn a_copy_that_goes_for_somebody_else_at_any_moment_leaves_its_room() {
    for moment in 1..=5 {
        let machine = Machine::new(&format!("went-{moment}"));
        let paths = [A, B].map(|rel| {
            machine.library.has(rel, b"same", "one");
            machine.copy(rel, b"same", None)
        });
        let measured = Cell::new(0);
        let free = || {
            let free = machine.rig.models.disk_free();
            measured.set(measured.get() + 1);
            if measured.get() == moment && paths[0].exists() {
                fs::remove_file(&paths[0]).unwrap();
            }
            free
        };
        assert_eq!(machine.rig.keeper.make_room(8, NEW, &free), Ok(()), "gone at measure {moment}");
        assert!(measured.get() >= moment, "it was measured {} times", measured.get());
        assert!(machine.rig.left().is_empty());
    }
}

#[test]
fn a_copy_whose_rights_changed_is_compared_and_one_written_into_stays() {
    let machine = Machine::new("touched");
    let path = machine.brought(A, b"same", "one", None);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(machine.goes(4), [(A.to_string(), Value::Null)], "its bytes are the library's");
    assert_eq!(machine.library.read_whole(), 1);
    fs::write(&path, b"mine").unwrap();
    machine.stays(A, "somebody wrote into it: what it is now is nobody's but theirs");
}

/// What was said of a copy is asked again at the last moment, and any other word keeps it.
#[test]
fn what_changed_since_the_first_question_keeps_the_copy() {
    type Change = (&'static str, &'static str, fn(&mut Said));
    let changes: [Change; 7] = [
        (A, "an assembly that names it was saved", |said| {
            drop(said.lost.insert(A.into(), (Unpaired::Needed.word(), vec!["box:c1"])))
        }),
        (A, "a library fell away", |said| drop(said.lost.insert(A.into(), (Unpaired::Unknown.word(), Vec::new())))),
        (A, "the file came back", |said| {
            said.files
                .insert(A.into(), File { bytes: b"lost".to_vec(), mark: "new".into(), word: Some(FIRST), ..File::default() });
        }),
        (A, "the library is silent", |said| said.instead = Some(Vec::new())),
        (B, "the file changed again", |said| said.files.get_mut(B).unwrap().mark = "three".into()),
        (B, "the file is on its way", |said| said.files.get_mut(B).unwrap().word = Some(Unpaired::Unknown.word())),
        (B, "the file was deleted", |said| {
            said.files.remove(B);
            said.lost.insert(B.into(), (FIRST, Vec::new()));
        }),
    ];
    for (at, (rel, why, change)) in changes.into_iter().enumerate() {
        let machine = Machine::new(&format!("again-{at}"));
        machine.copy(rel, b"lost", None);
        if rel == A {
            machine.library.lost(A, FIRST, &[])
        } else {
            machine.library.has(B, b"your", "two")
        }
        machine.library.before(2, change);
        machine.stays(rel, why);
        assert_eq!(machine.library.questions(), 2, "{why}");
    }
}

#[test]
fn a_copy_an_assembly_takes_up_while_the_library_answers_stays() {
    for rel in [A, B] {
        let machine = Machine::new("taken-up");
        let path = machine.copy(rel, b"lost", None);
        machine.library.lost(A, FIRST, &[]);
        machine.library.has(B, b"your", "two");
        let cells = Arc::clone(&machine.rig.cells);
        machine.library.before(2, move |_| cells.held.lock().unwrap().push(path.display().to_string()));
        machine.stays(rel, "a cell reads it now");
        machine.rig.cells.held.lock().unwrap().clear();
        machine.needs(4).unwrap();
        assert!(!machine.rig.cache.join(rel).exists(), "negative: nobody reads it any more");
    }
}

#[test]
fn a_silent_library_is_asked_once_and_what_was_said_before_its_silence_holds_no_more() {
    let machine = Machine::new("silent");
    for rel in [A, B, C] {
        machine.copy(rel, b"lost", None);
        machine.library.lost(rel, FIRST, &[]);
    }
    machine.library.before(1, |said| said.instead = Some(Vec::new()));
    machine.stays(A, "nobody answers");
    assert_eq!(machine.library.questions(), 1, "the others would wait as long each");
    machine.library.change(|said| said.instead = None);
    machine.library.before(3, |said| said.instead = Some(Vec::new()));
    let told = machine.estimate(4);
    let nothing = (&json!([]), &json!([]), &json!(3));
    assert_eq!(
        (&told["candidates"], &told["unpaired"], &told["unknown"]),
        nothing,
        "it said the word on two copies, and fell silent at the third"
    );
    machine.library.change(|said| said.instead = None);
    machine.library.before(3, |said| said.instead = Some(Vec::new()));
    machine.stays(A, "the same, for a start");
    machine.library.change(|said| said.instead = None);
    machine.needs(4).unwrap();
    assert_eq!(machine.rig.left().len(), 2, "negative: it answers again");
}

#[test]
fn a_library_that_falls_silent_at_the_last_question_is_not_asked_the_next() {
    let machine = Machine::new("silent-late");
    for (rel, bytes) in [(A, vec![b'a'; 4]), (B, vec![b'b'; 100])] {
        machine.copy(rel, &bytes, None);
        machine.library.lost(rel, FIRST, &[]);
    }
    machine.library.before(3, |said| said.instead = Some(Vec::new()));
    assert!(machine.needs(5).is_err());
    assert_eq!(machine.library.questions(), 3, "of both copies, and of the first as it was to go");
    assert_eq!(machine.rig.left().len(), 2);
    machine.library.change(|said| said.instead = None);
    machine.needs(5).unwrap();
    assert!(machine.rig.left().is_empty(), "negative: it answers, and neither gives room enough alone");
}

/// The entry of the home network ends every answer after 60 seconds: whoever pressed read an error of the network, not these words.
#[test]
fn an_estimate_answers_in_words_before_the_network_gives_up_on_it() {
    let machine = Machine::new("slow");
    for rel in [A, B, C] {
        machine.copy(rel, b"lost", None);
        machine.library.lost(rel, FIRST, &[]);
    }
    let began = machine.rig.clock.monotonic();
    for number in 1..=3 {
        let clock = Arc::clone(&machine.rig.clock);
        machine.library.before(number, move |_| clock.pass(25));
    }
    assert_eq!(machine.refusal(4), "model comparison in progress, check again", "75 seconds for the three");
    assert!(machine.rig.clock.monotonic() - began < 60.0);
}

/// A question the library hangs on is no reason to wait longer, be it the first or the last before a copy goes.
#[test]
fn a_question_that_hangs_ends_with_the_time_there_is() {
    let machine = Machine::new("hangs");
    for rel in [A, B, C] {
        machine.copy(rel, b"lost", None);
        machine.library.lost(rel, FIRST, &[]);
    }
    let hang = machine.hangs_at(1);
    assert_eq!(machine.refusal(4), "model comparison in progress, check again");
    hang.was_left();
    let hang = machine.hangs_at(4);
    assert_eq!(
        machine.needs(4).unwrap_err(),
        "model comparison in progress, check again",
        "each was asked about, and the first once more"
    );
    hang.was_left();
    assert_eq!(machine.rig.left().len(), 3);
    assert_eq!(machine.estimate(4)["unpaired"].as_array().unwrap().len(), 3, "negative: it answers at once");
    machine.needs(4).unwrap();
    assert_eq!(machine.rig.left().len(), 2);
}

/// A group's copies are brought at a person's press, and the answer comes in the time a press has: not in the hours a start waits.
#[test]
fn a_question_that_hangs_ends_the_ask_of_a_group_in_the_time_of_a_press() {
    let machine = Machine::new("hangs-group");
    CacheKeeper::pair(&machine.rig.keeper, &machine.rig.work);
    let work = work_of(&machine.rig, "work");
    let old = work.join(B);
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    fs::write(&old, b"lost").unwrap();
    machine.rig.work_models.downloaded.add(&old);
    machine.rig.disks.gives_back(&old, 4);
    machine.library.lost(B, FIRST, &[]);
    machine.library.has(A, b"whole model", "one");
    machine.rig.disks.has(&work, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
    let hang = machine.hangs_at(1);
    let refused = machine.rig.work.hold_and_bring("c1", &[A.to_string()], Some(&json!({A: {"size": 11}})), None).unwrap_err();
    assert_eq!((refused.status, refused.message.as_str()), (409, "model comparison in progress, check again"));
    hang.was_left();
    assert!(old.exists());
}

/// The first part of a model whose second never came. It was kept for ever, for a transfer that might go on.
#[test]
fn half_a_model_goes_like_any_copy_unless_somebody_waits_for_the_rest() {
    let machine = Machine::new("half");
    machine.brought(S1, b"half", "one", None);
    {
        let _start = machine.plan(&[S1]);
        machine.stays(S1, "a start brings the rest");
    }
    machine.rig.cells.requested.lock().unwrap().push(S1.to_string());
    machine.stays(S1, "a cell that starts names it");
    machine.rig.cells.requested.lock().unwrap().clear();
    let work = work_of(&machine.rig, "work");
    machine.rig.disks.has(&work, Some(disk_at("/data", 0)));
    machine.rig.work.hold("group", &[S1.to_string()]);
    let on_work = work.join(S1);
    fs::create_dir_all(on_work.parent().unwrap()).unwrap();
    fs::write(&on_work, b"half").unwrap();
    machine.rig.work_models.downloaded.add(&on_work);
    CacheKeeper::pair(&machine.rig.keeper, &machine.rig.work);
    assert!(super::asks_room(&machine.rig, NEW, 8, &|| machine.rig.models.disk_free()).is_err());
    assert!(on_work.exists(), "a group waits for it");
    machine.needs(4).unwrap();
    assert!(!machine.rig.cache.join(S1).exists(), "nobody waits for the rest any more");
}

/// What a scout that ended in the middle of a copy left behind: its unfinished files, on its record.
#[test]
fn an_unfinished_copy_nobody_writes_goes_before_every_whole_one_and_needs_no_library() {
    let machine = Machine::new("leftover");
    let (plain, hidden) = ("org/a/q4/a-Q4.tmp", "org/b/q4/.b-Q4.gguf.caravan.tmp");
    let folder = format!("{FOLDER}.part");
    machine.copy(C, b"lost", None);
    machine.library.lost(C, FIRST, &[]);
    machine.copy(plain, b"half", None);
    machine.copy(hidden, b"half", None);
    machine.rig.put(&format!("{folder}/weights.bin"), b"half");
    machine.rig.models.downloaded.add(&machine.rig.cache.join(&folder));
    machine.rig.disks.gives_back(&machine.rig.cache.join(&folder), 4);
    let foreign = machine.rig.put("org/f/foreign.tmp", b"half");
    let partial = |rel: &str| (rel.to_string(), json!("partial"));
    assert_eq!(machine.goes(12), [partial(&folder), partial(plain), partial(hidden)]);
    machine.library.change(|said| said.instead = Some(Vec::new()));
    machine.needs(12).unwrap();
    for rel in [plain, hidden, folder.as_str()] {
        let path = machine.rig.cache.join(rel);
        assert!(!path.exists() && !machine.rig.models.downloaded.has(&path), "{rel}");
    }
    assert!(foreign.exists(), "one this scout did not write stays");
    machine.rig.disks.has(&machine.rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE - 12)));
    machine.stays(C, "a whole copy is the library's to say, and it is silent");
}

#[test]
fn an_unfinished_copy_somebody_writes_or_waits_for_stays() {
    let machine = Machine::new("leftover-kept");
    let names = ["org/a/q4/a-Q4.tmp", "org/a/q4/.a-Q4.gguf.caravan.tmp", "org/a/q4/a-Q4.gguf.part"];
    for rel in names {
        let path = machine.copy(rel, b"half", None);
        machine.rig.models.flying(&path, true);
        machine.stays(rel, "it is being written");
        machine.rig.models.flying(&path, false);
        {
            let _start = machine.plan(&[A]);
            machine.stays(rel, "a start brings its model");
        }
        machine.rig.cells.requested.lock().unwrap().push(A.to_string());
        machine.stays(rel, "a cell that starts names its model");
        machine.rig.cells.requested.lock().unwrap().clear();
        machine.needs(4).unwrap();
        assert!(!path.exists(), "negative: nobody waits for it, {rel}");
        machine.rig.disks.gives_back(&path, 0);
    }
}

/// Twice a scout ended in the middle of the same copy: both names an unfinished file goes by were taken, and the start was refused for good.
#[test]
fn a_start_clears_what_was_left_of_its_own_model_and_counts_no_room_for_it() {
    let machine = Machine::new("leftover-own");
    let left = ["org/a/q4/a-Q4.tmp", "org/a/q4/.a-Q4.gguf.caravan.tmp"].map(|rel| machine.copy(rel, b"half way", None));
    // The new copy takes the first of the names again: the disk of this test counts what a name gave back only while nothing is there.
    machine.rig.disks.gives_back(&left[0], 0);
    let foreign = machine.rig.put("org/b/q4/b-Q4.tmp", b"mine");
    machine.library.has(A, b"whole model", "one");
    machine.library.has(B, b"whole", "one");
    machine.rig.disks.has(&machine.rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 3)));
    let start = |rel: &str| machine.rig.models.fetch_all(&[rel.to_string()], true, &Caller::always("c1"), None);
    start(A).unwrap();
    assert_eq!(
        fs::read(machine.rig.cache.join(A)).unwrap(),
        b"whole model",
        "11 bytes in the room of 3 and of the 8 that were left"
    );
    assert!(left.iter().all(|path| !path.exists() && !machine.rig.models.downloaded.has(path)));
    machine.rig.disks.has(&machine.rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 100)));
    start(B).unwrap();
    assert_eq!(fs::read(foreign).unwrap(), b"mine", "a file of the same name that is not this scout's");
}

/// The same through a group: its copies hold their leftovers from anybody else's need of room, so nobody but its next copy clears them.
#[test]
fn a_group_clears_what_was_left_of_the_copies_it_brings() {
    let machine = Machine::new("leftover-group");
    let work = work_of(&machine.rig, "work");
    let left = work.join(A).with_extension("tmp");
    fs::create_dir_all(left.parent().unwrap()).unwrap();
    fs::write(&left, b"half way").unwrap();
    machine.rig.work_models.downloaded.add(&left);
    machine.library.has(A, b"whole model", "one");
    machine.rig.disks.has(&work, Some(disk_at("/data", 100 << 30)));
    machine.rig.work.hold_and_bring("c1", &[A.to_string()], Some(&json!({A: {"size": 11}})), None).unwrap();
    assert!(
        !machine.rig.work_models.downloaded.has(&left) || machine.rig.work_models.is_flying(&left),
        "cleared, or written anew"
    );
    Soon::until("the copy of the group", || fs::read(work.join(A)).is_ok_and(|bytes| bytes == b"whole model"));
    assert!(!left.exists());
}

#[test]
fn the_journal_names_the_copy_its_size_and_why_it_went() {
    let machine = Machine::new("journal");
    let path = machine.copy(A, b"lost", None);
    let disk = machine.rig.models.disks.under(&path).unwrap();
    let copy = Candidate::inspect(&machine.rig.keeper, path, &disk, &BTreeSet::new(), &BTreeMap::new()).unwrap();
    let whys = [Goes::Halfway, Goes::Replaced, Goes::Lost, Goes::Again].map(|why| copy.went(why));
    let line = |why: &str| format!("[llama-node] the model cache: {A} (4 bytes) went to make room: {why}");
    assert_eq!(
        whys,
        [
            line("an unfinished copy nobody brings any more"),
            line("the library has another file under its name"),
            line("no library has it, and no assembly reads it"),
            line("the library has the same file"),
        ]
    );
}

#[test]
fn an_estimate_names_every_copy_without_a_pair_and_changes_nothing() {
    let machine = Machine::new("list");
    machine.brought(A, b"same", "one", Some(1));
    for (rel, word, by) in [("org/k/kept.gguf", Unpaired::Needed, vec!["box:c1"]), ("org/m/moved.gguf", Unpaired::Moved, vec![])]
    {
        machine.copy(rel, b"lost", None);
        machine.library.lost(rel, word.word(), &by);
    }
    machine.copy(B, b"lost", None);
    machine.library.lost(B, Unpaired::Waits.word(), &[]);
    let read = machine.copy(C, b"mine", None);
    machine.library.has(C, b"your!", "two");
    machine.rig.cells.held.lock().unwrap().push(read.display().to_string());
    let unsaid = "org/u/unsaid.gguf";
    machine.copy(unsaid, b"lost", None);
    let before = (machine.rig.state.read(|doc| doc.clone()), machine.rig.left());
    let row = |file: &str, library: &str, word: Unpaired, by: &[&str], in_use: bool| json!({"shelf": "cache", "file": file, "bytes": 4, "library": library, "word": word.word(), "neededBy": by, "inUse": in_use});
    let rows = json!([
        row(B, "none", Unpaired::Waits, &[], false),
        row(C, "other", Unpaired::GoesFirst, &[], true),
        row("org/k/kept.gguf", "none", Unpaired::Needed, &["box:c1"], false),
        row("org/m/moved.gguf", "none", Unpaired::Moved, &[], false),
    ]);
    for need in [0, 4, 100] {
        let answer = machine.estimate(need);
        assert_eq!(answer["unpaired"], rows, "room for {need}");
        assert_eq!(answer["unknown"], json!(1), "the copy the controller said no word on");
        let goes: Vec<&str> = answer["candidates"].as_array().unwrap().iter().map(|row| row["file"].as_str().unwrap()).collect();
        assert_eq!(goes, if need == 0 { vec![] } else { vec![A] }, "only what would go now");
    }
    assert_eq!((machine.rig.state.read(|doc| doc.clone()), machine.rig.left()), before);
}

/// The list names what was found. A copy that begins as the library's file does was read no further where there is room enough, and may turn out
/// another file: how many such there are is said beside the list (issue #763).
#[test]
fn an_estimate_counts_the_copies_read_by_their_beginning_only() {
    let machine = Machine::with_folder("begun");
    machine.brought(A, b"same", "one", None);
    machine.copy(B, b"mine", None);
    machine.library.has(B, b"mine", "one");
    let counted = |need: u64| {
        let answer = machine.estimate(need);
        (answer["alike"].clone(), answer["unknown"].clone(), answer["unpaired"].as_array().unwrap().len())
    };
    assert_eq!(counted(0), (json!(2), json!(0), 0), "a file and a folder with no marks; the third came by its mark");
    machine.library.has(&format!("{FOLDER}/config.json"), b"CONF", "two");
    assert_eq!(counted(0), (json!(1), json!(0), 1), "a folder in the list is told of there");
    machine.library.change(|said| said.files.remove(&format!("{FOLDER}/config.json")));
    assert_eq!(counted(0), (json!(1), json!(1), 0), "and one nobody can tell of among those");
    machine.library.has(&format!("{FOLDER}/config.json"), b"conf", "one");
    machine.marked(&machine.rig.cache.join(FOLDER).join("config.json"), "one");
    assert_eq!(counted(0), (json!(2), json!(0), 0), "one file of the folder has its mark, the other none");
    assert_eq!(counted(100), (json!(2), json!(0), 0), "more room than all of them can give: said at once, and nothing is read");
    assert_eq!(counted(16), (json!(0), json!(0), 0), "all the room they can give: each read to its end");
}

/// A model that is a folder is one copy: it goes whole, and is as its file that binds it most.
#[test]
fn a_folder_is_as_the_file_of_it_that_binds_it_most() {
    let weights = format!("{FOLDER}/weights.bin");
    let whole = Machine::with_folder("folder-same");
    whole.library.has(&format!("{FOLDER}/added.bin"), b"more", "one");
    assert_eq!(whole.goes(4), [(FOLDER.to_string(), Value::Null)], "every file of it is the library's, whatever else lies there");
    let replaced = Machine::with_folder("folder-replaced");
    replaced.library.has(&weights, b"DATA", "two");
    assert_eq!(replaced.goes(4), [(FOLDER.to_string(), json!("other"))]);
    replaced.library.lost(&format!("{FOLDER}/config.json"), FIRST, &[]);
    assert_eq!(replaced.goes(4), [(FOLDER.to_string(), json!("gone"))], "a file no library has says more than one it changed");
    replaced.library.lost(&weights, Unpaired::Needed.word(), &["box:c1"]);
    assert_eq!(replaced.goes(4), []);
    replaced.stays(FOLDER, "an assembly reads one file of it");
    replaced.library.lost(&format!("{FOLDER}/config.json"), Unpaired::Waits.word(), &[]);
    let row = &replaced.estimate(0)["unpaired"][0];
    assert_eq!((&row["word"], &row["neededBy"]), (&json!("needed"), &json!(["box:c1"])), "whichever of its files says it");
    for word in [Unpaired::Needed, Unpaired::Unknown] {
        for (keeps, lost) in [("config.json", "weights.bin"), ("weights.bin", "config.json")] {
            replaced.library.lost(&format!("{FOLDER}/{keeps}"), word.word(), &[]);
            replaced.library.lost(&format!("{FOLDER}/{lost}"), FIRST, &[]);
            replaced.stays(FOLDER, &format!("{keeps} is {word:?}, though {lost} is lost"));
        }
    }
    replaced.library.lost(&format!("{FOLDER}/config.json"), Unpaired::Needed.word(), &[]);
    let asked = replaced.library.questions();
    replaced.estimate(0);
    assert_eq!(replaced.library.questions() - asked, 1, "one file that keeps the copy is enough: the others are not asked about");
    replaced.library.lost(&format!("{FOLDER}/config.json"), FIRST, &[]);
    replaced.library.change(|said| said.lost.remove(&weights));
    replaced.stays(FOLDER, "nobody can tell of one file of it, though the other is lost");
    let told = replaced.estimate(0);
    assert_eq!((&told["unpaired"], &told["unknown"]), (&json!([]), &json!(1)));
    replaced.library.lost(&weights, FIRST, &[]);
    replaced.needs(4).unwrap();
    assert!(!replaced.rig.cache.join(FOLDER).exists(), "negative: nobody reads it");
}

/// The models of a family share their small files: one of the same name and size in another model's folder is no sign that this one moved.
#[test]
fn a_folder_moved_only_when_no_file_of_it_is_lost() {
    let machine = Machine::with_folder("folder-moved");
    let [config, weights] = ["config.json", "weights.bin"].map(|rel| format!("{FOLDER}/{rel}"));
    let word = || machine.estimate(0)["unpaired"][0]["word"].clone();
    machine.library.lost(&weights, Unpaired::Moved.word(), &[]);
    machine.stays(FOLDER, "one file of it lies elsewhere in the library, and the other is where it was");
    machine.library.has(&config, b"CONF", "two");
    machine.stays(FOLDER, "and with another file in the place of the other");
    machine.library.lost(&config, Unpaired::Moved.word(), &[]);
    machine.stays(FOLDER, "the whole of it lies elsewhere");
    assert_eq!(word(), "moved");
    machine.library.lost(&weights, Unpaired::Waits.word(), &[]);
    assert_eq!(word(), "waits", "its weights are nowhere, whatever has a config like its own");
    machine.library.lost(&weights, FIRST, &[]);
    assert_eq!(machine.goes(4), [(FOLDER.to_string(), json!("gone"))]);
    machine.needs(4).unwrap();
    assert!(!machine.rig.cache.join(FOLDER).exists());
}

/// Two starts and a transfer ask for room at once, and what one of them brings is no room for another.
#[test]
fn a_lost_copy_another_start_names_is_not_given_away() {
    let machine = Machine::new("neighbours");
    machine.copy(A, b"lost", None);
    machine.library.lost(A, FIRST, &[]);
    machine.copy(B, b"mine", None);
    machine.library.has(B, b"your", "one");
    let plans = (machine.plan(&[A]), machine.plan(&[B]));
    machine.stays(A, "one start names it");
    machine.stays(B, "another start names it");
    drop(plans.0);
    machine.needs(4).unwrap();
    assert_eq!(machine.rig.left(), [B], "negative: the start is over");
}

/// The marks of a folder's files, written down as its files were compared, say nothing of the files a new copy of the folder brings.
#[test]
fn a_folder_brought_again_starts_with_no_marks() {
    let machine = Machine::new("folder-marks");
    let weights = format!("{FOLDER}/weights.bin");
    let old = machine.rig.put(&weights, b"data");
    machine.rig.models.downloaded.add(&machine.rig.cache.join(FOLDER));
    machine.rig.models.remember_source(&old, ModelFetcher::identity(&old).map(|local| ("one".to_string(), local)));
    let beside = machine.brought(&format!("{FOLDER}-2.gguf"), b"same", "one", None);
    let listing = json!({"path": FOLDER, "files": [{"path": "weights.bin", "size": 5}], "links": [], "size": 5});
    machine.library.change(|said| said.listings.insert(FOLDER.to_string(), listing));
    machine.library.has(&weights, b"DATA!", "two");
    machine.rig.disks.has(&machine.rig.cache, Some(disk_at("/data", 100 << 30)));
    let asks = Fetch { hint: Some(json!({"dir": true})), use_cache: true, ..Fetch::default() };
    machine.rig.models.ensure(FOLDER, &asks).unwrap();
    assert_eq!(fs::read(old).unwrap(), b"DATA!");
    let kept = beside.strip_prefix(&machine.rig.cache).unwrap().display().to_string();
    assert_eq!(machine.marks().into_keys().collect::<Vec<_>>(), [kept], "the mark of a name that only begins the same stays");
    assert!(Resolved::of(&beside).exists());
}
