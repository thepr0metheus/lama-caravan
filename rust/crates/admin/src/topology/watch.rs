//! Whether a board is being watched, and the tick that keeps its picture fresh while one is (issue #85, stage 4).
//!
//! A read of `/api/topology` pulled every scout's state (at most once in 5 s) and brought the routers' outputs in line, saving them
//! when they had moved: a read wrote, and each open tab asked the fleet for reports. A read now only says a board is watched. While one
//! is — a read within `WINDOW` — this tick pulls the scouts' state and brings the routers' outputs in line every `Paths::board_tick`
//! (5 s), as reads did, whatever number of tabs reads. With no board open the scouts' heartbeats, the writes and `CellsFollow` keep the
//! record and the outputs as they always did.

use crate::app::App;
use crate::fleet::reports::FleetReads;
use crate::topology::RouterOutputs;
use std::sync::atomic::{AtomicI64, Ordering};

/// The moment of the last read of the board.
#[derive(Default)]
pub struct BoardWatch {
    /// The controller's moment of the last read, whole seconds; 0 while none came.
    last_read: AtomicI64,
}

impl BoardWatch {
    /// How long after a read a board counts as watched, seconds: a page reads every second and a half while it is open.
    pub const WINDOW: i64 = 30;

    /// A read of the board at `now` (the controller's clock, seconds).
    pub fn seen(&self, now: f64) {
        self.last_read.store(now as i64, Ordering::Relaxed);
    }

    /// Whether a board was read within `WINDOW` of `now`.
    pub fn watched(&self, now: f64) -> bool {
        let last = self.last_read.load(Ordering::Relaxed);
        last > 0 && (now as i64) - last <= Self::WINDOW
    }

    /// One pass of the tick: while a board is watched, the scouts' state pulled and the routers' outputs brought in line.
    pub fn pass(app: &App) {
        if !app.board_watch.watched(app.now()) {
            return;
        }
        FleetReads::refresh_from_scouts(app);
        RouterOutputs::follow(app);
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_is_watched_for_a_while_after_a_read() {
        let watch = BoardWatch::default();
        assert!(!watch.watched(1000.0), "negative: no read yet, no board watched");
        watch.seen(1000.0);
        assert!(watch.watched(1000.0) && watch.watched(1030.0), "within the window of the last read");
        assert!(!watch.watched(1031.0), "negative: a page closed half a minute ago watches nothing");
    }
}
