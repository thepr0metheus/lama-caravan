//! A path renamed inside a library, followed on this machine (issue #216). A shelf keeps a copy of a library's file under the file's path
//! from the library's root (`rules::StorePath`): the controller renamed the path, so the copy is renamed too, in its own folder — one
//! `rename(2)` on the shelf's disk — and the shelf's records with it. Left where it was, the copy would lie on the fast disk named by a path no
//! cell asks for any more, kept by its place in the log, while the next start copied the same model again under its new name.

use super::fetcher::ModelFetcher;
use super::files::{DownloadedFiles, Resolved};
use super::keeper::CacheKeeper;
use crate::errors::AppError;
use crate::log::Log;
use rules::StorePath;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;
use std::sync::PoisonError;

impl CacheKeeper {
    /// The copies this shelf keeps of what lay at `from` in the library, moved to `to`, with the record of downloads, the log of starts and
    /// the measured lengths. `{shelf, renamed: [{from, to}]}`, or a refusal that changes nothing on this shelf, the records included: while
    /// the shelf's folder moves or a cell brings its model (409), while a running cell reads one of the copies (409), or when the new path is
    /// taken on this shelf (409) — the controller names the refusal with the machine. Only what the record names is touched: a file the scout
    /// did not download stays where it is.
    pub fn rename_copies(&self, from: &str, to: &str) -> Result<Value, AppError> {
        let shelf = self.models.shelf;
        let _one_at_a_time = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        self.models.relocation.refuse_while_moving()?;
        self.refuse_while_loading(&format!("{} does not rename its copies", shelf.named))?;
        let ours: Vec<(String, String)> = self
            .models
            .downloaded
            .names()
            .into_iter()
            .filter_map(|name| StorePath::moved(&name, from, to).map(|new| (name, new)))
            .collect();
        if ours.is_empty() {
            return Ok(json!({"shelf": shelf.word, "renamed": []}));
        }
        let folder = self.models.cache_dir();
        self.refuse_held(&folder, &ours)?;
        let is_taken = |old: &str, new: &str| {
            let (from, to) = (folder.join(old), folder.join(new));
            to.symlink_metadata().is_ok() && !DownloadedFiles::is_one_name(&from, &to)
        };
        if let Some((_, new)) = ours.iter().find(|(old, new)| is_taken(old, new)) {
            return Err(AppError::with_status(format!("{new} is in {} already: the copy keeps its path", shelf.named), 409));
        }
        let mut renamed = Vec::new();
        let mut failed = None;
        for (old, new) in &ours {
            match self.rename_one(&folder, old, new) {
                Ok(true) => renamed.push(json!({"from": old, "to": new})),
                Ok(false) => {}
                Err(error) => {
                    failed = Some(error);
                    break;
                }
            }
        }
        // The log follows the library whatever this disk did: a copy that kept the old path keeps no place, and the next trim takes it.
        self.uses.follow(from, to);
        self.models.download_sizes.follow(from, to);
        self.forget_figures();
        if let Some(error) = failed {
            return Err(error);
        }
        Log::line(&format!(
            "[llama-node] {}: {from} is {to} in the library now — {} cop(ies) renamed",
            shelf.named,
            renamed.len()
        ));
        Ok(json!({"shelf": shelf.word, "renamed": renamed}))
    }

    /// What a machine answers when the library renamed a path: the copies of every shelf follow it, and each shelf answers for itself — one
    /// that refuses says why in its own row, and does not undo the other. 400 without two paths inside the library, or with one inside the
    /// other.
    pub fn rename_on(shelves: &[&Self], asked: &Map<String, Value>) -> Result<Value, AppError> {
        let path = |key: &str| asked.get(key).and_then(Value::as_str).and_then(StorePath::clean);
        let (Some(from), Some(to)) = (path("from"), path("to")) else {
            return Err(AppError::new("from and to are required: two paths inside the library"));
        };
        if StorePath::lies_in(&to, &from) {
            return Err(AppError::new(format!("{to} lies in {from}: a path cannot go inside itself")));
        }
        let rows: Vec<Value> = shelves
            .iter()
            .map(|keeper| {
                keeper
                    .rename_copies(&from, &to)
                    .unwrap_or_else(|error| json!({"shelf": keeper.models.shelf.word, "error": error.message}))
            })
            .collect();
        let ok = rows.iter().all(|row| row.get("error").is_none());
        Ok(json!({"ok": ok, "shelves": rows}))
    }

    /// Refuses when a running cell holds one of these copies, or a file in one of them: its process reads it by its path.
    fn refuse_held(&self, folder: &Path, ours: &[(String, String)]) -> Result<(), AppError> {
        let held = self.in_use(&self.uses.entries());
        let reading = ours.iter().map(|(old, _)| old).find(|old| {
            let place = Resolved::of(&folder.join(old));
            held.iter().any(|path| path.starts_with(&place))
        });
        match reading {
            Some(old) => Err(AppError::with_status(
                format!("a running cell reads {old} in {}: the copy keeps its path", self.models.shelf.named),
                409,
            )),
            None => Ok(()),
        }
    }

    /// One copy renamed and written down so; `false` for one the record named and the disk no longer has, which leaves the record too.
    fn rename_one(&self, folder: &Path, old: &str, new: &str) -> Result<bool, AppError> {
        let (from, to) = (folder.join(old), folder.join(new));
        if from.symlink_metadata().is_err() {
            self.models.downloaded.forget(&from);
            return Ok(false);
        }
        let failed = |error: std::io::Error| AppError::with_status(format!("{old} could not be renamed {new}: {error}"), 500);
        Self::respell(folder, old, new).map_err(failed)?;
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        fs::rename(&from, &to).map_err(failed)?;
        self.models.downloaded.renamed(old, &to);
        ModelFetcher::parents_left_empty(&from, folder);
        Ok(true)
    }

    /// Gives the folders on the way to `new`, and the file, its letters, as far as this disk takes them for those of `old` (issue #763). A file that is
    /// renamed changes no letter of the folders over it.
    fn respell(folder: &Path, old: &str, new: &str) -> std::io::Result<()> {
        let mut here = folder.to_path_buf();
        for (was, is) in Path::new(old).components().zip(Path::new(new).components()) {
            let (from, to) = (here.join(was), here.join(is));
            if was != is {
                if !DownloadedFiles::is_one_name(&from, &to) {
                    break;
                }
                fs::rename(from, &to)?;
            }
            here = to;
        }
        Ok(())
    }
}
