//! What became of a file no store gives, as one look over a store now says it (issue #763). A machine's last copy of a model goes by this answer:
//! a folder that is empty, or that cannot be read to its end, says nothing of the file.

use super::StoreProbeChild;
use crate::common::artifacts::ModelArtifacts;
use crate::models::folder::ModelFolder;
use crate::models::walk::RelPath;
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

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

/// One look over a store for a file of this name and size, wherever it lies now.
struct Search<'look> {
    name: &'look str,
    bytes: Option<u64>,
    /// Whether the store holds a file at all: one that holds none may be a disk that is away.
    held: bool,
    elsewhere: bool,
    /// The folders read, each by its real place: links may lead to one folder twice, and back to one the look came through.
    read: BTreeSet<PathBuf>,
}

impl Search<'_> {
    /// Every file under `folder` that is not hidden, through its links too: a folder behind a link is a folder of the store (issue #772). `real` is
    /// its real place. A link that leads nowhere is an error where the file may lie behind it: it may be a folder's, or the file's own.
    fn through(&mut self, folder: &Path, real: PathBuf) -> io::Result<()> {
        if !self.read.insert(real.clone()) {
            return Ok(());
        }
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if ModelArtifacts::hidden(&name) {
                continue;
            }
            let (path, kind) = (entry.path(), entry.file_type()?);
            let leads = if kind.is_symlink() { path.metadata().map(|there| there.is_dir()) } else { Ok(kind.is_dir()) };
            match leads {
                Ok(true) if !kind.is_symlink() => self.through(&path, real.join(entry.file_name()))?,
                Ok(true) if StoreProbeChild::hides(&path) => return Err(ErrorKind::NotFound.into()),
                Ok(true) => self.through(&path, path.canonicalize()?)?,
                Ok(false) => {
                    self.held = true;
                    self.elsewhere |= name == self.name && path.metadata().is_ok_and(|file| Some(file.len()) == self.bytes);
                }
                Err(error) if name == self.name || !RelPath::ends_as_a_file(&name) => return Err(error),
                Err(_) => self.held = true,
            }
        }
        Ok(())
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
        for end in std::iter::once("").chain(ModelFolder::PARTIAL) {
            if !Self::is_absent(root, &format!("{rel}{end}"))? {
                return Ok(FileTrace::Unknown);
            }
        }
        let mut search = Search { name: RelPath::name(&rel), bytes, held: false, elsewhere: false, read: BTreeSet::new() };
        search.through(root, root.canonicalize()?)?;
        Ok(match (search.held, search.elsewhere) {
            (false, _) => FileTrace::Unknown,
            (true, true) => FileTrace::Elsewhere,
            (true, false) => FileTrace::Nowhere,
        })
    }

    /// Whether nothing lies at `rel` under `root`. A place that cannot be looked at is an error, not an empty one. Nor is it absent behind a folder
    /// that hides it (`hides`).
    fn is_absent(root: &Path, rel: &str) -> io::Result<bool> {
        let path = root.join(rel);
        match path.symlink_metadata() {
            Ok(_) => Ok(false),
            Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                Ok(!path.ancestors().take_while(|at| *at != root).any(Self::hides))
            }
            Err(error) => Err(error),
        }
    }

    /// Whether the folder at `at` is a link and does not read, or reads as empty: the disk it leads to may be away just now.
    fn hides(at: &Path) -> bool {
        at.is_symlink() && !at.read_dir().is_ok_and(|mut inside| inside.next().is_some())
    }
}
