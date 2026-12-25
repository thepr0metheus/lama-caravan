//! Two documents with opposite jobs: what the cloud accounts ARE, and their keys. Both are cached on the file's own (inode, mtime, size): reading them was treated as free, and 502 blocks meant ~500 re-parses of a 99 KB file for ONE request. The key is the file's identity, not a timer: an operator who rotates a key is served the new one on the very next call.

use super::reading::Unreadable;
use super::turn::{TurnedFile, WritersTurn};
use rules::{AppError, PythonJson};
use serde_json::Value;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// A file's generation.
type FileKey = (u64, i128, u64);

/// A JSON document re-read only when the file itself changes.
pub struct CachedJsonStore {
    path: PathBuf,
    /// One generation only.
    cache: Mutex<Option<(FileKey, Arc<Value>)>>,
}

impl CachedJsonStore {
    /// The store of the file at `path`.
    pub fn new(path: PathBuf) -> Self {
        Self { path, cache: Mutex::new(None) }
    }

    /// Where it lives.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn key(&self) -> Option<FileKey> {
        let found = std::fs::metadata(&self.path).ok()?;
        Some((found.ino(), i128::from(found.mtime()) * 1_000_000_000 + i128::from(found.mtime_nsec()), found.size()))
    }

    /// The parsed document, or none when there is nothing usable: the caller says what absence means for its own document. A file we cannot parse is not a reason to fail the page that asked. It IS a reason not to cache, and a reason to keep a copy: unreadable, these read as "no accounts, no keys", and the next edit writes that emptiness over the file.
    pub fn read(&self, stamp: &str) -> Option<Arc<Value>> {
        if !self.path.exists() {
            return None;
        }
        let key = self.key();
        if let Some(key) = key {
            let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some((_, value)) = cache.as_ref().filter(|(held, _)| *held == key) {
                return Some(Arc::clone(value));
            }
        }
        let parsed = std::fs::read(&self.path).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok());
        let Some(parsed) = parsed else {
            // A look refuses nobody: a copy that fails here is tried again by the change that would write over the file, and refuses it.
            drop(Unreadable::keep(&self.path, stamp));
            return None;
        };
        let value = Arc::new(parsed);
        if let Some(key) = key {
            *self.cache.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, Arc::clone(&value)));
        }
        Some(value)
    }
}

/// `cloud-providers.json`: read from the cache of its generation, changed in its writers' turn alone (issue #762). There is no other way to
/// write it: a copy read before a change and written after it took away what was saved in between, and both edits were told "saved".
pub struct CloudStore {
    cached: CachedJsonStore,
    file: TurnedFile,
}

impl CloudStore {
    /// The store of the file at `path`. A change of the pools may change the clients inside it — a pool deleted takes their cables away —,
    /// so `clients`, the turn of `agent-proxies.json`, is taken inside this one's, never around it.
    pub fn new(path: PathBuf, clients: Arc<WritersTurn>) -> Self {
        Self { cached: CachedJsonStore::new(path.clone()), file: TurnedFile::new(path, Some(clients)) }
    }

    /// The parsed document, as `CachedJsonStore::read`.
    pub fn read(&self, stamp: &str) -> Option<Arc<Value>> {
        self.cached.read(stamp)
    }

    /// One change of the document, whole, in the writers' turn (`TurnedFile::change`): `edit` is given what the file holds now — read from
    /// the disk, for the cache may hold a generation of before —, and says the document it takes, or none to leave it as it is.
    pub fn change<R>(
        &self,
        stamp: &str,
        edit: impl FnOnce(Option<Value>) -> Result<(Option<Value>, R), AppError>,
    ) -> Result<R, AppError> {
        self.file.change(|held| {
            let document = held.and_then(|raw| serde_json::from_slice(raw).ok());
            if held.is_some() && document.is_none() {
                Unreadable::kept_or_refused(self.file.path(), stamp)?;
            }
            let (left, said) = edit(document)?;
            Ok((left.map(|document| Self::text(&document)), said))
        })
    }

    /// The file replaced by the text `text_of` makes of what it holds, in the same turn: a settings import, which brings the file as it was
    /// exported.
    pub fn replace(&self, text_of: impl FnOnce(Option<&[u8]>) -> Result<String, AppError>) -> Result<(), AppError> {
        self.file.change(|held| Ok((Some(text_of(held)?), ())))
    }

    /// The document as the file holds it: indented, UTF-8 as itself, with a trailing newline.
    fn text(document: &Value) -> String {
        let mut text = PythonJson::indented_letters(document);
        text.push('\n');
        text
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use files::AtomicFile;
    use serde_json::json;

    #[test]
    fn a_change_of_a_file_that_does_not_read_keeps_it_beside_first() {
        let folder = crate::tests::TestFolder::new("cached-change-unreadable");
        let path = folder.path.join("cloud-providers.json");
        let store = CloudStore::new(path.clone(), TurnedFile::new(folder.path.join("agent-proxies.json"), None).turn());
        std::fs::write(&path, "{\"pools\": [").unwrap();
        let said = store.change("s", |held| Ok((Some(json!({"pools": []})), held))).unwrap();
        assert_eq!(said, None, "the edit is told that nothing usable is there");
        let kept = std::fs::read_to_string(folder.path.join("cloud-providers.json.unreadable-s")).unwrap();
        assert_eq!(kept, "{\"pools\": [", "what was there is beside the file");
        assert_eq!(*store.read("s").unwrap(), json!({"pools": []}));
    }

    #[test]
    fn a_file_that_does_not_read_and_is_not_kept_is_not_changed() {
        let folder = crate::tests::TestFolder::new("cached-change-not-kept");
        let path = folder.path.join("cloud-providers.json");
        let store = CloudStore::new(path.clone(), TurnedFile::new(folder.path.join("agent-proxies.json"), None).turn());
        let change = |stamp| store.change(stamp, |_| Ok((Some(json!({"pools": []})), ())));
        std::fs::write(&path, "{\"pools\": [").unwrap();
        folder.takes_no_copy_of("cloud-providers.json", "s");
        assert_eq!(change("s").unwrap_err().status, 500);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"pools\": [", "the file is as it was");
        // Older copies of another text hinder no new one: they did, and the text of today was then written over with no copy at all.
        change("t").unwrap();
        let kept = std::fs::read_to_string(folder.path.join("cloud-providers.json.unreadable-t")).unwrap();
        assert_eq!(kept, "{\"pools\": [");
    }

    /// The crate's files under `folder`, tests aside, that say `word`, and how many times each does.
    fn who_says(word: &str, folder: &Path, found: &mut std::collections::BTreeMap<String, usize>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.path()) {
            if entry.is_dir() {
                who_says(word, &entry, found);
                continue;
            }
            let name = entry.strip_prefix(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().to_string_lossy().into_owned();
            let text = if name.ends_with(".rs") { std::fs::read_to_string(&entry).unwrap() } else { String::new() };
            let program = text.split("#[cfg(test)]").next().unwrap_or(&text);
            let times = program.matches(word).count();
            if times > 0 && !name.ends_with("tests.rs") {
                found.insert(name, times);
            }
        }
    }

    #[test]
    fn nobody_but_the_store_is_given_the_pools_file_to_write() {
        let mut found = std::collections::BTreeMap::new();
        who_says("cloud_providers_file", Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut found);
        // The path itself, the store over it, the settings' export and preview, which read it, and the copy kept before a machine's change.
        let known = [("app.rs", 1), ("fleet/machine_rows.rs", 1), ("paths.rs", 2), ("settings.rs", 1)];
        let known: Vec<(String, usize)> = known.map(|(name, times)| (name.to_string(), times)).into();
        assert_eq!(
            found.into_iter().collect::<Vec<_>>(),
            known,
            "a new place that names the file changes it by `CloudData::change`"
        );
    }

    #[test]
    fn a_new_generation_is_read_at_once_and_a_broken_file_is_kept() {
        let folder = std::env::temp_dir().join(format!("cached-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("doc.json");
        let store = CachedJsonStore::new(path.clone());
        assert!(store.read("s").is_none());
        AtomicFile::write(&path, b"{\"a\": 1}").unwrap();
        assert_eq!(*store.read("s").unwrap(), json!({"a": 1}));
        AtomicFile::write(&path, b"{\"a\": 2}").unwrap();
        assert_eq!(*store.read("s").unwrap(), json!({"a": 2}));
        std::fs::write(&path, "{").unwrap();
        assert!(store.read("s").is_none());
        assert!(folder.join("doc.json.unreadable-s").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
