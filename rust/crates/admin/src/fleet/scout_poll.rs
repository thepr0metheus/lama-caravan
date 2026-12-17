//! Work run in the background when kicked: the routers' outputs following the cells (`CellsFollow`).

use crate::app::App;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

/// Runs work in the background when kicked, once more after the run in flight when kicked meanwhile.
#[derive(Default)]
pub struct Rerun {
    state: Mutex<RerunState>,
    settled: Condvar,
}

#[derive(Default)]
struct RerunState {
    running: bool,
    again: bool,
}

impl Rerun {
    /// The work run, or once more after the run in flight; whether a thread started.
    pub fn kick(&self, app: &Arc<App>, pick: fn(&App) -> &Rerun, work: fn(&App)) -> bool {
        {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.running {
                state.again = true;
                return false;
            }
            state.running = true;
        }
        let held = Arc::clone(app);
        let started = std::thread::Builder::new().name("rerun".to_string()).spawn(move || {
            loop {
                work(&held);
                let rerun = pick(&held);
                let mut state = rerun.state.lock().unwrap_or_else(PoisonError::into_inner);
                if !state.again {
                    state.running = false;
                    rerun.settled.notify_all();
                    return;
                }
                state.again = false;
            }
        });
        if started.is_err() {
            self.state.lock().unwrap_or_else(PoisonError::into_inner).running = false;
            self.settled.notify_all();
            return false;
        }
        true
    }

    /// Waits until no run is in flight, the one after it included; whether that happened in `timeout`.
    pub fn idle(&self, timeout: Duration) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let (state, _) =
            self.settled.wait_timeout_while(state, timeout, |state| state.running).unwrap_or_else(PoisonError::into_inner);
        !state.running
    }
}
