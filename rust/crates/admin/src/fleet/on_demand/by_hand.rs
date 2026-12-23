//! The starts and the restarts asked past the switch (issue #751): the board's button, a schedule, an agent. The switch reads the machine
//! by its reports, and between the stop and the start of a restart none names a run on the card — the rule gave the card to the one that
//! waited, and one of the two had no memory left (0 answers of 8 on the stand). From before the stop until a report names the new run, the
//! assembly is on its way onto its card (`CellView::coming`).

use super::stopped::TransferStops;
use super::switch::OnDemandMemory;
use crate::fleet::server_cells::AssemblyRuns;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A start asked, or taken by its machine and not named by a report yet.
struct Asked {
    host: String,
    /// The process of the run before it: a report made before its stop may come after the start.
    before: Option<i64>,
    /// When the machine took the start; none while it is asked.
    taken_at: Option<f64>,
}

/// The starts asked past the switch, by cell.
#[derive(Default)]
pub(super) struct StartsByHand(Mutex<BTreeMap<String, Asked>>);

impl StartsByHand {
    /// A report heard so long after the machine took a start, and naming no run of it, is of a machine that lost it: it rebooted midway.
    const LOST: f64 = 10.0;

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Asked>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `cell` of machine `host` is being started past the switch, by no report yet.
    pub(super) fn under_way(&self, host: &str, cell: &str) -> bool {
        self.lock().get(cell).is_some_and(|asked| asked.host == host)
    }

    /// A report of machine `host`, heard at `now`: a start the machine took is over here once it is named — on its way, or running under
    /// another process than before.
    fn heard(&self, host: &str, report: &Value, now: f64) {
        self.lock().retain(|cell, asked| {
            let Some(taken_at) = asked.taken_at.filter(|_| asked.host == host) else {
                return true;
            };
            let new =
                |node: &Value| AssemblyRuns::up(node) && TransferStops::pid(node).is_none_or(|pid| Some(pid) != asked.before);
            let named = AssemblyRuns::nodes(report).into_iter().any(|(id, node)| id == *cell && new(node));
            !named && now <= taken_at + Self::LOST
        });
    }
}

/// A start being asked: forgotten with this value unless the machine took it.
#[must_use]
pub struct StartByHand<'memory> {
    starts: &'memory StartsByHand,
    cell: String,
    taken: bool,
}

impl StartByHand<'_> {
    /// The machine took it at `now`: the next report that names the run ends it.
    pub fn taken(mut self, now: f64) {
        if let Some(asked) = self.starts.lock().get_mut(&self.cell) {
            asked.taken_at = Some(now);
        }
        self.taken = true;
    }
}

impl Drop for StartByHand<'_> {
    fn drop(&mut self) {
        if !self.taken {
            self.starts.lock().remove(&self.cell);
        }
    }
}

impl OnDemandMemory {
    /// `cell` of machine `host` is started now, or started again, by its last report `record`: said before anything is asked of the machine.
    pub(in crate::fleet) fn starts_by_hand(&self, host: &str, cell: &str, record: &Value) -> StartByHand<'_> {
        let before =
            AssemblyRuns::nodes(record).into_iter().find_map(|(id, node)| (id == cell).then(|| TransferStops::pid(node))?);
        self.by_hand.lock().insert(cell.to_string(), Asked { host: host.to_string(), before, taken_at: None });
        StartByHand { starts: &self.by_hand, cell: cell.to_string(), taken: false }
    }

    /// A report of machine `host`, under the document's lock that keeps it: what this controller keeps of the runs until a report says them.
    pub(in crate::fleet) fn heard(&self, host: &str, report: &Value, now: i64) {
        self.transfer_report(host, report, now);
        self.by_hand.heard(host, report, now as f64);
    }
}
