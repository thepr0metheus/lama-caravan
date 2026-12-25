//! A scout deletes by itself only what the library can bring again. Every place that deletes has its cases here: a copy taken wrongly may be the last
//! of its model, and nothing brings that one back.

use super::super::{C_MM, S2, made_on, moved, removed, sorted};
use super::*;

/// What stayed here, each model by its name, its bytes and what the library has for it.
fn kept(answer: &Value) -> Vec<(String, u64, String)> {
    let text = |row: &Value, key: &str| row[key].as_str().unwrap().to_string();
    let rows = answer["kept"].as_array().unwrap_or_else(|| panic!("no word on what stayed: {answer}"));
    rows.iter().map(|row| (text(row, "name"), row["sizeBytes"].as_u64().unwrap(), text(row, "pair"))).collect()
}

fn row(name: &str, bytes: u64, pair: &str) -> (String, u64, String) {
    (name.to_string(), bytes, pair.to_string())
}

/// A machine with a model of three files in a folder, as the library lists it.
fn with_model_folder(name: &str) -> Machine {
    let machine = Machine::with_folder(name);
    let listing = json!({"path": FOLDER, "files": [{"path": "config.json", "size": 4}, {"path": "weights.bin", "size": 4}], "links": [], "size": 8});
    machine.library.change(|said| said.listings.insert(FOLDER.to_string(), listing));
    machine
}

/// Whatever the controller says of a copy it has no file for, it is no word to delete it by: whether an assembly names it is asked when room is needed.
#[test]
fn a_clearing_takes_what_the_library_has_and_names_what_it_leaves() {
    for word in [Some(FIRST), Some("needed"), Some("moved"), Some("unknown"), None] {
        let machine = Machine::new(&format!("clear-{}", word.unwrap_or("before")));
        machine.brought(A, b"same", "one", None);
        machine.brought(B, b"same too", "one", None);
        let last = machine.copy(C, b"the last", None);
        if let Some(word) = word {
            machine.library.lost(C, word, &[]);
        }
        let answer = machine.rig.keeper.clear_unheld();
        assert_eq!(machine.rig.left(), [C], "{word:?}");
        assert_eq!(fs::read(last).unwrap(), b"the last", "{word:?}");
        assert_eq!(removed(&answer), (&json!(2), &json!(12)), "{word:?}");
        // Where a library did not answer, the controller knows of no file, and no more than that.
        let why = if word == Some("unknown") { "unknown" } else { "none" };
        assert_eq!(kept(&answer), [row("c-Q4", 8, why)], "{word:?}");
    }
}

#[test]
fn a_silent_library_loses_no_copy_and_is_not_asked_again() {
    let machine = Machine::new("clear-silent");
    for rel in [A, B, C] {
        machine.brought(rel, b"same", "one", None);
    }
    let hang = machine.hangs_at(1);
    let answer = machine.rig.keeper.clear_unheld();
    assert_eq!(machine.library.controller.asked().len(), 1, "one question told that nobody answers");
    hang.was_left();
    assert_eq!(machine.rig.left(), sorted(vec![A, B, C]));
    assert_eq!(removed(&answer), (&json!(0), &json!(0)));
    assert_eq!(kept(&answer), [row("a-Q4", 4, "unknown"), row("b-Q4", 4, "unknown"), row("c-Q4", 4, "unknown")]);
}

/// The door of a controller of before waits 30 seconds, and whoever pressed the button waits with it.
#[test]
fn all_the_questions_together_end_in_time_and_what_was_not_asked_stays() {
    let machine = Machine::new("clear-slow");
    let files: Vec<String> = (1..=9).map(|at| format!("org/m{at}/m{at}.gguf")).collect();
    for rel in &files {
        machine.brought(rel, b"same", "one", None);
    }
    machine.library.change(|said| said.slow = Some((Arc::clone(&machine.rig.clock), 6)));
    let since = machine.rig.clock.monotonic();
    let answer = machine.rig.keeper.clear_unheld();
    let went = answer["removed"].as_u64().unwrap() as usize;
    assert!(machine.rig.clock.monotonic() - since <= 30.0, "the last answer came after the time was out");
    assert_eq!(went, 0, "there was no time left to confirm a single file: {answer}");
    assert_eq!(machine.rig.left(), files[went..], "the rest stays");
    assert!(kept(&answer).iter().all(|(_, _, pair)| pair == "unknown") && kept(&answer).len() == files.len() - went, "{answer}");
}

/// A page says before the button is pressed that such copies stay, and a scout of before deletes them: the report tells the two apart.
#[test]
fn the_report_says_that_the_last_copies_stay() {
    assert_eq!(Machine::new("report").rig.keeper.facts()["keepsLastCopies"], true);
}

#[test]
fn an_error_on_one_copy_says_nothing_of_the_others() {
    let machine = Machine::new("clear-error");
    for rel in [A, B, C] {
        machine.brought(rel, b"same", "one", None);
    }
    machine.library.change(|said| said.broken.insert(A.to_string()));
    let answer = machine.rig.keeper.clear_unheld();
    assert_eq!(machine.rig.left(), [A]);
    assert_eq!(kept(&answer), [row("a-Q4", 4, "unknown")]);
}

/// A model cut short in the library, or still being written there, is not the model: the machine may hold the only whole one. A file that has no header cannot say that it was cut,
/// and the copy says it: such a file is its beginning.
#[test]
fn another_file_under_its_name_stands_for_a_copy_only_when_it_is_known_to_be_whole() {
    /// Its name, the library's bytes and what it says of them, whether they are at rest, and whether the copy goes.
    type Case = (&'static str, &'static [u8], Option<&'static str>, bool, bool);
    let cases: [Case; 7] = [
        ("cut", b"the wh", Some("unknown"), false, false),
        ("before", b"the wh", None, false, false),
        ("whole", b"the wh", Some(FIRST), false, true),
        ("cut-at-rest", b"the wh", Some("unknown"), true, false),
        ("one-byte-at-rest", b"t", Some("unknown"), true, false),
        ("shorter-version", b"the who?", Some("unknown"), true, true),
        ("longer-version", b"the whole model of a new day", Some("unknown"), true, true),
    ];
    for (name, bytes, word, settled, goes) in cases {
        let machine = Machine::new(&format!("clear-other-{name}"));
        machine.copy(A, b"the whole model", None);
        let file = File { bytes: bytes.to_vec(), mark: "two".into(), word, settled, ..File::default() };
        machine.library.change(|said| said.files.insert(A.to_string(), file));
        let answer = machine.rig.keeper.clear_unheld();
        assert_eq!(machine.rig.left().is_empty(), goes, "{name}: {answer}");
        assert_eq!(kept(&answer), if goes { vec![] } else { vec![row("a-Q4", 15, "other")] }, "{name}");
    }
}

/// The file is read to be held against the copy. One that is another by then, or that does not come to its end, says nothing of the copy.
#[test]
fn a_file_that_is_not_read_as_it_was_asked_about_says_nothing_of_the_copy() {
    for changed in [true, false] {
        let machine = Machine::new(&format!("clear-read-{changed}"));
        machine.copy(A, b"the whole model", None);
        let file =
            File { bytes: b"a version".to_vec(), mark: "two".into(), word: Some("unknown"), settled: true, ..File::default() };
        machine.library.change(|said| said.files.insert(A.to_string(), file));
        machine.library.after(1, move |said| {
            if changed {
                said.files.get_mut(A).unwrap().mark = "three".into();
            } else {
                said.read_as = Some((true, b"HTTP/1.1 206 Partial Content\r\nContent-Length: 9\r\nX-Caravan-Source: two\r\nConnection: close\r\n\r\nthe w".to_vec()));
            }
        });
        let answer = machine.rig.keeper.clear_unheld();
        assert_eq!(machine.rig.left(), [A], "changed: {changed}");
        assert_eq!(kept(&answer), [row("a-Q4", 15, "unknown")], "changed: {changed}");
    }
}

/// A model is tens of gigabytes, and is not read to its end for this: the two are compared by eight pieces of 64 KiB each. A tail that never came is seen, and so is a hole as long as the way from
/// one piece to the next.
#[test]
fn a_big_file_is_compared_by_pieces_of_it() {
    const MIB: usize = 1 << 20;
    let whole: Vec<u8> = (0..2 * MIB as u32).map(|at| (at % 251) as u8 + 1).collect();
    let zeros = |from: usize, upto: usize| {
        let mut bytes = whole.clone();
        bytes[from..upto].fill(0);
        bytes
    };
    let cases = [
        ("the same", whole.clone(), true),
        ("room alone", vec![0; 2 * MIB], false),
        ("the last tenth never came", zeros(2 * MIB - MIB / 5, 2 * MIB), false),
        ("a hole in the middle", zeros(MIB, MIB + 2 * MIB / 7), false),
        ("another beginning", zeros(0, 4), false),
    ];
    for (at, (kind, bytes, goes)) in cases.into_iter().enumerate() {
        let machine = Machine::new(&format!("clear-big-{at}"));
        machine.copy(A, &whole, None);
        machine.library.has(A, &bytes, "two");
        let answer = machine.rig.keeper.clear_unheld();
        assert_eq!(machine.rig.left().is_empty(), goes, "{kind}: {answer}");
        assert_eq!(kept(&answer), if goes { vec![] } else { vec![row("a-Q4", whole.len() as u64, "other")] }, "{kind}");
        assert_eq!(machine.library.read_whole(), 0, "{kind}: its bytes do not come over the network");
    }
}

/// Whoever cleared the place is told of each model why it stays, and a page says each reason in words of its own language.
#[test]
fn each_model_that_stays_is_named_with_its_own_reason() {
    let machine = Machine::new("clear-reasons");
    for rel in [A, B, C, S1, S2] {
        machine.copy(rel, b"same", None);
    }
    machine.library.has(A, b"else", "two");
    machine.library.has(B, b"same", "one");
    machine.library.has(S1, b"same", "one");
    machine.library.change(|said| {
        said.files.get_mut(B).unwrap().written = true;
        said.broken.insert(S2.to_string());
    });
    let refused = machine.leaves(false, "next", "delete").unwrap_err();
    assert_eq!(left_for(&refused), "none: c-Q4; other: a-Q4; unknown: s; written: b-Q4");
    for (name, why) in [
        ("c-Q4 (4 bytes)", "the library has no such file"),
        ("a-Q4 (4 bytes)", "the library has another file under this name, or a part of it"),
        ("b-Q4 (4 bytes)", "the library's file was written less than ten minutes ago"),
        ("s (8 bytes)", "the library did not say whether it has the file"),
    ] {
        assert!(refused.message.contains(&format!("{name} — {why}")), "{}", refused.message);
    }
    let answer = machine.rig.keeper.clear_unheld();
    let expected = [row("c-Q4", 4, "none"), row("a-Q4", 4, "other"), row("b-Q4", 4, "written"), row("s", 8, "unknown")];
    assert_eq!(kept(&answer), expected, "the worst first");
}

#[test]
fn a_model_in_parts_stays_whole_when_the_library_lacks_one_of_them() {
    let machine = Machine::new("clear-parts");
    machine.brought(S1, b"one", "one", None);
    machine.copy(S2, b"second", None);
    machine.brought(C_MM, b"eyes", "one", None);
    let answer = machine.rig.keeper.clear_unheld();
    assert_eq!(machine.rig.left(), [S1, S2], "its first part alone loads in no engine");
    assert_eq!(kept(&answer), [row("s", 9, "none")], "one model, said once");
}

#[test]
fn a_model_folder_goes_when_the_library_lists_every_file_of_it() {
    let machine = with_model_folder("clear-folder");
    let answer = machine.rig.keeper.clear_unheld();
    assert!(!machine.rig.cache.join(FOLDER).exists(), "{answer}");
    assert_eq!((answer["removed"].clone(), kept(&answer).len()), (json!(1), 0));

    let files = |files: Value| json!({"path": FOLDER, "files": files, "links": [], "size": 0});
    let cases = [
        ("a file is gone", Some(files(json!([{"path": "config.json", "size": 4}]))), "none"),
        ("an unreadable folder reads as an empty one", Some(files(json!([]))), "none"),
        (
            "a file of it is cut short",
            Some(files(json!([{"path": "config.json", "size": 4}, {"path": "weights.bin", "size": 2}]))),
            "other",
        ),
        ("the library has no such folder", None, "none"),
    ];
    for (at, (why, listing, pair)) in cases.into_iter().enumerate() {
        let machine = with_model_folder(&format!("clear-folder-{at}"));
        machine.library.change(|said| {
            said.listings.remove(FOLDER);
            said.listings.extend(listing.map(|listing| (FOLDER.to_string(), listing)));
            let cut = File { bytes: b"da".to_vec(), mark: "two".into(), word: Some("unknown"), ..File::default() };
            said.files.insert(format!("{FOLDER}/weights.bin"), cut);
        });
        let answer = machine.rig.keeper.clear_unheld();
        assert_eq!(fs::read(machine.rig.cache.join(FOLDER).join("weights.bin")).unwrap(), b"data", "{why}");
        assert_eq!(kept(&answer).len(), 1, "{why}: {answer}");
        assert_eq!((kept(&answer)[0].0.as_str(), kept(&answer)[0].2.as_str()), (FOLDER, pair), "{why}");
    }
}

/// The settings of a model are edited in the library by hand, and have no header to prove themselves whole by.
#[test]
fn a_settled_note_of_other_bytes_does_not_keep_the_folder() {
    let machine = with_model_folder("clear-folder-note");
    machine.library.change(|said| {
        let listing = json!({"path": FOLDER, "files": [{"path": "config.json", "size": 9}, {"path": "weights.bin", "size": 4}], "links": [], "size": 13});
        said.listings.insert(FOLDER.to_string(), listing);
        let note = File { bytes: b"conf more".to_vec(), mark: "two".into(), word: Some("unknown"), settled: true, ..File::default() };
        said.files.insert(format!("{FOLDER}/config.json"), note);
    });
    let answer = machine.rig.keeper.clear_unheld();
    assert!(!machine.rig.cache.join(FOLDER).exists(), "{answer}");
}

/// Each question is a connection of its own, and a checkpoint has hundreds of files: whoever pressed the button waits for all of them.
#[test]
fn only_files_about_to_go_are_asked_about_twice() {
    let machine = Machine::new("clear-many");
    let names: Vec<String> = (0..200).map(|at| format!("part-{at}.bin")).collect();
    let folder = machine.puts_folder(false, &names.iter().map(|name| (name.as_str(), &b"abc"[..])).collect::<Vec<_>>());
    machine.library_lists(&names.iter().map(|name| (name.as_str(), 3)).collect::<Vec<_>>());
    for name in &names {
        machine.library.has(&format!("{FOLDER}/{name}"), b"abc", "one");
    }
    machine.brought(A, b"same", "one", None);
    let answer = machine.rig.keeper.clear_unheld();
    assert_eq!((answer["removed"].clone(), kept(&answer).len(), folder.exists()), (json!(2), 0, false), "{answer}");
    let asked = machine.library.controller.asked();
    assert_eq!(asked.len(), 403, "one listing, 201 files and their final checks");
    assert_eq!(asked.iter().filter(|head| head.contains("copyBytes=")).count(), 201, "no second digest");
    assert!(asked.iter().filter(|head| !head.contains("/api/models/folder?")).all(|head| head.contains("Range: bytes=0-0")));
}

#[test]
fn an_unfinished_copy_goes_without_a_question() {
    let machine = Machine::new("clear-halfway");
    machine.rig.ours("org/a/q4/a-Q4.tmp", b"hal");
    machine.rig.put(&format!("{FOLDER}.part/weights.bin"), b"half");
    machine.rig.models.downloaded.add(&machine.rig.cache.join(format!("{FOLDER}.part")));
    machine.rig.ours(B, b"");
    let answer = machine.rig.keeper.clear_unheld();
    assert_eq!((machine.rig.left().len(), kept(&answer).len()), (0, 0), "{answer}");
    assert!(
        machine.library.controller.asked().is_empty(),
        "nobody can bring half a model again, and nobody needs it; nor a file with nothing in it"
    );
}

/// Between the answer and the deletion a start may have brought another file under the name, or taken the copy up.
#[test]
fn what_changed_while_the_library_was_asked_stays() {
    let machine = Machine::new("clear-changed");
    let (written, taken) = (machine.brought(A, b"same", "one", None), machine.brought(B, b"same", "one", None));
    let (path, cells) = (written.clone(), Arc::clone(&machine.rig.cells));
    machine.library.after(1, move |_| {
        fs::write(&path, b"else").unwrap();
        cells.held.lock().unwrap().push(taken.display().to_string());
    });
    let answer = machine.rig.keeper.clear_unheld();
    assert_eq!(machine.rig.left(), sorted(vec![A, B]));
    assert_eq!(kept(&answer), [row("a-Q4", 4, "unknown")], "the one a cell reads now is in use, and not among them");
}

#[test]
fn the_cache_turned_off_leaves_the_last_copy_and_names_it() {
    let machine = Machine::new("off-last");
    machine.brought(A, b"same", "one", None);
    machine.copy(B, b"the last", None);
    let library = machine.rig.folder.path.join("library");
    fs::create_dir_all(&library).unwrap();
    let answer = machine.rig.keeper.set_off(&json!(true), &json!(library.to_string_lossy()), &Value::Null).unwrap();
    assert!(machine.rig.models.off.is_off(), "the switch is the person's, whatever stays");
    assert_eq!(machine.rig.left(), [B]);
    assert_eq!((&answer["removed"], &answer["freedBytes"]), (&json!(1), &json!(4)));
    assert_eq!(kept(&answer), [row("b-Q4", 8, "none")]);
}

/// Where a machine keeps its copies: the model cache, or the fast disk's.
impl Machine {
    pub(super) fn shelf(&self, fast: bool) -> (&ModelFetcher, &CacheKeeper) {
        if fast { (&self.rig.work_models, &self.rig.work) } else { (&self.rig.models, &self.rig.keeper) }
    }

    /// The shelf put into the folder `to` of the test's, or its folder removed for "".
    pub(super) fn leaves(&self, fast: bool, to: &str, how: &str) -> Result<Value, AppError> {
        let to = if to.is_empty() { json!("") } else { json!(self.rig.folder.path.join(to).to_string_lossy()) };
        let (_, keeper) = self.shelf(fast);
        if fast { keeper.set_work(&to, &json!(how)) } else { keeper.move_to(&to, &json!(how)) }
    }

    /// A copy of this scout's where the shelf lies now.
    pub(super) fn puts(&self, fast: bool, rel: &str, bytes: &[u8]) -> PathBuf {
        let (models, _) = self.shelf(fast);
        let path = models.cache_dir().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        models.downloaded.add(&path);
        path
    }
}

/// The models a refusal to leave a folder names, each after the word a page is told by why it stays.
fn left_for(refused: &AppError) -> String {
    let said = refused.said.as_ref().unwrap_or_else(|| panic!("no key a page says it by: {refused:?}"));
    assert_eq!((refused.status, said.key), (409, "modelFolderKeepsCopies"), "{refused:?}");
    said.params.iter().map(|(why, names)| format!("{why}: {names}")).collect::<Vec<_>>().join("; ")
}

/// A folder nobody looks at any more is no place for the last copy of a model: it is left with nothing in it, or not at all.
#[test]
fn a_folder_with_a_copy_the_library_lacks_is_not_left() {
    for (at, (fast, to)) in [(false, "next"), (false, ""), (true, "next"), (true, "")].into_iter().enumerate() {
        let machine = Machine::new(&format!("leave-{at}"));
        machine.leaves(fast, "chosen", "delete").unwrap();
        let (goes, last) = (machine.puts(fast, A, b"same"), machine.puts(fast, B, b"the last"));
        machine.library.has(A, b"same", "one");
        let made = made_on(machine.shelf(fast).0, "c22009", 5);
        let folder = machine.shelf(fast).0.cache_dir();
        let refused = machine.leaves(fast, to, "delete").unwrap_err();
        assert_eq!(left_for(&refused), "none: b-Q4");
        assert!(refused.message.contains("b-Q4") && !refused.message.contains("a-Q4"), "{refused:?}");
        assert!(goes.exists() && last.exists() && made.exists(), "all of it stays, or nothing");
        assert_eq!(machine.shelf(fast).0.cache_dir(), folder);
        assert!(!machine.rig.folder.path.join("next").exists(), "a refused move makes no folder on the disk it named");

        machine.library.has(B, b"the last", "one");
        let answer = machine.leaves(fast, to, "delete").unwrap();
        assert!(!goes.exists() && !last.exists() && !made.exists(), "{answer}");
        assert_eq!(removed(&answer), (&json!(3), &json!(17)));
        assert_ne!(machine.shelf(fast).0.cache_dir(), folder);
    }
}

/// A page writes the names into words of its own language: they come with nothing in English beside them.
#[test]
fn a_refusal_names_the_eight_biggest_and_says_how_many_more() {
    let machine = Machine::new("leave-many");
    for bytes in 1..=10 {
        machine.puts(false, &format!("m{bytes}.gguf"), &vec![b'x'; bytes]);
    }
    let refused = machine.leaves(false, "next", "delete").unwrap_err();
    assert_eq!(left_for(&refused), "none: m10, m9, m8, m7, m6, m5, m4, m3, +2");
}

#[test]
fn a_silent_library_leaves_the_folder_and_the_answer_comes_in_time() {
    let slow = Machine::new("leave-slow");
    let copies = [A, B, C].map(|rel| slow.brought(rel, b"same", "one", None));
    slow.library.change(|said| said.slow = Some((Arc::clone(&slow.rig.clock), 13)));
    let since = slow.rig.clock.monotonic();
    let refused = slow.leaves(false, "next", "delete").unwrap_err();
    assert_eq!(left_for(&refused), "unknown: a-Q4, b-Q4, c-Q4", "there was no time left to confirm the earlier answers");
    assert!(slow.rig.clock.monotonic() - since <= 30.0 && copies.iter().all(|copy| copy.exists()));

    let hung = Machine::new("leave-hung");
    let copy = hung.brought(A, b"same", "one", None);
    let hang = hung.hangs_at(1);
    let refused = hung.leaves(false, "next", "delete").unwrap_err();
    hang.was_left();
    assert!(refused.message.contains("a-Q4") && copy.exists(), "{refused:?}");
}

/// The files go with the folder: there is nothing to ask the library.
#[test]
fn a_folder_that_moves_with_its_files_takes_the_last_copy_along() {
    for fast in [false, true] {
        let machine = Machine::new(&format!("leave-move-{fast}"));
        machine.leaves(fast, "chosen", "delete").unwrap();
        let last = machine.puts(fast, B, b"the last");
        assert_eq!(machine.leaves(fast, "next", "move").unwrap()["moving"], true);
        moved(&machine.rig);
        assert!(!last.exists());
        assert_eq!(fs::read(machine.rig.folder.path.join("next").join(B)).unwrap(), b"the last");
        assert!(machine.library.controller.asked().is_empty());
    }
}

/// What is refused anyway is refused at once, and what began while the library was asked is seen.
#[test]
fn a_folder_is_not_left_while_an_assembly_brings_its_model() {
    let loads = |machine: &Machine| {
        let cells = Arc::clone(&machine.rig.cells);
        move |_: &mut Said| cells.loading.lock().unwrap().extend(["c22005".to_string()])
    };
    let machine = Machine::new("leave-loading");
    let copy = machine.brought(A, b"same", "one", None);
    machine.library.change(loads(&machine));
    let refused = machine.leaves(false, "next", "delete").unwrap_err();
    assert!(refused.message.contains("while a cell is bringing its model") && copy.exists(), "{refused:?}");
    assert!(machine.library.controller.asked().is_empty(), "nobody waits for the library to hear that");

    let began = Machine::new("leave-began");
    let copy = began.brought(A, b"same", "one", None);
    began.library.after(1, loads(&began));
    let refused = began.leaves(false, "next", "delete").unwrap_err();
    assert!(refused.message.contains("while a cell is bringing its model") && copy.exists(), "{refused:?}");
}

/// A stop asks about the files of its own assembly, and lets go of them alone.
#[test]
fn a_stopped_assembly_leaves_what_the_library_cannot_bring_again() {
    let machine = Machine::new("stop-last");
    let (goes, last) = (machine.brought(A, b"same", "one", None), machine.copy(B, b"the last", None));
    let neighbour = machine.brought(C, b"same", "one", None);
    let files = [&goes, &last].map(|path| path.display().to_string());
    let answer = machine.rig.keeper.released(&files);
    assert_eq!(machine.rig.left(), sorted(vec![B, C]), "{answer}");
    assert!(neighbour.exists());
    assert_eq!(kept(&answer), [row("b-Q4", 8, "none")]);
}

/// The library is asked after the stop was answered. A scout that is restarted before it heard the library has deleted nothing and forgotten nothing: the copy goes when
/// room is needed, as any other does.
#[test]
fn a_copy_whose_release_was_cut_short_goes_when_room_is_needed() {
    let machine = Machine::new("stop-restart");
    let copy = machine.brought(A, b"same", "one", None);
    let files = [copy.display().to_string()];
    drop(machine.rig.models.releasing(&files));
    let machine = machine.restarted();
    assert_eq!(machine.rig.written_down(), [A], "it is on the record");
    assert!(copy.exists(), "and a scout that starts deletes nothing");
    machine.needs(4).unwrap();
    assert!(!copy.exists());
}

/// The fast disk's copy of one model goes by a person's word, the last one too. The window tells them first what the library has of it.
#[test]
fn who_deletes_one_model_is_told_first_what_the_library_has_of_it() {
    let machine = Machine::new("window");
    machine.leaves(true, "chosen", "delete").unwrap();
    for rel in [A, B, C, S1, S2] {
        machine.puts(true, rel, b"same");
    }
    let half = machine.puts(true, "org/half/q4/half-Q4.tmp", b"hal");
    for rel in [A, S1] {
        machine.library.has(rel, b"same", "one");
    }
    let cut = File { bytes: b"sa".to_vec(), mark: "two".into(), word: Some("unknown"), ..File::default() };
    machine.library.change(|said| said.files.insert(C.to_string(), cut));
    let pair = |name: &str| machine.rig.work.pair_of_quant(name).unwrap()["pair"].clone();
    assert_eq!(pair("org/a/q4"), "there");
    assert_eq!(pair("org/b/q4"), "none");
    assert_eq!(pair("org/c/q4"), "other", "one cut short in the library is not the model");
    assert_eq!(pair("org/s/q4"), "none", "it has one part of two");
    assert_eq!(pair("org/half/q4"), Value::Null, "half a model is no copy to lose");
    machine.library.change(|said| said.broken.insert(A.to_string()));
    assert_eq!(pair("org/a/q4"), "unknown");
    assert_eq!(machine.rig.work.pair_of_quant("org/gone/q4").unwrap_err().status, 409);
    assert!(half.exists(), "a question deletes nothing");

    let row = machine.rig.work.work_inventory().into_iter().find(|row| row["name"] == "org/b/q4").unwrap();
    let asked = json!({"name": "org/b/q4", "expectBytes": row["bytes"], "expectFiles": row["files"]});
    assert_eq!(machine.rig.work.delete_work_quant(&asked).unwrap()["freedBytes"], 4, "a person named it");
}

/// A person waits for the window to open.
#[test]
fn a_window_does_not_wait_long_for_a_silent_library() {
    let machine = Machine::new("window-slow");
    machine.leaves(true, "chosen", "delete").unwrap();
    for at in 1..=9 {
        machine.puts(true, &format!("org/m/q4/m{at}.gguf"), b"same");
        machine.library.has(&format!("org/m/q4/m{at}.gguf"), b"same", "one");
    }
    machine.library.change(|said| said.slow = Some((Arc::clone(&machine.rig.clock), 2)));
    let since = machine.rig.clock.monotonic();
    assert_eq!(machine.rig.work.pair_of_quant("org/m/q4").unwrap()["pair"], "unknown", "not all of it was asked about");
    assert!(machine.rig.clock.monotonic() - since <= 8.0, "it waited for all the answers");
}

#[test]
fn a_previous_answer_cannot_cost_the_last_copy() {
    for way in ["clear", "off", "leave", "unset", "stop", "disk"] {
        for change in ["gone", "mark", "length", "silent"] {
            let machine = Machine::new(&format!("late-{way}-{change}"));
            let work = way == "unset";
            if work {
                machine.leaves(true, "chosen", "delete").unwrap();
            }
            let first = machine.puts(work, A, b"same");
            let second = machine.puts(work, B, b"also");
            machine.library.has(A, b"same", "one");
            machine.library.has(B, b"also", "two");
            machine.library.before(2, move |said| match change {
                "gone" => drop(said.files.remove(A)),
                "mark" => said.files.get_mut(A).unwrap().mark = "another".into(),
                "length" => said.files.get_mut(A).unwrap().bytes.push(0),
                _ => assert!(said.broken.insert(A.into())),
            });
            let stays = machine.goes_by(way, &[&first, &second]);
            assert!(stays.iter().any(|(name, _)| name == "a-Q4"), "{way}, {change}: {stays:?}");
            assert_eq!(fs::read(&first).unwrap(), b"same");
            assert_eq!(second.exists(), matches!(way, "leave" | "unset" | "disk"), "{way}, {change}");
        }
    }
}

#[test]
fn a_late_change_keeps_every_part_of_the_model() {
    let machine = Machine::new("late-split");
    machine.brought(S1, b"first", "one", None);
    machine.brought(S2, b"second", "two", None);
    machine.library.after(2, |said| drop(said.files.remove(S2)));
    let answer = machine.rig.keeper.clear_unheld();
    assert_eq!(machine.rig.left(), [S1, S2], "{answer}");

    let machine = with_model_folder("late-member");
    let weights = format!("{FOLDER}/weights.bin");
    machine.library.after(2, move |said| drop(said.files.remove(&weights)));
    let answer = machine.rig.keeper.clear_unheld();
    assert_eq!(machine.rig.left(), ["fold/x/config.json", "fold/x/weights.bin"], "{answer}");
}

#[test]
fn a_part_changed_here_keeps_the_whole_model_during_confirmation() {
    let machine = Machine::new("changed-here-split");
    machine.brought(S1, b"first", "one", None);
    let second = machine.brought(S2, b"second", "two", None);
    machine.brought("org/z.gguf", b"last", "three", None);
    machine.library.after(3, move |said| {
        fs::write(second, b"changed").unwrap();
        said.files.remove(S1);
    });
    let answer = machine.rig.keeper.clear_unheld();
    assert_eq!(machine.rig.left(), [S1, S2], "{answer}");
}
