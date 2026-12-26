//! What a start does with the copy it finds here when the library's file is another one. A library whose disk held half a model, or that had lost a file of it, once
//! took the machine's whole copy with it at the next start: every row of that table is a case here.

use super::super::{RECORD, S2};
use super::*;

/// The library's file as the controller names it to a start, by its size.
fn hinted(rel: &str, size: usize) -> Value {
    json!({ rel: {"path": format!("/not/here/{rel}"), "size": size} })
}

/// The model folder, as the controller names it to a start.
fn hinted_folder() -> Value {
    json!({ FOLDER: {"path": format!("/not/here/{FOLDER}"), "dir": true} })
}

impl Machine {
    /// The same, with room for a model beside the one that is here.
    fn with_room(self) -> Self {
        self.rig.disks.has(&self.rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 4096)));
        self
    }

    /// A start of an assembly that reads `rel` and keeps its copies, or not: where it reads the model.
    fn starts(&self, rel: &str, keeps: bool, hints: &Value) -> Result<PathBuf, AppError> {
        self.starts_as(rel, keeps, hints, &Caller::always("c1"))
    }

    /// The same for `caller`.
    fn starts_as(&self, rel: &str, keeps: bool, hints: &Value, caller: &Caller) -> Result<PathBuf, AppError> {
        let places = self.rig.models.fetch_all(&[rel.to_string()], keeps, caller, Some(hints))?;
        Ok(PathBuf::from(&places[0]))
    }

    /// What a start of an assembly that keeps its copies is told of the model it reads.
    fn told(&self, rel: &str, hints: &Value) -> Vec<String> {
        let caller = Caller::always("c1");
        self.starts_as(rel, true, hints, &caller).unwrap();
        caller.told.lines()
    }

    /// The library has another file under the name: of these bytes, with this word on a copy.
    fn has_another(&self, rel: &str, bytes: &[u8], word: Option<&'static str>, settled: bool) {
        let file = File { bytes: bytes.to_vec(), mark: "two".into(), word, settled, ..File::default() };
        self.library.change(|said| said.files.insert(rel.to_string(), file));
    }

    /// Every file under the cache's folder but the scout's record of them, each by its name: what a start left half way is among them.
    fn lies(&self) -> Vec<String> {
        let names = Resolved::of(&self.rig.cache);
        let mut files: Vec<String> = crate::models::files::Walk::files_with_sizes(&names)
            .into_iter()
            .map(|(path, _)| path.strip_prefix(&names).unwrap().display().to_string())
            .filter(|name| name != RECORD)
            .collect();
        files.sort();
        files
    }
}

/// The rows of a model that is one file. The machine has no room to spare: a copy that stays asks for none.
#[test]
fn a_start_reads_its_own_whole_copy_while_the_library_has_no_whole_one() {
    let whole = b"the whole model";
    let unproven = |bytes: &[u8]| File { bytes: bytes.to_vec(), mark: "two".into(), word: Some("unknown"), ..File::default() };
    let cases = [
        ("cut in half", 7, Some(unproven(b"the who"))),
        ("still being written", 24, Some(File { written: true, ..unproven(b"the whole model and more") })),
        ("a controller of before", 7, Some(File { word: None, ..unproven(b"the who") })),
        ("gone since the start began", 7, None),
        ("the same bytes, put there a moment ago", 15, Some(File { written: true, ..unproven(whole) })),
        ("as long, and room alone", 15, Some(unproven(&[0; 15]))),
        ("as long, and one byte is another", 15, Some(unproven(b"the whole madel"))),
        ("as long, and proves itself whole", 15, Some(File { word: Some(FIRST), ..unproven(b"the other model") })),
        ("as long, and a piece of it does not read", 15, Some(File { unread: true, ..unproven(whole) })),
        ("as long, from a controller of before", 15, Some(File { word: None, ..unproven(whole) })),
    ];
    for (at, (why, size, there)) in cases.into_iter().enumerate() {
        for keeps in [true, false] {
            let machine = Machine::new(&format!("start-stays-{at}-{keeps}"));
            let copy = machine.copy(A, whole, None);
            machine.library.change(|said| said.files.extend(there.clone().map(|file| (A.to_string(), file))));
            assert_eq!(machine.starts(A, keeps, &hinted(A, size)).unwrap(), copy, "{why}, keeps copies: {keeps}");
            assert_eq!(fs::read(&copy).unwrap(), whole, "{why}, keeps copies: {keeps}");
            assert_eq!((machine.library.read_whole(), machine.lies()), (0, vec![A.to_string()]), "{why}: nothing was brought");
        }
    }
    for hints in [json!({}), hinted(A, 0)] {
        let machine = Machine::new(&format!("start-no-file-{}", hints.as_object().unwrap().len()));
        let copy = machine.copy(A, whole, None);
        assert_eq!(machine.starts(A, true, &hints).unwrap(), copy, "no such file, or an empty one: {hints}");
        assert_eq!(fs::read(&copy).unwrap(), whole, "{hints}");
    }
}

/// It is told that the copy here is not the library's file, that the assembly runs from it, and what to do for the library's own.
#[test]
fn a_start_is_told_of_the_copy_it_reads_when_the_library_has_another() {
    let machine = Machine::new("start-told");
    let copy = machine.copy(A, b"the whole model", None);
    machine.has_another(A, b"the who", Some("unknown"), false);
    let one_goes = machine.rig.models.shelf.one_goes;
    let words = format!(
        "{A}: the copy here is not the library's file (15 bytes, not 7), and the library's own is not known to be whole — the assembly runs from the copy here. \
         If the library's is the one to run, delete this copy {one_goes}: {}",
        copy.display()
    );
    assert_eq!(machine.told(A, &hinted(A, 7)), [words]);
    assert_eq!(machine.told(A, &hinted(A, 15)), [""; 0], "it is the library's own file");

    let stopped = Caller::new("c1", Wanted::while_it(|| false));
    machine.starts_as(A, true, &hinted(A, 7), &stopped).unwrap_err();
    assert_eq!(stopped.told.lines(), [""; 0], "nothing runs from it");
}

/// Whoever followed the advice to delete the copy where the library has no other file that lies there for good could lose the last one.
#[test]
fn a_start_tells_nobody_to_delete_a_copy_the_library_may_not_bring_again() {
    let whole = b"the whole model";
    let another = |bytes: &[u8]| File { bytes: bytes.to_vec(), mark: "two".into(), word: Some("unknown"), ..File::default() };
    let cases = [
        ("no such file", None, "the library does not have all of it"),
        (
            "being written",
            Some(File { written: true, ..another(b"the who") }),
            "the library's own was written less than ten minutes ago",
        ),
        (
            "a piece of it does not read",
            Some(File { unread: true, ..another(whole) }),
            "the library did not say whether its own is whole",
        ),
    ];
    for (at, (why, there, words)) in cases.into_iter().enumerate() {
        let machine = Machine::new(&format!("start-no-advice-{at}"));
        let copy = machine.copy(A, whole, None);
        machine.library.change(|said| said.files.extend(there.map(|file| (A.to_string(), file))));
        let caller = Caller::always("c1");
        machine.starts_as(A, false, &hinted(A, 7), &caller).unwrap();
        let end = format!("and {words} — the assembly runs from the copy here: {}", copy.display());
        assert!(matches!(&caller.told.lines()[..], [line] if line.ends_with(&end)), "{why}: {:?}", caller.told.lines());
    }
}

#[test]
fn a_start_brings_the_library_s_newer_file_once_it_is_known_to_be_whole() {
    for (name, word, settled) in [("whole", Some(FIRST), false), ("settled", Some("unknown"), true)] {
        for keeps in [true, false] {
            let machine = Machine::new(&format!("start-newer-{name}-{keeps}")).with_room();
            let copy = machine.brought(A, b"the old model", "one", None);
            machine.has_another(A, b"the new model, longer", word, settled);
            assert_eq!(machine.starts(A, keeps, &hinted(A, 21)).unwrap(), copy, "{name}");
            assert_eq!(fs::read(&copy).unwrap(), b"the new model, longer", "{name}");
            assert_eq!(machine.lies(), [A], "{name}: nothing is left half way");
            assert!(machine.rig.models.downloaded.has(&copy), "{name}");
            assert_eq!(machine.marks().get(A).map(String::as_str), Some("two"), "{name}: known as the library's file of now");
        }
    }
}

/// Nothing here to lose: the start is as it was before the library was asked. A part that lies here without the rest of its model is a copy no less, and gives way only to the library's whole one.
#[test]
fn a_start_with_no_whole_copy_here_brings_what_the_library_has() {
    let machine = Machine::new("start-none").with_room();
    machine.has_another(A, b"half", Some("unknown"), false);
    let copy = machine.starts(A, true, &hinted(A, 4)).unwrap();
    assert_eq!((fs::read(copy).unwrap(), machine.library.questions()), (b"half".to_vec(), 0));

    for (word, read) in [("unknown", "one"), (FIRST, "first")] {
        let parts = Machine::new(&format!("start-half-{word}")).with_room();
        parts.copy(S1, b"one", None);
        parts.has_another(S1, b"first", Some(word), false);
        parts.has_another(S2, b"second", Some(word), false);
        let first = parts.starts(S1, true, &hinted(S1, 5)).unwrap();
        assert_eq!(fs::read_to_string(first).unwrap(), read, "the library's word on the first part: {word}");
        assert_eq!(fs::read(parts.rig.cache.join(S2)).unwrap(), b"second", "{word}: what is missing comes");
    }
}

/// "The library is silent, the copy is here": the start does not wait long for it.
#[test]
fn a_silent_library_does_not_hold_a_start_that_has_its_copy() {
    let machine = Machine::new("start-silent");
    let copy = machine.copy(A, b"the whole model", None);
    machine.has_another(A, b"the who", Some("unknown"), false);
    let hang = machine.hangs_at(1);
    assert_eq!(machine.starts(A, true, &hinted(A, 7)).unwrap(), copy);
    assert_eq!(machine.library.controller.asked().len(), 1, "nobody is asked again");
    hang.was_left();

    let slow = Machine::new("start-slow");
    let parts: Vec<String> = (1..=9).map(|at| format!("org/m/m-0000{at}-of-00009.gguf")).collect();
    for part in &parts {
        slow.copy(part, b"old", None);
        slow.has_another(part, b"newer", Some(FIRST), false);
    }
    slow.library.change(|said| said.slow = Some((Arc::clone(&slow.rig.clock), 4)));
    let since = slow.rig.clock.monotonic();
    slow.starts(&parts[0], true, &hinted(&parts[0], 5)).unwrap();
    assert!(slow.rig.clock.monotonic() - since <= 14.0, "all the questions together have ten seconds");
    assert_eq!(slow.lies(), parts);
    assert_eq!(fs::read(slow.rig.cache.join(&parts[0])).unwrap(), b"old", "what was not asked in time is not known");
}

/// The parts of a model give way together or stay together: a new first part with an old second one is no model.
#[test]
fn the_parts_of_a_model_give_way_only_when_the_library_has_all_of_them_whole() {
    let cases: [(&str, Option<Option<&'static str>>); 3] =
        [("the second is gone", None), ("the second is cut", Some(Some("unknown"))), ("all are whole", Some(Some(FIRST)))];
    for (at, (why, second)) in cases.into_iter().enumerate() {
        let machine = Machine::new(&format!("start-parts-{at}")).with_room();
        machine.copy(S1, b"old1", None);
        machine.copy(S2, b"old2", None);
        machine.has_another(S1, b"newer1", Some(FIRST), false);
        if let Some(word) = second {
            machine.has_another(S2, b"newer2", word, false);
        }
        machine.starts(S1, true, &hinted(S1, 6)).unwrap();
        let read = [S1, S2].map(|part| String::from_utf8(fs::read(machine.rig.cache.join(part)).unwrap()).unwrap());
        assert_eq!(read, if second == Some(Some(FIRST)) { ["newer1", "newer2"] } else { ["old1", "old2"] }, "{why}");
        assert_eq!(machine.lies(), [S1, S2], "{why}");
    }
}

/// A start may name a later part beside the first: the two are one model still, whichever it names first.
#[test]
fn a_start_that_names_two_parts_of_a_model_changes_both_or_none() {
    let hints = json!({ S1: {"path": "/not/here/1", "size": 6}, S2: {"path": "/not/here/2", "size": 6} });
    for (at, (second, read)) in [("unknown", ["old1", "old2"]), (FIRST, ["newer1", "newer2"])].into_iter().enumerate() {
        for files in [[S1, S2], [S2, S1]] {
            let machine = Machine::new(&format!("start-both-{at}-{}", files[0] == S1)).with_room();
            machine.copy(S1, b"old1", None);
            machine.copy(S2, b"old2", None);
            machine.has_another(S1, b"newer1", Some(FIRST), false);
            machine.has_another(S2, b"newer2", Some(second), false);
            machine.rig.models.fetch_all(&files.map(String::from), true, &Caller::always("c1"), Some(&hints)).unwrap();
            let lies = [S1, S2].map(|part| String::from_utf8(fs::read(machine.rig.cache.join(part)).unwrap()).unwrap());
            assert_eq!(lies, read, "{files:?}, the library's word on the second: {second}");
            assert_eq!(machine.lies(), [S1, S2], "{files:?}");
        }
    }
}

/// The library was whole when the start asked, and is not any more by the time the files came.
#[test]
fn a_library_that_changes_while_it_is_copied_does_not_take_the_copy_here() {
    let machine = |name: &str| {
        let machine = Machine::new(name).with_room();
        machine.copy(S1, b"old1", None);
        machine.copy(S2, b"old2", None);
        machine.has_another(S1, b"newer1", Some(FIRST), false);
        machine.has_another(S2, b"newer2", Some(FIRST), false);
        machine
    };
    let is_old = |machine: &Machine, why: &str| {
        for (part, bytes) in [(S1, b"old1"), (S2, b"old2")] {
            assert_eq!(fs::read(machine.rig.cache.join(part)).unwrap(), bytes, "{why}");
        }
        assert_eq!(machine.lies(), [S1, S2], "{why}: what came is not kept");
        assert_eq!(machine.rig.written_down(), [S1, S2], "{why}");
    };

    let lost = machine("start-lost-half-way");
    lost.library.after(2, |said| drop(said.files.remove(S2)));
    let refused = lost.starts(S1, true, &hinted(S1, 6)).unwrap_err();
    assert!(refused.message.contains("model download failed"), "{refused:?}");
    is_old(&lost, "the second part went once the first had come");
    assert!(lost.starts(S1, true, &hinted(S1, 6)).is_ok(), "the next start reads the copy here");

    let written = machine("start-written-again");
    written.library.after(2, |said| {
        let file = said.files.get_mut(S1).unwrap();
        (file.bytes, file.mark) = (b"newer3".to_vec(), "three".into());
    });
    let told = written.told(S1, &hinted(S1, 6));
    is_old(&written, "the first part was written again while it was copied");
    assert_eq!(
        told,
        [format!("{S1}: the library's files changed while they were copied — the assembly runs from the copy here")]
    );

    let fresh = machine("start-not-at-rest");
    fresh.library.before(3, |said| said.files.get_mut(S2).unwrap().word = Some("unknown"));
    fresh.starts(S1, true, &hinted(S1, 6)).unwrap();
    is_old(&fresh, "the second part lies there anew");
}

/// The rows of a model that is a folder.
#[test]
fn a_model_folder_here_gives_way_only_to_a_whole_one() {
    let of = |files: &[(&str, usize)]| {
        let files: Vec<Value> = files.iter().map(|(rel, size)| json!({"path": rel, "size": size})).collect();
        json!({"path": FOLDER, "files": files, "links": [], "size": 0})
    };
    let (note, weights) = (("config.json", 4), ("weights.bin", 4));
    let cases: [(&str, Option<Value>, &str); 6] = [
        ("no such folder", None, "data"),
        ("the folder is there, and no file in it", Some(of(&[])), "data"),
        ("a file of the weights is gone", Some(of(&[note])), "data"),
        ("the weights are cut short", Some(of(&[note, ("weights.bin", 2)])), "data"),
        ("a new file is still being written there", Some(of(&[note, weights, ("more.bin", 3)])), "data"),
        ("the weights are new, and whole", Some(of(&[note, ("weights.bin", 9)])), "newer dat"),
    ];
    for (at, (why, listing, read)) in cases.into_iter().enumerate() {
        for keeps in [true, false] {
            let machine = Machine::with_folder(&format!("start-folder-{at}-{keeps}")).with_room();
            machine.library.change(|said| said.listings.extend(listing.clone().map(|listing| (FOLDER.to_string(), listing))));
            if why.contains("cut") {
                machine.has_another(&format!("{FOLDER}/weights.bin"), b"da", Some("unknown"), false);
            }
            if why.contains("written") {
                machine.has_another(&format!("{FOLDER}/more.bin"), b"mor", Some("unknown"), false);
            }
            if why.contains("new, and whole") {
                machine.has_another(&format!("{FOLDER}/weights.bin"), b"newer dat", Some(FIRST), false);
            }
            let folder = machine.rig.cache.join(FOLDER);
            assert_eq!(machine.starts(FOLDER, keeps, &hinted_folder()).unwrap(), folder, "{why}, keeps copies: {keeps}");
            assert_eq!(fs::read_to_string(folder.join("weights.bin")).unwrap(), read, "{why}, keeps copies: {keeps}");
            assert_eq!(fs::read(folder.join("config.json")).unwrap(), b"conf", "{why}, keeps copies: {keeps}");
            assert_eq!(machine.lies().len(), 3, "{why}: two files and the listing they came by, {:?}", machine.lies());
        }
    }
}

/// A table of words has no header to say how long it should be, and half of one lies at rest as the whole does. The library's file that is but the beginning of the copy was cut short: no
/// way on which a copy goes or changes takes the whole one for it. A new version may be shorter too, and differs somewhere.
#[test]
fn a_file_cut_short_in_the_library_takes_no_whole_copy_and_a_shorter_version_does() {
    for (kind, there) in [("cut", "da"), ("version", "new")] {
        for way in ["start", "start-anew", "clear", "leave", "stop"] {
            let machine = Machine::with_folder(&format!("short-{kind}-{way}")).with_room();
            let files = json!([{"path": "config.json", "size": 4}, {"path": "weights.bin", "size": there.len()}]);
            let listing = json!({"path": FOLDER, "files": files, "links": [], "size": 4 + there.len()});
            machine.library.change(|said| said.listings.insert(FOLDER.to_string(), listing));
            machine.has_another(&format!("{FOLDER}/weights.bin"), there.as_bytes(), Some("unknown"), true);
            let folder = machine.rig.cache.join(FOLDER);
            let next = machine.rig.folder.path.join("next");
            let keeper = &machine.rig.keeper;
            match way {
                "clear" => drop(keeper.clear_unheld()),
                "leave" => drop(keeper.move_to(&json!(next.to_string_lossy()), &json!("delete"))),
                "stop" => drop(keeper.released(&[folder.display().to_string()])),
                start => drop(machine.starts(FOLDER, start == "start", &hinted_folder()).unwrap()),
            }
            let read = fs::read_to_string(folder.join("weights.bin")).ok();
            let expected = match (kind, way) {
                ("cut", _) => Some("data"),
                (_, "start" | "start-anew") => Some("new"),
                _ => None,
            };
            assert_eq!(read.as_deref(), expected, "{kind}, {way}");
            assert!(!next.join(FOLDER).exists(), "{kind}, {way}: no half of it anywhere else");
        }
    }
}

/// A folder is brought beside the old one, and by the time it is whole the library may have lost a file, or got another.
#[test]
fn a_folder_that_changes_while_it_is_copied_does_not_take_the_one_here() {
    for (name, weights_mark, listing) in [("written-again", Some("three"), None), ("lost-a-file", None, Some(json!([])))] {
        let machine = Machine::with_folder(&format!("start-folder-{name}")).with_room();
        let files = json!([{"path": "config.json", "size": 4}, {"path": "weights.bin", "size": 9}]);
        let as_listed = move |files: Value| json!({"path": FOLDER, "files": files, "links": [], "size": 13});
        machine.library.change(|said| said.listings.insert(FOLDER.to_string(), as_listed(files)));
        machine.has_another(&format!("{FOLDER}/weights.bin"), b"newer dat", Some(FIRST), false);
        machine.library.after(2, move |said| {
            if let Some(mark) = weights_mark {
                said.files.get_mut(&format!("{FOLDER}/weights.bin")).unwrap().mark = mark.into();
            }
            said.listings.extend(listing.map(|files| (FOLDER.to_string(), as_listed(files))));
        });
        let folder = machine.starts(FOLDER, true, &hinted_folder()).unwrap();
        assert_eq!(fs::read(folder.join("weights.bin")).unwrap(), b"data", "{name}");
        assert_eq!(machine.lies().len(), 3, "{name}: what came is not kept, {:?}", machine.lies());
        assert_eq!(machine.rig.written_down(), [FOLDER], "{name}");
    }
}

/// A model folder that this scout brought whole holds the two parts of a model: an assembly that reads the model alone runs from the folder, whether it keeps its copies or not. Nothing is brought,
/// and the stop that lets its copies go leaves the folder whole.
#[test]
fn a_start_reads_a_model_out_of_a_folder_that_came_whole() {
    const PARTS: [&str; 2] = ["m-00001-of-00002.gguf", "m-00002-of-00002.gguf"];
    let files: [(&str, &[u8]); 3] = [("config.json", b"conf"), (PARTS[0], b"one"), (PARTS[1], b"two")];
    let [first, second] = PARTS.map(|part| format!("{FOLDER}/{part}"));
    let cases: [(&str, usize, Option<&[u8]>); 4] = [
        ("the library has the same", 3, Some(b"one")),
        ("the library has it no more", 3, None),
        ("another one is there, and is whole", 5, Some(b"other")),
        ("another one is there, cut short", 2, Some(b"on")),
    ];
    for (at, (why, size, there)) in cases.into_iter().enumerate() {
        for keeps in [true, false] {
            let machine = Machine::with_folder_of(&format!("start-in-folder-{at}-{keeps}"), &files);
            machine.library.change(|said| said.files.remove(&first));
            if let Some(bytes) = there {
                machine.has_another(&first, bytes, Some(if why.contains("cut") { "unknown" } else { FIRST }), false);
            }
            let lies = machine.lies();
            let caller = Caller::always("c1");
            let read = machine.starts_as(&first, keeps, &hinted(&first, size), &caller).unwrap();
            assert_eq!(read, machine.rig.cache.join(&first), "{why}, keeps copies: {keeps}");
            let told = caller.told.lines();
            assert_eq!(told.len(), usize::from(size != 3), "{why}, keeps copies: {keeps}: {told:?}");
            let folder = machine.rig.cache.join(FOLDER).display().to_string();
            assert!(told.iter().all(|line| line.contains(&folder) && !line.contains("delete")), "{why}: {told:?}");
            machine.rig.keeper.released(&[&first, &second].map(|part| machine.rig.cache.join(part).display().to_string()));
            assert_eq!(
                (machine.lies(), machine.rig.written_down()),
                (lies, vec![FOLDER.to_string()]),
                "{why}, keeps copies: {keeps}"
            );
            assert_eq!(fs::read(&read).unwrap(), b"one", "{why}, keeps copies: {keeps}");
            assert_eq!(machine.library.read_whole(), 0, "{why}, keeps copies: {keeps}");
        }
    }
}

/// A single file still starts when a stopped folder download left no listing. Only a separate download owns the file itself.
#[test]
fn a_file_in_a_folder_still_starts_after_an_interrupted_download() {
    for separate in [true, false] {
        let machine = Machine::new(&format!("interrupted-folder-{separate}"));
        let name = format!("{FOLDER}/early.gguf");
        machine.library.has(&name, b"whole", "one");
        let local = if separate { machine.copy(&name, b"whole", None) } else { machine.rig.put(&name, b"whole") };
        machine.rig.models.downloaded.add(&machine.rig.cache.join(FOLDER));
        assert_eq!(machine.starts(&name, true, &hinted(&name, 5)).unwrap(), local);
        assert_eq!(machine.library.read_whole(), 0);
    }
}

#[test]
fn a_file_in_a_folder_downloaded_later_is_copied_just_once() {
    let machine = Machine::with_folder("folder-later").with_room();
    let name = format!("{FOLDER}/later.gguf");
    machine.library.has(&name, b"whole", "one");
    for _ in 0..2 {
        assert_eq!(machine.starts(&name, true, &hinted(&name, 5)).unwrap(), machine.rig.cache.join(&name));
        assert_eq!(machine.library.read_whole(), 1);
    }
}

#[test]
fn a_file_in_a_folder_keeps_its_own_size_after_a_separate_download() {
    let machine = Machine::with_folder_of("folder-old-size", &[("m.gguf", b"old")]);
    let name = format!("{FOLDER}/m.gguf");
    let local = machine.copy(&name, b"whole", None);
    machine.library.has(&name, b"whole", "two");
    assert_eq!(machine.starts(&name, true, &hinted(&name, 5)).unwrap(), local);
    assert_eq!(machine.library.read_whole(), 0);
}

#[test]
fn a_file_in_a_folder_needs_no_proof_from_a_listing_that_says_no_size() {
    let name = format!("{FOLDER}/m.gguf");
    let listings = [
        "{",
        r#"{"files":[{"path":"m.gguf"}],"links":[]}"#,
        r#"{"files":[{"path":"m.gguf","size":"2"}],"links":[]}"#,
        r#"{"files":[{"path":"m.gguf","size":5}]}"#,
        r#"{"files":[],"links":[]}"#,
    ];
    for (index, listing) in listings.iter().enumerate() {
        let machine = Machine::with_folder_of(&format!("folder-no-size-{index}"), &[("m.gguf", b"whole")]);
        machine.rig.put(&format!("{FOLDER}/{}", ModelFetcher::FOLDER_MARK), listing.as_bytes());
        assert_eq!(machine.starts(&name, true, &hinted(&name, 5)).unwrap(), machine.rig.cache.join(&name));
        assert_eq!(machine.library.read_whole(), 0);
    }
}

#[test]
fn a_file_in_a_folder_can_be_a_link_in_its_listing() {
    let machine = Machine::with_folder_of("folder-link", &[("target", b"whole")]);
    let name = format!("{FOLDER}/m.gguf");
    let local = machine.rig.cache.join(&name);
    std::os::unix::fs::symlink("target", &local).unwrap();
    let listing = json!({"files":[{"path":"target","size":5}],"links":[{"path":"m.gguf","target":"target"}]});
    machine.rig.put(&format!("{FOLDER}/{}", ModelFetcher::FOLDER_MARK), listing.to_string().as_bytes());
    machine.library.has(&name, b"whole", "one");
    assert_eq!(machine.starts(&name, true, &hinted(&name, 5)).unwrap(), local);
    assert_eq!(machine.library.read_whole(), 0);
}

/// A model in a downloaded folder needs every part, inside that folder and of its recorded size. A listed empty file is no model either.
#[test]
fn a_start_needs_every_whole_part_inside_the_downloaded_folder() {
    let names = ["m-00001-of-00002.gguf", "m-00002-of-00002.gguf"];
    let parts = names.map(|name| format!("{FOLDER}/{name}"));
    let machine = Machine::with_folder_of("folder-parts", &[(names[0], b"one"), (names[1], b"two"), ("empty.gguf", b"")]);
    let holds = || machine.rig.models.holding_folder(&parts).is_some();
    assert!(holds());
    let empty = machine.rig.models.holding_folder(&[format!("{FOLDER}/empty.gguf")]).is_some();
    let second = machine.rig.cache.join(&parts[1]);
    let outside = machine.rig.folder.path.join("outside");
    fs::rename(&second, &outside).unwrap();
    let missing = holds();
    std::os::unix::fs::symlink(&outside, &second).unwrap();
    let link = machine.rig.models.holding_folder(&parts[1..]).is_some();
    assert_eq!((empty, missing, link), (false, false, false), "a listed empty file, a missing part, a link outside");
    fs::remove_file(&second).unwrap();
    for bytes in ["tw", "two!"] {
        fs::write(&second, bytes).unwrap();
        assert!(!holds(), "the second part has another length: {bytes}");
    }
}

#[test]
fn a_start_refuses_a_short_file_in_a_downloaded_folder() {
    let machine = Machine::with_folder_of("folder-short", &[("m.gguf", b"whole")]).with_room();
    let name = format!("{FOLDER}/m.gguf");
    machine.rig.put(&name, b"cut");
    let refused = machine.starts(&name, true, &hinted(&name, 5)).unwrap_err();
    assert_eq!(refused.status, 409);
    assert_eq!(fs::read(machine.rig.cache.join(&name)).unwrap(), b"cut");
}

/// The other parts of a split model have no size hint of their own. A cache hit still has to agree with the folder's listing.
#[test]
fn a_start_refuses_a_short_file_even_without_a_hint_for_the_second_part() {
    let files: [(&str, &[u8]); 2] = [("m-00001-of-00002.gguf", b"one"), ("m-00002-of-00002.gguf", b"two")];
    let machine = Machine::with_folder_of("folder-short-part", &files).with_room();
    let [(first, _), (second, _)] = files;
    let first = format!("{FOLDER}/{first}");
    let second = machine.rig.put(&format!("{FOLDER}/{second}"), b"tw");
    let refused = machine.starts(&first, true, &hinted(&first, 3)).unwrap_err();
    assert_eq!(refused.status, 409);
    assert_eq!(fs::read(second).unwrap(), b"tw");
}

/// The scout did download this file, but only as part of a folder. It cannot repair it separately.
#[test]
fn damage_to_a_folder_member_does_not_deny_the_folder_download() {
    let machine = Machine::with_folder("folder-damage");
    let copy = machine.rig.cache.join(FOLDER).join("weights.bin");
    let error = machine.rig.keeper.remove_damaged_copies("c1", std::slice::from_ref(&copy)).unwrap_err();
    assert_eq!(error.status, 409);
    assert!(error.message.contains("no record of downloading this file separately"), "{}", error.message);
    assert!(copy.exists());
}

/// What a person put into such a folder is none of the scout's: its listing does not name it. No start writes over it.
#[test]
fn a_file_put_into_a_folder_by_hand_is_no_copy_of_the_scout_s() {
    let machine = Machine::with_folder("start-by-hand").with_room();
    let name = format!("{FOLDER}/mine.gguf");
    machine.rig.put(&name, b"mine");
    machine.library.has(&name, b"the library's", "two");
    for keeps in [true, false] {
        let refused = machine.starts(&name, keeps, &hinted(&name, 13)).unwrap_err();
        assert_eq!((refused.status, refused.said.map(|said| said.key)), (409, Some("modelFileNotOurs")), "keeps copies: {keeps}");
    }
    assert_eq!(fs::read(machine.rig.cache.join(&name)).unwrap(), b"mine");
}

/// The copies of an on-demand group are held to the same rule: one that stays is there, and nothing is to come for it.
#[test]
fn a_group_takes_the_copy_here_while_the_library_s_file_is_not_known_to_be_whole() {
    let machine = Machine::new("group-stays");
    let work = work_of(&machine.rig, "work");
    let copy = work.join(A);
    fs::create_dir_all(copy.parent().unwrap()).unwrap();
    fs::write(&copy, b"the whole model").unwrap();
    machine.rig.work_models.downloaded.add(&copy);
    machine.has_another(A, b"the who", Some("unknown"), false);
    for within in [None, Some(20.0)] {
        let answer = machine.rig.work.hold_and_bring("c1", &[A.to_string()], Some(&hinted(A, 7)), within).unwrap();
        assert_eq!(answer["needBytes"], json!(0), "{within:?}: {answer}");
        assert_eq!(fs::read(&copy).unwrap(), b"the whole model", "{within:?}");
    }
    assert_eq!(machine.library.read_whole(), 0);
}

/// An engine that fails on its files may say so of a good copy: the copy goes only when the library can bring it again.
#[test]
fn a_copy_an_engine_calls_damaged_goes_only_when_the_library_has_another() {
    let machine = Machine::new("damaged");
    let copy = machine.brought(A, b"same", "one", None);
    machine.library.lost(A, FIRST, &[]);
    let refused = machine.rig.keeper.remove_damaged_copies("c1", std::slice::from_ref(&copy)).unwrap_err();
    assert_eq!((refused.status, copy.exists()), (409, true), "{refused:?}");
    let hang = machine.hangs_at(1);
    let refused = machine.rig.keeper.remove_damaged_copies("c1", std::slice::from_ref(&copy)).unwrap_err();
    assert_eq!((refused.status, copy.exists()), (409, true), "{refused:?}");
    hang.was_left();
    machine.library.has(A, b"same", "one");
    machine.rig.keeper.remove_damaged_copies("c1", std::slice::from_ref(&copy)).unwrap();
    assert!(!copy.exists(), "a start brings it again");

    let parts = Machine::new("damaged-part");
    let first = parts.brought(S1, b"one", "one", None);
    parts.copy(S2, b"second", None);
    let refused = parts.rig.keeper.remove_damaged_copies("c1", std::slice::from_ref(&first)).unwrap_err();
    assert_eq!((refused.status, first.exists()), (409, true), "its second part would be written over, and the library has none");
}

#[test]
fn a_link_in_a_listing_must_not_take_the_last_copy() {
    for rel in ["weights.gguf", "weights.bin"] {
        let machine = Machine::new(&format!("link-over-{rel}")).with_room();
        let name = format!("{FOLDER}/{rel}");
        let copy = machine.copy(&name, b"the whole model", None);
        machine.library.has(&format!("{FOLDER}/new.bin"), b"next", "two");
        let listing = json!({"files":[{"path":"new.bin","size":4}], "links":[{"path":rel,"target":"new.bin"}],"size":4});
        machine.library.change(|said| said.listings.insert(FOLDER.to_string(), listing));
        let words = machine.told(FOLDER, &hinted_folder());
        assert!(!copy.is_symlink());
        assert_eq!(fs::read(&copy).unwrap(), b"the whole model");
        assert!(words.iter().any(|line| line.contains(&name) && line.contains("runs from the copy here")), "{words:?}");
    }
}

#[test]
fn a_folder_cannot_take_a_files_name_or_the_other_way_round() {
    let machine = Machine::new("folder-over-file").with_room();
    let copy = machine.copy(FOLDER, b"the whole model", None);
    machine.library.has(&format!("{FOLDER}/config.json"), b"{}", "two");
    let listing = json!({"files":[{"path":"config.json","size":2}], "links":[], "size":2});
    machine.library.change(|said| said.listings.insert(FOLDER.to_string(), listing));
    let error = machine.starts(FOLDER, true, &hinted_folder()).unwrap_err();
    assert_eq!(error.status, 409);
    assert!(error.message.contains("move"), "{error:?}");
    assert_eq!(fs::read(copy).unwrap(), b"the whole model");
    assert_eq!(machine.library.read_whole(), 0);

    let machine = Machine::with_folder("file-over-folder").with_room();
    machine.library.has(FOLDER, b"new file", "two");
    for keeps in [true, false] {
        let error = machine.starts(FOLDER, keeps, &hinted(FOLDER, 8)).unwrap_err();
        assert_eq!(error.status, 409);
        assert!(error.message.contains("move"), "{error:?}");
    }
    assert_eq!(fs::read(machine.rig.cache.join(FOLDER).join("weights.bin")).unwrap(), b"data");
    assert_eq!(machine.library.read_whole(), 0);
}

#[test]
fn a_file_that_arrived_while_the_folder_was_coming_keeps_its_name() {
    let machine = Machine::new("file-during-folder");
    let copy = machine.copy(FOLDER, b"original", None);
    let part = ModelFetcher::part_of(&copy);
    fs::create_dir(&part).unwrap();
    let refused = machine.rig.models.takes_its_name(&part, &copy).unwrap_err();
    assert_eq!(refused.status, 409);
    assert_eq!(fs::read(copy).unwrap(), b"original");
    assert!(part.is_dir());
}
