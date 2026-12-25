//! The writers' turn of a document kept in a file: one change of it at a time, from its read to its write (issues #107, #762). Read in one
//! place and written in another, a change wrote its copy over one saved in the meantime, and both of them were told "saved".

use files::AtomicFile;
use rules::AppError;
use std::io::ErrorKind;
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

/// A file that is written in its writers' turn alone.
pub struct TurnedFile {
    path: PathBuf,
    turn: Arc<WritersTurn>,
}

impl TurnedFile {
    /// The file at `path`; `inner` is the turn of the file its changes may change too (`WritersTurn::inner`).
    pub fn new(path: PathBuf, inner: Option<Arc<WritersTurn>>) -> Self {
        let file = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        Self { path, turn: Arc::new(WritersTurn { file, inner, lock: Mutex::default(), holder: Mutex::default() }) }
    }

    /// Where it lives.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Its writers' turn, for a file whose changes change this one too.
    pub fn turn(&self) -> Arc<WritersTurn> {
        Arc::clone(&self.turn)
    }

    /// One change, whole: `edit` is given the bytes the file holds now, `None` while there is no file, and says the text it takes, or
    /// none for a change that changed nothing. Nothing is written then, nor when the file holds that very text, nor when `edit` refuses.
    /// The turn is held all the way through it, and every other writer waits: `edit` asks no network and starts no program, and what it
    /// needs of a document behind another lock is read before the change.
    pub fn change<R>(&self, edit: impl FnOnce(Option<&[u8]>) -> Result<(Option<String>, R), AppError>) -> Result<R, AppError> {
        let _turn = self.turn.take()?;
        let held = self.held()?;
        let (text, said) = edit(held.as_deref())?;
        if let Some(text) = text.filter(|text| held.as_deref() != Some(text.as_bytes())) {
            AtomicFile::write(&self.path, text.as_bytes()).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        }
        Ok(said)
    }

    /// The file's bytes; `None` while there is no file. One that is there and does not read refuses the change: written over, it would be
    /// lost as if it had held nothing.
    fn held(&self) -> Result<Option<Vec<u8>>, AppError> {
        match std::fs::read(&self.path) {
            Ok(raw) => Ok(Some(raw)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(AppError::with_status(format!("{} does not read: {error}", self.path.display()), 500)),
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TestFolder;
    use std::time::Duration;

    /// Two files: the outer one's changes may change the inner one too.
    fn two_files(folder: &TestFolder) -> Arc<(TurnedFile, TurnedFile)> {
        let inner = TurnedFile::new(folder.path.join("inner.json"), None);
        let outer = TurnedFile::new(folder.path.join("outer.json"), Some(inner.turn()));
        Arc::new((outer, inner))
    }

    /// One more letter at the end of the file, `inside` done while its turn is held.
    fn longer(file: &TurnedFile, inside: impl FnOnce() -> Result<(), AppError>) -> Result<(), AppError> {
        file.change(|held| {
            let mut text = held.map_or_else(String::new, |held| String::from_utf8_lossy(held).into_owned());
            inside()?;
            text.push('x');
            Ok((Some(text), ()))
        })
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
            let letters = std::fs::read(file.path()).unwrap().len();
            assert_eq!(letters, 2 * TIMES, "{}: every change of both hands is in the file", file.path().display());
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
        assert_eq!(std::fs::read(files.0.path()).unwrap(), b"x", "the next change has the turn, and the file");
    }
}
