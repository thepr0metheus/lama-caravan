//! One persisted document. A document held in memory stands behind a lock, and a change is a closure: nothing can hold it across a call to the network.

use files::AtomicFile;
use os::LocalTime;
use rules::PythonJson;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

/// The empty object a document starts as.
pub type Document = Map<String, Value>;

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

/// A document on disk, loaded once and changed in place; its file written only with a text it does not hold yet.
pub struct Store {
    path: PathBuf,
    doc: Mutex<Document>,
    /// The text the file holds: the last one written, or the file's own as it was read; none while there is no file to hold one. The lock
    /// is also the writers' turn: two writes of two moments never cross.
    held: Mutex<Option<String>>,
    /// Whether the document was changed since the file last took it. A change cannot tell a look from a change of its own, so any says so;
    /// the text compared before a write is what tells them apart.
    touched: AtomicBool,
    /// How many changes the document took in memory since the start: what a copy of a part of it compares, to know it is still the
    /// document's (`changes`).
    changes: AtomicU64,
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
        Self { path, doc: Mutex::new(doc), held: Mutex::new(held), touched: AtomicBool::new(false), changes: AtomicU64::new(0) }
    }

    /// Where it lives.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn locked(&self) -> MutexGuard<'_, Document> {
        self.doc.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A look at the document.
    pub fn read<R>(&self, look: impl FnOnce(&Document) -> R) -> R {
        look(&self.locked())
    }

    /// A look at the document if nobody holds it now; none while somebody does. What a request asks before its turn at the intake
    /// (web/admission.rs) reads so, from a copy it keeps (`changes`): such a request never waits for the lock (issue #735).
    pub fn try_read<R>(&self, look: impl FnOnce(&Document) -> R) -> Option<R> {
        match self.doc.try_lock() {
            Ok(doc) => Some(look(&doc)),
            Err(TryLockError::Poisoned(poisoned)) => Some(look(&poisoned.into_inner())),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// A change of the document, in memory: the file takes it with its next write (`keep`).
    pub fn change<R>(&self, edit: impl FnOnce(&mut Document) -> R) -> R {
        let mut doc = self.locked();
        self.touched.store(true, Ordering::SeqCst);
        self.changes.fetch_add(1, Ordering::SeqCst);
        edit(&mut doc)
    }

    /// The changes the document took so far: a copy made at this count is the document's while the count stays. Read with no lock;
    /// counted when a change takes the lock, so a copy made after a look at the count is never older than the count says.
    pub fn changes(&self) -> u64 {
        self.changes.load(Ordering::SeqCst)
    }

    /// Whether a change came since the file last took the document.
    pub fn touched(&self) -> bool {
        self.touched.load(Ordering::SeqCst)
    }

    /// The document on disk as `shaped` makes it of a copy, unless the file holds that very text already; whether it wrote. Indented
    /// because this file is read and hand-edited during incidents. A write that fails leaves the change waiting for the next one.
    pub fn keep(&self, shaped: impl FnOnce(&mut Document)) -> std::io::Result<bool> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let mut doc = {
            let doc = self.locked();
            self.touched.store(false, Ordering::SeqCst);
            doc.clone()
        };
        shaped(&mut doc);
        let text = PythonJson::indented(&Value::Object(doc));
        if held.as_deref() == Some(text.as_str()) {
            return Ok(false);
        }
        let written = self
            .path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| AtomicFile::write(&self.path, text.as_bytes()));
        if let Err(error) = written {
            self.touched.store(true, Ordering::SeqCst);
            return Err(error);
        }
        *held = Some(text);
        Ok(true)
    }

    /// The file replaced by `text`, as a settings import brings it, and the document by what it says, in the writers' turn: no write of
    /// the document as it was can come between the two and undo the import.
    pub fn replace(&self, text: &str) -> std::io::Result<()> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        self.path.parent().map_or(Ok(()), std::fs::create_dir_all)?;
        AtomicFile::write(&self.path, text.as_bytes())?;
        let (fresh, written) = Self::read_file(&self.path);
        let mut doc = self.locked();
        self.changes.fetch_add(1, Ordering::SeqCst);
        *doc = fresh;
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
