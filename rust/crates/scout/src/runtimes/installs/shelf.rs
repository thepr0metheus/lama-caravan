//! The engines' folders on this machine, `~/engines/<id>/<version>`, and the mark that makes one the installer's: `.caravan-engine.json`
//! in it, written when its install starts and again when it ends. A folder with no mark is not the installer's — an engine's home of
//! before (`~/engines/vllm` is a venv, issue #7) or the owner's own — and is neither listed nor removed.

use crate::models::Walk;
use rules::{Coerce, EngineFolder};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// What a version's mark says of its install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkState {
    /// Its install runs, or ran until the scout stopped under it.
    Installing,
    /// Installed whole.
    Installed,
    /// Its install failed; the mark says why.
    Failed,
}

impl MarkState {
    const ALL: [Self; 3] = [Self::Installing, Self::Installed, Self::Failed];

    /// The state a mark's word says; none for a word that is none of them.
    pub fn of(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.word() == word)
    }

    /// Its word in the mark and in the listing.
    pub fn word(self) -> &'static str {
        match self {
            Self::Installing => "installing",
            Self::Installed => "installed",
            Self::Failed => "failed",
        }
    }
}

/// The folders, and what was found in them at the last look.
pub struct EngineShelf {
    root: PathBuf,
    /// Orders scans so an older snapshot cannot replace a newer one.
    scanning: Mutex<()>,
    /// `None` before the first look: not known yet, which is no empty shelf.
    listing: Mutex<Option<Vec<Value>>>,
}

impl EngineShelf {
    /// The mark's name: the rule of an engine's home reads it too (`rules::EngineHome`), so a folder this marks is a version to both.
    pub const MARK: &'static str = rules::EngineHome::MARK;

    /// The shelf under `root`, `~/engines`.
    pub fn new(root: PathBuf) -> Self {
        Self { root, scanning: Mutex::new(()), listing: Mutex::new(None) }
    }

    /// The folder of `engine`'s `version`: two words `EngineFolder` holds, so the path stays under the root.
    pub fn folder(&self, engine: &str, version: &str) -> PathBuf {
        self.root.join(engine).join(version)
    }

    /// What stands in `engine`'s folder that is no version of its package: a folder with no mark, a file, a hidden one — the home of before
    /// of an engine installed before it had a package (`~/engines/basalt/releases`, a venv that is `~/engines/moonshine` itself). The first
    /// of them by name; none when the folder holds versions alone, or is not there. A version installed among them would mix two installs
    /// in one folder, and removing the old one would take the version with it (`rules::EngineHome`). The folder of `version` itself is
    /// left to the install of it, which says what stands there in its own words.
    pub fn stray(&self, engine: &str, version: &str) -> Option<PathBuf> {
        Self::strays(&self.root.join(engine), Some(version)).into_iter().next()
    }

    /// The home of before `~/engines/<name>` — where the rule of an engine's home placed a new one before the engine had a package
    /// (`rules::EngineHome::Root`; its names, `rules::HomesBefore`) —, when one stands there: a folder that is no version itself, holding
    /// something that is no version of a package, by the installer's own reading (`stray`). None for a folder of versions alone, an empty
    /// one, a version's own folder, or none: what the installer would put a version beside is what stands.
    pub fn home_before(&self, name: &str) -> Option<PathBuf> {
        let folder = self.root.join(name);
        (Self::mark(&folder).is_none() && !Self::strays(&folder, None).is_empty()).then_some(folder)
    }

    /// What stands in `folder` that is no version of a package — a folder with no mark, a file, a hidden one —, by name; the entry named
    /// `except`, a version's own folder, left out.
    fn strays(folder: &Path, except: Option<&str>) -> Vec<PathBuf> {
        // absent-ok: a folder that is not there, or cannot be read, holds nothing that stands.
        let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
        let mut strays: Vec<PathBuf> = entries
            .flatten()
            .filter(|entry| except.is_none_or(|except| entry.file_name() != except))
            .filter(|entry| entry.file_name().to_string_lossy().starts_with('.') || Self::mark(&entry.path()).is_none())
            .map(|entry| entry.path())
            .collect();
        strays.sort();
        strays
    }

    /// The folder's mark: none when it has none; `Some(None)` when it has one that does not read.
    pub fn mark(folder: &Path) -> Option<Option<Map<String, Value>>> {
        let raw = fs::read(folder.join(Self::MARK)).ok()?;
        Some(serde_json::from_slice::<Value>(&raw).ok().and_then(|said| said.as_object().cloned()))
    }

    /// Writes the folder's mark whole: a temporary file renamed over the old, so a reader meets the old mark or the new one.
    pub fn write_mark(folder: &Path, mark: &Value) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(mark).map_err(std::io::Error::other)?;
        let temporary = folder.join(format!("{}.tmp", Self::MARK));
        fs::write(&temporary, format!("{text}\n"))?;
        fs::rename(&temporary, folder.join(Self::MARK))
    }

    /// Looks at every folder again. `installing` is the tag of the install that runs now: a mark that says `installing` of another was
    /// left by a scout that stopped under its install, and is listed `interrupted`.
    pub fn look(&self, installing: Option<&str>) {
        let _scanning = self.scanning.lock().unwrap_or_else(PoisonError::into_inner);
        let mut found = Vec::new();
        for engine in Self::folders(&self.root) {
            for version in Self::folders(&engine) {
                if let Some(row) = Self::row(&version, installing) {
                    found.push(row);
                }
            }
        }
        *self.listing.lock().unwrap_or_else(PoisonError::into_inner) = Some(found);
    }

    /// What the last look found: `null` before the first.
    pub fn listing(&self) -> Value {
        self.listing.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map_or(Value::Null, |rows| json!(rows))
    }

    /// The folders under `folder` whose names name one folder, in order: a hidden one or a file is nobody's version.
    fn folders(folder: &Path) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(folder)
            .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
            // absent-ok: no `~/engines` yet is a shelf with nothing on it, and a folder that cannot be read holds nothing the scout can name.
            .unwrap_or_default();
        found.retain(|path| {
            path.symlink_metadata().is_ok_and(|meta| meta.is_dir())
                && path.file_name().is_some_and(|name| EngineFolder::holds(&name.to_string_lossy()))
        });
        found.sort();
        found
    }

    /// One version as the listing says it, or none for a folder with no mark. A mark that does not read is listed `unreadable`, so the
    /// folder it holds can be seen and removed.
    fn row(folder: &Path, installing: Option<&str>) -> Option<Value> {
        let mark = Self::mark(folder)?;
        let name = |path: &Path| path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let (engine, version) = (folder.parent().map_or_else(String::new, name), name(folder));
        let size: u64 = Walk::files_with_sizes(folder).iter().map(|(_, size)| size).sum();
        let mut row = json!({"engine": engine, "version": version, "path": folder.display().to_string(), "sizeBytes": size});
        let Some(mark) = mark else {
            Coerce::put(&mut row, "state", json!("unreadable"));
            return Some(row);
        };
        let tag = format!("{engine}@{version}");
        let state = match MarkState::of(&Coerce::text(mark.get("state"))) {
            Some(MarkState::Installing) if installing != Some(tag.as_str()) => "interrupted",
            Some(state) => state.word(),
            None => "unreadable",
        };
        Coerce::put(&mut row, "state", json!(state));
        for key in ["source", "commit", "peerAmpere", "startedAt", "finishedAt", "error"] {
            if let Some(value) = mark.get(key).filter(|value| !value.is_null()) {
                Coerce::put(&mut row, key, value.clone());
            }
        }
        Some(row)
    }
}
