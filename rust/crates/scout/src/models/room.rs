//! What a shelf gives back: the room a copy needs, and what the cells made from models it no longer keeps. The other half of `CacheKeeper`.

use crate::models::fetcher::ModelFetcher;
use crate::models::files::Resolved;
use crate::models::keeper::CacheKeeper;

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::PoisonError;

struct RecoveryPlan<'a> {
    root: PathBuf,
    until: f64,
    disk: super::Space,
    copies: Vec<super::recovery::Candidate<'a>>,
}

impl RecoveryPlan<'_> {
    fn check(
        &self,
        models: &ModelFetcher,
        book: &mut super::reservations::Reservations,
        pins: &BTreeSet<PathBuf>,
        bytes: u64,
    ) -> Result<(), String> {
        if models.cache_dir() != self.root {
            return Err("model folder changed".into());
        }
        let (due, active) = book.snapshot(models, None)?;
        if !active.is_subset(pins) || (book.busy() && due != bytes) {
            return Err("model reservations changed, check again".into());
        }
        if models.clock.monotonic() >= self.until {
            return Err("model comparison timed out, check again".into());
        }
        if super::Space::same(Some(&self.disk), models.disks.under(&self.root).as_ref()) != Some(true) {
            return Err("model disk changed".into());
        }

        Ok(())
    }
}

impl CacheKeeper {
    /// A clearing's answer with what the cells made added to it: (the files, the bytes). The models it names stay as the clearing named them: what a cell made from a model is not a model's file, and has no name to add.
    pub(super) fn with_made(cleared: &Value, made: (u64, u64)) -> Value {
        // absent-ok: a clearing says the two together.
        let count = |key: &str| cleared.get(key).and_then(Value::as_u64).unwrap_or(0);
        // absent-ok: an answer that names no model freed nothing worth a name.
        let models = cleared.get("models").cloned().unwrap_or_else(|| json!([]));
        json!({"removed": count("removed") + made.0, "freedBytes": count("freedBytes") + made.1, "models": models})
    }

    /// The manual foreign-file guard retains all legacy exclusions: files of starting or running cells and processes, then the shelf's remembered models newest first, as many as fit in its budget (or the last `keep` without one);
    /// the budget weighs only what this shelf downloaded (`own`). The copies the controller asked this shelf to hold for an assembly of an
    /// on-demand group stand among the files in use: no start runs them, and the log may have forgotten them (issue #303).
    pub fn protected(&self) -> BTreeSet<PathBuf> {
        let uses = self.uses.entries();
        let mut out = self.in_use(&uses);
        out.extend(self.held_of_groups());
        let remembered = uses.iter().filter(|entry| self.keeps_entry(entry));
        let Some(budget) = self.budget.value() else {
            for entry in remembered.take(usize::try_from(self.keep.value()).unwrap_or(1)) {
                out.extend(self.files_of_entry(entry));
            }
            return out;
        };
        let mut total = Self::size_of(self.own(&out).iter());
        for entry in remembered {
            let files: BTreeSet<PathBuf> = self.files_of_entry(entry).difference(&out).cloned().collect();
            let size = Self::size_of(self.own(&files).iter());
            if !files.is_empty() && total + size <= budget as u64 {
                out.extend(files);
                total += size;
            }
        }
        out
    }

    /// The operator's Clear, and the cache going off: every copy and everything made from one goes, but for what a cell that is starting or running uses.
    pub fn clear_unheld(&self) -> Value {
        let cleared = self.models.purge(&self.cells.held_files());
        let result = Self::with_made(&cleared, self.models.clear_scratches(&self.cells.live_cells()));
        self.forget_figures();
        result
    }

    /// Connect the shelves in stable lock order. Weak references leave ownership with Cells.
    pub fn pair(cache: &std::sync::Arc<Self>, work: &std::sync::Arc<Self>) {
        use std::sync::Arc;
        for target in [cache, work] {
            let (cache, work, owner) = (Arc::downgrade(cache), Arc::downgrade(work), Arc::downgrade(target));
            target.models.room_comes_from(Arc::new(move |bytes, label, free, protected, until| {
                let cache = cache.upgrade().ok_or("cache unavailable")?;
                let work = work.upgrade().ok_or("work shelf unavailable")?;
                let owner = owner.upgrade().ok_or("model disk unavailable")?;
                owner.admit(bytes, label, free, protected, &[&cache, &work], until)
            }));
        }
    }

    #[cfg(test)]
    pub(super) fn make_room(&self, bytes: u64, label: &str, free: &dyn Fn() -> Option<u64>) -> Result<(), String> {
        self.admit(
            bytes,
            label,
            free,
            &BTreeSet::new(),
            &[self],
            self.models.clock.monotonic() + super::comparison::Comparison::RPC,
        )
    }

    pub(super) fn candidates<'a>(
        shelves: &[&'a Self],
        disk: &super::Space,
        pins: &BTreeSet<PathBuf>,
        required: u128,
        until: f64,
    ) -> Result<Vec<super::recovery::Candidate<'a>>, String> {
        let safe = Self::guarded(shelves, pins);
        let mut seen = BTreeSet::new();
        let mut copies = Vec::new();
        for shelf in shelves {
            if !shelf.models.shelf.can_be_off && !shelf.models.folder_chosen() {
                continue;
            }
            if super::Space::same(Some(disk), shelf.models.disks.under(&shelf.models.cache_dir()).as_ref()) != Some(true) {
                continue;
            }
            let runs = shelf.last_runs(&shelf.uses.entries());
            let paths: BTreeSet<_> = shelf.models.downloaded.paths().into_iter().collect();
            for path in &paths {
                if !path.ancestors().skip(1).any(|parent| paths.contains(parent))
                    && seen.insert(Resolved::of(path))
                    && let Some(copy) = super::recovery::Candidate::inspect(shelf, path.clone(), disk, &safe, &runs)
                {
                    copies.push(copy);
                }
            }
        }
        copies.sort_by_key(|copy| (copy.last, copy.path.clone()));
        let mut proven = Vec::new();
        let mut bytes = 0u128;
        for mut copy in copies {
            if bytes >= required {
                break;
            }
            if copy.shelf.models.clock.monotonic() >= until {
                return Err("model comparison in progress, check again".into());
            }
            if copy.still_safe(disk, &Self::pins(shelves, pins)) && copy.prove(until)? {
                bytes += u128::from(copy.bytes);
                proven.push(copy);
            }
        }
        let current = Self::guarded(shelves, pins);
        proven.retain(|copy| copy.still_safe(disk, &current));
        Ok(proven)
    }

    fn pins(shelves: &[&Self], pins: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
        let mut safe = pins.clone();
        for shelf in shelves {
            safe.extend(shelf.in_use(&shelf.uses.entries()));
            safe.extend(shelf.held_of_groups());
        }
        safe
    }

    fn guarded(shelves: &[&Self], pins: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
        let mut safe = Self::pins(shelves, pins);
        for shelf in shelves {
            safe.extend(shelf.unfinished());
        }
        safe
    }

    pub(super) fn admit(
        &self,
        bytes: u64,
        label: &str,
        free: &dyn Fn() -> Option<u64>,
        pins: &BTreeSet<PathBuf>,
        shelves: &[&Self],
        until: f64,
    ) -> Result<(), String> {
        let measure = || free().ok_or_else(|| "model disk free space unknown".to_string());
        let available = measure()?;
        let missing = ModelFetcher::missing(bytes, available);
        if missing == 0 {
            return Ok(());
        }
        let root = self.models.cache_dir();
        let disk = self.models.disks.under(&root).ok_or("model disk unknown")?;
        let copies = Self::candidates(shelves, &disk, pins, missing, until)?;
        self.reclaim(bytes, label, free, pins, shelves, RecoveryPlan { root, until, disk, copies })
    }

    fn reclaim(
        &self,
        bytes: u64,
        label: &str,
        free: &dyn Fn() -> Option<u64>,
        pins: &BTreeSet<PathBuf>,
        shelves: &[&Self],
        mut plan: RecoveryPlan<'_>,
    ) -> Result<(), String> {
        let disk = &plan.disk;
        let copies = std::mem::take(&mut plan.copies);
        let protected = || Self::pins(shelves, pins);
        let measure = || free().ok_or_else(|| "model disk free space unknown".to_string());
        let mut possible: u128 = copies.iter().map(|copy| u128::from(copy.bytes)).sum();
        let mut left = copies.into_iter();
        while let Some(copy) = left.next() {
            let available = measure()?;
            let missing = ModelFetcher::missing(bytes, available);
            if missing == 0 {
                return Ok(());
            }
            if possible < missing {
                break;
            }
            // No network I/O with a reservation or a shelf locked. A concurrent request
            // can claim a file while the controller is answering, so recheck under lock.
            possible -= u128::from(copy.bytes);
            if !copy.available(plan.until)? {
                continue;
            }
            let mut book = self.models.book.lock().unwrap_or_else(PoisonError::into_inner);
            let _guards: Vec<_> = shelves.iter().map(|s| s.busy.lock().unwrap_or_else(PoisonError::into_inner)).collect();
            plan.check(&self.models, &mut book, pins, bytes)?;
            if copy.remove(disk, &protected, || {
                let safe = protected();
                let rest: u128 = left
                    .as_slice()
                    .iter()
                    .filter(|other| other.still_safe(disk, &safe))
                    .map(|other| u128::from(other.bytes))
                    .sum();
                let now = measure()?;
                let need = ModelFetcher::missing(bytes, now);
                let capacity = rest + u128::from(copy.bytes);
                if capacity < need {
                    return Err(self.models.no_room_words(label, bytes, now, need - capacity));
                }
                Ok(need > 0)
            })? {
                self.forget_figures();
            }
        }
        let available = measure()?;
        let missing = ModelFetcher::missing(bytes, available);
        if missing == 0 {
            return Ok(());
        }
        Err(self.models.no_room_words(label, bytes, available, missing.saturating_sub(possible)))
    }
}
