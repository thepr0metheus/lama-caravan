//! What became of a file no store gives, as one look over a store now says it (issue #763). A machine's last copy of a model goes by this answer:
//! a folder that is empty, or that cannot be read to its end, says nothing of the file.

use super::StoreProbeChild;
use crate::common::artifacts::ModelArtifacts;
use crate::models::folder::ModelFolder;
use crate::models::walk::RelPath;
use rules::Coerce;
use serde_json::{Value, json};
use std::io::{self, ErrorKind};
use std::path::Path;

/// Where the file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTrace {
    /// Nowhere in this store.
    Nowhere,
    /// In another folder of it: a file of the same name and size.
    Elsewhere,
    /// Not known: the store was not read to its end, or something does lie at the file's place.
    Unknown,
}

impl FileTrace {
    /// The command the child is asked it by, and the field it answers in.
    pub(super) const COMMAND: &'static str = "trace";
    const NOWHERE: &'static str = "nowhere";
    const ELSEWHERE: &'static str = "elsewhere";

    /// What the child said.
    pub fn of(look: &Value) -> Self {
        match look.get(Self::COMMAND).and_then(Value::as_str) {
            Some(Self::NOWHERE) => Self::Nowhere,
            Some(Self::ELSEWHERE) => Self::Elsewhere,
            _ => Self::Unknown,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Nowhere => Self::NOWHERE,
            Self::Elsewhere => Self::ELSEWHERE,
            Self::Unknown => "unknown",
        }
    }
}

impl StoreProbeChild {
    /// The answer: the store's mark, and where the file is.
    pub(super) fn trace(&self, marker: Option<Value>) -> Value {
        let found = self.traced().unwrap_or(FileTrace::Unknown);
        json!({"ok": true, "exists": true, "marker": marker, FileTrace::COMMAND: found.word()})
    }

    fn traced(&self) -> io::Result<FileTrace> {
        let root = Path::new(&self.root);
        let rel = Coerce::text(self.args.get("rel"));
        let bytes = self.args.get("bytes").and_then(Value::as_u64);
        let mut held = false;
        let mut elsewhere = false;
        for end in std::iter::once("").chain(ModelFolder::PARTIAL) {
            if !Self::is_absent(root, &format!("{rel}{end}"))? {
                return Ok(FileTrace::Unknown);
            }
        }
        Self::files_under(root, &mut |path| {
            held = true;
            elsewhere |= path.file_name().is_some_and(|name| name.to_string_lossy() == RelPath::name(&rel))
                && path.metadata().is_ok_and(|meta| Some(meta.len()) == bytes);
        })?;
        Ok(match (held, elsewhere) {
            (false, _) => FileTrace::Unknown,
            (true, true) => FileTrace::Elsewhere,
            (true, false) => FileTrace::Nowhere,
        })
    }

    /// Whether nothing lies at `rel` under `root`. A place that cannot be looked at is an error, not an empty one. Nor is it absent behind a folder
    /// that is a link and does not read, or reads as empty: the disk it leads to may be away just now.
    fn is_absent(root: &Path, rel: &str) -> io::Result<bool> {
        let path = root.join(rel);
        let hides = |at: &Path| at.is_symlink() && !at.read_dir().is_ok_and(|mut inside| inside.next().is_some());
        match path.symlink_metadata() {
            Ok(_) => Ok(false),
            Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                Ok(!path.ancestors().take_while(|at| *at != root).any(hides))
            }
            Err(error) => Err(error),
        }
    }

    /// Every file under `folder` that is not hidden, a link to one among them; links to folders are not followed.
    fn files_under(folder: &Path, each: &mut dyn FnMut(&Path)) -> io::Result<()> {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            if ModelArtifacts::hidden(&entry.file_name().to_string_lossy()) {
                continue;
            }
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                Self::files_under(&path, each)?;
            } else {
                each(&path);
            }
        }
        Ok(())
    }
}
