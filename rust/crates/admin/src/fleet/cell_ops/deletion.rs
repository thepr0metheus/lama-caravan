//! A build deleted, whatever its machine says (#772): a machine switched off for good would keep it, its engine ID and its model file for ever.

use super::{CellAutostart, CellOps};
use crate::cloud::replacements::{PoolChanges, Replacements};
use crate::fleet::deleted_runs::DeletedRuns;
use crate::fleet::server_cells::ServerCells;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

impl CellOps<'_> {
    /// A build deleted, with the answers of `body` about the pools it was the last copy in. A choice that no longer holds refuses it; its machine never
    /// does.
    pub fn slot_delete(&self, body: &Value) -> Result<Value, AppError> {
        let answers = Replacements::for_deletion(self.app, &[ServerCells::asked_id(body)?], body)?;
        self.delete_answered(body, &answers)
    }

    /// Its autostart first, then its record with the answers, and its model last: while the record stands a start of it is let through (`DeletedRuns`).
    /// `stop` says what the machine answered: a build is deleted on a silent one as well, and whoever asked hears that its model may still run.
    pub(crate) fn delete_answered(&self, body: &Value, answers: &PoolChanges) -> Result<Value, AppError> {
        let (id, host_id, _) = self.slot_by_id(ServerCells::asked_id(body)?)?;
        let autostart = CellAutostart::of(self.app).forget(&host_id, &id);
        let removed = ServerCells::of(self.app).delete_answered(&id, answers);
        let saved = self.app.admin.save();
        let stop = DeletedRuns::stop(self.app, &host_id, &id);
        saved.map_err(|error| AppError::with_status(format!("could not save deletion of {id}: {error}"), 500))?;
        let mut out = json!({"ok": true, "removed": removed, "stop": stop});
        if let Some(autostart) = autostart {
            Coerce::put(&mut out, "autostart", autostart);
        }
        Ok(out)
    }
}
