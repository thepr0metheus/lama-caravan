//! The last look before a file goes (#772). Who names the file is worked out from a copy of the settings, and they are free meanwhile: an assembly saved
//! then may name this very file.

use crate::domain::engine_ids::EngineIds;
use crate::models::gc::{ModelGc, References, Reported};
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::AppError;
use serde_json::Value;

/// The looks at who names one file that the assemblies changed under, one after another.
#[derive(Default)]
pub(super) struct Looks(usize);

impl Looks {
    /// After so many the file stays, and the answer says so.
    pub(super) const MOST: usize = 10;

    /// Whether the assemblies, and what their words are read by, are still those `found` was read from; asked last of all before the file goes. Under the
    /// settings lock it compares and takes no other: the engine IDs are those of the document, not the registry's.
    pub(super) fn stand(&mut self, gc: &ModelGc<'_>, found: &References) -> Result<bool, AppError> {
        #[cfg(test)]
        crate::tests::Meanwhile::comes();
        if gc.app.admin.read(|now| {
            Self::read_from(now) == Self::read_from(&found.doc)
                && Reported::in_doc(gc.app, now).eq(Reported::in_doc(gc.app, &found.doc))
        }) {
            return Ok(true);
        }
        self.0 += 1;
        if self.0 < Self::MOST {
            return Ok(false);
        }
        Err(AppError::with_status("Assemblies keep changing. Try deleting again.", 409)
            .said("gcBuildsChanging", std::iter::empty::<(&str, &str)>()))
    }

    /// The parts of the settings that say who names a file: the slots, the notes of parameters and the engine IDs. The figures of a machine's report are
    /// none of them. The active model paths are checked separately, as a run can change without a save.
    fn read_from(doc: &Document) -> (Option<&Document>, [Option<&Value>; 2]) {
        (Topology::slots_in(doc), [doc.get("paramEntries"), doc.get(EngineIds::KEY)])
    }
}
