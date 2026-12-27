//! What the texts of a build are asked about: a path of the library, and which words count as said of it. The lists take every word that may mean it; a rename
//! and a deletion, some of them (#768).

use super::{BuildTexts, Spot};
use crate::models::gc::shelf::Shelf;
use std::rc::Rc;

/// A path of the library as the texts are asked for it (`BuildTexts::plain`): every text is asked for each row of a list, and the row is made plain once.
#[derive(Debug)]
pub(in crate::models::gc) struct Sought {
    pub(super) rel: String,
    /// Whether words that say the name alone, with no folder before it, do not count: they stay as true after a rename that leaves the name.
    pub(super) keeps_its_name: bool,
    /// What stays when it goes; none where nobody asks that, and any words that may mean it count.
    rest: Option<Rest>,
}

/// What stays of the library when a path goes from it.
#[derive(Debug, Clone)]
pub(in crate::models::gc) struct Rest {
    pub(in crate::models::gc) shelf: Rc<Shelf>,
    /// Every path that goes, as `plain` writes it (`Shelf::ways_here`).
    pub(in crate::models::gc) gone: Rc<Vec<String>>,
}

impl Sought {
    pub(in crate::models::gc) fn of(rel: &str) -> Self {
        Self { rel: BuildTexts::plain(rel), keeps_its_name: false, rest: None }
    }

    /// The same as a rename asks for it, which leaves the file's name where `keeps` (`ModelGc::left_behind`).
    pub(in crate::models::gc) fn keeping_its_name(self, keeps: bool) -> Self {
        Self { keeps_its_name: keeps, ..self }
    }

    /// The same as a deletion asks who loses it for good: words that may as well mean something of the `rest` count for nothing (`Owners::for_good`).
    pub(in crate::models::gc) fn but_for(self, rest: Option<Rest>) -> Self {
        Self { rest, ..self }
    }

    /// Whether `end`, said for the end of `whole`, its path or a folder's around it, counts as words about it.
    pub(super) fn is_meant(&self, whole: &str, end: &str) -> bool {
        self.rest.as_ref().is_none_or(|Rest { shelf, gone }| !shelf.has_another(whole, end, gone))
    }

    /// Whether `path`, its own or a folder's around it, said at `spot` from the library's root, counts as words about it: two names tell it, and so does one
    /// behind a folder somebody says. One name behind any other, or behind none, is no more than the end of a path.
    pub(super) fn is_told(&self, path: &str, spot: &Spot) -> bool {
        path.contains('/') || !spot.begins() && !spot.in_any_folder() || self.is_meant(path, path)
    }
}
