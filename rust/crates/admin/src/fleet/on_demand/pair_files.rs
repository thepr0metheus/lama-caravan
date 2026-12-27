//! What the model files of the pairs of cards say of their models, as they were last read (#793). An engine of packs runs a model on two cards only where it
//! knows the model's architecture there, and that stands in the file. The rule of the cards (`GroupRules::mover`) is asked under the lock of the groups and the
//! document's, where nobody goes to a disk that may hang: it goes by what is kept here. The files are read before those locks, in one look for all the pairs
//! (`read_pairs`), which nobody waits for longer than a disk that answers needs. While the disk hangs the last word stands. Where there is none yet the pair is
//! not refused for it: its start reads the file itself, and waits for the disk (`CardHands::can_start`).

use super::OnDemandGroups;
use super::admission::Kept;
use super::disk_look::{DiskLook, Looked};
use crate::app::App;
use crate::fleet::ram_plan::train::Train;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The files of the pairs.
#[derive(Default)]
pub(super) struct PairFiles {
    pub(super) look: DiskLook<BTreeMap<String, String>>,
    known: Mutex<Known>,
}

/// What the last look that ended found.
#[derive(Default)]
struct Known {
    /// The architecture each file names, by the file; empty for one that is not here, or names none.
    archs: BTreeMap<String, String>,
    at: f64,
}

impl PairFiles {
    /// For so long nobody reads the same files again.
    const FRESH_SECONDS: f64 = 5.0;

    /// The architecture the model file `file` names; none where nobody has read it yet.
    pub(super) fn arch(&self, file: &str) -> Option<String> {
        self.known().archs.get(file).cloned()
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn were_just_read(&self, files: &BTreeSet<String>, now: f64) -> bool {
        let known = self.known();
        (0.0..=Self::FRESH_SECONDS).contains(&(now - known.at)) && files.iter().all(|file| known.archs.contains_key(file))
    }
}

impl OnDemandGroups<'_> {
    /// Reads the model files of the pairs the board keeps, and of `also`, the settings of a build it may keep next, where that was not just done. Whoever goes
    /// on to the rule of the cards does this before it has the groups or the document.
    pub(crate) fn read_pairs(&self, also: Option<&Value>) {
        #[cfg(test)]
        self.app.on_demand.forbid_a_look("OnDemandGroups::read_pairs");
        let mut files: BTreeSet<String> = self.app.admin.read(|doc| {
            let slots = Kept::of(doc).section("serverSlots").into_iter().flat_map(Map::values);
            slots.filter_map(|slot| Train::pair_file(self.app, slot.get("config")?)).collect()
        });
        files.extend(also.and_then(|config| Train::pair_file(self.app, config)));
        let pairs = &self.app.on_demand.disk.pairs;
        if files.is_empty() || pairs.were_just_read(&files, self.app.now()) {
            return;
        }
        let at = files.iter().map(String::as_str).collect::<Vec<_>>().join("\n");
        let look = move |app: &App| -> BTreeMap<String, String> {
            files.into_iter().map(|file| (file.clone(), Train::pack_arch(app, &file))).collect()
        };
        if let Looked::Seen(archs) = pairs.look.take(self.app, &at, look) {
            let known = Known { archs, at: self.app.now() };
            *pairs.known() = known;
        }
    }
}
