//! Check every sister before reading the first and again after the last. A move that changes identity
//! is a cold miss, never a transfer of the old reading on the strength of just a path or a size.
use super::{BasaltHeader, GgufHeader, PartIndex};
use crate::models::locator::SplitParts;
use net::Sha256;
use std::fs::{File, Metadata};
use std::io::{Read, Seek};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

type Identity = (u64, u64, u64, i64, i64, i64, i64);

pub(super) struct Source<'a> {
    root: &'a Path,
    files: Vec<(String, Identity)>,
    numbered: bool,
    pub(super) stamp: String,
}

impl<'a> Source<'a> {
    pub(super) fn valid(rel: &str) -> bool {
        rel.len() <= 4096
            && !rel.contains('\\')
            && !rel.chars().any(char::is_control)
            && rel.split('/').all(|s| !matches!(s, "" | "." | ".."))
    }

    fn identity(file: &Metadata) -> Identity {
        (file.dev(), file.ino(), file.size(), file.mtime(), file.mtime_nsec(), file.ctime(), file.ctime_nsec())
    }

    pub(super) fn checked(root: &Path, rel: &str) -> Option<(PathBuf, Identity)> {
        let mut path = root.to_path_buf();
        for component in rel.split('/') {
            path.push(component);
            if path.symlink_metadata().ok()?.is_symlink() {
                return None;
            }
        }
        let meta = path.symlink_metadata().ok()?;
        meta.is_file().then(|| (path, Self::identity(&meta)))
    }

    pub(super) fn at(root: &'a Path, rel: &str) -> Option<Self> {
        if !Self::valid(rel) {
            return None;
        }
        let part = SplitParts::of(rel);
        let numbered = part.is_some();
        let names = match part {
            Some(part) if part.index == 1 => SplitParts::sisters(rel)?,
            Some(_) => return None,
            None => vec![rel.to_string()],
        };
        let mut physical = std::collections::BTreeSet::new();
        let mut files = Vec::new();
        for name in names {
            let (_, identity) = Self::checked(root, &name)?;
            if !physical.insert((identity.0, identity.1)) {
                return None;
            }
            files.push((name, identity));
        }
        let identities: Vec<_> = files.iter().map(|(_, id)| id).collect();
        let stamp = Sha256::of(&serde_json::to_vec(&(PartIndex::VERSION, numbered, identities)).ok()?);
        Some(Self { root, files, numbered, stamp })
    }

    pub(super) fn read(&self) -> Option<PartIndex> {
        let mut index = PartIndex::default();
        let mut declared = None;
        for (number, (rel, expected)) in self.files.iter().enumerate() {
            let (path, current) = Self::checked(self.root, rel)?;
            if current != *expected {
                return None;
            }
            let mut file = File::open(path).ok()?;
            if Self::identity(&file.metadata().ok()?) != *expected {
                return None;
            }
            let mut mark = [0; 8];
            file.read_exact(&mut mark).ok()?;
            file.rewind().ok()?;
            if mark.starts_with(GgufHeader::MARK) {
                GgufHeader::add_to(file, &mut index, number, self.files.len(), &mut declared)?;
            } else if mark == BasaltHeader::MARK && self.files.len() == 1 {
                BasaltHeader::from_file(file, Some(&mut index))?;
            } else {
                return None;
            }
            index.ends.push(index.pieces.len());
        }
        // Validate the complete inventory before caching or applying any mask. Borrow names only for this check.
        if declared.is_some_and(|n| n != index.pieces.len() as u64) {
            return None;
        }
        if self.numbered {
            let mut names = std::collections::HashSet::with_capacity(index.pieces.len());
            if !index.pieces.iter().all(|(name, _, _)| names.insert(name)) {
                return None;
            }
        }
        self.files.iter().all(|(name, id)| Self::checked(self.root, name).is_some_and(|(_, now)| now == *id)).then_some(index)
    }
}
