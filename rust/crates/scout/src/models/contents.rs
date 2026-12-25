//! What lies in a model folder here (#770). Such a folder goes, is left behind and is replaced as one, so whatever lies in it may be lost with it, and its listing is no word on that: the
//! listing may not read, a file may be another one than it says, and an engine or a person may have put one there.

use super::{DownloadedFiles, ModelFetcher, Walk};
use rules::StorePath;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The contents of one folder, as they were when it was looked at.
#[derive(Debug)]
pub(super) struct Contents {
    root: PathBuf,
    /// Its files, each with its bytes.
    pub(super) files: BTreeMap<PathBuf, u64>,
    /// What is no file of a model: the listing, links, which are made again by it, and files that never came whole.
    rest: BTreeMap<PathBuf, u64>,
    /// The folders inside it, each before those it holds.
    folders: Vec<PathBuf>,
}

impl Contents {
    /// What goes with the model folder at `root`. A file that came by itself, for an assembly that reads it alone, is on the record by itself, and goes or stays by itself.
    pub(super) fn of(models: &ModelFetcher, root: &Path) -> Self {
        let cache = models.cache_dir();
        let name = |path: &Path| path.strip_prefix(&cache).ok().map(|rel| rel.to_string_lossy().into_owned());
        let folder = name(root);
        let lies_in = |name: &String| folder.as_ref().is_some_and(|folder| name != folder && StorePath::lies_in(name, folder));
        let alone: BTreeSet<String> = models.downloaded.names().into_iter().filter(lies_in).collect();
        Self::but(root, |path| name(path).is_some_and(|rel| DownloadedFiles::covers(&alone, &rel)))
    }

    /// All that lies in the folder at `root`, whoever brought it.
    pub(super) fn all(root: &Path) -> Self {
        Self::but(root, |_| false)
    }

    fn but(root: &Path, is_apart: impl Fn(&Path) -> bool) -> Self {
        let mark = root.join(ModelFetcher::FOLDER_MARK);
        let mut out = Self { root: root.to_path_buf(), files: BTreeMap::new(), rest: BTreeMap::new(), folders: Vec::new() };
        for path in Walk::entries(root).into_iter().filter(|path| !is_apart(path)) {
            match path.symlink_metadata() {
                Ok(meta) if meta.is_dir() => out.folders.push(path),
                Ok(meta) if meta.is_file() && path != mark && !ModelFetcher::is_halfway(&path) => {
                    out.files.insert(path, meta.len());
                }
                // absent-ok: one that is gone since it was listed takes nothing.
                meta => drop(out.rest.insert(path, meta.map_or(0, |meta| meta.len()))),
            }
        }
        out
    }

    /// The files something is lost with: one of no bytes holds nothing.
    pub(super) fn to_lose(&self) -> impl Iterator<Item = &PathBuf> {
        self.files.iter().filter(|(_, bytes)| **bytes != 0).map(|(path, _)| path)
    }

    /// The bytes all of it takes; a link is measured as a link.
    pub(super) fn bytes(&self) -> u64 {
        self.files.values().chain(self.rest.values()).sum()
    }

    /// Its files by their names inside the folder, each with its bytes.
    pub(super) fn by_name(&self) -> BTreeMap<String, u64> {
        let name = |path: &Path| path.strip_prefix(&self.root).ok().map(|rel| rel.to_string_lossy().into_owned());
        self.files.iter().filter_map(|(path, bytes)| Some((name(path)?, *bytes))).collect()
    }

    /// Takes all of it away, and the folders that leaves empty; false: not all of it went. The listing goes last: it says what a deletion that was broken off took, and nobody has a whole model there
    /// (`Built::Broken`).
    pub(super) fn is_removed(&self) -> bool {
        let mark = self.root.join(ModelFetcher::FOLDER_MARK);
        let rest = self.rest.keys().chain(self.files.keys()).filter(|path| **path != mark);
        let is_gone = |path: &PathBuf| fs::remove_file(path).is_ok() || path.symlink_metadata().is_err();
        // Each is tried, whatever became of the one before.
        let stayed = rest.filter(|path| !is_gone(path)).count();
        if stayed != 0 || !is_gone(&mark) {
            return false;
        }
        for folder in self.folders.iter().rev().chain([&self.root]) {
            // Only an empty one goes: what came by itself may lie there.
            drop(fs::remove_dir(folder));
        }
        true
    }
}
