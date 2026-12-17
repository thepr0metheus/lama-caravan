//! A folder of the library as the rule of a whole folder asks it (`rules::whole_folder::FolderLook`), read off the disk. A folder of the
//! library holds its files itself: a link in it is no file of its own, wherever it points — a link of a name's own, or a folder of a
//! name's path that is one —, and a link to nothing is an empty file before it is a link: the order the translator's server reads in
//! too (scripts/test_nllb_library.py).

use rules::whole_folder::{FolderLook, FoundFile};
use std::path::{Path, PathBuf};

/// One folder, read by the names a rule asks.
pub struct DiskFolder {
    folder: PathBuf,
    /// Where the folder really is: a name whose path comes elsewhere lies in another place.
    real: Option<PathBuf>,
}

impl DiskFolder {
    /// The folder at `rel` of the library at `root`; refused where it is no folder of the library's own: the library does not read, the
    /// folder is a link to another place, or a file.
    pub(crate) fn in_library(root: &Path, rel: &str) -> Result<Self, String> {
        let real = root.canonicalize().map_err(|error| format!("the library cannot be read: {error}"))?;
        let folder = root.join(rel);
        if folder.canonicalize().ok() != Some(real.join(rel)) {
            return Err("the folder is a link to another place".to_string());
        }
        if !folder.is_dir() {
            return Err("it is a file, not a folder".to_string());
        }
        Ok(Self::at(&folder))
    }

    /// The folder at `folder`, wherever it lies: the rule over a folder of a test, or over one the library's walk found.
    pub fn at(folder: &Path) -> Self {
        Self { folder: folder.to_path_buf(), real: folder.canonicalize().ok() }
    }
}

impl FolderLook for DiskFolder {
    fn file(&self, name: &str) -> FoundFile {
        let path = self.folder.join(name);
        let Ok(found) = std::fs::symlink_metadata(&path) else { return FoundFile::Absent };
        let Ok(meta) = std::fs::metadata(&path) else { return FoundFile::Empty };
        let own = self.real.as_ref().is_some_and(|real| path.canonicalize().is_ok_and(|actual| actual == real.join(name)));
        if found.file_type().is_symlink() || !own {
            return FoundFile::Foreign;
        }
        if meta.is_file() && meta.len() > 0 { FoundFile::Whole } else { FoundFile::Empty }
    }

    fn bytes(&self, name: &str) -> Option<u64> {
        std::fs::metadata(self.folder.join(name)).ok().filter(std::fs::Metadata::is_file).map(|meta| meta.len())
    }

    fn text(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.folder.join(name)).ok()
    }
}
