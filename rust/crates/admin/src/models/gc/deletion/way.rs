//! Whether the disk a file was picked on is still in its place (#793). One that went away leaves the empty folder it was mounted at. A file is "not found" there as
//! if a hand had taken it, while it is whole on its disk: its assembly was deleted, and the file stayed.

use rules::AppError;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The numbers a system tells a folder by: of its file system, and of the folder in it.
type Numbers = (u64, u64);

/// The folders on the way to a picked path, as they were when the list was checked.
pub(super) struct Way {
    /// From the picked one, or the one a picked file lies in, up to the models folder. One that was not there is not said.
    folders: Vec<(PathBuf, Numbers)>,
    /// Whether the disk was seen to be there: by a file at the path, or by anything in the nearest folder to it. An empty one may be all that a disk left.
    is_seen: bool,
}

impl Way {
    /// From the models folder `root` to `target`. Nothing on it is a link but the nearest folder that is there, where that one leads nowhere (`Resolved::under`).
    pub(super) fn to(root: &Path, target: &Path) -> Self {
        let is_a_file = std::fs::symlink_metadata(target).is_ok_and(|meta| !meta.is_dir());
        let on_it = target.ancestors().skip(usize::from(is_a_file)).take_while(|folder| folder.starts_with(root));
        let there = |folder: &Path| Some((folder.to_path_buf(), Self::numbers(&std::fs::symlink_metadata(folder).ok()?)));
        let folders: Vec<_> = on_it.filter_map(there).collect();
        let holds = |folder: &Path| std::fs::read_dir(folder).is_ok_and(|mut names| names.next().is_some());
        let is_seen = is_a_file || folders.first().is_some_and(|(nearest, _)| holds(nearest));
        Self { folders, is_seen }
    }

    /// Whether what is at the path now, or is not, tells nothing of what was picked. The nearest folder that is left says it: another one than it was stands where
    /// a disk was mounted, with files of its own maybe, and one that does not answer tells nothing. A disk may take the folder it was mounted at along: one that
    /// is gone was of another file system then.
    pub(super) fn is_lost(&self) -> bool {
        let is_gone =
            |folder: &Path| matches!(std::fs::symlink_metadata(folder), Err(error) if error.kind() == ErrorKind::NotFound);
        let gone = self.folders.iter().take_while(|(folder, _)| is_gone(folder)).count();
        let Some((nearest, was)) = self.folders.get(gone) else { return true };
        let went_with_a_disk = self.folders.iter().take(gone).any(|(_, (disk, _))| *disk != was.0);
        !self.is_seen || went_with_a_disk || std::fs::symlink_metadata(nearest).map_or(true, |now| Self::numbers(&now) != *was)
    }

    /// Why what lies behind a lost way stays, with its assemblies.
    pub(super) fn refusal() -> AppError {
        let why = "the folder of the model is not in its place: its disk may be disconnected";
        AppError::with_status(why, 409).said("gcKeptNoDisk", std::iter::empty::<(&str, &str)>())
    }

    fn numbers(folder: &std::fs::Metadata) -> Numbers {
        (folder.dev(), folder.ino())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    /// What is left of a disk that took its mount folder along is the library's own folder, the same as it was. The folder that is gone was of another file system:
    /// a hand takes none such, for a disk in its place holds it.
    #[test]
    fn a_disk_that_took_its_mount_folder_along_is_told_by_the_file_system_of_what_is_gone() {
        let folder = crate::tests::TestFolder::new("way-mount");
        let root = std::fs::canonicalize(&folder.path).unwrap();
        let own = Way::numbers(&std::fs::symlink_metadata(&root).unwrap());
        let (here, there) = (own.0, own.0 + 1);
        for (gone, is_lost) in [
            (&[("big/M", there), ("big", there)][..], true),
            (&[("shelf/big", there), ("shelf", here)], true),
            (&[("big/M", here), ("big", here)], false),
            (&[], false),
        ] {
            let folders = gone.iter().map(|(name, disk)| (root.join(name), (*disk, 7))).chain([(root.clone(), own)]).collect();
            assert_eq!(Way { folders, is_seen: true }.is_lost(), is_lost, "{gone:?}");
        }
    }
}
