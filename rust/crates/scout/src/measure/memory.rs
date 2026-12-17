//! Copying memory with every core for a few seconds: how fast the cores read and write it. A copy reads its bytes once and writes them once,
//! and both cross the memory's bus: both are counted, so that the figure stands beside the bus's own.

use super::step::{Gauge, Reading};
use os::clock::Clock;
use std::sync::Arc;

/// The memory read by copies.
pub struct MemoryCopy {
    threads: usize,
    seconds: f64,
    bytes: usize,
    clock: Arc<dyn Clock>,
}

impl MemoryCopy {
    /// The bytes each side of the copies holds in all, split among the threads: far past every cache.
    const BYTES: usize = 512 << 20;
    /// What one thread copies at the least.
    const LEAST: usize = 4 << 20;

    /// Copies by `threads` threads for `seconds` on `clock`.
    pub fn new(threads: usize, seconds: f64, clock: Arc<dyn Clock>) -> Self {
        Self { threads, seconds, bytes: Self::BYTES, clock }
    }

    /// The same with `bytes` a side in all: a test copies a few megabytes, not a gigabyte.
    #[cfg(test)]
    pub fn sized(self, bytes: usize) -> Self {
        Self { bytes, ..self }
    }

    /// One thread's copies: its own pages, all touched before its clock starts, and the bytes it moved in its seconds. The threads wait for
    /// no one: one that did not start would hold the rest for ever, and their starts lie milliseconds apart in seconds of copying.
    fn copies(&self, each: usize) -> (u64, f64) {
        let source = vec![1_u8; each];
        let mut target = vec![0_u8; each];
        target.copy_from_slice(&source);
        let started = self.clock.monotonic();
        let mut bytes = 0_u64;
        while self.clock.monotonic() - started < self.seconds {
            target.copy_from_slice(&source);
            std::hint::black_box(&mut target);
            bytes += 2 * each as u64;
        }
        (bytes, self.clock.monotonic() - started)
    }
}

impl Gauge for MemoryCopy {
    fn read(&self) -> Result<Reading, String> {
        let threads = self.threads.max(1);
        let each = (self.bytes / threads).max(Self::LEAST);
        let counts: Vec<Option<(u64, f64)>> = std::thread::scope(|scope| {
            let started: Vec<_> = (0..threads)
                .map(|_| std::thread::Builder::new().name("memory-copy".to_string()).spawn_scoped(scope, || self.copies(each)))
                .collect();
            started.into_iter().map(|thread| thread.ok().and_then(|thread| thread.join().ok())).collect()
        });
        let counts: Vec<(u64, f64)> = counts.into_iter().flatten().collect();
        if counts.len() != threads {
            return Err("a thread of the copies did not run".to_string());
        }
        // The threads ran side by side: the memory gave all their bytes in the longest of their times.
        let bytes = counts.iter().map(|(bytes, _)| bytes).sum();
        let took = counts.iter().map(|(_, took)| *took).fold(0.0, f64::max);
        Ok(Reading::new(bytes, took))
    }
}
