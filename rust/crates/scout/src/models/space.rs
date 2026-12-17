//! What a disk is where a folder lies — how big, and what is free — where a copy or a move must fit, and where a shelf's
//! budget has its bound. A parameter of the shelves, so that the program asks the machine's disks and a test says its own
//! figure. Tests that asked the disk they ran on were refused for it: the test of the SSD cache's limit with under 5 GB
//! free on a Mac (2026-11-03), and 28 tests of copies and moves with under 2 GB free (2026-11-07). Since #164 the same
//! reader answers for the bound of a budget: the disk of the folder a test runs on would make that bound a different
//! number on every machine, and a rule about a limit cannot live in a figure nobody chose.
//!
//! Since #502 it also says which disk that is: the folder its file system is mounted on, and the block device under it by the
//! name the machine's list of disks gives it. The scout knew the shelf and knew the disks, in two answers with nothing between
//! them, and a page could not say that the SSD cache of the GPU machine and its model cache share one RAID 0 of two NVMe disks.

use os::Disk;
use serde_json::{Map, Value, json};
use std::path::Path;

/// What the disk under a folder says about itself: its whole size, the bytes free for this user, and where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    /// The disk's whole size, as the system says it.
    pub total: u64,
    /// The bytes free for this user.
    pub free: u64,
    /// The folder its file system is mounted on; `None` where the system does not say.
    pub mount: Option<String>,
    /// The block device that file system lies on, by its name in the machine's list of disks and arrays (`md127`,
    /// `nvme0n1p2`, `dm-0`); `None` where there is none to name: a network share, a FUSE mount, a system other than Linux.
    pub device: Option<String>,
}

impl Space {
    /// A disk of these figures, where nothing says which disk it is: a test's.
    pub fn of(total: u64, free: u64) -> Self {
        Self { total, free, mount: None, device: None }
    }

    /// As the board reads it, in the keys it uses for a shelf's disk. `mount` and `device` are said only where they are known:
    /// a key left out is a disk nobody named, the same as from a scout before #502, and never a name of nothing.
    pub fn reported(&self) -> Value {
        let mut out = Map::new();
        out.insert("totalBytes".to_string(), json!(self.total));
        out.insert("freeBytes".to_string(), json!(self.free));
        if let Some(mount) = &self.mount {
            out.insert("mount".to_string(), json!(mount));
        }
        if let Some(device) = &self.device {
            out.insert("device".to_string(), json!(device));
        }
        Value::Object(out)
    }

    /// The most a shelf may be told its models may take in all, on this disk (#164). `held` is what the shelf holds of its
    /// own — the copies of models and what its cells made from them — and counts as room, because the trim of a smaller
    /// budget frees it and the disk gives the space back to the models; what lies elsewhere on the disk is not room, and
    /// is not counted. A limit above this bound limits nothing: the shelf reaches the end of the disk before it reaches
    /// the limit, and eviction by the limit never happens — the owner, 2026-11-16, on a board that read «models take
    /// 810 GB, limit 900 GB» over a 916 GB disk with 97.7 GB free.
    pub fn bound(&self, held: u64) -> u64 {
        held.saturating_add(self.free).min(self.total)
    }
}

/// What the disk under a folder is.
pub trait SpaceUnder: Send + Sync {
    /// The bytes we may count for an ordinary file. A sparse hole frees nothing.
    fn allocation_bytes(&self, _path: &Path, meta: &std::fs::Metadata) -> u64 {
        use std::os::unix::fs::MetadataExt;
        meta.len().min(meta.blocks().saturating_mul(512))
    }

    /// The fast check during a transfer. System disks need no mount or device lookup here.
    fn free(&self, folder: &Path) -> Option<u64> {
        self.under(folder).map(|disk| disk.free)
    }

    /// The disk `folder` lies on; `None` when it does not say — and a bound nobody measured is not made up.
    fn under(&self, folder: &Path) -> Option<Space>;
}

/// The machine's disks, as the system says them.
pub struct SystemDisks;

impl SpaceUnder for SystemDisks {
    fn free(&self, folder: &Path) -> Option<u64> {
        Disk::usage(folder).map(|(_, free)| free)
    }

    fn under(&self, folder: &Path) -> Option<Space> {
        // A folder not made yet lies on the disk of the nearest one that is.
        let probe = folder.ancestors().find(|up| up.exists()).unwrap_or(folder);
        let (total, free) = Disk::usage(probe)?;
        Some(Space {
            total,
            free,
            mount: Disk::mount_point(probe).map(|mount| mount.display().to_string()),
            device: Disk::device(probe),
        })
    }
}

impl Space {
    pub(super) fn same(a: Option<&Self>, b: Option<&Self>) -> Option<bool> {
        let (a, b) = (a?, b?);
        if let (Some(first), Some(second)) = (&a.device, &b.device)
            && first != second
        {
            return Some(false);
        }
        let (first, second) = (a.mount.as_deref()?, b.mount.as_deref()?);
        if !first.starts_with('/') || !second.starts_with('/') {
            return None;
        }
        Some(first == second)
    }
}
