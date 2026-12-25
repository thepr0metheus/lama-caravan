//! What a store has to do with the folder a machine keeps its copies of models in. A machine that sees the library may have that folder in it, or be told to take the library's own: its copies are the
//! library's files then, and the machine deletes copies.

use super::StoreProbeChild;
use crate::common::artifacts::ModelArtifacts;
use rules::{Coerce, KeptCopies};
use serde_json::{Value, json};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

impl StoreProbeChild {
    /// The command, and the field the child answers in: whether the file a machine put into its folder of copies for a moment (`CopiesProbe`) lies in the store.
    pub(super) const SEES: &'static str = "sees";

    /// The answer: the store's mark, and whether a file of that name lies anywhere in it.
    pub(super) fn sees(&self, marker: Option<Value>) -> Result<Value, String> {
        let name = Coerce::text(self.args.get("name"));
        let found = Self::first_named(Path::new(&self.root), &name).map_err(|error| error.to_string())?;
        Ok(json!({"ok": true, "exists": true, "marker": marker, Self::SEES: found.is_some()}))
    }

    /// The folder of a machine's copies that the store is, lies in or holds, by the record its scout keeps at the top of it while it has copies there.
    pub(super) fn folder_of_copies(&self) -> Option<PathBuf> {
        let root = Path::new(&self.root);
        let above = root.ancestors().map(|at| at.join(KeptCopies::RECORD)).find(|record| record.is_file());
        // absent-ok: a folder that fails to be read to its end says so where its models are listed.
        let below = || Self::first_named(root, KeptCopies::RECORD).ok().flatten();
        above.or_else(below)?.parent().map(Path::to_path_buf)
    }

    /// The first file of that name in `folder` or under it, where the library's own listing looks: links to folders are not followed, and hidden ones hold nothing of the library's, but may hold a
    /// folder of copies that somebody threw away. A folder that may not be read gives its files to nobody, and is passed by; one that fails says nothing of the whole.
    fn first_named(folder: &Path, name: &str) -> io::Result<Option<PathBuf>> {
        let entries = match std::fs::read_dir(folder) {
            Err(error) if matches!(error.kind(), ErrorKind::PermissionDenied | ErrorKind::NotFound) => return Ok(None),
            entries => entries?,
        };
        let mut folders = Vec::new();
        for entry in entries {
            let entry = entry?;
            let called = entry.file_name().to_string_lossy().into_owned();
            if called == name {
                return Ok(Some(entry.path()));
            }
            if !ModelArtifacts::hidden(&called) && entry.file_type()?.is_dir() {
                folders.push(entry.path());
            }
        }
        for inner in folders {
            if let Some(found) = Self::first_named(&inner, name)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }
}
