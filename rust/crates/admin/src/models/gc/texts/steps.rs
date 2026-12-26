//! The steps up of a text (#763): `/m/M/b/../a` says the folder `/m/M/a` too. What a step leads to is told by the words before it, and from a link of the
//! library by where that leads (#768). A shell's own `cd` goes by the words, a system opens a path by the links, and nobody here knows which of them a
//! start is: so a text says both.

use super::BuildTexts;
use crate::models::gc::shelf::Shelf;

impl BuildTexts {
    /// The most steps up taken in one text. No command says so many, and each is one more copy of the text (`stepping_up`): a saved text of nothing but
    /// steps would fill the memory at every look at the library. One with more is not read at all, and its build needs every file (#763).
    pub(super) const STEPS: usize = 256;
    /// A step up, as `plain` leaves it.
    pub(super) const UP: &'static str = "/..";

    /// `text`, and the same with one step up more taken in it each time. Beside the text and not in place of it: a file said behind a step up is looked for in
    /// any folder (`Spot::in_any_folder`), for the folder left may be a link nobody here knows.
    pub(super) fn stepping_up(text: String) -> impl Iterator<Item = String> {
        Self::steps_up(text, |before| Self::above(before).to_string())
    }

    /// The same as a system takes them: from a link of `shelf` a step leads to the folder above the place the link leads to. Those alone that say another path
    /// than `stepping_up` does.
    pub(super) fn stepping_over_links(text: &str, shelf: &Shelf) -> Vec<String> {
        if !text.contains(Self::UP) {
            return Vec::new();
        }
        let above = |before: &str| shelf.above(before).unwrap_or_else(|| Self::above(before).to_string());
        let taken = Self::steps_up(text.to_string(), above).zip(Self::stepping_up(text.to_string()));
        taken.filter(|(by_links, by_words)| by_links != by_words).map(|(by_links, _)| by_links).collect()
    }

    /// `text` with its steps taken, `above` telling the folder each leads to from what is said before it.
    fn steps_up(text: String, above: impl Fn(&str) -> String) -> impl Iterator<Item = String> {
        std::iter::successors(Some(text), move |said| {
            let (before, after) = said.split_once(Self::UP)?;
            Some(format!("{}{after}", above(before)))
        })
    }

    /// What is said above the last folder of `before`.
    fn above(before: &str) -> &str {
        // absent-ok: the first folder of a text has none said above it, and the steps after it are taken all the same.
        before.rsplit_once('/').map_or("", |(above, _)| above)
    }
}
