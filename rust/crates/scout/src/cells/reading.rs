//! How a run's reading of its model is looked at: how fast it reads while it loads, and what it maps of its files. Each is kept for one process.

use crate::models::pace::CopyPace;
use crate::process::MappedFiles;

/// How fast a cell's run reads: the window of its bytes read, kept for one process. A new run of the cell starts the window again, and a count that went back (a child that left) does too.
#[derive(Debug, Default)]
pub struct RunPace {
    pid: i64,
    pace: CopyPace,
}

impl RunPace {
    /// The run's bytes read now; its pace over the last seconds, or `None` while not measured.
    pub fn read(&mut self, pid: i64, done: Option<i64>, now: f64) -> Option<i64> {
        let done = done?;
        if pid != self.pid {
            self.pid = pid;
            self.pace = CopyPace::default();
        }
        self.pace.add(done, now);
        self.pace.rate()
    }
}

/// What a running cell maps of each of its model files (`MappedFiles`, #502, #516), read again no more often than every `EVERY` seconds: `smaps`
/// walks the pages of every map, and the map of a 100 GB model is millions of them, while a heartbeat and a board's poll both ask
/// every few seconds. Kept for one process: a new run of the cell is looked at afresh.
#[derive(Debug, Default)]
pub struct MapLook {
    pid: i64,
    at: Option<f64>,
    said: Option<MappedFiles>,
}

impl MapLook {
    const EVERY: f64 = 30.0;

    /// The last look at the run of `pid`, while it is fresh at `now`; `None`: look again. The look itself is taken with the cell's
    /// lock let go, as every slow question of a cell is, and kept here after (`keep`).
    pub fn fresh(&self, pid: i64, now: f64) -> Option<Option<MappedFiles>> {
        (self.pid == pid && self.at.is_some_and(|at| now - at < Self::EVERY)).then(|| self.said.clone())
    }

    /// What a look at the run of `pid` at `now` said.
    pub fn keep(&mut self, pid: i64, now: f64, said: Option<MappedFiles>) {
        *self = Self { pid, at: Some(now), said };
    }
}
