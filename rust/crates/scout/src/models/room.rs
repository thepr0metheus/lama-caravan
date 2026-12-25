//! What a shelf gives back: the room a copy needs, and what the cells made from models it no longer keeps. The other half of `CacheKeeper`.

use crate::log::Log;
use crate::models::fetcher::ModelFetcher;
use crate::models::files::Resolved;
use crate::models::keeper::CacheKeeper;
use crate::models::leaving::Leaving;
use crate::models::library_folder::Stands;
use crate::models::member::Goes;
use crate::models::parts::Model;
use crate::models::recovery::Candidate;
use crate::models::reservations::{NoRoom, RoomAsked};
use crate::models::wanted::Patience;

use rules::KeptCopies;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError};

/// Where room is being made: the folder and the disk it was planned for.
struct RecoveryPlan<'a> {
    root: PathBuf,
    disk: super::Space,
    models: Vec<Model<'a>>,
    /// The bytes of the copies that stay only until the library answers.
    open: u128,
    /// The files whose copies were to go and stay after all: a part of a model among them keeps the rest of it.
    staying: BTreeSet<PathBuf>,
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
        // absent-ok: an answer that names no model freed nothing worth a name, and left nothing that is.
        let named = |key: &str| cleared.get(key).cloned().unwrap_or_else(|| json!([]));
        json!({
            "removed": count("removed") + made.0,
            "freedBytes": count("freedBytes") + made.1,
            "models": named("models"),
            KeptCopies::FIELD: named(KeptCopies::FIELD),
        })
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

    /// The operator's Clear, and the cache going off: every copy the library can bring again and everything made from one goes, but for what a cell that is
    /// starting or running uses. The answer names the models that stay because it cannot.
    pub fn clear_unheld(&self) -> Value {
        // Asked before the lock: nobody else waits while the library thinks.
        let cleared = self.models.purging(&self.cells.held_files()).one_by_one(self);
        let _one_at_a_time = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let result = Self::with_made(&cleared, self.models.clear_scratches(&self.cells.live_cells()));
        self.forget_figures();
        result
    }

    /// Lets go of `files`, the models of an assembly that keeps no copies, once it is stopped. The library is asked about them first, and a stop does not wait for
    /// its word: they go on a thread of their own. Where that never comes to its end — the scout is restarted — they stay on the record like any other copy, and go
    /// when room is needed.
    pub fn release(self: &Arc<Self>, files: Vec<String>) {
        let keeper = Arc::clone(self);
        let begun = std::thread::Builder::new().name("release".to_string()).spawn(move || keeper.released(&files));
        if let Err(error) = begun {
            Log::line(&format!("[llama-node] a stopped cell's models stay: nothing could ask the library about them ({error})"));
        }
    }

    /// What `release` does: of these files, those go that the library can bring again and nobody wants. An assembly that began to start meanwhile may have found its
    /// model here, so who wants what is looked at again with the reservations locked, as before every copy that goes for room.
    pub(super) fn released(&self, files: &[String]) -> Value {
        let released = self.models.releasing(files).one_by_one(self);
        self.forget_figures();
        released
    }

    /// Connect the shelves in stable lock order. Weak references leave ownership with Cells.
    pub fn pair(cache: &Arc<Self>, work: &Arc<Self>) {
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

    /// The models of these shelves on one disk, but for the `spared` copies, each copy asked about once: what the library has for it now.
    pub(super) fn looked_at<'a>(
        &self,
        shelves: &[&'a Self],
        disk: &super::Space,
        spared: &BTreeSet<PathBuf>,
        patience: &Patience<'_>,
    ) -> Result<Vec<Model<'a>>, String> {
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
        for shelf in shelves {
            shelf.spares_a_library(&mut copies, patience);
        }
        Ok(Model::sorted(copies))
    }

    /// Takes out of `copies` those of this shelf when its folder is a library's or lies in one: they are the library's own files, whatever the record says. Where nobody can tell, they stay until somebody can.
    fn spares_a_library(&self, copies: &mut Vec<Candidate<'_>>, patience: &Patience<'_>) {
        let is_ours = |copy: &Candidate<'_>| std::ptr::eq(copy.shelf, self);
        let models = &self.models;
        // What never came whole is nobody's model, and is no reason to ask.
        if !copies.iter().any(|copy| is_ours(copy) && copy.goes().is_some_and(|why| why != Goes::Halfway)) {
            return;
        }
        match models.stands(&models.cache_dir(), &|| patience.lasts(models.clock.as_ref()).is_ok()) {
            Stands::Apart | Stands::HoldsLibrary => {}
            Stands::InLibrary => copies.retain(|copy| !is_ours(copy) || copy.goes() == Some(Goes::Halfway)),
            Stands::Unsaid => copies.iter_mut().filter(|copy| is_ours(copy)).for_each(Candidate::unsay),
        }
    }

    /// The bytes of those of `models` that may go: no more room than that is made, whatever their reading says.
    pub(super) fn most(models: &[Model<'_>], shelves: &[&Self], disk: &super::Space, pins: &BTreeSet<PathBuf>) -> u128 {
        let safe = Self::pins(shelves, pins);
        models.iter().filter(|model| model.goes().is_some() && model.still_safe(disk, &safe)).map(Model::bytes).sum()
    }

    /// The bytes that stay only until the library answers.
    fn open(models: &[Model<'_>], shelves: &[&Self], disk: &super::Space, pins: &BTreeSet<PathBuf>) -> u128 {
        let safe = Self::pins(shelves, pins);
        models.iter().map(|model| model.open(disk, &safe)).sum()
    }

    /// The refusal of a copy of `bytes` that lacks `missing` with every copy gone that may go, while the library has yet to answer about `open` bytes
    /// more. Where not even those would make the room, they are counted as gone too: there is no answer to wait for.
    fn refused(&self, label: &str, bytes: u64, free: u64, missing: u128, open: u128) -> NoRoom {
        let without = missing.saturating_sub(open);
        let refused = self.models.no_room(label, bytes, free, if without == 0 { missing } else { without });
        NoRoom { open: without == 0, ..refused }
    }

    /// Those of `models` that go for `required` bytes, in the order they go, and those that stay. Each copy that goes is read to its end first, and
    /// so is the rest of its model; what one turns out to be may change which of them go. With nobody to wait for that, they go as they are.
    pub(super) fn going<'a>(
        mut models: Vec<Model<'a>>,
        shelves: &[&Self],
        disk: &super::Space,
        pins: &BTreeSet<PathBuf>,
        required: u128,
        read_by: Option<&Patience<'_>>,
    ) -> Result<(Vec<Model<'a>>, Vec<Model<'a>>), String> {
        loop {
            let mut bytes = 0u128;
            let (mut going, mut staying): (Vec<_>, Vec<_>) = models.into_iter().partition(|model| {
                let goes = bytes < required && model.goes().is_some() && model.still_safe(disk, &Self::pins(shelves, pins));
                if goes {
                    bytes += model.bytes();
                }
                goes
            });
            if !read_by.map_or(Ok(false), |patience| Model::read_on(&mut going, &mut staying, patience))? {
                return Ok((going, staying));
            }
            models = Model::sorted(going.into_iter().chain(staying).flat_map(Model::into_parts).collect());
        }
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
        let turn = self.models.turn(asked.patience)?;
        shelves.iter().for_each(|shelf| shelf.models.back_in_place(|_| true));
        let Some(short) = self.models.shortage(asked, free)? else { return Ok(()) };
        let root = self.models.cache_dir();
        let disk = self.models.disks.under(&root).ok_or("model disk unknown")?;
        let models = self.looked_at(shelves, &disk, &Self::pins(shelves, &short.pins), asked.patience)?;
        // Counted before the room is measured anew: a copy that goes for somebody else meanwhile leaves its room.
        let most = Self::most(&models, shelves, &disk, &short.pins);
        let open = Self::open(&models, shelves, &disk, &short.pins);
        let Some(short) = self.models.shortage(asked, free)? else { return Ok(()) };
        if most < short.missing {
            // Not even all of them make the room: nobody waits for their reading to hear it.
            models.iter().flat_map(Model::parts).for_each(Candidate::write_down);
            return Err(self.refused(asked.label, short.bytes, short.free, short.missing - most, open));
        }
        // They are read to their end for minutes: nobody waits for that.
        drop(turn);
        let (models, staying) = Self::going(models, shelves, &disk, &short.pins, short.missing, Some(asked.patience))?;
        models.iter().chain(&staying).flat_map(Model::parts).for_each(Candidate::write_down);
        let open = Self::open(&staying, shelves, &disk, &short.pins);
        let _turn = self.models.turn(asked.patience)?;
        self.reclaim(asked, free, shelves, RecoveryPlan { root, disk, models, open, staying: BTreeSet::new() })
    }

    fn reclaim(
        &self,
        asked: &RoomAsked<'_>,
        free: &dyn Fn() -> Option<u64>,
        shelves: &[&Self],
        mut plan: RecoveryPlan<'_>,
    ) -> Result<(), NoRoom> {
        let mut left = std::mem::take(&mut plan.models).into_iter();
        let mut possible: u128 = left.as_slice().iter().map(Model::bytes).sum();
        while let Some(model) = left.next() {
            let Some(short) = self.models.shortage(asked, free)? else { return Ok(()) };
            if possible < short.missing {
                break;
            }
            let weight = model.bytes();
            let leaving = self.locked(asked, shelves, &plan, |_, protected| Ok(Leaving::of(model, &plan.disk, protected)))?;
            let Some(mut leaving) = leaving else {
                possible -= weight;
                continue;
            };
            // No network I/O with a reservation or a shelf locked. A concurrent request
            // can claim a file while the controller is answering, so recheck under lock.
            if !leaving.ask_again(asked.patience)? {
                // The library fell silent: nothing more goes by its word.
                plan.open += possible;
                possible = 0;
                break;
            }
            possible -= weight;
            if !leaving.goes() {
                if leaving.is_open() {
                    plan.open += weight;
                }
                plan.staying.extend(leaving.files());
                continue;
            }
            self.locked(asked, shelves, &plan, |bytes, protected| {
                leaving.remove(&plan.disk, protected, |of_it| {
                    let safe = protected();
                    let others = left.as_slice().iter().filter(|other| other.still_safe(&plan.disk, &safe));
                    let rest: u128 = others.map(Model::bytes).sum();
                    let now = free().ok_or("model disk free space unknown")?;
                    let need = ModelFetcher::missing(bytes, now);
                    let capacity = rest + of_it;
                    if capacity < need {
                        return Err(self.refused(asked.label, bytes, now, need - capacity, plan.open));
                    }
                    Ok(need > 0)
                })
            })?;
            self.forget_figures();
        }
        let Some(short) = self.models.shortage(asked, free)? else { return Ok(()) };
        let missing = short.missing.saturating_sub(possible);
        Err(self.refused(asked.label, short.bytes, short.free, missing, plan.open))
    }

    /// Does `act` with the reservations and every shelf locked: it hears the bytes `asked` needs now, and what may not go.
    fn locked<T>(
        &self,
        asked: &RoomAsked<'_>,
        shelves: &[&Self],
        plan: &RecoveryPlan<'_>,
        act: impl FnOnce(u64, &dyn Fn() -> BTreeSet<PathBuf>) -> Result<T, NoRoom>,
    ) -> Result<T, NoRoom> {
        let mut book = self.models.book.lock().unwrap_or_else(PoisonError::into_inner);
        let _guards: Vec<_> = shelves.iter().map(|s| s.busy.lock().unwrap_or_else(PoisonError::into_inner)).collect();
        plan.check(&self.models, asked.patience)?;
        let (bytes, mut pins) = book.need(&self.models, asked)?;
        pins.extend(plan.staying.iter().cloned());
        act(bytes, &|| Self::pins(shelves, &pins))
    }
}
