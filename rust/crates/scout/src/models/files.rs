//! What is this scout's in its cache, and what files a model is.

use regex::{Regex, RegexBuilder};
use rules::{KeptCopies, StorePath};
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// `Path.resolve()`: the real path of what exists, the rest as it is said.
pub struct Resolved;

impl Resolved {
    /// `path` with its links followed as far as it exists.
    pub fn of(path: &Path) -> PathBuf {
        let absolute = if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir().map_or_else(|_| path.to_path_buf(), |here| here.join(path))
        };
        let mut existing = absolute.as_path();
        let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
        loop {
            if let Ok(real) = fs::canonicalize(existing) {
                let mut out = real;
                for part in rest.iter().rev() {
                    out.push(part);
                }
                return Self::without_dots(&out);
            }
            match (existing.file_name(), existing.parent()) {
                (Some(name), Some(parent)) => {
                    rest.push(name);
                    existing = parent;
                }
                _ => return Self::without_dots(&absolute),
            }
        }
    }

    fn without_dots(path: &Path) -> PathBuf {
        let mut out = PathBuf::new();
        for part in path.components() {
            match part {
                Component::ParentDir => {
                    out.pop();
                }
                Component::CurDir => {}
                other => out.push(other),
            }
        }
        out
    }

    /// Whether one of `pins`, all of them resolved, is `path`, lies in it or holds it.
    pub(super) fn meets(path: &Path, pins: &BTreeSet<PathBuf>) -> bool {
        let path = Self::of(path);
        pins.iter().any(|pin| path.starts_with(pin) || pin.starts_with(&path))
    }
}

/// A document as `json.dumps(value, indent=1)` writes it: what stands beside the models says what it said in Python, to the byte: a model's weight counts it.
pub struct OneSpaceJson;

impl OneSpaceJson {
    /// The text.
    pub fn text(value: &serde_json::Value) -> Result<String, serde_json::Error> {
        use serde_core::Serialize;
        let mut out = Vec::new();
        let mut writer = serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(b" "));
        value.serialize(&mut writer)?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

/// A folder's contents, its links not followed.
pub struct Walk;

impl Walk {
    /// Every entry under `folder`.
    pub fn entries(folder: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut todo = vec![folder.to_path_buf()];
        while let Some(current) = todo.pop() {
            let Ok(entries) = fs::read_dir(&current) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    todo.push(path.clone());
                }
                found.push(path);
            }
        }
        found.sort();
        found
    }
}

impl Walk {
    /// What `os.walk` calls the files under `folder`, each with its own size: a link to a folder is no file, and a link is measured as a link.
    pub fn files_with_sizes(folder: &Path) -> Vec<(PathBuf, u64)> {
        Self::entries(folder)
            .into_iter()
            .filter(|path| !path.is_dir())
            .filter_map(|path| path.symlink_metadata().ok().map(|meta| (path, meta.len())))
            .collect()
    }
}

/// The files this scout downloaded into its model cache: the only files it ever deletes there. The cache's folder is a setting, and a setting can name a folder the scout shares: deleting by
/// pattern there deletes the library. So a download is written down as it starts and when it lands, and what is not written down stays.
pub struct DownloadedFiles {
    cache_dir: Arc<dyn Fn() -> PathBuf + Send + Sync>,
    lock: Mutex<()>,
}

impl DownloadedFiles {
    const NAME: &'static str = KeptCopies::RECORD;

    /// The record of the folder `cache_dir` says, each time it is asked: the setting can change.
    pub fn new(cache_dir: Arc<dyn Fn() -> PathBuf + Send + Sync>) -> Self {
        Self { cache_dir, lock: Mutex::new(()) }
    }

    /// The record's own file, in the cache's folder.
    pub fn file(&self) -> PathBuf {
        (self.cache_dir)().join(Self::NAME)
    }

    fn read(&self) -> BTreeSet<String> {
        let said = fs::read(self.file()).ok().and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok());
        said.and_then(|said| said.as_array().cloned())
            .into_iter()
            .flatten()
            .map(|name| rules::Coerce::text(Some(&name)))
            .collect()
    }

    /// Nothing downloaded: no bookkeeping file either. A record that cannot be written leaves the last one: what it does not name stays, which is the safe way to be wrong.
    fn write(&self, names: &BTreeSet<String>) {
        let target = self.file();
        if names.is_empty() {
            drop(fs::remove_file(&target));
            return;
        }
        if let Some(folder) = target.parent() {
            drop(fs::create_dir_all(folder));
        }
        let text = OneSpaceJson::text(&json!(names)).unwrap_or_else(|_| "[]".to_string());
        let temporary = target.with_file_name(format!("{}.new", Self::NAME));
        if fs::write(&temporary, text).is_ok() {
            drop(fs::rename(&temporary, &target));
        }
    }

    /// The path inside the cache; `None` outside it: nothing there is this scout's.
    fn key(&self, path: &Path) -> Option<String> {
        let inside = Resolved::of(path);
        let base = Resolved::of(&(self.cache_dir)());
        Some(inside.strip_prefix(base).ok()?.to_string_lossy().into_owned())
    }

    fn locked(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes `path` down.
    pub fn add(&self, path: &Path) {
        if let Some(key) = self.key(path) {
            let _held = self.locked();
            let mut names = self.read();
            if names.insert(key) {
                self.write(&names);
            }
        }
    }

    /// Takes `path` off the record.
    pub fn forget(&self, path: &Path) {
        if let Some(key) = self.key(path) {
            let _held = self.locked();
            let mut names = self.read();
            if names.remove(&key) {
                self.write(&names);
            }
        }
    }

    /// What is on the record by the name `old` is written down as `new`: a copy renamed, still this scout's (issue #216). One writing of the record.
    pub fn renamed(&self, old: &str, new: &Path) {
        if let Some(new) = self.key(new) {
            let _held = self.locked();
            let mut names = self.read();
            if names.remove(old) {
                names.insert(new);
                self.write(&names);
            }
        }
    }

    /// Whether the two paths are one name, spelled in other letters: the disk of a Mac does not tell them apart.
    pub(super) fn is_one_name(one: &Path, other: &Path) -> bool {
        let Ok(one) = one.symlink_metadata() else { return false };
        let Ok(other) = other.symlink_metadata() else { return false };
        // A file may have two names, a folder has one.
        (one.dev(), one.ino()) == (other.dev(), other.ino()) && (one.is_dir() || one.nlink() == 1)
    }

    /// Gives what lies at `from` the free name `to` beside it, and the record with it; false: nothing was renamed. Both names are on the disk before it
    /// moves, and the one nothing lies at goes off the record after that: a scout that ends in between finds the copy by either (issue #763).
    pub(super) fn rename(&self, from: &Path, to: &Path) -> bool {
        let (Some(old), Some(new)) = (self.key(from), self.key(to)) else { return false };
        let _held = self.locked();
        let mut names = self.read();
        let is_there = from.symlink_metadata().is_ok();
        if !names.contains(&old) || (is_there && !Self::is_free_for(to, from)) {
            return false;
        }
        if is_there {
            let before = names.clone();
            names.insert(new);
            self.write(&names);
            if !self.is_on_disk(&names) || Self::give_name(from, to).is_err() {
                self.write(&before);
                return false;
            }
        }
        names.remove(&old);
        self.write(&names);
        is_there
    }

    /// Whether the record says `names`, and will after the power is cut.
    fn is_on_disk(&self, names: &BTreeSet<String>) -> bool {
        self.read() == *names && fs::File::open(self.file()).and_then(|file| file.sync_all()).is_ok()
    }

    /// Whether nothing lies at `to`, or `from` itself does, by a second name: a renaming was broken off there.
    fn is_free_for(to: &Path, from: &Path) -> bool {
        let Ok(there) = to.symlink_metadata() else { return true };
        // With one name alone, the two are one name in other letters, on a disk that does not tell them apart.
        from.symlink_metadata().is_ok_and(|here| (here.dev(), here.ino()) == (there.dev(), there.ino()) && here.nlink() > 1)
    }

    /// `rename(2)`, which would put a file in the place of another: a second name is made only where nothing lies.
    pub(super) fn give_name(from: &Path, to: &Path) -> io::Result<()> {
        match fs::hard_link(from, to) {
            Ok(()) => fs::remove_file(from),
            Err(_) if to.symlink_metadata().is_err() => fs::rename(from, to), // a folder has no second name, nor has any file on some disks
            Err(_) if Self::is_free_for(to, from) => fs::remove_file(from),
            Err(error) => Err(error),
        }
    }

    /// Whether `path` is written down.
    pub fn has(&self, path: &Path) -> bool {
        self.key(path).is_some_and(|key| self.read().contains(&key))
    }

    /// Whether the file at `rel` is this scout's: written down itself, or under a folder that is. The one rule of ownership, by the one rule
    /// of what lies in a place (`rules::StorePath`) that a rename of the library follows too.
    pub fn covers(names: &BTreeSet<String>, rel: &str) -> bool {
        names.contains(rel) || names.iter().any(|entry| StorePath::lies_in(rel, entry))
    }

    /// The files under `folder` this scout did not download: every file, hidden ones too, for a folder of them is written into.
    pub fn foreign_in(&self, folder: &Path) -> Vec<PathBuf> {
        let base = (self.cache_dir)();
        let names = self.read();
        Walk::entries(folder)
            .into_iter()
            .filter(|path| !path.symlink_metadata().is_ok_and(|meta| meta.is_dir()) && !path.is_dir())
            .filter(|path| match path.strip_prefix(&base) {
                Ok(rel) => !Self::covers(&names, &rel.to_string_lossy()),
                Err(_) => true,
            })
            .collect()
    }

    /// Forgets what is written down inside `folder` and `is_of` it: its own files, now that the folder is written down as a whole.
    pub fn forget_under(&self, folder: &Path, is_of: impl Fn(&Path) -> bool) {
        if let Some(key) = self.key(folder) {
            let _held = self.locked();
            let names = self.read();
            let base = (self.cache_dir)();
            let stays = |name: &&String| **name == key || !StorePath::lies_in(name, &key) || !is_of(&base.join(name.as_str()));
            let kept: BTreeSet<String> = names.iter().filter(stays).cloned().collect();
            if kept != names {
                self.write(&kept);
            }
        }
    }

    /// Everything written down, as paths.
    pub fn paths(&self) -> Vec<PathBuf> {
        let base = (self.cache_dir)();
        self.read().iter().map(|name| base.join(name)).collect()
    }

    /// What is written down, as paths inside the cache folder.
    pub fn names(&self) -> BTreeSet<String> {
        self.read()
    }
}

/// A GGUF in parts: `<stem>-00001-of-00002.gguf` and the rest beside it. An engine loads the first part and opens the others next to it by name, so a cell names only the first.
pub struct SplitGguf {
    part: Regex,
}

impl SplitGguf {
    /// The rule. Its pattern is this program's own text.
    pub fn new() -> Result<Self, regex::Error> {
        Ok(Self { part: RegexBuilder::new(r"^(.+)-(\d{5})(-of-)(\d{5})(\.gguf)$").case_insensitive(true).build()? })
    }

    /// Whether the file `name` is a later part of a set, the second or after: what counts the models of a folder counts the set once, by its first part.
    pub fn later_part(&self, name: &str) -> bool {
        let name = name.rsplit_once('/').map_or(name, |(_, name)| name);
        let index = self.part.captures(name).and_then(|found| found.get(2)).and_then(|index| index.as_str().parse::<u32>().ok());
        index.is_some_and(|index| index > 1)
    }

    /// The name the parts of a set share: `qwen-Q8-00001-of-00002.gguf` and its second part are both of `qwen-Q8`; a file that is not a part keeps its name. An engine loads the first part and opens the rest by name, so a set is one model to read about.
    pub fn stem<'a>(&self, name: &'a str) -> &'a str {
        let name = name.rsplit_once('/').map_or(name, |(_, name)| name);
        self.part.captures(name).and_then(|found| found.get(1)).and_then(|stem| name.get(stem.range())).unwrap_or(name)
    }

    /// Every part, the first first, when `path` names the first of several; `path` alone otherwise: a later part named by itself is a file like any other.
    pub fn parts(&self, path: &str) -> Vec<String> {
        if self.later_part(path) { vec![path.to_string()] } else { self.whole_of(path) }
    }

    /// Every part of the model `path` is a part of, the first first, whichever of them it is; `path` alone when it is no part.
    pub fn whole_of(&self, path: &str) -> Vec<String> {
        let (head, name) = path.rsplit_once('/').map_or(("", path), |(head, name)| (head, name));
        let separator = if path.contains('/') { "/" } else { "" };
        let Some(found) = self.part.captures(name) else {
            return vec![path.to_string()];
        };
        let word = |at: usize| found.get(at).map_or("", |word| word.as_str());
        let (index, count) = (word(2).parse::<u32>(), word(4).parse::<u32>());
        match (index, count) {
            (Ok(index), Ok(count)) if count >= 2 && (1..=count).contains(&index) => {
                (1..=count).map(|at| format!("{head}{separator}{}-{at:05}{}{}{}", word(1), word(3), word(4), word(5))).collect()
            }
            _ => vec![path.to_string()],
        }
    }

    /// The parts a start brings when it names `path`: every part, unless the controller's hint says how many of the first it brings (`parts`). Two files are not whole sets (2026-11-03): an
    /// IST-DAS DeepSeek set's sixth part is the shared Engram table, published apart under its own name, so the set brings the five named like it; and Unsloth's 5.8 MB first part of a 508 GB set is
    /// read only for its metadata, so it comes alone. The runner that names such a file says so; a number that is not 1 to the split's count is refused, not taken for another.
    pub fn brought(&self, path: &str, hint: Option<&serde_json::Value>) -> Result<Vec<String>, crate::errors::AppError> {
        let parts = self.parts(path);
        let Some(said) = hint.and_then(|hint| hint.get("parts")).filter(|said| !said.is_null()) else {
            return Ok(parts);
        };
        match said.as_u64().and_then(|count| usize::try_from(count).ok()) {
            Some(count) if (1..=parts.len()).contains(&count) => Ok(parts.into_iter().take(count).collect()),
            _ => Err(crate::errors::AppError::new(format!(
                "the start asks for {said} part(s) of {path}, which has {} — a number from 1 to {}",
                parts.len(),
                parts.len()
            ))),
        }
    }

    /// How many bytes a start's model files take on this machine: what the board counts a loading cell's reading against. `None` when no file could be measured: an unknown whole is no denominator.
    pub fn bytes_of(&self, paths: &[String]) -> Option<u64> {
        let mut total = 0;
        for path in paths.iter().filter(|path| !path.is_empty()) {
            let target = Path::new(path);
            if target.is_dir() {
                total += Walk::entries(target)
                    .iter()
                    .filter_map(|file| file.metadata().ok().filter(fs::Metadata::is_file))
                    .map(|meta| meta.len())
                    .sum::<u64>();
            } else {
                total += self.parts(path).iter().filter_map(|part| fs::metadata(part).ok()).map(|meta| meta.len()).sum::<u64>();
            }
        }
        (total > 0).then_some(total)
    }
}
