//! Reading a file past the cache for a few seconds, from its start round to its start again: how fast its disk gives it.

use super::step::{Gauge, Reading};
use os::PageCache;
use os::clock::Clock;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::Arc;

/// A disk read by one of its files.
pub struct DiskRead {
    file: PathBuf,
    seconds: f64,
    clock: Arc<dyn Clock>,
}

impl DiskRead {
    /// One read: long enough for the disk to stream, a multiple of every block size.
    const CHUNK: usize = 8 << 20;
    /// What a read past the cache aligns its buffer to.
    const ALIGN: usize = 4096;

    /// `file` read for `seconds` on `clock`.
    pub fn new(file: PathBuf, seconds: f64, clock: Arc<dyn Clock>) -> Self {
        Self { file, seconds, clock }
    }
}

impl Gauge for DiskRead {
    fn read(&self) -> Result<Reading, String> {
        let mut file =
            PageCache::open_past(&self.file).map_err(|error| format!("its file system reads only through the cache: {error}"))?;
        let mut space = vec![0_u8; Self::CHUNK + Self::ALIGN];
        let pad = space.as_ptr().align_offset(Self::ALIGN);
        let buffer =
            space.get_mut(pad..pad + Self::CHUNK).ok_or_else(|| "no buffer aligned for a read past the cache".to_string())?;
        let started = self.clock.monotonic();
        let mut bytes = 0_u64;
        let mut at_end = false;
        while self.clock.monotonic() - started < self.seconds {
            let read = file.read(buffer).map_err(|error| format!("a read failed: {error}"))?;
            if read == 0 {
                if at_end {
                    return Err("its file is empty".to_string());
                }
                at_end = true;
                file.seek(SeekFrom::Start(0)).map_err(|error| format!("a read failed: {error}"))?;
                continue;
            }
            at_end = false;
            bytes += read as u64;
        }
        Ok(Reading::new(bytes, self.clock.monotonic() - started))
    }
}
