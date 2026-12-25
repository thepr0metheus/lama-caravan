//! One rule for every way on which a copy goes, is left behind or is written over (#770): each file of it by itself, by what the library has under its very name. A way that had a rule of its
//! own had a hole of its own, and took the last copy of a model through it.

use super::super::S2;
use super::*;
use crate::models::folder::Built;

/// Every way on which the scout deletes copies of the model cache by itself, or leaves them where nobody looks.
const WAYS: [&str; 5] = ["clear", "off", "leave", "disk", "stop"];

/// The same for a copy that is one file: the fast disk's folder is taken away, and an engine calls the copy damaged.
pub(super) const OF_ONE_FILE: [&str; 7] = ["clear", "off", "leave", "disk", "stop", "unset", "damaged"];

/// A name and why it stays, by the word a page is told it by.
pub(super) type Stays = (String, &'static str);

/// Each of those words, and what a refusal says of it in English.
const WHY: [(&str, &str); 5] = [
    ("itself", "it is the library's own file"),
    ("none", "the library has no such file"),
    ("other", "the library has another file under this name"),
    ("written", "written less than ten minutes ago"),
    ("unknown", "the library did not say"),
];

/// What the library may have for a copy of these bytes, each with the word the copy stays by; "": it goes.
fn cases(copy: &[u8]) -> Vec<(&'static str, Option<File>, &'static str)> {
    let file = |bytes: &[u8]| File { bytes: bytes.to_vec(), mark: "two".into(), word: Some("unknown"), ..File::default() };
    let zeros = |from: usize, upto: usize| {
        let mut bytes = copy.to_vec();
        bytes[from..upto].fill(0);
        file(&bytes)
    };
    let (half, end) = (copy.len() / 2, copy.len());
    vec![
        ("the same file, which proves nothing by itself", Some(file(copy)), ""),
        ("room taken for it before its bytes came", Some(zeros(0, end)), "other"),
        ("its tail never came", Some(zeros(half, end)), "other"),
        ("a hole in the middle", Some(zeros(half, half + 1)), "other"),
        ("another whole one of the same length", Some(File { word: Some(FIRST), ..zeros(0, 1) }), "other"),
        ("the same file, put there a moment ago", Some(File { written: true, ..file(copy) }), "written"),
        ("the same file, and a piece of it does not read", Some(File { unread: true, ..file(copy) }), "unknown"),
        ("the same file, by a controller of before", Some(File { word: None, ..file(copy) }), "unknown"),
        ("a new version, and whole", Some(File { word: Some(FIRST), ..file(b"GGUF a new version") }), ""),
        ("a new version, not known to be whole", Some(file(b"GGUF a new")), "other"),
        ("a new version on its way", Some(File { written: true, ..file(b"GGUF a new") }), "written"),
        ("a file with nothing in it", Some(file(b"")), "other"),
        ("no such file", None, "none"),
    ]
}

impl Machine {
    /// The copies go on the way `way`; `files`: what the stopped assembly read, or the engine called damaged. The names that stay, and why, by the answer or by the refusal.
    pub(super) fn goes_by(&self, way: &str, files: &[&Path]) -> Vec<Stays> {
        let place = |name: &str| {
            let place = self.rig.folder.path.join(name);
            fs::create_dir_all(&place).unwrap();
            place.display().to_string()
        };
        let keeper = &self.rig.keeper;
        let named = || files.iter().map(|file| file.to_path_buf()).collect::<Vec<_>>();
        let answer = match way {
            "clear" => Ok(keeper.clear_unheld()),
            "off" => keeper.set_off(&json!(true), &json!(place("library")), &Value::Null),
            "leave" => keeper.move_to(&json!(place("next")), &json!("delete")),
            "unset" => self.rig.work.set_work(&json!(""), &json!("delete")),
            "disk" => self.chooses_disk("other"),
            "damaged" => keeper.remove_damaged_copies("c1", &named()).map(|()| Value::Null),
            _ => Ok(keeper.released(&files.iter().map(|file| file.display().to_string()).collect::<Vec<_>>())),
        };
        let word = |said: &str| WHY.iter().find(|(word, _)| *word == said).unwrap_or_else(|| panic!("{way}: {said:?}")).0;
        match answer {
            // A disk that is chosen deletes nothing, and says of nothing that it stays.
            Ok(answer) => {
                let rows = answer["kept"].as_array().cloned().unwrap_or_default();
                rows.iter().map(|row| (row["name"].as_str().unwrap().to_string(), word(row["pair"].as_str().unwrap()))).collect()
            }
            // The start of an engine is refused in words alone.
            Err(refused) if way == "damaged" => {
                let why = WHY.iter().find(|(_, words)| refused.message.contains(words));
                let (word, _) = why.unwrap_or_else(|| panic!("no reason: {}", refused.message));
                assert_eq!(refused.status, 409);
                vec![(files[0].file_stem().unwrap().to_string_lossy().into_owned(), word)]
            }
            Err(refused) => {
                let said = refused.said.unwrap_or_else(|| panic!("{way}: no key a page says it by: {}", refused.message));
                assert_eq!((refused.status, said.key), (409, "modelFolderKeepsCopies"), "{way}");
                let of_one = |(why, names): (&String, &String)| {
                    let words = WHY.iter().find(|(word, _)| word == why).unwrap_or_else(|| panic!("{way}: {why:?}")).1;
                    assert!(refused.message.contains(words), "{way}: the journal and curl say why too: {}", refused.message);
                    names.split(", ").map(|name| (name.to_string(), word(why))).collect::<Vec<_>>()
                };
                said.params.iter().flat_map(of_one).collect()
            }
        }
    }

    /// The names that stay on the way `way`.
    fn lets_go(&self, way: &str, files: &[&Path]) -> Vec<String> {
        self.goes_by(way, files).into_iter().map(|(name, _)| name).collect()
    }

    /// The library has this for `rel`, or no such file.
    fn library_gives(&self, rel: &str, file: Option<File>) {
        self.library.change(|said| match file {
            Some(file) => drop(said.files.insert(rel.to_string(), file)),
            None => drop(said.files.remove(rel)),
        });
    }

    /// Both folders of copies go to the disk `name` of the test's.
    pub(super) fn chooses_disk(&self, name: &str) -> Result<Value, AppError> {
        let mount = self.rig.folder.path.join(name);
        fs::create_dir_all(&mount).unwrap();
        let mount = mount.display().to_string();
        self.rig.disks.has(Path::new(&mount), Some(disk_at(&mount, 100 << 30)));
        self.rig.keeper.choose_disk(&self.rig.work, &mount)
    }

    /// The library lists its folder with these files.
    pub(super) fn library_lists(&self, files: &[(&str, usize)]) {
        let files: Vec<Value> = files.iter().map(|(rel, size)| json!({"path": rel, "size": size})).collect();
        let listing = json!({"path": FOLDER, "files": files, "links": [], "size": 0});
        self.library.change(|said| said.listings.insert(FOLDER.to_string(), listing));
    }

    fn reads(&self, rel: &str) -> Option<Vec<u8>> {
        fs::read(self.rig.cache.join(rel)).ok()
    }

    /// A start of an assembly that reads the whole model folder and keeps its copies: what it was told.
    fn starts_the_folder(&self) -> Vec<String> {
        let caller = Caller::always("c1");
        let hints = json!({ FOLDER: {"path": format!("/not/here/{FOLDER}"), "dir": true} });
        self.rig.models.fetch_all(&[FOLDER.to_string()], true, &caller, Some(&hints)).unwrap();
        caller.told.lines()
    }
}

/// The library's file under the name of a copy may be another one, or no whole one, and no way may take it for the copy's own. Each case is asked of each way: a hole was once closed in one of them
/// and left open in the next.
#[test]
fn every_way_lets_a_copy_go_only_for_the_library_s_whole_file_of_it() {
    const COPY: &[u8] = b"GGUF the whole model";
    for way in OF_ONE_FILE {
        for (at, (kind, file, why)) in cases(COPY).into_iter().enumerate() {
            let machine = Machine::new(&format!("one-{way}-{at}"));
            if way == "unset" {
                machine.leaves_to("fast");
            }
            let copy = machine.puts(way == "unset", A, COPY);
            machine.library_gives(A, file);
            let stays: Vec<Stays> = [("a-Q4".to_string(), why)].into_iter().filter(|(_, why)| !why.is_empty()).collect();
            assert_eq!(machine.goes_by(way, &[&copy]), stays, "{way}: {kind}");
            assert_eq!(copy.exists(), !stays.is_empty() || way == "disk", "{way}: {kind}");
            let confirmed = why.is_empty() && way != "damaged";
            assert_eq!(machine.library.controller.asked().len(), 1 + usize::from(confirmed), "{way}: {kind}");
        }
    }
}

/// The same of a model that is a folder: whatever is said of one of its files is said of all of it.
#[test]
fn every_way_lets_a_folder_go_only_for_the_library_s_whole_files_of_it() {
    const COPY: &[u8] = b"GGUF the whole model";
    for way in WAYS.into_iter().chain(["unset"]) {
        for (at, (kind, file, why)) in cases(COPY).into_iter().enumerate() {
            let machine = Machine::new(&format!("each-{way}-{at}"));
            if way == "unset" {
                machine.leaves_to("fast");
            }
            let folder = machine.puts_folder(way == "unset", &[("config.json", b"conf"), ("weights.bin", COPY)]);
            let mut listed = vec![("config.json", 4)];
            listed.extend(file.as_ref().map(|file| ("weights.bin", file.bytes.len())));
            machine.library_lists(&listed);
            machine.library.has(&format!("{FOLDER}/config.json"), b"conf", "one");
            machine.library_gives(&format!("{FOLDER}/weights.bin"), file);
            let stays: Vec<Stays> = [(FOLDER.to_string(), why)].into_iter().filter(|(_, why)| !why.is_empty()).collect();
            assert_eq!(machine.goes_by(way, &[&folder]), stays, "{way}: {kind}");
            for rel in ["config.json", "weights.bin", ModelFetcher::FOLDER_MARK] {
                let is_here = folder.join(rel).exists();
                assert_eq!(is_here, !stays.is_empty() || way == "disk", "{way}: {kind}: all of it, or nothing: {rel}");
            }
        }
    }
}

/// The first part of a model may hold its description and no tensors, and then nothing in it says that it is whole. It is the same file all the same, and the model goes.
#[test]
fn a_model_whose_first_part_proves_nothing_goes_as_any_other() {
    for way in WAYS.into_iter().chain(["damaged"]) {
        let machine = Machine::new(&format!("no-tensors-{way}"));
        let parts = [(S1, &b"GGUF its description"[..]), (S2, b"GGUF its tensors")];
        let files = parts.map(|(rel, bytes)| machine.puts(false, rel, bytes));
        machine.library_gives(
            S1,
            Some(File { bytes: parts[0].1.to_vec(), mark: "one".into(), word: Some("unknown"), ..File::default() }),
        );
        machine.library.has(S2, parts[1].1, "one");
        let stays = machine.goes_by(way, &files.each_ref().map(PathBuf::as_path));
        assert!(stays.is_empty(), "{way}: {stays:?}");
        assert!(files.iter().all(|file| file.exists() == (way == "disk")), "{way}");
        assert_eq!(machine.library.controller.asked().len(), if way == "damaged" { 2 } else { 4 }, "{way}");
    }
}

/// Another assembly brought a file of its own into the folder. It is on the record by itself, and goes or stays by itself.
#[test]
fn a_folder_takes_no_file_with_it_that_came_by_itself() {
    for way in WAYS {
        let machine = Machine::with_folder(&format!("other-{way}"));
        machine.library_lists(&[("config.json", 4), ("weights.bin", 4)]);
        let last = machine.copy(&format!("{FOLDER}/extra.gguf"), b"the last", None);
        let folder = machine.rig.cache.join(FOLDER);
        let named = machine.lets_go(way, &[&folder]);
        assert_eq!(fs::read(&last).unwrap(), b"the last", "{way}");
        assert!(machine.rig.models.downloaded.has(&last), "{way}: it is this scout's still");
        let is_left = matches!(way, "leave" | "disk");
        assert_eq!(folder.join("weights.bin").exists(), is_left, "{way}: the files of the folder go, unless all the copies stay");
        // The stop asks about the files of its own assembly alone.
        assert_eq!(named, if way == "stop" { vec![] } else { vec!["extra"] }, "{way}");
    }
}

/// Somebody put a file into the folder by hand, or an engine wrote one there. The scout did not bring it, and no library has it: the folder stays as it is, and a start reads it.
#[test]
fn a_folder_goes_only_when_the_library_has_every_file_that_lies_in_it() {
    for way in WAYS {
        for (kind, bytes, listed, stays) in
            [("lacking", &b"mine"[..], false, true), ("empty", b"", false, false), ("there", b"mine", true, false)]
        {
            let machine = Machine::with_folder(&format!("by-hand-{way}-{kind}"));
            let mut files = vec![("config.json", 4), ("weights.bin", 4)];
            if listed {
                files.push(("sub/by-hand.txt", 4));
                machine.library.has(&format!("{FOLDER}/sub/by-hand.txt"), bytes, "one");
            }
            machine.library_lists(&files);
            machine.rig.put(&format!("{FOLDER}/sub/by-hand.txt"), bytes);
            let folder = machine.rig.cache.join(FOLDER);
            let named = machine.lets_go(way, &[&folder]);
            assert_eq!(named, if stays { vec![FOLDER] } else { vec![] }, "{way}, {kind}");
            for rel in ["weights.bin", "sub/by-hand.txt", ModelFetcher::FOLDER_MARK] {
                assert_eq!(folder.join(rel).exists(), stays || way == "disk", "{way}, {kind}: all of it, or nothing: {rel}");
            }
        }
    }
}

/// What stays is named with the bytes it takes, and a folder that goes is counted by its own files.
#[test]
fn an_answer_counts_each_file_once() {
    let machine = Machine::with_folder("other-counted");
    machine.library_lists(&[("config.json", 4), ("weights.bin", 4)]);
    machine.copy(&format!("{FOLDER}/extra.gguf"), b"the last", None);
    let answer = machine.rig.keeper.clear_unheld();
    assert_eq!((&answer["removed"], &answer["models"][0]["name"]), (&json!(1), &json!(FOLDER)), "{answer}");
    assert_eq!(answer["kept"], json!([{"name": "extra", "sizeBytes": 8, "pair": "none"}]));
    let mark = OneSpaceJson::text(&json!({"path": FOLDER, "files": [{"path": "config.json", "size": 4}, {"path": "weights.bin", "size": 4}], "links": [], "size": 8})).unwrap().len();
    assert_eq!(answer["freedBytes"], json!(8 + mark));
}

/// A folder whose files came one by one, each for an assembly of its own, and which a start wants whole now.
#[test]
fn a_start_of_a_folder_writes_over_no_file_that_came_by_itself() {
    let weights = &format!("{FOLDER}/weights.gguf");
    let machine = |name: &str, there: &[u8], word: &'static str| {
        let machine = Machine::new(name);
        machine.rig.disks.has(&machine.rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 4096)));
        machine.copy(weights, b"GGUF the whole", None);
        machine.library_lists(&[("config.json", 4), ("weights.gguf", there.len())]);
        machine.library.has(&format!("{FOLDER}/config.json"), b"conf", "one");
        machine.library.has(weights, there, "two");
        machine.library.change(|said| said.files.get_mut(weights).unwrap().word = Some(word));
        machine
    };
    let cut = machine("alone-cut", b"GGUF th", "unknown");
    let told = cut.starts_the_folder();
    assert_eq!(cut.reads(weights).unwrap(), b"GGUF the whole");
    assert_eq!(cut.reads(&format!("{FOLDER}/config.json")).unwrap(), b"conf", "what is not here comes");
    assert!(told.len() == 1 && told[0].contains("weights.gguf") && told[0].contains("(14 bytes, not 7)"), "{told:?}");
    assert_eq!(cut.starts_the_folder(), [""; 0], "the library lists the same folder still");
    assert_eq!(
        cut.lets_go("clear", &[]),
        [FOLDER],
        "the folder is known by the bytes that lie in it, not by those it was listed with"
    );
    assert_eq!(cut.reads(weights).unwrap(), b"GGUF the whole");

    let newer = machine("alone-newer", b"GGUF a new one, longer", FIRST);
    assert_eq!(newer.starts_the_folder(), [""; 0]);
    assert_eq!(newer.reads(weights).unwrap(), b"GGUF a new one, longer", "negative: a whole one takes its place");

    let changed = machine("alone-changed", b"GGUF a new one, longer", FIRST);
    changed.library.after(1, move |said| {
        let file = said.files.get_mut(&format!("{FOLDER}/weights.gguf")).unwrap();
        (file.bytes, file.word) = (b"GGUF a new".to_vec(), Some("unknown"));
    });
    changed.starts_the_folder();
    assert_eq!(changed.reads(weights).unwrap(), b"GGUF the whole", "it was written again while it was copied");
}

/// A file that came with none of the others of its model, or a part of a model, is no less the last one.
#[test]
fn a_start_writes_over_no_part_of_a_model_the_library_has_no_whole_one_of() {
    let machine = Machine::new("alone-part");
    machine.rig.disks.has(&machine.rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 4096)));
    machine.copy(S1, b"GGUF first", None);
    machine
        .library_gives(S1, Some(File { bytes: b"GGUF".to_vec(), mark: "two".into(), word: Some("unknown"), ..File::default() }));
    machine.library.has(S2, b"GGUF second", "one");
    let hints = json!({ S1: {"path": "/not/here/1", "size": 4} });
    machine.rig.models.fetch_all(&[S1.to_string()], true, &Caller::always("c1"), Some(&hints)).unwrap();
    assert_eq!((machine.reads(S1).unwrap(), machine.reads(S2).unwrap()), (b"GGUF first".to_vec(), b"GGUF second".to_vec()));
}

/// The listing a folder came by is a file too: it may not read, and a file of the folder may be another than it says. What lies there is what may be lost.
#[test]
fn a_start_takes_a_folder_for_what_lies_in_it() {
    let mark = format!("{FOLDER}/{}", ModelFetcher::FOLDER_MARK);
    for (why, unread) in
        [("broken", true), ("closed", true), ("gone", true), ("a note edited here", false), ("a file more", false)]
    {
        for has_all in [false, true] {
            let machine = Machine::with_folder(&format!("lies-{}-{has_all}", why.replace(' ', "-")));
            machine.rig.disks.has(&machine.rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 4096)));
            let at = machine.rig.cache.join(&mark);
            match why {
                "broken" => fs::write(&at, b"{\"files\": [").unwrap(),
                "closed" => fs::set_permissions(&at, fs::Permissions::from_mode(0o000)).unwrap(),
                "gone" => fs::remove_file(&at).unwrap(),
                "a file more" => drop(machine.rig.put(&format!("{FOLDER}/more.bin"), b"more")),
                _ => drop(machine.rig.put(&format!("{FOLDER}/config.json"), b"edited here")),
            }
            let mut listed = vec![("config.json", 4), ("weights.bin", 4), ("new.txt", 3)];
            if !has_all {
                listed.remove(1);
            }
            machine.library_lists(&listed);
            machine.library.has(&format!("{FOLDER}/new.txt"), b"new", "one");
            let told = machine.starts_the_folder();
            assert_eq!(
                machine.reads(&format!("{FOLDER}/weights.bin")).unwrap(),
                b"data",
                "{why}, the library has all: {has_all}"
            );
            let changes = has_all && why != "a file more";
            assert_eq!(machine.reads(&format!("{FOLDER}/new.txt")).is_some(), changes, "{why}, the library has all: {has_all}");
            assert_eq!(told.is_empty(), changes, "{why}, the library has all: {has_all}: {told:?}");
            if why == "a file more" {
                assert_eq!(machine.reads(&format!("{FOLDER}/more.bin")).unwrap(), b"more", "no library has it");
            }
            // A clearing takes it for the same.
            if unread && !has_all {
                assert_eq!(machine.lets_go("clear", &[]), [FOLDER], "{why}");
                assert_eq!(machine.reads(&format!("{FOLDER}/weights.bin")).unwrap(), b"data", "{why}");
            }
        }
    }
}

/// A copy or a deletion of a folder was broken off: its listing names what does not lie there. No engine is given such a folder. What it lacks comes, and nothing of it is deleted.
#[test]
fn a_folder_that_lacks_some_of_its_listing_is_completed_where_it_lies() {
    let weights = &format!("{FOLDER}/weights.bin");
    let broken = |name: &str| {
        let machine = Machine::with_folder(name);
        machine.rig.disks.has(&machine.rig.cache, Some(disk_at("/data", ModelFetcher::LEFT_FREE + 4096)));
        machine.library_lists(&[("config.json", 4), ("weights.bin", 4)]);
        machine.rig.put(&format!("{FOLDER}/by-hand.txt"), b"mine");
        fs::remove_file(machine.rig.cache.join(weights)).unwrap();
        machine
    };
    let is_a_copy = |machine: &Machine| machine.rig.keeper.copies().0.contains(&FOLDER.to_string());
    // Whether the library's file proves itself whole: there is no copy to lose for it.
    for word in [FIRST, "unknown"] {
        let machine = broken(&format!("broken-off-{word}"));
        machine.library.change(|said| said.files.get_mut(weights).unwrap().word = Some(word));
        assert!(!is_a_copy(&machine), "the board is not told that the model lies here");
        assert_eq!(machine.starts_the_folder(), [""; 0], "{word}");
        assert_eq!(machine.reads(weights).unwrap(), b"data", "{word}");
        assert_eq!(machine.reads(&format!("{FOLDER}/by-hand.txt")).unwrap(), b"mine", "{word}: no library has it");
        assert!(is_a_copy(&machine), "{word}: it is whole again");
        assert_eq!(machine.rig.written_down(), [FOLDER], "{word}");
    }
    let silent = broken("broken-off-silent");
    silent.library.change(|said| said.instead = Some(Vec::new()));
    let hints = json!({ FOLDER: {"path": format!("/not/here/{FOLDER}"), "dir": true} });
    let refused = silent.rig.models.fetch_all(&[FOLDER.to_string()], true, &Caller::always("c1"), Some(&hints)).unwrap_err();
    assert!(refused.message.contains("does not list the model folder"), "{}", refused.message);
    assert_eq!(silent.reads(&format!("{FOLDER}/config.json")).unwrap(), b"conf", "what lies there waits for the library");
}

/// A deletion takes the listing last: broken off, it leaves a folder that says what it lacks.
#[test]
fn a_deletion_of_a_folder_that_is_broken_off_leaves_its_listing() {
    let machine = Machine::new("broken-deletion");
    let files: [(&str, &[u8]); 2] = [("a.bin", b"data"), ("sub/z.bin", b"more")];
    let folder = machine.puts_folder(false, &files);
    machine.library_lists(&files.map(|(rel, bytes)| (rel, bytes.len())));
    files.iter().for_each(|(rel, bytes)| machine.library.has(&format!("{FOLDER}/{rel}"), bytes, "one"));
    // Nothing goes out of a folder that may not be written into, but for whoever may write everywhere.
    let sub = folder.join("sub");
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o555)).unwrap();
    let may_write_everywhere = fs::write(sub.join("tried"), b"").is_ok();
    if !may_write_everywhere {
        assert_eq!(machine.rig.keeper.clear_unheld()["removed"], json!(0));
        assert_eq!((folder.join("a.bin").exists(), folder.join("sub/z.bin").exists()), (false, true));
        assert!(matches!(ModelFetcher::built_by(&folder), Built::Broken));
        assert_eq!(machine.rig.written_down(), [FOLDER], "it is this scout's still");
    }
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(machine.rig.keeper.clear_unheld()["removed"], json!(1));
    assert!(!folder.exists());
}

impl Machine {
    /// A model folder that came whole and has yet to get its name: where it lies.
    fn waits_for_its_name(&self, files: &[(&str, &[u8])]) -> PathBuf {
        let folder = self.puts_folder(false, files);
        let part = ModelFetcher::part_of(&folder);
        fs::rename(&folder, &part).unwrap();
        self.rig.models.downloaded.add(&part);
        part
    }
}

/// A scout ended after all of a folder had come, and before it got its name: the old one may be gone already, and what lies there as `<name>.part` is the model.
#[test]
fn a_whole_folder_that_waits_for_its_name_goes_and_stays_as_the_model() {
    let files: [(&str, &[u8]); 2] = [("config.json", b"conf"), ("weights.bin", b"data")];
    for way in ["clear", "off", "leave", "disk"] {
        for has_all in [false, true] {
            let machine = Machine::new(&format!("waits-{way}-{has_all}"));
            let part = machine.waits_for_its_name(&files);
            if has_all {
                machine.library_lists(&files.map(|(rel, bytes)| (rel, bytes.len())));
                files.iter().for_each(|(rel, bytes)| machine.library.has(&format!("{FOLDER}/{rel}"), bytes, "one"));
            }
            let stays = if has_all { vec![] } else { vec![(FOLDER.to_string(), "none")] };
            assert_eq!(machine.goes_by(way, &[]), stays, "{way}, the library has all: {has_all}");
            assert_eq!(part.join("weights.bin").exists(), !has_all || way == "disk", "{way}, the library has all: {has_all}");
        }
    }
    let half = Machine::new("waits-half");
    let part = half.waits_for_its_name(&files);
    fs::remove_file(part.join("weights.bin")).unwrap();
    assert_eq!(half.goes_by("clear", &[]), [], "negative: half a model is no last copy");
    assert!(!part.exists() && half.library.controller.asked().is_empty());
}

/// The new folder may be gone by the time the old one has stepped aside for it. The old one has its name again then, and is this scout's as before.
#[test]
fn the_folder_of_before_has_its_name_again_when_the_new_one_cannot_take_it() {
    let machine = Machine::new("name-back");
    let folder = machine.puts_folder(false, &[("weights.bin", b"old")]);
    let [_, aside, _] = ModelFetcher::halfway_names(&folder);
    let refused = machine.rig.models.takes_its_name(&ModelFetcher::part_of(&folder), &folder).unwrap_err();
    assert_eq!(refused.status, 500, "{}", refused.message);
    assert_eq!((fs::read(folder.join("weights.bin")).unwrap(), aside.exists()), (b"old".to_vec(), false));
    assert_eq!(machine.rig.written_down(), [FOLDER], "and nothing is on the record by the name it stood aside under");
}

/// The next scout gives it the name, when the name is free. The folder that stood aside for it never comes back.
#[test]
fn a_scout_gives_a_whole_folder_the_name_the_one_before_it_had_yet_to_give() {
    let new: [(&str, &[u8]); 2] = [("config.json", b"conf"), ("weights.bin", b"new one")];
    let old: [(&str, &[u8]); 1] = [("weights.bin", b"old")];
    for (why, is_whole, has_old, gets_it) in
        [("free", true, false, true), ("taken", true, true, false), ("half", false, false, false)]
    {
        let machine = Machine::new(&format!("named-{why}"));
        let part = machine.waits_for_its_name(&new);
        if !is_whole {
            fs::remove_file(part.join("weights.bin")).unwrap();
        }
        let place = machine.puts_folder(false, &old);
        let [_, aside, _] = ModelFetcher::halfway_names(&place);
        if !has_old {
            // As the change of the two leaves it when it is broken off.
            machine.rig.models.downloaded.add(&aside);
            fs::rename(&place, &aside).unwrap();
        }
        let Machine { rig, library } = machine;
        let Rig { folder, .. } = rig;
        let again = Rig::from_folder(folder, || false, Arc::new(|_, _| {})).with_controller(&library.controller);
        let lies = fs::read(place.join("weights.bin")).ok();
        let expected = if gets_it { Some(&b"new one"[..]) } else { has_old.then_some(&b"old"[..]) };
        assert_eq!((lies.as_deref(), part.exists()), (expected, !gets_it), "{why}");
        assert_eq!(aside.exists(), !has_old, "{why}: a scout that starts deletes nothing");
        // No library has any of it: what is the model stays, and what stood aside for it goes.
        again.keeper.clear_unheld();
        assert_eq!((place.exists(), aside.exists()), (gets_it || has_old, false), "{why}");
    }
}

/// Both folders of copies change at once when a disk is chosen, and nothing is deleted. Yet nobody looks into the old ones any more, and an assembly that ran from its last copy finds no model.
#[test]
fn a_disk_is_not_chosen_while_a_folder_it_leaves_holds_the_last_copy() {
    for (at, lasts) in [vec![false], vec![true], vec![false, true]].into_iter().enumerate() {
        let machine = Machine::new(&format!("disk-last-{at}"));
        machine.leaves_to("fast");
        let copies = [machine.puts(false, A, b"same"), machine.puts(true, A, b"same")];
        machine.library.has(A, b"same", "one");
        let last: Vec<PathBuf> =
            lasts
                .iter()
                .map(|fast| {
                    if *fast { machine.puts(true, C, b"the last on the fast disk") } else { machine.puts(false, B, b"the last") }
                })
                .collect();
        let folders = || [machine.rig.models.cache_dir(), machine.rig.work_models.cache_dir()];
        let before = folders();
        let named = machine.lets_go("disk", &[]);
        let expected: Vec<&str> = lasts.iter().rev().map(|fast| if *fast { "c-Q4" } else { "b-Q4" }).collect();
        assert_eq!(named, expected, "the biggest first, of both folders");
        assert_eq!(folders(), before);
        assert!(!machine.rig.folder.path.join("other/caravan").exists(), "a refused choice makes no folder on the disk it named");

        machine.library.has(B, b"the last", "one");
        machine.library.has(C, b"the last on the fast disk", "one");
        let answer = machine.chooses_disk("other").unwrap();
        assert_eq!((&answer["removed"], &answer["freedBytes"]), (&json!(0), &json!(0)));
        let disk = machine.rig.folder.path.join("other/caravan");
        assert_eq!(folders(), [disk.join("llama-model-cache"), disk.join("engine-model-cache")]);
        assert!(copies.iter().chain(&last).all(|copy| copy.exists()), "nothing is deleted");
    }
}

/// The library has one time for the questions about both folders, and a folder that stays where it is has no question.
#[test]
fn a_disk_that_is_chosen_waits_for_a_silent_library_once_and_for_nothing_it_does_not_leave() {
    let machine = Machine::new("disk-silent");
    machine.leaves_to("fast");
    machine.copy(A, b"same", None);
    let fast = machine.rig.work_models.cache_dir().join(B);
    fs::create_dir_all(fast.parent().unwrap()).unwrap();
    fs::write(&fast, b"same").unwrap();
    machine.rig.work_models.downloaded.add(&fast);
    machine.library.change(|said| said.slow = Some((Arc::clone(&machine.rig.clock), 26)));
    let since = machine.rig.clock.monotonic();
    let named = machine.lets_go("disk", &[]);
    assert_eq!(named, ["a-Q4", "b-Q4"]);
    assert!(machine.rig.clock.monotonic() - since <= 30.0, "the two folders have one time");
    assert_eq!(machine.library.controller.asked().len(), 1);

    let stays = Machine::new("disk-same");
    stays.copy(A, b"the last", None);
    let cache = stays.rig.models.cache_dir();
    let mount = stays.rig.folder.path.display().to_string();
    for place in [stays.rig.folder.path.clone(), cache.clone()] {
        stays.rig.disks.has(&place, Some(disk_at(&mount, 100 << 30)));
    }
    stays.rig.keeper.choose_disk(&stays.rig.work, &mount).unwrap();
    assert_eq!(stays.rig.models.cache_dir(), cache, "the cache lies on that disk already");
    assert!(stays.library.controller.asked().is_empty());
}

impl Machine {
    /// A model folder of these files, brought whole, where the shelf lies now.
    pub(super) fn puts_folder(&self, fast: bool, files: &[(&str, &[u8])]) -> PathBuf {
        let models = if fast { &self.rig.work_models } else { &self.rig.models };
        let folder = models.cache_dir().join(FOLDER);
        let listed: Vec<Value> = files.iter().map(|(rel, bytes)| json!({"path": rel, "size": bytes.len()})).collect();
        let listing = OneSpaceJson::text(&json!({"path": FOLDER, "files": listed, "links": [], "size": 0})).unwrap();
        for (rel, bytes) in files.iter().copied().chain([(ModelFetcher::FOLDER_MARK, listing.as_bytes())]) {
            let path = folder.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        models.downloaded.add(&folder);
        folder
    }

    /// The fast disk's copies lie in the folder `name` of the test's.
    pub(super) fn leaves_to(&self, name: &str) {
        let place = self.rig.folder.path.join(name);
        fs::create_dir_all(&place).unwrap();
        self.rig.work.set_work(&json!(place.display().to_string()), &json!("delete")).unwrap();
    }
}
