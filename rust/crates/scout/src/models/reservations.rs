//! A plan lives from admission until its last reader leaves. Both shelves share the admission lock,
//! never the transfer lock: another assembly may join the same download while bytes are moving.
use super::comparison::Comparison;
use super::{ModelFetcher, Resolved, Space};
use crate::errors::AppError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

#[derive(Default)]
pub(super) struct Reservations {
    plans: Vec<Weak<Plan>>,
}

pub(super) struct Plan {
    root: PathBuf,
    disk: Option<Space>,
    protected: BTreeSet<PathBuf>,
    due: Mutex<BTreeMap<PathBuf, u64>>,
}

impl Reservations {
    fn active(&mut self) -> Vec<Arc<Plan>> {
        self.plans.retain(|plan| plan.strong_count() != 0);
        self.plans.iter().filter_map(Weak::upgrade).collect()
    }

    pub(super) fn busy(&mut self) -> bool {
        !self.active().is_empty()
    }

    pub(super) fn snapshot(
        &mut self,
        models: &ModelFetcher,
        single: Option<(&Path, u64)>,
    ) -> Result<(u64, BTreeSet<PathBuf>), String> {
        let root = models.cache_dir();
        let disk = models.disks.under(&root);
        let mut protected = BTreeSet::new();
        let mut due = BTreeMap::<PathBuf, u64>::new();
        for plan in self.active() {
            protected.extend(plan.protected.iter().cloned());
            // Unknown identity is never permission to reclaim from a neighbour. Count its
            // reservations conservatively unless we know the file systems are separate.
            if root != plan.root && Space::same(disk.as_ref(), plan.disk.as_ref()) == Some(false) {
                continue;
            }
            for (path, bytes) in plan.due.lock().unwrap_or_else(PoisonError::into_inner).iter() {
                let old = due.entry(path.clone()).or_default();
                *old = (*old).max(*bytes);
            }
        }
        if let Some((path, coming)) = single {
            due.insert(path.to_path_buf(), coming);
            protected.insert(Resolved::of(path));
        }
        let need = due.values().try_fold(0u64, |sum, n| sum.checked_add(*n)).ok_or("model sizes overflow")?;
        Ok((need, protected))
    }
}

impl ModelFetcher {
    pub(super) fn reserve(
        &self,
        files: &[String],
        writes: &BTreeMap<String, u64>,
        label: &str,
        use_cache: bool,
    ) -> Result<Arc<Plan>, AppError> {
        self.reserve_until(files, writes, label, use_cache, self.clock.monotonic() + Comparison::START)
    }

    pub(super) fn reserve_until(
        &self,
        files: &[String],
        writes: &BTreeMap<String, u64>,
        label: &str,
        use_cache: bool,
        until: f64,
    ) -> Result<Arc<Plan>, AppError> {
        let mut book = self.book.lock().unwrap_or_else(PoisonError::into_inner);
        self.relocation.refuse_while_moving()?;
        let root = self.cache_dir();
        let mut due = BTreeMap::new();
        for (raw, size) in writes {
            let path = root.join(raw);
            self.same_target(&path).map_err(|words| AppError::with_status(words, 409))?;
            let left = if use_cache { size.saturating_sub(self.being_written(raw)) } else { *size };
            due.insert(path, left);
        }
        let protected =
            files.iter().flat_map(|name| self.splits.parts(name)).map(|name| Resolved::of(&root.join(name))).collect();
        let plan = Arc::new(Plan { disk: self.disks.under(&root), root, protected, due: Mutex::new(due) });
        book.plans.push(Arc::downgrade(&plan));
        if !writes.is_empty() {
            let request = book.snapshot(self, None);
            drop(book);
            request
                .and_then(|(need, protected)| self.room_for(need, label, &protected, until))
                .map_err(|words| AppError::with_status(words, 409))?;
        }
        Ok(plan)
    }

    /// An unrelated writer can consume the reserve after the HTTP headers arrive.
    pub(super) fn check_free(&self, path: &Path, left: u64) -> Result<(), String> {
        let free = self.disks.free(path).ok_or("model disk free space unknown")?;
        let missing = Self::missing(left, free);
        if missing > 0 {
            return Err(format!("model disk changed during download: missing {missing} bytes"));
        }
        Ok(())
    }

    pub(super) fn before_write(&self, path: &Path, coming: u64, label: &str) -> Result<(), String> {
        let mut book = self.book.lock().unwrap_or_else(PoisonError::into_inner);
        self.same_target(path)?;
        book.update(path, coming);
        let (need, protected) = book.snapshot(self, Some((path, coming)))?;
        drop(book);
        self.room_for(need, label, &protected, self.clock.monotonic() + Comparison::START)
    }

    fn same_target(&self, path: &Path) -> Result<(), String> {
        let (root, target) = (self.disks.under(&self.cache_dir()), self.disks.under(path));
        let same = Space::same(root.as_ref(), target.as_ref());
        let known_mount = root.as_ref().and_then(|disk| disk.mount.as_ref()).is_some();
        if target.is_none() || same == Some(false) || (known_mount && same.is_none()) {
            return Err("download destination is unavailable or on a different disk".into());
        }
        Ok(())
    }

    pub(super) fn remaining(&self, path: &Path, left: u64) {
        self.book.lock().unwrap_or_else(PoisonError::into_inner).update(path, left);
    }
}

impl Reservations {
    fn update(&mut self, path: &Path, left: u64) {
        for plan in self.active() {
            if let Some(bytes) = plan.due.lock().unwrap_or_else(PoisonError::into_inner).get_mut(path) {
                *bytes = left;
            }
        }
    }
}
