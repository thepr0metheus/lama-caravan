//! What a shelf gives back: the room a copy needs, and what the cells made from models it no longer keeps. The other half of `CacheKeeper`.

use crate::models::fetcher::ModelFetcher;
use crate::models::files::Resolved;
use crate::models::keeper::CacheKeeper;
use crate::models::recovery::Candidate;
use crate::models::reservations::{NoRoom, RoomAsked};
use crate::models::wanted::Patience;

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::PoisonError;

/// Where room is being made: the folder and the disk it was planned for.
struct RecoveryPlan<'a> {
    root: PathBuf,
    disk: super::Space,
    copies: Vec<Candidate<'a>>,
    /// The bytes of the copies that stay only until the library answers.
    open: u128,
}

impl RecoveryPlan<'_> {
    fn check(&self, models: &ModelFetcher, patience: &Patience<'_>) -> Result<(), String> {
        if models.cache_dir() != self.root {
            return Err("model folder changed".into());
        }
        if patience.is_over(models.clock.as_ref()) {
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
            target.models.room_comes_from(Arc::new(move |asked, free| {
                let cache = cache.upgrade().ok_or("cache unavailable")?;
                let work = work.upgrade().ok_or("work shelf unavailable")?;
                let owner = owner.upgrade().ok_or("model disk unavailable")?;
                owner.admit(asked, free, &[&cache, &work])
            }));
        }
    }

    #[cfg(test)]
    pub(super) fn make_room(&self, bytes: u64, label: &str, free: &dyn Fn() -> Option<u64>) -> Result<(), String> {
        let patience = Patience { until: self.models.clock.monotonic() + super::comparison::Comparison::RPC, go_on: &|| true };
        let file = self.models.cache_dir().join(label);
        self.admit(
            &RoomAsked { label, what: super::reservations::RoomFor::File(&file, bytes), patience: &patience },
            free,
            &[self],
        )
        .map_err(|no| no.refusal.message)
    }

    /// The copies of these shelves on one disk, but for the `spared`, each asked about once: what the library has for it now.
    pub(super) fn looked_at<'a>(
        &self,
        shelves: &[&'a Self],
        disk: &super::Space,
        spared: &BTreeSet<PathBuf>,
        patience: &Patience<'_>,
    ) -> Result<Vec<Candidate<'a>>, String> {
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
                    && let Some(copy) = Candidate::inspect(shelf, path.clone(), disk, spared, &runs)
                {
                    copies.push(copy);
                }
            }
        }
        let mut answers = true;
        for copy in &mut copies {
            answers = copy.look(patience)?;
            if !answers {
                break;
            }
        }
        if !answers {
            // Nobody waits for the answer any more, or the library fell silent: what it said before that cannot be asked again, and holds no more.
            patience.lasts(self.models.clock.as_ref())?;
            copies.iter_mut().for_each(Candidate::unsay);
        }
        Ok(copies)
    }

    /// The bytes of those of `copies` that may go: no more room than that is made, whatever their reading says.
    pub(super) fn most(copies: &[Candidate<'_>], shelves: &[&Self], disk: &super::Space, pins: &BTreeSet<PathBuf>) -> u128 {
        Self::bytes_of(copies, shelves, disk, pins, |copy| copy.goes().is_some())
    }

    /// The bytes of those of `copies` that stay only until the library answers.
    fn open(copies: &[Candidate<'_>], shelves: &[&Self], disk: &super::Space, pins: &BTreeSet<PathBuf>) -> u128 {
        Self::bytes_of(copies, shelves, disk, pins, Candidate::is_open)
    }

    /// The bytes of those of `copies` that are `such`, and that nobody needs.
    fn bytes_of<'a>(
        copies: &[Candidate<'a>],
        shelves: &[&Self],
        disk: &super::Space,
        pins: &BTreeSet<PathBuf>,
        such: impl Fn(&Candidate<'a>) -> bool,
    ) -> u128 {
        let safe = Self::pins(shelves, pins);
        copies.iter().filter(|copy| such(copy) && copy.still_safe(disk, &safe)).map(|copy| u128::from(copy.bytes)).sum()
    }

    /// The refusal of a copy of `bytes` that lacks `missing` with every copy gone that may go, while the library has yet to answer about `open` bytes
    /// more. Where not even those would make the room, they are counted as gone too: there is no answer to wait for.
    fn refused(&self, label: &str, bytes: u64, free: u64, missing: u128, open: u128) -> NoRoom {
        let without = missing.saturating_sub(open);
        let refused = self.models.no_room(label, bytes, free, if without == 0 { missing } else { without });
        NoRoom { open: without == 0, ..refused }
    }

    /// Those of `copies` that go for `required` bytes, in the order they go, and those that stay: first goes what never came whole, then what the
    /// library replaced or lost, and then the longest not run. Each is read to its end before it counts; with nobody to wait for that, as it is.
    pub(super) fn going<'a>(
        mut copies: Vec<Candidate<'a>>,
        shelves: &[&Self],
        disk: &super::Space,
        pins: &BTreeSet<PathBuf>,
        required: u128,
        read_by: Option<&Patience<'_>>,
    ) -> Result<(Vec<Candidate<'a>>, Vec<Candidate<'a>>), String> {
        let order = |copy: &Candidate<'_>| (copy.goes(), copy.last, copy.path.clone());
        copies.sort_by_key(order);
        let (mut going, mut staying) = (Vec::new(), Vec::new());
        let mut bytes = 0u128;
        for mut copy in copies {
            if bytes < required && copy.goes().is_some() && copy.still_safe(disk, &Self::pins(shelves, pins)) {
                if let Some(patience) = read_by {
                    copy.prove(patience)?;
                }
                if copy.goes().is_some() {
                    bytes += u128::from(copy.bytes);
                    going.push(copy);
                    continue;
                }
            }
            staying.push(copy);
        }
        let current = Self::pins(shelves, pins);
        let (mut going, taken_up): (Vec<_>, Vec<_>) = going.into_iter().partition(|copy| copy.still_safe(disk, &current));
        staying.extend(taken_up);
        // One that turned out another file goes with those the library replaced.
        going.sort_by_key(order);
        Ok((going, staying))
    }

    /// The files no copy may go of: these, those of the cells and of the groups, and what is still coming of each.
    pub(super) fn pins(shelves: &[&Self], pins: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
        let mut safe = pins.clone();
        for shelf in shelves {
            safe.extend(shelf.in_use(&shelf.uses.entries()));
            safe.extend(shelf.held_paths().into_iter().flat_map(|(_, files)| files));
        }
        Self::with_halfway(safe)
    }

    pub(super) fn admit(&self, asked: &RoomAsked<'_>, free: &dyn Fn() -> Option<u64>, shelves: &[&Self]) -> Result<(), NoRoom> {
        if self.models.shortage(asked, free)?.is_none() {
            return Ok(());
        }
        self.models.after_the_stopped(asked.patience)?;
        let Some(short) = self.models.shortage(asked, free)? else { return Ok(()) };
        let root = self.models.cache_dir();
        let disk = self.models.disks.under(&root).ok_or("model disk unknown")?;
        let copies = self.looked_at(shelves, &disk, &Self::pins(shelves, &short.pins), asked.patience)?;
        // Counted before the room is measured anew: a copy that goes for somebody else meanwhile leaves its room.
        let most = Self::most(&copies, shelves, &disk, &short.pins);
        let open = Self::open(&copies, shelves, &disk, &short.pins);
        let Some(short) = self.models.shortage(asked, free)? else { return Ok(()) };
        if most < short.missing {
            // Not even all of them make the room: nobody waits for their reading to hear it.
            copies.iter().for_each(Candidate::write_down);
            return Err(self.refused(asked.label, short.bytes, short.free, short.missing - most, open));
        }
        let (copies, staying) = Self::going(copies, shelves, &disk, &short.pins, short.missing, Some(asked.patience))?;
        copies.iter().chain(&staying).for_each(Candidate::write_down);
        let open = Self::open(&staying, shelves, &disk, &short.pins);
        self.reclaim(asked, free, shelves, RecoveryPlan { root, disk, copies, open })
    }

    fn reclaim(
        &self,
        asked: &RoomAsked<'_>,
        free: &dyn Fn() -> Option<u64>,
        shelves: &[&Self],
        mut plan: RecoveryPlan<'_>,
    ) -> Result<(), NoRoom> {
        let copies = std::mem::take(&mut plan.copies);
        let mut possible: u128 = copies.iter().map(|copy| u128::from(copy.bytes)).sum();
        let mut left = copies.into_iter();
        while let Some(mut copy) = left.next() {
            let Some(short) = self.models.shortage(asked, free)? else { return Ok(()) };
            if possible < short.missing {
                break;
            }
            // No network I/O with a reservation or a shelf locked. A concurrent request
            // can claim a file while the controller is answering, so recheck under lock.
            if !copy.ask_again(asked.patience)? {
                // The library fell silent: nothing more goes by its word.
                plan.open += possible;
                possible = 0;
                break;
            }
            possible -= u128::from(copy.bytes);
            if copy.goes().is_none() {
                if copy.is_open() {
                    plan.open += u128::from(copy.bytes);
                }
                continue;
            }
            let mut book = self.models.book.lock().unwrap_or_else(PoisonError::into_inner);
            let _guards: Vec<_> = shelves.iter().map(|s| s.busy.lock().unwrap_or_else(PoisonError::into_inner)).collect();
            plan.check(&self.models, asked.patience)?;
            let (bytes, pins) = book.need(&self.models, asked)?;
            let protected = || Self::pins(shelves, &pins);
            if copy.remove(&plan.disk, &protected, || {
                let safe = protected();
                let rest: u128 = left
                    .as_slice()
                    .iter()
                    .filter(|other| other.still_safe(&plan.disk, &safe))
                    .map(|other| u128::from(other.bytes))
                    .sum();
                let now = free().ok_or("model disk free space unknown")?;
                let need = ModelFetcher::missing(bytes, now);
                let capacity = rest + u128::from(copy.bytes);
                if capacity < need {
                    return Err(self.refused(asked.label, bytes, now, need - capacity, plan.open));
                }
                Ok(need > 0)
            })? {
                self.forget_figures();
            }
        }
        let Some(short) = self.models.shortage(asked, free)? else { return Ok(()) };
        let missing = short.missing.saturating_sub(possible);
        Err(self.refused(asked.label, short.bytes, short.free, missing, plan.open))
    }
}
