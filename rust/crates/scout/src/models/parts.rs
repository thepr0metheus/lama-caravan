//! A model in parts is one model (issue #763). An engine opens every part of it or none, so what is left of one with a part gone only takes the room.
//! The parts no library has go together or stay together, by whatever is known of any part that lies here. A part the library has goes by itself, as any
//! other copy of what it has: the next start brings it again. One that only begins as the library's file does is not known to be that yet, so it is
//! read to its end before the others go.

use super::member::{Goes, Member};
use super::recovery::Candidate;
use super::{Patience, Space};
use rules::Unpaired;
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::PathBuf;

/// What goes at once: one copy, or all the parts of a model that the library cannot bring again.
pub(super) struct Model<'a> {
    parts: Vec<Candidate<'a>>,
    /// The names of its other parts, each with the copy of it that goes by itself, as it was judged. `None`: no such copy is known.
    others: BTreeMap<PathBuf, Option<Member>>,
}

impl<'a> Model<'a> {
    /// The models of these copies in the order they go: first what never came whole, then what the library replaced or lost, and then the longest not
    /// run. A model ran when the last run part of it did.
    pub(super) fn sorted(copies: Vec<Candidate<'a>>) -> Vec<Self> {
        let (apart, together): (Vec<_>, Vec<_>) = copies.into_iter().partition(Candidate::goes_by_itself);
        let known: BTreeMap<_, _> = apart.iter().filter_map(|copy| Some((copy.path.clone(), copy.one_file()?.clone()))).collect();
        let mut whole = BTreeMap::<_, BTreeMap<_, _>>::new();
        for copy in together {
            whole.entry(copy.whole_model()).or_default().insert(copy.path.clone(), copy);
        }
        let together = whole.into_iter().map(|(names, parts)| {
            let others = names.into_iter().filter(|name| !parts.contains_key(name));
            Self {
                others: others.map(|name| (name.clone(), known.get(&name).cloned())).collect(),
                parts: parts.into_values().collect(),
            }
        });
        let mut models: Vec<_> =
            apart.into_iter().map(|copy| Self { parts: vec![copy], others: BTreeMap::new() }).chain(together).collect();
        models.sort_by_cached_key(|model| {
            (model.goes(), model.parts.iter().map(|copy| copy.last).max(), model.parts.first().map(|copy| copy.path.clone()))
        });
        models
    }

    pub(super) fn parts(&self) -> &[Candidate<'a>] {
        &self.parts
    }

    pub(super) fn into_parts(self) -> Vec<Candidate<'a>> {
        self.parts
    }

    pub(super) fn bytes(&self) -> u128 {
        self.parts.iter().map(|copy| u128::from(copy.bytes)).sum()
    }

    /// Why it goes, by what is known of it now; `None`: a part of it stays, and so does all of it.
    pub(super) fn goes(&self) -> Option<Goes> {
        self.parts.iter().map(Candidate::goes).min().flatten()
    }

    /// Whether it stays only until the library answers.
    pub(super) fn is_open(&self) -> bool {
        self.parts.iter().any(Candidate::is_open) && self.parts.iter().all(|copy| copy.is_open() || copy.goes().is_some())
    }

    /// Whether every part of it is as it was judged, and nobody needs one.
    pub(super) fn still_safe(&self, disk: &Space, protected: &BTreeSet<PathBuf>) -> bool {
        self.parts.iter().all(|copy| copy.still_safe(disk, protected)) && !self.is_kept_by_another(protected)
    }

    /// Whether another part of it keeps it: one that somebody needs, or that lies here and cannot be brought again as it is.
    pub(super) fn is_kept_by_another(&self, protected: &BTreeSet<PathBuf>) -> bool {
        // All of them lie in one folder of one shelf.
        let is_wanted = |path| self.parts.first().is_some_and(|copy| copy.shelf.models.is_wanted(path, protected));
        self.others.iter().any(|(path, known)| {
            let lies_here = path.symlink_metadata().map_or_else(|error| error.kind() != ErrorKind::NotFound, |_| true);
            is_wanted(path) || (lies_here && !known.as_ref().is_some_and(Member::unchanged))
        })
    }

    /// The bytes of it that may yet go, once the library says what it did not say: all of them, or those of a part that may turn out to be the
    /// library's own.
    pub(super) fn open(&self, disk: &Space, protected: &BTreeSet<PathBuf>) -> u128 {
        let all = self.is_open() && self.still_safe(disk, protected);
        let may_go = |copy: &&Candidate<'_>| all || (copy.is_open() && copy.still_safe(disk, protected));
        self.parts.iter().filter(may_go).map(|copy| u128::from(copy.bytes)).sum()
    }

    /// Reads to its end one copy that is only known to begin as the library's file does, where what goes hangs on it: one of `going`, or another part
    /// of a model among them, which may turn out to keep it. False: there is none.
    pub(super) fn read_on(going: &mut [Self], staying: &mut [Self], patience: &Patience<'_>) -> Result<bool, String> {
        let others: BTreeSet<_> = going.iter().flat_map(|model| model.others.keys().cloned()).collect();
        let of_them = staying.iter_mut().flat_map(|model| &mut model.parts).filter(|copy| others.contains(&copy.path));
        for copy in going.iter_mut().flat_map(|model| &mut model.parts).chain(of_them) {
            if copy.prove(patience)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Asks the library about it once more, up to the first part that stays now; false when nobody answers.
    pub(super) fn ask_again(&mut self, patience: &Patience<'_>) -> Result<bool, String> {
        for copy in &mut self.parts {
            if !copy.ask_again(patience)? {
                return Ok(false);
            }
            if copy.goes().is_none() {
                break;
            }
        }
        Ok(true)
    }

    /// What a list says of `copy`, a part of it without a pair, and the assemblies it stays for: its own word, but where another part keeps it.
    pub(super) fn word_on<'c>(&'c self, copy: &'c Candidate<'a>) -> Option<(Unpaired, &'c [String])> {
        let own = copy.alone()?;
        if copy.goes().is_none() || self.goes().is_some() {
            return Some((own.word, &own.needed_by));
        }
        let needed = self.parts.iter().filter_map(Candidate::alone).find(|alone| alone.word == Unpaired::Needed);
        Some(needed.map_or((Unpaired::Unknown, &[]), |alone| (alone.word, &alone.needed_by)))
    }
}
