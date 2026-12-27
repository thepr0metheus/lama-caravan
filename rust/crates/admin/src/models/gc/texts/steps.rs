//! The steps up of a text (#763): `/m/M/b/../a` says the folder `/m/M/a` too. What a step leads to is told by the words before it, and from a link of a
//! library by where that leads (#768). A shell's own `cd` goes by the words, a system opens a path by the links, and nobody here knows which of them a
//! start is: so a text says both.
//!
//! A link may be said by an end of its path alone (#787): behind a folder nobody says, `$DIR/far/../maker`, and from the one the build goes to work in,
//! `cd /mnt/models/oak && serve far/../maker`. The step was taken by the words, and the model it leads to was nobody's.

use super::spot::Spot;
use super::{BuildTexts, Unsaid};
use crate::models::gc::shelf::Shelf;
use std::collections::BTreeSet;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

impl BuildTexts {
    /// The most steps up taken in one text. No command says so many, and each is one more copy of the text (`stepping_up`): a saved text of nothing but
    /// steps would fill the memory at every look at the library. One with more is not read at all, and its build needs every file (#763).
    pub(super) const STEPS: usize = 256;
    /// A step up, as `plain` leaves it.
    pub(super) const UP: &'static str = "/..";

    /// `texts`, each on its own line and beside itself with the steps up in it taken: by its words and, where a `shelf` tells its links, as a system takes them.
    /// None where the second come to more than `Unsaid::ROOM`, as in a library with hundreds of links of the one name a text says many times over: the build
    /// needs every file then.
    pub(super) fn stepped(texts: &[String], shelf: Option<&Shelf>) -> Option<String> {
        let works_in: Vec<&str> = texts.iter().flat_map(|text| Unsaid::goes_to(text)).collect();
        let (mut said, mut room) = (BTreeSet::new(), Unsaid::ROOM);
        for text in texts {
            said.extend(Self::stepping_up(text.clone()));
            let shelf = shelf.filter(|_| text.contains(Self::UP));
            for taken in shelf.into_iter().flat_map(|shelf| Self::stepping_over_links(text, &works_in, shelf)) {
                room = room.checked_sub(taken.len())?;
                said.insert(taken);
            }
        }
        Some(said.into_iter().collect::<Vec<_>>().join("\n"))
    }

    /// `text`, and the same with one step up more taken in it each time. Beside the text and not in place of it: a file said behind a step up is looked for in
    /// any folder (`Spot::in_any_folder`), for the folder left may be a link nobody here knows.
    pub(super) fn stepping_up(text: String) -> impl Iterator<Item = String> {
        std::iter::successors(Some(text), |said| {
            let (before, after) = said.split_once(Self::UP)?;
            Some(format!("{}{after}", Self::above(before)))
        })
    }

    /// What `text` says where its steps are taken over the links of `shelf`: a link said by its whole path, and one said by an end of it. The second is told by
    /// its path from the library's root then, behind an empty folder: nobody takes that path for the end of another one.
    fn stepping_over_links<'said>(
        text: &'said str,
        works_in: &'said [&'said str],
        shelf: &'said Shelf,
    ) -> impl Iterator<Item = String> + 'said {
        let by_an_end = Self::stepping_up(text.to_string()).flat_map(move |said| {
            let steps = said.split_once(Self::UP).map(|(before, after)| {
                let told = shelf.above_by_an_end(before, |before, folder| Self::may_go_on_in(before, folder, works_in));
                let from_the_root = |above: &str| if above.is_empty() { "/" } else { "//" };
                told.iter().map(|(before, above)| format!("{before}{}{above}{after}", from_the_root(above))).collect::<Vec<_>>()
            });
            steps.into_iter().flatten()
        });
        [text.to_string()].into_iter().chain(by_an_end).flat_map(move |said| Self::over_links(said, shelf))
    }

    /// `said`, and the same with one step up more taken in it each time: from a link of `shelf`, to the folder above each place the link leads to; from any other
    /// folder, by the words.
    fn over_links(said: String, shelf: &Shelf) -> impl Iterator<Item = String> {
        let mut ahead = vec![said];
        std::iter::from_fn(move || {
            let said = ahead.pop()?;
            if let Some((before, after)) = said.split_once(Self::UP) {
                let mut folders = shelf.above(before);
                if folders.is_empty() {
                    folders.insert(Self::above(before).to_string());
                }
                ahead.extend(folders.iter().map(|above| format!("{above}{after}")));
            }
            Some(said)
        })
    }

    /// Whether a path said right behind `before` may go on in `folder` of a library: nobody says the folder before it, or it is said from the one the build goes
    /// to work in, `x/..` and `./x/..` alike.
    fn may_go_on_in(before: &str, folder: &str, works_in: &[&str]) -> bool {
        let begins = |before: &str| Spot { before, after: "" }.begins();
        if before.ends_with(Spot::CLOSED) {
            return true;
        }
        if begins(before) || before.strip_suffix("./").is_some_and(begins) {
            return works_in.iter().any(|place| Unsaid::may_be(place, folder));
        }
        Spot { before, after: "" }.in_any_folder()
    }

    /// What is said above the last folder of `before`.
    fn above(before: &str) -> &str {
        // absent-ok: the first folder of a text has none said above it, and the steps after it are taken all the same.
        before.rsplit_once('/').map_or("", |(above, _)| above)
    }
}
