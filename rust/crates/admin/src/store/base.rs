//! One persisted document. A document held in memory stands behind a lock, and a change is a closure: nothing can hold it across a call to the network.

use super::reading::FirstReading;
use files::{AtomicFile, Reading, Unread, Unreadable};
use os::clock::Clock;
use rules::{AppError, PythonJson};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// The empty object a document starts as.
pub type Document = Map<String, Value>;

/// What keeps a part of a document beside it, for readers that must not wait for the document's lock: told the document as each change in
/// memory left it, under the document's lock, before the next change can come. A copy made in `saw` is so the document's own as the last
/// finished change left it (issue #735: the names of the cells' pages, fleet/cell_page.rs).
pub trait Follower: Send + Sync {
    /// The document as a change left it, read under its lock. Quick, and with no other lock a writer of the document may hold.
    fn saw(&self, doc: &Document);
}

/// Both failures precede publication. Only the caller knows how to describe a failed write to its client.
#[derive(Debug)]
pub enum CommitError {
    /// The edit rejected its candidate before any write.
    Rejected(AppError),
    /// The file could not be replaced. The old document and pending edits remain live.
    Write(std::io::Error),
}

/// A document loaded once. Ordinary changes wait for the writer. A checked change replaces the file before publication.
pub struct Store {
    #[cfg(test)]
    independent: bool,
    /// Whether the file's owner alone may read it.
    private: bool,
    path: PathBuf,
    doc: Mutex<Document>,
    /// The text the file holds: the last one written, or the file's own as it was read; none while there is no file to hold one. The lock
    /// is also the writers' turn: two writes of two moments never cross.
    held: Mutex<Option<String>>,
    /// Whether the document was changed since the file last took it. A change cannot tell a look from a change of its own, so any says so;
    /// the text compared before a write is what tells them apart.
    touched: AtomicBool,
    /// What is told each change, under the lock (`follow`); none for a store nothing follows.
    follower: OnceLock<Arc<dyn Follower>>,
    /// The file, while it is there and did not read: the document is then the caravan's own, in memory alone, and the file stays as it is,
    /// byte for byte. None of the writers below touches it; `replace` does, once it is kept beside.
    unread: Mutex<Option<Unread>>,
    /// How often the file was written, by whichever writer.
    replacements: AtomicUsize,
}

impl Store {
    /// A document acquired after agent grants. Its edits must never look up settings or take any other lock.
    pub(crate) fn independent(path: PathBuf, clock: &dyn Clock) -> Self {
        Self::start(path, clock, true)
    }

    /// The same, in a file its owner alone reads: the operator's password is guessed from it by whoever has a copy.
    pub(crate) fn private(path: PathBuf, clock: &dyn Clock) -> Self {
        AtomicFile::narrow(&path);
        Self { private: true, ..Self::independent(path, clock) }
    }

    /// The store of the file at `path`. A file that does not read is a bad start, not a dead process: the document is empty, and `unread` says so.
    /// `clock` counts the seconds a disk that refuses the file is given.
    pub fn open(path: PathBuf, clock: &dyn Clock) -> Self {
        Self::start(path, clock, false)
    }

    fn start(path: PathBuf, clock: &dyn Clock, independent: bool) -> Self {
        let (doc, held, unread) = match FirstReading::patient(&path, clock) {
            Reading::Absent => (Document::new(), None, None),
            Reading::Read(doc, text) => (doc, Some(text), None),
            Reading::Broken(why) | Reading::Refused(why) => {
                (Document::new(), None, Some(FirstReading::unread(&path, why, independent)))
            }
        };
        Self {
            #[cfg(test)]
            independent,
            private: false,
            path,
            doc: Mutex::new(doc),
            held: Mutex::new(held),
            touched: AtomicBool::new(false),
            follower: OnceLock::new(),
            unread: Mutex::new(unread),
            replacements: AtomicUsize::new(0),
        }
    }

    /// The file, when it is there and did not read: which one and why. None for a file that read, and for no file at all. The one place that says
    /// so. While it stands the lists in memory are not the operator's, and neither "nobody needs it" nor "there is no such assembly" follows from
    /// them. It goes with a start that reads the file, or with a settings file loaded over it (`replace`).
    pub fn unread(&self) -> Option<Unread> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("Store.unread");
        self.unread.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Whether the file holds a document this store read or wrote. No at a first start, and no while the file is unread: nothing of before a
    /// migration is there to be copied beside it.
    pub fn has_file(&self) -> bool {
        self.writer().is_some()
    }

    /// How often the file took another text, those of competing writers among them: another number, and the settings changed.
    pub(crate) fn replacements(&self) -> usize {
        self.replacements.load(Ordering::Relaxed)
    }

    /// Where it lives.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn locked(&self) -> impl std::ops::DerefMut<Target = Document> + '_ {
        #[cfg(test)]
        if self.independent {
            crate::tests::DocumentHeld::forbid("independent document");
        } else {
            crate::tests::RightsHeld::assert_none();
        }
        let doc = self.doc.lock().unwrap_or_else(PoisonError::into_inner);
        #[cfg(test)]
        let doc = crate::tests::DocumentHeld::new(doc);
        doc
    }

    fn writer(&self) -> MutexGuard<'_, Option<String>> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("Store.held");
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A look at the document.
    pub fn read<R>(&self, look: impl FnOnce(&Document) -> R) -> R {
        look(&self.locked())
    }

    /// `follower` told the document as it is now and then every change, under the lock both times: no change comes between its first
    /// look and its next, the opening's and the migrations' before it included. A store has one follower: a second is told nothing.
    pub fn follow(&self, follower: Arc<dyn Follower>) {
        let doc = self.locked();
        if self.follower.set(Arc::clone(&follower)).is_ok() {
            follower.saw(&doc);
        }
    }

    /// The follower told the document as a change left it, the lock still held.
    fn tell(&self, doc: &Document) {
        if let Some(follower) = self.follower.get() {
            follower.saw(doc);
        }
    }

    /// A change of the document, in memory: the file takes it with its next write (`keep`); the follower sees it before the lock goes.
    /// A change that panics is not told: what it left is no finished change, and the next one tells the whole document.
    pub fn change<R>(&self, edit: impl FnOnce(&mut Document) -> R) -> R {
        #[cfg(test)]
        crate::tests::Meanwhile::comes();
        let mut doc = self.locked();
        self.touched.store(true, Ordering::SeqCst);
        let result = edit(&mut doc);
        self.tell(&doc);
        result
    }

    /// Whether a change came since the file last took the document.
    pub fn touched(&self) -> bool {
        self.touched.load(Ordering::SeqCst)
    }

    /// Shape only the copy for disk. The in-memory document can include live readings.
    fn text(mut doc: Document, shape: impl FnOnce(&mut Document)) -> String {
        shape(&mut doc);
        PythonJson::indented(&Value::Object(doc))
    }

    fn write(&self, text: &str) -> std::io::Result<()> {
        let replaced = if self.private { AtomicFile::write_private } else { AtomicFile::write };
        replaced(&self.path, text.as_bytes())?;
        self.replacements.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// Serialize with keep and replace (held before doc). Keep readers and edits out until local publication ends.
    /// No callback may re-enter the store or call the network. After rename, publish must be infallible.
    /// The follower sees the published document under the lock, before `publish`, as it sees every change (#735).
    /// While the file is unread the change lives in memory alone, as every other one does.
    pub fn commit<R>(
        &self,
        edit: impl FnOnce(&mut Document) -> Result<R, AppError>,
        shape: impl FnOnce(&mut Document),
        publish: impl FnOnce(&R),
    ) -> Result<R, CommitError> {
        let mut held = self.writer();
        // Asked before the document's lock, under which no other one is taken: it changes in this very turn alone.
        let unread = self.unread().is_some();
        let mut doc = self.locked();
        let mut candidate = doc.clone();
        let result = edit(&mut candidate).map_err(CommitError::Rejected)?;
        if !unread {
            let text = Self::text(candidate.clone(), shape);
            self.write(&text).map_err(CommitError::Write)?;
            *held = Some(text);
        }
        *doc = candidate;
        self.tell(&doc);
        self.touched.store(false, Ordering::SeqCst);
        publish(&result);
        Ok(result)
    }

    /// The document on disk as `shaped` makes it of a copy, unless the file holds that very text already; whether it wrote. Indented
    /// because this file is read and hand-edited during incidents. A write that fails leaves the change waiting for the next one. A file that is
    /// there and did not read takes nothing: what it holds may be every setting there is, and the next start reads it again.
    pub fn keep(&self, shaped: impl FnOnce(&mut Document)) -> std::io::Result<bool> {
        let mut held = self.writer();
        let doc = {
            let doc = self.locked();
            self.touched.store(false, Ordering::SeqCst);
            doc.clone()
        };
        if self.unread().is_some() {
            return Ok(false);
        }
        let text = Self::text(doc, shaped);
        if held.as_deref() == Some(text.as_str()) {
            return Ok(false);
        }
        if let Err(error) = self.write(&text) {
            self.touched.store(true, Ordering::SeqCst);
            return Err(error);
        }
        *held = Some(text);
        Ok(true)
    }

    /// The file replaced by the text `brought` makes of the document as it stands, as a settings import brings it, and the document by what it says, in
    /// the writers' turn: no write comes between that look and the end, so none is forgotten by the import and none undoes it. The one way over a file
    /// that did not read: it is kept beside under `stamp` first, and a file that cannot be kept refuses the import. A text that is no document
    /// replaces nothing.
    pub fn replace(&self, stamp: &str, brought: impl FnOnce(&Document) -> String) -> std::io::Result<()> {
        let mut held = self.writer();
        let text = brought(&self.locked());
        let Reading::Read(fresh, written) = Reading::said(text.into_bytes()) else {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "what is loaded holds no JSON object"));
        };
        self.kept_in_turn(stamp)?;
        self.write(&written)?;
        let mut doc = self.locked();
        *doc = fresh;
        self.tell(&doc);
        drop(doc);
        *held = Some(written);
        *self.unread.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }

    /// The file that did not read, kept beside itself; nothing to do while there is none. Asked before an import writes its first file, so that a
    /// refusal leaves every setting as it was. It waits for the writers' turn: by then another import may have written its own over the file, and what
    /// is there reads.
    pub fn unread_kept(&self, stamp: &str) -> std::io::Result<Option<PathBuf>> {
        let turn = self.writer();
        let kept = self.kept_in_turn(stamp);
        drop(turn);
        kept
    }

    /// The same for `replace`, which has the turn.
    fn kept_in_turn(&self, stamp: &str) -> std::io::Result<Option<PathBuf>> {
        let Some(unread) = self.unread() else {
            return Ok(None);
        };
        let failed = |error: std::io::Error| {
            std::io::Error::new(
                error.kind(),
                format!("{} did not read ({}) and is not kept beside: {error}", unread.file, unread.why),
            )
        };
        Unreadable::kept(&self.path, stamp).map_err(failed)
    }

    /// A map under `name`, guaranteed to exist and to have `keys`: what a seed does. In place, and never over a value that is there.
    pub fn section<'doc>(doc: &'doc mut Document, name: &str, keys: &[&str]) -> &'doc mut Document {
        let section = doc.entry(name.to_string()).or_insert_with(|| Value::Object(Map::new()));
        if !section.is_object() {
            *section = Value::Object(Map::new());
        }
        match section {
            Value::Object(fields) => {
                for key in keys {
                    fields.entry((*key).to_string()).or_insert_with(|| Value::Object(Map::new()));
                }
                fields
            }
            _ => unreachable!("it was made an object above"),
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed test stops at the violated invariant")]

    use super::*;
    use crate::tests::TestFolder;
    use os::clock::SystemClock;
    use serde_json::json;
    use std::sync::{Barrier, TryLockError};
    use std::thread;

    /// Two settings files loaded at once over a file that did not read. The second waits for the writers' turn, and by then the first has written its own
    /// over it: there is nothing left to keep beside.
    #[test]
    fn a_load_that_waited_for_another_keeps_no_copy_of_what_the_other_brought() {
        let folder = TestFolder::new("store-two-loads");
        let path = folder.path.join("state.json");
        std::fs::write(&path, "{").unwrap();
        let store = Store::open(path.clone(), &SystemClock::new());
        let turn = store.held.lock().unwrap();
        thread::scope(|scope| {
            let second = scope.spawn(|| store.unread_kept("second"));
            thread::sleep(std::time::Duration::from_millis(100));
            // The first load, as `replace` does it with the turn in its hands.
            Unreadable::keep(&path, "first").unwrap();
            std::fs::write(&path, "{}").unwrap();
            *store.unread.lock().unwrap() = None;
            drop(turn);
            assert_eq!(second.join().unwrap().unwrap(), None, "nothing to keep");
        });
        let beside = std::fs::read_dir(&folder.path).unwrap().map(|one| one.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<String> = beside.collect();
        names.sort();
        assert_eq!(names, ["state.json", "state.json.unreadable-first"], "the file that did not read, once");
    }

    #[test]
    fn transfer_commit_serializes_writers() {
        let folder = TestFolder::new("store-commit-writers");
        let store = Store::open(folder.path.join("state.json"), &SystemClock::new());
        let before = json!({"left":1,"right":1});
        let after = json!({"left":2,"right":2});
        let imported = json!({"left":3,"right":3});
        for replace in [false, true] {
            let editing = Barrier::new(2);
            let publishing = Barrier::new(2);
            let released = Barrier::new(2);
            store.replace("s", |_| before.to_string()).unwrap();
            store.change(|doc| doc.insert("right".into(), json!(0)));
            let replacements = store.replacements.load(Ordering::Relaxed);
            thread::scope(|scope| {
                let writer = scope.spawn(|| {
                    editing.wait();
                    let held = matches!(store.held.try_lock(), Err(TryLockError::WouldBlock));
                    let locked = matches!(store.doc.try_lock(), Err(TryLockError::WouldBlock));
                    editing.wait();
                    publishing.wait();
                    let still_held = matches!(store.held.try_lock(), Err(TryLockError::WouldBlock));
                    let still_locked = matches!(store.doc.try_lock(), Err(TryLockError::WouldBlock));
                    let file = std::fs::read(store.path());
                    let count = store.replacements.load(Ordering::Relaxed);
                    let pending = store.touched();
                    released.wait();
                    if replace {
                        store.replace("s", |_| imported.to_string()).unwrap();
                    } else {
                        assert!(!store.keep(|_| {}).unwrap());
                    }
                    assert!(held && locked && still_held && still_locked);
                    assert_eq!(count, replacements + 1);
                    assert!(!pending);
                    assert_eq!(file.unwrap(), PythonJson::indented(&after).as_bytes());
                });
                store
                    .commit(
                        |doc| {
                            doc.insert("left".into(), json!(2));
                            editing.wait();
                            editing.wait();
                            doc.insert("right".into(), json!(2));
                            Ok(())
                        },
                        |_| {},
                        |_| {
                            publishing.wait();
                            released.wait();
                        },
                    )
                    .unwrap();
                writer.join().unwrap();
            });
            let expected = if replace { &imported } else { &after };
            assert_eq!(&store.read(|doc| Value::Object(doc.clone())), expected);
            assert_eq!(&serde_json::from_slice::<Value>(&std::fs::read(store.path()).unwrap()).unwrap(), expected);
            assert_eq!(store.replacements.load(Ordering::Relaxed), replacements + 1 + usize::from(replace));
        }
    }

    /// A step written while a settings file waits for its turn is in the document the file is laid over (#772): a load that had looked before its turn
    /// would put back what was there before the step.
    #[test]
    fn a_load_looks_at_the_document_in_its_own_turn_and_forgets_no_step_written_before_it() {
        let folder = TestFolder::new("store-load-turn");
        let store = Store::open(folder.path.join("state.json"), &SystemClock::new());
        store.replace("s", |_| json!({"step": 1, "set": "before"}).to_string()).unwrap();
        thread::scope(|scope| {
            let step = |doc: &mut Document| {
                scope.spawn(|| store.replace("s", |now| json!({"step": now["step"], "set": "loaded"}).to_string()).unwrap());
                // A load that waits for nothing has looked by the end of this.
                thread::sleep(std::time::Duration::from_millis(100));
                doc.insert("step".into(), json!(2));
                Ok(())
            };
            store.commit(step, |_| {}, |()| {}).unwrap();
        });
        assert_eq!(store.read(|doc| Value::Object(doc.clone())), json!({"step": 2, "set": "loaded"}));
    }

    #[test]
    fn transfer_commit_includes_edits_after_a_background_snapshot() {
        let folder = TestFolder::new("store-commit-snapshot");
        let store = Store::open(folder.path.join("state.json"), &SystemClock::new());
        store.change(|doc| doc.insert("before".into(), json!(1)));
        let copied = Barrier::new(2);
        let resume = Barrier::new(2);
        thread::scope(|scope| {
            scope.spawn(|| {
                let wrote = store.keep(|snapshot| {
                    copied.wait();
                    resume.wait();
                    assert!(!snapshot.contains_key("during"));
                });
                assert!(wrote.unwrap());
            });
            copied.wait();
            // keep has released doc but still holds the writer's turn.
            store.change(|doc| doc.insert("during".into(), json!(2)));
            resume.wait();
            store
                .commit(
                    |candidate| {
                        assert_eq!(candidate["during"], 2);
                        candidate.insert("after".into(), json!(3));
                        Ok(())
                    },
                    |_| {},
                    |_| {},
                )
                .unwrap();
        });
        let expected = json!({"before":1,"during":2,"after":3});
        assert_eq!(Value::Object(store.read(Clone::clone)), expected);
        assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(store.path()).unwrap()).unwrap(), expected);
        assert_eq!(store.replacements.load(Ordering::Relaxed), 2);
        assert!(!store.touched());
    }

    #[test]
    fn transfer_commit_readers_and_later_edits_wait_for_publication() {
        let folder = TestFolder::new("store-commit-readers");
        let store = Store::open(folder.path.join("state.json"), &SystemClock::new());
        store.replace("s", |_| r#"{"left":1,"right":1}"#.to_string()).unwrap();
        let ready = Barrier::new(3);
        let start = Barrier::new(3);
        let published = AtomicBool::new(false);
        let wait = || {
            ready.wait();
            let locked = matches!(store.doc.try_lock(), Err(TryLockError::WouldBlock));
            start.wait();
            assert!(locked);
        };
        thread::scope(|scope| {
            scope.spawn(|| {
                wait();
                store.read(|doc| {
                    assert!(published.load(Ordering::SeqCst));
                    assert_eq!((&doc["left"], &doc["right"]), (&json!(2), &json!(2)));
                });
            });
            scope.spawn(|| {
                wait();
                store.change(|doc| {
                    assert!(published.load(Ordering::SeqCst));
                    doc.insert("later".into(), json!(3));
                });
            });
            store
                .commit(
                    |doc| {
                        doc.insert("left".into(), json!(2));
                        ready.wait();
                        start.wait();
                        doc.insert("right".into(), json!(2));
                        Ok(())
                    },
                    |_| {},
                    |_| published.store(true, Ordering::SeqCst),
                )
                .unwrap();
        });
        assert!(store.touched());
        assert_eq!(Value::Object(store.read(Clone::clone)), json!({"left":2,"right":2,"later":3}));
        assert!(store.keep(|_| {}).unwrap());
        assert_eq!(Store::open(store.path().to_owned(), &SystemClock::new()).read(Clone::clone), store.read(Clone::clone));
    }

    /// Issue #735 with #734: a follower of the document (the names of the cells' pages, fleet/cell_page.rs) is told every document the
    /// store publishes, a checked change's too, or it keeps the one before until some other change comes.
    #[test]
    fn transfer_commit_tells_the_follower_what_it_published_and_a_rejection_tells_nothing() {
        struct Seen(Mutex<Vec<Value>>);
        impl Follower for Seen {
            fn saw(&self, doc: &Document) {
                self.0.lock().unwrap().push(Value::Object(doc.clone()));
            }
        }
        let folder = TestFolder::new("store-commit-follower");
        let store = Store::open(folder.path.join("state.json"), &SystemClock::new());
        let seen = Arc::new(Seen(Mutex::new(Vec::new())));
        store.follow(Arc::clone(&seen) as Arc<dyn Follower>);
        let committed = store.commit(
            |doc| {
                doc.insert("moved".into(), json!(1));
                Ok(())
            },
            |_| {},
            |()| assert_eq!(seen.0.lock().unwrap().last(), Some(&json!({"moved": 1})), "told before the caller publishes"),
        );
        committed.unwrap();
        assert_eq!(seen.0.lock().unwrap().last(), Some(&json!({"moved": 1})), "the follower saw the committed document");
        let told = seen.0.lock().unwrap().len();
        let rejected = store.commit(
            |doc| {
                doc.clear();
                Err::<(), _>(AppError::new("invalid"))
            },
            |_| {},
            |()| {},
        );
        assert!(matches!(rejected, Err(CommitError::Rejected(_))));
        assert_eq!(seen.0.lock().unwrap().len(), told, "negative: a rejected change publishes nothing and tells nothing");
    }

    #[test]
    fn transfer_commit_rejection_keeps_the_last_text_and_skips_shaping() {
        let folder = TestFolder::new("store-commit-rejected");
        let store = Store::open(folder.path.join("state.json"), &SystemClock::new());
        store.replace("s", |_| r#"{"before":1}"#.to_string()).unwrap();
        let replacements = store.replacements.load(Ordering::Relaxed);
        let (mut shaped, mut published) = (false, false);
        let failure = store.commit(
            |doc| {
                doc.clear();
                Err::<(), _>(AppError::new("invalid"))
            },
            |_| shaped = true,
            |_| published = true,
        );
        assert!(matches!(failure, Err(CommitError::Rejected(_))));
        assert!(!shaped && !published);
        assert_eq!(store.replacements.load(Ordering::Relaxed), replacements);
        assert_eq!(store.held.lock().unwrap().as_deref(), Some(r#"{"before":1}"#));
        assert_eq!(store.read(|doc| doc["before"].clone()), 1);
    }
}
