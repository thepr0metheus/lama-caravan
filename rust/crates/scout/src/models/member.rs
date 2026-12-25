//! One file of a copy here, and what is known of it against the library (issue #763): the same bytes, another file under its name, no file at all, or
//! nothing anybody can tell. Its mark, written down as it came or was compared, says it without a byte read.
use super::comparison::{Comparison, Likeness};
use super::pair::{LibraryFile, Said};
use super::{ModelFetcher, Patience};
use rules::{StorePath, Unpaired};
use serde_json::{Map, Value, json};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl ModelFetcher {
    const RECEIPTS: &'static str = "modelDownloadSources";

    pub(super) fn identity(path: &Path) -> Option<Value> {
        Self::stamp(&path.symlink_metadata().ok()?)
    }

    pub(super) fn stamp(m: &fs::Metadata) -> Option<Value> {
        (m.is_file() && m.nlink() == 1 && m.len() > 0)
            .then(|| json!([m.dev(), m.ino(), m.len(), m.ctime(), m.ctime_nsec(), m.mtime(), m.mtime_nsec()]))
    }

    /// Whether the file of the stamp `then` was written into, or another took its place, by the stamp `now`: its number, its size or its time of
    /// writing is another. The number of its disk and the time its rights changed say nothing of its bytes.
    fn rewritten(then: &Value, now: &Value) -> bool {
        const OF_ITS_BYTES: [usize; 4] = [1, 2, 5, 6];
        OF_ITS_BYTES.into_iter().any(|at| then.get(at) != now.get(at))
    }

    /// The copy at `path` is the library's file of this mark, as long as its stamp is this one. `None`: nothing is known any more of what lies
    /// there, or under it.
    pub(super) fn remember_source(&self, path: &Path, proof: Option<(String, Value)>) {
        let Some(key) = path.to_str() else { return };
        let of_it = |name: &String| StorePath::lies_in(name, key);
        let receipt = proof.map(|(mark, local)| json!({"source": mark, "local": local}));
        let says_so = |doc: &Map<String, Value>| {
            let marks = doc.get(Self::RECEIPTS).and_then(Value::as_object);
            match &receipt {
                Some(receipt) => marks.and_then(|marks| marks.get(key)) == Some(receipt),
                None => !marks.is_some_and(|marks| marks.keys().any(of_it)),
            }
        };
        if self.state.read(says_so) {
            return;
        }
        self.state.change(|doc| {
            if let Some(marks) = doc.entry(Self::RECEIPTS).or_insert_with(|| json!({})).as_object_mut() {
                marks.retain(|name, _| !of_it(name));
                marks.extend(receipt.map(|receipt| (key.to_string(), receipt)));
            }
        });
    }
}

/// What is known of a copy against the library.
#[derive(Clone)]
enum Standing {
    /// The library has the very same bytes: the copy can be brought again.
    Same(LibraryFile),
    /// It has a file of the same name and size that begins the same; the word is on a copy that turns out another.
    Alike(LibraryFile, Unpaired),
    /// The copy has no pair there.
    Unpaired(Alone),
    /// The library has yet to say: it was not asked, or its answer did not come.
    Open,
    /// Nobody can tell: what the library says of it is no help.
    Unknown,
}

/// A copy without a pair in the library.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Alone {
    /// The file that lies there under its name; `None`: no library has one.
    pub(super) instead: Option<LibraryFile>,
    /// What the copy may do.
    pub(super) word: Unpaired,
    /// The assemblies it stays for, each "host:cell".
    pub(super) needed_by: Vec<String>,
}

impl Alone {
    /// Why the copy goes by it; `None`: it stays, for good or until the controller lets such copies go.
    pub(super) fn goes(&self) -> Option<Goes> {
        (self.word == Unpaired::GoesFirst).then_some(if self.instead.is_some() { Goes::Replaced } else { Goes::Lost })
    }

    /// How much it says of a copy of many files when none of them keeps it: one no library has says more than one that lies elsewhere in a
    /// library, for the models of a family share their small files, and that more than one with another in its place.
    pub(super) fn weight(&self) -> u8 {
        match (&self.instead, self.word) {
            (None, Unpaired::Moved) => 1,
            (None, _) => 2,
            (Some(_), _) => 0,
        }
    }
}

/// Why a copy goes, in the order the copies go.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Goes {
    /// It never came whole, and nobody brings it or waits for it.
    Halfway,
    /// The library has another file under its name.
    Replaced,
    /// No library has the file, and no assembly reads it.
    Lost,
    /// The library has the same file: the next start brings it again.
    Again,
}

impl Goes {
    /// Its word in an estimate; `None` for an ordinary copy.
    pub(super) const fn word(self) -> Option<&'static str> {
        match self {
            Self::Halfway => Some("partial"),
            Self::Replaced => Some("other"),
            Self::Lost => Some("gone"),
            Self::Again => None,
        }
    }

    /// Why, for the journal.
    pub(super) const fn words(self) -> &'static str {
        match self {
            Self::Halfway => "an unfinished copy nobody brings any more",
            Self::Replaced => "the library has another file under its name",
            Self::Lost => "no library has it, and no assembly reads it",
            Self::Again => "the library has the same file",
        }
    }
}

/// One file of a copy, as it lies here.
#[derive(Clone)]
pub(super) struct Member {
    pub(super) path: PathBuf,
    local: Value,
    bytes: u64,
    standing: Standing,
}

/// The same file, unchanged.
impl PartialEq for Member {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path && self.local == other.local
    }
}

impl Member {
    pub(super) fn new(path: PathBuf) -> Option<Self> {
        let local = ModelFetcher::identity(&path)?;
        Some(Self { bytes: path.symlink_metadata().ok()?.len(), local, path, standing: Standing::Open })
    }

    /// What there is to say of it when it has no pair.
    pub(super) fn alone(&self) -> Option<&Alone> {
        match &self.standing {
            Standing::Unpaired(alone) => Some(alone),
            _ => None,
        }
    }

    /// Whether its copy stays whatever is said of the other files: an assembly reads this one, or nobody can tell of it.
    pub(super) fn keeps(&self) -> bool {
        match &self.standing {
            Standing::Unpaired(alone) => matches!(alone.word, Unpaired::Needed | Unpaired::Unknown),
            Standing::Open | Standing::Unknown => true,
            Standing::Same(_) | Standing::Alike(..) => false,
        }
    }

    /// Whether the library has yet to say what may become of it.
    pub(super) fn is_open(&self) -> bool {
        matches!(self.standing, Standing::Open)
    }

    /// Whether it passes for the library's file by its beginning alone: nobody read the rest.
    pub(super) fn only_begun(&self) -> bool {
        matches!(self.standing, Standing::Alike(..))
    }

    /// The mark it came with, and its stamp then.
    fn receipt(&self, models: &ModelFetcher) -> Option<Value> {
        let key = self.path.to_str()?;
        models.state.read(|doc| doc.get(ModelFetcher::RECEIPTS)?.get(key).cloned())
    }

    /// Whether somebody wrote into it since it came with this receipt: what it is now is theirs to say, whatever the library has.
    fn is_theirs(&self, receipt: Option<&Value>) -> bool {
        receipt.is_some_and(|came| came.get("local").is_none_or(|local| ModelFetcher::rewritten(local, &self.local)))
    }

    /// What the library said of it holds no more.
    pub(super) fn unsay(&mut self, models: &ModelFetcher) {
        self.standing = if self.is_theirs(self.receipt(models).as_ref()) { Standing::Unknown } else { Standing::Open };
    }

    /// Asks what the library has for it; false when nobody answers. The mark tells the same file at once; without it the first bytes tell most
    /// others.
    pub(super) fn look(&mut self, models: &Arc<ModelFetcher>, go_on: &dyn Fn() -> bool) -> bool {
        let receipt = self.receipt(models);
        if self.is_theirs(receipt.as_ref()) {
            self.standing = Standing::Unknown;
            return true;
        }
        let came_as = receipt.as_ref().map(|receipt| (receipt.get("source"), receipt.get("local")));
        self.standing = match models.pair_of(&self.path, self.bytes, go_on) {
            Said::Silence => return false,
            Said::Failed => Standing::Open,
            Said::NoWord => Standing::Unknown,
            Said::Nowhere(word, needed_by) => Standing::Unpaired(Alone { instead: None, word, needed_by }),
            Said::There(file, word) if file.bytes != self.bytes => Self::replaced(file, word),
            Said::There(file, _) if came_as == Some((Some(&json!(file.mark)), Some(&self.local))) => Standing::Same(file),
            Said::There(file, word) => match self.against(models, &file).begun(go_on) {
                Some(Likeness::Same) => Standing::Same(file),
                Some(Likeness::BeginsTheSame) => Standing::Alike(file, word),
                Some(Likeness::Different) => Self::replaced(file, word),
                None => Standing::Open,
            },
        };
        true
    }

    fn replaced(file: LibraryFile, word: Unpaired) -> Standing {
        Standing::Unpaired(Alone { instead: Some(file), word, needed_by: Vec::new() })
    }

    fn against(&self, models: &Arc<ModelFetcher>, file: &LibraryFile) -> Comparison {
        Comparison::new(models.clone(), self.path.clone(), self.local.clone(), file.clone())
    }

    /// Reads the rest, where only the first bytes are known to be the same.
    pub(super) fn prove(&mut self, models: &Arc<ModelFetcher>, patience: &Patience<'_>) -> Result<(), String> {
        if let Standing::Alike(file, word) = &self.standing {
            self.standing = match self.against(models, file).verified(patience)? {
                Some(true) => Standing::Same(file.clone()),
                Some(false) => Self::replaced(file.clone(), *word),
                None => Standing::Open,
            };
        }
        Ok(())
    }

    /// Asks the library once more, as the copy is about to go; false when nobody answers. Whatever it says now that it did not say before keeps the
    /// copy.
    pub(super) fn ask_again(&mut self, models: &ModelFetcher, go_on: &dyn Fn() -> bool) -> bool {
        let said = models.pair_of(&self.path, self.bytes, go_on);
        let the_same = match (&said, &self.standing) {
            (Said::There(now, _), Standing::Same(file)) => now == file,
            (Said::There(now, word), Standing::Unpaired(before)) => before.instead.as_ref() == Some(now) && *word == before.word,
            (Said::Nowhere(word, _), Standing::Unpaired(before)) => before.instead.is_none() && *word == before.word,
            _ => false,
        };
        match said {
            _ if the_same => {}
            Said::Silence => return false,
            Said::Failed => self.standing = Standing::Open,
            _ => self.standing = Standing::Unknown,
        }
        true
    }

    /// Writes down the mark a comparison found it by: the next look reads nothing of it.
    pub(super) fn write_down(&self, models: &ModelFetcher) {
        if let Standing::Same(file) = &self.standing {
            models.remember_source(&self.path, Some((file.mark.clone(), self.local.clone())));
        }
    }

    pub(super) fn unchanged(&self) -> bool {
        ModelFetcher::identity(&self.path).as_ref() == Some(&self.local)
    }

    /// Whether it is the file that one was, by whatever name, and nobody wrote into it since.
    pub(super) fn is_still(&self, then: &Self) -> bool {
        !ModelFetcher::rewritten(&then.local, &self.local)
    }
}
