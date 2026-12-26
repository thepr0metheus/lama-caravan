//! What came of taking a path off the disk (#768): it went, it was not there, or the disk refused it, and then what is left tells whether it is whole.

use std::io::{Error, ErrorKind};

/// What lies at a path: its files and links, a hidden one too, those of a folder by their paths in it, and what they weigh.
#[derive(Debug, Clone, Default)]
pub(super) struct Held {
    pub(super) files: Vec<String>,
    pub(super) size: i64,
}

/// What came of taking a path off the disk, with what went weighed.
#[derive(Debug)]
pub(super) enum Removed {
    /// It was not there.
    NotThere,
    Whole(i64),
    /// Files of the folder are gone, and the disk refused the rest, `left` (#768): what stays is no whole model.
    InPart {
        freed: i64,
        left: Vec<String>,
        error: Error,
    },
    /// The disk refused it, and nothing of it is gone.
    Nothing(Error),
}

impl Removed {
    /// What a refusal of the disk came to, by what lay there before it and what lies there since.
    pub(super) fn refused(error: Error, before: Held, since: Held) -> Self {
        if error.kind() == ErrorKind::NotFound {
            Self::NotThere
        } else if since.files.len() < before.files.len() {
            Self::InPart { freed: (before.size - since.size).max(0), left: since.files, error }
        } else {
            Self::Nothing(error)
        }
    }
}
