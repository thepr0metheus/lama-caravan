//! What this controller says of a machine's copy when the machine looks for room (issue #763). A copy no library has a file for may be the last of
//! its model: it may go only when every library and the models folder were read to their end this very moment and none has the file, and no
//! saved assembly of any machine reads it. What cannot be told is said to be so, and the machine leaves the copy.

use super::gc::{ModelGc, Owners};
use super::headers::ModelHeader;
use super::safetensors_header::SafetensorsHeader;
use super::store_probe::FileTrace;
use super::stores::StoreRegistry;
use crate::app::App;
use crate::web::Parsed;
use rules::{AppError, Unpaired};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

#[cfg(test)]
mod tests;

/// A machine's copy of a file: the path it was copied by, and its bytes.
pub struct MachineCopy<'app> {
    app: &'app App,
    rel: String,
    bytes: u64,
}

impl<'app> MachineCopy<'app> {
    /// The word for a copy that may go. `Waits` until the list of the live machine was read by a person: the machines show such copies and
    /// take none by it. `GoesFirst` lets them go.
    const FREE: Unpaired = Unpaired::Waits;
    /// How long a file has to lie in the library as it is before it stands for a copy of other bytes, in seconds: one still being written
    /// there is not the model yet.
    const AT_REST: f64 = 600.0;

    /// The copy the asker says it holds under `rel`; `None` for whoever asks for the file alone.
    pub fn asked(app: &'app App, parsed: &Parsed, rel: &str) -> Result<Option<Self>, AppError> {
        let Some(said) = parsed.param(Unpaired::COPY_BYTES) else { return Ok(None) };
        let bytes = said.parse().map_err(|_| AppError::new("copyBytes must be the bytes of the copy"))?;
        Ok(Some(Self { app, rel: rel.to_string(), bytes }))
    }

    /// What the copy may do when its bytes are not those of `there`, the library's file of its name.
    pub fn beside(&self, there: &Path) -> Unpaired {
        if self.is_at_rest(there) && self.is_whole(there) { Self::FREE } else { Unpaired::Unknown }
    }

    /// Whether the file itself proves that it is all there. One damaged in the library is no other model, and the copy may be the last whole one:
    /// what has no such proof — a pack, a table of words, a note beside the weights — is not told as another file.
    fn is_whole(&self, there: &Path) -> bool {
        let named_so = there.to_string_lossy().ends_with(SafetensorsHeader::ENDING);
        named_so && SafetensorsHeader::fits(there)
            || ModelHeader::of_path(self.app, there).get("fits").and_then(Value::as_bool) == Some(true)
    }

    fn is_at_rest(&self, there: &Path) -> bool {
        let Ok(meta) = there.metadata() else { return false };
        let changed = meta.mtime().max(meta.ctime()) as f64;
        self.app.now() - changed >= Self::AT_REST
    }

    /// The answer for a copy no library gives a file for: the word on it, and the assemblies it stays for.
    pub fn alone(&self) -> Value {
        let found = self.trace();
        // Read last: the look over the libraries takes seconds, and somebody may save an assembly meanwhile.
        let by = self.needed_by();
        let word = match found {
            FileTrace::Unknown => Unpaired::Unknown,
            FileTrace::Nowhere | FileTrace::Elsewhere if !by.is_empty() => Unpaired::Needed,
            FileTrace::Nowhere => Self::FREE,
            FileTrace::Elsewhere => Unpaired::Moved,
        };
        json!({"ok": false, "error": format!("no library has {}", self.rel), Unpaired::FIELD: word.word(), Unpaired::NEEDED_BY: by})
    }

    /// Where the file is now, over the models folder and every library.
    fn trace(&self) -> FileTrace {
        let registry = StoreRegistry::of(self.app);
        let mut found = FileTrace::Nowhere;
        for store in registry.stores() {
            match registry.trace(&store, &self.rel, self.bytes) {
                FileTrace::Nowhere => {}
                FileTrace::Elsewhere => found = FileTrace::Elsewhere,
                FileTrace::Unknown => return FileTrace::Unknown,
            }
        }
        found
    }

    /// The saved assemblies, of any machine, that lose something when the copy goes: the clean-up's own rule.
    fn needed_by(&self) -> BTreeSet<String> {
        let gc = ModelGc::of(self.app);
        gc.losing(&Owners::of(&gc.references()), &self.rel)
    }
}
