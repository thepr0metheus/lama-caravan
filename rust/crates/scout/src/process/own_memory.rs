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
            let dir = proc_root.join(pid.to_string());
            match fs::read_to_string(dir.join("smaps_rollup")) {
                // absent-ok: the first figure starts the sum.
                Ok(text) => total = Some(total.unwrap_or(0_i64).checked_add(Self::of_process(&text)?)?),
                Err(error) if error.kind() == ErrorKind::PermissionDenied => return None,
                Err(_) => {}
            }
        }
        total
    }

    /// A dirty page shared by two or more processes contributes at most half a page to each.
    /// Discount that much per process, even when the other holder may leave with this one.
    /// Neither clean nor locked pages prove that stopping the cell will free a mapped file.
    fn of_process(rollup: &str) -> Option<i64> {
        let mut own = Self::kib(rollup, "Pss_Anon")?;
        if let (Some(shared), Some(dirty)) = (Self::kib(rollup, "Pss_Shmem"), Self::kib(rollup, "Shared_Dirty")) {
            own = own.checked_add((shared - dirty / 2).max(0))?;
        }
        own.checked_mul(Self::KIB)
    }

    fn kib(text: &str, name: &str) -> Option<i64> {
        let said = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        let mut fields = said.split_whitespace();
        let amount = fields.next()?.parse::<i64>().ok()?;
        (amount >= 0 && fields.next()? == "kB").then_some(amount)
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

    /// The acceptance of #761: shared memory may still be held by another cell when this one stops.
    #[test]
    fn a_mapped_model_and_shared_memory_are_not_promised() {
        let proc_root = TestFolder::new("own-memory");
        says(&proc_root, 100, &Rollup { anon: 900, file: 20_480, shmem: 124, locked: 0 }.text());
        assert_eq!(OwnMemory::read(&proc_root.path, &[100]), Some(900 * MIB));
        says(&proc_root, 101, &Rollup { anon: 3_000, file: 20_480, shmem: 72, locked: 0 }.text());
        assert_eq!(OwnMemory::read(&proc_root.path, &[100, 101]), Some(3_900 * MIB), "the server and its engine together");
    }

    #[test]
    fn a_run_gives_back_its_own_shared_pages() {
        let root = TestFolder::new("own-memory-rollup");
        let sample =
            "Pss_Anon: 21320384 kB\nPss_Shmem: 2094256 kB\nShared_Clean: 21452 kB\nShared_Dirty: 0 kB\nLocked: 2613176 kB\n";
        says(&root, 100, sample);
        assert_eq!(OwnMemory::read(&root.path, &[100]), Some(23_414_640 * OwnMemory::KIB));
    }

    #[test]
    fn dirty_pages_shared_by_two_or_three_are_not_promised() {
        let root = TestFolder::new("own-memory-dirty");
        for (holders, share, extra) in [(2, 1_048_576, 0), (2, 1_560_576, 512_000), (3, 699_050, 0), (3, 1_211_050, 162_474)] {
            let pids: Vec<_> = (100..100 + holders).collect();
            for &pid in &pids {
                let text = format!("Pss_Anon: 4096 kB\nPss_Shmem: {share} kB\nShared_Dirty: 2097152 kB\n");
                says(&root, pid, &text);
                assert_eq!(OwnMemory::read(&root.path, &[pid]), Some((4096 + extra) * OwnMemory::KIB), "{share}");
            }
            assert_eq!(OwnMemory::read(&root.path, &pids), Some(holders * (4096 + extra) * OwnMemory::KIB));
        }
    }

    #[test]
    fn absent_dirty_pages_are_not_a_zero_reading() {
        let root = TestFolder::new("own-memory-incomplete");
        let read = |fields: &str| {
            says(&root, 100, &format!("Pss_Anon: 1024 kB\n{fields}"));
            OwnMemory::read(&root.path, &[100])
        };
        for dirty in ["", "Shared_Dirty: -1 kB", "Shared_Dirty: 0 MB", "Shared_Dirty: unknown"] {
            assert_eq!(read(&format!("Pss_Shmem: 512 kB\n{dirty}")), Some(MIB));
        }
        assert_eq!(read("Pss_Shmem: 512 kB\nShared_Dirty: 0 kB"), Some(1536 * OwnMemory::KIB));
        assert_eq!(read("Shared_Dirty: 0 kB"), Some(MIB));
        assert_eq!(read("Pss_Shmem: 9223372036854775807 kB\nShared_Dirty: 0 kB"), None);
        assert_eq!(read("Pss_Shmem: 1 kB\nShared_Dirty: 9223372036854775807 kB"), Some(MIB));
    }

    /// A lock is not evidence of exclusive ownership.
    #[test]
    fn a_locked_file_is_not_promised() {
        let proc_root = TestFolder::new("own-memory-locked");
        says(&proc_root, 100, &Rollup { anon: 1_000, file: 18_000, shmem: 0, locked: 18_000 }.text());
        assert_eq!(OwnMemory::read(&proc_root.path, &[100]), Some(1_000 * MIB));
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
