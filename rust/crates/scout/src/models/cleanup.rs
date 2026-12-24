//! How files leave the cache: only what this scout wrote down, never what a running cell holds, never what is being written. The purging part of `ModelFetcher`.

use crate::log::{Log, Thousands};
use crate::models::fetcher::ModelFetcher;
use crate::models::files::{Resolved, Walk};
use rules::CellId;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// What a removal is asked.
#[derive(Debug, Default)]
struct Removal {
    /// The kinds of file: `None` for any.
    suffixes: Option<&'static [&'static str]>,
    keep: BTreeSet<PathBuf>,
    /// With these resolved paths, nothing but them.
    only: Option<BTreeSet<PathBuf>>,
}

/// What a removal took: the file or the folder, and what it weighed while it was still here. The bytes are kept with the path because
/// the journal names the model that went and its size (#320), and after the delete nothing here can ask the disk what a gone file held.
#[derive(Debug)]
struct Deleted {
    path: PathBuf,
    bytes: u64,
}

impl ModelFetcher {
    const MODEL_SUFFIXES: [&'static str; 2] = ["gguf", "tmp"];

    /// Deletes the downloaded files of these kinds that are not kept, the folders they leave empty, and the downloaded model folders: a folder holding a kept path is kept. What is being written now is never
    /// deleted. (what was deleted, with the bytes each took; the bytes of all of them)
    fn delete_downloaded(&self, removal: &Removal) -> (Vec<Deleted>, u64) {
        let cache_dir = self.cache_dir();
        let of_kind = |path: &Path| {
            let suffix = path.extension().map(|suffix| suffix.to_string_lossy().into_owned());
            removal.suffixes.is_none_or(|kinds| suffix.is_some_and(|suffix| kinds.contains(&suffix.as_str())))
        };
        let (mut deleted, mut freed) = (Vec::new(), 0);
        for path in self.downloaded.paths() {
            if path.symlink_metadata().is_err() && !path.exists() {
                self.downloaded.forget(&path);
                continue;
            }
            let is_folder = path.is_dir() && !path.symlink_metadata().is_ok_and(|meta| meta.file_type().is_symlink());
            if !is_folder && !of_kind(&path) {
                continue;
            }
            let resolved = Resolved::of(&path);
            let not_asked = removal.only.as_ref().is_some_and(|only| !only.contains(&resolved));
            if not_asked || removal.keep.contains(&resolved) || self.is_flying(&path) {
                continue;
            }
            if is_folder && removal.keep.iter().any(|kept| kept.starts_with(&resolved)) {
                continue;
            }
            let size = Self::size_of(&path);
            let gone = if is_folder { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
            if gone.is_err() {
                continue;
            }
            self.downloaded.forget(&path);
            freed += size;
            Self::parents_left_empty(&path, &cache_dir);
            deleted.push(Deleted { path, bytes: size });
        }
        (deleted, freed)
    }

    pub(super) fn parents_left_empty(path: &Path, cache_dir: &Path) {
        let mut parent = path.parent();
        while let Some(folder) = parent.filter(|folder| *folder != cache_dir && folder.is_dir()) {
            // Only an empty folder goes: the first that holds anything ends the walk.
            if fs::remove_dir(folder).is_err() {
                break;
            }
            parent = folder.parent();
        }
    }

    /// Bytes a file or a folder takes: a link counted as a link, not as what it points at, for a Hugging Face cache links its snapshots to blobs.
    pub fn size_of(path: &Path) -> u64 {
        if !path.is_dir() {
            // absent-ok: a file gone since it was listed takes nothing.
            return fs::metadata(path).map_or(0, |meta| meta.len());
        }
        Walk::entries(path)
            .iter()
            .filter_map(|file| file.symlink_metadata().ok())
            .filter(|meta| meta.file_type().is_symlink() || meta.is_file())
            .map(|meta| meta.len())
            .sum()
    }

    /// Bytes the files and folders this scout downloaded take now: what the record says is its own and the disk still holds.
    pub fn footprint(&self) -> u64 {
        self.downloaded.paths().iter().filter(|path| path.exists()).map(|path| Self::size_of(path)).sum()
    }

    fn resolved_all(paths: &[String]) -> BTreeSet<PathBuf> {
        paths.iter().filter(|path| !path.is_empty()).map(|path| Resolved::of(Path::new(path))).collect()
    }

    /// What a cleaning answers: how many files went, the bytes they freed, and which models, each by its name and its size (#320: the two figures alone left the operator guessing which model a start now brings back).
    fn removed(deleted: &[Deleted], freed: u64, models: &[Value]) -> Value {
        json!({"removed": deleted.len(), "freedBytes": freed, "models": models})
    }

    /// The most models one journal line of a cleaning names. Eight of them read as `qwen-Q4 (4.7 GiB)` make a line of some 300 characters: what an operator takes in at a glance, and the 12 files the case of #320 named are fewer models than that.
    pub(super) const NAMED_MODELS: usize = 8;

    /// The models these deleted files are of, the biggest first: the parts of a split set, and a model's own `.tmp`, are one model, and what it took is the sum of what went of it. Biggest first, because a line names only the first `NAMED_MODELS` of them, and what it leaves out should be the smaller ones.
    fn deleted_models(&self, deleted: &[Deleted]) -> Vec<Value> {
        // Where a file lived is part of what it is: two authors' caches hold a file of one name, and those are two models.
        let mut models: BTreeMap<(String, String), u64> = BTreeMap::new();
        for file in deleted {
            let folder = file.path.parent().map_or_else(String::new, |folder| folder.display().to_string());
            *models.entry((folder, self.model_name(&file.path))).or_insert(0) += file.bytes;
        }
        let mut by_size: Vec<(String, u64)> = models.into_iter().map(|((_, name), bytes)| (name, bytes)).collect();
        by_size.sort_by(|one, other| other.1.cmp(&one.1).then_with(|| one.0.cmp(&other.0)));
        by_size.into_iter().map(|(name, bytes)| json!({"name": name, "sizeBytes": bytes})).collect()
    }

    /// The name an operator reads for a file or a folder that went: `qwen-Q4.gguf` as `qwen-Q4`, both parts of a `qwen-Q8-00001-of-00002.gguf` set as the one `qwen-Q8`, a copy under way as the model it is writing, a downloaded folder by its own name. A path with no name of its own is said whole, so the reader sees which path that is.
    fn model_name(&self, path: &Path) -> String {
        let named = path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
        // A copy under way is the model it writes: `qwen-Q4.tmp` and `qwen-Q4.gguf` come to one model, not to two.
        let named = named.strip_suffix(".tmp").unwrap_or(&named);
        let shared = self.splits.stem(named);
        shared.strip_suffix(".gguf").unwrap_or(shared).to_string()
    }

    /// What a model took, in the size an operator reads with his eyes: `47.3 GiB`, `512.0 MiB`, `3.0 KiB`; under a KiB, the bytes themselves. A journal line of twelve-digit counts is what #320 is about.
    pub(super) fn size_words(bytes: u64) -> String {
        for (name, least) in [("GiB", 1u64 << 30), ("MiB", 1u64 << 20), ("KiB", 1u64 << 10)] {
            if bytes >= least {
                return format!("{:.1} {name}", bytes as f64 / least as f64);
            }
        }
        format!("{bytes} bytes")
    }

    /// The one line a cleaning's journal gets: its word, how many files and bytes went, and which models by name. This is the only place those words are made, so the purge, a stopped cell's models, an eviction and the cache's keeper say the same thing.
    pub(super) fn removal_words(what: &str, files: u64, models: &[Value], freed: u64) -> String {
        // absent-ok: bytes past nine exbibytes are not on a machine's disk; i64 only carries the number Thousands writes out.
        let freed = Thousands::of(i64::try_from(freed).unwrap_or(i64::MAX));
        let named = Self::model_words(models);
        let rest = match models.len().checked_sub(Self::NAMED_MODELS) {
            Some(left) => format!(", … and {left} model(s) more, the smaller ones"),
            None => String::new(),
        };
        format!("[llama-node] {what}: removed {files} file(s), freed {freed} bytes — {named}{rest}")
    }

    /// The names a journal line shows: `qwen-Q4 (4.7 GiB), mmproj-qwen (201.0 MiB)`, of at most `NAMED_MODELS` models of the list.
    fn model_words(models: &[Value]) -> String {
        models
            .iter()
            .take(Self::NAMED_MODELS)
            .map(|model| {
                let name = model.get("name").and_then(Value::as_str).unwrap_or("an unnamed model");
                // absent-ok: the answer that names a model gives its bytes too; a list from elsewhere may not.
                let bytes = model.get("sizeBytes").and_then(Value::as_u64).unwrap_or(0);
                format!("{name} ({})", Self::size_words(bytes))
            })
            .collect::<Vec<String>>()
            .join(", ")
    }

    /// Deletes the `.gguf` and `.tmp` files and the model folders this scout downloaded, but `keep`: on demand, the purge-cache endpoint's.
    pub fn purge(&self, keep: &[String]) -> Value {
        let removal = Removal { suffixes: Some(&Self::MODEL_SUFFIXES), keep: Self::resolved_all(keep), only: None };
        let (deleted, freed) = self.delete_downloaded(&removal);
        let models = self.deleted_models(&deleted);
        if !deleted.is_empty() {
            Log::line(&Self::removal_words("purge cache", deleted.len() as u64, &models, freed));
        }
        Self::removed(&deleted, freed, &models)
    }

    /// Deletes everything this scout downloaded into the cache, of any kind, but what is being written: the cache is moving to another folder, and a start brings its model there by itself.
    pub fn clear(&self) -> Value {
        let (deleted, freed) = self.delete_downloaded(&Removal::default());
        let models = self.deleted_models(&deleted);
        Self::removed(&deleted, freed, &models)
    }

    /// Deletes these files, the models of a stopped cell that keeps no cache, and nothing else. One stop of an Ollama cell, which has no file here at all, once deleted 92 GB of other cells' models.
    pub fn release(&self, files: &[String], keep: &[String]) -> Value {
        let only = Self::resolved_all(files);
        if only.is_empty() {
            return json!({"removed": 0, "freedBytes": 0, "models": []});
        }
        let removal = Removal { suffixes: Some(&Self::MODEL_SUFFIXES), keep: Self::resolved_all(keep), only: Some(only) };
        let (deleted, freed) = self.delete_downloaded(&removal);
        let models = self.deleted_models(&deleted);
        if !deleted.is_empty() {
            Log::line(&Self::removal_words("a stopped cell's models", deleted.len() as u64, &models, freed));
        }
        Self::removed(&deleted, freed, &models)
    }

    /// Deletes these files to make room on the disk, and nothing else.
    pub fn evict(&self, files: &[String], keep: &[String]) -> Value {
        let removal = Removal { suffixes: None, keep: Self::resolved_all(keep), only: Some(Self::resolved_all(files)) };
        let (deleted, freed) = self.delete_downloaded(&removal);
        let models = self.deleted_models(&deleted);
        if !deleted.is_empty() {
            Log::line(&Self::removal_words("to make room", deleted.len() as u64, &models, freed));
        }
        Self::removed(&deleted, freed, &models)
    }

    /// Bytes the cells' scratch folders take: what they made from their models, in the work folder.
    pub fn scratch_bytes(&self) -> u64 {
        Self::size_of(&self.scratch_root())
    }

    /// The cells' scratch folders, by the cell each is of. A folder named by a port is a cell's of before 2026-11-07, `c<port>`, as the rule of a cell's name reads it: it goes when that cell keeps
    /// no scratch, as any other cell's does. A folder with no cell's name is not one of them.
    pub fn scratch_folders(&self) -> Vec<(String, PathBuf)> {
        let folders = fs::read_dir(self.scratch_root()).into_iter().flatten().flatten();
        folders
            .filter_map(|folder| {
                let name = folder.file_name().to_string_lossy().into_owned();
                CellId::read(&Value::String(name)).map(|cell| (cell, folder.path()))
            })
            .collect()
    }

    /// Removes the scratch folders of every cell but `keep`. (the files removed, the bytes freed)
    pub fn clear_scratches(&self, keep: &BTreeSet<String>) -> (u64, u64) {
        let (mut files, mut freed) = (0, 0);
        for (_, folder) in self.scratch_folders().into_iter().filter(|(cell, _)| !keep.contains(cell)) {
            let size = Self::size_of(&folder);
            let count = Walk::files_with_sizes(&folder).len() as u64;
            if fs::remove_dir_all(&folder).is_ok() {
                files += count;
                freed += size;
            }
        }
        (files, freed)
    }

    /// The `.gguf` files in the cache's folder.
    pub fn listing(&self) -> Vec<Value> {
        let cache_dir = self.cache_dir();
        Walk::entries(&cache_dir)
            .iter()
            .filter(|path| path.extension().is_some_and(|suffix| suffix == "gguf"))
            .filter_map(|path| {
                let rel = path.strip_prefix(&cache_dir).ok()?;
                Some(json!({"path": rel.display().to_string(), "sizeBytes": fs::metadata(path).ok()?.len()}))
            })
            .collect()
    }
}
