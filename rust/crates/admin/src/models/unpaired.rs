//! What this controller says of a machine's copy when the machine looks for room (issue #763). A copy no library has a file for may be the last of
//! its model: it may go only when every library and the models folder were read to their end this very moment and none has the file, and no
//! saved assembly of any machine reads it. What cannot be told is said to be so, and the machine leaves the copy.
//!
//! A start, and whoever clears a place, ask about the pair of a copy alone, and go by more words of the same answer: how the file of its name lies in the library, the digest of its pieces, and
//! whether a small file that proves nothing by itself may take the copy's place (#770).

use super::gc::{ModelGc, Owners};
use super::gguf_header::GgufHeader;
use super::safetensors_header::SafetensorsHeader;
use super::store_probe::FileTrace;
use super::stores::StoreRegistry;
use crate::app::App;
use crate::web::Parsed;
use net::Sha256;
use rules::{AppError, Coerce, CopiesProbe, Pieces, StorePath, Unpaired};
use serde_core::de::IgnoredAny;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs::{File, Metadata};
use std::io::{self, BufReader, Seek};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::Path;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// A machine's copy of a file: the path it was copied by, as its scout keeps it (`StorePath::plain`), and its bytes.
pub struct MachineCopy<'app> {
    app: &'app App,
    rel: String,
    bytes: u64,
    /// Whether the asker wants to know of its pair alone (`Unpaired::PAIR_ONLY`).
    pair_only: bool,
}

impl<'app> MachineCopy<'app> {
    /// How long a file has to lie in the library as it is before it stands for a copy of other bytes, in seconds: one still being written
    /// there is not the model yet.
    const AT_REST: f64 = 600.0;

    /// The most bytes a file with no header may have and still be taken for whole: a model's settings, its table of words, a small pack. What is bigger is
    /// weights, and half of them look like the whole.
    const SMALL: u64 = 64 << 20;

    /// The copy the asker says it holds under `rel`; `None` for whoever asks for the file alone.
    pub fn asked(app: &'app App, parsed: &Parsed, rel: &str) -> Result<Option<Self>, AppError> {
        let Some(said) = parsed.param(Unpaired::COPY_BYTES) else { return Ok(None) };
        let bytes = said.parse().map_err(|_| AppError::new("copyBytes must be the bytes of the copy"))?;
        Ok(Some(Self { app, rel: StorePath::plain(rel), bytes, pair_only: parsed.param(Unpaired::PAIR_ONLY).is_some() }))
    }

    /// What the head of an answer with `file` says of the copy, and how the file lay in the library when that was known; `named`: the path it was opened by. All of it is told of this one open
    /// file, and in this order: first it is read, then asked how long it has lain so. One that was written to while it was read is not at rest any more, and says nothing for itself then.
    ///
    /// The word on a copy of other bytes is what making room goes by, and it goes by nothing else: for the room of another model no copy goes by the rest of it.
    ///
    /// Of no copy is anything said while the settings are unread: the library this copy came from may be one this controller does not know of now.
    pub fn heads(&self, file: &File, named: &Path) -> io::Result<(Metadata, Vec<(&'static str, String)>)> {
        if self.knows_too_little() {
            return Ok((file.metadata()?, vec![(Unpaired::HEAD, Unpaired::Unknown.word().to_string())]));
        }
        let is_as_long = file.metadata()?.len() == self.bytes;
        // A file with a piece that does not read has no digest, and the answer is silent about it.
        let pieces =
            is_as_long.then(|| Pieces::of(self.bytes, |piece, from| file.read_exact_at(piece, from), Sha256::of).ok()).flatten();
        let is_whole = Self::is_whole(file, named);
        let reads_as_whole = !is_as_long && !is_whole && Self::reads_as_whole(file, named);
        let lies = file.metadata()?;
        let is_at_rest = self.is_at_rest(&lies);
        let word = if is_whole && is_at_rest { Unpaired::GoesFirst } else { Unpaired::Unknown };
        let mut heads = vec![
            (Unpaired::HEAD, word.word().to_string()),
            (Unpaired::AT_REST, if is_at_rest { Unpaired::YES } else { Unpaired::NO }.to_string()),
        ];
        if is_at_rest {
            heads.extend(reads_as_whole.then(|| (Unpaired::SETTLED, Unpaired::YES.to_string())));
            heads.extend(pieces.map(|pieces| (Pieces::HEAD, pieces)));
        }
        Ok((lies, heads))
    }

    /// Whether a file that has no header is whole as far as anybody can tell. One that has a header, or should have by its name, proves itself or is not whole.
    fn reads_as_whole(mut file: &File, named: &Path) -> bool {
        let name = named.to_string_lossy().to_lowercase();
        let mut start = [0; GgufHeader::MARK.len()];
        let has_header = [".gguf", SafetensorsHeader::ENDING].iter().any(|ending| name.ends_with(ending))
            || file.read_exact_at(&mut start, 0).is_ok_and(|()| start.as_slice() == GgufHeader::MARK);
        let is_small = file.metadata().is_ok_and(|meta| (1..=Self::SMALL).contains(&meta.len()));
        if has_header || !is_small {
            return false;
        }
        // It was read already, for a header.
        !name.ends_with(".json")
            || (file.rewind().is_ok() && serde_json::from_reader::<_, IgnoredAny>(BufReader::new(file)).is_ok())
    }

    /// Whether the file itself proves that it is all there, as it is now: the memory of headers (`ModelHeader::of_path`) knows a file by its name, its bytes
    /// and the second it was written at, and another may have them all. One damaged in the library is no other model, and the copy may be the last whole one:
    /// what has no such proof — a pack, a table of words, a note beside the weights — is not told as another file.
    fn is_whole(file: &File, named: &Path) -> bool {
        let safetensors = named.to_string_lossy().ends_with(SafetensorsHeader::ENDING);
        if safetensors { SafetensorsHeader::fits(file) } else { GgufHeader::is_whole(file) }
    }

    fn is_at_rest(&self, lies: &Metadata) -> bool {
        self.app.now() - lies.mtime().max(lies.ctime()) as f64 >= Self::AT_REST
    }

    /// Whether the settings are unread (`Store::unread`): neither the assemblies nor the libraries in memory are all there are.
    fn knows_too_little(&self) -> bool {
        self.app.admin.store().unread().is_some()
    }

    /// The answer for a copy no library gives a file for: the word on it, and the assemblies it stays for. Whoever asks for its pair alone hears at once that there is none, and no word of
    /// what may become of the copy; but where a library did not answer when it was last looked at, or the settings are unread, nobody can tell whether one has the file.
    pub fn alone(&self) -> Value {
        let mut said = json!({"ok": false, "error": format!("no library has {}", self.rel)});
        let mut says = |word: Unpaired| Coerce::put(&mut said, Unpaired::FIELD, json!(word.word()));
        if CopiesProbe::is(&self.rel) {
            says(self.probed());
            if self.is_above() {
                Coerce::put(&mut said, CopiesProbe::HOLDS, json!(true));
            }
            return said;
        }
        if self.pair_only {
            if self.knows_too_little() || !StoreRegistry::of(self.app).all_were_read() {
                says(Unpaired::Unknown);
            }
            return said;
        }
        let found = self.trace();
        // Read last: the look over the libraries takes seconds, and somebody may save an assembly meanwhile.
        let by = self.needed_by();
        says(match (found, &by) {
            (FileTrace::Unknown, _) | (_, None) => Unpaired::Unknown,
            (_, Some(by)) if !by.is_empty() => Unpaired::Needed,
            (FileTrace::Nowhere, _) => Unpaired::GoesFirst,
            (FileTrace::Elsewhere, _) => Unpaired::Moved,
        });
        // absent-ok: the word already says that nobody can tell, and there is no assembly to name.
        Coerce::put(&mut said, Unpaired::NEEDED_BY, json!(by.unwrap_or_default()));
        said
    }

    /// The word on the file a machine put into its folder of copies for a moment (`CopiesProbe`): `Moved` when that folder is in a library, `GoesFirst` when it is in none. No assembly is asked about
    /// for it. The models folder may carry no mark, so it has to answer; every other library carries one, which the machine sees by itself, and one that is silent now is passed by. Nobody can
    /// tell while the settings are unread.
    fn probed(&self) -> Unpaired {
        if self.knows_too_little() {
            return Unpaired::Unknown;
        }
        let registry = StoreRegistry::of(self.app);
        for store in registry.stores() {
            match registry.sees(&store, &self.rel) {
                Some(true) => return Unpaired::Moved,
                None if store.builtin => return Unpaired::Unknown,
                _ => {}
            }
        }
        Unpaired::GoesFirst
    }

    /// Whether that file lies above the models folder.
    fn is_above(&self) -> bool {
        let models = self.app.models_dir();
        let models = models.canonicalize().unwrap_or(models);
        models.ancestors().skip(1).any(|above| above.join(&self.rel).is_file())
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
    /// are unread, or no assembly is saved at all, though a machine that asks runs some: a caravan started anew over an empty folder.
    /// The machine asks of each file of a model's folder by itself, and nobody here may have the folder to tell that it is one model (`Owners::of_model_around`).
    fn needed_by(&self) -> Option<BTreeSet<String>> {
        if self.knows_too_little() {
            return None;
        }
        let gc = ModelGc::of(self.app);
        let named = gc.references();
        let owners = Owners::of(&named);
        (named.cells > 0).then(|| gc.losing(&owners, &self.rel).into_iter().chain(owners.of_model_around(&self.rel)).collect())
    }
}
