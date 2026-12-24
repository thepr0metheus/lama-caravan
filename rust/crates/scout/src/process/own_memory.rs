//! What a running cell's processes hold of the machine's memory for themselves (issue #761): what the machine gets back when they go.
//!
//! The cell's `ramBytes` is another figure, the RSS of each process summed. It counts a page two processes share twice, and with it the pages of a
//! mapped model file, which the machine calls free already (`MemAvailable`, `Resources::of_meminfo`). An on-demand group that stops one model for
//! another adds what the first gives back to what the machine has free, so either would promise the next model memory that is not there.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// The reading of it.
pub struct OwnMemory;

impl OwnMemory {
    const KIB: i64 = 1024;

    /// What the processes `pids` hold for themselves, bytes, by the kernel's own sum over the maps of each (`/proc/<pid>/smaps_rollup`). One gone
    /// since the list was made, or waiting for its parent to ask how it ended, holds nothing. `None` where none of them reads, where one may not
    /// be read — a part of the cell is no sum of it —, and where the kernel does not say whose the pages are (before Linux 5.3).
    pub fn read(proc_root: &Path, pids: &[i64]) -> Option<i64> {
        let mut total = None;
        for pid in pids {
            match fs::read_to_string(proc_root.join(pid.to_string()).join("smaps_rollup")) {
                // absent-ok: the first figure starts the sum.
                Ok(text) => total = Some(total.unwrap_or(0) + Self::of_text(&text)?),
                Err(error) if error.kind() == ErrorKind::PermissionDenied => return None,
                Err(_) => {}
            }
        }
        total
    }

    /// One process: its own pages and those it shares with others by memory, each by its part of them (`Pss`). A model file mapped and locked in
    /// memory (`mmap+mlock`) is no free memory either, and `Locked` names no file: the larger of the two is held for certain, and nothing twice.
    fn of_text(text: &str) -> Option<i64> {
        let kib = |name: &str| {
            let said = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
            said.split_whitespace().next()?.parse::<i64>().ok()
        };
        let own = kib("Pss_Anon")? + kib("Pss_Shmem")?;
        Some(own.max(kib("Locked")?) * Self::KIB)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::tests::TestFolder;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    const MIB: i64 = 1 << 20;

    /// What the kernel sums over a process's maps, its lines in the kernel's own order; each figure in MiB.
    struct Rollup {
        anon: i64,
        file: i64,
        shmem: i64,
        locked: i64,
    }

    impl Rollup {
        const NOTHING: Self = Self { anon: 0, file: 0, shmem: 0, locked: 0 };

        fn text(&self) -> String {
            let kib = |mib: i64| format!("{:>15} kB", mib * 1024);
            let pss = self.anon + self.file + self.shmem;
            [
                "55d000000000-7ffd5e1f6000 ---p 00000000 00:00 0                          [rollup]".to_string(),
                // Two processes share some of these pages: each counts them whole here, and by its part below.
                format!("Rss:  {}", kib(pss + 700)),
                format!("Pss:  {}", kib(pss)),
                format!("Pss_Dirty:  {}", kib(self.anon)),
                format!("Pss_Anon:  {}", kib(self.anon)),
                format!("Pss_File:  {}", kib(self.file)),
                format!("Pss_Shmem:  {}", kib(self.shmem)),
                format!("Shared_Clean:  {}", kib(700)),
                format!("Anonymous:  {}", kib(self.anon + 40)),
                format!("Swap:  {}", kib(5)),
                format!("Locked:  {}", kib(self.locked)),
            ]
            .map(|line| line + "\n")
            .concat()
        }
    }

    /// `pid` of a `/proc` of the test's own, saying `text`.
    fn says(proc_root: &TestFolder, pid: i64, text: &str) {
        let at = proc_root.path.join(pid.to_string());
        fs::create_dir_all(&at).unwrap();
        fs::write(at.join("smaps_rollup"), text).unwrap();
    }

    /// The acceptance of #761: 20 GiB of a mapped model file and 1 GiB of its own are 1 GiB. A page two processes share is counted once, by the part of
    /// it each is said to hold.
    #[test]
    fn a_mapped_model_is_not_a_process_s_own_and_a_shared_page_counts_once() {
        let proc_root = TestFolder::new("own-memory");
        says(&proc_root, 100, &Rollup { anon: 900, file: 20_480, shmem: 124, locked: 0 }.text());
        assert_eq!(OwnMemory::read(&proc_root.path, &[100]), Some(1_024 * MIB));
        says(&proc_root, 101, &Rollup { anon: 3_000, file: 20_480, shmem: 72, locked: 0 }.text());
        assert_eq!(OwnMemory::read(&proc_root.path, &[100, 101]), Some(4_096 * MIB), "the server and its engine together");
    }

    /// A model file held in memory by force (`--load-mode mmap+mlock`) is memory the machine does not call free, and gets back. What is locked of a
    /// process's own is not counted twice.
    #[test]
    fn a_model_locked_in_memory_is_given_back_too() {
        let proc_root = TestFolder::new("own-memory-locked");
        says(&proc_root, 100, &Rollup { anon: 1_000, file: 18_000, shmem: 0, locked: 18_000 }.text());
        assert_eq!(OwnMemory::read(&proc_root.path, &[100]), Some(18_000 * MIB));
        says(&proc_root, 100, &Rollup { anon: 18_000, file: 300, shmem: 0, locked: 17_000 }.text());
        assert_eq!(OwnMemory::read(&proc_root.path, &[100]), Some(18_000 * MIB), "read without a map and locked: its own once");
    }

    /// Not known is said as not known: no such file (a Mac), an older kernel that does not say whose the pages are, a process that may not be read.
    #[test]
    fn what_the_kernel_does_not_say_is_not_known() {
        let proc_root = TestFolder::new("own-memory-unknown");
        assert_eq!(OwnMemory::read(&proc_root.path, &[100]), None, "no `/proc`, or a process that is gone");
        assert_eq!(OwnMemory::read(&proc_root.path, &[]), None);
        says(&proc_root, 100, "Rss:   2048 kB\nPss:   2048 kB\nLocked:   0 kB\n");
        assert_eq!(OwnMemory::read(&proc_root.path, &[100]), None);
        says(&proc_root, 100, &Rollup { anon: 1_024, ..Rollup::NOTHING }.text());
        says(&proc_root, 101, &Rollup { anon: 9_000, ..Rollup::NOTHING }.text());
        let closed = proc_root.path.join("101/smaps_rollup");
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        // A superuser reads it all the same, and then it counts.
        let said = fs::read(&closed).is_ok().then_some(10_024 * MIB);
        assert_eq!(OwnMemory::read(&proc_root.path, &[100, 101]), said, "a part of the cell is no sum of it");
    }

    /// A process gone since the list was made holds nothing, and the others are still weighed.
    #[test]
    fn a_process_that_is_gone_holds_nothing() {
        let proc_root = TestFolder::new("own-memory-gone");
        says(&proc_root, 100, &Rollup { anon: 1_024, ..Rollup::NOTHING }.text());
        assert_eq!(OwnMemory::read(&proc_root.path, &[100, 101]), Some(1_024 * MIB));
    }
}
