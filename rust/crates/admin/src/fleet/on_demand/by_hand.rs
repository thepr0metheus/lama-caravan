//! The starts and the restarts asked past the switch (issue #751): the board's button, an agent. The switch reads the machine
//! by its reports, and between the stop and the start of a restart none names a run on the card — the rule gave the card to the one that
//! waited, and one of the two had no memory left (0 answers of 8 on the stand). From before the stop until a report names the new run, the
//! assembly is on its way onto its card (`CellView::coming`).
//!
//! Two of them may be asked in the same second, a person's and the group's own, and the machine takes one (#755): each has a mark of its own, and
//! the refusal of one ends no other.

use super::stopped::TransferStops;
use super::switch::OnDemandMemory;
use crate::fleet::server_cells::AssemblyRuns;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A start asked, or taken by its machine and not named by a report yet.
struct Asked {
    host: String,
    cell: String,
    /// The process of the run before it: a report made before its stop may come after the start.
    before: Option<i64>,
    /// A repeated report of the previous failure does not end the new start.
    failure: Option<Value>,
    /// When the machine took the start; none while it is asked.
    taken_at: Option<f64>,
    /// The card its group gave it for this start; none of a start its group was not asked about.
    given: Option<u32>,
}

/// The starts asked, each under a number of its own.
#[derive(Default)]
struct Asks {
    last: u64,
    starts: BTreeMap<u64, Asked>,
}

/// The starts asked past the switch.
#[derive(Default)]
pub(super) struct StartsByHand(Mutex<Asks>);

impl StartsByHand {
    /// A report heard so long after the machine took a start, and naming no run of it, is of a machine that lost it: it rebooted midway.
    const LOST: f64 = 10.0;

    fn lock(&self) -> MutexGuard<'_, Asks> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `cell` of machine `host` is being started past the switch, by no report yet.
    pub(super) fn under_way(&self, host: &str, cell: &str) -> bool {
        self.lock().starts.values().any(|asked| asked.cell == cell && asked.host == host)
    }

    /// Whether a start of `cell` is being asked of machine `host` at this moment: it answered none of it yet.
    pub(super) fn being_asked(&self, host: &str, cell: &str) -> bool {
        self.lock().starts.values().any(|asked| asked.cell == cell && asked.host == host && asked.taken_at.is_none())
    }

    /// The card its group gave `cell` of machine `host` for the start under way: its booking there, as a lane is of a start of the group's own.
    pub(super) fn given(&self, host: &str, cell: &str) -> Option<u32> {
        self.lock().starts.values().filter(|asked| asked.cell == cell && asked.host == host).find_map(|asked| asked.given)
    }

    fn begun(&self, asked: Asked) -> StartByHand<'_> {
        let mut asks = self.lock();
        asks.last += 1;
        let number = asks.last;
        asks.starts.insert(number, asked);
        StartByHand { starts: self, number, taken: false }
    }

    /// A report of machine `host`, heard at `now`: a start the machine took is over here once it is named — on its way, or running under
    /// another process than before.
    fn heard(&self, host: &str, report: &Value, now: f64) {
        self.lock().starts.retain(|_, asked| {
            let Some(taken_at) = asked.taken_at.filter(|_| asked.host == host) else {
                return true;
            };
            let new = |node: &Value| {
                AssemblyRuns::newly_failed(asked.failure.as_ref(), node)
                    || (AssemblyRuns::up(node) && TransferStops::pid(node).is_none_or(|pid| Some(pid) != asked.before))
            };
            let named = AssemblyRuns::nodes(report).into_iter().any(|(id, node)| id == asked.cell && new(node));
            !named && now <= taken_at + Self::LOST
        });
    }
}

/// A start being asked: forgotten with this value unless the machine took it. Another of the same cell is not its own to forget.
#[must_use]
pub struct StartByHand<'memory> {
    starts: &'memory StartsByHand,
    number: u64,
    taken: bool,
}

impl StartByHand<'_> {
    /// Its group gave it `card`.
    pub(super) fn onto(self, card: u32) -> Self {
        if let Some(asked) = self.starts.lock().starts.get_mut(&self.number) {
            asked.given = Some(card);
        }
        self
    }

    /// The machine took it at `now`: the next report that names the run ends it.
    pub fn taken(mut self, now: f64) {
        if let Some(asked) = self.starts.lock().starts.get_mut(&self.number) {
            asked.taken_at = Some(now);
        }
        self.taken = true;
    }
}

impl Drop for StartByHand<'_> {
    fn drop(&mut self) {
        if !self.taken {
            self.starts.lock().starts.remove(&self.number);
        }
    }
}

impl super::OnDemandGroups<'_> {
    /// A report in the same second as a start does not supersede the switch. A confirmed
    /// stop does, even when the next report is missing. Finish the write before replying.
    pub(in crate::fleet) fn stopped_by_hand(&self, cell: &str, asked: f64) {
        if self.held_on(cell).is_none() {
            return;
        }
        {
            // A switch pass writes back its own copy of the lanes. Take its turn only
            // after the scout call and the release of the build's lock.
            let _membership = self.app.on_demand.membership();
            let Some(view) = super::view::GroupView::all(self.app).into_iter().find(|view| view.cell(cell).is_some()) else {
                return;
            };
            let (now, may) = (self.app.now(), crate::topology::RouterOutputs::stand(self.app));
            let mut swaps = self.app.on_demand.swaps();
            let swap = swaps.entry(view.group.id.clone()).or_default();
            // If the pull failed, carry the other residents forward before disregarding the old report.
            if view.cell(cell).is_some_and(|one| one.up) {
                swap.keep_to(&view, now, may);
                swap.settled_at = now;
            }
            // Discovery after a controller restart does not mean the run just became ready.
            let started = swap.cell_failure_reset_at.get(cell).is_some_and(|at| *at as f64 >= asked.floor());
            let just_opened = swap.holds(cell).is_some_and(|(_, opened)| opened >= asked.floor());
            for lane in swap.lanes.values_mut().filter(|lane| lane.held(cell).is_some()) {
                lane.leave(cell, now);
            }
            if started && just_opened {
                swap.stopped_at_ready(cell, now);
            }
        }
        crate::topology::RouterOutputs::follow(self.app);
    }
}

impl OnDemandMemory {
    /// `cell` of machine `host` is started now, or started again, by its last report `record`: said before anything is asked of the machine.
    pub(in crate::fleet) fn starts_by_hand(&self, host: &str, cell: &str, record: &Value) -> StartByHand<'_> {
        let previous = AssemblyRuns::nodes(record).into_iter().find_map(|(id, node)| (id == cell).then_some(node));
        let before = previous.and_then(TransferStops::pid);
        let failure = previous.filter(|node| AssemblyRuns::failed(node)).cloned();
        self.by_hand.begun(Asked { host: host.to_string(), cell: cell.to_string(), before, failure, taken_at: None, given: None })
    }

    /// A report of machine `host`, under the document's lock that keeps it: what this controller keeps of the runs until a report says them.
    pub(in crate::fleet) fn heard(&self, host: &str, report: &Value, now: i64) {
        self.transfer_report(host, report, now);
        self.by_hand.heard(host, report, now as f64);
    }
}
