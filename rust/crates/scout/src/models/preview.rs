//! A read-only estimate for an actual request. Never reserve, touch settings, or pass a
//! preview back to admission: the latter always takes a fresh reading and finds its own copies.
use super::recovery::Candidate;
use super::{CacheKeeper, ModelFetcher, Space};
use crate::errors::AppError;
use serde_json::{Map, Value, json};
use std::path::{Component, Path};

impl CacheKeeper {
    fn preview_disk(&self, mount: &str) -> Result<Space, AppError> {
        self.models.relocation.refuse_while_moving()?;
        if self.models.book.try_lock().map_or(true, |mut book| book.busy()) {
            return Err(AppError::with_status("a model transfer is in progress", 409));
        }
        let disk = self.shelf_disk(&self.models.cache_dir());
        disk.filter(|d| mount.starts_with('/') && d.mount.as_deref() == Some(mount))
            .ok_or_else(|| AppError::with_status("model disk unknown or changed", 409))
    }

    /// The caller knows the extra bytes and names every file required, including existing parts.
    pub fn preview(&self, work: &Self, asked: &Map<String, Value>) -> Result<Value, AppError> {
        let target = match asked.get("shelf").and_then(Value::as_str) {
            Some("work") if work.models.folder_chosen() => work,
            Some("cache") if !self.models.off.is_off() => self,
            _ => return Err(AppError::with_status("model folder unavailable", 409)),
        };
        let mount = asked.get("path").and_then(Value::as_str).ok_or_else(|| AppError::new("mount required"))?;
        let bytes = asked.get("needBytes").and_then(Value::as_u64).ok_or_else(|| AppError::new("needBytes required"))?;
        let files: Vec<String> = asked
            .get("files")
            .and_then(Value::as_array)
            .and_then(|names| names.iter().map(|name| name.as_str().map(str::to_string)).collect())
            .ok_or_else(|| AppError::new("files required"))?;
        if files.is_empty()
            || files.iter().any(|f| f.is_empty() || Path::new(f).components().any(|p| !matches!(p, Component::Normal(_))))
        {
            return Err(AppError::new("relative model files required"));
        }
        let disk = target.preview_disk(mount)?;
        let pins = target.files_of(&files);
        for path in &pins {
            if !path.starts_with(super::Resolved::of(&target.models.cache_dir()))
                || Space::same(Some(&disk), target.shelf_disk(path).as_ref()) != Some(true)
            {
                return Err(AppError::with_status("model destination changed", 409));
            }
        }
        let shelves = &[self, work];
        let skipped = bytes == 0 || ModelFetcher::missing(bytes, disk.free) == 0;
        let copies = if skipped {
            Vec::new()
        } else {
            Self::candidates(
                shelves,
                &disk,
                &pins,
                ModelFetcher::missing(bytes, disk.free),
                target.models.clock.monotonic() + super::comparison::Comparison::RPC,
            )
            .map_err(|e| AppError::with_status(e, 409))?
        };
        let now = target.preview_disk(mount)?;
        if Space::same(Some(&disk), Some(&now)) != Some(true)
            || (skipped && bytes != 0 && ModelFetcher::missing(bytes, now.free) > 0)
        {
            return Err(AppError::with_status("disk space changed, check again", 409));
        }
        Self::estimate(bytes, &now, copies)
    }

    fn estimate(bytes: u64, disk: &Space, copies: Vec<Candidate<'_>>) -> Result<Value, AppError> {
        let required = if bytes == 0 { 0 } else { ModelFetcher::missing(bytes, disk.free) };
        let mut rows = Vec::new();
        let mut freed = 0_u128;
        for copy in copies {
            if freed >= required {
                break;
            }
            let root = copy.shelf.models.cache_dir();
            let file = copy.path.strip_prefix(root).map_err(|_| AppError::with_status("model folder changed", 409))?;
            rows.push(json!({"shelf":copy.shelf.models.shelf.word,"file":file,"bytes":copy.bytes,"lastRun":copy.last}));
            freed += u128::from(copy.bytes);
        }
        let missing = required.saturating_sub(freed);
        let possible = missing == 0;
        let left = (u128::from(disk.free) + freed).checked_sub(u128::from(bytes)).filter(|_| possible);
        if required > u128::from(u64::MAX) || freed > u128::from(u64::MAX) || left.is_some_and(|n| n > u128::from(u64::MAX)) {
            return Err(AppError::new("model sizes overflow"));
        }
        Ok(json!({"ok":true,"possible":possible,"disk":disk.reported(),"reserveBytes":ModelFetcher::LEFT_FREE,
            "needBytes":bytes,"requiredBytes":required,"candidates":rows,"removeCount":if possible {rows.len()}else{0},
            "candidateBytes":freed,"missingBytes":missing,"remainingBytes":left}))
    }
}
