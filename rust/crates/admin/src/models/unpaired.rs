//! What this controller says of a machine's copy when the machine looks for room (issue #763). A copy no library has a file for may be the last of
//! its model: it may go only when every library and the models folder were read to their end this very moment and none has the file, and no
//! saved assembly of any machine reads it. What cannot be told is said to be so, and the machine leaves the copy.

use super::gc::{ModelGc, Owners};
use super::gguf_header::GgufHeader;
use super::safetensors_header::SafetensorsHeader;
use super::store_probe::FileTrace;
use super::stores::StoreRegistry;
use crate::app::App;
use crate::web::Parsed;
use rules::{AppError, StorePath, Unpaired};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

#[cfg(test)]
mod tests;

/// A machine's copy of a file: the path it was copied by, as its scout keeps it (`StorePath::plain`), and its bytes.
pub struct MachineCopy<'app> {
    app: &'app App,
    rel: String,
    bytes: u64,
}

impl<'app> MachineCopy<'app> {
    /// How long a file has to lie in the library as it is before it stands for a copy of other bytes, in seconds: one still being written
    /// there is not the model yet.
    const AT_REST: f64 = 600.0;

    /// The copy the asker says it holds under `rel`; `None` for whoever asks for the file alone.
    pub fn asked(app: &'app App, parsed: &Parsed, rel: &str) -> Result<Option<Self>, AppError> {
        let Some(said) = parsed.param(Unpaired::COPY_BYTES) else { return Ok(None) };
        let bytes = said.parse().map_err(|_| AppError::new("copyBytes must be the bytes of the copy"))?;
        Ok(Some(Self { app, rel: StorePath::plain(rel), bytes }))
    }

    /// What the copy may do when its bytes are not those of `there`, the library's file of its name. Both questions are asked of the one file opened here, and
    /// in this order: one written to while it was read is not at rest any more. Of no copy is anything said while the settings are unread.
    pub fn beside(&self, there: &Path) -> Unpaired {
        let proven = self.app.admin.store().unread().is_none()
            && File::open(there).is_ok_and(|file| Self::is_whole(&file, there) && self.is_at_rest(&file));
        if proven { Unpaired::GoesFirst } else { Unpaired::Unknown }
    }

    /// Whether the file itself proves that it is all there, as it is now: the memory of headers (`ModelHeader::of_path`) knows a file by its name, its bytes
    /// and the second it was written at, and another may have them all. One damaged in the library is no other model, and the copy may be the last whole one:
    /// what has no such proof — a pack, a table of words, a note beside the weights — is not told as another file.
    fn is_whole(file: &File, named: &Path) -> bool {
        let safetensors = named.to_string_lossy().ends_with(SafetensorsHeader::ENDING);
        if safetensors { SafetensorsHeader::fits(file) } else { GgufHeader::is_whole(file) }
    }

    fn is_at_rest(&self, file: &File) -> bool {
        let Ok(meta) = file.metadata() else { return false };
        let changed = meta.mtime().max(meta.ctime()) as f64;
        self.app.now() - changed >= Self::AT_REST
    }

    /// The answer for a copy no library gives a file for: the word on it, and the assemblies it stays for.
    pub fn alone(&self) -> Value {
        let found = self.trace();
        // Read last: the look over the libraries takes seconds, and somebody may save an assembly meanwhile.
        let by = self.needed_by();
        let word = match (found, &by) {
            (FileTrace::Unknown, _) | (_, None) => Unpaired::Unknown,
            (_, Some(by)) if !by.is_empty() => Unpaired::Needed,
            (FileTrace::Nowhere, _) => Unpaired::GoesFirst,
            (FileTrace::Elsewhere, _) => Unpaired::Moved,
        };
        // absent-ok: the word already says that nobody can tell, and there is no assembly to name.
        let by = by.unwrap_or_default();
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

    /// The saved assemblies, of any machine, that lose something when the copy goes: the clean-up's own rule. None where nobody can tell: the settings
    /// are unread (`Store::unread`), and neither the assemblies nor the libraries in memory are all there are; or no assembly is saved at all, though a
    /// machine that asks runs some: a caravan started anew over an empty folder.
    fn needed_by(&self) -> Option<BTreeSet<String>> {
        if self.app.admin.store().unread().is_some() {
            return None;
        }
        let gc = ModelGc::of(self.app);
        let named = gc.references();
        (named.cells > 0).then(|| gc.losing(&Owners::of(&named), &self.rel))
    }
}
