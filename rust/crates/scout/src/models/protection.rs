//! The shelf's file protection: which assemblies use a file and when a failed start may replace it.

use crate::errors::AppError;
use crate::log::Log;
use crate::models::ModelFetcher;
use crate::models::files::Resolved;
use crate::models::keeper::CacheKeeper;
use crate::models::last_copy::Pair;
use crate::models::uses::ModelUses;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{MutexGuard, PoisonError};

impl CacheKeeper {
    /// The files of every cell that is starting or running and of every running process.
    pub(super) fn in_use(&self, uses: &[Value]) -> BTreeSet<PathBuf> {
        self.in_use_by(uses).into_values().flatten().collect()
    }

    fn in_use_by(&self, uses: &[Value]) -> BTreeMap<String, BTreeSet<PathBuf>> {
        let live = self.cells.live_cells();
        let mut out = self.process_files();
        self.include_requests(&mut out, &live, uses);
        out
    }

    /// A relative request protects both shelves. Only an absolute path held by a running
    /// process identifies which copy is actually in use. Take both readings from one snapshot.
    pub(super) fn inventory_use(&self, uses: &[Value]) -> (BTreeSet<PathBuf>, BTreeSet<PathBuf>) {
        let live = self.cells.live_cells();
        let mut protected = self.process_files();
        let active = protected.values().flatten().cloned().collect();
        self.include_requests(&mut protected, &live, uses);
        (active, protected.into_values().flatten().collect())
    }

    fn process_files(&self) -> BTreeMap<String, BTreeSet<PathBuf>> {
        self.cells
            .named_files()
            .into_iter()
            .map(|(cell, files)| {
                let files = files.iter().filter(|path| !path.is_empty()).map(|path| Resolved::of(Path::new(path))).collect();
                (cell, files)
            })
            .collect()
    }

    fn include_requests(&self, out: &mut BTreeMap<String, BTreeSet<PathBuf>>, live: &BTreeSet<String>, uses: &[Value]) {
        for (cell, names) in self.cells.requested() {
            out.entry(cell).or_default().extend(self.files_of(&names));
        }
        for entry in uses {
            if let Some(cell) = ModelUses::cell_of(entry).filter(|cell| live.contains(*cell)) {
                out.entry(cell.to_string()).or_default().extend(self.files_of_entry(entry));
            }
        }
    }

    /// Names a different assembly that is using or is promised a file this failed start would replace.
    fn guard_corruption_repair(&self, failed: &str, files: &[PathBuf]) -> Result<MutexGuard<'_, ()>, AppError> {
        let locked = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let paths = self.files_of(&files.iter().map(|path| path.display().to_string()).collect::<Vec<_>>());
        let users = self.in_use_by(&self.uses.entries()).into_iter().map(|(cell, paths)| (cell, paths, "is using"));
        let promised = self.held_paths().into_iter().map(|(cell, paths)| (cell, paths, "holds"));
        if let Some((cell, file, why)) =
            users.chain(promised).filter(|(cell, _, _)| cell != failed).find_map(|(cell, used, why)| {
                let file = paths.iter().find(|path| used.iter().any(|other| path.starts_with(other) || other.starts_with(path)));
                file.map(|file| (cell, file, why))
            })
        {
            return Err(AppError::with_status(
                format!(
                    "the model file looks damaged: {} — assembly {cell} {why} this copy; it was left in place",
                    file.display()
                ),
                409,
            ));
        }
        Ok(locked)
    }

    /// These copies, with the parts that lie here beside each: a start that goes on once these are gone writes over them all.
    fn with_their_parts(&self, paths: &[PathBuf]) -> Vec<PathBuf> {
        let parts = paths.iter().flat_map(|path| self.models.splits.whole_of(&path.to_string_lossy())).map(PathBuf::from);
        parts.filter(|path| path.exists()).collect()
    }

    /// Removes a failed start's own copies only when the library can bring them again and every file can be replaced without touching another assembly. An engine may call a file damaged that
    /// is not, and then the copy here may be the last whole one.
    pub(crate) fn remove_damaged_copies(&self, failed: &str, paths: &[PathBuf]) -> Result<(), AppError> {
        if let Some(other) = paths.iter().find(|path| !self.models.downloaded.has(path)) {
            return Err(AppError::with_status(
                format!(
                    "the model file looks damaged: {} — this scout has no record of downloading this file separately and left it in place. Replace or delete it on this machine",
                    other.display()
                ),
                409,
            ));
        }
        // The library is not asked about a copy that another assembly keeps here whatever it says. Nothing is locked while it is asked, so that is looked at once more after.
        drop(self.guard_corruption_repair(failed, paths)?);
        let copies = self.with_their_parts(paths);
        let pairs = self.models.pairs_of(copies.clone(), ModelFetcher::ASKED_FOR);
        let _guard = self.guard_corruption_repair(failed, paths)?;
        let said = copies.iter().map(|path| (path, pairs.of(&self.models, path)));
        if let Some((last, why)) = said.into_iter().find(|(_, pair)| *pair != Pair::There) {
            return Err(AppError::with_status(
                format!(
                    "the model file looks damaged: {} — {}, and this may be its last copy; it was left in place",
                    last.display(),
                    why.words()
                ),
                409,
            ));
        }
        Log::line("[llama-node] corruption detected in cached file(s), deleting and retrying…");
        for path in paths {
            match fs::remove_file(path) {
                Ok(()) => {
                    self.models.downloaded.forget(path);
                    Log::line(&format!("[llama-node]   deleted: {}", path.display()));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => self.models.downloaded.forget(path),
                Err(error) => Log::line(&format!("[llama-node]   delete failed for {}: {error}", path.display())),
            }
        }
        Ok(())
    }
}
