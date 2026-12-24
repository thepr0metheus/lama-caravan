//! What this shelf holds for the assemblies of the on-demand groups, apart from what its log of starts remembers (issue #303, epic #299).
//!
//! The log of starts is a log: it carries the twenty last starts and forgets the rest (`uses.rs`), and what it forgot says nothing about
//! what lies on the disk. A copy the controller asked this shelf to keep for an assembly of a group stays asked for as long as that
//! assembly stands in the group — a month of other starts changes nothing — so the shelf keeps that word itself, next to the log, and reads
//! it back wherever it must know whose copy a file is: of a trim that makes room, of a quant the operator asks to delete, of the figures the
//! shelf reports.
//!
//! The controller gives the word when an assembly joins its group and takes it back when the assembly leaves it. Taking it back protects
//! nothing and deletes nothing: an assembly out of a group is an ordinary copy of this shelf again, and its files stay where they lie — the
//! owner, 2026-12-01: «этот наряд их не удаляет. Совсем», and «убранная сборка становится обычным файлом полки».
//!
//! The model cache is never asked for such a word — a group asks its machine for the fast disk, and the cache lives by its switch and its
//! figures — so a shelf says in `Shelf::held_key` whether it keeps a word to hold at all. `None` is carried here as `None`: a shelf that was
//! never asked is never answered as one that was asked and had nothing to hold.

use crate::errors::AppError;
use crate::log::Log;
use crate::models::comparison::Comparison;
use crate::models::fetcher::ModelFetcher;
use crate::models::keeper::CacheKeeper;
use crate::models::search::{Arrivals, Search};
use crate::models::shelf::Shelf;
use crate::models::wanted::{Caller, Wanted};
use crate::state::ScoutState;
use rules::GroupCopies;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, MutexGuard};

/// What a shelf is asked to hold, by the assembly that owns it: `{ "<cell>": ["<file>", …] }` in `state.json`.
pub struct HeldCopies {
    state: Arc<ScoutState>,
    key: &'static str,
}

impl HeldCopies {
    /// The word kept under `key` in this scout's state.
    pub fn new(state: Arc<ScoutState>, key: &'static str) -> Self {
        Self { state, key }
    }

    /// The files of a sound entry: the names the controller gave, each once, an empty name left out rather than guessed at.
    fn files_of(entry: &Value) -> Vec<String> {
        let mut out: BTreeSet<String> = BTreeSet::new();
        for file in entry.as_array().into_iter().flatten() {
            if let Some(name) = file.as_str().map(str::trim).filter(|name| !name.is_empty()) {
                out.insert(name.to_string());
            }
        }
        out.into_iter().collect()
    }

    /// The word that reads, by the assembly's name, in the order of the names.
    fn kept(doc: &Map<String, Value>, key: &str) -> Vec<(String, Vec<String>)> {
        doc.get(key)
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|held| held.iter())
            .map(|(cell, entry)| (cell.clone(), Self::files_of(entry)))
            .filter(|(_, files)| !files.is_empty())
            .collect()
    }

    /// A failed replacement keeps both promises unless the group has already released the cell.
    fn keep_after_failure(&self, id: &str, current: &[String], before: &[String]) {
        self.state.change(|doc| {
            if let Some(record) = doc.get_mut(self.key).and_then(|map| map.get_mut(id))
                && Self::files_of(record) == Self::files_of(&json!(current))
            {
                let union: BTreeSet<_> = before.iter().chain(current).collect();
                *record = json!(union);
            }
        });
    }

    /// What the shelf is asked to hold, assembly by assembly, as this word reads it.
    pub fn as_list(&self) -> Vec<(String, Vec<String>)> {
        self.state.read(|doc| Self::kept(doc, self.key))
    }

    /// The files it holds for the assembly `cell`; `None` where it holds none.
    pub(super) fn of(&self, cell: &str) -> Option<Vec<String>> {
        self.as_list().into_iter().find_map(|(id, files)| (id == cell).then_some(files))
    }

    /// `files`, and those it holds for `cell` until these came.
    pub(super) fn with(&self, cell: &str, files: &[String]) -> Vec<String> {
        files.iter().cloned().chain(self.of(cell).into_iter().flatten()).collect()
    }

    /// Asks the shelf to hold `files` for the assembly `cell`, replacing what it held of them before: which files an assembly reads is its
    /// settings' answer, and its settings change. Nothing on the disk is deleted here — this is a word about what to keep.
    pub fn hold(&self, cell: &str, files: &[String]) {
        let named = Self::files_of(&Value::Array(files.iter().map(|file| json!(file)).collect()));
        if named.is_empty() {
            return;
        }
        self.state.change(|doc| {
            let held = doc.entry(self.key.to_string()).or_insert_with(|| json!({}));
            if let Some(held) = held.as_object_mut() {
                held.insert(cell.to_string(), Value::Array(named.into_iter().map(|file| json!(file)).collect()));
            }
        });
    }

    /// Takes the word back, and says whether the shelf held one of this assembly. The files it named stay on the disk, unprotected.
    pub fn let_go(&self, cell: &str) -> bool {
        let mut held = false;
        self.state.change(|doc| {
            held = doc.get_mut(self.key).and_then(Value::as_object_mut).and_then(|held| held.remove(cell)).is_some();
        });
        held
    }
}

/// What comes to the shelf for one assembly.
pub(super) enum Arrival {
    /// Somebody waits on their own thread until there is room: a controller of before.
    Checking,
    /// The room is being looked for.
    Sought(Search),
    /// These are coming, so many bytes of them.
    Admitted(Asked, u64),
}

/// What a shelf is asked to bring for an assembly: the files, and what the controller says of each. The same file of another size is another file.
#[derive(Clone, PartialEq)]
pub(super) struct Asked {
    pub(super) files: Vec<String>,
    pub(super) hints: Option<Value>,
}

impl Asked {
    /// What the controller says of the file `raw`.
    pub(super) fn hint_of(&self, raw: &str) -> Option<Value> {
        self.hints.as_ref()?.get(raw).cloned()
    }

    /// All the bytes of what has yet to come.
    pub(super) fn bytes(left: &BTreeMap<String, u64>) -> Result<u64, AppError> {
        left.values().try_fold(0u64, |sum, n| sum.checked_add(*n)).ok_or_else(|| AppError::new("model sizes overflow"))
    }
}

/// The room found for the files of an assembly, and the bytes that come into it.
pub(super) struct Room {
    pub(super) plan: Arc<super::reservations::Plan>,
    pub(super) bytes: u64,
}

/// What an ask for the files of an assembly comes to. Where it is an answer, the book of arrivals is still in hand.
pub(super) enum Came<'a> {
    /// Nothing more is to be done for them: they are here, or so many bytes of them are on their way.
    Already(MutexGuard<'a, Arrivals>, u64),
    /// There is room, and they come.
    Room(MutexGuard<'a, Arrivals>, Room),
    /// It is asked again later: what is waited for, and how far it came.
    Waits(Value),
}

impl CacheKeeper {
    /// Where the files this shelf holds for the groups lie on this machine, every part of a split file among them.
    pub(super) fn held_paths(&self) -> Vec<(String, BTreeSet<PathBuf>)> {
        let held = match &self.held {
            Some(held) => held,
            None => return Vec::new(),
        };
        held.as_list().into_iter().map(|(cell, files)| (cell, self.files_of(&files))).collect()
    }

    /// The files no cell runs and no group holds are what a trim may take; these are what it may not, beside what the cells use.
    pub(super) fn held_of_groups(&self) -> BTreeSet<PathBuf> {
        Self::with_halfway(self.held_paths().into_iter().flat_map(|(_, files)| files).collect())
    }

    /// These files, and what is still coming of each.
    pub(super) fn with_halfway(mut files: BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
        let coming: Vec<PathBuf> = files.iter().flat_map(|path| ModelFetcher::halfway_names(path)).collect();
        files.extend(coming);
        files
    }

    /// The shelf's report of the groups' copies: how many assemblies it holds files for, and each of them with its files. This is the whole
    /// of the word the shelf was given, not the twenty entries a log of starts remembers. The shelf that is never asked for such a word says
    /// `assemblies: null` — no number, and no zero, which would read as «asked and none» from a shelf that was never asked at all.
    pub(super) fn held_facts(&self) -> Value {
        match &self.held {
            Some(held) => {
                let rows: Vec<Value> =
                    held.as_list().into_iter().map(|(cell, files)| json!({"cell": cell, "files": files})).collect();
                json!({"assemblies": rows.len(), "cells": rows})
            }
            None => json!({"assemblies": Value::Null}),
        }
    }

    /// Asks this shelf to hold `files` for the assembly `cell`; `None` for the shelf that keeps no such word, so that whoever asks answers
    /// for a shelf that cannot be asked instead of pretending it was.
    pub fn hold(&self, cell: &str, files: &[String]) -> Option<()> {
        self.held.as_ref().map(|held| held.hold(cell, files))
    }

    /// Takes the word back; `None` for the shelf that keeps no such word, `Some(true)` when it held one of this assembly. Nobody looks for room
    /// for it any more either.
    pub fn let_go(&self, cell: &str) -> Option<bool> {
        let mut arrivals = self.arrivals();
        if matches!(arrivals.get(cell), Some(Arrival::Sought(_))) {
            arrivals.remove(cell);
        }
        self.held.as_ref().map(|held| held.let_go(cell))
    }

    fn group_destination(&self, cell: &str, files: &[String]) -> Result<&HeldCopies, AppError> {
        let Some(held) = &self.held else {
            return Err(AppError::with_status(
                format!(
                    "{} keeps no copies for an on-demand group: an assembly of a group lives on the fast disk, not here",
                    self.models.shelf.named
                ),
                409,
            ));
        };
        if files.is_empty() {
            return Err(AppError::new("files must name the model files this assembly reads"));
        }
        // The same refusal a start of this assembly would hear: a shelf whose folder the operator never chose is not a shelf to bring anything to.
        if !self.models.folder_chosen() {
            return Err(AppError::with_status(
                format!("the copies of {cell} go to {}, and {}", self.models.shelf.named, Shelf::UNCHOSEN_WORK),
                409,
            ));
        }
        self.models.relocation.refuse_while_moving()?;
        Ok(held)
    }

    /// Reserve the entire group copy before replacing a promise. A background reader owns that
    /// reservation until success or failure. An existing copy needs no admission or transfer.
    /// `within`: the seconds after which whoever asks wants an answer, to ask again (`search.rs`); a controller of before names none.
    pub fn hold_and_bring(
        self: &Arc<Self>,
        cell: &str,
        files: &[String],
        hints: Option<&Value>,
        within: Option<f64>,
    ) -> Result<Value, AppError> {
        let held = self.group_destination(cell, files)?;
        let _pins = self.models.reserve(files, &BTreeMap::new(), "group", &Wanted::default())?;
        let asked = Asked { files: files.to_vec(), hints: hints.cloned() };
        let came = match within {
            Some(seconds) => self.room_within(held, cell, &asked, seconds)?,
            None => self.room_at_once(held, cell, &asked)?,
        };
        let taken = |bytes: u64| json!({"cellId": cell, "needBytes": bytes, "files": files.len()});
        match came {
            Came::Waits(how_far) => Ok(json!({"cellId": cell, GroupCopies::CHECKING: how_far})),
            // The book of arrivals is in hand, here and below: nobody takes the word back in between.
            Came::Already(_arrivals, bytes) => {
                held.hold(cell, files);
                self.forget_figures();
                Ok(taken(bytes))
            }
            Came::Room(mut arrivals, room) => {
                let previous = held.of(cell);
                held.hold(cell, files);
                arrivals.insert(cell.to_string(), Arrival::Admitted(asked.clone(), room.bytes));
                self.forget_figures();
                if let Err(error) = self.bring_in_background(cell, asked, room.plan, previous.clone()) {
                    arrivals.remove(cell);
                    Self::restore_hold(held, cell, previous);
                    return Err(AppError::with_status(format!("the copies of {cell} could not start coming: {error}"), 500));
                }
                Ok(taken(room.bytes))
            }
        }
    }

    /// What a refusal calls these copies.
    pub(super) fn called(cell: &str) -> String {
        format!("the copies of {cell}")
    }

    /// The room for whoever waits for it on this very thread: a controller of before.
    fn room_at_once<'a>(&'a self, held: &HeldCopies, cell: &str, asked: &Asked) -> Result<Came<'a>, AppError> {
        let (models, wanted) = (&self.models, Wanted::default());
        let left = models.left_to_bring(asked, &wanted, |name, hint| Ok(models.plan_size(name, hint, &wanted)))?;
        let bytes = Asked::bytes(&left)?;
        let mut arrivals = self.arrivals();
        match arrivals.get(cell) {
            Some(Arrival::Admitted(coming, _)) if coming.files == asked.files => return Ok(Came::Already(arrivals, bytes)),
            Some(Arrival::Admitted(..) | Arrival::Checking) => {
                return Err(AppError::with_status(
                    format!("the copies of {cell} are already coming; wait for them before changing its files"),
                    409,
                ));
            }
            Some(Arrival::Sought(_)) | None => {}
        }
        if left.is_empty() {
            arrivals.remove(cell);
            return Ok(Came::Already(arrivals, bytes));
        }
        let until = models.clock.monotonic() + Comparison::RPC;
        arrivals.insert(cell.to_string(), Arrival::Checking);
        drop(arrivals);
        let room = models.reserve_until(&held.with(cell, &asked.files), &left, &Self::called(cell), &wanted, until);
        let mut arrivals = self.arrivals();
        let plan = room.inspect_err(|_| {
            arrivals.remove(cell);
        })?;
        Ok(Came::Room(arrivals, Room { plan, bytes }))
    }

    /// Brings the files without waiting on the request thread and frees their reservation on exit.
    fn bring_in_background(
        self: &Arc<Self>,
        cell: &str,
        asked: Asked,
        reservation: Arc<super::reservations::Plan>,
        previous: Option<Vec<String>>,
    ) -> std::io::Result<()> {
        let keeper = Arc::clone(self);
        let (Asked { files: named, hints }, id) = (asked, cell.to_string());
        std::thread::Builder::new().name(format!("shelf-{id}")).spawn(move || {
            let _reservation = reservation;
            let models = &keeper.models;
            match models.fetch_all(&named, true, &Caller::always(&id), hints.as_ref()) {
                Ok(places) => {
                    Log::line(&format!("[llama-node] {id}: {} file(s) brought to {}", places.len(), models.shelf.named))
                }
                Err(error) => {
                    if let Some(before) = previous
                        && let Some(held) = &keeper.held
                    {
                        held.keep_after_failure(&id, &named, &before);
                    }
                    Log::line(&format!("[llama-node] {id}: {} did not bring its copies — {error}", models.shelf.named));
                }
            }
            keeper.arrivals().remove(&id);
            keeper.forget_figures();
        })?;
        Ok(())
    }

    /// A refusal leaves the previous promise intact.
    fn restore_hold(held: &HeldCopies, cell: &str, previous: Option<Vec<String>>) {
        match previous {
            Some(files) => held.hold(cell, &files),
            None => {
                held.let_go(cell);
            }
        }
    }
}

impl ModelFetcher {
    /// Each part of each split file, once, in the requested order.
    pub(super) fn planned_files(
        &self,
        files: &[String],
        hint_of: &impl Fn(&str) -> Option<Value>,
    ) -> Result<Vec<String>, AppError> {
        let mut planned = Vec::new();
        for raw in files {
            for part in self.splits.brought(raw, hint_of(raw).as_ref())? {
                if !planned.contains(&part) {
                    planned.push(part);
                }
            }
        }
        Ok(planned)
    }

    /// What a copy of `raw` under way has written so far: its temporary file while that is being written; nothing when no copy of it is.
    pub(super) fn being_written(&self, raw: &str) -> u64 {
        let temporary = self.cache_dir().join(raw).with_extension("tmp");
        if self.is_flying(&temporary) { Self::size_of(&temporary) } else { 0 }
    }
}
