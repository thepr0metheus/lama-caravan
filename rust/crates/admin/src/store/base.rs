//! One persisted document. A document held in memory stands behind a lock, and a change is a closure: nothing can hold it across a call to the network.

use files::AtomicFile;
use os::LocalTime;
use rules::{AppError, PythonJson};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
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

/// A file we cannot USE, copied aside once before anything overwrites it.
pub struct Unreadable;

impl Unreadable {
    /// `<stem>.json.unreadable-<stamp>` beside it, with the file's own permissions: one of these documents holds the API keys. Once, not once per read: a caravan that keeps failing on the same file must not fill the folder. Failures are kept quiet on purpose: this is a net around a read, and a net that can refuse the read is worse than no net.
    pub fn keep(path: &Path, stamp: &str) {
        let (Some(parent), Some(stem)) = (path.parent(), path.file_stem().map(|stem| stem.to_string_lossy().into_owned())) else {
            return;
        };
        let start = format!("{stem}.json.unreadable-");
        // absent-ok: a folder that does not list has no copy to find, and the copy below fails the same way, in silence.
        let there = std::fs::read_dir(parent)
            .map(|names| names.flatten().any(|name| name.file_name().to_string_lossy().starts_with(&start)))
            .unwrap_or(false);
        if !there {
            // In silence, as the comment above says.
            drop(std::fs::copy(path, parent.join(format!("{start}{stamp}"))));
        }
    }

    /// `%Y%m%d-%H%M%S` of the local time.
    pub fn stamp(epoch: i64) -> String {
        LocalTime::of(epoch).map_or_else(|| epoch.to_string(), |local| local.compact())
    }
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
    #[cfg(test)]
    replacements: std::sync::atomic::AtomicUsize,
}

impl Store {
    /// The file's contents, or empty for a missing file AND for an unreadable one: a corrupt document is a bad start, not a dead process. A
    /// file that holds no object reads as empty too. With the text it holds, when it holds one.
    fn read_file(path: &Path) -> (Document, Option<String>) {
        let Ok(raw) = std::fs::read(path) else {
            return (Document::new(), None);
        };
        let doc = match serde_json::from_slice(&raw) {
            Ok(Value::Object(fields)) => fields,
            _ => Document::new(),
        };
        (doc, String::from_utf8(raw).ok())
    }

    /// The store of the file at `path`.
    pub fn open(path: PathBuf) -> Self {
        let (doc, held) = Self::read_file(&path);
        Self {
            path,
            doc: Mutex::new(doc),
            held: Mutex::new(held),
            touched: AtomicBool::new(false),
            follower: OnceLock::new(),
            #[cfg(test)]
            replacements: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    /// Successful file replacements, including those by competing writers.
    #[cfg(test)]
    pub(crate) fn replacements(&self) -> usize {
        self.replacements.load(Ordering::Relaxed)
    }

    /// Where it lives.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn locked(&self) -> impl std::ops::DerefMut<Target = Document> + '_ {
        #[cfg(test)]
        crate::tests::RightsHeld::assert_none();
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
        AtomicFile::write(&self.path, text.as_bytes())?;
        #[cfg(test)]
        self.replacements.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// Serialize with keep and replace (held before doc). Keep readers and edits out until local publication ends.
    /// No callback may re-enter the store or call the network. After rename, publish must be infallible.
    /// The follower sees the published document under the lock, before `publish`, as it sees every change (#735).
    pub fn commit<R>(
        &self,
        edit: impl FnOnce(&mut Document) -> Result<R, AppError>,
        shape: impl FnOnce(&mut Document),
        publish: impl FnOnce(&R),
    ) -> Result<R, CommitError> {
        let mut held = self.writer();
        let mut doc = self.locked();
        let mut candidate = doc.clone();
        let result = edit(&mut candidate).map_err(CommitError::Rejected)?;
        let text = Self::text(candidate.clone(), shape);
        self.write(&text).map_err(CommitError::Write)?;
        *doc = candidate;
        self.tell(&doc);
        *held = Some(text);
        self.touched.store(false, Ordering::SeqCst);
        publish(&result);
        Ok(result)
    }

    /// The document on disk as `shaped` makes it of a copy, unless the file holds that very text already; whether it wrote. Indented
    /// because this file is read and hand-edited during incidents. A write that fails leaves the change waiting for the next one.
    pub fn keep(&self, shaped: impl FnOnce(&mut Document)) -> std::io::Result<bool> {
        let mut held = self.writer();
        let doc = {
            let doc = self.locked();
            self.touched.store(false, Ordering::SeqCst);
            doc.clone()
        };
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

    /// The file replaced by `text`, as a settings import brings it, and the document by what it says, in the writers' turn: no write of
    /// the document as it was can come between the two and undo the import.
    pub fn replace(&self, text: &str) -> std::io::Result<()> {
        let mut held = self.writer();
        self.write(text)?;
        let (fresh, written) = Self::read_file(&self.path);
        let mut doc = self.locked();
        *doc = fresh;
        self.tell(&doc);
        drop(doc);
        *held = written;
        Ok(())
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed test stops at the violated invariant")]

    use super::*;
    use crate::tests::TestFolder;
    use serde_json::json;
    use std::sync::{Barrier, TryLockError};
    use std::thread;

    #[test]
    fn transfer_commit_serializes_writers() {
        let folder = TestFolder::new("store-commit-writers");
        let store = Store::open(folder.path.join("state.json"));
        let before = json!({"left":1,"right":1});
        let after = json!({"left":2,"right":2});
        let imported = json!({"left":3,"right":3});
        for replace in [false, true] {
            let editing = Barrier::new(2);
            let publishing = Barrier::new(2);
            let released = Barrier::new(2);
            store.replace(&before.to_string()).unwrap();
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
                        store.replace(&imported.to_string()).unwrap();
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

    #[test]
    fn transfer_commit_includes_edits_after_a_background_snapshot() {
        let folder = TestFolder::new("store-commit-snapshot");
        let store = Store::open(folder.path.join("state.json"));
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
        let store = Store::open(folder.path.join("state.json"));
        store.replace(r#"{"left":1,"right":1}"#).unwrap();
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
        assert_eq!(Store::open(store.path().to_owned()).read(Clone::clone), store.read(Clone::clone));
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
        let store = Store::open(folder.path.join("state.json"));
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
        let store = Store::open(folder.path.join("state.json"));
        store.replace(r#"{"before":1}"#).unwrap();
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
