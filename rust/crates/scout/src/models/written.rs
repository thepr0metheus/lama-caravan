//! What a start writes on this shelf, known before its first byte (issue #502): the files it reads with no copy here, the copies it keeps,
//! and the room the rest takes — asked of the shelf once, for the whole, before any of them is copied. Before, each file asked for its own
//! room as its copy began, and a start whose files fitted one by one but not together wrote the first of them and was refused at the file
//! that no longer fitted: a DeepSeek set wrote every part of it to the SSD before its Engram of 111 GB was refused. The weighing part of
//! `ModelFetcher`; its reading of each file is fetcher.rs, its copying copy.rs.

use crate::errors::AppError;
use crate::log::Log;
use crate::models::fetcher::{Fetch, ModelFetcher};
use crate::models::wanted::Wanted;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How a start reads one of its files with no copy of it on this shelf (`ModelFetcher::without_copy`).
pub(super) enum NoCopy {
    /// Where the controller reads it: this machine has the same file at that path.
    InPlace(PathBuf),
    /// The absolute path the start named, which is on this machine.
    Named(PathBuf),
    /// The cache is off: the library gives the file, from the folder the operator named or through the controller.
    CacheOff,
}

impl ModelFetcher {
    /// How this shelf reads `raw` with no copy of it here; `None` when the file is this shelf's to keep or to copy. One decision for the
    /// start that reads the file (`ensure_file`) and for the weighing of what that start writes here (`written_here`): a file weighed as a
    /// copy and then read in place would refuse a start for room it never takes.
    pub(super) fn without_copy(&self, raw: &str, hint: Option<&Value>) -> Option<NoCopy> {
        if let Some(here) = self.shelf.reads_in_place.then(|| Self::in_place(raw, hint)).flatten() {
            return Some(NoCopy::InPlace(here));
        }
        let said = Self::expanded(raw);
        if said.is_absolute() && said.exists() {
            return Some(NoCopy::Named(said));
        }
        (self.shelf.can_be_off && self.off.is_off()).then_some(NoCopy::CacheOff)
    }

    /// The file, read the way `without_copy` decided; the log says where, when that is not the path the start named.
    pub(super) fn read_without_copy(&self, raw: &str, fetch: &Fetch, reading: NoCopy) -> Result<PathBuf, AppError> {
        match reading {
            NoCopy::InPlace(here) => {
                Log::line(&format!("[llama-node] {}: read in place — {}", Self::name_of(Path::new(raw)), here.display()));
                Ok(here)
            }
            NoCopy::Named(said) => Ok(said),
            NoCopy::CacheOff => {
                let here = self.without_a_copy(raw, fetch)?;
                Log::line(&format!("[llama-node] {raw}: the cache is off, read from {}", here.display()));
                Ok(here)
            }
        }
    }

    /// Whether the copy here of `raw` is another file than the controller's: a first part of another size is another model, and the parts
    /// beside it are brought again with it rather than joined to it (`ensure`).
    pub(super) fn renewed(&self, raw: &str, hint: Option<&Value>) -> bool {
        self.copy_differs(&self.cache_dir().join(raw), hint).is_some()
    }

    /// The files of a start this shelf writes, each part of a split file once, in the order the start brings them. It follows the start's own
    /// decisions (`ensure`, `ensure_file`): a file read with no copy here is read with every part beside it; a copy here at the weight its hint
    /// says is kept by a start that keeps copies (`use_cache`), and so are the parts beside such a first part, unless that first part is
    /// another file now (`renewed`); a start that keeps no copies writes every file again.
    pub(super) fn written_here(&self, files: &[String], hints: Option<&Value>, use_cache: bool) -> Result<Vec<String>, AppError> {
        let hint_of = |raw: &str| hints.filter(|hints| hints.is_object()).and_then(|hints| hints.get(raw)).cloned();
        let mut written: Vec<String> = Vec::new();
        for raw in files {
            let hint = hint_of(raw);
            // Asked first, as `ensure` asks it: a start that names parts the split does not have is refused whole.
            let parts = self.splits.brought(raw, hint.as_ref())?;
            if self.without_copy(raw, hint.as_ref()).is_some() {
                continue;
            }
            if hint.as_ref().and_then(|v| v.get("dir")).and_then(Value::as_bool) == Some(true) {
                written.push(raw.clone());
                continue;
            }
            let renewed = self.renewed(raw, hint.as_ref());
            for (at, part) in parts.into_iter().enumerate() {
                let local = self.cache_dir().join(&part);
                let kept = use_cache
                    && (at == 0 || !renewed)
                    && local.exists()
                    && self.copy_differs(&local, hint_of(&part).as_ref()).is_none();
                if !kept && !written.contains(&part) {
                    written.push(part);
                }
            }
        }
        Ok(written)
    }

    /// Refuses a start whose copy does not fit this shelf, before its first byte: the room for all the start writes here (`written_here`),
    /// each file at its weight in the start's plan (`plan`), asked of the shelf once, by the rule and in the words of a copy of one file
    /// (`room_for`). A file another start is copying now weighs only what that copy has still to write: this start waits for it and writes
    /// none of it again. Each copy still asks for its own room as it begins (`copied`): the disk may have been taken meanwhile.
    pub(super) fn room_for_start(
        &self,
        files: &[String],
        hints: Option<&Value>,
        use_cache: bool,
        plan: &BTreeMap<String, u64>,
        wanted: &Wanted,
    ) -> Result<std::sync::Arc<super::reservations::Plan>, AppError> {
        let written = self.written_here(files, hints, use_cache)?;
        let weights = self.write_sizes(&written, hints, use_cache, wanted, |name| plan.get(name).copied())?;
        self.reserve(files, &weights, &Self::copy_called(&written), wanted)
            .map_err(|error| AppError::with_status(format!("model download failed: {error}"), 500))
    }

    pub(super) fn write_sizes(
        &self,
        written: &[String],
        hints: Option<&Value>,
        use_cache: bool,
        wanted: &Wanted,
        size: impl Fn(&str) -> Option<u64>,
    ) -> Result<BTreeMap<String, u64>, AppError> {
        let mut weights = BTreeMap::new();
        for name in written {
            if hints.and_then(|map| map.get(name)).and_then(|hint| hint.get("dir")).and_then(Value::as_bool) == Some(true) {
                weights.extend(self.plan_folder(name, use_cache, wanted)?);
            } else {
                let path = self.cache_dir().join(name);
                if path.symlink_metadata().is_ok() && !self.downloaded.has(&path) {
                    return Err(Self::not_ours(&path));
                }
                let bytes = size(name)
                    .filter(|n| *n > 0)
                    .ok_or_else(|| AppError::with_status(format!("model download failed: size unknown for {name}"), 409))?;
                weights.insert(name.clone(), bytes);
            }
        }
        Ok(weights)
    }

    /// What a refusal calls the copy a start would make: its one file, or how many and the first of them. Singular either way: the words
    /// it goes into say "it takes".
    fn copy_called(written: &[String]) -> String {
        let first = written.first().map_or_else(String::new, |raw| Self::name_of(Path::new(raw)));
        match written.len() {
            1 => first,
            count => format!("the copy of {count} files ({first} and the rest)"),
        }
    }
}
