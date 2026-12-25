//! A model in parts is one model (issue #763): with one part gone an engine loads nothing, and the rest only takes the room. The parts no library has go
//! together or stay together, by whatever is known of any of them. A part the library has goes by itself: the next start brings it again.

use super::leaving_tests::{Lost, SECOND, on_disk};
use super::*;
use crate::models::Patience;
use crate::models::leaving::Aside;
use crate::models::reservations::{RoomAsked, RoomFor};

const PARTS: [&str; 2] = [S1, SECOND];

/// The room asked for, the bytes somebody frees while the last question is asked, and whether the model goes.
const NEEDS: [(u64, u64, bool); 6] = [(4, 0, true), (5, 0, true), (8, 0, true), (8, 4, true), (8, 7, true), (8, 8, false)];

#[test]
fn a_model_in_parts_goes_whole_or_stays_whole_whatever_room_is_needed() {
    for (need, freed, goes) in NEEDS {
        let lost = Lost::parts(&format!("whole-{need}-{freed}"), PARTS.to_vec());
        let Machine { rig, library } = &lost.machine;
        let was = on_disk(rig);
        let told = lost.machine.estimate(need);
        assert_eq!(lost.machine.goes(need), PARTS.map(|part| (part.to_string(), json!("gone"))), "{need}");
        assert_eq!((&told["candidateBytes"], &told["removeCount"]), (&json!(8), &json!(2)), "{need}");
        let (disks, cache) = (Arc::clone(&rig.disks), rig.cache.clone());
        library.before(lost.last(), move |_| disks.has(&cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + freed))));
        let asked = library.questions();
        lost.machine.needs(need).unwrap();
        if goes {
            assert_eq!((on_disk(rig), rig.written_down()), (Vec::new(), Vec::new()), "for {need}, {freed} came free");
        } else {
            lost.is_whole(&was, "there is room by now");
        }
        assert_eq!(library.questions() - asked, lost.last(), "each part is asked about, and once more as it is to go");
    }
}

/// The bytes that would go for a file of 4 bytes, by the count a start is refused by.
fn most(machine: &Machine) -> u128 {
    let (keeper, disk) = (&machine.rig.keeper, disk_at("/data", ModelFetcher::LEFT_FREE));
    let patience = Patience { until: machine.rig.clock.monotonic() + 45.0, go_on: &|| true };
    let pins = CacheKeeper::pins(&[keeper], &BTreeSet::new());
    let copies = keeper.looked_at(&[keeper], &disk, &pins, &patience).unwrap();
    CacheKeeper::most(&copies, &[keeper], &disk, &BTreeSet::new())
}

/// Whatever keeps one part of it keeps the parts no library has, whichever of them it is.
#[test]
fn a_part_that_stays_keeps_the_others() {
    type Keeps = fn(&Machine, &'static str, PathBuf);
    let ways: [(&str, Keeps); 9] = [
        ("an assembly names it", |machine, part, _| machine.library.lost(part, Unpaired::Needed.word(), &["box:c1"])),
        ("nobody can tell of it", |machine, part, _| machine.library.lost(part, Unpaired::Unknown.word(), &[])),
        ("it lies in another folder of the library", |machine, part, _| machine.library.lost(part, Unpaired::Moved.word(), &[])),
        ("there is no word on it", |machine, part, _| {
            machine.library.change(|said| said.lost.remove(part));
        }),
        ("a cell reads it", |machine, _, path| machine.rig.cells.held.lock().unwrap().push(path.display().to_string())),
        ("it is somebody's own", |machine, _, path| machine.rig.models.downloaded.forget(&path)),
        ("the library has it, and a cell reads it", |machine, part, path| {
            machine.library.has(part, b"lost", "one");
            machine.rig.cells.held.lock().unwrap().push(path.display().to_string());
        }),
        ("the library has it, and somebody wrote into it since it came", |machine, part, path| {
            machine.library.has(part, b"lost", "one");
            machine.marked(&path, "one");
            fs::write(path, b"mine, and longer").unwrap();
        }),
        ("a folder has its name", |machine, _, path| {
            machine.rig.models.downloaded.forget(&path);
            fs::remove_file(&path).unwrap();
            fs::create_dir(&path).unwrap();
        }),
    ];
    for (at, (why, keeps)) in ways.into_iter().enumerate() {
        for part in PARTS {
            let lost = Lost::parts(&format!("kept-{at}"), PARTS.to_vec());
            let machine = &lost.machine;
            let other = PARTS.into_iter().find(|name| *name != part).unwrap();
            keeps(machine, part, machine.rig.cache.join(part));
            let was = (on_disk(&machine.rig), machine.rig.written_down());
            assert_eq!(most(machine), 0, "{part}, {why}: a start is told of room it will not have");
            let told = machine.estimate(4);
            assert_eq!((&told["candidates"], &told["possible"]), (&json!([]), &json!(false)), "{part}, {why}");
            machine.stays(other, why);
            assert_eq!((on_disk(&machine.rig), machine.rig.written_down()), was, "{part}, {why}");
        }
    }
}

/// The same found out only at the last question: by then both parts stand aside.
#[test]
fn a_part_that_comes_to_stay_at_the_last_question_keeps_the_others() {
    type During = fn(&Machine) -> Box<dyn FnOnce(&mut Said) + Send>;
    let ways: [(&str, During); 4] = [
        ("an assembly was saved", |_| {
            Box::new(|said| {
                said.lost.insert(SECOND.into(), (Unpaired::Needed.word(), vec!["box:c1"]));
            })
        }),
        ("the library falls silent", |_| Box::new(|said| said.instead = Some(Vec::new()))),
        ("a cell reads the second", |machine| {
            let (cells, path) = (Arc::clone(&machine.rig.cells), machine.rig.cache.join(SECOND));
            Box::new(move |_| cells.held.lock().unwrap().push(path.display().to_string()))
        }),
        ("somebody wrote into the second", |machine| {
            let path = machine.rig.cache.join("org/s/q4/.caravan-leaving-s-00002-of-00002.gguf");
            Box::new(move |_| fs::write(path, b"mine").unwrap())
        }),
    ];
    for (at, (why, during)) in ways.into_iter().enumerate() {
        for need in [4, 8] {
            let lost = Lost::parts(&format!("late-{at}-{need}"), PARTS.to_vec());
            let was = on_disk(&lost.machine.rig);
            lost.machine.library.before(lost.last(), during(&lost.machine));
            assert!(lost.machine.needs(need).is_err(), "{why}");
            assert_eq!(lost.machine.library.questions(), lost.last(), "{why}");
            lost.is_whole(&was, why);
        }
    }
}

/// The next start brings again what the library has: such a part neither keeps the others, nor goes with them.
#[test]
fn a_part_the_library_has_goes_by_itself() {
    let machine = |name: &str, bytes: &'static [u8]| {
        let lost = Lost::parts(name, PARTS.to_vec());
        lost.machine.library.has(SECOND, bytes, "one");
        lost.machine
    };
    let again = machine("again", b"lost");
    assert_eq!(again.goes(4), [(S1.to_string(), json!("gone"))]);
    again.needs(4).unwrap();
    assert_eq!(on_disk(&again.rig), [SECOND], "it is as good as any other copy of what the library has");
    let again = machine("again-both", b"lost");
    assert_eq!(again.goes(8), [(S1.to_string(), json!("gone")), (SECOND.to_string(), Value::Null)]);
    again.needs(8).unwrap();
    assert_eq!(on_disk(&again.rig), Vec::<String>::new());
    let replaced = machine("replaced", b"your");
    assert_eq!(replaced.goes(4), [(SECOND.to_string(), json!("other"))], "it goes first, as any copy the library replaced");
    assert_eq!(replaced.goes(8), [(SECOND.to_string(), json!("other")), (S1.to_string(), json!("gone"))]);
    // It is written into while the last question about the first is asked: whose the model is now, nobody can tell.
    let changed = machine("again-changed", b"lost");
    let path = changed.rig.cache.join(SECOND);
    changed.library.before(3, move |_| fs::write(path, b"mine").unwrap());
    changed.stays(S1, "the other part of it is somebody's own by now");
    assert_eq!(changed.library.questions(), 3);
}

/// The library's word on a part changes between the look and its own last question. By now it is one of those nobody can tell of.
#[test]
fn a_part_that_was_to_go_by_itself_and_stays_keeps_the_others() {
    let machine = |name: &str| {
        let machine = Machine::new(name);
        machine.copy(S1, b"lost the most", None);
        machine.library.lost(S1, FIRST, &[]);
        machine.copy(SECOND, b"mine", None);
        machine.library.has(SECOND, b"your", "one");
        machine
    };
    let changes = machine("late-alone");
    changes.library.before(3, |said| said.files.get_mut(SECOND).unwrap().word = Some(Unpaired::Unknown.word()));
    assert!(changes.needs(5).is_err());
    assert_eq!(on_disk(&changes.rig), [S1, SECOND], "the first alone would make the room");
    let same = machine("late-alone-same");
    same.needs(5).unwrap();
    assert_eq!(on_disk(&same.rig), Vec::<String>::new(), "negative: it says the same");
}

/// A part that only begins as the library's file does may turn out to be any file, and what it is decides over the part no library has too: it is read
/// to its end before that one goes, needed for the room or not.
#[test]
fn a_part_that_only_begins_as_the_librarys_is_read_before_the_others_go() {
    /// What is left of the model once there is room for 4 bytes, and for 5 with an ordinary copy beside it.
    type Left = [&'static [&'static str]; 2];
    // What the library has under the name of the second, the word on a copy of another file, and whether it can be read.
    let ways: [(&str, &[u8], &str, bool, Left); 4] = [
        ("its end is another, and nobody can tell", b"loss", "unknown", true, [&PARTS, &PARTS]),
        ("its end is another, and it may go", b"loss", FIRST, true, [&[S1], &[]]),
        ("it is the same to its end", b"lost", FIRST, true, [&[SECOND], &[]]),
        ("nobody could read it to its end", b"lost", FIRST, false, [&PARTS, &PARTS]),
    ];
    for (at, (why, bytes, word, reads, left)) in ways.into_iter().enumerate() {
        for (need, beside, left) in [(4, None, left[0]), (5, Some(C), left[1])] {
            let Lost { machine, .. } = Lost::parts(&format!("begun-{at}-{need}"), PARTS.to_vec());
            machine.library.has(SECOND, bytes, "one");
            machine.library.change(|said| {
                said.files.get_mut(SECOND).unwrap().word = Some(word);
                said.read_as = (!reads).then(|| (false, StandIn::answer("500 Server Error", b"")));
            });
            if let Some(rel) = beside {
                machine.brought(rel, b"same", "one", Some(1));
            }
            let (told, named) = (machine.estimate(need), machine.goes(need));
            let stays: Vec<_> = PARTS.into_iter().filter(|part| named.iter().all(|(name, _)| name != part)).collect();
            assert_eq!((&told["possible"], stays), (&json!(left != PARTS), left.to_vec()), "for {need}, {why}: the estimate");
            assert_eq!(machine.needs(need).is_ok(), left != PARTS, "for {need}, {why}");
            let stays: Vec<_> = beside.into_iter().chain(left.iter().copied()).collect();
            assert_eq!(on_disk(&machine.rig), stays, "for {need}, {why}");
        }
    }
}

/// A part the library has a file for goes by itself, whatever keeps the others. To read one to its end takes minutes: that is done where its own room or
/// a part no library has hangs on it, and nowhere else.
#[test]
fn a_part_the_library_has_is_read_only_where_something_hangs_on_it() {
    /// What the library has of the first part, if it has a file for it.
    type First = Option<&'static [u8]>;
    // The word on a copy of the first that is another file, or has none; how much is read, and what is left once there is room for 4 bytes. The second
    // only begins as the library's.
    let ways: [(&str, First, &str, usize, &str); 3] = [
        ("the first goes", Some(b"lost"), FIRST, 1, SECOND),
        ("the first stays", Some(b"loss"), "unknown", 2, S1),
        ("an assembly needs the first", None, "needed", 1, S1),
    ];
    for (at, (why, first, word, read, left)) in ways.into_iter().enumerate() {
        let Lost { machine, .. } = Lost::parts(&format!("hangs-{at}"), PARTS.to_vec());
        machine.library.has(SECOND, b"lost", "one");
        machine.library.lost(S1, word, &[]);
        if let Some(bytes) = first {
            machine.library.has(S1, bytes, "one");
            machine.library.change(|said| said.files.get_mut(S1).unwrap().word = Some(word));
        }
        machine.needs(4).unwrap();
        assert_eq!((on_disk(&machine.rig), machine.library.read_whole()), (vec![left.to_string()], read), "{why}");
    }
    let Lost { machine, .. } = Lost::parts("hangs-on-nothing", PARTS.to_vec());
    machine.library.has(SECOND, b"lost", "one");
    machine.copy(B, b"mine", None);
    machine.library.has(B, b"mine and more", "one");
    machine.needs(4).unwrap();
    assert_eq!(
        (on_disk(&machine.rig), machine.library.read_whole()),
        (PARTS.map(String::from).to_vec(), 0),
        "another copy makes the room"
    );
}

/// A model goes by the latest run of any part of it, and stands in the list where that puts it, its parts beside one another or not.
#[test]
fn a_model_in_parts_goes_by_its_latest_run() {
    let machine = Machine::new("parts-order");
    for (rel, last) in [(S1, Some(1)), (B, Some(3)), (SECOND, Some(5)), (C, Some(7))] {
        machine.copy(rel, b"lost", last);
        machine.library.lost(rel, FIRST, &[]);
    }
    let names = |need: u64| machine.goes(need).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(
        (names(4), names(8), names(16)),
        (vec![B.into()], vec![B.into(), S1.into(), SECOND.into()], [B, S1, SECOND, C].map(String::from).to_vec())
    );
    machine.needs(8).unwrap();
    assert_eq!(on_disk(&machine.rig), [C]);
}

/// The library has the model anew in three parts, and a cell runs it. The two parts of before are another set, and go.
#[test]
fn a_model_cut_in_another_number_of_parts_is_another_set() {
    let lost = Lost::parts("cut-anew", PARTS.to_vec());
    let machine = &lost.machine;
    let now = "org/s/q4/s-00001-of-00003.gguf";
    let read = machine.copy(now, b"lost", None);
    machine.library.has(now, b"lost", "one");
    machine.rig.cells.held.lock().unwrap().push(read.display().to_string());
    machine.needs(4).unwrap();
    assert_eq!(on_disk(&machine.rig), [now]);
}

/// The answer on the second part does not come. It may let both go, so there is no word on the room yet: whoever can wait asks again.
#[test]
fn parts_that_wait_for_the_answer_on_another_are_room_nobody_can_tell_of() {
    let lost = Lost::parts("open", PARTS.to_vec());
    let Machine { rig, library } = &lost.machine;
    let failed = StandIn::answer("500 Server Error", b"");
    library.before(2, move |said| said.instead = Some(failed));
    let patience = Patience { until: rig.clock.monotonic() + 45.0, go_on: &|| true };
    let file = rig.cache.join(NEW);
    let ask = |bytes: u64| {
        let asked = RoomAsked { label: NEW, what: RoomFor::File(&file, bytes), patience: &patience };
        rig.keeper.admit(&asked, &|| rig.models.disk_free(), &[&rig.keeper])
    };
    assert!(ask(8).unwrap_err().open, "both would make the room");
    library.change(|said| said.instead = None);
    let failed = StandIn::answer("500 Server Error", b"");
    library.before(2, move |said| said.instead = Some(failed));
    assert!(!ask(9).unwrap_err().open, "not even both would");
    library.change(|said| said.instead = None);
    // An assembly needs the first: whatever is said of the second, it is not the room of both. The library may have it, and it goes by itself then.
    library.lost(S1, Unpaired::Needed.word(), &["box:c1"]);
    for (need, open) in [(8, false), (4, true)] {
        let failed = StandIn::answer("500 Server Error", b"");
        library.before(2, move |said| said.instead = Some(failed));
        assert_eq!(ask(need).unwrap_err().open, open, "{need}");
        library.change(|said| said.instead = None);
    }
    library.lost(S1, FIRST, &[]);
    assert!(ask(8).is_ok(), "negative: it answers");
}

/// Two models are to go for the room, and a cell takes up a part of the second as the first is asked about for the last time.
#[test]
fn a_model_does_not_go_for_nothing() {
    let lost = Lost::parts("for-nothing", vec![A, S1, SECOND]);
    let (machine, was) = (&lost.machine, on_disk(&lost.machine.rig));
    let (cells, path) = (Arc::clone(&machine.rig.cells), machine.rig.cache.join(SECOND));
    machine.library.before(4, move |_| cells.held.lock().unwrap().push(path.display().to_string()));
    assert!(machine.needs(8).is_err());
    assert_eq!(machine.library.questions(), 4, "nothing but the first is asked about again");
    lost.is_whole(&was, "it does not make the room alone, nor with the half nobody reads");
    machine.rig.cells.held.lock().unwrap().clear();
    machine.needs(8).unwrap();
    assert_eq!(on_disk(&machine.rig), Vec::<String>::new(), "negative: the cell is gone");
}

/// Somebody has a file by the name the second is to stand aside under.
#[test]
fn a_part_that_cannot_stand_aside_keeps_the_others_in_their_places() {
    let lost = Lost::parts("not-aside", PARTS.to_vec());
    let machine = &lost.machine;
    let theirs = machine.rig.put(&Aside::place_of(Path::new(SECOND)).unwrap().display().to_string(), b"theirs");
    let was = on_disk(&machine.rig);
    assert!(machine.needs(8).is_err());
    assert_eq!(machine.library.questions(), 2, "there is nothing to ask the last question about");
    lost.is_whole(&was, "neither goes");
    fs::remove_file(theirs).unwrap();
    machine.needs(8).unwrap();
    assert_eq!(on_disk(&machine.rig), Vec::<String>::new(), "negative: the name is free");
}

/// The list says of a part what keeps it: its own word would promise that it goes.
#[test]
fn the_list_says_of_every_part_what_keeps_the_model() {
    let row = |machine: &Machine| {
        let rows = machine.estimate(4)["unpaired"].as_array().unwrap().clone();
        let said = |row: &Value| {
            (row["file"].as_str().unwrap().to_string(), row["word"].clone(), row["neededBy"].clone(), row["inUse"].clone())
        };
        rows.iter().map(said).collect::<Vec<_>>()
    };
    let both = |word: &str, by: Value, in_use: bool| PARTS.map(|part| (part.to_string(), json!(word), by.clone(), json!(in_use)));
    let lost = Lost::parts("told", PARTS.to_vec());
    assert_eq!(row(&lost.machine), both(FIRST, json!([]), false));
    lost.machine.library.lost(SECOND, Unpaired::Needed.word(), &["box:c1"]);
    assert_eq!(row(&lost.machine), both("needed", json!(["box:c1"]), false));
    lost.machine.library.change(|said| said.lost.remove(SECOND));
    assert_eq!(
        row(&lost.machine),
        both("unknown", json!([]), false)[..1],
        "nobody can tell of the second, which the list does not name"
    );
    lost.machine.library.lost(SECOND, FIRST, &[]);
    let read = lost.machine.rig.cache.join(SECOND).display().to_string();
    lost.machine.rig.cells.held.lock().unwrap().push(read);
    assert_eq!(row(&lost.machine), both(FIRST, json!([]), true), "a cell reads one part of it");
}
