//! What a scout leaves that ended in the middle of a copy: an unfinished file or folder, on its record, under the name it is written by until it is
//! whole (issue #763). Nobody goes on with such a file — the next copy starts anew — and nobody took it away: it held its room for ever, and once
//! both names of a model were taken so, every start of that model was refused. The model's next copy clears it now, and it is the first to go
//! when room is needed. A folder's next copy goes on from its files, so only a need of room takes one.

use super::{ModelFetcher, Resolved};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

impl ModelFetcher {
    /// The names `local` is written by until it is whole: a file's, a file's where another holds the first, a folder's.
    pub(super) fn halfway_names(local: &Path) -> [PathBuf; 3] {
        let name = Self::name_of(local);
        [
            local.with_extension("tmp"),
            local.with_file_name(format!(".{name}.caravan.tmp")),
            local.with_file_name(format!("{name}.part")),
        ]
    }

    /// Whether `rel`, a path on this scout's record, is the name of a finished copy.
    pub(super) fn finished_name(rel: &Path) -> bool {
        rel.components().all(|part| {
            let std::path::Component::Normal(name) = part else { return false };
            let name = name.to_string_lossy();
            !name.starts_with('.') && !name.ends_with(".tmp") && !name.ends_with(".part")
        })
    }

    /// Whether it is the name of something unfinished.
    pub(super) fn is_halfway(rel: &Path) -> bool {
        let name = Self::name_of(rel);
        name.ends_with(".tmp") || name.ends_with(".part")
    }

    /// Takes the unfinished file or folder `path` away and off the record; false where it is not this scout's, or somebody writes it: nobody
    /// begins to until it is gone.
    pub(super) fn clears(&self, path: &Path) -> bool {
        let flying = self.in_flight.lock().unwrap_or_else(PoisonError::into_inner);
        if flying.contains(&Resolved::of(path)) || !self.downloaded.has(path) {
            return false;
        }
        let is_folder = path.symlink_metadata().is_ok_and(|meta| meta.is_dir());
        let gone = if is_folder { fs::remove_dir_all(path) } else { fs::remove_file(path) };
        if gone.is_ok() {
            self.downloaded.forget(path);
        }
        gone.is_ok()
    }

    /// Clears what an ended scout left of the file `local`, about to be copied anew: before the room for the copy is counted.
    pub(super) fn clear_leftovers(&self, local: &Path) {
        let [plain, hidden, _] = Self::halfway_names(local);
        for path in [plain, hidden] {
            self.clears(&path);
        }
    }
}
