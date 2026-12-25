//! A model no library has, on its way out (issue #763). Whether an assembly needs it the controller alone can say, and what it says is as old as its
//! answer: an assembly saved while that is on its way would name a file that goes the next moment. So the copy goes from under its name first, and the
//! last question is asked then. An assembly saved before the answer is seen by it, and the name comes back; one saved after it names no file any more.
//!
//! A copy that stands aside is this scout's as before, by its other name on the record. Whoever comes to need it takes its name back and waits for
//! nothing (`reserve_until`), and a scout that ended meanwhile gives it back as it starts. A copy whose file the library has goes from its own place: no
//! assembly is asked about for it, and the next start brings the file again.

use super::member::Goes;
use super::parts::Model;
use super::recovery::Candidate;
use super::reservations::NoRoom;
use super::{ModelFetcher, Patience, Resolved, Space};
use crate::log::Log;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A model about to go. Whatever ends it before it went gives the names back.
pub(super) struct Leaving<'a> {
    model: Model<'a>,
    /// Its copies as they stand aside; none of a model that goes from its own place.
    aside: Vec<Candidate<'a>>,
}

impl<'a> Leaving<'a> {
    /// This model on its way. `None`: it is not what was judged any more, somebody needs it, or the other names cannot be written down.
    pub(super) fn of(model: Model<'a>, disk: &Space, protected: &dyn Fn() -> BTreeSet<PathBuf>) -> Option<Self> {
        let mut leaving = Self { model, aside: Vec::new() };
        if leaving.model.goes() == Some(Goes::Lost) {
            if !leaving.is_as_judged(disk, &protected()) {
                return None;
            }
            for copy in leaving.model.parts() {
                let place = Aside::place_of(&copy.path)?;
                if !copy.shelf.models.downloaded.rename(&copy.path, &place) {
                    return None;
                }
                leaving.aside.push(copy.lying_at(place, disk, &BTreeSet::new())?);
            }
        }
        Some(leaving)
    }

    /// Asks the library about it once more, up to the first part that stays now; false when nobody answers.
    pub(super) fn ask_again(&mut self, patience: &Patience<'_>) -> Result<bool, String> {
        self.model.ask_again(patience)
    }

    /// Whether it goes, by what is known of it now.
    pub(super) fn goes(&self) -> bool {
        self.model.goes().is_some()
    }

    /// Whether it stays only until the library answers.
    pub(super) fn is_open(&self) -> bool {
        self.model.is_open()
    }

    /// The files it is of, by their own names.
    pub(super) fn files(&self) -> impl Iterator<Item = PathBuf> {
        self.model.parts().iter().map(|copy| Resolved::of(&copy.path))
    }

    /// Its copies where they lie now.
    fn copies(&self) -> &[Candidate<'a>] {
        if self.aside.is_empty() { self.model.parts() } else { &self.aside }
    }

    /// Whether every copy of it lies where it was put, as it was judged, and nobody needs any part of the model.
    fn is_as_judged(&self, disk: &Space, protected: &BTreeSet<PathBuf>) -> bool {
        self.copies().iter().all(|copy| copy.is_as_judged(disk, protected)) && !self.model.is_kept_by_another(protected)
    }

    /// The same once more, in less time.
    fn still_safe(&self, disk: &Space, protected: &BTreeSet<PathBuf>) -> bool {
        self.copies().iter().all(|copy| copy.still_safe(disk, protected)) && !self.model.is_kept_by_another(protected)
    }

    /// Deletes all of it, if it may still go and its bytes are lacking, as `is_needed` says of them. That is asked once: with a part of it gone the
    /// rest is of no use to anybody.
    pub(super) fn remove(
        self,
        disk: &Space,
        protected: &dyn Fn() -> BTreeSet<PathBuf>,
        is_needed: impl FnOnce(u128) -> Result<bool, NoRoom>,
    ) -> Result<(), NoRoom> {
        let Some(why) = self.model.goes() else { return Ok(()) };
        if !self.is_as_judged(disk, &protected()) || !is_needed(self.model.bytes())? || !self.still_safe(disk, &protected()) {
            return Ok(());
        }
        for copy in self.copies() {
            if !copy.remove(why, protected) {
                break;
            }
        }
        Ok(())
    }
}

impl Drop for Leaving<'_> {
    fn drop(&mut self) {
        for copy in self.model.parts() {
            copy.shelf.models.back_in_place(|path| path == copy.path);
            copy.shelf.forget_figures();
        }
    }
}

/// The name a copy has while it stands aside.
pub(super) struct Aside;

impl Aside {
    /// Hidden, so that nobody takes it for a model. The ending stays the file's own: a clean-up goes by that.
    const PREFIX: &'static str = ".caravan-leaving-";

    /// Where the copy `path` stands aside: beside its own place.
    pub(super) fn place_of(path: &Path) -> Option<PathBuf> {
        Some(path.with_file_name(format!("{}{}", Self::PREFIX, path.file_name()?.to_str()?)))
    }

    /// The copy that stands aside at `place`, by its own name; `None`: that is no such place.
    pub(super) fn name_of(place: &Path) -> Option<PathBuf> {
        Some(place.with_file_name(place.file_name()?.to_str()?.strip_prefix(Self::PREFIX)?))
    }
}

impl ModelFetcher {
    /// Gives their names back to the copies that stand aside and are `asked` for. One whose name somebody took stays where it is, on the record.
    pub(super) fn back_in_place(&self, asked: impl Fn(&Path) -> bool) {
        // The files of a folder that is moving are brought by the names they had as it began.
        if self.relocation.is_moving() {
            return;
        }
        for place in self.downloaded.paths() {
            let Some(path) = Aside::name_of(&place).filter(|path| asked(path)) else { continue };
            if !self.downloaded.rename(&place, &path) && place.exists() {
                // A renaming that was broken off may have left the name on the record, and what lies there now is not the scout's.
                self.downloaded.forget(&path);
                Log::line(&format!(
                    "[llama-node] {}: {} did not get its name back and is {} for now",
                    self.shelf.named,
                    path.display(),
                    Self::name_of(&place)
                ));
            }
        }
    }
}
