//! A copy that may go to make room. The local inode must still be the finished download, and the library's word on it is asked twice (`pair.rs`): as
//! the copies are put in their order, and once more at the last moment. A copy whose pair lies in the library can be brought again; one the library
//! replaced or lost goes before those, by the controller's word alone (issue #763). Whatever nobody can tell keeps the copy.
use super::member::{Alone, Goes, Member};
use super::reservations::NoRoom;
use super::{CacheKeeper, ModelFetcher, Patience, Resolved, Space, Walk};
use crate::log::Log;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

pub(super) struct Candidate<'a> {
    pub(super) shelf: &'a CacheKeeper,
    pub(super) path: PathBuf,
    pub(super) bytes: u64,
    pub(super) last: Option<i64>,
    /// Its files. None of something unfinished: the library has nothing to say of it.
    members: Vec<Member>,
    folder: Option<super::manifest::Manifest>,
}

impl<'a> Candidate<'a> {
    pub(super) fn inspect(
        shelf: &'a CacheKeeper,
        path: PathBuf,
        disk: &Space,
        protected: &BTreeSet<PathBuf>,
        runs: &BTreeMap<PathBuf, i64>,
    ) -> Option<Self> {
        let models = &shelf.models;
        let root = models.cache_dir();
        let rel = path.strip_prefix(&root).ok()?;
        let halfway = ModelFetcher::is_halfway(rel);
        if !(halfway || ModelFetcher::finished_name(rel))
            || Resolved::of(&root).join(rel) != fs::canonicalize(&path).ok()?
            || !models.downloaded.has(&path)
            || models.is_flying(&path)
            || models.is_flying(&path.with_extension("tmp"))
            || Space::same(Some(disk), models.disks.under(&path).as_ref()) != Some(true)
            || models.relocation.is_moving()
        {
            return None;
        }
        let resolved = Resolved::of(&path);
        if protected.iter().any(|other| resolved.starts_with(other) || other.starts_with(&resolved)) {
            return None;
        }
        let is_folder = path.symlink_metadata().ok()?.is_dir();
        let (members, folder) = if halfway {
            (Vec::new(), None)
        } else if is_folder {
            let (folder, members) = super::manifest::Manifest::read(&path, models, disk)?;
            (members, Some(folder))
        } else {
            (vec![Member::new(path.clone())?], None)
        };
        let files: Vec<PathBuf> = match members.is_empty() {
            true if is_folder => Walk::entries(&path).into_iter().filter(|file| file.is_file()).collect(),
            true => vec![path.clone()],
            false => members.iter().map(|member| member.path.clone()).collect(),
        };
        let bytes = files
            .iter()
            .try_fold(0u64, |sum, file| sum.checked_add(models.disks.allocation_bytes(file, &file.symlink_metadata().ok()?)))?;
        if bytes == 0 {
            return None;
        }
        let last = runs.get(&resolved).copied();
        Some(Self { shelf, path, bytes, last, members, folder })
    }

    /// Why it goes, by what is known of it now; `None`: it stays.
    pub(super) fn goes(&self) -> Option<Goes> {
        if self.members.is_empty() {
            return Some(Goes::Halfway);
        }
        if self.members.iter().any(Member::keeps) {
            return None;
        }
        self.alone().map_or(Some(Goes::Again), Alone::goes)
    }

    /// What is said of its file without a pair in the library: of the one that keeps the copy, or of the one that says the most of it.
    pub(super) fn alone(&self) -> Option<&Alone> {
        match self.members.iter().find(|member| member.keeps()) {
            Some(member) => member.alone(),
            None => self.members.iter().filter_map(Member::alone).max_by_key(|alone| alone.weight()),
        }
    }

    /// Whether it stays only until the library answers: it has yet to say what may become of a file of it, and no other file keeps it.
    pub(super) fn is_open(&self) -> bool {
        self.members.iter().any(Member::is_open) && self.members.iter().all(|member| member.is_open() || !member.keeps())
    }

    /// Whether it passes for a copy of what the library has, and a file of it was read by its beginning only: it may still turn out another.
    pub(super) fn only_begun(&self) -> bool {
        self.goes() == Some(Goes::Again) && self.members.iter().any(Member::only_begun)
    }

    /// Asks what the library has for each file of it, up to the first that keeps it; false when nobody answers.
    pub(super) fn look(&mut self, patience: &Patience<'_>) -> Result<bool, String> {
        let models = &self.shelf.models;
        for member in &mut self.members {
            patience.lasts(models.clock.as_ref())?;
            if !member.look(models, &|| patience.lasts(models.clock.as_ref()).is_ok()) {
                return Ok(false);
            }
            if member.keeps() {
                break;
            }
        }
        Ok(true)
    }

    /// What the library said of it holds no more.
    pub(super) fn unsay(&mut self) {
        let models = &self.shelf.models;
        self.members.iter_mut().for_each(|member| member.unsay(models));
    }

    /// Reads to its end what only begins as the library's file does: it goes as the same file, or as another.
    pub(super) fn prove(&mut self, patience: &Patience<'_>) -> Result<(), String> {
        self.members.iter_mut().try_for_each(|member| member.prove(&self.shelf.models, patience))
    }

    /// Writes down what was found of its files: a start does, and an estimate does not.
    pub(super) fn write_down(&self) {
        for member in &self.members {
            member.write_down(&self.shelf.models);
        }
    }

    pub(super) fn still_safe(&self, disk: &Space, protected: &BTreeSet<PathBuf>) -> bool {
        let models = &self.shelf.models;
        let resolved = Resolved::of(&self.path);
        !protected.iter().any(|other| resolved.starts_with(other) || other.starts_with(&resolved))
            && !models.is_flying(&self.path)
            && !models.is_flying(&self.path.with_extension("tmp"))
            && models.downloaded.has(&self.path)
            && Space::same(Some(disk), models.disks.under(&self.path).as_ref()) == Some(true)
            && !models.relocation.is_moving()
            && self.folder.as_ref().is_none_or(|folder| folder.unchanged())
            && self.members.iter().all(|member| member.unchanged())
    }

    /// Asks the library about each file of it once more, up to the first that keeps it now: the last question before it goes. False when nobody
    /// answers.
    pub(super) fn ask_again(&mut self, patience: &Patience<'_>) -> Result<bool, String> {
        let models = &self.shelf.models;
        patience.lasts(models.clock.as_ref())?;
        for member in &mut self.members {
            let answered = member.ask_again(models, &|| patience.lasts(models.clock.as_ref()).is_ok());
            // A stop may have come with the answer, or the time run out before it: that is no word of the library's.
            patience.lasts(models.clock.as_ref())?;
            if !answered {
                return Ok(false);
            }
            if member.keeps() {
                break;
            }
        }
        Ok(true)
    }

    /// Its path on its shelf.
    pub(super) fn file(&self) -> String {
        self.path.strip_prefix(self.shelf.models.cache_dir()).unwrap_or(&self.path).display().to_string()
    }

    /// The journal's line once it went.
    pub(super) fn went(&self, why: Goes) -> String {
        let (shelf, size) = (self.shelf.models.shelf.named, ModelFetcher::size_words(self.bytes));
        format!("[llama-node] {shelf}: {} ({size}) went to make room: {}", self.file(), why.words())
    }

    pub(super) fn remove(
        &self,
        disk: &Space,
        protected: &impl Fn() -> BTreeSet<PathBuf>,
        still_needed: impl Fn() -> Result<bool, NoRoom>,
    ) -> Result<bool, NoRoom> {
        let runs = self.shelf.last_runs(&self.shelf.uses.entries());
        let Some(now) = Self::inspect(self.shelf, self.path.clone(), disk, &protected(), &runs) else {
            return Ok(false);
        };
        if now.last != self.last || now.bytes != self.bytes || now.folder != self.folder {
            return Ok(false);
        }
        let models = &self.shelf.models;
        let Some(why) = self.goes() else { return Ok(false) };
        if !self.still_safe(disk, &protected()) || !still_needed()? || !self.still_safe(disk, &protected()) {
            return Ok(false);
        }
        if let Some(folder) = &self.folder {
            if !folder.unlink(&self.members, &protected) {
                // After a partial unlink the ledger must never authorise a later recursive replacement.
                if !self.path.join(ModelFetcher::FOLDER_MARK).is_file() {
                    models.downloaded.forget(&self.path);
                    self.shelf.forget_figures();
                }
                return Ok(false);
            }
        } else if why == Goes::Halfway {
            if !models.clears(&self.path) {
                return Ok(false);
            }
        } else if fs::remove_file(&self.path).is_err() {
            return Ok(false);
        }
        models.downloaded.forget(&self.path);
        models.remember_source(&self.path, None);
        self.shelf.forget_figures();
        Log::line(&self.went(why));
        Ok(true)
    }
}
