//! A file of the settings that is written by several hands, as those who go by it see it: what it says now and, while it does not read, what it said
//! last.
//!
//! One comma too many in the clients' file closed the entry to every program, and the caravan itself then wrote an empty list over the file; one in
//! the pools' file took every pool from the board and from the clients (issue #769). A file that does not read says nothing: it does not say "none". Nor
//! does one that was there and is gone: renamed for a minute it was taken for a first start, and the first edit wrote a file of that edit alone.

use crate::one_look::OneLook;
use crate::reading::{Reading, Unread, Written};
use serde_json::Value;
use std::fmt;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What tells one state of a file from another: its inode, the time of its last change and its size. The change is of its text or of its rights: a file
/// whose rights were taken away holds the same text, was written at the same time, and does not read.
type Stamp = (u64, i128, u64);

/// Writes a line in the log of the program that reads the file.
pub type SayLine = Box<dyn Fn(&str) + Send + Sync>;

/// What one look at the file saw.
#[derive(Clone, Default)]
pub struct Look {
    /// The document in force: the file's own or, while the file does not read, the last one it said. None while there has been no file since the program
    /// started, and for one that has not read once.
    pub document: Option<Arc<Value>>,
    /// The file, while it is there and does not read, or was there and is gone.
    pub unread: Option<Unread>,
    /// Which look this is: another number, and something of the two above changed.
    pub number: u64,
}

impl Look {
    /// The file, when nothing is known of what it says: it does not read, and it has not read once. Its lists are then unknown, and not empty.
    pub fn unknown(&self) -> Option<&Unread> {
        self.unread.as_ref().filter(|_| self.document.is_none())
    }
}

/// The last look, and the state of the file it was made of; no state for a file that is to be read again whatever its stamp says.
#[derive(Clone, Default)]
struct Held {
    stamp: Option<Stamp>,
    look: Look,
}

/// The file, read again only when it changed.
pub struct FollowedFile {
    path: PathBuf,
    say: SayLine,
    looks: OneLook<Held>,
}

/// One of these files holds the API keys: what it said is in no line of a log.
impl fmt::Debug for FollowedFile {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.debug_struct("FollowedFile").field("path", &self.path).finish_non_exhaustive()
    }
}

impl FollowedFile {
    /// The file at `path`. That it stopped reading, and that it reads again, is told `say` once.
    pub fn new(path: PathBuf, say: SayLine) -> Self {
        Self { path, say, looks: OneLook::default() }
    }

    /// Where it lives.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn stamp(&self) -> Option<Stamp> {
        let found = fs::metadata(&self.path).ok()?;
        Some((found.ino(), i128::from(found.ctime()) * 1_000_000_000 + i128::from(found.ctime_nsec()), found.size()))
    }

    /// The file as it is now. One `stat` while it stays the same.
    pub fn look(&self) -> Look {
        self.looks.now(|last| self.seen(last)).look
    }

    /// The same for a client's request: it does not stand in line behind the others for a disk that does not answer, and goes by the last look then (#772).
    pub fn look_soon(&self) -> Look {
        self.looks.soon(|last| self.seen(last)).look
    }

    fn seen(&self, last: Option<Held>) -> Held {
        // absent-ok: before the first look nothing is known of the file.
        let mut held = last.unwrap_or_default();
        // Taken before the reading: a file changed in between has another stamp at the next look.
        let stamp = self.stamp();
        if stamp.is_some() && held.stamp == stamp {
            return held;
        }
        let reading = Reading::of(&self.path);
        // A file that is not given may be given in a moment, with the same stamp.
        held.stamp = stamp.filter(|_| !matches!(reading, Reading::Refused(_)));
        let was_there = held.look.document.is_some() || held.look.unread.is_some();
        let (document, unread) = match reading.document(&self.path) {
            Ok(None) if was_there => (held.look.document.clone(), Some(Unread::gone(&self.path))),
            Ok(said) => (said.map(|(document, _)| Arc::new(Value::Object(document))), None),
            Err(unread) => (held.look.document.clone(), Some(unread)),
        };
        if unread != held.look.unread {
            (self.say)(&self.line(unread.as_ref(), document.is_some()));
        }
        let same = unread == held.look.unread && Self::is_same(document.as_ref(), held.look.document.as_ref());
        // absent-ok: no look before this one is the look numbered 0, of a file nobody has read.
        let number = held.look.number + u64::from(!same);
        held.look = Look { document, unread, number };
        held
    }

    /// The document and its text as the disk holds them at this moment: what a change starts from, for the last look may be of before. None for a file that
    /// has not been there since the program started; one that does not read, or is gone, is the error, and nothing is written in its place.
    pub fn read(&self) -> Result<Option<Written>, Unread> {
        let said = Reading::of(&self.path).document(&self.path)?;
        if said.is_some() {
            return Ok(said);
        }
        let Look { document, unread, .. } = self.look();
        // Back between the two looks, it is not "no file" either: who changes it asks again.
        unread.or_else(|| document.map(|_| Unread::gone(&self.path))).map_or(Ok(None), Err)
    }

    fn is_same(now: Option<&Arc<Value>>, before: Option<&Arc<Value>>) -> bool {
        match (now, before) {
            (Some(now), Some(before)) => Arc::ptr_eq(now, before),
            (None, None) => true,
            _ => false,
        }
    }

    /// The line of a file that stopped reading, or that reads again.
    fn line(&self, unread: Option<&Unread>, known: bool) -> String {
        let Some(unread) = unread else {
            let name = Unread::of(&self.path, String::new()).file;
            return format!("settings: {name} reads again");
        };
        let meanwhile = if known { "what it said last stays in force" } else { "it has not read once since this start" };
        format!("settings: {unread}: {meanwhile}")
    }

    /// Says `words` where the file's own lines are said: in the log of the program that reads it.
    pub fn tell(&self, words: &str) {
        (self.say)(words);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;

    struct Place {
        folder: PathBuf,
        file: FollowedFile,
        said: Arc<Mutex<Vec<String>>>,
    }

    impl Place {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("caravan-followed-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            let said = Arc::new(Mutex::new(Vec::new()));
            let lines = Arc::clone(&said);
            let say = Box::new(move |words: &str| lines.lock().unwrap().push(words.to_string()));
            Self { file: FollowedFile::new(folder.join("list.json"), say), folder, said }
        }

        fn put(&self, text: &str) {
            fs::write(self.file.path(), text).unwrap();
        }

        /// What is in force, and whether the file reads.
        fn seen(&self) -> (Value, bool) {
            let look = self.file.look();
            (look.document.map_or(Value::Null, |document| (*document).clone()), look.unread.is_none())
        }

        fn lines(&self) -> Vec<String> {
            std::mem::take(&mut self.said.lock().unwrap())
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.folder).unwrap();
        }
    }

    #[test]
    fn what_the_file_said_last_stays_in_force_while_it_does_not_read() {
        let place = Place::new("last");
        place.put(r#"{"list": [1]}"#);
        assert_eq!(place.seen(), (json!({"list": [1]}), true));
        for broken in [r#"{"list": [1],}"#, r#"{"list": ["#, "", "[]", "null"] {
            place.put(broken);
            assert_eq!(place.seen(), (json!({"list": [1]}), false), "{broken:?}");
            assert!(place.file.look().unknown().is_none(), "{broken:?}: the last one is known");
        }
        place.put(r#"{"list": [1, 2]}"#);
        assert_eq!(place.seen(), (json!({"list": [1, 2]}), true), "repaired, it is read at the next look");
    }

    /// Renamed for a minute the file was taken for one that never was, and the first change wrote a file of that change alone.
    #[test]
    fn a_file_that_was_there_and_is_gone_is_one_that_does_not_read() {
        let place = Place::new("gone");
        let read = || place.file.read().map(|said| said.map(|(document, _)| Value::Object(document)));
        assert_eq!(
            (place.seen(), read().unwrap()),
            ((Value::Null, true), None),
            "negative: no file since the start is a first start"
        );
        place.put(r#"{"list": [1]}"#);
        let aside = place.folder.join("aside");
        for _ in 0..2 {
            assert_eq!((place.seen(), read().unwrap()), ((json!({"list": [1]}), true), Some(json!({"list": [1]}))));
            place.lines();
            fs::rename(place.file.path(), &aside).unwrap();
            for _ in 0..3 {
                assert_eq!(place.seen(), (json!({"list": [1]}), false), "what it said last");
                assert_eq!(read().unwrap_err().why, "the file is not in its place", "and no change starts from nothing");
            }
            assert_eq!(
                place.lines(),
                ["settings: list.json does not read (the file is not in its place): what it said last stays in force"]
            );
            fs::rename(&aside, place.file.path()).unwrap();
        }
        // The folder of the settings goes away whole, as a disk that is not mounted any more.
        let elsewhere = place.folder.with_extension("elsewhere");
        fs::rename(&place.folder, &elsewhere).unwrap();
        let gone = (place.seen(), read().is_err());
        fs::rename(&elsewhere, &place.folder).unwrap();
        assert_eq!(gone, ((json!({"list": [1]}), false), true));
        assert_eq!(place.seen(), (json!({"list": [1]}), true), "back, it reads at the next look");
    }

    /// Broken at the start and then taken away, it is no first start either: something was in it, and nobody knows what.
    #[test]
    fn a_file_that_never_read_and_is_gone_stays_unknown() {
        let place = Place::new("gone-unknown");
        place.put("{");
        assert!(place.file.look().unknown().is_some());
        fs::remove_file(place.file.path()).unwrap();
        assert_eq!(place.file.look().unknown().map(|unread| unread.why.as_str()), Some("the file is not in its place"));
        assert!(place.file.read().is_err());
    }

    #[test]
    fn a_file_that_has_not_read_once_is_unknown_and_not_empty() {
        let place = Place::new("unknown");
        assert!(place.file.look().unknown().is_none(), "negative: no file is a first start");
        place.put("{");
        let look = place.file.look();
        assert!(look.document.is_none());
        assert_eq!(look.unknown().map(|unread| unread.file.as_str()), Some("list.json"));
        assert!(look.unknown().unwrap().why.contains("EOF"), "{:?}", look.unread);
    }

    #[test]
    fn it_is_said_once_that_the_file_stopped_reading_and_once_that_it_reads_again() {
        let place = Place::new("lines");
        place.put(r#"{"key": "not-for-a-log"}"#);
        place.seen();
        assert_eq!(place.lines(), [""; 0], "a file that reads is not said");
        place.put(r#"{"key": "not-for-a-log",}"#);
        (0..20).for_each(|_| drop(place.seen()));
        let said = place.lines();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("list.json does not read (trailing comma") && said[0].contains("what it said last"), "{said:?}");
        assert!(!said[0].contains("not-for-a-log"), "no word of the file: one of them holds the keys");
        assert!(!format!("{:?}", place.file).contains("not-for-a-log"));
        place.put(r#"{"key": 1}"#);
        (0..20).for_each(|_| drop(place.seen()));
        assert_eq!(place.lines(), ["settings: list.json reads again"]);
    }

    #[test]
    fn a_file_the_disk_does_not_give_is_asked_for_again_with_the_same_stamp() {
        let place = Place::new("refused");
        place.put(r#"{"list": [1]}"#);
        place.seen();
        place.put(r#"{"list": [2]}"#);
        place.lines();
        // A folder in the file's place refuses a read even to root, as a disk that has no memory for it does to everyone.
        let aside = place.folder.join("aside");
        fs::rename(place.file.path(), &aside).unwrap();
        fs::create_dir(place.file.path()).unwrap();
        assert_eq!(place.seen(), (json!({"list": [1]}), false), "not given: what it said last");
        assert!(place.file.looks.last().unwrap().stamp.is_none(), "and asked for again, whatever its stamp");
        (0..20).for_each(|_| drop(place.seen()));
        assert_eq!(place.lines().len(), 1, "read again at each look, it is one breakage and one line of the log");
        fs::remove_dir(place.file.path()).unwrap();
        fs::rename(&aside, place.file.path()).unwrap();
        assert_eq!(place.seen(), (json!({"list": [2]}), true));
    }

    #[test]
    fn a_file_whose_rights_were_taken_away_is_seen_at_the_next_look() {
        let place = Place::new("closed");
        place.put(r#"{"list": [1]}"#);
        place.seen();
        let may = |mode: u32| {
            // The file system's clock goes by steps of some milliseconds: the change is to fall into another one.
            std::thread::sleep(std::time::Duration::from_millis(20));
            fs::set_permissions(place.file.path(), fs::Permissions::from_mode(mode)).unwrap();
        };
        may(0o000);
        // Root reads a file of no rights: there nothing is broken.
        let reads = fs::read(place.file.path()).is_ok();
        assert_eq!(place.seen(), (json!({"list": [1]}), reads), "the same text, written at the same time, and it is not given");
        may(0o644);
        assert_eq!(place.seen(), (json!({"list": [1]}), true), "given back, it reads with no start");
    }

    #[test]
    fn a_file_that_stays_the_same_is_not_read_again_and_keeps_its_number() {
        let place = Place::new("same");
        place.put(r#"{"list": [1]}"#);
        let (first, again) = (place.file.look(), place.file.look());
        assert_eq!(first.number, again.number);
        // Read again, the same text would be another document.
        assert!(FollowedFile::is_same(first.document.as_ref(), again.document.as_ref()));
        place.put(r#"{"list": [1, 2, 3]}"#);
        assert_ne!(place.file.look().number, first.number, "negative: another text is another look");
        place.put("{");
        let broken = place.file.look().number;
        assert_ne!(broken, first.number, "and so is a file that stopped reading, though its list is the same");
        assert_eq!(place.file.look().number, broken, "one change is one number");
    }
}
