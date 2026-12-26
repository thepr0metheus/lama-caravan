//! What a start does with the whole copy of a model it finds here when the library's file is another one. That file may be cut short or still be written there, and then the copy
//! here is the last whole one. So a copy gives way only to files that the controller knows to be whole and to lie in the library as they are for long enough: to all of a model, or
//! to none. They are brought beside the copy, the controller is asked about them once more, and only then do they take its place. Else the start reads the copy that is here, and its
//! log says why (`Told`).
//!
//! It is decided once for a start, before its room is weighed: what was weighed is what is copied.

use super::beside::{Coming, Newer};
use super::contents::Contents;
use super::fetch::Fetch;
use super::folder::{Built, FolderCopy};
use super::last_copy::{Pair, Round};
use super::shared::CopyTurn;
use super::{Caller, ModelFetcher, Wanted};
use crate::errors::AppError;
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What of a model lies here, whole.
#[derive(Debug)]
enum Here {
    /// Its file, or every part of it.
    Files(Vec<String>),
    /// Parts brought with a folder. The folder owns them even if this start keeps no copies.
    InFolder(Vec<String>, PathBuf),
    /// Its folder: the files that lie in it, whoever brought them, each with its bytes, and the listing it came by, when that reads.
    Folder(BTreeMap<String, u64>, Option<Value>),
}

impl Here {
    /// The names its copies go by: one copy at a time is made of each.
    fn names(&self, raw: &str) -> Vec<String> {
        match self {
            Self::Files(parts) | Self::InFolder(parts, _) => parts.clone(),
            Self::Folder(..) => vec![raw.to_string()],
        }
    }
}

/// A whole copy, and what takes its place.
#[derive(Debug)]
pub(super) struct GivesWay {
    here: Here,
    to: Newer,
    /// How many copies of each of its names had come whole before the library was asked.
    came: Vec<u64>,
}

impl GivesWay {
    /// The listing of the folder that comes; `None` for a model of files.
    pub(super) fn listing(&self) -> Option<&Value> {
        self.to.listing.as_ref()
    }
}

/// What becomes of the whole copy of a model.
#[derive(Debug)]
pub(super) enum Own {
    /// The start reads it as it is.
    Stays,
    /// The library's files take its place.
    GivesWay(Box<GivesWay>),
}

/// The whole copies a start found here, by the names it asks its models by. A model of no entry has no whole copy here: there is nothing to lose, and what is missing of it is brought.
#[derive(Debug, Default)]
pub(super) struct OwnCopies {
    models: BTreeMap<String, Own>,
    /// The bytes of each file of them, as the start reads it in the end.
    bytes: BTreeMap<String, u64>,
    /// What is to be said of each one that a start reads though the library may have another.
    said: Vec<String>,
    /// Only a run checks these copies. A question about room and a group's reservation do not.
    samples: Vec<(PathBuf, u64)>,
}

impl OwnCopies {
    pub(super) fn of(&self, raw: &str) -> Option<&Own> {
        self.models.get(raw)
    }

    /// The bytes of a file, or of a part of a model, as the start reads it in the end; `None`: no whole copy of its model is here.
    pub(super) fn bytes_of(&self, raw: &str) -> Option<u64> {
        self.bytes.get(raw).copied()
    }

    /// Tells a start that is still wanted what there is to say of the copies it reads. A question of how much room a model needs tells nobody: no assembly runs from its answer.
    pub(super) fn tell(&self, caller: &Caller) -> Result<(), AppError> {
        caller.wanted.check()?;
        caller.told.sample(&self.samples);
        self.said.iter().for_each(|words| caller.told.hears(words));
        Ok(())
    }
}

impl ModelFetcher {
    /// How long a start asks the library about the copies it found here, in seconds, all the questions together: a library that is silent does not hold a start that has its model.
    pub(super) const START_ASKS: f64 = 10.0;

    /// What a start of these files does with the whole copies it finds here. `use_cache`: whether it keeps its copies; one that does not brings its files anew each time.
    pub(super) fn own_copies(&self, files: &[String], hints: Option<&Value>, use_cache: bool, wanted: &Wanted) -> OwnCopies {
        let hint_of = |raw: &str| hints.and_then(|hints| hints.as_object()?.get(raw));
        // A start may name a later part beside the first: it stays or goes with its model. One that asks for parts a model does not have is refused where its files are planned.
        let is_part_of = |raw: &String, first: &String| {
            first != raw && self.splits.brought(first, hint_of(first)).is_ok_and(|parts| parts.contains(raw))
        };
        let model_of = |raw: &String| files.iter().find(|first| is_part_of(raw, first));
        let round = Round::new(self, Self::START_ASKS, wanted.go_on());
        let mut own = OwnCopies::default();
        for raw in files.iter().filter(|raw| model_of(raw).is_none()) {
            let hint = hint_of(raw);
            let Some(here) = self.whole_copy(raw, hint) else { continue };
            let names = here.names(raw);
            let (fate, said) = self.fate(raw, here, hint, use_cache, &round, &mut own.samples);
            own.said.extend(said);
            own.bytes.extend(names.into_iter().map(|name| {
                let bytes = self.bytes_at_last(&name, &fate);
                (name, bytes)
            }));
            own.models.insert(raw.clone(), fate);
        }
        for raw in files {
            if model_of(raw).is_some_and(|model| own.models.contains_key(model)) {
                own.models.insert(raw.clone(), Own::Stays);
            }
        }
        own
    }

    /// The same for one file brought by itself.
    pub(super) fn own_copy(&self, raw: &str, fetch: &Fetch) -> OwnCopies {
        let hints = fetch.hint.as_ref().map(|hint| json!({ raw: hint }));
        self.own_copies(&[raw.to_string()], hints.as_ref(), fetch.use_cache, &fetch.wanted)
    }

    /// What lies here of the model `raw`, when all of it does and it is this scout's. `None` too for a model that is read with no copy on this shelf.
    fn whole_copy(&self, raw: &str, hint: Option<&Value>) -> Option<Here> {
        let local = self.cache_dir().join(raw);
        let here = if hint.is_some_and(|hint| Coerce::truthy(hint.get("dir"))) {
            // Its listing is a file as any other: one that does not read says nothing of the files that lie beside it. One that names a file which is gone says that this is no whole model.
            let listing = match Self::built_by(&local) {
                Built::Whole(listing) => Some(listing),
                Built::Unlisted => None,
                Built::Broken => return None,
            };
            let contents = Some(&local).filter(|local| self.downloaded.has(local)).map(|local| Contents::all(local))?;
            contents.to_lose().next().map(|_| Here::Folder(contents.by_name(), listing))
        } else {
            let parts = self.splits.brought(raw, hint).ok()?;
            if parts.iter().all(|part| self.is_copy(&self.cache_dir().join(part))) {
                Some(Here::Files(parts))
            } else {
                self.holding_folder(&parts).map(|folder| Here::InFolder(parts, folder))
            }
        };
        here.filter(|_| self.without_copy(raw, hint).is_none())
    }

    /// Whether the file at `path` is this scout's and holds something: a start that writes over it may lose it.
    pub(super) fn is_copy(&self, path: &Path) -> bool {
        path.metadata().is_ok_and(|meta| meta.is_file() && meta.len() != 0) && self.downloaded.has(path)
    }

    /// What becomes of the copy `here` of `raw`, and what is to be said of one that a start reads though the library may have another.
    fn fate(
        &self,
        raw: &str,
        here: Here,
        hint: Option<&Value>,
        use_cache: bool,
        round: &Round<'_>,
        samples: &mut Vec<(PathBuf, u64)>,
    ) -> (Own, Option<String>) {
        let came = here.names(raw).iter().map(|name| self.copy_lock(name).finished()).collect();
        let local = self.cache_dir().join(raw);
        let differs = self.copy_differs(&local, hint);
        let newer = match &here {
            Here::InFolder(_, folder) => {
                let words = differs.map(|(here, there)| {
                    format!(
                        "{raw}: the assembly runs from the copy in {} ({here} bytes, the library has {there})",
                        folder.display()
                    )
                });
                return (Own::Stays, words);
            }
            Here::Files(parts) if use_cache && differs.is_none() => {
                for part in parts {
                    let copy = self.cache_dir().join(part);
                    if let Ok(meta) = copy.metadata() {
                        samples.push((copy, meta.len()));
                    }
                }
                return (Own::Stays, None);
            }
            Here::Files(parts) => self.newer_files(parts, round),
            Here::Folder(files, listing) => match round.listing(&local) {
                Ok(now) if use_cache && listing.as_ref().is_some_and(|came| Self::lists_the_same(&now, came)) => {
                    return (Own::Stays, None);
                }
                Ok(now) => self.newer_folder(raw, files, now, round),
                Err(why) => Err(why),
            },
        };
        match newer.and_then(|to| round.is_of_copies().map(|()| to)) {
            Ok(to) => (Own::GivesWay(Box::new(GivesWay { here, to, came })), None),
            Err(why) => (Own::Stays, Some(self.own_copy_words(raw, &here, differs, why, round))),
        }
    }

    /// The same of a copy of one file that lies here by itself.
    pub(super) fn one_copy_words(&self, raw: &str, hint: Option<&Value>, why: Pair, round: &Round<'_>) -> String {
        let differs = self.copy_differs(&self.cache_dir().join(raw), hint);
        self.own_copy_words(raw, &Here::Files(vec![raw.to_string()]), differs, why, round)
    }

    /// What is said of a copy a start reads though the library may have another. Only where that one lies there for good is a person told how to have it, for they may know it to be whole: whoever
    /// deleted the copy in any other case could lose the last one, or the library's own file.
    fn own_copy_words(&self, raw: &str, here: &Here, differs: Option<(u64, u64)>, why: Pair, round: &Round<'_>) -> String {
        let at = self.cache_dir().join(raw).display().to_string();
        let folder = round.is_of_copies();
        if folder == Err(Pair::Itself) {
            return format!("{raw}: {} — the assembly runs from it: {at}", Pair::Itself.words());
        }
        let what = match (here, differs) {
            (_, Some((here, there))) => format!("the copy here is not the library's file ({here} bytes, not {there})"),
            (Here::Files(_) | Here::InFolder(..), None) => "this start was to replace the file here".to_string(),
            (Here::Folder(..), None) => "the folder here may not be the library's any more".to_string(),
        };
        let how = match why {
            Pair::Other if folder.is_ok() => {
                format!(". If the library's is the one to run, delete this copy {}", self.shelf.one_goes)
            }
            _ => String::new(),
        };
        let why = match why {
            Pair::Unsaid => "the library did not say whether its own is whole",
            Pair::Written => "the library's own was written less than ten minutes ago",
            Pair::There | Pair::Other | Pair::Itself => "the library's own is not known to be whole",
            Pair::Lacking => "the library does not have all of it",
        };
        format!("{raw}: {what}, and {why} — the assembly runs from the copy here{how}: {at}")
    }

    /// The library's files of these names, when every one of them is known to be whole and at rest; else what is said of the first that is not.
    pub(super) fn newer_files(&self, parts: &[String], round: &Round<'_>) -> Result<Newer, Pair> {
        let of_part = |part: &String| {
            let local = self.cache_dir().join(part);
            Ok((part.clone(), round.standing(&local, Self::size_of(&local))?))
        };
        Ok(Newer { files: parts.iter().map(of_part).collect::<Result<_, Pair>>()?, listing: None })
    }

    /// The same for the folder `raw`, which the library lists so now and in which the files `here` lie. One of these that it has not would be lost with the copy.
    fn newer_folder(&self, raw: &str, here: &BTreeMap<String, u64>, listing: Value, round: &Round<'_>) -> Result<Newer, Pair> {
        let there = Self::files_listed(&listing).ok_or(Pair::Unsaid)?;
        if here.iter().any(|(rel, bytes)| *bytes != 0 && !there.contains_key(rel)) {
            return Err(Pair::Lacking);
        }
        let mut files = BTreeMap::new();
        for (rel, bytes) in there {
            // absent-ok: a file that is new there has no copy here, and so no bytes.
            let known = here.get(&rel).copied().unwrap_or(0);
            // A file with nothing in it has no first byte to ask for. One that lies here so is as it should be; another may have just been made.
            if bytes == 0 && known == 0 && here.contains_key(&rel) {
                continue;
            }
            let name = format!("{raw}/{rel}");
            let file = round.standing(&self.cache_dir().join(&name), known)?;
            if file.bytes != bytes {
                return Err(Pair::Other);
            }
            files.insert(name, file);
        }
        Ok(Newer { files, listing: Some(listing) })
    }

    /// The bytes of the file `name` as the start reads it in the end. A folder adds nothing to the whole of a start: each of its files says its own.
    fn bytes_at_last(&self, name: &str, fate: &Own) -> u64 {
        let local = self.cache_dir().join(name);
        match fate {
            _ if local.is_dir() => 0,
            Own::Stays => Self::size_of(&local),
            // absent-ok: every part of a model that gives way was asked about.
            Own::GivesWay(gives) => gives.to.files.get(name).map_or(0, |file| file.bytes),
        }
    }

    /// Brings the library's newer files of the model `raw` and gives them the place of the copy here, once all of them came and the library has the same ones still. A start that is stopped on
    /// the way, and a library that goes silent or loses a file meanwhile, leave the copy as it was.
    pub(super) fn renew(&self, raw: &str, gives: &GivesWay, fetch: &Fetch) -> Result<PathBuf, AppError> {
        let local = self.cache_dir().join(raw);
        let names = gives.here.names(raw);
        let locks: Vec<_> = names.iter().map(|name| self.copy_lock(name)).collect();
        // All the turns at once, in the order of the parts: nobody reads a new part beside an old one.
        let mut turns = Vec::with_capacity(names.len());
        for (name, lock) in names.iter().zip(&locks) {
            let whole = fetch.plan.as_ref().filter(|_| gives.listing().is_none()).and_then(|plan| plan.get(name)).copied();
            turns.push(lock.join(&Fetch { whole, ..fetch.clone() })?);
        }
        fetch.wanted.check()?;
        // Another start brought them while this one asked and waited.
        if locks.iter().zip(&gives.came).all(|(lock, before)| lock.finished() != *before) {
            return Ok(local);
        }
        let took_its_place = match gives.listing() {
            Some(listing) => self.renew_folder(raw, gives, listing, &turns, fetch)?,
            None => self.renew_files(raw, gives, &turns, fetch)?,
        };
        if took_its_place {
            turns.iter().for_each(CopyTurn::came_whole);
        }
        Ok(local)
    }

    /// Whether the new files took the place of the old ones.
    fn renew_files(&self, raw: &str, gives: &GivesWay, turns: &[CopyTurn<'_>], fetch: &Fetch) -> Result<bool, AppError> {
        let parts = gives.here.names(raw);
        let mut files = Vec::with_capacity(parts.len());
        for (at, (part, turn)) in parts.iter().zip(turns).enumerate() {
            let writer = turn.writer(self, &self.cache_dir().join(part), &fetch.wanted);
            files.push(Coming { raw: part, label: fetch.label_of(part, at, parts.len()), writer });
        }
        self.replaced(raw, &gives.to, &files, fetch)
    }

    /// The same for a folder.
    fn renew_folder(
        &self,
        raw: &str,
        gives: &GivesWay,
        listing: &Value,
        turns: &[CopyTurn<'_>],
        fetch: &Fetch,
    ) -> Result<bool, AppError> {
        let Some(turn) = turns.first() else { return Ok(false) };
        let local = self.cache_dir().join(raw);
        let folder = FolderCopy::begun(self, raw, &local, Self::part_of(&local), listing, &fetch.wanted)?;
        folder.brought(turn, fetch)?;
        // What lies in the folder now goes with it: another assembly may have brought a file of its own there meanwhile.
        let now = |round: &Round<'_>| self.newer_folder(raw, &Contents::all(&local).by_name(), round.listing(&local)?, round);
        let is_so = self.is_still_there(raw, &gives.to, &now, &turn.writer(self, &local, &fetch.wanted), fetch)?;
        if is_so {
            folder.named()?;
        } else {
            folder.taken_away();
        }
        Ok(is_so)
    }
}
