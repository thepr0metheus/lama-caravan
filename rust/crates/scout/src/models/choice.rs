//! An explicit disk selection changes both paths in one settings write. Selecting the current
//! mount preserves each existing location. It never runs either of the legacy move/delete commands.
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

    /// Switch the destinations of future downloads, leaving all existing files in place.
    pub fn choose_disk(&self, work: &Self, mount: &str) -> Result<Value, AppError> {
        let root = Path::new(mount);
        let mut book = self.models.book.lock().unwrap_or_else(PoisonError::into_inner);
        let _cache = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let _work = work.busy.lock().unwrap_or_else(PoisonError::into_inner);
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
        for folder in [&cache, &fast] {
            if data.dirs().iter().any(|dir| folder.starts_with(dir) || dir.starts_with(folder)) {
                return Err(AppError::new("model folders overlap engine data"));
            }
            Self::can_write_in(folder, "model folder")?;
            if Space::same(Some(&disk), self.shelf_disk(folder).as_ref()) != Some(true) {
                return Err(AppError::new("the selected disk changed"));
            }
        }
        self.models.folders.choose(&cache, &fast);
        self.forget_figures();
        work.forget_figures();
        Ok(json!({"dir":cache,"workDir":fast,"removed":0,"freedBytes":0}))
    }
}
