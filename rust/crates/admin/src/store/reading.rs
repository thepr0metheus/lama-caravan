//! What a document's file said when it was read, and what becomes of a file that is there and did not read. "There is no file" and "the file did
//! not read" are two answers: taken for one, a start that could not read the settings wrote an almost empty document over every assembly, alias
//! and group.

use super::base::Document;
use os::LocalTime;
use os::clock::Clock;
use plumbing::Log;
use rules::AppError;
use serde_json::Value;
use std::fs;
use std::io::{Error, ErrorKind, Result, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A file that is there and did not read. While it stands nothing is written over it, and what the document in memory does not hold is unknown,
/// not absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    /// The file's own name.
    pub file: String,
    /// Why, as the disk or the reader of JSON says it.
    pub why: String,
}

impl Unread {
    /// The key of the refusal's words on the pages.
    pub const KEY: &'static str = "settingsUnread";

    /// The file at `path`, found at a start and not read because of `why`; said in the journal.
    pub fn found(path: &Path, why: String) -> Self {
        let file = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        Log::line(&format!(
            "store: {file} did not read ({why}). It stays as it is, and the caravan goes on with an empty document in memory: edits are refused. \
             Repair the file and start the caravan again, or load a settings file on the System page"
        ));
        Self { file, why }
    }

    /// What a person or an agent is told who asks for a change meanwhile: the file, the cause and the two ways out.
    pub fn refusal(&self) -> AppError {
        let words = format!(
            "the caravan did not read its settings file {} ({}). Nothing is changed. Repair the file and start the caravan again, or load a \
             settings file on the System page",
            self.file, self.why
        );
        AppError::with_status(words, 409).said(Self::KEY, [("file", self.file.as_str()), ("why", self.why.as_str())])
    }

    /// What a machine is told that asks of a build the document in memory lacks. Not that there is none: its scout would forget the build. A scout
    /// reads a 503 as a controller that does not answer, and goes by the last word it heard.
    pub fn no_word(&self) -> AppError {
        AppError::with_status(
            format!(
                "the caravan did not read its settings file {} ({}): it cannot say whether there is such a build",
                self.file, self.why
            ),
            503,
        )
    }
}

/// What the file said.
#[derive(Debug)]
pub enum Reading {
    /// There is no file: a first start.
    Absent,
    /// The document, and the text the file holds.
    Read(Document, String),
    /// The file is no document: its text is broken, or it is empty. Reading it again says the same.
    Broken(String),
    /// The file is there and was not given. It may be in a moment.
    Refused(String),
}

impl Reading {
    /// How long a file that is not given is asked for, in seconds, and how often. On 2026-12-21 the machine of the settings ran out of memory: a
    /// read refused at such a moment goes through a little later.
    const PATIENCE: f64 = 10.0;
    const AGAIN: Duration = Duration::from_millis(500);

    /// The file at `path`. One that is not given is asked for again until `PATIENCE` is over; `clock` counts it.
    pub fn patient(path: &Path, clock: &dyn Clock) -> Self {
        let started = clock.monotonic();
        let mut asked = false;
        loop {
            let reading = Self::of(path);
            let next = clock.monotonic() - started + Self::AGAIN.as_secs_f64();
            let Self::Refused(why) = &reading else {
                return reading;
            };
            if next > Self::PATIENCE {
                return reading;
            }
            if !asked {
                Log::line(&format!("store: {} is not given ({why}): asked for again for {} s", path.display(), Self::PATIENCE));
            }
            asked = true;
            clock.sleep(Self::AGAIN);
        }
    }

    fn of(path: &Path) -> Self {
        match fs::read(path) {
            Ok(raw) => Self::said(raw),
            // A link whose end is not there is a file that is somewhere, on a disk not mounted yet: its name stands in the folder.
            Err(error) if error.kind() == ErrorKind::NotFound && fs::symlink_metadata(path).is_err() => Self::Absent,
            Err(error) => Self::Refused(error.to_string()),
        }
    }

    /// What the bytes of a file say.
    pub fn said(raw: Vec<u8>) -> Self {
        if raw.is_empty() {
            return Self::Broken("the file is empty".to_string());
        }
        match serde_json::from_slice(&raw) {
            Ok(Value::Object(doc)) => {
                String::from_utf8(raw).map_or_else(|error| Self::Broken(error.to_string()), |text| Self::Read(doc, text))
            }
            Ok(_) => Self::Broken("the file holds no JSON object".to_string()),
            Err(error) => Self::Broken(error.to_string()),
        }
    }
}

/// A file that did not read, kept beside itself before anything is written over it.
pub struct Unreadable;

impl Unreadable {
    /// How many names are tried under one stamp.
    const NAMES: u32 = 100;

    /// What a kept file is called, up to its stamp: `<stem>.json.unreadable-`.
    fn start(path: &Path) -> Result<(&Path, String)> {
        match (path.parent(), path.file_stem()) {
            (Some(folder), Some(stem)) => Ok((folder, format!("{}.json.unreadable-", stem.to_string_lossy()))),
            _ => Err(Error::new(ErrorKind::InvalidInput, format!("{} is no file's path", path.display()))),
        }
    }

    /// A copy beside it, `<stem>.json.unreadable-<stamp>`, with the file's own permissions: one of these documents holds the API keys. Its path is the
    /// answer. A copy of the same bytes that is there already is the copy: a caravan that fails on one file again and again does not fill the folder.
    /// One of other bytes hinders nothing: it is another file. What fails is said, and the caller does not write over the file.
    pub fn keep(path: &Path, stamp: &str) -> Result<PathBuf> {
        let (folder, start) = Self::start(path)?;
        let body = fs::read(path)?;
        for beside in fs::read_dir(folder)? {
            let beside = beside?;
            let same = beside.file_name().to_string_lossy().starts_with(&start)
                && beside.metadata().is_ok_and(|meta| meta.len() == body.len() as u64)
                && fs::read(beside.path()).is_ok_and(|held| held == body);
            if same {
                return Ok(beside.path());
            }
        }
        let mode = fs::metadata(path)?.permissions().mode();
        for number in 0..Self::NAMES {
            let copy = folder.join(if number == 0 { format!("{start}{stamp}") } else { format!("{start}{stamp}-{number}") });
            let mut file = match fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&copy) {
                Ok(file) => file,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            };
            // On the disk before anything is written over the file it is the copy of.
            let written = file.write_all(&body).and_then(|()| file.sync_all());
            return match written {
                Ok(()) => Ok(copy),
                Err(error) => {
                    // Half a copy is no copy; the write's own failure is what the caller hears.
                    drop(fs::remove_file(&copy));
                    Err(error)
                }
            };
        }
        Err(Error::new(ErrorKind::AlreadyExists, format!("{} names of {start}{stamp} are taken", Self::NAMES)))
    }

    /// The file kept beside before a change writes over it; no copy, no change.
    pub fn kept_or_refused(path: &Path, stamp: &str) -> std::result::Result<(), AppError> {
        let refused = |error: Error| {
            AppError::with_status(
                format!("{} does not read and is not kept beside, so it is not changed: {error}", path.display()),
                500,
            )
        };
        Self::keep(path, stamp).map(drop).map_err(refused)
    }

    /// The file itself under a second name, for one that cannot be copied because it is not given to read: the replacement takes the first name
    /// alone, and what the file holds stays under this one.
    pub fn keep_name(path: &Path, stamp: &str) -> Result<PathBuf> {
        let (folder, start) = Self::start(path)?;
        let name = folder.join(format!("{start}{stamp}"));
        let is = |path: &Path| fs::symlink_metadata(path).map(|meta| (meta.dev(), meta.ino())).ok();
        if is(&name).is_some_and(|there| is(path) == Some(there)) {
            return Ok(name);
        }
        fs::hard_link(path, &name)?;
        Ok(name)
    }

    /// `%Y%m%d-%H%M%S` of the local time.
    pub fn stamp(epoch: i64) -> String {
        LocalTime::of(epoch).map_or_else(|| epoch.to_string(), |local| local.compact())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::tests::{HandClock, TestFolder};
    use std::sync::Mutex;

    /// A clock whose sleeps pass at once; each one is told how many seconds are gone.
    struct Told<F: FnMut(f64) + Send> {
        hand: std::sync::Arc<HandClock>,
        after: Mutex<F>,
    }

    impl<F: FnMut(f64) + Send> Told<F> {
        fn new(after: F) -> Self {
            Self { hand: HandClock::at(100), after: Mutex::new(after) }
        }

        fn gone(&self) -> f64 {
            self.hand.monotonic() - 100.0
        }
    }

    impl<F: FnMut(f64) + Send> Clock for Told<F> {
        fn epoch(&self) -> f64 {
            self.hand.epoch()
        }

        fn monotonic(&self) -> f64 {
            self.hand.monotonic()
        }

        fn thread_cpu(&self) -> Option<f64> {
            None
        }

        fn sleep(&self, duration: Duration) {
            self.hand.sleep(duration);
            (self.after.lock().unwrap())(self.gone());
        }
    }

    fn why(reading: Reading) -> String {
        match reading {
            Reading::Broken(why) | Reading::Refused(why) => why,
            other => format!("read: {other:?}"),
        }
    }

    #[test]
    fn no_file_a_document_and_a_file_that_is_none_are_three_answers() {
        let folder = TestFolder::new("reading-three-answers");
        let path = folder.path.join("admin.json");
        let clock = Told::new(|_| {});
        assert!(matches!(Reading::patient(&path, &clock), Reading::Absent), "no file: a first start");
        std::fs::write(&path, r#"{"topology":{}}"#).unwrap();
        let Reading::Read(doc, text) = Reading::patient(&path, &clock) else {
            unreachable!("a document reads");
        };
        assert_eq!((doc.len(), text.as_str()), (1, r#"{"topology":{}}"#));
        std::fs::write(&path, "{}").unwrap();
        assert!(
            matches!(Reading::patient(&path, &clock), Reading::Read(..)),
            "negative: an object with nothing in it is a document"
        );
        for (text, cause) in [
            ("", "the file is empty"),
            ("\0\0\0\0", "expected value"),
            (r#"{"topology":{},}"#, "trailing comma"),
            (r#"{"topology":{"#, "EOF"),
            ("[]", "no JSON object"),
            ("null", "no JSON object"),
        ] {
            std::fs::write(&path, text).unwrap();
            let said = why(Reading::patient(&path, &clock));
            assert!(said.contains(cause), "{text:?}: {said}");
        }
        assert_eq!(clock.gone(), 0.0, "a text that is broken says the same a second later: nobody waits for it");
    }

    #[test]
    fn a_disk_that_refuses_the_file_for_three_seconds_is_waited_for() {
        let folder = TestFolder::new("reading-comes-back");
        let path = folder.path.join("admin.json");
        // A folder in the file's place refuses a read even to root, as a disk that has no memory for it does to everyone.
        std::fs::create_dir(&path).unwrap();
        let there = path.clone();
        let clock = Told::new(move |gone| {
            if gone == 3.0 {
                std::fs::remove_dir(&there).unwrap();
                std::fs::write(&there, r#"{"kept":1}"#).unwrap();
            }
        });
        let Reading::Read(doc, _) = Reading::patient(&path, &clock) else {
            unreachable!("the file is read when the disk gives it");
        };
        assert_eq!(doc["kept"], 1);
        assert_eq!(clock.gone(), 3.0, "and nobody waits longer than the disk does");
    }

    #[test]
    fn a_disk_that_goes_on_refusing_is_waited_for_ten_seconds_and_no_more() {
        let folder = TestFolder::new("reading-stays-away");
        let path = folder.path.join("admin.json");
        std::fs::create_dir(&path).unwrap();
        let clock = Told::new(|_| {});
        let reading = Reading::patient(&path, &clock);
        assert!(matches!(reading, Reading::Refused(_)), "{reading:?}");
        assert_eq!(clock.gone(), 10.0);
        // A link whose end is not there: the settings are on a disk that is not mounted, and that is no first start.
        std::fs::remove_dir(&path).unwrap();
        std::os::unix::fs::symlink(folder.path.join("not-mounted").join("admin.json"), &path).unwrap();
        let reading = Reading::patient(&path, &Told::new(|_| {}));
        assert!(matches!(reading, Reading::Refused(_)), "{reading:?}");
    }

    fn beside(folder: &TestFolder) -> Vec<String> {
        let mut names: Vec<String> =
            std::fs::read_dir(&folder.path).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_kept_file_is_its_very_bytes_and_one_copy_of_them_is_enough() {
        let folder = TestFolder::new("unreadable-kept-once");
        let path = folder.path.join("admin.json");
        std::fs::write(&path, "{\"a\":1,}").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let kept = Unreadable::keep(&path, "20261225-050000").unwrap();
        assert_eq!(kept, folder.path.join("admin.json.unreadable-20261225-050000"));
        assert_eq!(std::fs::read(&kept).unwrap(), b"{\"a\":1,}");
        assert_eq!(std::fs::metadata(&kept).unwrap().permissions().mode() & 0o777, 0o600, "it holds the keys the file holds");
        assert_eq!(Unreadable::keep(&path, "20261225-060000").unwrap(), kept, "the same bytes a second time are the same copy");
        // Another text of the same length, and in the same second: an old copy hinders no new one.
        std::fs::write(&path, "{\"a\":2,}").unwrap();
        let other = Unreadable::keep(&path, "20261225-050000").unwrap();
        assert_eq!(std::fs::read(&other).unwrap(), b"{\"a\":2,}");
        assert_eq!(std::fs::read(&kept).unwrap(), b"{\"a\":1,}", "and takes nothing from it");
        assert_eq!(
            beside(&folder),
            ["admin.json", "admin.json.unreadable-20261225-050000", "admin.json.unreadable-20261225-050000-1"]
        );
    }

    #[test]
    fn a_copy_that_was_not_made_is_an_error_and_leaves_nothing() {
        let folder = TestFolder::new("unreadable-not-kept");
        let path = folder.path.join("admin.json");
        assert_eq!(Unreadable::keep(&path, "s").unwrap_err().kind(), ErrorKind::NotFound);
        std::fs::create_dir(&path).unwrap();
        assert!(Unreadable::keep(&path, "s").is_err(), "what is not given to read is not copied");
        assert_eq!(beside(&folder), ["admin.json"]);
    }

    #[test]
    fn a_file_that_cannot_be_copied_is_kept_under_a_second_name_once() {
        let folder = TestFolder::new("unreadable-second-name");
        let path = folder.path.join("admin.json");
        std::fs::write(&path, "settings").unwrap();
        let kept = Unreadable::keep_name(&path, "s").unwrap();
        assert_eq!(Unreadable::keep_name(&path, "s").unwrap(), kept, "asked twice under one stamp, it is one name");
        files::AtomicFile::write(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&kept).unwrap(), b"settings", "the replacement takes the first name alone");
        assert!(Unreadable::keep_name(&path, "s").is_err(), "negative: another file's name is not taken from it");
        assert_eq!(beside(&folder), ["admin.json", "admin.json.unreadable-s"]);
    }
}
