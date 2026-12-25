//! The last moments of a copy no library has (issue #763). The controller says that no assembly needs it, and that word is as old as the answer: an
//! assembly saved before it keeps the copy, and one saved after it must find no file under the name. So the copy goes from under its name first, and
//! is asked about then. Whatever comes back but the one word brings the name back.

use super::*;
use crate::models::leaving::Aside;
use crate::models::reservations::{RoomAsked, RoomFor};
use crate::models::{Patience, Walk};
use crate::tests::TestFolder;
use std::os::unix::fs::MetadataExt;
use std::sync::atomic::{AtomicBool, Ordering};

const ASIDE: &str = "org/a/q4/.caravan-leaving-a-Q4.gguf";
pub(super) const SECOND: &str = "org/s/q4/s-00002-of-00002.gguf";

/// A model nobody has but this machine: the names on its record, and how many files of it are asked about.
pub(super) struct Lost {
    pub(super) machine: Machine,
    names: Vec<&'static str>,
    files: usize,
}

impl Lost {
    /// A model that is one file.
    fn file(name: &str) -> Self {
        Self::parts(name, vec![A])
    }

    pub(super) fn parts(name: &str, names: Vec<&'static str>) -> Self {
        let machine = Machine::new(&format!("leaving-{name}"));
        for rel in &names {
            machine.copy(rel, b"lost", None);
            machine.library.lost(rel, FIRST, &[]);
        }
        Self { machine, files: names.len(), names }
    }

    fn folder(name: &str) -> Self {
        let machine = Machine::with_folder(&format!("leaving-{name}"));
        for rel in ["config.json", "weights.bin"] {
            machine.library.lost(&format!("{FOLDER}/{rel}"), FIRST, &[]);
        }
        Self { machine, names: vec![FOLDER], files: 2 }
    }

    /// One of each kind: a file, a file in two parts, a folder of two files.
    fn kinds(name: &str) -> [Self; 3] {
        [Self::file(name), Self::parts(name, vec![S1, SECOND]), Self::folder(name)]
    }

    /// Room that takes all of it.
    fn takes_it_all(&self) -> Result<(), String> {
        self.machine.needs(if self.names == [A] { 4 } else { 8 })
    }

    /// The number of the last question: each file is asked about as the copies are put in their order, and once more as the model is to go.
    pub(super) fn last(&self) -> usize {
        2 * self.files
    }

    fn paths(&self) -> Vec<PathBuf> {
        self.names.iter().map(|rel| self.machine.rig.cache.join(rel)).collect()
    }

    /// The model is as it was: every file under its name and nothing beside them, and the record names it.
    pub(super) fn is_whole(&self, was: &[String], why: &str) {
        assert_eq!(on_disk(&self.machine.rig), was, "{why}");
        assert_eq!(self.machine.rig.written_down(), self.names, "{why}");
    }
}

/// Every file on the shelf, the hidden ones too, but the record's own.
pub(super) fn on_disk(rig: &Rig) -> Vec<String> {
    let files = Walk::entries(&rig.cache).into_iter().filter(|path| path.is_file());
    let named = files.map(|path| path.strip_prefix(&rig.cache).unwrap().display().to_string());
    named.filter(|name| !name.starts_with(".caravan-downloads")).collect()
}

/// Somebody saves an assembly that names every model of this machine.
fn saved(said: &mut Said) {
    said.lost.values_mut().for_each(|word| *word = (Unpaired::Needed.word(), vec!["box:c1"]));
}

/// The reader's case: the answer is on its way when the assembly is saved. The save goes through, and the copy went from under it.
#[test]
fn an_assembly_saved_before_the_last_word_keeps_the_copy_and_one_saved_after_it_finds_no_file() {
    for late in [false, true] {
        for lost in Lost::kinds("saved") {
            let was = on_disk(&lost.machine.rig);
            let named = Arc::new(Mutex::new(Vec::new()));
            for number in lost.files + 1..=lost.last() {
                let (seen, paths) = (Arc::clone(&named), lost.paths());
                let look = move |said: &mut Said, is_last: bool| {
                    seen.lock().unwrap().extend(paths.into_iter().filter(|path| path.exists()));
                    if is_last {
                        saved(said);
                    }
                };
                let is_last = number == lost.last();
                if late {
                    lost.machine.library.after(number, move |said| look(said, is_last));
                } else {
                    lost.machine.library.before(number, move |said| look(said, is_last));
                }
            }
            let told = lost.takes_it_all();
            assert_eq!(*named.lock().unwrap(), Vec::<PathBuf>::new(), "under its name while it is decided on, late: {late}");
            assert_eq!(told.is_ok(), late, "{:?}: {told:?}", lost.names);
            if late {
                assert_eq!((on_disk(&lost.machine.rig), lost.machine.rig.written_down()), (Vec::new(), Vec::new()));
                continue;
            }
            lost.is_whole(&was, "it is named, and stays");
            lost.names.iter().for_each(|rel| lost.machine.library.lost(rel, FIRST, &[]));
            for rel in ["config.json", "weights.bin"] {
                lost.machine.library.lost(&format!("{FOLDER}/{rel}"), FIRST, &[]);
            }
            lost.takes_it_all().unwrap();
            assert_eq!(on_disk(&lost.machine.rig), Vec::<String>::new(), "negative: the assembly is gone again");
        }
    }
}

/// A scout killed at the last question, before the answer or right after it, or one a new release took the place of: nobody decided on the copy.
#[test]
fn a_scout_started_again_gives_back_the_names_the_one_before_it_left_aside() {
    for late in [false, true] {
        for lost in Lost::kinds("ended") {
            let was = on_disk(&lost.machine.rig);
            let left = Arc::new(Mutex::new(None));
            let (from, taken) = (lost.machine.rig.folder.path.clone(), Arc::clone(&left));
            let ends = move |_: &mut Said| *taken.lock().unwrap() = Some(as_left_in(&from));
            if late {
                lost.machine.library.after(lost.last(), ends);
            } else {
                lost.machine.library.before(lost.last(), ends);
            }
            lost.takes_it_all().unwrap();
            let folder = left.lock().unwrap().take().unwrap();
            let again = Rig::from_folder(folder, || false, Arc::new(|_, _| {}));
            assert_eq!(on_disk(&again), was, "ended after the answer: {late}");
            assert_eq!(again.written_down(), lost.names);
        }
    }
}

/// The disk as a scout that ended at this moment leaves it.
fn as_left_in(from: &Path) -> TestFolder {
    use std::sync::atomic::AtomicUsize;
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let left = TestFolder::new(&format!("leaving-ended-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    for file in Walk::entries(from).into_iter().filter(|path| path.is_file()) {
        let to = left.path.join(file.strip_prefix(from).unwrap());
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(file, to).unwrap();
    }
    let cache = json!({"modelsBasePath": left.path.join("cache").to_string_lossy()});
    fs::write(left.path.join("config.json"), cache.to_string()).unwrap();
    left
}

/// A scout may end between any two steps of one renaming. Both names are written down before the file moves, so the next one finds it by either.
#[test]
fn a_scout_that_ended_in_the_middle_of_a_renaming_finds_the_copy_whichever_name_it_has() {
    type Left = (&'static str, &'static [&'static str], &'static [&'static str]);
    let ways: [Left; 4] = [
        ("both names are written down, and the file has not moved", &[A], &[A, ASIDE]),
        ("the file has both names for a moment", &[A, ASIDE], &[A, ASIDE]),
        ("it has moved, and its name is still written down", &[ASIDE], &[A, ASIDE]),
        ("it stands aside", &[ASIDE], &[ASIDE]),
    ];
    for (why, names, written) in ways {
        let rig = Rig::new("leaving-middle");
        let first = rig.put(names[0], b"lost");
        names.iter().skip(1).for_each(|name| fs::hard_link(&first, rig.cache.join(name)).unwrap());
        written.iter().for_each(|name| rig.models.downloaded.add(&rig.cache.join(name)));
        let Rig { folder, .. } = rig;
        let again = Rig::from_folder(folder, || false, Arc::new(|_, _| {}));
        assert_eq!((on_disk(&again), again.written_down()), (vec![A.to_string()], vec![A.to_string()]), "{why}");
        assert_eq!(fs::metadata(again.cache.join(A)).unwrap().nlink(), 1, "{why}");
    }
    let rig = Rig::new("leaving-went");
    rig.models.downloaded.add(&rig.cache.join(ASIDE));
    let Rig { folder, .. } = rig;
    let again = Rig::from_folder(folder, || false, Arc::new(|_, _| {}));
    assert!(again.written_down().is_empty(), "it went, and the scout ended before it wrote that down");
    let rig = Rig::new("leaving-taken");
    rig.put(ASIDE, b"lost");
    rig.put(A, b"theirs");
    [A, ASIDE].iter().for_each(|name| rig.models.downloaded.add(&rig.cache.join(name)));
    let Rig { folder, .. } = rig;
    let again = Rig::from_folder(folder, || false, Arc::new(|_, _| {}));
    assert_eq!((on_disk(&again), again.written_down()), (vec![ASIDE.to_string(), A.to_string()], vec![ASIDE.to_string()]));
    assert_eq!(fs::read(again.cache.join(A)).unwrap(), b"theirs", "somebody took the name while there was no scout");
}

/// The folder begins to move while the copy stands aside. Its files are brought by the names they had then: given back in the old folder, the name would
/// stay there with a file nobody knows of.
#[test]
fn a_copy_that_stands_aside_as_its_folder_moves_gets_its_name_back_in_the_new_one() {
    let lost = Lost::file("moves");
    let Machine { rig, library } = &lost.machine;
    // The move stands still at this one until somebody writes into it.
    let pipe = rig.cache.join("zz.gguf");
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    rig.models.downloaded.add(&pipe);
    let hdd = rig.folder.path.join("hdd");
    let (keeper, to) = (Arc::clone(&rig.keeper), hdd.clone());
    library.before(lost.last(), move |_| {
        keeper.move_to(&json!(to.to_string_lossy()), &json!("move")).unwrap();
        Soon::until("the copy in the new folder", || to.join(ASIDE).exists());
    });
    assert!(lost.takes_it_all().is_err());
    drop(fs::File::options().write(true).open(&pipe).unwrap());
    super::super::moved(rig);
    assert_eq!((rig.models.cache_dir(), on_disk(rig)), (hdd.clone(), Vec::new()), "nothing is left where it was");
    let _start = lost.machine.plan(&[A]);
    assert_eq!(fs::read(hdd.join(A)).unwrap(), b"lost", "whoever needs it has it");
    assert_eq!(rig.models.downloaded.names().into_iter().collect::<Vec<_>>(), [A, "zz.gguf"]);
}

/// The rest that may happen during the last question.
#[test]
fn nothing_but_the_word_itself_takes_a_copy_that_stands_aside() {
    type During = Box<dyn FnOnce(&mut Said) + Send>;
    let ways = ["silence", "a stop", "the time runs out", "a cell reads it", "there is room by now", "it was written into"];
    for (at, why) in ways.into_iter().enumerate() {
        let lost = Lost::file(&format!("else-{at}"));
        let Machine { rig, library } = &lost.machine;
        let goes_on = Arc::new(AtomicBool::new(true));
        let (stop, clock, cells, disks) =
            (Arc::clone(&goes_on), Arc::clone(&rig.clock), Arc::clone(&rig.cells), Arc::clone(&rig.disks));
        let (path, cache, aside) = (rig.cache.join(A), rig.cache.clone(), rig.cache.join(ASIDE));
        let during: During = match why {
            "silence" => Box::new(|said| said.instead = Some(Vec::new())),
            "a stop" => Box::new(move |_| stop.store(false, Ordering::Relaxed)),
            "the time runs out" => Box::new(move |_| clock.pass(50)),
            "a cell reads it" => Box::new(move |_| cells.held.lock().unwrap().push(path.display().to_string())),
            "there is room by now" => Box::new(move |_| disks.has(&cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 4)))),
            _ => Box::new(move |_| fs::write(aside, b"mine").unwrap()),
        };
        library.before(lost.last(), during);
        let file = rig.cache.join(NEW);
        let patience = Patience { until: rig.clock.monotonic() + 45.0, go_on: &|| goes_on.load(Ordering::Relaxed) };
        let asked = RoomAsked { label: NEW, what: RoomFor::File(&file, 4), patience: &patience };
        let told = rig.keeper.admit(&asked, &|| rig.models.disk_free(), &[&rig.keeper]);
        assert_eq!(told.is_ok(), why == "there is room by now", "{why}: {told:?}");
        assert_eq!(library.questions(), 2, "{why}: it was asked about twice");
        lost.is_whole(&[A.to_string()], why);
    }
}

/// Its name changes between two looks at it. What was written into it in that moment is somebody's, and is not judged anew.
#[test]
fn a_copy_written_into_as_it_changes_its_name_is_not_the_one_that_was_judged() {
    for lost in Lost::kinds("written") {
        let machine = &lost.machine;
        let path = lost.paths().remove(0);
        let disk = machine.rig.models.disks.under(&path).unwrap();
        let none = BTreeSet::new();
        let copy = Candidate::inspect(&machine.rig.keeper, path.clone(), &disk, &none, &BTreeMap::new()).unwrap();
        assert!(copy.lying_at(path.clone(), &disk, &none).is_some(), "negative: nobody touched it");
        let file = if path.is_dir() { path.join("weights.bin") } else { path.clone() };
        fs::write(file, b"mine").unwrap();
        assert!(copy.lying_at(path, &disk, &none).is_none(), "{:?}", lost.names);
    }
}

/// The room is measured for the last time once the copy was looked at, and that takes its time on a slow disk.
#[test]
fn a_copy_written_into_as_the_room_is_measured_for_the_last_time_stays() {
    let lost = Lost::file("measured");
    let (rig, aside) = (&lost.machine.rig, lost.machine.rig.cache.join(ASIDE));
    let free = || {
        if aside.exists() {
            fs::write(&aside, b"mine").unwrap();
        }
        rig.models.disk_free()
    };
    assert!(rig.keeper.make_room(4, NEW, &free).is_err());
    lost.is_whole(&[A.to_string()], "it is somebody's by now");
    assert_eq!(fs::read(rig.cache.join(A)).unwrap(), b"mine");
}

/// A program at work in the folder puts a file of its own there while the folder stands aside.
#[test]
fn a_folder_somebody_put_a_file_into_stays_whole() {
    let lost = Lost::folder("added");
    let mut was = on_disk(&lost.machine.rig);
    let folder = lost.machine.rig.cache.join(Aside::place_of(Path::new(FOLDER)).unwrap());
    lost.machine.library.before(lost.last(), move |_| fs::write(folder.join("zz.txt"), b"mine").unwrap());
    assert!(lost.takes_it_all().is_err());
    was.push(format!("{FOLDER}/zz.txt"));
    lost.is_whole(&was, "every file of it, and theirs");
}

/// Whoever needs the copy while it stands aside waits for nothing: they take its name back themselves, and it is theirs from then on.
#[test]
fn a_start_that_names_a_copy_at_its_last_question_has_it_at_once() {
    let ways = [(Lost::file("start"), A), (Lost::parts("start", vec![S1, SECOND]), S1), (Lost::folder("start"), FOLDER)];
    for (lost, asks) in ways {
        let was = on_disk(&lost.machine.rig);
        let (models, paths) = (Arc::clone(&lost.machine.rig.models), lost.paths());
        let started = Arc::new(Mutex::new(None));
        let plan = Arc::clone(&started);
        lost.machine.library.before(lost.last(), move |_| {
            let files = [asks.to_string()];
            *plan.lock().unwrap() = Some(models.reserve(&files, &BTreeMap::new(), "start", &Wanted::default()).unwrap());
            assert!(paths.iter().all(|path| path.exists()), "the start would find no file");
        });
        assert!(lost.takes_it_all().is_err());
        lost.is_whole(&was, "a start names it");
        drop(started.lock().unwrap().take());
        lost.takes_it_all().unwrap();
        assert_eq!(on_disk(&lost.machine.rig), Vec::<String>::new(), "negative: the start is over");
    }
}

/// Another copy is asked about when a start takes this one up. It does not leave its place at all: the start has been told that the file is there.
#[test]
fn a_copy_taken_up_since_it_was_looked_at_stays_in_its_place() {
    let lost = Lost::parts("taken-up", vec![A, B]);
    let Machine { rig, library } = &lost.machine;
    let was = on_disk(rig);
    let (models, disks, cache) = (Arc::clone(&rig.models), Arc::clone(&rig.disks), rig.cache.clone());
    let started = Arc::new(Mutex::new(None));
    let plan = Arc::clone(&started);
    library.before(3, move |said| {
        said.lost.insert(A.into(), (Unpaired::Needed.word(), vec!["box:c1"]));
        // The second alone would make the room by now.
        disks.has(&cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 4)));
        *plan.lock().unwrap() = Some(models.reserve(&[B.to_string()], &BTreeMap::new(), "start", &Wanted::default()).unwrap());
    });
    assert!(lost.takes_it_all().is_err());
    assert_eq!(library.questions(), 3, "it stood aside for a last question of its own");
    lost.is_whole(&was, "one is named by an assembly, and the other by a start");
    drop(started.lock().unwrap().take());
    lost.takes_it_all().unwrap();
    assert_eq!(on_disk(rig), [A], "negative: the start is over");
}

/// A cell comes to read a folder as its files go. What is left of it is no whole model: it lies under the model's name, as anything that is not the
/// scout's does, and no record lets the next clean-up or the next copy of the model take it.
#[test]
fn what_is_left_of_a_folder_that_went_by_half_has_its_name_and_is_on_no_record() {
    let lost = Lost::folder("half");
    let rig = &lost.machine.rig;
    let first = [FOLDER, "fold/.caravan-leaving-x"].map(|place| rig.cache.join(place).join("config.json"));
    let folder = rig.cache.join(FOLDER).display().to_string();
    let reads = move || if first.iter().any(|file| file.exists()) { Vec::new() } else { vec![folder.clone()] };
    *rig.cells.by_now.lock().unwrap() = Some(Box::new(reads));
    assert!(lost.takes_it_all().is_err());
    assert_eq!(on_disk(rig), [format!("{FOLDER}/weights.bin")]);
    assert_eq!(rig.written_down(), Vec::<String>::new());
}

/// A controller of today asks again after the seconds it names; one of before waits.
#[test]
fn a_group_that_names_a_copy_at_its_last_question_has_it_at_once() {
    for within in [None, Some(5.0)] {
        let machine = Machine::new("leaving-group");
        let work = work_of(&machine.rig, "work");
        CacheKeeper::pair(&machine.rig.keeper, &machine.rig.work);
        let path = work.join(A);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"lost").unwrap();
        machine.rig.work_models.downloaded.add(&path);
        machine.rig.disks.has(&work, Some(disk_at("/data", ModelFetcher::LEFT_FREE)));
        machine.library.lost(A, FIRST, &[]);
        let (shelf, held) = (Arc::clone(&machine.rig.work), path.clone());
        machine.library.before(2, move |_| {
            let answer = shelf.hold_and_bring("c1", &[A.to_string()], Some(&json!({A: {"size": 4}})), within).unwrap();
            assert_eq!(answer["needBytes"], 0, "it is here: nothing comes over the network");
            assert!(held.exists());
        });
        assert!(super::super::asks_room(&machine.rig, NEW, 4, &|| machine.rig.models.disk_free()).is_err());
        assert_eq!(machine.library.questions(), 2);
        assert_eq!(fs::read(&path).unwrap(), b"lost", "the group holds it");
    }
}

/// Somebody puts a file of their own at the name while it is free. It is not the scout's: neither to write over, nor to keep on its record.
#[test]
fn a_file_that_came_under_the_name_meanwhile_is_left_alone() {
    for word in [Unpaired::Needed, Unpaired::GoesFirst] {
        let lost = Lost::file("another");
        let Machine { rig, library } = &lost.machine;
        let theirs = rig.cache.join(A);
        library.before(lost.last(), move |said| {
            fs::write(theirs, b"theirs").unwrap();
            said.lost.insert(A.into(), (word.word(), Vec::new()));
        });
        assert!(lost.takes_it_all().is_err(), "their file took the room, whatever became of the copy");
        assert_eq!(fs::read(rig.cache.join(A)).unwrap(), b"theirs", "{word:?}");
        assert!(!rig.models.downloaded.has(&rig.cache.join(A)), "{word:?}: the next clean-up would take it");
        if word == Unpaired::GoesFirst {
            assert_eq!(on_disk(rig), [A], "the copy went, and only it");
            continue;
        }
        assert_eq!((fs::read(rig.cache.join(ASIDE)).unwrap(), rig.written_down()), (b"lost".to_vec(), vec![ASIDE.to_string()]));
        assert_eq!(rig.models.footprint(), 4, "it is the scout's, and its room is counted");
        fs::remove_file(rig.cache.join(A)).unwrap();
        lost.machine.stays(A, "the name is free again");
        lost.is_whole(&[A.to_string()], "back under its name");
    }
}

/// Two starts come at once, and one copy gives room to both. The second looked at a shelf with the copy aside, and said that there was no room.
#[test]
fn a_copy_that_stands_aside_for_one_who_asks_for_room_is_not_missed_by_another() {
    let lost = Lost::file("two");
    let (go_on, waits) = std::sync::mpsc::channel::<()>();
    let is_asked = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&is_asked);
    lost.machine.library.before(lost.last(), move |_| {
        asked.store(true, Ordering::Relaxed);
        waits.recv_timeout(Duration::from_secs(20)).unwrap();
    });
    std::thread::scope(|both| {
        let first = both.spawn(|| lost.takes_it_all());
        Soon::until("the last question of the first", || is_asked.load(Ordering::Relaxed));
        let second = both.spawn(|| lost.takes_it_all());
        let gave_up = (0..60).any(|_| {
            std::thread::sleep(Duration::from_millis(5));
            second.is_finished()
        });
        go_on.send(()).unwrap();
        assert_eq!((first.join().unwrap(), second.join().unwrap()), (Ok(()), Ok(())), "without waiting: {gave_up}");
    });
    assert_eq!(on_disk(&lost.machine.rig), Vec::<String>::new());
}

/// Nothing goes from under its name before both names are on the disk's own record: a scout that ends there would not know what lies aside.
#[test]
fn a_copy_whose_other_name_cannot_be_written_down_stays() {
    let lost = Lost::file("unwritten");
    let in_its_way = lost.machine.rig.cache.join(".caravan-downloads.json.new");
    fs::create_dir(&in_its_way).unwrap();
    assert!(lost.takes_it_all().is_err());
    assert_eq!(lost.machine.library.questions(), 1, "there is nothing to ask the last question about");
    lost.is_whole(&[A.to_string()], "the record cannot be written");
    fs::remove_dir(in_its_way).unwrap();
    lost.takes_it_all().unwrap();
    assert_eq!(on_disk(&lost.machine.rig), Vec::<String>::new(), "negative: it can");
}

/// What the machine says of its disk meanwhile: the copy is the scout's, by its own name.
#[test]
fn a_copy_that_stands_aside_is_counted_and_shown_by_its_name() {
    let lost = Lost::file("shown");
    let (keeper, seen) = (Arc::clone(&lost.machine.rig.keeper), Arc::new(Mutex::new(None)));
    let says = Arc::clone(&seen);
    lost.machine.library.before(lost.last(), move |_| {
        let row = keeper.work_inventory().remove(0);
        *says.lock().unwrap() =
            Some((row["files"].clone(), row["bytes"].clone(), keeper.models.footprint(), keeper.foreign_files().len()));
    });
    lost.takes_it_all().unwrap();
    assert_eq!(*seen.lock().unwrap(), Some((json!([A]), json!(4), 4, 0)));
}
