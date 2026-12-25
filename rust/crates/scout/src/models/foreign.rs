//! What is in the cache's folder: counted by what the scout did not bring it — the files shown to the operator to delete, and the names of the
//! library models a copy of which lies here (issue #170: a start of this machine reads that copy, so the board asks the machine, not the library).

use crate::errors::AppError;
use crate::log::{Log, Thousands};
use crate::models::fetcher::ModelFetcher;
use crate::models::files::{Resolved, Walk};
use crate::models::folder::Built;
use crate::models::keeper::CacheKeeper;
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::PoisonError;

impl CacheKeeper {
    /// (file, bytes) for every file of the cache folder that this scout did not download. Hidden names (the scouts' scratch, a library's own cache) and logs are not models and are left out; a link is counted as a link.
    pub(super) fn foreign_files(&self) -> Vec<(PathBuf, u64)> {
        const NOT_MODELS: [&str; 3] = [".log", ".tmp", ".part"];
        let cache = self.models.cache_dir();
        let mine = self.models.downloaded.names();
        let mut found = Vec::new();
        let mut todo = vec![cache.clone()];
        while let Some(folder) = todo.pop() {
            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = entry.path();
                if name.starts_with('.') {
                    continue;
                }
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    todo.push(path);
                } else if !path.is_dir() && !NOT_MODELS.iter().any(|ending| name.ends_with(ending)) {
                    let rel = path.strip_prefix(&cache).map_or_else(|_| name.clone(), |rel| rel.to_string_lossy().into_owned());
                    if let Some(meta) = entry.metadata().ok().filter(|_| !crate::models::DownloadedFiles::covers(&mine, &rel)) {
                        found.push((path, meta.len()));
                    }
                }
            }
        }
        found
    }

    /// The foreign files, when they are as many bytes as the operator was shown (409 otherwise: something came or went since then).
    fn foreign_as_shown(&self, expect: i64) -> Result<Vec<(PathBuf, u64)>, AppError> {
        let found = self.foreign_files();
        let total: u64 = found.iter().map(|(_, size)| *size).sum();
        if u64::try_from(expect).ok() == Some(total) {
            return Ok(found);
        }
        Err(AppError::with_status(
            format!(
                "the cache changed since it was shown: {} bytes of files this scout did not download, not {} — nothing was deleted",
                Thousands::of(total as i64),
                Thousands::of(expect)
            ),
            409,
        ))
    }

    /// Deletes the foreign files: only when the figure the operator was shown is still the figure, never what a cell holds or is starting on, and never in a folder of the library: there they are the
    /// models themselves, and a press of this button once was all it took to delete them (409).
    pub fn delete_foreign(&self, expect_bytes: Option<&Value>) -> Result<Value, AppError> {
        self.models.relocation.refuse_while_moving()?;
        let expect = expect_bytes
            .and_then(Coerce::int)
            .ok_or_else(|| AppError::new("expectBytes is required: the size the operator was shown"))?;
        // Asked before the lock, and only when there is something to delete.
        if !self.foreign_as_shown(expect)?.is_empty() {
            self.models.refuse_to_clear_a_library()?;
        }
        let _one_at_a_time = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let found = self.foreign_as_shown(expect)?;
        let protected = self.protected();
        let (mut removed, mut freed) = (0u64, 0u64);
        for (path, size) in &found {
            if !protected.contains(&Resolved::of(path)) && !self.models.is_flying(path) && fs::remove_file(path).is_ok() {
                removed += 1;
                freed += size;
            }
        }
        self.prune_empty();
        self.forget_figures();
        if removed != 0 {
            Log::line(&format!(
                "[llama-node] cache: removed {removed} file(s) this scout did not download, freed {} bytes",
                Thousands::of(freed as i64)
            ));
        }
        Ok(json!({"removed": removed, "freedBytes": freed}))
    }

    /// The folders a deletion left empty, bottom up; the cache folder itself and the hidden ones stay.
    pub(super) fn prune_empty(&self) {
        let cache = self.models.cache_dir();
        let mut folders: Vec<PathBuf> =
            Walk::entries(&cache).into_iter().filter(|path| path.symlink_metadata().is_ok_and(|meta| meta.is_dir())).collect();
        folders.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
        for folder in folders {
            let rel = folder.strip_prefix(&cache).unwrap_or(&folder);
            if !rel.components().any(|part| part.as_os_str().to_string_lossy().starts_with('.')) {
                // Only an empty folder goes: the one that holds anything stays.
                drop(fs::remove_dir(&folder));
            }
        }
    }

    /// How many copies one report names (issue #170): beyond this the list says so and the board stops reading it as an absence. A cache that holds more names
    /// than these is a machine whose model cache the operator filled by hand; a report of a megabyte every beat is not what the fleet is for.
    pub(super) const COPIES_MAX: usize = 500;

    /// Which library models this machine holds a copy of (issue #170): the cache's files and the folders this scout brought whole, each by the library's own name —
    /// the name a start of that model uses, since the cache repeats the library's folders. A half-fetched folder (`.part`) is not a copy, and neither is a name
    /// the writing of a copy leaves behind (`.tmp`); hidden names are the scout's own scratch and a library's cache, not models. A copy this scout did not
    /// download is named too, and on purpose: a start reads whatever lies at the name it was given, and `foreign` is what counts those apart, for the operator
    /// to delete. `true` as the second word says the folder holds more than one report carries: a name missing from such a list then says nothing, and the board
    /// is told so rather than being handed an absence it did not measure.
    pub(super) fn copies(&self) -> (Vec<String>, bool) {
        const NOT_MODELS: [&str; 3] = [".log", ".tmp", ".part"];
        let cache = self.models.cache_dir();
        let mut found: BTreeSet<String> = BTreeSet::new();
        let mut todo = vec![cache.clone()];
        while let Some(folder) = todo.pop() {
            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || NOT_MODELS.iter().any(|ending| name.ends_with(ending)) {
                    continue;
                }
                let path = entry.path();
                let Ok(rel) = path.strip_prefix(&cache) else {
                    continue;
                };
                let rel = rel.to_string_lossy().into_owned();
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    // A folder brought as a model answers by its own name and is not walked into: its files carry no name a cell would use.
                    if matches!(ModelFetcher::built_by(&path), Built::Whole(_)) {
                        found.insert(rel);
                    } else {
                        todo.push(path);
                    }
                } else {
                    found.insert(rel);
                }
            }
        }
        let more = found.len() > Self::COPIES_MAX;
        (found.into_iter().take(Self::COPIES_MAX).collect(), more)
    }
}
