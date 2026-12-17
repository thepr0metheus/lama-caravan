//! A confirmed move or deletion withdraws both the boot entry and the old run's restart (#680).

use super::{Attempts, Autostart};
use crate::cells::records::CellRecords;
use serde_json::{Map, Value};

impl Autostart {
    /// A deletion or move can be reported outside the boot queue. An older report cannot remove a later replacement.
    pub(super) fn forget_reported(&self, attempts: &mut Attempts, revision: u64, sent: &Map<String, Value>, answer: &Value) {
        let forgotten = answer.get(rules::AutostartRecovery::FORGET_IDS).and_then(Value::as_array);
        for id in forgotten.into_iter().flatten().filter_map(Value::as_str) {
            if sent.contains_key(id) && attempts.current(id, revision) && self.entries().contains_key(id) {
                self.forget(attempts, id);
            }
        }
    }

    /// Ordinary changes to autostart do not revoke a run. Keep the restart lock through the same state write
    /// so registration of a new run cannot slip between the in-memory refusal and the one kept for adoption.
    pub(super) fn forget(&self, attempts: &mut Attempts, id: &str) {
        let cell = self.cells.table.find(id);
        let mut restart = cell.as_ref().map(|cell| cell.restart());
        if let Some(restart) = restart.as_mut() {
            restart.revoked = true;
        }
        self.write_entry(attempts, id, None, |doc| CellRecords::revoke_restart(doc, id));
    }
}
