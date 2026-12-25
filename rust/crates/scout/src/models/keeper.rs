//! Model locations, legacy settings and usage. Admission alone can evict recoverable copies.
use crate::errors::AppError;
use crate::log::Log;

use crate::models::cache_off::LibraryFinder;
use crate::models::fetcher::ModelFetcher;
use crate::models::files::{Resolved, SplitGguf, Walk};
use crate::models::held::HeldCopies;
use crate::models::library_look::{LibraryLook, LibraryPlace};
use crate::models::search::Arrivals;
use crate::models::space::Space;
use crate::models::uses::{CacheBudget, CacheKeep, ModelUses};
use crate::state::ScoutState;
use os::clock::Clock;
use rules::{Coerce, KeptCopies};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

/// What the keeper asks of the cells, at the moment it deletes.
pub trait CellsInUse: Send + Sync {
    /// Names of files that live cells requested, even for starts no longer in the short log.
    fn requested(&self) -> Vec<(String, Vec<String>)> {
        Vec::new()
    }
    /// Absolute files named by processes.
    fn named_files(&self) -> Vec<(String, Vec<String>)>;
    /// The model files the running cells hold.
    fn held_files(&self) -> Vec<String> {
        self.named_files().into_iter().flat_map(|(_, files)| files).collect()
    }
    /// The cells that are starting or running, by their names.
    fn live_cells(&self) -> BTreeSet<String>;
    /// The cells whose start is still bringing its files.
    fn loading_cells(&self) -> BTreeSet<String>;
    /// How a refusal names these cells to the operator, one word each.
    fn called(&self, cells: &BTreeSet<String>) -> Vec<String>;
}

/// Figures measured: when, after how many moves of a folder, and what they are.
#[derive(Clone)]
struct Measured {
    at: f64,
    moves: u64,
    figures: Map<String, Value>,
}

/// The cache's keeper.
pub struct CacheKeeper {
    /// The setting of how many.
    pub keep: CacheKeep,
    /// The setting of how much.
    pub budget: CacheBudget,
    /// What was started.
    pub uses: ModelUses,
    pub(super) models: Arc<ModelFetcher>,
    pub(super) cells: Arc<dyn CellsInUse>,
    splits: Arc<SplitGguf>,
    clock: Arc<dyn Clock>,
    /// How this shelf measures what it holds, from the shelf's row: the cache's figures, or the SSD cache's. The keeper
    /// measures one shelf only, and the bound over its budget is read from those figures (#164) — which of the two this
    /// keeper owns is said once, in the table, not remembered by whoever asks.
    measure: fn(&Self) -> Map<String, Value>,
    /// What the controller asks this shelf to hold for the assemblies of the on-demand groups (`held.rs`); `None` for the shelf no group
    /// is ever asked of — the model cache, whose copies are what its switch and its budget make them.
    pub(super) held: Option<Arc<HeldCopies>>,
    /// One look for room or admitted transfer per assembly.
    pub(super) arrivals: Mutex<Arrivals>,
    /// Told as a look for room comes to something: whoever asked hears of it at once.
    pub(super) found: Condvar,
    /// A trim or a deletion can take a while: one at a time, and the report of the cache never waits for it.
    pub(super) busy: Mutex<()>,
    memo: Mutex<Option<Measured>>,
}

impl CacheKeeper {
    /// How long the measured figures are reused: the heartbeat and the controller's polls both ask.
    const MEMO_SECONDS: f64 = 20.0;

    /// The keeper of this shelf: its settings and its log are its own.
    pub fn new(
        state: &Arc<ScoutState>,
        models: Arc<ModelFetcher>,
        cells: Arc<dyn CellsInUse>,
        splits: Arc<SplitGguf>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let shelf = models.shelf;
        // Before anybody looks for a file: the scout before this one may have ended with a copy aside, or with a folder that had yet to get its name.
        models.back_in_place(|_| true);
        models.give_whole_folders_their_names();
        Self {
            keep: CacheKeep::new(Arc::clone(state)),
            budget: CacheBudget::new(Arc::clone(state), shelf.budget_key, shelf.budget_default),
            uses: ModelUses::new(Arc::clone(state), Arc::clone(&clock), shelf.uses_key),
            models,
            cells,
            splits,
            clock,
            measure: shelf.figures,
            held: shelf.held_key.map(|key| Arc::new(HeldCopies::new(Arc::clone(state), key))),
            arrivals: Mutex::default(),
            found: Condvar::new(),
            busy: Mutex::new(()),
            memo: Mutex::new(None),
        }
    }

    /// Record a successful start without changing which copies exist.
    pub fn commit(&self, cell: &str) -> Value {
        self.uses.commit(cell);
        self.trim()
    }

    /// Where these files are on this machine: in the cache, under the name the controller gave, every part of a split GGUF.
    pub fn files_of(&self, files: &[String]) -> BTreeSet<PathBuf> {
        let cache = self.models.cache_dir();
        let mut out = BTreeSet::new();
        for raw in files {
            for name in self.splits.parts(raw) {
                let path = ModelFetcher::expanded(&name);
                out.insert(Resolved::of(&if path.is_absolute() { path } else { cache.join(path) }));
            }
        }
        out
    }

    pub(super) fn files_of_entry(&self, entry: &Value) -> BTreeSet<PathBuf> {
        let names: Vec<String> =
            entry.get("files").and_then(Value::as_array).into_iter().flatten().map(|name| Coerce::text(Some(name))).collect();
        self.files_of(&names)
    }

    /// What these files take on the disk: a folder model by the files under it; a file that is not there takes nothing.
    pub(super) fn size_of<'a>(paths: impl Iterator<Item = &'a PathBuf>) -> u64 {
        paths
            .map(|path| {
                if path.is_dir() {
                    Walk::files_with_sizes(path).iter().map(|(_, size)| *size).sum()
                } else {
                    // absent-ok: a file that is not there takes nothing.
                    path.symlink_metadata().map_or(0, |meta| meta.len())
                }
            })
            .sum()
    }

    /// Whether this entry is a model the shelf keeps: the ordinary cache remembers successful runs; the fast-disk folder also keeps completed parts of interrupted first starts, within its budget.
    pub(super) fn keeps_entry(&self, entry: &Value) -> bool {
        self.models.shelf.keeps_staged || Coerce::truthy(entry.get("ok"))
    }

    /// Of these files, those in this shelf's record of downloads (a folder model's files with it): the only ones a trim may delete, and the only
    /// ones that take its room. A running cell's copy on the other shelf, or its model in the library, filled the budget with what no trim here
    /// frees (#308: Basalt's 106 GiB on the SSD cache against the model cache's 100 GiB — every trim emptied the model cache while Basalt ran).
    pub(super) fn own(&self, files: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
        let record: Vec<PathBuf> = self.models.downloaded.paths().iter().map(|path| Resolved::of(path)).collect();
        files.iter().filter(|path| record.iter().any(|own| path.starts_with(own))).cloned().collect()
    }

    /// Legacy callers still receive the counters. No setting, restart or completed start evicts a copy.
    pub fn trim(&self) -> Value {
        self.forget_figures();
        let waiting = self.models.relocation.is_moving() || !self.uses.entries().iter().any(|entry| self.keeps_entry(entry));
        json!({"removed":0,"freedBytes":0,"models":[],"waiting":waiting})
    }

    /// Accept a legacy count without evicting any copies.
    pub fn set_keep(&self, raw: &Value) -> Result<Value, AppError> {
        let keep = self.keep.set(raw)?;
        let trimmed = self.trim();
        Ok(
            json!({"keep": keep, "removed": trimmed.get("removed"), "freedBytes": trimmed.get("freedBytes"), "waiting": trimmed.get("waiting")}),
        )
    }

    /// Accept the legacy preference for old clients. It has no effect on admission.
    pub fn set_budget(&self, raw: &Value) -> Result<Value, AppError> {
        let budget = self.budget.set(raw, self.budget_max())?;
        let trimmed = self.trim();
        Ok(
            json!({"budgetBytes": budget, "removed": trimmed.get("removed"), "freedBytes": trimmed.get("freedBytes"), "waiting": trimmed.get("waiting")}),
        )
    }

    /// The most this shelf's disk can give its models, in the figures the shelf measures for the board: what it holds of
    /// its own and what the disk still has free, never more than the disk's whole size (`Space::bound`). Nothing when the
    /// disk does not say — a bound nobody measured is not made up, and the setting keeps only its bound against a typo.
    pub(super) fn budget_max(&self) -> Option<u64> {
        self.figures().get("budgetMaxBytes").and_then(Value::as_u64)
    }

    /// Whether `what` can be in `folder`: it is made, and written in. Asked only once nothing else refuses: a refused move left an empty folder on the disk it named (2026-11-03).
    pub(super) fn can_write_in(folder: &Path, what: &str) -> Result<(), AppError> {
        let probe = folder.join(".caravan-write-probe");
        fs::create_dir_all(folder).and_then(|()| fs::File::create_new(&probe)).and_then(|_| fs::remove_file(&probe)).map_err(
            |error| AppError::new(format!("{what} cannot be in {}: {}", folder.display(), crate::errors::OsWords::of(&error))),
        )
    }

    /// Where the library lies on this machine, kept true by its mark (`LibraryFinder::keep_true`): looked for while nobody named it, and again once its folder is no library
    /// any more. Only the place changes: the switch and the way a model is read stay the operator's. The figures do not hang on it: the report reads the place afresh.
    pub fn find_library(&self, finder: &mut LibraryFinder) {
        if let Some(words) = finder.keep_true(&self.models.off) {
            Log::line(&words);
        }
    }

    /// The folder `said` names, looked at before the operator names it the library (issue #119): whether it is there and what it holds,
    /// by the place the cache off takes (`library_look.rs`). `formats`: the formats of one weight file the controller's packages declare,
    /// by commas (#435); none from a controller of before.
    pub fn look_at_library(&self, said: Option<&str>, formats: Option<&str>) -> Result<Value, AppError> {
        LibraryLook::new(Arc::clone(&self.splits)).answer(said, formats)
    }

    /// The cache turned off or on (the owner, 2026-11-02). Off, a model comes through the controller; `library` names a folder of this machine to read it from instead, which must be there. What this scout
    /// downloaded goes, but for what a running cell holds and what the library cannot bring again. Not while a start is bringing its files: they would land in a cache that is going.
    /// `fromFolder` is the way chosen without a folder to name (#245, where a controller gives a machine its setting back and does not know where its library lies here): the models are to be read from the
    /// machine's folder, and the scout looks for the mount that carries the mark. Asked the long way, or not asked at all, no folder named is the long way, as it always was.
    pub fn set_off(&self, off: &Value, library: &Value, from_folder: &Value) -> Result<Value, AppError> {
        let Some(off) = off.as_bool() else {
            return Err(AppError::new("off must be true or false"));
        };
        let refused = || AppError::new("library must be a folder on this machine: where it reads the models with the cache off");
        let named = Coerce::stripped(Some(library).filter(|said| Coerce::truthy(Some(*said))));
        let named = if named.is_empty() { None } else { Some(ModelFetcher::expanded(&named)) };
        let from_folder = Coerce::truthy(Some(from_folder));
        // The board looked first (`look_at_library`); this stays as the last word, by the same place.
        if named.as_ref().is_some_and(|path| LibraryPlace::of(path) != LibraryPlace::Folder) {
            return Err(refused());
        }
        if !off {
            self.models.off.set(false, named.as_deref());
            self.forget_figures();
            let library = self.models.off.library().map(|path| path.display().to_string());
            return Ok(json!({"off": false, "library": library, "removed": 0, "freedBytes": 0}));
        }
        if named.is_none() && !from_folder && !self.models.view.possible() {
            return Err(AppError::with_status(
                "this machine cannot read a model through the controller: fusermount3 is not there (install fuse3), or name the folder where the library is mounted".to_string(),
                409,
            ));
        }
        {
            let _one_at_a_time = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
            self.models.relocation.refuse_while_moving()?;
            self.refuse_while_loading("the cache does not turn off")?;
            self.models.off.set(true, named.as_deref());
            self.models.off.choose(named.is_some() || from_folder);
        }
        // The switch first: no start brings a new copy here while the library is asked about the old ones.
        let cleared = self.clear_unheld();
        self.prune_empty();
        self.forget_figures();
        let library = named.map(|path| path.display().to_string());
        Ok(
            json!({"off": true, "library": library, "removed": cleared.get("removed"), "freedBytes": cleared.get("freedBytes"), KeptCopies::FIELD: cleared.get(KeptCopies::FIELD)}),
        )
    }

    /// Figures `measure` takes, reused for a few seconds: the heartbeat and the controller's polls both ask. A keeper measures one way only: the cache's figures, or the other shelf's.
    pub(super) fn measured(&self, measure: impl FnOnce() -> Map<String, Value>) -> Map<String, Value> {
        // A move that ended since the figures were measured changed them all.
        let (now, moves) = (self.clock.monotonic(), self.models.relocation.ended());
        let memo = self.memo.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let hit = memo.filter(|said| said.moves == moves && now - said.at <= Self::MEMO_SECONDS);
        hit.map_or_else(
            || {
                let figures = measure();
                *self.memo.lock().unwrap_or_else(PoisonError::into_inner) =
                    Some(Measured { at: now, moves, figures: figures.clone() });
                figures
            },
            |said| said.figures,
        )
    }

    /// This shelf's measured figures: the memo's while they stand, and `measure` — the shelf's own way, from its row —
    /// when there is no memo yet. Every reader of the figures goes through here, so the shelf asked and the shelf
    /// measured are the same one.
    pub(super) fn figures(&self) -> Map<String, Value> {
        let measure = self.measure;
        self.measured(move || measure(self))
    }

    /// What the shelf's disk says, asked of the shelf's own reader (`ShelfParts::disks`): the machine's system in the
    /// program, the test's figure in a test. Read through that reader and not through the system directly, because the
    /// bound over a budget is a rule, and a rule cannot live in the size of the disk the program — or a test — happens to
    /// run on. `None` when the disk does not say.
    pub(crate) fn shelf_disk(&self, folder: &Path) -> Option<Space> {
        self.models.disks.under(folder)
    }

    /// The model cache's setting and the figures the board shows. The figures are reused for a few seconds; the setting is read each time.
    pub fn facts(&self) -> Map<String, Value> {
        let figures = self.figures();
        let mut out = Map::new();
        out.insert("inventory".to_string(), json!(self.work_inventory()));
        out.insert("reserveBytes".to_string(), json!(ModelFetcher::LEFT_FREE));
        out.insert(KeptCopies::RULE.to_string(), json!(true));
        out.insert("keep".to_string(), json!(self.keep.value()));
        out.insert("budgetBytes".to_string(), json!(self.budget.value()));
        out.insert("dir".to_string(), json!(self.models.cache_dir().display().to_string()));
        // A folder the operator chose, and not where a cache lies by itself: only that one is worth giving back to a new scout.
        out.insert("dirChosen".to_string(), json!(self.models.folder_chosen()));
        // Where it goes back to when the chosen folder is removed: the board names it before it asks.
        out.insert("dirOwn".to_string(), json!(self.models.cache_dir_by_itself().display().to_string()));
        out.extend(self.models.off.facts());
        out.extend(self.models.relocation.facts());
        out.extend(figures);
        out
    }

    /// What was deleted changes the figures: the next report measures again.
    pub fn forget_figures(&self) {
        *self.memo.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// The cache's figures for the board: what it holds of its own, what lies in the folder that it did not download, the
    /// copies of the library it keeps, its disk and the bound over a budget that disk can give it.
    pub(super) fn measure(&self) -> Map<String, Value> {
        let cache = self.models.cache_dir();
        let foreign = self.foreign_files();
        let mut folders: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for (path, size) in &foreign {
            let top = path
                .strip_prefix(&cache)
                .ok()
                .and_then(|rel| rel.components().next())
                .map_or_else(String::new, |part| part.as_os_str().to_string_lossy().into_owned());
            let row = folders.entry(top).or_default();
            row.0 += 1;
            row.1 += size;
        }
        let mut biggest: Vec<(String, (u64, u64))> = folders.into_iter().collect();
        biggest.sort_by_key(|(_, (_, bytes))| std::cmp::Reverse(*bytes));
        biggest.truncate(8);
        let rows: Vec<Value> =
            biggest.iter().map(|(name, (files, bytes))| json!({"folder": name, "files": files, "bytes": bytes})).collect();
        let bytes: u64 = foreign.iter().map(|(_, size)| *size).sum();
        let mut out = Map::new();
        // What the cells made from the cache's models lies in it and takes its disk like a copy.
        let models = self.models.footprint();
        let made = self.models.scratch_bytes();
        out.insert("modelsBytes".to_string(), json!(models));
        out.insert("madeBytes".to_string(), json!(made));
        let managed = models + made;
        out.insert("managedBytes".to_string(), json!(managed));
        out.insert("foreign".to_string(), json!({"files": foreign.len(), "bytes": bytes, "folders": rows}));
        let (copies, more) = self.copies();
        out.insert("copies".to_string(), json!(copies));
        if more {
            out.insert("copiesMore".to_string(), json!(true));
        }
        let disk = self.shelf_disk(&cache);
        out.insert("disk".to_string(), disk.as_ref().map_or(Value::Null, Space::reported));
        // The most a budget of this shelf may be on this disk (#164) — said with the disk it comes from, so that the page
        // shows the bound the scout refuses above, and nulls with the disk when the disk does not say.
        out.insert("budgetMaxBytes".to_string(), json!(disk.map(|space| space.bound(managed))));
        out.insert("canThrough".to_string(), json!(self.models.view.possible()));
        out
    }
}
