//! The first reading of the settings, at a start. A disk that does not give the file is asked for it again for a while, and a file that did not read is
//! said in the log: the caravan then goes on with an empty document, and refuses every change of it.

use files::{Reading, Unread};
use os::clock::Clock;
use plumbing::Log;
use std::path::Path;
use std::time::Duration;

/// The reading of a document that is read once, when the caravan starts.
pub struct FirstReading;

impl FirstReading {
    /// How long a file that is not given is asked for, in seconds, and how often. On 2026-12-21 the machine of the settings ran out of memory: a
    /// read refused at such a moment goes through a little later.
    const PATIENCE: f64 = 10.0;
    const AGAIN: Duration = Duration::from_millis(500);

    /// The file at `path`. One that is not given is asked for again until `PATIENCE` is over; `clock` counts it.
    pub fn patient(path: &Path, clock: &dyn Clock) -> Reading {
        let started = clock.monotonic();
        let mut asked = false;
        loop {
            let reading = Reading::of(path);
            let next = clock.monotonic() - started + Self::AGAIN.as_secs_f64();
            let Reading::Refused(why) = &reading else {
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

    /// The file at `path`, found at a start and not read because of `why`; said in the log.
    pub fn unread(path: &Path, why: String, independent: bool) -> Unread {
        let unread = Unread::of(path, why);
        let alternative = if independent { "" } else { ", or load a settings file on the System page" };
        Log::line(&format!(
            "store: {} did not read ({}). It stays as it is, and the caravan goes on with an empty document in memory: edits are refused. \
             Repair the file and start the caravan again{alternative}",
            unread.file, unread.why
        ));
        unread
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
        assert!(matches!(FirstReading::patient(&path, &clock), Reading::Absent), "no file: a first start");
        std::fs::write(&path, r#"{"topology":{}}"#).unwrap();
        let Reading::Read(doc, text) = FirstReading::patient(&path, &clock) else {
            unreachable!("a document reads");
        };
        assert_eq!((doc.len(), text.as_str()), (1, r#"{"topology":{}}"#));
        std::fs::write(&path, "{}").unwrap();
        assert!(
            matches!(FirstReading::patient(&path, &clock), Reading::Read(..)),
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
            let said = why(FirstReading::patient(&path, &clock));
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
        let Reading::Read(doc, _) = FirstReading::patient(&path, &clock) else {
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
        let reading = FirstReading::patient(&path, &clock);
        assert!(matches!(reading, Reading::Refused(_)), "{reading:?}");
        assert_eq!(clock.gone(), 10.0);
        // A link whose end is not there: the settings are on a disk that is not mounted, and that is no first start.
        std::fs::remove_dir(&path).unwrap();
        std::os::unix::fs::symlink(folder.path.join("not-mounted").join("admin.json"), &path).unwrap();
        let reading = FirstReading::patient(&path, &Told::new(|_| {}));
        assert!(matches!(reading, Reading::Refused(_)), "{reading:?}");
    }
}
