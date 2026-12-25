//! Copies on their way out by nobody's name, a round of them at a time. The library is asked about each first, and one it cannot bring again stays (`last_copy.rs`).

use super::cleanup::{Outcome, Removal, Weighed};
use super::last_copy::{Pair, Pairs};
use super::{CacheKeeper, ModelFetcher};
use crate::errors::AppError;
use rules::KeptCopies;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::PoisonError;

/// Copies on their way out by nobody's name: the operator clears a place, a folder of copies is left for another, or a cell that keeps no cache stopped. The library is
/// asked about them before anything is locked and before anything goes, and this holds what it said. Dropped, it deletes nothing.
pub(super) struct Clearing<'a> {
    models: &'a ModelFetcher,
    /// What the journal calls it.
    words: &'static str,
    removal: Removal,
    pairs: Pairs,
    until: f64,
    groups: Vec<Vec<PathBuf>>,
}

impl Clearing<'_> {
    /// A clear or a stop can take one model at a time. Ask about it last, outside the locks,
    /// then check what is held now before deleting any part.
    pub(super) fn one_by_one(mut self, keeper: &CacheKeeper) -> Value {
        let mut outcome = Outcome::default();
        for group in self.groups {
            self.pairs.confirm(self.models, &group, self.until);
            let mut book = self.removal.only.as_ref().map(|_| self.models.book.lock().unwrap_or_else(PoisonError::into_inner));
            let _one_at_a_time = keeper.busy.lock().unwrap_or_else(PoisonError::into_inner);
            self.removal.keep = match &mut book {
                Some(book) => CacheKeeper::pins(&[keeper], &book.protected()),
                None => ModelFetcher::resolved_all(&keeper.cells.held_files()),
            };
            self.pairs.keep_together(&group);
            for path in group {
                if self.models.downloaded.has(&path) && self.models.taken(&path, &self.removal) {
                    self.models.take_copy(path, Some(&self.pairs), &mut outcome);
                }
            }
        }
        self.models.outcome(self.words, outcome)
    }

    /// Deletes what the library can bring again, but `keep`: what the cells hold now, and not as the questions began. The answer names the models that went and
    /// the ones that stay.
    pub(super) fn done(mut self, keep: BTreeSet<PathBuf>) -> Value {
        self.removal.keep = keep;
        self.models.cleaned(self.words, &self.removal, Some(&self.pairs))
    }

    /// The same as the folder is left for another. The library's own files stay in it, and are no copies of this scout's any more.
    pub(super) fn left(self) -> Value {
        let (models, its_own) = (self.models, self.staying().into_iter().filter(|(_, why)| *why == Pair::Itself));
        let its_own: Vec<PathBuf> = its_own.map(|(copy, _)| copy.path).collect();
        let answer = self.done(BTreeSet::new());
        its_own.iter().for_each(|path| models.downloaded.forget(path));
        answer
    }

    /// What of it stays, and why.
    fn staying(&self) -> Vec<(Weighed, Pair)> {
        let taken = self.models.taken_by(&self.removal).into_iter().map(|path| Weighed::of(self.models, path));
        taken.filter_map(|copy| copy.why_stays(Some(&self.pairs)).map(|why| (copy, why))).collect()
    }

    /// Refuses when a copy would stay in one of the folders these are of. Whoever leaves a folder leaves no copy in it: nobody looks there any more, and a model whose last copy that is would
    /// be lost to everybody. The files of a library are where they belong, and keep nobody.
    pub(super) fn refuse_to_leave(folders: &[Self]) -> Result<(), AppError> {
        let of_folder = |left: &Self| {
            let staying: Vec<_> = left.staying().into_iter().filter(|(_, why)| *why != Pair::Itself).collect();
            left.models.kept_models(&staying)
        };
        let staying: Vec<_> = folders.iter().map(|left| (left, of_folder(left))).filter(|(_, kept)| !kept.is_empty()).collect();
        if staying.is_empty() {
            return Ok(());
        }
        let of_folder = |(left, kept): &(&Self, Vec<(Pair, Vec<Value>)>)| {
            let kept = kept.iter().map(|(why, models)| ModelFetcher::kept_words(*why, models)).collect::<Vec<_>>().join("; ");
            format!("{} stays in {}: {kept}", left.models.shelf.named, left.models.cache_dir().display())
        };
        let words = staying.iter().map(of_folder).collect::<Vec<_>>().join("; ");
        // A page writes the names into words of its own language, one sentence for each reason: they come with nothing in English beside them.
        let params = Pair::KEEP.into_iter().filter_map(|pair| {
            let kept = staying.iter().flat_map(|(_, kept)| kept).filter(|(why, _)| *why == pair);
            let mut models: Vec<&Value> = kept.flat_map(|(_, models)| models).collect();
            // Those of one folder come so already.
            models.sort_by_key(|model| std::cmp::Reverse(model.get("sizeBytes").and_then(Value::as_u64)));
            (!models.is_empty()).then(|| (pair.word(), ModelFetcher::few_names(&models)))
        });
        let refused =
            format!("nothing was deleted, for these may be the last copies: {words} — move the folder together with its files");
        Err(AppError::with_status(refused, 409).said(KeptCopies::FOLDER_KEEPS, params))
    }
}

impl ModelFetcher {
    /// The clearing of the `.gguf` and `.tmp` files and the model folders this scout downloaded, but `keep`: on demand, the purge-cache endpoint's.
    pub(super) fn purging(&self, keep: &[String]) -> Clearing<'_> {
        let removal = Removal { suffixes: Some(&Self::MODEL_SUFFIXES), keep: Self::resolved_all(keep), only: None };
        self.clearing("purge cache", removal, self.asked_until())
    }

    /// The clearing of everything this scout downloaded into the folder, of any kind, but what is being written: the shelf goes to another folder, and a start brings its model there by itself.
    /// The library is asked until the time is out (`asked_until`).
    pub(super) fn emptying(&self, until: f64) -> Clearing<'_> {
        // A folder change must refuse the whole move before deleting anything. Confirm all models
        // together, immediately before the caller locks the shelf and checks what would stay.
        let mut clearing = self.clearing("the folder changes", Removal::default(), until);
        for group in &clearing.groups {
            clearing.pairs.confirm(self, group, until);
        }
        clearing
    }

    /// The clearing of these files, the models of a stopped cell that keeps no cache, and of nothing else. One stop of an Ollama cell, which has no file here at all, once deleted 92 GB of other cells' models.
    pub(super) fn releasing(&self, files: &[String]) -> Clearing<'_> {
        let removal =
            Removal { suffixes: Some(&Self::MODEL_SUFFIXES), only: Some(Self::resolved_all(files)), ..Removal::default() };
        self.clearing("a stopped cell's models", removal, self.asked_until())
    }

    /// First ask about all the copies, keeping parts together for the final question.
    fn clearing(&self, words: &'static str, removal: Removal, until: f64) -> Clearing<'_> {
        let paths = self.taken_by(&removal);
        let copies = paths.iter().filter(|path| Self::holds_a_model(path)).cloned().collect();
        let pairs = self.pairs_of(copies, until - self.clock.monotonic());
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for path in paths {
            let parts = self.splits.whole_of(&path.to_string_lossy());
            let first = parts.first().map_or_else(|| path.clone(), PathBuf::from);
            groups.entry(first).or_default().push(path);
        }
        Clearing { models: self, words, pairs, removal, until, groups: groups.into_values().collect() }
    }
}
