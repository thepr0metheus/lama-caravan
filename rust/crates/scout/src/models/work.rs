//! The SSD cache, the second shelf (shelf.rs): the copies of the models of the cells that need a fast disk, and what those cells make from them. The owner, 2026-11-03: Strata writes
//! a pack of about 2.3 GB at a start whether the cache keeps copies or not, and he wants it on a disk of his choosing; no start that needs the folder until he chose it; a folder that moves takes its files with it
//! or deletes them, as he says; and the models stay there after a stop, up to a size he chooses, so that the disk is not written again at every start.

use super::cache_move::Carry;
use super::clearing::Clearing;
use super::relocate::FileMove;
use crate::errors::AppError;
use crate::log::{Log, Thousands};
use crate::models::fetcher::ModelFetcher;
use crate::models::files::Resolved;
use crate::models::keeper::CacheKeeper;
use crate::models::space::Space;
use os::Disk;
use rules::{Coerce, KeptCopies};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

impl CacheKeeper {
    /// The folder moved to the folder `raw` names, or forgotten when it names none: then a cell that needs the SSD cache does not start. `how`, "move": the copies and what the stopped cells made go with it, on a
    /// thread of their own (relocate.rs); "delete", and always when the folder is forgotten: they are deleted, and a start brings its model again and makes the rest. Not while a cell is bringing its
    /// model, nor while one that runs keeps its files there: it reads and writes there, and they would outlive the move unseen (409, the cells named).
    pub fn set_work(&self, raw: &Value, how: &Value) -> Result<Value, AppError> {
        let carry = Carry::of(how)?;
        let text = Coerce::stripped(Some(raw).filter(|raw| Coerce::truthy(Some(*raw))));
        let chosen = if text.is_empty() { None } else { Some(self.work_folder_of(&text)?) };
        // Nobody waits for the controller to hear a refusal that needs no word of it.
        self.refuse_to_move_work(chosen.as_deref())?;
        let until = self.models.asked_until();
        if let Some(new) = &chosen {
            self.models.refuse_a_library(new, "the folder of the SSD cache", until)?;
        }
        match (carry, &chosen) {
            (Carry::Move, Some(new)) => self.take_work_along(new),
            _ => self.leave_work_folder(chosen.as_deref(), until),
        }
    }

    fn take_work_along(&self, new: &Path) -> Result<Value, AppError> {
        let _one_at_a_time = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        self.refuse_to_move_work(Some(new))?;
        Self::can_write_in(new, self.models.shelf.named)?;
        let (models, target) = (Arc::clone(&self.models), new.to_path_buf());
        let switch = Box::new(move || models.folders.work.set(&target));
        let files = FileMove { from: self.models.cache_dir(), to: new.to_path_buf(), names: self.own_names() };
        self.models.start_move(files, switch)
    }

    /// The SSD cache put into the folder `chosen`, or into none, and what it holds in this one deleted. The folder stays, and all of it, while it holds a model the library cannot bring again (409, the
    /// models named).
    fn leave_work_folder(&self, chosen: Option<&Path>, until: f64) -> Result<Value, AppError> {
        let clearing = self.models.emptying(until);
        let _one_at_a_time = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        self.refuse_to_move_work(chosen)?;
        Clearing::refuse_to_leave(std::slice::from_ref(&clearing))?;
        self.models.folders.work.can_change()?;
        let named = self.models.shelf.named;
        if let Some(new) = chosen {
            Self::can_write_in(new, named)?;
        }
        let old = self.models.cache_dir();
        let made = self.models.clear_scratches(&self.cells.live_cells());
        let result = Self::with_made(&clearing.left(), made);
        // The scout's own folders go when nothing else lies in them; the folder the operator named stays, with whatever else he keeps there.
        drop(fs::remove_dir(self.models.scratch_root()));
        drop(fs::remove_file(self.models.downloaded.file()));
        match chosen {
            Some(folder) => self.models.folders.work.set(folder)?,
            None => self.models.folders.work.forget()?,
        }
        self.forget_figures();
        let new = self.models.cache_dir();
        // absent-ok: a clearing says the two together.
        let freed = result.get("freedBytes").and_then(Value::as_i64).unwrap_or(0);
        Log::line(&format!(
            "[llama-node] {named} moved from {} to {}: removed {} file(s) this scout kept there, freed {} bytes",
            old.display(),
            new.display(),
            Coerce::text(result.get("removed")),
            Thousands::of(freed)
        ));
        Ok(
            json!({"dir": new.display().to_string(), "chosen": chosen.is_some(), "removed": result.get("removed"), "freedBytes": freed, KeptCopies::FIELD: result.get(KeptCopies::FIELD)}),
        )
    }

    /// Refuses to put the SSD cache into the folder `chosen`, or into none, for what is known here: it is there already, or a cell needs it where it is.
    fn refuse_to_move_work(&self, chosen: Option<&Path>) -> Result<(), AppError> {
        let now = self.models.folders.work.value();
        let named = self.models.shelf.named;
        if chosen.is_none() && now.is_none() {
            return Err(AppError::new(format!("no folder is chosen for {named}: name the folder it is to be")));
        }
        if let Some(new) = chosen.filter(|new| now.as_deref().map(Resolved::of) == Some(Resolved::of(new))) {
            return Err(AppError::new(format!("{named} is in {} already", new.display())));
        }
        self.models.relocation.refuse_while_moving()?;
        self.refuse_while_loading(&format!("{named} does not move"))?;
        let live = self.cells.live_cells();
        let keeping: BTreeSet<String> = live.iter().filter(|cell| !self.models.scratches_of(cell).is_empty()).cloned().collect();
        let mut busy = self.cells.called(&keeping);
        if busy.is_empty() && self.cells.held_files().iter().any(|file| self.models.in_cache(Path::new(file))) {
            busy.push("a cell that reads its model there".to_string());
        }
        if !busy.is_empty() {
            let words = format!("{named} does not move while a cell keeps its files there: {} — stop it first", busy.join(", "));
            return Err(AppError::with_status(words, 409));
        }
        Ok(())
    }

    /// The folder `text` names, if this shelf may lie there: an absolute path out of the model cache's folder, whose count would take its files for files the scout did not download.
    fn work_folder_of(&self, text: &str) -> Result<PathBuf, AppError> {
        let path = ModelFetcher::expanded(text);
        if !path.is_absolute() {
            return Err(AppError::new(format!("{} must be an absolute path: {text}", self.models.shelf.named)));
        }
        let path = Resolved::of(&path);
        let cache = Resolved::of(&self.models.model_cache_dir());
        if path.starts_with(&cache) {
            return Err(AppError::new(format!(
                "{} may not lie in the cache's folder {}: choose a folder of its own",
                self.models.shelf.named,
                cache.display()
            )));
        }
        Ok(path)
    }

    /// Refuses a cache folder that would hold the folder chosen for the SSD cache, for the same reason.
    pub(super) fn refuse_over_work(&self, cache: &Path) -> Result<(), AppError> {
        match self.models.folders.work.value().map(|work| Resolved::of(&work)) {
            Some(work) if work.starts_with(cache) => Err(AppError::new(format!(
                "the model cache may not hold the SSD cache's folder {}: choose another folder for one of them",
                work.display()
            ))),
            _ => Ok(()),
        }
    }

    /// What the board reads of this shelf (`work` in the cache's report): where it lies and whether the operator chose it; what it keeps — the copies of the models and what the cells made from them
    /// — and the budget over the copies, the operator's or the shelf's own; the disk it lies on, and whether that disk spins, as the system says it. Nothing is measured while no folder is chosen:
    /// the shelf is empty then, and a start that needs it is refused.
    pub fn work_facts(&self) -> Value {
        let chosen = self.models.folder_chosen();
        let mut out = Map::new();
        out.insert("dir".to_string(), json!(self.models.cache_dir().display().to_string()));
        out.insert("chosen".to_string(), json!(chosen));
        out.insert("budgetBytes".to_string(), json!(self.budget.value()));
        out.insert("budgetChosen".to_string(), json!(self.budget.chosen().is_some()));
        if chosen {
            out.extend(self.figures());
            out.insert("inventory".to_string(), json!(self.work_inventory()));
        }
        // The copies this shelf keeps for the assemblies of the on-demand group of this machine: the whole of its word, not what a log of
        // twenty starts remembers. Said whatever the shelf holds, so that an empty answer is the shelf's own «none» and not a scout of before.
        out.insert("held".to_string(), self.held_facts());
        Value::Object(out)
    }

    /// The SSD cache's figures for the board: what its models and what its cells made take, the copies, its disk and the
    /// bound over its budget that disk can give it.
    pub(super) fn measure_work(&self) -> Map<String, Value> {
        let dir = self.models.cache_dir();
        let (models, made) = (self.models.footprint(), self.models.scratch_bytes());
        let (made_rows, made_more) = self.made_rows();
        let mut copies: Vec<(String, u64)> = self
            .models
            .downloaded
            .paths()
            .iter()
            .filter(|path| path.exists())
            .filter_map(|path| Some((path.strip_prefix(&dir).ok()?.display().to_string(), ModelFetcher::size_of(path))))
            .collect();
        copies.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
        copies.truncate(8);
        let rows: Vec<Value> = copies.iter().map(|(name, bytes)| json!({"name": name, "bytes": bytes})).collect();
        let mut out = Map::new();
        out.insert("bytes".to_string(), json!(models + made));
        out.insert("modelsBytes".to_string(), json!(models));
        out.insert("madeBytes".to_string(), json!(made));
        out.insert("models".to_string(), Value::Array(rows));
        out.insert("made".to_string(), json!(made_rows));
        // absent-ok: `madeMore` is said only when the report cut the list short; an absent key means these are all the folders there are.
        if made_more {
            out.insert("madeMore".to_string(), json!(true));
        }
        let disk = self.shelf_disk(&dir);
        out.insert("disk".to_string(), disk.as_ref().map_or(Value::Null, Space::reported));
        // The most this shelf's budget may be on this disk (#164), said with the disk it comes from: the page shows this
        // bound and refuses the numbers above it, and counts no second bound of its own.
        out.insert("budgetMaxBytes".to_string(), json!(disk.map(|space| space.bound(models + made))));
        let probe = dir.ancestors().find(|folder| folder.exists()).unwrap_or(&dir);
        if let Some(spins) = Disk::rotational(probe) {
            out.insert("rotational".to_string(), json!(spins));
        }
        out
    }

    /// What the cells made on this shelf, folder by folder (issue #252): the sum was said (`madeBytes`), the folders that make it were not,
    /// so an operator looking for what eats the shelf's disk saw a number and no name. Each folder under `.cells` answers by its path inside
    /// the shelf and its bytes — a cell's pack of a built engine, a scratch a start left. Not only the folders named by a cell that still
    /// exists: what lies on the disk and weighs it is named whatever left it, and a folder whose cell is gone is exactly the kind of weight
    /// this asks about. The biggest eight, largest first; `true` with them when the shelf holds more folders than the report carries, so a
    /// short list says it is short instead of reading as the whole shelf. Nothing: no folder of theirs is there, which is what an empty shelf
    /// means and not a failure to look.
    fn made_rows(&self) -> (Vec<Value>, bool) {
        const CARRIED: usize = 8;
        let scratch = self.models.scratch_root();
        let mut folders: Vec<(String, u64)> = fs::read_dir(&scratch)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                (!name.starts_with('.') && entry.path().is_dir())
                    .then(|| (format!("{}/{}", ModelFetcher::SCRATCH, name), ModelFetcher::size_of(&entry.path())))
            })
            .collect();
        folders.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
        let more = folders.len() > CARRIED;
        folders.truncate(CARRIED);
        (folders.iter().map(|(name, bytes)| json!({"name": name, "bytes": bytes})).collect(), more)
    }
}
