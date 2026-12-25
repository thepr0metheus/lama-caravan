//! The tick that keeps the board's picture fresh while one is watched (issue #85, stage 4), and the routers' outputs in line whoever watches (#769).
//!
//! A read of `/api/topology` pulled every scout's state (at most once in 5 s) and brought the routers' outputs in line, saving them
//! when they had moved: a read wrote, and each open tab asked the fleet for reports. A read now only says a board is watched. While one
//! is — a read within `WINDOW` — this tick pulls the scouts' state every `Paths::board_tick` (5 s), as reads did, whatever number of
//! tabs reads. The outputs were brought in line while a board was watched alone, so a read still decided whether the clients' file was written: an
//! engine that moved to another port was refused until somebody opened the board, and a file that was gone was written anew by a look at it. The tick
//! does that now when something the outputs are made of has changed, and while a model at work has not said what it is. A model says that itself, asked as
//! the outputs are assembled: one silent for a few seconds as a person changed a client went without its `inputs` until the next change, and the entry
//! refused pictures its reader took. One that hangs is asked less and less often (`written::Silences`).

use super::written::Seen;
use crate::app::App;
use crate::fleet::reports::FleetReads;
use crate::models::model_list::ModelList;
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

    /// One pass of the tick: while a board is watched, the scouts' state pulled; and the routers' outputs brought in line with what changed since the pass
    /// before, or with a model that had not said what it is, watched or not. With nothing changed and each model's word there, nobody is asked.
    pub fn pass(app: &App) {
        if app.board_watch.watched(app.now()) {
            FleetReads::refresh_from_scouts(app);
        }
        let seen = Seen {
            settings: app.admin.store().replacements(),
            clients: app.proxies.look().number,
            pools: app.cloud_file.look().number,
            models: ModelList::of(app).last().map(|rows| ModelList::stamp_of(&rows)),
        };
        // `moved` first: it keeps what it is shown.
        if app.outputs.moved(seen) || app.outputs.unsaid(app.now()) {
            RouterOutputs::follow(app);
        }
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
