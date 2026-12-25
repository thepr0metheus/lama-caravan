//! A file that did not read, kept beside itself before another is written in its place.

use crate::reading::Reading;
use os::LocalTime;
use std::fs;
use std::io::{Error, ErrorKind, Result, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// A file that did not read, kept beside itself before anything is written over it.
pub struct Unreadable;

impl Unreadable {
    /// How many names are tried under one stamp.
    const NAMES: u32 = 100;

    /// What a kept file is called, up to its stamp: `<stem>.json.unreadable-`.
    fn start(path: &Path) -> Result<(&Path, String)> {
        match (path.parent(), path.file_stem()) {
            (Some(folder), Some(stem)) => Ok((folder, format!("{}.json.unreadable-", stem.to_string_lossy()))),
            _ => Err(Error::new(ErrorKind::InvalidInput, format!("{} is no file's path", path.display()))),
        }
    }

    /// The file kept beside before another takes its place: a copy or, of one that is not given to read, its second name. Where it is kept; none for a file
    /// that is gone, of which there is nothing to keep. What fails is said, and the caller does not write over the file.
    pub fn kept(path: &Path, stamp: &str) -> Result<Option<PathBuf>> {
        if matches!(Reading::of(path), Reading::Absent) {
            return Ok(None);
        }
        Self::keep(path, stamp).or_else(|_| Self::keep_name(path, stamp)).map(Some)
    }

    /// A copy beside it, `<stem>.json.unreadable-<stamp>`, with the file's own permissions: one of these documents holds the API keys. Its path is the
    /// answer. A copy of the same bytes that is there already is the copy: a caravan that fails on one file again and again does not fill the folder.
    /// One of other bytes hinders nothing: it is another file. What fails is said, and the caller does not write over the file.
    pub fn keep(path: &Path, stamp: &str) -> Result<PathBuf> {
        let (folder, start) = Self::start(path)?;
        let body = fs::read(path)?;
        for beside in fs::read_dir(folder)? {
            let beside = beside?;
            let same = beside.file_name().to_string_lossy().starts_with(&start)
                && beside.metadata().is_ok_and(|meta| meta.len() == body.len() as u64)
                && fs::read(beside.path()).is_ok_and(|held| held == body);
            if same {
                return Ok(beside.path());
            }
        }
        let mode = fs::metadata(path)?.permissions().mode();
        for number in 0..Self::NAMES {
            let copy = folder.join(if number == 0 { format!("{start}{stamp}") } else { format!("{start}{stamp}-{number}") });
            let mut file = match fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&copy) {
                Ok(file) => file,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            };
            // On the disk before anything is written over the file it is the copy of.
            let written = file.write_all(&body).and_then(|()| file.sync_all());
            return match written {
                Ok(()) => Ok(copy),
                Err(error) => {
                    // Half a copy is no copy; the write's own failure is what the caller hears.
                    drop(fs::remove_file(&copy));
                    Err(error)
                }
            };
        }
        Err(Error::new(ErrorKind::AlreadyExists, format!("{} names of {start}{stamp} are taken", Self::NAMES)))
    }

    /// The file itself under a second name, for one that cannot be copied because it is not given to read: the replacement takes the first name
    /// alone, and what the file holds stays under this one.
    pub fn keep_name(path: &Path, stamp: &str) -> Result<PathBuf> {
        let (folder, start) = Self::start(path)?;
        let name = folder.join(format!("{start}{stamp}"));
        let is = |path: &Path| fs::symlink_metadata(path).map(|meta| (meta.dev(), meta.ino())).ok();
        if is(&name).is_some_and(|there| is(path) == Some(there)) {
            return Ok(name);
        }
        fs::hard_link(path, &name)?;
        Ok(name)
    }

    /// `%Y%m%d-%H%M%S` of the local time.
    pub fn stamp(epoch: i64) -> String {
        LocalTime::of(epoch).map_or_else(|| epoch.to_string(), |local| local.compact())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atomic::AtomicFile;

    struct TestFolder {
        path: PathBuf,
    }

    impl TestFolder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("caravan-{name}-{}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TestFolder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.path).unwrap();
        }
    }

    fn beside(folder: &TestFolder) -> Vec<String> {
        let mut names: Vec<String> =
            std::fs::read_dir(&folder.path).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_kept_file_is_its_very_bytes_and_one_copy_of_them_is_enough() {
        let folder = TestFolder::new("unreadable-kept-once");
        let path = folder.path.join("admin.json");
        std::fs::write(&path, "{\"a\":1,}").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let kept = Unreadable::keep(&path, "20261225-050000").unwrap();
        assert_eq!(kept, folder.path.join("admin.json.unreadable-20261225-050000"));
        assert_eq!(std::fs::read(&kept).unwrap(), b"{\"a\":1,}");
        assert_eq!(std::fs::metadata(&kept).unwrap().permissions().mode() & 0o777, 0o600, "it holds the keys the file holds");
        assert_eq!(Unreadable::keep(&path, "20261225-060000").unwrap(), kept, "the same bytes a second time are the same copy");
        // Another text of the same length, and in the same second: an old copy hinders no new one.
        std::fs::write(&path, "{\"a\":2,}").unwrap();
        let other = Unreadable::keep(&path, "20261225-050000").unwrap();
        assert_eq!(std::fs::read(&other).unwrap(), b"{\"a\":2,}");
        assert_eq!(std::fs::read(&kept).unwrap(), b"{\"a\":1,}", "and takes nothing from it");
        assert_eq!(
            beside(&folder),
            ["admin.json", "admin.json.unreadable-20261225-050000", "admin.json.unreadable-20261225-050000-1"]
        );
    }

    #[test]
    fn a_copy_that_was_not_made_is_an_error_and_leaves_nothing() {
        let folder = TestFolder::new("unreadable-not-kept");
        let path = folder.path.join("admin.json");
        assert_eq!(Unreadable::keep(&path, "s").unwrap_err().kind(), ErrorKind::NotFound);
        std::fs::create_dir(&path).unwrap();
        assert!(Unreadable::keep(&path, "s").is_err(), "what is not given to read is not copied");
        assert_eq!(beside(&folder), ["admin.json"]);
    }

    #[test]
    fn a_file_that_cannot_be_copied_is_kept_under_a_second_name_once() {
        let folder = TestFolder::new("unreadable-second-name");
        let path = folder.path.join("admin.json");
        std::fs::write(&path, "settings").unwrap();
        let kept = Unreadable::keep_name(&path, "s").unwrap();
        assert_eq!(Unreadable::keep_name(&path, "s").unwrap(), kept, "asked twice under one stamp, it is one name");
        AtomicFile::write(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&kept).unwrap(), b"settings", "the replacement takes the first name alone");
        assert!(Unreadable::keep_name(&path, "s").is_err(), "negative: another file's name is not taken from it");
        assert_eq!(beside(&folder), ["admin.json", "admin.json.unreadable-s"]);
    }
}
