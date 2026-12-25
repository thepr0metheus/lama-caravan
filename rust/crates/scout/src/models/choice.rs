//! An explicit disk selection changes both paths in one settings write. Selecting the current
//! mount preserves each existing location. It never runs either of the legacy move/delete commands.
use super::clearing::Clearing;
use super::reservations::Reservations;
use super::{CacheKeeper, Resolved, Space};
use crate::errors::AppError;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

impl CacheKeeper {
    fn on_disk(&self, root: &Path, disk: &Space, default: &str) -> Result<PathBuf, AppError> {
        let old = self.models.cache_dir();
        let chosen = self.models.shelf.can_be_off || self.models.folder_chosen();
        if chosen && Space::same(Some(disk), self.shelf_disk(&old).as_ref()) == Some(true) {
            return Ok(old);
        }
        if !self.held_of_groups().is_empty() {
            return Err(AppError::with_status("this disk holds copies promised to a group", 409));
        }
        let folder = root.join("caravan").join(default);
        if Resolved::of(&folder) != folder || Space::same(Some(disk), self.shelf_disk(&folder).as_ref()) != Some(true) {
            return Err(AppError::new("model folder is not on the selected disk"));
        }
        Ok(folder)
    }

    /// The folders the two shelves go to on the disk at `mount`, this one's first; or why they do not go now, for what is known here.
    fn folders_on(&self, book: &mut Reservations, work: &Self, mount: &str) -> Result<[PathBuf; 2], AppError> {
        let root = Path::new(mount);
        self.models.relocation.refuse_while_moving()?;
        if book.busy() || !self.cells.live_cells().is_empty() || !self.cells.loading_cells().is_empty() {
            return Err(AppError::with_status("stop cells and wait for downloads before changing the model disk", 409));
        }
        let disk = self
            .shelf_disk(root)
            .filter(|disk| root.is_absolute() && root.is_dir() && disk.mount.as_deref() == Some(mount))
            .ok_or_else(|| AppError::new("choose an available mount point"))?;
        let cache = self.on_disk(root, &disk, "llama-model-cache")?;
        let fast = work.on_disk(root, &disk, "engine-model-cache")?;
        if cache.starts_with(&fast) || fast.starts_with(&cache) {
            return Err(AppError::new("model folders must be separate"));
        }
        let data = super::EngineData::new(&self.models.state, std::sync::Arc::clone(&self.models.clock));
        if [&cache, &fast].iter().any(|to| data.dirs().iter().any(|dir| to.starts_with(dir) || dir.starts_with(to))) {
            return Err(AppError::new("model folders overlap engine data"));
        }
        Ok([cache, fast])
    }

    /// The clearings of the folders that `going` leaves, each for a folder the copies may have.
    fn left_for<'a>(&'a self, work: &'a Self, going: &[PathBuf; 2]) -> Result<Vec<Clearing<'a>>, AppError> {
        let leaves = |(shelf, to): &(&Self, &PathBuf)| shelf.models.cache_dir() != **to;
        let left: Vec<_> = [self, work].into_iter().zip(going).filter(leaves).collect();
        let until = self.models.asked_until();
        left.iter().try_for_each(|(shelf, to)| shelf.models.refuse_a_library(to, "a model folder", until))?;
        Ok(left.into_iter().map(|(shelf, _)| shelf.models.emptying(until)).collect())
    }

    /// Switch the destinations of future downloads, leaving all existing files in place. Nobody looks into a folder that is left, so it is left with no model in it that the library cannot bring again
    /// (409, the models named), as on every other way.
    pub fn choose_disk(&self, work: &Self, mount: &str) -> Result<Value, AppError> {
        // Nobody waits for the library to hear a refusal that needs no word of it.
        let going = self.folders_on(&mut self.models.book.lock().unwrap_or_else(PoisonError::into_inner), work, mount)?;
        let left = self.left_for(work, &going)?;
        let mut book = self.models.book.lock().unwrap_or_else(PoisonError::into_inner);
        let _cache = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let _work = work.busy.lock().unwrap_or_else(PoisonError::into_inner);
        if self.folders_on(&mut book, work, mount)? != going {
            return Err(AppError::with_status("the model folders changed meanwhile: choose the disk again", 409));
        }
        Clearing::refuse_to_leave(&left)?;
        let disk = self.shelf_disk(Path::new(mount));
        for folder in &going {
            Self::can_write_in(folder, "model folder")?;
            if Space::same(disk.as_ref(), self.shelf_disk(folder).as_ref()) != Some(true) {
                return Err(AppError::new("the selected disk changed"));
            }
        }
        let [cache, fast] = &going;
        self.models.folders.choose(cache, fast)?;
        self.forget_figures();
        work.forget_figures();
        Ok(json!({"dir":cache,"workDir":fast,"removed":0,"freedBytes":0}))
    }
}
