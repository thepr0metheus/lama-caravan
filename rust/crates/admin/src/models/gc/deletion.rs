//! One deletion of model files with the assemblies that name them (issue #271, the owner: «надо позволять удалять. И тогда сборка тоже
//! должна удалиться»). Every page deletes through it (#762): the Hugging Face page had a door of its own, which asked nobody who names a file.
//!
//! The list is checked whole before anything goes: a path that may not go refuses all of it. A file an assembly names goes only when the
//! request agreed to lose that assembly (`Agreed`). Then each file goes by itself: its assemblies stop on their machines, the file goes, and
//! their records after it, by the one flow of the machine page (`CellOps::delete_answered`). Whatever fails on the way, no assembly is lost while
//! its file is still there: the file stays with it, the others go, and the answer says which stayed and why.
//!
//! The controller's own launch config is no assembly to delete: a file it names never goes.

use super::*;
use crate::cloud::replacements::{PoolChanges, Replacements};
use crate::common::misc::Folders;
use crate::common::stale_copy::StaleCopy;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::scout::Unmet;
use crate::fleet::start::ScoutStart;
use crate::models::walk::{RelPath, Resolved};
use plumbing::log::Log;
use removed::{Held, Removed};

mod removed;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The assemblies a request agreed to lose with its files (`withCells`).
enum Agreed {
    /// None: a file an assembly names is refused.
    Nobody,
    /// Every one that names a file.
    Everybody,
    /// Those a page's question named, as "host:cell". One more was agreed to by nobody.
    Named(BTreeSet<String>),
}

impl Agreed {
    fn read(said: Option<&Value>) -> Result<Self, AppError> {
        let Some(names) = said.and_then(Value::as_array) else {
            return Ok(if Coerce::truthy(said) { Self::Everybody } else { Self::Nobody });
        };
        let names: Option<BTreeSet<String>> = names.iter().map(|name| name.as_str().map(str::to_string)).collect();
        names.map(Self::Named).ok_or_else(|| AppError::new("withCells must be true, or a list of assemblies as host:cell"))
    }

    /// Who of `who`, all that name one file, it was not agreed to lose; none where the file may go with them all. The controller's own launch
    /// config is said alone: it is no assembly, so nobody can agree to lose it.
    fn against(&self, who: &BTreeSet<String>) -> Option<Vec<String>> {
        if who.contains(References::OWN_CONFIG) {
            return Some(vec![References::OWN_CONFIG.to_string()]);
        }
        let unasked = |one: &&String| match self {
            Self::Nobody => true,
            Self::Everybody => false,
            Self::Named(names) => !names.contains(*one),
        };
        let left: Vec<String> = who.iter().filter(unasked).cloned().collect();
        (!left.is_empty()).then_some(left)
    }

    /// `marks` in a sentence of the controller: as they are, and its own launch config in words, for its mark says nothing to a reader.
    fn sentence(marks: &[String]) -> String {
        let one = |mark: &String| {
            if mark == References::OWN_CONFIG { "the controller's own launch config".to_string() } else { mark.clone() }
        };
        marks.iter().map(one).collect::<Vec<_>>().join(", ")
    }

    /// The refusal of the whole list for `rel`, which `against` names too. A page's question no longer says what is there: the page reads
    /// the list again and asks anew (`StaleCopy::is`).
    fn refusal(&self, rel: &str, against: &[String]) -> AppError {
        let against = Self::sentence(against);
        match self {
            Self::Nobody => {
                AppError::with_status(format!("refusing to delete a referenced model: {rel} (needed by {against})"), 409)
            }
            Self::Everybody => {
                AppError::with_status(format!("refusing to delete {rel}: {against} names it, no assembly to delete"), 409)
            }
            Self::Named(_) => {
                StaleCopy::nothing_deleted(&format!("assemblies that name {rel}"), &format!("{against} names it too"))
            }
        }
    }
}

/// One path of the list: a model's file or its folder, inside the models folder.
struct Picked {
    /// As the request said it, without a slash at its start.
    rel: String,
    /// By the folder it lies in: `a/../x.gguf`, `x/` and a path through a linked folder are spellings of what a cell may name.
    clean: String,
    /// Where it lies. The name itself is not followed: a link goes as a link, and the file it comes to is another path of the list, which
    /// nobody was asked about.
    target: PathBuf,
    is_folder: bool,
}

impl Picked {
    /// The paths `said`, each what the list of the pages walks for; a refusal for any that is not.
    fn all(app: &App, root: &Path, said: &[Value]) -> Result<Vec<Self>, AppError> {
        let folders: BTreeSet<String> = ModelTables::new(&app.runners).dirs(root).into_iter().map(|(rel, _)| rel).collect();
        let formats = app.runners.weight_formats();
        let one = |said: &Value| {
            let word = Coerce::stripped(Some(said));
            let rel = word.trim_start_matches('/').to_string();
            let path = rel.trim_end_matches('/');
            let is_folder = folders.contains(path);
            // As a walk reads a name: its ending as written.
            if !formats.walked(&rel) && !is_folder {
                return Err(AppError::new(format!("not a gguf or a known artifact folder: {rel}")));
            }
            let target = Resolved::under(root, &RelPath::parent(path)).join(RelPath::name(path));
            let Ok(clean) = target.strip_prefix(root).map(|inner| inner.to_string_lossy().into_owned()) else {
                return Err(AppError::new(format!("path escapes the models dir: {rel}")));
            };
            Ok(Self { rel, clean, target, is_folder })
        };
        said.iter().map(one).collect()
    }

    /// Takes it off the disk, with the folders it leaves empty above it, up to `root` (issue #259). A folder is empty by what it holds: a file left in it,
    /// a `.part` of an interrupted download too, keeps it.
    fn remove(&self, root: &Path) -> Removed {
        let held = self.held();
        let gone = if self.is_folder { std::fs::remove_dir_all(&self.target) } else { std::fs::remove_file(&self.target) };
        if let Err(error) = gone {
            return Removed::refused(error, held, self.held());
        }
        if let Some(parent) = self.target.parent() {
            Folders::prune_empty(parent, root);
        }
        Removed::Whole(held.size)
    }

    fn held(&self) -> Held {
        if self.is_folder {
            let there = Walker::files(&self.target);
            let files = there.iter().filter_map(|(path, _)| Walker::relative(path, &self.target)).collect();
            return Held { files, size: ModelArtifacts::folder_weight(&self.target).0 };
        }
        let itself = |meta: std::fs::Metadata| Held { files: vec![self.clean.clone()], size: meta.size() as i64 };
        // absent-ok: a file that is not there weighs nothing.
        std::fs::symlink_metadata(&self.target).map(itself).unwrap_or_default()
    }
}

/// One deletion: what went, and what stayed and why.
pub(super) struct Deletion<'gc> {
    gc: &'gc ModelGc<'gc>,
    root: PathBuf,
    /// What lies in the models folder: one walk of it for the whole list, less what went since. The builds are read anew before each file (`stopped_for`).
    shelf: Rc<Shelf>,
    /// The same as the list was checked over, with all that went since.
    checked: Rc<Shelf>,
    agreed: Agreed,
    answers: PoolChanges,
    /// How the stop of each assembly went, by "host:cell": whether it ran, or why it did not stop. A machine is asked once, however many of
    /// the files its assembly names.
    stops: BTreeMap<String, Result<bool, String>>,
    /// The machines that did not answer, each with why: a wait of forty seconds, and one for every assembly of a machine outlasted the page's own (#768).
    silent: BTreeMap<String, String>,
    asked: usize,
    deleted: Vec<String>,
    freed: i64,
    kept: Vec<Value>,
    cells: Vec<String>,
}

impl<'gc> Deletion<'gc> {
    /// The deletion `body` asks for, done; a refusal where nothing of it was.
    pub(super) fn done(gc: &'gc ModelGc<'gc>, body: &Value) -> Result<Self, AppError> {
        let Some(said) = body.get("files").and_then(Value::as_array).filter(|said| !said.is_empty()) else {
            return Err(AppError::new("files must be a non-empty list"));
        };
        let agreed = Agreed::read(body.get("withCells"))?;
        let models_dir = gc.app.models_dir();
        let root = std::fs::canonicalize(&models_dir).unwrap_or(models_dir);
        let picks = Picked::all(gc.app, &root, said)?;
        let shelf = Rc::new(gc.shelf());
        let mut deletion = Self {
            gc,
            root,
            checked: Rc::clone(&shelf),
            shelf,
            agreed,
            answers: PoolChanges::default(),
            stops: BTreeMap::new(),
            silent: BTreeMap::new(),
            asked: picks.len(),
            deleted: Vec::new(),
            freed: 0,
            kept: Vec::new(),
            cells: Vec::new(),
        };
        deletion.answers = Replacements::for_deletion(gc.app, &deletion.check(&picks)?, body)?;
        picks.iter().for_each(|pick| deletion.take(pick));
        Ok(deletion)
    }

    /// The paths that went.
    pub(super) fn deleted(&self) -> &[String] {
        &self.deleted
    }

    /// Who loses something when `pick` goes, by every spelling of its path.
    fn losing(&self, owners: &Owners, pick: &Picked) -> BTreeSet<String> {
        [&pick.rel, &pick.clean].into_iter().flat_map(|path| self.gc.losing(owners, path)).collect()
    }

    fn check(&self, picks: &[Picked]) -> Result<Vec<String>, AppError> {
        let found = self.gc.references_over(Rc::clone(&self.shelf));
        let owners = Owners::of(&found);
        let mut ids = Vec::new();
        for pick in picks {
            let losing = self.losing(&owners, pick);
            ids.extend(losing.iter().map(|owner| Self::address(owner).1.to_string()));
            if let Some(against) = self.agreed.against(&losing) {
                return Err(self.agreed.refusal(&pick.rel, &against));
            }
        }
        Ok(ids)
    }

    /// `pick` taken off the disk with its assemblies, or kept with them.
    fn take(&mut self, pick: &Picked) {
        let who = match self.stopped_for(pick) {
            Ok(who) => who,
            Err(why) => return self.keep(pick, why),
        };
        match pick.remove(&self.root) {
            Removed::NotThere => {}
            Removed::Whole(size) => {
                self.deleted.push(pick.rel.clone());
                self.freed += size;
            }
            Removed::InPart { freed, left, error } => {
                self.freed += freed;
                self.shelf = Rc::new(self.gc.shelf());
                return self.keep_rest(pick, Self::in_part(self.called(&who), &error), &left);
            }
            Removed::Nothing(error) => {
                self.shelf = Rc::new(self.gc.shelf());
                return self.keep(pick, AppError::with_status(error.to_string(), 500));
            }
        }
        Rc::make_mut(&mut self.shelf).forget(&pick.clean);
        who.iter().for_each(|owner| self.forget(owner));
    }

    /// `cells` as a person knows them (`Called`): so the page's words of a file that stayed name them. Its `error`, and the request, say their marks.
    fn called<'mark>(&self, cells: impl IntoIterator<Item = &'mark String>) -> String {
        Called::of(self.gc.app).say(cells)
    }

    /// Why a folder stayed in part, `cells` being the assemblies that stay with it (`called`): their model is not whole any more.
    fn in_part(cells: String, error: &std::io::Error) -> AppError {
        let why = error.to_string();
        let said = AppError::with_status(format!("only a part of it is gone, and the model is not whole any more: {why}"), 500);
        if cells.is_empty() {
            said.said("gcKeptInPart", [("why", why)])
        } else {
            said.said("gcKeptInPartOf", [("why", why), ("cells", cells)])
        }
    }

    /// The assemblies that go with `pick`, and none that names it is running by now; a refusal where one was agreed to by nobody, or did not stop.
    /// Who names the file is read for each, and once more after a stop: that takes up to forty seconds, and an assembly saved meanwhile may name
    /// this very file, or one that comes next. One that may mean another file as well stops and keeps its record (`Owners::for_good`).
    fn stopped_for(&mut self, pick: &Picked) -> Result<BTreeSet<String>, AppError> {
        loop {
            let found = self.gc.references_over(Rc::clone(&self.shelf));
            let who = self.losing(&Owners::of(&found), pick);
            if let Some(against) = self.agreed.against(&who) {
                return Err(self.unasked(pick, &against));
            }
            let asked = self.stops.len();
            let runs: Vec<(&String, String)> =
                who.iter().filter_map(|owner| self.stop(owner).err().map(|why| (owner, why))).collect();
            if !runs.is_empty() {
                let (cells, why): (Vec<&String>, Vec<&str>) = runs.iter().map(|(owner, why)| (*owner, why.as_str())).unzip();
                let (marks, why) = (cells.iter().map(|cell| cell.as_str()).collect::<Vec<_>>().join(", "), why.join("; "));
                let refused = AppError::with_status(format!("{marks} did not stop: {why}"), 502);
                return Err(refused.said("gcKeptRunning", [("cells", self.called(cells)), ("why", why)]));
            }
            if self.stops.len() == asked {
                return Ok(if who.is_empty() { who } else { self.losing(&Owners::for_good(&found), pick) });
            }
        }
    }

    /// Why `pick` stays for `against`, whom the question did not name. Files of its name went before it, and what tells it now is the name: it was nobody's
    /// when the list was checked, and nothing was saved since (`Shelf::is_told_by_name`). Or an assembly came to name it, or the controller's own launch
    /// config: that one has no name to put into their words, so a page says it in words of its own.
    fn unasked(&self, pick: &Picked, against: &[String]) -> AppError {
        let found = self.gc.references_over(Rc::clone(&self.checked));
        let named = self.agreed.against(&self.losing(&Owners::of(&found), pick));
        let (key, who) = named.as_deref().map_or(("gcKeptLast", against), |named| ("gcKeptNamed", named));
        let marks = Agreed::sentence(who);
        let why = if named.is_some() {
            format!("{marks} names it since the deletion was asked for")
        } else {
            format!("it is the last file of its name, and {marks} finds it by the name")
        };
        let (key, cells) = match who {
            [own] if own == References::OWN_CONFIG => ("diskNeededByConfig", None),
            _ => (key, Some(("cells", self.called(who)))),
        };
        AppError::with_status(why, 409).said(key, cells)
    }

    fn keep(&mut self, pick: &Picked, why: AppError) {
        let mut row = json!({"path": pick.rel});
        Coerce::extend(&mut row, &why.answer());
        self.kept.push(row);
    }

    /// `pick`, a folder, kept as the files still in it, `left`. The answer names them: they are no whole model, so no list of a page may show them (issue #772).
    fn keep_rest(&mut self, pick: &Picked, why: AppError, left: &[String]) {
        self.keep(pick, why);
        self.kept.last_mut().into_iter().for_each(|row| Coerce::put(row, "left", json!(left)));
    }

    /// The machine and the cell "host:cell" names.
    fn address(owner: &str) -> (&str, &str) {
        owner.rsplit_once(':').unwrap_or((ModelGc::NO_MACHINE, owner))
    }

    /// The server of `owner` stopped on its machine: whether it ran, or why it did not stop, in the machine's words. A machine that does
    /// not answer may well be reading, so its silence is no stop, and it is not asked of another; one that is off the board has nobody to ask and no page
    /// to stop it from.
    fn stop(&mut self, owner: &str) -> Result<bool, String> {
        if let Some(went) = self.stops.get(owner) {
            return went.clone();
        }
        let (host, cell) = Self::address(owner);
        let went = if host == ModelGc::NO_MACHINE {
            Err(format!("cell {cell} has no machine"))
        } else if let Some(why) = self.silent.get(host) {
            Err(why.clone())
        } else {
            match ScoutStart::of(self.gc.app).stop_heard(&json!({"hostId": host, "cellId": cell})) {
                Ok(said) => {
                    let answer = said.get("result").cloned().unwrap_or(Value::Null);
                    if Coerce::truthy(said.get("ok")) {
                        Ok(answer.get("detail") != Some(&json!("not running")))
                    } else {
                        let words = answer.get("error").filter(|words| Coerce::truthy(Some(*words)));
                        Err(words.map_or_else(|| answer.to_string(), |words| Coerce::str_of(Some(words))))
                    }
                }
                Err(Unmet { refusal, .. }) if refusal.status == 404 => Ok(false),
                Err(Unmet { refusal, silent }) => {
                    if silent {
                        self.silent.insert(host.to_string(), refusal.message.clone());
                    }
                    Err(refusal.message)
                }
            }
        };
        self.stops.insert(owner.to_string(), went.clone());
        went
    }

    /// The record of `owner` dropped, now that a file of its is gone.
    fn forget(&mut self, owner: &str) {
        match CellOps::of(self.gc.app).delete_answered(&json!({"cellId": Self::address(owner).1}), &self.answers) {
            // Gone already, by another hand.
            Err(error) if error.status == 404 => {}
            said => {
                // A record the disk did not take is off the board all the same, and is written at the writer's next pass.
                if let Err(error) = said {
                    Log::line(&format!("[models] {}", error.message));
                }
                self.cells.push(owner.to_string());
            }
        }
    }

    /// What went and what stayed, as the answer says it: `ok` only when all of the list went. `stopped`: the assemblies that ran, were stopped and stay, for a
    /// file that stayed or for one that went while their words may mean another (`Owners::for_good`).
    pub(super) fn answer(&self) -> Value {
        let named = |owner: &String| {
            let (host, cell) = Self::address(owner);
            json!({"cellId": cell, "hostId": host})
        };
        let ran = self.stops.iter().filter(|(owner, went)| **went == Ok(true) && !self.cells.contains(owner));
        let stopped: Vec<Value> = ran.map(|(owner, _)| named(owner)).collect();
        let cells: Vec<Value> = self.cells.iter().map(named).collect();
        let freed = Coerce::rounded(self.freed as f64 / 1_073_741_824.0, 2);
        let mut out = json!({"ok": self.kept.is_empty(), "deleted": self.deleted, "freedGb": freed, "kept": self.kept, "cells": cells, "stopped": stopped});
        if let Some(first) = self.kept.first() {
            let (path, why) = (Coerce::text(first.get("path")), Coerce::text(first.get("error")));
            Coerce::put(&mut out, "error", json!(format!("kept {} of {}: {path} — {why}", self.kept.len(), self.asked)));
        }
        out
    }
}
