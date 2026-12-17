//! Where the kernel's own files are read: `/` on a machine, a test's folder in a test. Every reading of the hardware goes through it, so a table of what
//! a machine's `/sys` held stands in for the machine.

use std::path::PathBuf;

/// The root the kernel's files are read under.
#[derive(Debug, Clone)]
pub struct SysRoot {
    root: PathBuf,
}

impl SysRoot {
    /// This machine's own files.
    pub fn machine() -> Self {
        Self { root: PathBuf::from("/") }
    }

    /// The files under `root`, as if it were `/`. The root is taken where it really is, so that a link's target can be written from it.
    pub fn at(root: PathBuf) -> Self {
        match std::fs::canonicalize(&root) {
            Ok(real) => Self { root: real },
            Err(_) => Self { root },
        }
    }

    fn under(&self, path: &str) -> PathBuf {
        self.root.join(path.trim_start_matches('/'))
    }

    /// A file's text, trimmed (sysfs pads a disk's model with spaces); `None` when it cannot be read or says nothing. A link's speed on a card with no
    /// cable cannot be read at all: the kernel refuses it.
    pub fn text(&self, path: &str) -> Option<String> {
        let text = std::fs::read_to_string(self.under(path)).ok()?;
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_string())
    }

    /// The names in a folder, sorted; none when there is no such folder.
    pub fn names(&self, dir: &str) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.under(dir)) else {
            return Vec::new();
        };
        let mut names: Vec<String> =
            entries.filter_map(Result::ok).filter_map(|entry| entry.file_name().into_string().ok()).collect();
        names.sort();
        names
    }

    /// Where a path really is, links followed, written from the root: `/sys/devices/pci0000:00/…`. `None` when it is not there.
    pub fn real(&self, path: &str) -> Option<String> {
        let real = std::fs::canonicalize(self.under(path)).ok()?;
        let inside = real.strip_prefix(&self.root).ok()?;
        Some(format!("/{}", inside.to_string_lossy()))
    }

    /// The last name a link points at: a device's driver. `None` when there is no link.
    pub fn link_name(&self, path: &str) -> Option<String> {
        let target = std::fs::read_link(self.under(path)).ok()?;
        target.file_name().map(|name| name.to_string_lossy().into_owned())
    }

    /// Whether anything is there.
    pub fn has(&self, path: &str) -> bool {
        self.under(path).exists()
    }
}
