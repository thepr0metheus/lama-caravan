//! A plan lives from admission until its last reader leaves. Both shelves share the admission lock,
//! never the transfer lock: another assembly may join the same download while bytes are moving.
use super::comparison::Comparison;
use super::fetcher::RoomMaker;
use super::wanted::{Patience, Wanted};
use super::{ModelFetcher, Resolved, Space};
use crate::errors::AppError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

#[derive(Default)]
pub(super) struct Reservations {
    plans: Vec<Weak<Plan>>,
}

/// What a start, a group's copies or a copy of a folder needs of a shelf. One whose maker was stopped promises no room and pins no file any
/// more, though the file it was at may still be coming, for somebody else (issue #763).
pub(super) struct Plan {
    wanted: Wanted,
    root: PathBuf,
    disk: Option<Space>,
    protected: BTreeSet<PathBuf>,
    due: Mutex<BTreeMap<PathBuf, u64>>,
}

impl Reservations {
    /// Every plan whose maker is still at work, the stopped ones among them.
    fn at_work(&mut self) -> Vec<Arc<Plan>> {
        self.plans.retain(|plan| plan.strong_count() != 0);
        self.plans.iter().filter_map(Weak::upgrade).collect()
    }

    /// The plans of those who still want their files.
    fn active(&mut self) -> Vec<Arc<Plan>> {
        self.at_work().into_iter().filter(|plan| plan.wanted.still()).collect()
    }

    pub(super) fn busy(&mut self) -> bool {
        !self.at_work().is_empty()
    }

    /// Whether somebody who was stopped is still at work: an unfinished file of theirs goes in a moment.
    fn has_stopped(&mut self) -> bool {
        self.at_work().iter().any(|plan| !plan.wanted.still())
    }

    /// What `asked` needs of the disk under `models` now, with those made before it: those made after it wait for it. And the files none of
    /// whose copies may go for it: every plan's.
    pub(super) fn need(&mut self, models: &ModelFetcher, asked: &RoomAsked<'_>) -> Result<(u64, BTreeSet<PathBuf>), String> {
        let root = models.cache_dir();
        let disk = models.disks.under(&root);
        let plans = self.active();
        let mut protected: BTreeSet<PathBuf> = plans.iter().flat_map(|plan| plan.protected.iter().cloned()).collect();
        let mut due = BTreeMap::<PathBuf, u64>::new();
        // A write of no plan comes after every one.
        let before = plans.iter().position(|plan| asked.what.is_of(plan)).map_or(plans.len(), |own| own + 1);
        for plan in plans.iter().take(before) {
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
        if let RoomFor::File(path, coming) = asked.what {
            due.insert(path.to_path_buf(), coming);
            protected.insert(Resolved::of(path));
        }
        let need = due.values().try_fold(0u64, |sum, n| sum.checked_add(*n)).ok_or("model sizes overflow")?;
        Ok((need, protected))
    }
}

/// Who asks for room. What they need is read again at each decision: while one waits, others are stopped, finish and come (issue #763).
pub struct RoomAsked<'a> {
    /// What a refusal calls it.
    pub(super) label: &'a str,
    pub(super) what: RoomFor<'a>,
    /// How long they wait.
    pub(super) patience: &'a Patience<'a>,
}

/// What room is asked for.
#[derive(Clone, Copy)]
pub(super) enum RoomFor<'a> {
    /// All that a plan writes, before its first byte.
    Plan(&'a Arc<Plan>),
    /// One file about to be written, and its bytes: the next of its start's plan.
    File(&'a Path, u64),
}

impl RoomFor<'_> {
    /// Whether it is part of `plan`.
    fn is_of(self, plan: &Arc<Plan>) -> bool {
        match self {
            Self::Plan(own) => Arc::ptr_eq(own, plan),
            Self::File(path, _) => plan.due.lock().unwrap_or_else(PoisonError::into_inner).contains_key(path),
        }
    }
}

/// The room somebody lacks at one moment.
pub(super) struct Shortage {
    /// What they need, with those before them.
    pub(super) bytes: u64,
    /// The files none of whose copies may go for it.
    pub(super) pins: BTreeSet<PathBuf>,
    pub(super) free: u64,
    pub(super) missing: u128,
}

impl ModelFetcher {
    pub(super) fn reserve(
        &self,
        files: &[String],
        writes: &BTreeMap<String, u64>,
        label: &str,
        wanted: &Wanted,
    ) -> Result<Arc<Plan>, AppError> {
        self.reserve_until(files, writes, label, wanted, self.clock.monotonic() + Comparison::START)
    }

    pub(super) fn reserve_until(
        &self,
        files: &[String],
        writes: &BTreeMap<String, u64>,
        label: &str,
        wanted: &Wanted,
        until: f64,
    ) -> Result<Arc<Plan>, AppError> {
        let mut book = self.book.lock().unwrap_or_else(PoisonError::into_inner);
        self.relocation.refuse_while_moving()?;
        let root = self.cache_dir();
        let mut due = BTreeMap::new();
        for (raw, size) in writes {
            let path = root.join(raw);
            self.same_target(&path).map_err(|words| AppError::with_status(words, 409))?;
            self.clear_leftovers(&path);
            // Whoever waits for a copy under way takes it when it is whole, and needs room for its rest.
            due.insert(path, size.saturating_sub(self.being_written(raw)));
        }
        let protected =
            files.iter().flat_map(|name| self.splits.parts(name)).map(|name| Resolved::of(&root.join(name))).collect();
        let wants = wanted.clone();
        let plan = Arc::new(Plan { wanted: wants, disk: self.disks.under(&root), root, protected, due: Mutex::new(due) });
        book.plans.push(Arc::downgrade(&plan));
        drop(book);
        if !writes.is_empty() {
            let patience = Patience { until, go_on: wanted.go_on() };
            self.room_for(&RoomAsked { label, what: RoomFor::Plan(&plan), patience: &patience })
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

    /// The room for a file about to be written, for as long as its writer waits for it.
    pub(super) fn before_write(&self, path: &Path, coming: u64, label: &str, go_on: &dyn Fn() -> bool) -> Result<(), String> {
        self.same_target(path)?;
        self.remaining(path, coming);
        let patience = Patience { until: self.clock.monotonic() + Comparison::START, go_on };
        self.room_for(&RoomAsked { label, what: RoomFor::File(path, coming), patience: &patience })
    }

    /// Whether a start that stands, or an on-demand group's copies on their way, names the file or the folder `path`.
    pub(super) fn needed(&self, path: &Path) -> bool {
        let mut book = self.book.lock().unwrap_or_else(PoisonError::into_inner);
        book.active().iter().any(|plan| plan.protected.contains(path))
    }

    /// A stopped start's unfinished file goes in a moment (`Grace`): its room is waited for, so that no whole copy goes in its place.
    pub(super) fn after_the_stopped(&self, patience: &Patience<'_>) -> Result<(), String> {
        const MOST: f64 = 5.0;
        let until = self.clock.monotonic() + MOST;
        while self.book.lock().unwrap_or_else(PoisonError::into_inner).has_stopped() && self.clock.monotonic() < until {
            patience.lasts(self.clock.as_ref())?;
            std::thread::sleep(Wanted::LOOK);
        }
        Ok(())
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

impl ModelFetcher {
    /// What the machine still needs to write once a copy is in: its logs, a cell's own files. Bytes.
    pub(super) const LEFT_FREE: u64 = 20 << 30;
    const GIB: f64 = (1u64 << 30) as f64;

    /// Who makes room when a copy would not fit: told once, for the keeper stands after the fetcher it keeps.
    pub fn room_comes_from(&self, maker: RoomMaker) {
        // A second maker has nothing to add: the first stays.
        drop(self.room_maker.set(maker));
    }

    /// What this shelf's disk has free, as the shelf's disks say it (`ShelfParts::disks`); `None` when it does not say.
    pub(super) fn disk_free(&self) -> Option<u64> {
        self.disks.under(&self.cache_dir()).map(|space| space.free)
    }

    /// Admission for a new write.
    pub(crate) fn room_for(&self, asked: &RoomAsked<'_>) -> Result<(), String> {
        // The keeper is handed this shelf's reading of its disk, so that the keeper's own test hands it a figure instead.
        let free = || self.disk_free();
        if let Some(make) = self.room_maker.get() {
            return make(asked, &free);
        }
        // No keeper stands yet: the disk alone answers.
        match self.shortage(asked, &free)? {
            None => Ok(()),
            Some(short) => Err(self.no_room_words(asked.label, short.bytes, short.free, short.missing)),
        }
    }

    /// The room `asked` lacks now; `None` when there is enough. A cache hit requires no free-space reading.
    pub(super) fn shortage(&self, asked: &RoomAsked<'_>, free: &dyn Fn() -> Option<u64>) -> Result<Option<Shortage>, String> {
        let mut book = self.book.lock().unwrap_or_else(PoisonError::into_inner);
        let (bytes, pins) = book.need(self, asked)?;
        drop(book);
        if bytes == 0 {
            return Ok(None);
        }
        let free = free().ok_or("model disk free space unknown")?;
        let missing = Self::missing(bytes, free);
        Ok((missing > 0).then_some(Shortage { bytes, pins, free, missing }))
    }

    pub(super) fn missing(bytes: u64, free: u64) -> u128 {
        (u128::from(bytes) + u128::from(Self::LEFT_FREE)).saturating_sub(u128::from(free))
    }

    pub(super) fn no_room_words(&self, label: &str, total: u64, free: u64, missing: u128) -> String {
        format!(
            "no room for {label}: it takes {:.1} GiB and {} has {:.1} GiB free, reserve {} GiB, missing {missing} bytes ({:.1} GiB). Nothing was copied. {}",
            total as f64 / Self::GIB,
            self.cache_dir().display(),
            free as f64 / Self::GIB,
            Self::LEFT_FREE >> 30,
            missing as f64 / Self::GIB,
            self.shelf.when_full
        )
    }
}
