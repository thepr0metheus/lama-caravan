//! Whether the folder a shelf keeps its copies in and a library are one folder, or one of them lies in the other. A machine may see the library itself: the controller runs on it, or a share with the
//! library is mounted there. In a folder of the library a copy may be the very file the controller says the library has, and none of them goes. The files this scout did not download are the
//! library's then, and so they are in a folder that holds a library: they are not cleared away. No such folder is taken for the copies.
//!
//! Two things tell it. The mark of a library stands in the folder, above it or below it. The main folder of models may carry no mark, and a share may show a part of a library alone, so the scout
//! puts a file of a name nobody else has into the folder and asks the controller about it (`CopiesProbe`).

use super::cache_off::MarkSeen;
use super::files::{Resolved, Walk};
use super::pair::Said;
use super::{ModelFetcher, Wanted};
use crate::errors::AppError;
use crate::http_client::HttpError;
use net::Randomness;
use rules::{CopiesProbe, KeptCopies, LibraryMark, Unpaired};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// How a folder of copies stands to the libraries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stands {
    /// They have no file in common.
    Apart,
    /// It is a library's folder, or lies in one.
    InLibrary,
    /// A library lies in it.
    HoldsLibrary,
    /// Nobody said.
    Unsaid,
}

/// The file the controller is asked about, for as long as it is asked.
struct Probe {
    name: String,
    path: PathBuf,
}

impl Probe {
    /// `None`: no file can be put there.
    fn put_in(folder: &Path) -> Option<Self> {
        let random: String = Randomness::bytes(16)?.iter().map(|byte| format!("{byte:02x}")).collect();
        let name = CopiesProbe::named(&random);
        let path = folder.join(&name);
        // It is empty: a disk with no room left still takes it.
        fs::File::create_new(&path).ok()?;
        Some(Self { name, path })
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        // What is left of it is no file anybody counts, and empty.
        drop(fs::remove_file(&self.path));
    }
}

/// The folders made to put a probe into one that was not there yet. They go again with it: whoever takes the folder makes it.
struct Made(Vec<PathBuf>);

impl Made {
    fn all_of(folder: &Path) -> Self {
        let made = folder.ancestors().take_while(|at| !at.exists()).map(Path::to_path_buf).collect();
        // Where it cannot be made no probe can be put, and whoever takes the folder says why.
        drop(fs::create_dir_all(folder));
        Self(made)
    }

    fn take_back(self) {
        for folder in self.0 {
            // Only an empty one goes.
            drop(fs::remove_dir(folder));
        }
    }
}

impl ModelFetcher {
    /// How `folder` stands. Nothing may be locked meanwhile: the controller looks through its libraries for the probe, and that takes seconds.
    pub(super) fn stands(&self, folder: &Path, go_on: &dyn Fn() -> bool) -> Stands {
        let folder = Resolved::of(folder);
        // A mark at the top of the folder or above it.
        if folder.ancestors().any(|at| MarkSeen::of(at) == MarkSeen::Marked) {
            return Stands::InLibrary;
        }
        let seen = Probe::put_in(&folder).map_or(Stands::Unsaid, |probe| self.is_seen(&probe, go_on));
        let is_mark = |path: &PathBuf| path.file_name().is_some_and(|name| name == LibraryMark::NAME);
        match seen {
            Stands::Apart if Walk::entries(&folder).iter().any(is_mark) => Stands::HoldsLibrary,
            seen => seen,
        }
    }

    fn is_seen(&self, probe: &Probe, go_on: &dyn Fn() -> bool) -> Stands {
        let Ok(controller) = self.controller(&probe.name) else { return Stands::Unsaid };
        let url = format!("{controller}/api/models/download?path={}&{}=0", probe.name, Unpaired::COPY_BYTES);
        let body = match self.http.get_in_turns(&url, &self.token_fields(), Wanted::turns(Self::SILENCE, go_on)) {
            // It lies at the top of the models folder itself.
            Ok(_) => return Stands::InLibrary,
            Err(HttpError::Status(404, body)) => body,
            Err(_) => return Stands::Unsaid,
        };
        let holds =
            serde_json::from_str::<Value>(&body).is_ok_and(|said| said.get(CopiesProbe::HOLDS) == Some(&Value::Bool(true)));
        match Said::nowhere(&body) {
            Said::Nowhere(Unpaired::Moved, _) => Stands::InLibrary,
            Said::Nowhere(Unpaired::GoesFirst, _) if holds => Stands::HoldsLibrary,
            Said::Nowhere(Unpaired::GoesFirst, _) => Stands::Apart,
            _ => Stands::Unsaid,
        }
    }

    /// Refuses `folder` for the copies when it is a library's. Where nobody can say before the time is out (`asked_until`), it is taken: nothing goes from it by itself before somebody could.
    pub(super) fn refuse_a_library(&self, folder: &Path, what: &str, until: f64) -> Result<(), AppError> {
        let made = Made::all_of(folder);
        let stands = self.stands(folder, &|| self.clock.monotonic() < until);
        made.take_back();
        if matches!(stands, Stands::Apart | Stands::Unsaid) {
            return Ok(());
        }
        let words = format!(
            "{what} may not be {}: it is a folder of the library, or holds one — the models there are the library's own, not copies. Choose another folder",
            folder.display()
        );
        Err(Self::of_a_library(words, folder))
    }

    /// Refuses to delete the files of this shelf's folder that the scout did not download while they may be the library's.
    pub(super) fn refuse_to_clear_a_library(&self) -> Result<(), AppError> {
        let (folder, until) = (self.cache_dir(), self.asked_until());
        match self.stands(&folder, &|| self.clock.monotonic() < until) {
            Stands::Apart => Ok(()),
            Stands::InLibrary | Stands::HoldsLibrary => {
                let words = format!(
                    "nothing was deleted: {} is a folder of the library, or holds one, and these files are the library's — choose another folder for the copies",
                    folder.display()
                );
                Err(Self::of_a_library(words, &folder))
            }
            Stands::Unsaid => {
                let words = format!(
                    "nothing was deleted: the controller did not say whether {} is a folder of the library, and these files may be the library's — try again when it answers",
                    folder.display()
                );
                Err(AppError::with_status(words, 409).said(KeptCopies::FOLDER_UNASKED, Self::named_folder(&folder)))
            }
        }
    }

    fn of_a_library(words: String, folder: &Path) -> AppError {
        AppError::with_status(words, 409).said(KeptCopies::FOLDER_IS_LIBRARY, Self::named_folder(folder))
    }

    fn named_folder(folder: &Path) -> [(&'static str, String); 1] {
        [(KeptCopies::FOLDER, folder.display().to_string())]
    }
}
