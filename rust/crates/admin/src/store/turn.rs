//! The writers' turn of a document kept in a file: one change of it at a time, from its read to its write (issues #107, #762). Read in one
//! place and written in another, a change wrote its copy over one saved in the meantime, and both of them were told "saved". A document that
//! does not read is changed by nobody: taken for an empty one, it took every client and every pool with it (issue #769).

use files::{AtomicFile, FollowedFile, Look, Unread, Unreadable};
use plumbing::Log;
use rules::AppError;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;

/// The writers' turn: one change of the file at a time, from its read to its write. A change asked inside another, on the thread that
/// holds the turn, is refused: it would wait for itself, and every writer after it would wait too.
pub struct WritersTurn {
    /// The file's name, for the words of a refusal.
    file: String,
    /// The turn of the file a change of this one may change too, inside its own. The two are never taken the other way round: a thread
    /// that held `inner` and waited for this turn, beside one that holds this turn and waits for `inner`, would wait for good.
    inner: Option<Arc<WritersTurn>>,
    lock: Mutex<()>,
    holder: Mutex<Option<ThreadId>>,
}

impl WritersTurn {
    fn take(&self) -> Result<HeldTurn<'_>, AppError> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("WritersTurn.lock");
        if self.is_mine() {
            let words = format!("{}: a change asked inside another would wait for itself", self.file);
            return Err(AppError::with_status(words, 500));
        }
        if let Some(inner) = self.inner.as_ref().filter(|inner| inner.is_mine()) {
            let words = format!("{}: a change asked inside one of {}, which is changed inside it", self.file, inner.file);
            return Err(AppError::with_status(words, 500));
        }
        let lock = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        *self.holder() = Some(std::thread::current().id());
        Ok(HeldTurn { turn: self, _lock: lock })
    }

    /// Whether the thread that asks holds the turn.
    fn is_mine(&self) -> bool {
        *self.holder() == Some(std::thread::current().id())
    }

    fn holder(&self) -> MutexGuard<'_, Option<ThreadId>> {
        self.holder.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The turn while a change holds it: given back on every way out of the change, a refusal and a panic too.
struct HeldTurn<'turn> {
    turn: &'turn WritersTurn,
    _lock: MutexGuard<'turn, ()>,
}

impl Drop for HeldTurn<'_> {
    fn drop(&mut self) {
        *self.turn.holder() = None;
    }
}

/// What the file holds, read in the writers' turn.
pub struct HeldDocument {
    /// The document it says.
    pub document: Value,
    /// The very text of the file.
    pub text: String,
}

/// A JSON document that is written in its writers' turn alone, and never over a file that does not read.
pub struct TurnedFile {
    file: FollowedFile,
    turn: Arc<WritersTurn>,
}

impl TurnedFile {
    /// The file at `path`; `inner` is the turn of the file its changes may change too (`WritersTurn::inner`).
    pub fn new(path: PathBuf, inner: Option<Arc<WritersTurn>>) -> Self {
        let file = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let turn = Arc::new(WritersTurn { file, inner, lock: Mutex::default(), holder: Mutex::default() });
        Self { file: FollowedFile::new(path, Box::new(Log::line)), turn }
    }

    /// Where it lives.
    pub fn path(&self) -> &Path {
        self.file.path()
    }

    /// The document as those who go by it see it: while the file does not read, what it said last (`FollowedFile`).
    pub fn look(&self) -> Look {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("FollowedFile.looks");
        self.file.look()
    }

    /// Its writers' turn, for a file whose changes change this one too.
    pub fn turn(&self) -> Arc<WritersTurn> {
        Arc::clone(&self.turn)
    }

    /// One change, whole: `edit` is given what the file holds now, `None` while there is no file, and says the text it takes, or
    /// none for a change that changed nothing. Nothing is written then, nor when the file holds that very text, nor when `edit` refuses.
    /// A file that is there and does not read refuses the change before `edit` is asked, and stays as it is: written over, it would be lost
    /// as if it had held nothing. The turn is held all the way through it, and every other writer waits: `edit` asks no network and starts
    /// no program, and what it needs of a document behind another lock is read before the change.
    pub fn change<R>(
        &self,
        edit: impl FnOnce(Option<&HeldDocument>) -> Result<(Option<String>, R), AppError>,
    ) -> Result<R, AppError> {
        self.change_then(edit, |_| ())
    }

    /// The same, and `then` is told in the same turn, once the file holds what the edit left: of two changes at once the later one is told last. A change
    /// that was refused, or did not reach the file, tells nothing.
    pub fn change_then<R>(
        &self,
        edit: impl FnOnce(Option<&HeldDocument>) -> Result<(Option<String>, R), AppError>,
        then: impl FnOnce(&R),
    ) -> Result<R, AppError> {
        let _turn = self.turn.take()?;
        let held = self.held().map_err(|unread| unread.refusal())?;
        let (text, said) = edit(held.as_ref())?;
        if let Some(text) = text {
            self.write(held.as_ref(), &text)?;
        }
        then(&said);
        Ok(said)
    }

    /// The file replaced by the text `text_of` makes of the document in force: a settings import, the one way over a file that does not read. That one is
    /// kept beside itself under `stamp` first (`Unreadable::kept`), and is not written over when it cannot be.
    pub fn replace(&self, stamp: &str, text_of: impl FnOnce(Option<&Value>) -> Result<String, AppError>) -> Result<(), AppError> {
        let _turn = self.turn.take()?;
        self.kept_in_turn(stamp)?;
        // Of a file that does not read, the last document it said: a key a settings file was made without comes of it.
        let text = text_of(self.look().document.as_deref())?;
        // absent-ok: a file that does not read is another text than any brought one, and no file has none.
        self.write(self.held().unwrap_or_default().as_ref(), &text)
    }

    /// The file that does not read, kept beside itself, and where; nothing to do for one that reads. Asked before an import writes its first file, so that
    /// a refusal leaves every setting as it was.
    pub fn unread_kept(&self, stamp: &str) -> Result<Option<PathBuf>, AppError> {
        let _turn = self.turn.take()?;
        self.kept_in_turn(stamp)
    }

    fn kept_in_turn(&self, stamp: &str) -> Result<Option<PathBuf>, AppError> {
        let Err(unread) = self.held() else {
            return Ok(None);
        };
        Unreadable::kept(self.path(), stamp).map_err(|error| {
            let words =
                format!("{} does not read ({}) and is not kept beside, so it is not changed: {error}", unread.file, unread.why);
            AppError::with_status(words, 500)
        })
    }

    fn write(&self, held: Option<&HeldDocument>, text: &str) -> Result<(), AppError> {
        if held.is_some_and(|held| held.text == text) {
            return Ok(());
        }
        AtomicFile::write(self.path(), text.as_bytes()).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        // Seen at once: broken by a hand before anybody looked, the file would leave the document of before this change in force.
        drop(self.look());
        Ok(())
    }

    /// What the file holds, from the disk: what those who go by it saw last may be a document of before.
    fn held(&self) -> Result<Option<HeldDocument>, Unread> {
        Ok(self.file.read()?.map(|(document, text)| HeldDocument { document: Value::Object(document), text }))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{InTheWay, TestFolder};
    use serde_json::json;
    use std::cell::Cell;
    use std::time::Duration;

    /// Two files: the outer one's changes may change the inner one too.
    fn two_files(folder: &TestFolder) -> Arc<(TurnedFile, TurnedFile)> {
        let inner = TurnedFile::new(folder.path.join("inner.json"), None);
        let outer = TurnedFile::new(folder.path.join("outer.json"), Some(inner.turn()));
        Arc::new((outer, inner))
    }

    /// One more change counted in the file, `inside` done while its turn is held.
    fn longer(file: &TurnedFile, inside: impl FnOnce() -> Result<(), AppError>) -> Result<(), AppError> {
        file.change(|held| {
            let counted = held.map_or(0, |held| held.document["changes"].as_u64().unwrap());
            inside()?;
            Ok((Some(json!({"changes": counted + 1}).to_string()), ()))
        })
    }

    fn changes(file: &TurnedFile) -> Value {
        serde_json::from_slice::<Value>(&std::fs::read(file.path()).unwrap()).unwrap()["changes"].clone()
    }

    #[test]
    fn two_threads_that_change_both_files_each_its_own_way_never_wait_for_each_other() {
        const TIMES: usize = 200;
        let folder = TestFolder::new("turn-both-ways");
        let files = two_files(&folder);
        let (tell, heard) = std::sync::mpsc::channel();
        // One hand changes the inner file inside a change of the outer one, as a pool's delete does; the other one changes the inner file
        // and then the outer one, and tries the outer one inside the inner one as well: a refusal, not a wait.
        let hands: [fn(&(TurnedFile, TurnedFile)); 2] = [
            |(outer, inner)| longer(outer, || longer(inner, || Ok(()))).unwrap(),
            |(outer, inner)| {
                let mut wrong = Ok(());
                longer(inner, || {
                    wrong = longer(outer, || Ok(()));
                    Ok(())
                })
                .unwrap();
                let words = "outer.json: a change asked inside one of inner.json, which is changed inside it";
                assert_eq!(wrong.map_err(|error| (error.status, error.message)), Err((500, words.to_string())));
                longer(outer, || Ok(())).unwrap();
            },
        ];
        for hand in hands {
            let (files, tell) = (Arc::clone(&files), tell.clone());
            std::thread::spawn(move || {
                (0..TIMES).for_each(|_| hand(&files));
                tell.send(()).unwrap();
            });
        }
        for _ in hands {
            heard.recv_timeout(Duration::from_secs(60)).expect("two threads waited for each other, or one of them stopped");
        }
        for file in [&files.0, &files.1] {
            assert_eq!(changes(file), json!(2 * TIMES), "{}: every change of both hands is in the file", file.path().display());
        }
    }

    #[test]
    fn the_turn_is_given_back_after_a_refusal_and_after_a_panic() {
        let folder = TestFolder::new("turn-given-back");
        let files = two_files(&folder);
        let refused = longer(&files.0, || Err(AppError::new("refused by the edit")));
        assert_eq!(refused.unwrap_err().message, "refused by the edit");
        assert!(!files.0.path().exists(), "a refusal writes nothing");
        let own = Arc::clone(&files);
        let stopped = std::thread::spawn(move || longer(&own.0, || panic!("a change that stops half-way"))).join();
        assert!(stopped.is_err(), "the change stopped");
        longer(&files.0, || Ok(())).unwrap();
        assert_eq!(changes(&files.0), json!(1), "the next change has the turn, and the file");
    }

    /// A file that is there and is no document: a comma too many, half a file, no byte at all, a list. Each with its bytes.
    fn broken(folder: &TestFolder) -> Vec<(TurnedFile, Vec<u8>)> {
        let texts = [r#"{"changes": 1,}"#, r#"{"changes": "#, "", "[]"];
        let written = texts.iter().enumerate().map(|(at, text)| {
            let path = folder.path.join(format!("broken-{at}.json"));
            std::fs::write(&path, text).unwrap();
            (TurnedFile::new(path, None), text.as_bytes().to_vec())
        });
        written.collect()
    }

    #[test]
    fn a_file_that_does_not_read_is_changed_by_nobody_and_no_copy_of_it_is_made() {
        let folder = TestFolder::new("turn-unread");
        let files = broken(&folder);
        let before = std::fs::read_dir(&folder.path).unwrap().count();
        for (file, text) in &files {
            let name = file.path().file_name().unwrap().to_string_lossy().into_owned();
            let refusal =
                file.change(|_| -> Result<(Option<String>, ()), AppError> { unreachable!("the edit is not asked") }).unwrap_err();
            let said = refusal.said.unwrap();
            assert_eq!((refusal.status, said.key, &said.params["file"]), (409, Unread::KEY, &name));
            assert!(!said.params["why"].is_empty(), "{name}: the cause is said");
            assert_eq!(std::fs::read(file.path()).unwrap(), *text, "{name} is as it was, to the byte");
        }
        assert_eq!(std::fs::read_dir(&folder.path).unwrap().count(), before, "nothing is beside");
        let (first, _) = &files[0];
        std::fs::write(first.path(), r#"{"changes": 5}"#).unwrap();
        longer(first, || Ok(())).unwrap();
        assert_eq!(changes(first), json!(6), "repaired, the file takes changes at once");
    }

    #[test]
    fn a_load_over_a_file_that_does_not_read_keeps_it_beside_and_brings_its_own() {
        let folder = TestFolder::new("turn-replace");
        for (file, text) in broken(&folder) {
            let name = file.path().file_name().unwrap().to_string_lossy().into_owned();
            let kept = file.unread_kept("s").unwrap().unwrap();
            assert_eq!(kept, folder.path.join(format!("{name}.unreadable-s")));
            file.replace("s", |held| Ok(json!({"changes": held.map_or(0, |_| 9)}).to_string())).unwrap();
            assert_eq!(changes(&file), json!(0), "{name}: nothing was known of it");
            assert_eq!(std::fs::read(&kept).unwrap(), text, "{name}: to the byte");
            assert_eq!(file.unread_kept("t").unwrap(), None, "negative: a file that reads is kept nowhere");
        }
    }

    #[test]
    fn a_load_over_a_file_that_is_gone_brings_its_own_and_keeps_nothing_beside() {
        let folder = TestFolder::new("turn-replace-gone");
        let file = TurnedFile::new(folder.path.join("config/list.json"), None);
        longer(&file, || Ok(())).unwrap();
        std::fs::remove_dir_all(folder.path.join("config")).unwrap();
        assert_eq!(longer(&file, || Ok(())).unwrap_err().said.unwrap().key, Unread::GONE, "it is changed by nobody");
        assert_eq!(file.unread_kept("s").unwrap(), None);
        file.replace("s", |held| Ok(json!({"changes": held.unwrap()["changes"], "brought": true}).to_string())).unwrap();
        longer(&file, || Ok(())).unwrap();
        assert_eq!(
            changes(&file),
            json!(2),
            "what a load leaves out comes of what the file said last, and it takes changes again"
        );
    }

    #[test]
    fn a_load_over_a_file_that_cannot_be_kept_is_refused() {
        let folder = TestFolder::new("turn-not-kept");
        let file = TurnedFile::new(folder.path.join("list.json"), None);
        longer(&file, || Ok(())).unwrap();
        assert_eq!(file.look().document.as_deref(), Some(&json!({"changes": 1})));
        std::fs::write(file.path(), "{").unwrap();
        folder.takes_no_copy_of("list.json", "s");
        let brought =
            |stamp| file.replace(stamp, |held| Ok(json!({"changes": held.unwrap()["changes"], "brought": true}).to_string()));
        assert_eq!(brought("s").unwrap_err().status, 500);
        assert_eq!(std::fs::read_to_string(file.path()).unwrap(), "{", "the file is as it was");
        brought("t").unwrap();
        assert_eq!(changes(&file), json!(1), "what a load leaves out comes of what the file said last");
    }

    #[test]
    fn a_change_the_disk_did_not_take_is_told_to_nobody() {
        let folder = TestFolder::new("turn-not-written");
        let file = TurnedFile::new(folder.path.join("list.json"), None);
        let told = Cell::new(0);
        let change = |count: u64| {
            file.change_then(|_| Ok((Some(json!({"changes": count}).to_string()), count)), |count| told.set(*count)).map(drop)
        };
        change(1).unwrap();
        let in_the_way = InTheWay::of(file.path());
        assert_eq!(change(2).unwrap_err().status, 500);
        assert_eq!((told.get(), changes(&file)), (1, json!(1)), "nobody takes the file for one that holds the change");
        drop(in_the_way);
        change(3).unwrap();
        assert_eq!((told.get(), changes(&file)), (3, json!(3)));
    }

    #[test]
    fn what_a_change_wrote_is_in_force_even_when_a_hand_breaks_the_file_at_once() {
        let folder = TestFolder::new("turn-seen");
        let file = TurnedFile::new(folder.path.join("list.json"), None);
        longer(&file, || Ok(())).unwrap();
        longer(&file, || Ok(())).unwrap();
        std::fs::write(file.path(), "{").unwrap();
        let look = file.look();
        assert_eq!((look.document.as_deref(), look.unread.is_some()), (Some(&json!({"changes": 2})), true));
    }
}
