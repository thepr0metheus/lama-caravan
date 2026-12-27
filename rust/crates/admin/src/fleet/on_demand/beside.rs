//! The starts under way on a group's machine apart from its own (issue #454). A machine has a group on each card it gives one, and its
//! memory is one for every card (the owner, 2026-11-30, issue #317): a start of one group is weighed against what the others are starting
//! (`OnDemandSwitch::short_of_ram`), and no start is decided while another of the machine is under way (`plan.rs`) — the rules one group a
//! machine kept by being alone. The freshness of a machine's word stays each group's own (`GroupSwap::settled_at`): the coordinator's word
//! of 2026-12-02, «новое окно свежести не выдумывай».
//!
//! Read off the swaps this controller keeps of the machine's other groups at the moment of a pass: those the pass went over before as it
//! left them, the others as the last pass did.

use super::switch::{GroupSwap, SwapPhase};
use super::view::{CellView, GroupView};
use std::collections::BTreeMap;

/// What the machine's other groups are starting now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MachineStarts {
    /// How many starts are under way on them.
    pub count: usize,
    /// What the last runs of those starts held of the machine's memory, MiB: a start of one never measured counts nothing, as one of the
    /// group's own does.
    pub ram_mib: f64,
}

impl MachineStarts {
    /// The starts of the groups of `views` on the machine of `view`, but for its own, by `swaps` as this controller keeps them. A group no
    /// pass went over yet has no swap kept, and starts nothing itself.
    pub fn of(views: &[GroupView], view: &GroupView, swaps: &BTreeMap<String, GroupSwap>) -> Self {
        let neighbours = views.iter().filter(|other| other.group.host == view.group.host && other.group.id != view.group.id);
        let mut starts = Self::default();
        for other in neighbours {
            let lanes = swaps.get(&other.group.id).into_iter().flat_map(|swap| swap.lanes.values());
            let started: Vec<(&str, bool)> = lanes
                .filter_map(|lane| match &lane.phase {
                    SwapPhase::Starting { to, .. } => Some((to.as_str(), lane.adopted())),
                    _ => None,
                })
                .collect();
            // One started past the switch takes the same memory (#751), and holds up nobody's start: it may hang as it loads.
            starts.count += started.iter().filter(|(_, adopted)| !adopted).count();
            let coming = other.cells.iter().filter(|cell| cell.arriving() || started.iter().any(|(to, _)| *to == cell.cell));
            starts.ram_mib += coming.filter_map(CellView::reserved_ram).sum::<f64>();
        }
        starts
    }

    /// Whether a start is under way on another group of the machine.
    pub fn any(&self) -> bool {
        self.count > 0
    }
}

impl CellView {
    /// A move to a different engine ID invalidates the estimate for ordinary starts. Keep
    /// the previous process's RAM for the restart itself until the move releases its place.
    pub(super) fn reserved_ram(&self) -> Option<f64> {
        if self.restarting { self.last_run.get("ramMiB").and_then(serde_json::Value::as_f64) } else { self.ram_mib() }
    }
}
