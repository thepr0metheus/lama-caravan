//! How a model folder that came whole gets its name (#770). It is written beside its place, as `<name>.part`, and the folder of before may lie at the name. That one steps aside first, under a
//! hidden name of what never came whole, and goes once the new one has the name. So there is a whole folder under one of the two names at every moment. A scout that ends in between leaves the new one
//! as `<name>.part`: it is the model, and neither a clearing nor a need of room takes it for half of one. The next scout gives it the name as it starts.

use super::ModelFetcher;
use super::folder::Built;
use super::leaving::Aside;
use crate::errors::AppError;
use crate::log::Log;
use rules::GroupCopies;
use std::fs;
use std::path::{Path, PathBuf};

impl ModelFetcher {
    const PART: &'static str = ".part";

    /// Where the folder `local` is written until all of it came.
    pub(super) fn part_of(local: &Path) -> PathBuf {
        local.with_file_name(format!("{}{}", Self::name_of(local), Self::PART))
    }

    /// The folder that is written at `part`; `None`: that is no such place.
    fn written_at(part: &Path) -> Option<PathBuf> {
        Some(part.with_file_name(part.file_name()?.to_str()?.strip_suffix(Self::PART)?))
    }

    /// The name the library and a person know what lies at `path` by: a copy that stands aside, and a folder that waits for its name.
    pub(super) fn own_name(path: &Path) -> PathBuf {
        Aside::name_of(path).or_else(|| Self::written_at(path)).unwrap_or_else(|| path.to_path_buf())
    }

    /// Whether what lies at `path` never came whole. Its name says so, but for a folder that has all of its listing and waits for its name only.
    pub(super) fn is_unfinished(path: &Path) -> bool {
        let waits_for_its_name = || Self::written_at(path).is_some() && matches!(Self::built_by(path), Built::Whole(_));
        Self::is_halfway(path) && !waits_for_its_name()
    }

    /// A folder listing cannot vouch for a file of the same name, nor a file for a folder's contents.
    pub(super) fn different_kind(local: &Path) -> AppError {
        let at = local.display().to_string();
        AppError::with_status(
            format!(
                "{at}: a file and a folder have the same name. This may be the last copy. To use the library's model, move the copy here to a safe place and start again"
            ),
            409,
        )
        .said(GroupCopies::OTHER_KIND, [("file", at)])
    }

    /// Checked before a download and again when the folder takes its name.
    pub(super) fn folder_place(local: &Path) -> Result<Option<fs::Metadata>, AppError> {
        let there = local.symlink_metadata().ok();
        if there.as_ref().is_some_and(|meta| meta.is_file() && meta.len() != 0) {
            return Err(Self::different_kind(local));
        }
        Ok(there)
    }

    /// Gives the folder at `part`, which came whole, the name `local`. What lies there now goes, and it is this scout's; where the name cannot be given, it lies there as before.
    pub(super) fn takes_its_name(&self, part: &Path, local: &Path) -> Result<(), AppError> {
        let aside = self.steps_aside(local)?;
        if let Err(error) = fs::rename(part, local) {
            if let Some(aside) = &aside
                && fs::rename(aside, local).is_ok()
            {
                self.downloaded.forget(aside);
            }
            return Err(AppError::with_status(error.to_string(), 500));
        }
        self.downloaded.add(local);
        self.downloaded.forget(part);
        if let Some(aside) = aside {
            self.takes_away(&aside);
        }
        Ok(())
    }

    /// Where the folder that lies at `local` stands aside now; `None`: nothing lies there.
    fn steps_aside(&self, local: &Path) -> Result<Option<PathBuf>, AppError> {
        if Self::folder_place(local)?.is_none() {
            return Ok(None);
        }
        if !self.downloaded.has(local) {
            return Err(Self::not_ours(local));
        }
        let [_, aside, _] = Self::halfway_names(local);
        // One a scout left there that ended: another has had its name since.
        if self.downloaded.has(&aside) {
            self.takes_away(&aside);
        }
        // On the record before it moves: whatever ends this scout, the next one knows it for its own.
        self.downloaded.add(&aside);
        match fs::rename(local, &aside) {
            Ok(()) => Ok(Some(aside)),
            Err(error) => {
                self.downloaded.forget(&aside);
                Err(AppError::with_status(error.to_string(), 500))
            }
        }
    }

    /// Deletes a folder that stands aside. What cannot be deleted goes when room is needed, as all that never came whole does.
    fn takes_away(&self, aside: &Path) {
        let is_folder = aside.symlink_metadata().is_ok_and(|meta| meta.is_dir());
        let gone = if is_folder { fs::remove_dir_all(aside) } else { fs::remove_file(aside) };
        if gone.is_ok() {
            self.downloaded.forget(aside);
        }
    }

    /// Gives their names to the folders that came whole and that a scout which ended had yet to give theirs. One whose name is taken waits on: nobody decided yet that the folder there goes.
    pub(super) fn give_whole_folders_their_names(&self) {
        // The files of a folder that is moving are brought by the names they had as it began.
        if self.relocation.is_moving() {
            return;
        }
        for part in self.downloaded.paths() {
            let Some(local) = Self::written_at(&part).filter(|local| local.symlink_metadata().is_err()) else { continue };
            if matches!(Self::built_by(&part), Built::Whole(_)) && self.downloaded.rename(&part, &local) {
                Log::line(&format!(
                    "[llama-node] {}: the folder {} came whole and has its name now",
                    self.shelf.named,
                    local.display()
                ));
            }
        }
    }
}
