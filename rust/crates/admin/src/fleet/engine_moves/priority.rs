//! A confirmed stop from the machine page overrides a restart, including one that has already sent a start.
//! Only the two operations on that build wait for each other. Neither the document nor group membership is locked across a scout call.

use super::{AppError, Coerce, EngineMoves, Value};
use std::sync::{Arc, Mutex, PoisonError, Weak};

impl super::MovesMemory {
    /// One lock per build with an operation in flight. No entry keeps the build's lock alive.
    pub(super) fn for_cell(&self, cell: &str) -> Arc<Mutex<()>> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("engine move for the build");
        let mut cells = self.cells.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(active) = cells.get(cell).and_then(Weak::upgrade) {
            return active;
        }
        cells.retain(|_, lock| lock.strong_count() != 0);
        let lock = Arc::new(Mutex::new(()));
        cells.insert(cell.to_string(), Arc::downgrade(&lock));
        lock
    }
}

impl EngineMoves<'_> {
    /// A refused stop leaves the restart responsible for the next start.
    pub(crate) fn stop_by_hand(&self, cell: &str, stop: impl FnOnce() -> Result<Value, AppError>) -> Result<Value, AppError> {
        let lock = self.app.engine_moves.for_cell(cell);
        let _action = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let reply = stop()?;
        if Coerce::truthy(reply.get("ok")) {
            for (engine, job) in self.jobs() {
                if job.cell == cell {
                    self.write(&engine, |_, kept| {
                        kept.restarts.retain(|one| one.cell != cell || !one.pending());
                        Ok(())
                    })?;
                }
            }
        }
        Ok(reply)
    }
}
