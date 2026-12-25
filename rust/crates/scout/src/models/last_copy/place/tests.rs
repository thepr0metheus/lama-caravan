//! The next scout looks for its models where `state.json` says (#770). A copy in a folder it does not know is as lost to it as a deleted one: a folder of copies changes its place only when the new one
//! is written down, and the files go from the old one only after that.

use super::super::{made_on, moved};
use super::*;
use crate::models::files::Walk;
use crate::state::ScoutState;

/// While this stands the state cannot be written: a folder has the name of its file. A refusal by permissions alone does not stop a user who may write anywhere.
struct Unwritable(PathBuf);

impl Unwritable {
    fn state_of(machine: &Machine) -> Self {
        let file = machine.state_file();
        fs::rename(&file, file.with_extension("was")).unwrap();
        fs::create_dir(&file).unwrap();
        Self(file)
    }

    /// The disk takes writes again, and holds what it held before.
    fn goes(self) {
        fs::remove_dir(&self.0).unwrap();
        fs::rename(self.0.with_extension("was"), &self.0).unwrap();
    }

    fn is_said_by(words: &str) {
        assert!(words.contains("the scout could not write down where its models lie"), "{words}");
        assert!(words.contains("state.json"), "it names the file: {words}");
    }
}

impl Machine {
    fn state_file(&self) -> PathBuf {
        self.rig.folder.path.join("state.json")
    }

    /// The folders of the model cache and of the fast disk's copies, as the scout has them, or one that starts now would.
    fn places(&self) -> [PathBuf; 2] {
        let next = ScoutState::load(&self.state_file(), 0);
        let now = [&self.rig.models, &self.rig.work_models].map(|models| models.cache_dir());
        for (key, now) in ["cacheDir", "workDir"].into_iter().zip(&now) {
            // One that nobody chose is not written down.
            next.get(key).into_iter().for_each(|next| assert_eq!(next, json!(now), "the next scout looks elsewhere: {key}"));
        }
        now
    }
}

#[test]
fn a_folder_stays_with_all_its_files_while_its_new_place_cannot_be_written_down() {
    let ways = [
        (false, "next", "move"),
        (false, "next", "delete"),
        (false, "", "move"),
        (false, "", "delete"),
        (true, "next", "move"),
        (true, "next", "delete"),
        (true, "", "delete"),
    ];
    for (at, (fast, to, how)) in ways.into_iter().enumerate() {
        let machine = Machine::new(&format!("place-{at}"));
        machine.rig.disks.has(&machine.rig.cache, Some(disk_at("/data", 100 << 30)));
        machine.leaves(fast, "chosen", "delete").unwrap();
        let (goes, made) = (machine.puts(fast, A, b"same"), made_on(machine.shelf(fast).0, "c22009", 5));
        machine.library.has(A, b"same", "one");
        let before = machine.places();
        let disk = Unwritable::state_of(&machine);
        let refused = machine.leaves(fast, to, how).unwrap_err();
        assert_eq!(refused.status, 500, "{refused:?}");
        Unwritable::is_said_by(&refused.message);
        assert!(goes.exists() && made.exists(), "nothing goes, though the library has it: {how} to {to:?}");
        assert!(!machine.rig.folder.path.join("next").join(A).exists());
        assert!(!machine.rig.models.relocation.is_moving());
        disk.goes();
        assert_eq!(machine.places(), before);

        machine.leaves(fast, to, how).unwrap();
        moved(&machine.rig);
        assert!(!goes.exists() && !made.exists(), "{how} to {to:?}");
        assert_ne!(machine.places(), before, "{how} to {to:?}");
    }
}

/// The disk may fill up while a hundred gigabytes are copied. What was copied goes back then, and the board says why.
#[test]
fn a_move_whose_end_cannot_be_written_down_leaves_everything_where_it_was() {
    for fast in [false, true] {
        let machine = Machine::new(&format!("place-late-{fast}"));
        machine.leaves(fast, "chosen", "delete").unwrap();
        let last = machine.puts(fast, B, b"the last");
        let folder = machine.shelf(fast).0;
        // The move stands still at this one until somebody writes into it.
        let pipe = folder.cache_dir().join("zz.gguf");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        folder.downloaded.add(&pipe);
        let (before, record) = (machine.places(), folder.downloaded.names());
        assert_eq!(machine.leaves(fast, "next", "move").unwrap()["moving"], true);
        let next = machine.rig.folder.path.join("next");
        Soon::until("the copy in the new folder", || next.join(B).exists());
        let disk = Unwritable::state_of(&machine);
        drop(fs::File::options().write(true).open(&pipe).unwrap());
        moved(&machine.rig);
        let facts = machine.rig.keeper.facts();
        Unwritable::is_said_by(facts["moveError"].as_str().unwrap());
        assert_eq!(fs::read(&last).unwrap(), b"the last");
        assert_eq!(folder.downloaded.names(), record, "and the scout knows its files");
        assert_eq!(Walk::entries(&next), Vec::<PathBuf>::new(), "nothing of it is left on the disk it did not go to");
        disk.goes();
        assert_eq!(machine.places(), before);
    }
}

/// A disk that is chosen changes both folders by one write, or neither.
#[test]
fn a_disk_is_not_chosen_while_that_cannot_be_written_down() {
    let machine = Machine::new("place-disk");
    machine.leaves_to("fast");
    let copy = machine.puts(false, A, b"same");
    machine.library.has(A, b"same", "one");
    let before = machine.places();
    let disk = Unwritable::state_of(&machine);
    let refused = machine.chooses_disk("other").unwrap_err();
    assert_eq!(refused.status, 500, "{refused:?}");
    Unwritable::is_said_by(&refused.message);
    disk.goes();
    assert_eq!(machine.places(), before);
    machine.chooses_disk("other").unwrap();
    let after = machine.places();
    assert!(before.iter().zip(&after).all(|(before, after)| before != after), "{after:?}");
    assert!(copy.exists(), "a disk that is chosen deletes nothing");
}
