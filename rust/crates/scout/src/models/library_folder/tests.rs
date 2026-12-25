//! The folder of the copies and the library as one folder on one disk. The controller says truly that it has the file of a copy, and the two are one file: the last there is.

use super::last_copy_ways_tests::{OF_ONE_FILE, Stays};
use super::*;
use rules::LibraryMark;

const COPY: &[u8] = b"GGUF the only one";

/// How a folder may be a library's. The mark is what the scout sees by itself; the rest it hears from the controller, which has no mark in its own folder of models.
const ITS_OWN: [&str; 4] = ["one-folder", "inside-it", "marked", "marked-above"];

/// How it may hold a library.
const AROUND: [&str; 2] = ["around-it", "marked-below"];

impl Machine {
    /// The library lies where `folder` does, in this way: its folder.
    fn lies_with_the_library(&self, folder: &Path, how: &str) -> PathBuf {
        let library = match how {
            "one-folder" | "marked" => folder.to_path_buf(),
            "inside-it" | "marked-above" => folder.parent().unwrap().to_path_buf(),
            _ => folder.join("library"),
        };
        fs::create_dir_all(&library).unwrap();
        if how.starts_with("marked") {
            fs::write(library.join(LibraryMark::NAME), b"{\"id\": \"one\", \"role\": \"library\"}").unwrap();
        } else {
            self.library.controller.has_its_library_in(&library);
        }
        library
    }

    /// Where the two shelves keep their copies.
    fn folders(&self) -> [PathBuf; 2] {
        [&self.rig.models, &self.rig.work_models].map(|shelf| shelf.cache_dir())
    }

    /// Everything that lies under the test's own folder, but for what the scout writes down.
    fn all_that_lies(&self) -> Vec<PathBuf> {
        let mut all = crate::models::Walk::entries(&self.rig.folder.path);
        all.retain(|path| !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("state.json")));
        all
    }
}

/// The key of a refusal, and the folder it is about.
fn refusal(refused: AppError) -> (u16, &'static str, String) {
    let said = refused.said.unwrap_or_else(|| panic!("no key a page says it by: {}", refused.message));
    (refused.status, said.key, said.params["folder"].clone())
}

/// The folder may be left, for the library's files are where they belong: they stay there, and are this scout's no more.
#[test]
fn no_way_takes_a_file_out_of_a_folder_of_the_library() {
    for way in OF_ONE_FILE {
        // Whoever leaves the folder goes to one beside it: the library must not hold that one too.
        let leaves = matches!(way, "leave" | "disk");
        for how in ITS_OWN.into_iter().filter(|how| !(leaves && matches!(*how, "inside-it" | "marked-above"))) {
            let machine = Machine::new(&format!("with-{way}-{how}"));
            let is_fast = way == "unset";
            if is_fast {
                machine.leaves_to("fast");
            }
            let copy = machine.puts(is_fast, A, COPY);
            machine.library.has(A, COPY, "one");
            let shelf = if is_fast { &machine.rig.work_models } else { &machine.rig.models };
            machine.lies_with_the_library(&shelf.cache_dir(), how);
            let record = shelf.downloaded.file();
            // A disk that is chosen says of nothing that it stays.
            let named: Vec<Stays> = if way == "disk" { vec![] } else { vec![("a-Q4".to_string(), "itself")] };
            assert_eq!(machine.goes_by(way, &[&copy]), named, "{way}, {how}");
            assert_eq!(fs::read(&copy).unwrap(), COPY, "{way}, {how}");
            assert_eq!(record.exists(), !matches!(way, "leave" | "unset"), "{way}, {how}: whose files they are now");
        }
    }
}

/// A start that keeps no copies is told why nothing is brought, and never to delete what it reads: that is the library's own file. A file that another library has under its name is no reason to.
#[test]
fn nobody_is_told_to_delete_the_library_s_own_file() {
    let another = File { bytes: b"GGUF another".to_vec(), mark: "two".into(), word: Some("unknown"), ..File::default() };
    let its_own = File { bytes: COPY.to_vec(), mark: "one".into(), word: Some("unknown"), ..File::default() };
    for how in ITS_OWN {
        for (at, there) in [its_own.clone(), File { written: true, ..its_own.clone() }, another.clone()].into_iter().enumerate() {
            let machine = Machine::new(&format!("with-words-{how}-{at}"));
            let copy = machine.puts(false, A, COPY);
            machine.library.change(|said| said.files.insert(A.to_string(), there));
            machine.lies_with_the_library(&machine.rig.models.cache_dir(), how);
            let caller = Caller::always("c1");
            let hints = json!({ A: {"path": "/not/here", "size": COPY.len()} });
            machine.rig.models.fetch_all(&[A.to_string()], false, &caller, Some(&hints)).unwrap();
            let words = "it is the library's own file: this folder is the library's, or lies in it — the assembly runs from it";
            assert_eq!(caller.told.lines(), [format!("{A}: {words}: {}", copy.display())], "{how}, {at}");
            assert_eq!(fs::read(&copy).unwrap(), COPY, "{how}, {at}");
        }
    }
}

/// The copies of a folder that holds the library are files of their own beside the library's, and go as any other.
#[test]
fn the_copies_beside_a_library_in_one_folder_go_as_ever() {
    for how in AROUND {
        let machine = Machine::new(&format!("with-around-{how}"));
        machine.brought(A, COPY, "one", None);
        let last = machine.copy(B, b"the last", None);
        let library = machine.lies_with_the_library(&machine.rig.cache, how);
        let its = machine.rig.put("library/org/a/q4/a-Q4.gguf", COPY);
        assert_eq!(machine.goes_by("clear", &[]), [("b-Q4".to_string(), "none")], "{how}");
        assert!(last.exists() && its.starts_with(&library) && its.exists(), "{how}");
        assert_eq!(machine.rig.left().len(), 2, "{how}: the copy went: {:?}", machine.rig.left());
    }
}

/// The question about the folder is one for all of its copies, and nobody asks it where nothing is to go.
#[test]
fn the_folder_is_asked_about_once_and_only_when_a_copy_would_go() {
    let machine = Machine::new("with-once");
    for rel in [A, B, C] {
        machine.brought(rel, b"same", "one", None);
    }
    machine.rig.keeper.clear_unheld();
    assert_eq!((machine.rig.left(), machine.library.controller.probed()), (vec![], 1), "negative: it is apart from the library");
    assert!(machine.all_that_lies().iter().all(|path| !path.display().to_string().contains("probe")), "nothing is left of it");

    let last = Machine::new("with-none");
    last.copy(A, b"the last", None);
    last.rig.keeper.clear_unheld();
    assert_eq!((last.rig.left(), last.library.controller.probed()), (vec![A.to_string()], 0), "it stays whatever the folder is");
}

#[test]
fn nothing_goes_while_nobody_can_say_whose_the_folder_is() {
    for way in OF_ONE_FILE {
        let machine = Machine::new(&format!("with-unsure-{way}"));
        let is_fast = way == "unset";
        if is_fast {
            machine.leaves_to("fast");
        }
        let copy = machine.puts(is_fast, A, COPY);
        machine.library.has(A, COPY, "one");
        machine.library.controller.is_unsure_of_the_folder();
        assert_eq!(machine.goes_by(way, &[&copy]), [("a-Q4".to_string(), "unknown")], "{way}");
        assert!(copy.exists(), "{way}");
    }
}

/// Every model of a library is a file this scout did not download, and one press of a button deleted all of them.
#[test]
fn the_models_of_a_library_are_no_files_to_clear_away() {
    let model = |machine: &Machine, under: &str| machine.rig.put(&format!("{under}org/x/q4/x-Q4.gguf"), COPY);
    let shown = json!(COPY.len());
    for how in ITS_OWN.into_iter().chain(AROUND) {
        let machine = Machine::new(&format!("foreign-{how}"));
        let library = machine.lies_with_the_library(&machine.rig.cache, how);
        let its = model(&machine, if library == machine.rig.cache.join("library") { "library/" } else { "" });
        let refused = machine.rig.keeper.delete_foreign(Some(&shown)).unwrap_err();
        assert!(refused.message.contains("nothing was deleted"), "{how}: {}", refused.message);
        let folder = machine.rig.models.cache_dir().display().to_string();
        assert_eq!(refusal(refused), (409, "modelFolderIsLibrary", folder), "{how}");
        assert_eq!(fs::read(its).unwrap(), COPY, "{how}");
    }
    let unsure = Machine::new("foreign-unsure");
    let its = model(&unsure, "");
    unsure.library.controller.is_unsure_of_the_folder();
    assert_eq!(refusal(unsure.rig.keeper.delete_foreign(Some(&shown)).unwrap_err()).1, "modelFolderUnasked");
    assert!(its.exists());

    let apart = Machine::new("foreign-apart");
    let its = model(&apart, "");
    apart.rig.keeper.delete_foreign(Some(&shown)).unwrap();
    assert!(!its.exists(), "negative: nobody's file in a folder of its own");
    apart.rig.keeper.delete_foreign(Some(&json!(0))).unwrap();
    assert_eq!(apart.library.controller.probed(), 1, "there is nothing to ask about with no such file");
}

#[test]
fn a_folder_of_the_library_is_not_taken_for_the_copies() {
    for how in ITS_OWN.into_iter().chain(AROUND) {
        for (door, carry) in [("cache", "move"), ("cache", "delete"), ("work", "move"), ("work", "delete")] {
            let machine = Machine::new(&format!("take-{door}-{carry}-{how}"));
            machine.leaves_to("fast");
            for (is_fast, rel) in [(false, A), (true, B)] {
                machine.puts(is_fast, rel, COPY);
                machine.library.has(rel, COPY, "one");
            }
            let next = machine.rig.folder.path.join("elsewhere/next");
            machine.lies_with_the_library(&next, how);
            let before = (machine.all_that_lies(), machine.folders());
            let (raw, carry) = (json!(next.display().to_string()), json!(carry));
            let refused = match door {
                "cache" => machine.rig.keeper.move_to(&raw, &carry),
                _ => machine.rig.work.set_work(&raw, &carry),
            };
            let named = Resolved::of(&next).display().to_string();
            assert_eq!(refusal(refused.unwrap_err()), (409, "modelFolderIsLibrary", named), "{door}, {carry}, {how}");
            assert_eq!((machine.all_that_lies(), machine.folders()), before, "{door}, {carry}, {how}: nothing changed");
        }
    }
}

/// A share with the library may be chosen as a disk, and the folders for the copies are made on it.
#[test]
fn a_disk_of_the_library_is_not_taken_for_the_copies() {
    for is_marked in [false, true] {
        let machine = Machine::new(&format!("take-disk-{is_marked}"));
        machine.leaves_to("fast");
        let mount = machine.rig.folder.path.join("share");
        machine.lies_with_the_library(&mount, if is_marked { "marked" } else { "one-folder" });
        let before = (machine.all_that_lies(), machine.folders());
        let (status, key, folder) = refusal(machine.chooses_disk("share").unwrap_err());
        assert_eq!((status, key), (409, "modelFolderIsLibrary"), "marked: {is_marked}");
        assert!(folder.ends_with("share/caravan/llama-model-cache"), "{folder}");
        assert_eq!((machine.all_that_lies(), machine.folders()), before, "marked: {is_marked}: nothing changed");
    }
}

/// Nothing of a folder goes by itself before somebody can say whose it is, so it may be chosen meanwhile.
#[test]
fn a_folder_nobody_can_tell_of_is_taken() {
    let machine = Machine::new("take-unsure");
    machine.library.controller.is_unsure_of_the_folder();
    let next = machine.rig.folder.path.join("elsewhere/next");
    machine.rig.keeper.move_to(&json!(next.display().to_string()), &json!("delete")).unwrap();
    assert_eq!(machine.rig.models.cache_dir(), Resolved::of(&next));
}

/// Room for another model is made of copies, and the library's own files are none, though the record of the scout names them.
#[test]
fn no_room_is_made_of_the_library_s_own_files() {
    for how in ITS_OWN {
        let machine = Machine::new(&format!("room-{how}"));
        machine.brought(A, b"same", "one", None);
        machine.lies_with_the_library(&machine.rig.cache, how);
        machine.stays(A, how);
    }
    let unsure = Machine::new("room-unsure");
    unsure.brought(A, b"same", "one", None);
    unsure.library.controller.is_unsure_of_the_folder();
    unsure.stays(A, "nobody can tell");
    let apart = Machine::new("room-apart");
    apart.brought(A, b"same", "one", None);
    apart.needs(4).unwrap();
    assert!(apart.rig.left().is_empty(), "negative: a copy in a folder of its own");
}
