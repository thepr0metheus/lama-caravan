//! A report can have been sampled before a successful transfer stop but delivered afterwards (#734).
//! The old PID needs two independent sightings. A GET or a switch pass is never a sighting.
use super::switch::OnDemandMemory;
use crate::fleet::server_cells::AssemblyRuns;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

struct Stopped {
    host: String,
    pid: i64,
    at: f64,
    seen: bool,
}

/// One entry per transferred assembly until confirmation or departure. Lanes vanish after stop,
/// and the switch writes back a clone of the swap, so a report cannot safely update a lane.
#[derive(Default)]
pub(super) struct TransferStops(Mutex<BTreeMap<String, Stopped>>);

impl TransferStops {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Stopped>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn pid(node: &Value) -> Option<i64> {
        node.get("pid").and_then(Value::as_i64).filter(|pid| *pid > 1 && node.get("running") == Some(&Value::Bool(true)))
    }

    pub(super) fn remember(&self, host: &str, cell: &str, pid: i64, at: f64) {
        self.lock().insert(cell.to_string(), Stopped { host: host.to_string(), pid, at, seen: false });
    }

    pub(super) fn forget(&self, cell: &str) {
        self.lock().remove(cell);
    }

    pub(super) fn unconfirmed(&self, host: &str, cell: &str) -> bool {
        self.lock().get(cell).is_some_and(|stop| stop.host == host && stop.seen)
    }
}

impl OnDemandMemory {
    /// Under the same document lock as the host record. Only this host's consecutive reports count,
    /// including two delivered within one second. An empty report breaks the streak but an earlier
    /// sample can still arrive after it. Neither the scout's clock nor a timer orders these reports.
    pub(in crate::fleet) fn transfer_report(&self, host: &str, report: &Value, now: i64) {
        let mut stops = self.stops.lock();
        if !stops.values().any(|stop| stop.host == host) {
            return;
        }
        let nodes = AssemblyRuns::nodes(report);
        stops.retain(|cell, stop| {
            if stop.host != host {
                return true;
            }
            let same =
                now as f64 > stop.at && nodes.iter().any(|(id, node)| id == cell && TransferStops::pid(node) == Some(stop.pid));
            let confirmed = same && stop.seen;
            stop.seen = same;
            !confirmed
        });
    }
}
