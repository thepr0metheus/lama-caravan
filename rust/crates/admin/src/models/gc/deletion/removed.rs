//! What came of taking a path off the disk (#768): it went, it was not there, or the disk refused it, and then what is left tells whether it is whole.

use crate::common::artifacts::ModelArtifacts;
use crate::models::walk::{Met, Walker};
use std::io::{Error, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// What lies at a path: its files and links, a hidden one too, those of a folder by their paths in it, and what they weigh.
#[derive(Debug, Clone, Default)]
pub(super) struct Held {
    pub(super) files: Vec<String>,
    pub(super) size: i64,
    /// How many places there do not read: what lies in them nobody knows.
    pub(super) closed: usize,
}

impl Held {
    /// What lies in the folder at `path`.
    pub(super) fn in_folder(path: &Path) -> Self {
        let there = Walker::files(path);
        let closed = there.iter().filter(|(_, met)| *met == Met::Closed).count();
        let files = there.iter().filter_map(|(file, _)| Walker::relative(file, path)).collect();
        Self { files, size: ModelArtifacts::folder_weight(path).0, closed }
    }

    /// The file or the link at `path`, called `clean` in the models folder.
    pub(super) fn file(path: &Path, clean: &str) -> Self {
        match std::fs::symlink_metadata(path) {
            Ok(meta) => Self { files: vec![clean.to_string()], size: meta.size() as i64, closed: 0 },
            Err(error) if error.kind() == ErrorKind::NotFound => Self::default(),
            Err(_) => Self { closed: 1, ..Self::default() },
        }
    }
}

/// What came of taking a path off the disk, with what went weighed.
#[derive(Debug)]
pub(super) enum Removed {
    /// It was not there: another hand took it.
    NotThere,
    /// Its disk is not in its place (`Way::is_lost`): it may be whole there.
    Lost,
    Whole(i64),
    /// Files of the folder are gone, and the disk refused the rest, `left` (#768): what stays is no whole model.
    InPart {
        freed: i64,
        left: Vec<String>,
        error: Error,
    },
    /// The disk refused it, and nothing of it is known to be gone.
    Nothing(Error),
}

impl Removed {
    /// What a refusal of the disk came to, by what lay there before it and what lies there since. Files that only cannot be seen any more are not gone (#793):
    /// a folder that stopped reading was said to have gone in part.
    pub(super) fn refused(error: Error, before: Held, since: Held) -> Self {
        if error.kind() == ErrorKind::NotFound {
            Self::NotThere
        } else if since.closed <= before.closed && since.files.len() < before.files.len() {
            Self::InPart { freed: (before.size - since.size).max(0), left: since.files, error }
        } else {
            Self::Nothing(error)
        }
    }
}
