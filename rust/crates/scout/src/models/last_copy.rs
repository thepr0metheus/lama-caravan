//! Which copies a scout may delete by itself: those the library can bring again. A model may have left the library or been moved in it, or it may lie there
//! cut short or full of holes, and then the copy here is the last whole one. So before copies go, the controller is asked for each of them whether it has the file, by the path
//! it was copied by: the same length and the same pieces, or another file that is known to be whole. Before a clearing takes the copy it checks the file's mark again. Else, and where there was no time left to ask, the copy stays, and whoever cleared the
//! place is told its name and why.
//!
//! What a person names goes by their word, and a copy that never came whole goes by nobody's: half a model is no last copy.

use super::ModelFetcher;
use super::contents::Contents;
use super::library_folder::Stands;
use super::pair::{Asked, Given, LibraryFile};
use rules::{Coerce, KeptCopies};
use serde_json::Value;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// What the library has for a copy here, the best first. All but the first keep the copy, each for a reason of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Pair {
    /// The file: the next start brings the copy again.
    There,
    /// It did not say: no answer came, or none that says it, or there was no time left to ask.
    Unsaid,
    /// A file that was written a moment ago, and may be written still.
    Written,
    /// Another file, or one that is not known to be whole.
    Other,
    /// This very file: the folder of the copies is the library's, or lies in it (`library_folder.rs`).
    Itself,
    /// No file under its name.
    Lacking,
}

impl Pair {
    /// Those that keep a copy, the worst first.
    pub(super) const KEEP: [Self; 5] = [Self::Lacking, Self::Itself, Self::Other, Self::Written, Self::Unsaid];

    /// Its word in the answer to whoever cleared the place, or is about to.
    pub(super) const fn word(self) -> &'static str {
        match self {
            Self::There => KeptCopies::THERE,
            Self::Unsaid => KeptCopies::UNKNOWN,
            Self::Written => KeptCopies::WRITTEN,
            Self::Other => KeptCopies::OTHER,
            Self::Itself => KeptCopies::ITSELF,
            Self::Lacking => KeptCopies::NONE,
        }
    }

    /// The same in the journal and in a refusal.
    pub(super) const fn words(self) -> &'static str {
        match self {
            Self::There => "the library has the file",
            Self::Unsaid => "the library did not say whether it has the file",
            Self::Written => "the library's file was written less than ten minutes ago",
            Self::Other => "the library has another file under this name, or a part of it",
            Self::Itself => "it is the library's own file: this folder is the library's, or lies in it",
            Self::Lacking => "the library has no such file",
        }
    }
}

/// What lies at a path, for whoever asks later whether it is the same: its number, its bytes and when it was written into.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp(u64, u64, i64, i64);

impl Stamp {
    fn of(path: &Path) -> Option<Self> {
        let meta = path.symlink_metadata().ok()?;
        Some(Self(meta.ino(), meta.len(), meta.mtime(), meta.mtime_nsec()))
    }

    fn bytes(self) -> u64 {
        self.1
    }
}

/// A local file when asked about, and the library file that stood for it or why none did.
type Answer = (Option<Stamp>, Result<LibraryFile, Pair>);

/// What the library said of the files it was asked about, each by itself, those of a model folder too.
#[derive(Default)]
pub(super) struct Pairs(BTreeMap<PathBuf, Answer>);

impl Pairs {
    /// What it has for the copy at `path`, a file or a model folder.
    pub(super) fn of(&self, models: &ModelFetcher, path: &Path) -> Pair {
        if path.is_dir() { self.of_folder(&Contents::of(models, path)) } else { self.of_file(path) }
    }

    /// What it has for the file that lies at `path` now. Of one that is not what lay there when it was asked, it said nothing.
    pub(super) fn of_file(&self, path: &Path) -> Pair {
        self.0
            .get(path)
            .filter(|(stamp, _)| *stamp == Stamp::of(path))
            .map_or(Pair::Unsaid, |(_, answer)| answer.as_ref().map_or_else(|why| *why, |_| Pair::There))
    }

    /// Check the library again just before a model goes. A change to one part keeps them all.
    /// The local stamps are checked again under the shelf lock after the last answer.
    pub(super) fn confirm(&mut self, models: &ModelFetcher, model: &[PathBuf], until: f64) {
        if model.iter().any(|path| ModelFetcher::holds_a_model(path) && self.of(models, path) != Pair::There) {
            return;
        }
        let mut files = Vec::new();
        for path in model.iter().filter(|path| ModelFetcher::holds_a_model(path)) {
            if path.is_dir() {
                files.extend(Contents::of(models, path).to_lose().cloned());
            } else {
                files.push(path.clone());
            }
        }
        let go_on = || models.clock.monotonic() < until;
        let changed = files.iter().any(|path| {
            let Some((_, Ok(file))) = self.0.get(path) else { return true };
            !go_on() || !file.confirmed(models, &go_on) || !go_on()
        });
        if changed {
            self.keep(&files, Pair::Unsaid);
        }
    }

    /// A local part can change while the library is being asked about another model or another part.
    pub(super) fn keep_together(&mut self, parts: &[PathBuf]) {
        if parts.len() > 1 && parts.iter().any(|path| self.of_file(path) != Pair::There) {
            self.keep(parts, Pair::Unsaid);
        }
    }

    fn keep(&mut self, files: &[PathBuf], why: Pair) {
        for path in files {
            if let Some((_, answer @ Ok(_))) = self.0.get_mut(path) {
                *answer = Err(why);
            }
        }
    }

    /// The worst it has for a file of the folder: an engine opens all of a model or none.
    pub(super) fn of_folder(&self, contents: &Contents) -> Pair {
        contents.to_lose().map(|file| self.of_file(file)).max().unwrap_or(Pair::There)
    }
}

/// One round of questions about the copies of a shelf.
pub(super) struct Round<'a> {
    models: &'a ModelFetcher,
    /// When its time is out, by the monotonic clock.
    until: f64,
    /// Whether whoever asks still wants to know.
    go_on: &'a dyn Fn() -> bool,
    /// Whether nobody answers: the rest is not asked then.
    is_silent: Cell<bool>,
    /// How the folder of the shelf stands to the libraries, once somebody had to know.
    stands: Cell<Option<Stands>>,
}

impl<'a> Round<'a> {
    /// `seconds`: how long all of its questions together may take.
    pub(super) fn new(models: &'a ModelFetcher, seconds: f64, go_on: &'a dyn Fn() -> bool) -> Self {
        let until = models.clock.monotonic() + seconds;
        Self { models, until, go_on, is_silent: Cell::new(false), stands: Cell::new(None) }
    }

    fn goes_on(&self) -> bool {
        !self.is_silent.get() && (self.go_on)() && self.models.clock.monotonic() < self.until
    }

    /// Whether the files of the shelf's folder are copies, and not the library's own; else why nothing of it goes, whatever was said of its files. Asked once, and only when something is about to go:
    /// the controller looks through all of its libraries for the answer.
    pub(super) fn is_of_copies(&self) -> Result<(), Pair> {
        let look = || match self.goes_on() {
            true => self.models.stands(&self.models.cache_dir(), &|| self.goes_on()),
            false => Stands::Unsaid,
        };
        let stands = self.stands.get().unwrap_or_else(look);
        self.stands.set(Some(stands));
        match stands {
            Stands::Apart | Stands::HoldsLibrary => Ok(()),
            Stands::InLibrary => Err(Pair::Itself),
            Stands::Unsaid => Err(Pair::Unsaid),
        }
    }

    /// What the library has for each file of these copies.
    pub(super) fn pairs(&self, copies: Vec<PathBuf>) -> Pairs {
        let mut said = BTreeMap::new();
        // One that was named twice, by itself and with its model, is asked about once.
        for path in BTreeSet::from_iter(copies) {
            let named = ModelFetcher::own_name(&path);
            if path.is_dir() {
                said.extend(self.folder(&path, &named));
            } else {
                let stamp = Stamp::of(&path);
                // absent-ok: one that is gone by now has no bytes, and nothing goes with it.
                let bytes = stamp.map_or(0, Stamp::bytes);
                let pair = self.replacement(&Asked { named: &named, lies: &path, bytes });
                said.insert(path, (stamp, pair));
            }
        }
        // An engine opens every part of a model or none, so each part shares the worst refusal.
        let of_all = |path: &Path| {
            let parts = self.models.splits.whole_of(&path.to_string_lossy());
            parts.iter().filter_map(|part| said.get(Path::new(part))?.1.as_ref().err()).copied().max()
        };
        let refused: Vec<_> = said.keys().filter_map(|path| Some((path.clone(), of_all(path)?))).collect();
        for (path, why) in refused {
            if let Some((_, answer)) = said.get_mut(&path) {
                *answer = Err(why);
            }
        }
        Pairs(said)
    }

    /// The library's file that stands for `copy`, or why there is none. By this one rule every file goes that nobody named, is left behind or is written over, whoever asks.
    fn stands(&self, copy: &Asked<'_>) -> Result<LibraryFile, Pair> {
        if !self.goes_on() {
            return Err(Pair::Unsaid);
        }
        let given = self.models.given(copy, &|| self.goes_on());
        self.is_silent.set(matches!(given, Given::Silence));
        match given {
            Given::Stands(file) => Ok(file),
            Given::Other => Err(Pair::Other),
            Given::Written => Err(Pair::Written),
            Given::Nothing => Err(Pair::Lacking),
            Given::NoWord | Given::Silence => Err(Pair::Unsaid),
        }
    }

    /// A file or link may displace a copy only on a shelf separate from the library.
    pub(super) fn replacement(&self, copy: &Asked<'_>) -> Result<LibraryFile, Pair> {
        let file = self.stands(copy)?;
        self.is_of_copies()?;
        Ok(file)
    }

    /// The library's file that may take the place of the copy at `named`, of `bytes`.
    pub(super) fn standing(&self, named: &Path, bytes: u64) -> Result<LibraryFile, Pair> {
        self.stands(&Asked { named, lies: named, bytes })
    }

    /// The library's listing of the model folder this shelf keeps at `named`.
    pub(super) fn listing(&self, named: &Path) -> Result<Value, Pair> {
        if !self.goes_on() {
            return Err(Pair::Unsaid);
        }
        self.models.folder_there(named, &|| self.goes_on()).map_err(|given| {
            self.is_silent.set(matches!(given, Given::Silence));
            if matches!(given, Given::Nothing) { Pair::Lacking } else { Pair::Unsaid }
        })
    }

    /// What it has for the files of the model folder at `root`, which it knows by `named`: each is asked about as any other copy is. Its listing of the folder comes first: it says which of them are
    /// there at all, and whether a machine may have the folder. The first file it cannot bring again keeps all of it, and nothing is asked about the rest.
    fn folder(&self, root: &Path, named: &Path) -> Vec<(PathBuf, Answer)> {
        let contents = Contents::of(self.models, root);
        let files: Vec<_> = contents.to_lose().filter_map(|path| Some((path, Stamp::of(path)?))).collect();
        // With no file in it there is nothing to ask.
        if files.is_empty() {
            return Vec::new();
        }
        let there = self.listing(named).and_then(|listing| ModelFetcher::files_listed(&listing).ok_or(Pair::Unsaid));
        let mut said = Vec::new();
        for (path, stamp) in files {
            let pair = match (&there, path.strip_prefix(root)) {
                (Ok(there), Ok(rel)) if there.contains_key(&*rel.to_string_lossy()) => {
                    self.replacement(&Asked { named: &named.join(rel), lies: path, bytes: stamp.bytes() })
                }
                (Ok(_), Ok(_)) => Err(Pair::Lacking),
                (Err(why), _) => Err(*why),
                (_, Err(_)) => Err(Pair::Unsaid),
            };
            let refused = pair.is_err();
            said.push((path.clone(), (Some(stamp), pair)));
            if refused {
                break;
            }
        }
        said
    }
}

impl ModelFetcher {
    /// How long the library is asked about the copies of one clearing, in seconds, all the questions together. A controller of before waits 30 for the answer
    /// to a clearing, and a person waits with it.
    pub(super) const ASKED_FOR: f64 = 25.0;

    /// When that time is out for what a person asks now, by the monotonic clock: for the folder and for every copy in it together.
    pub(super) fn asked_until(&self) -> f64 {
        self.clock.monotonic() + Self::ASKED_FOR
    }

    /// What the library has for these copies, each asked about once, in so many `seconds`. Nothing may be locked meanwhile: a library that is silent takes all the time there is.
    pub(super) fn pairs_of(&self, copies: Vec<PathBuf>, seconds: f64) -> Pairs {
        Round::new(self, seconds, &|| true).pairs(copies)
    }

    /// The files of a folder's listing, each with its bytes; `None`: it is no listing.
    pub(super) fn files_listed(listing: &Value) -> Option<BTreeMap<String, u64>> {
        listing
            .get("files")?
            .as_array()?
            .iter()
            .map(|file| Some((Coerce::text(file.get("path")), file.get("size")?.as_u64()?)))
            .collect()
    }
}
