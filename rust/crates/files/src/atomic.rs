//! A file replaced whole: a reader sees the old one or the new one, never half.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// A write through a temporary file beside the target, then a rename.
pub struct AtomicFile;

impl AtomicFile {
    /// Replaces `path` with `body`. A failed write leaves the old file and no temporary one.
    pub fn write(path: &Path, body: &[u8]) -> io::Result<()> {
        Self::written_with(path, body, 0o644)
    }

    /// Replaces `path` with `body`, readable by its owner alone from the first byte it holds under its own name.
    pub fn write_private(path: &Path, body: &[u8]) -> io::Result<()> {
        Self::written_with(path, body, 0o600)
    }

    /// An existing file that others may read or write made its owner's only: at start, so that a file written before the rule is not left open until
    /// its next save. A missing file is not made; one that cannot be changed stays as it is, and whoever reads it reads it as before.
    pub fn narrow(path: &Path) {
        let Ok(meta) = fs::metadata(path) else {
            return;
        };
        if meta.permissions().mode() & 0o077 != 0 {
            drop(fs::set_permissions(path, fs::Permissions::from_mode(0o600)));
        }
    }

    fn written_with(path: &Path, body: &[u8], mode: u32) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = Self::temporary(path);
        let written = Self::fresh(&temporary, body, mode).and_then(|_| fs::rename(&temporary, path));
        if written.is_err() {
            // The write's own failure is what the caller hears; a temporary file that was never made cannot be removed.
            drop(fs::remove_file(&temporary));
        }
        written
    }

    fn fresh(path: &Path, body: &[u8], mode: u32) -> io::Result<fs::File> {
        let mut file = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(mode).open(path)?;
        file.write_all(body)?;
        Ok(file)
    }

    /// Whether `body` could be written to `path` now; the error is the disk's own. It is asked in earnest: the temporary file of such a write is made, given
    /// to the disk itself, and taken away. For whoever is to do a thing that cannot be undone, and has to write down what came of it.
    pub fn room_for(path: &Path, body: &[u8]) -> io::Result<()> {
        let temporary = Self::temporary(path);
        let written = Self::fresh(&temporary, body, 0o600).and_then(|file| file.sync_data());
        // One that was never made cannot be taken away.
        drop(fs::remove_file(&temporary));
        written
    }

    /// The temporary file of a write: the process's and the writing thread's own. Two threads that replace one file at once each write a
    /// file of their own, and the last rename wins whole. With one name a process, one thread truncated the file another had written and
    /// was renaming, and the other's rename found nothing (issue #85, 2026-11-15: a board read's save of the routers' outputs and the save
    /// a report started, at once — the read showed the routers as stored, the next one as rewritten, and the board's version moved).
    pub(crate) fn temporary(path: &Path) -> PathBuf {
        let name = path.file_name().map_or_else(|| "file".into(), |name| name.to_string_lossy().into_owned());
        // The thread's number, as its id says it (`ThreadId(7)`): no other thread of the process has it.
        let thread: String = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect();
        path.with_file_name(format!("{name}.{}.{thread}.tmp", std::process::id()))
    }

    /// What `temporary` named so: the file it was to replace, and the process that wrote it. `None` for a name it does not give. A process
    /// that ends between the write and the rename leaves its temporary file, and whoever knows that it ended removes it by this.
    pub fn of_temporary(name: &str) -> Option<(&str, u32)> {
        let number = |word: &str| !word.is_empty() && word.bytes().all(|letter| letter.is_ascii_digit());
        let (rest, thread) = name.strip_suffix(".tmp")?.rsplit_once('.')?;
        let (target, writer) = rest.rsplit_once('.')?;
        (number(thread) && number(writer)).then(|| Some((target, writer.parse().ok()?)))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_the_file_and_leaves_nothing_beside_it() {
        let folder = std::env::temp_dir().join(format!("caravan-atomic-{}", std::process::id()));
        let path = folder.join("deep").join("state.json");
        AtomicFile::write(&path, b"one").unwrap();
        AtomicFile::write(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_temporary_name_says_the_file_it_was_to_replace_and_its_writer_and_no_other_name_does() {
        let temporary = AtomicFile::temporary(Path::new("/data/state.json"));
        let name = temporary.file_name().unwrap().to_str().unwrap();
        assert_eq!(AtomicFile::of_temporary(name), Some(("state.json", std::process::id())), "{name}");
        for other in [
            "state.json",
            "7.tmp",
            "7.8.tmp",
            "7.8.x.tmp",
            "7.8..tmp",
            "7..8.tmp",
            "7.+8.9.tmp",
            "7.8.9.tmp.part",
            "7.99999999999.9.tmp",
        ] {
            assert_eq!(AtomicFile::of_temporary(other), None, "{other}");
        }
    }

    #[test]
    fn threads_that_replace_one_file_at_once_each_land_whole() {
        let folder = std::env::temp_dir().join(format!("caravan-atomic-race-{}", std::process::id()));
        let path = folder.join("routers.json");
        let bodies: Vec<Vec<u8>> = (0..4u8).map(|n| vec![b'a' + n; 64 * 1024]).collect();
        let failed: usize = std::thread::scope(|scope| {
            let writers: Vec<_> = bodies
                .iter()
                .map(|body| scope.spawn(|| (0..200).filter(|_| AtomicFile::write(&path, body).is_err()).count()))
                .collect();
            writers.into_iter().map(|writer| writer.join().unwrap()).sum()
        });
        let now = fs::read(&path).unwrap();
        assert_eq!(failed, 0, "every write lands: none finds its temporary file gone under it");
        assert!(bodies.contains(&now), "the file is one whole body, not a mix of two");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "nothing is left beside it");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_room_for_a_write_is_tried_and_nothing_is_left_of_it() {
        let folder = std::env::temp_dir().join(format!("caravan-atomic-room-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("state.json");
        AtomicFile::write(&path, b"one").unwrap();
        AtomicFile::room_for(&path, &[7; 100_000]).unwrap();
        let in_the_way = AtomicFile::temporary(&path);
        fs::create_dir(&in_the_way).unwrap();
        let refused = AtomicFile::room_for(&path, b"two").unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::IsADirectory, "the cause is the disk's: {refused}");
        fs::remove_dir(&in_the_way).unwrap();
        assert!(AtomicFile::room_for(&folder.join("gone").join("state.json"), b"two").is_err(), "and no folder is made for it");
        assert_eq!((fs::read(&path).unwrap(), fs::read_dir(&folder).unwrap().count()), (b"one".to_vec(), 1));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_private_file_is_its_owner_s_alone() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("caravan-atomic-private-{}", std::process::id()));
        let path = folder.join("secrets.json");
        AtomicFile::write_private(&path, b"one").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::read(&path).unwrap(), b"one");
        fs::remove_dir_all(&folder).unwrap();
    }
}
