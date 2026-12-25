//! How files leave the cache: only what this scout wrote down, never what a running cell holds, never what is being written. The purging part of `ModelFetcher`.
//! What nobody named goes by a `Clearing`, which asks the library first (`clearing.rs`).

use crate::log::{Log, Thousands};
use crate::models::contents::Contents;
use crate::models::fetcher::ModelFetcher;
use crate::models::files::{Resolved, Walk};
use crate::models::last_copy::{Pair, Pairs};
use rules::{CellId, Coerce, KeptCopies};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// What a removal is asked.
#[derive(Debug, Default)]
pub(super) struct Removal {
    /// The kinds of file: `None` for any.
    pub(super) suffixes: Option<&'static [&'static str]>,
    pub(super) keep: BTreeSet<PathBuf>,
    /// With these resolved paths, nothing but them.
    pub(super) only: Option<BTreeSet<PathBuf>>,
}

/// A file or a folder of a removal, and what it weighs: while it is still here, for the journal names the model that went and its size (#320), and after
/// the delete nothing here can ask the disk what a gone file held.
#[derive(Debug)]
pub(super) struct Weighed {
    pub(super) path: PathBuf,
    bytes: u64,
    /// What lies in it, of a folder.
    contents: Option<Contents>,
}

impl Weighed {
    pub(super) fn of(models: &ModelFetcher, path: PathBuf) -> Self {
        let contents = ModelFetcher::is_folder(&path).then(|| Contents::of(models, &path));
        Self { bytes: contents.as_ref().map_or_else(|| ModelFetcher::size_of(&path), Contents::bytes), contents, path }
    }

    /// Why it stays: by what the library said of it, it cannot bring the copy again. `None`: it goes, or a person named it and nobody was asked (no `pairs`).
    pub(super) fn why_stays(&self, pairs: Option<&Pairs>) -> Option<Pair> {
        let pairs = pairs.filter(|_| ModelFetcher::holds_a_model(&self.path))?;
        let pair = self.contents.as_ref().map_or_else(|| pairs.of_file(&self.path), |contents| pairs.of_folder(contents));
        (pair != Pair::There).then_some(pair)
    }

    /// Deletes it; false: it could not be.
    fn is_removed(&self) -> bool {
        self.contents.as_ref().map_or_else(|| fs::remove_file(&self.path).is_ok(), Contents::is_removed)
    }
}

/// What a removal came to.
#[derive(Default)]
pub(super) struct Outcome {
    deleted: Vec<Weighed>,
    /// What stayed because the library cannot bring it again, and what it said.
    kept: Vec<(Weighed, Pair)>,
}

impl ModelFetcher {
    pub(super) const MODEL_SUFFIXES: [&'static str; 2] = ["gguf", "tmp"];

    /// What is downloaded, of these kinds, and not kept: files, and model folders, but one that holds a kept path. What is being written now is never taken.
    pub(super) fn taken_by(&self, removal: &Removal) -> Vec<PathBuf> {
        self.downloaded.paths().into_iter().filter(|path| self.taken(path, removal)).collect()
    }

    pub(super) fn taken(&self, path: &Path, removal: &Removal) -> bool {
        let of_kind = |path: &Path| {
            let suffix = path.extension().map(|suffix| suffix.to_string_lossy().into_owned());
            removal.suffixes.is_none_or(|kinds| suffix.is_some_and(|suffix| kinds.contains(&suffix.as_str())))
        };
        if path.symlink_metadata().is_err() && !path.exists() {
            self.downloaded.forget(path);
            return false;
        }
        let is_folder = Self::is_folder(path);
        if !is_folder && !of_kind(path) {
            return false;
        }
        let resolved = Resolved::of(path);
        let not_asked = removal.only.as_ref().is_some_and(|only| !only.contains(&resolved));
        if not_asked || removal.keep.contains(&resolved) || self.is_flying(path) {
            return false;
        }
        !is_folder || !removal.keep.iter().any(|kept| kept.starts_with(&resolved))
    }

    fn is_folder(path: &Path) -> bool {
        path.is_dir() && !path.is_symlink()
    }

    /// Whether something is lost with what lies at `path`: half a model is no copy of it, a file of no bytes holds nothing, and behind a link the file stays.
    pub(super) fn holds_a_model(path: &Path) -> bool {
        let holds = |meta: fs::Metadata| meta.is_dir() || (meta.is_file() && meta.len() != 0);
        !Self::is_unfinished(path) && path.symlink_metadata().is_ok_and(holds)
    }

    /// Takes one entry while the shelf is locked, using only the answers already received.
    pub(super) fn take_copy(&self, path: PathBuf, pairs: Option<&Pairs>, outcome: &mut Outcome) {
        let copy = Weighed::of(self, path);
        if let Some(pair) = copy.why_stays(pairs) {
            outcome.kept.push((copy, pair));
        } else if copy.is_removed() {
            self.downloaded.forget(&copy.path);
            Self::parents_left_empty(&copy.path, &self.cache_dir());
            outcome.deleted.push(copy);
        }
    }

    /// Deletes what the removal takes, says so in the journal, and answers with how many files went, the bytes they freed and which models, each by its name and
    /// its size (#320: the two figures alone left the operator guessing which model a start now brings back); and which models stay, each with what the library
    /// has for it.
    pub(super) fn cleaned(&self, words: &str, removal: &Removal, pairs: Option<&Pairs>) -> Value {
        let mut outcome = Outcome::default();
        for path in self.taken_by(removal) {
            self.take_copy(path, pairs, &mut outcome);
        }
        self.outcome(words, outcome)
    }

    pub(super) fn outcome(&self, words: &str, outcome: Outcome) -> Value {
        let Outcome { deleted, kept } = outcome;
        let models = self.models_of(&deleted);
        let freed = deleted.iter().map(|copy| copy.bytes).sum();
        if !deleted.is_empty() {
            Log::line(&Self::removal_words(words, deleted.len() as u64, &models, freed));
        }
        let mut stays = Vec::new();
        for (why, copies) in self.kept_models(&kept) {
            Log::line(&Self::staying_words(words, why, &copies));
            stays.extend(copies.into_iter().map(|mut model| {
                Coerce::put(&mut model, KeptCopies::PAIR, json!(why.word()));
                model
            }));
        }
        json!({"removed": deleted.len(), "freedBytes": freed, "models": models, KeptCopies::FIELD: stays})
    }

    /// The models these copies are of, by why they stay, the worst reason first.
    pub(super) fn kept_models(&self, kept: &[(Weighed, Pair)]) -> Vec<(Pair, Vec<Value>)> {
        let of_one = |why: Pair| self.models_of(kept.iter().filter(|(_, said)| *said == why).map(|(copy, _)| copy));
        Pair::KEEP.into_iter().map(|why| (why, of_one(why))).filter(|(_, models)| !models.is_empty()).collect()
    }

    /// The journal's line on the models a removal left because the library cannot bring them again.
    fn staying_words(what: &str, why: Pair, models: &[Value]) -> String {
        format!("[llama-node] {what}: left {} model(s) here: {}", models.len(), Self::kept_words(why, models))
    }

    /// The models that stay for one reason, and the reason.
    pub(super) fn kept_words(why: Pair, models: &[Value]) -> String {
        format!("{}{} — {}", Self::model_words(models), Self::rest_words(models), why.words())
    }

    /// Their names alone, and how many more there are.
    pub(super) fn few_names(models: &[&Value]) -> String {
        let mut named: Vec<String> =
            models.iter().take(Self::NAMED_MODELS).map(|model| Coerce::text(model.get("name"))).collect();
        named.extend(models.len().checked_sub(Self::NAMED_MODELS).filter(|more| *more != 0).map(|more| format!("+{more}")));
        named.join(", ")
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

    pub(super) fn resolved_all(paths: &[String]) -> BTreeSet<PathBuf> {
        paths.iter().filter(|path| !path.is_empty()).map(|path| Resolved::of(Path::new(path))).collect()
    }

    /// The most models one journal line of a cleaning names. Eight of them read as `qwen-Q4 (4.7 GiB)` make a line of some 300 characters: what an operator takes in at a glance, and the 12 files the case of #320 named are fewer models than that.
    pub(super) const NAMED_MODELS: usize = 8;

    /// The models these files are of, the biggest first: the parts of a split set, and a model's own `.tmp`, are one model, and what it took is the sum of what went of it. Biggest first, because a line names only the first `NAMED_MODELS` of them, and what it leaves out should be the smaller ones.
    fn models_of<'c>(&self, files: impl IntoIterator<Item = &'c Weighed>) -> Vec<Value> {
        // Where a file lived is part of what it is: two authors' caches hold a file of one name, and those are two models.
        let mut models: BTreeMap<(String, String), u64> = BTreeMap::new();
        for file in files {
            let folder = file.path.parent().map_or_else(String::new, |folder| folder.display().to_string());
            *models.entry((folder, self.model_name(file))).or_insert(0) += file.bytes;
        }
        let mut by_size: Vec<(String, u64)> = models.into_iter().map(|((_, name), bytes)| (name, bytes)).collect();
        by_size.sort_by(|one, other| other.1.cmp(&one.1).then_with(|| one.0.cmp(&other.0)));
        by_size.into_iter().map(|(name, bytes)| json!({"name": name, "sizeBytes": bytes})).collect()
    }

    /// The name an operator reads for a file or a folder that went: `qwen-Q4.gguf` as `qwen-Q4`, both parts of a `qwen-Q8-00001-of-00002.gguf` set as the one `qwen-Q8`, a copy under way as the model it is writing. A downloaded folder by its place among the models, `Model/author/FP8`: its own name may be the format alone. A path with no name of its own is said whole, so the reader sees which path that is.
    fn model_name(&self, file: &Weighed) -> String {
        let path = &Self::own_name(&file.path);
        if file.contents.is_some() {
            return path.strip_prefix(self.cache_dir()).unwrap_or(path).display().to_string();
        }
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
        format!(
            "[llama-node] {what}: removed {files} file(s), freed {freed} bytes — {}{}",
            Self::model_words(models),
            Self::rest_words(models)
        )
    }

    /// How many models a journal line leaves out.
    fn rest_words(models: &[Value]) -> String {
        match models.len().saturating_sub(Self::NAMED_MODELS) {
            0 => String::new(),
            left => format!(", … and {left} model(s) more, the smaller ones"),
        }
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

    /// Deletes these files, which a person named, and nothing else.
    pub fn evict(&self, files: &[String], keep: &[String]) -> Value {
        let removal = Removal { suffixes: None, keep: Self::resolved_all(keep), only: Some(Self::resolved_all(files)) };
        self.cleaned("to make room", &removal, None)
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
