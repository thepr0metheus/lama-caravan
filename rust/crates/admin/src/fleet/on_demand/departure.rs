//! A removal ends membership immediately. A running answer keeps the process until the proxy has heard the new mark (#772).
//! The same eviction as for an outside holder owns the stop, including one sent before the removal.
use super::admission::Kept;
use super::demand::{Demand, ProxyDemand};
use super::evict::Eviction;
use super::stopped::TransferStops;
use super::view::GroupView;
use crate::app::App;
use crate::fleet::server_cells::AssemblyRuns;

#[derive(Debug, Clone)]
pub(super) struct Departure {
    host: String,
    pub(super) output: String,
    pid: Option<i64>,
}

impl Departure {
    /// A live run can have started an answer since the last proxy reading. Even a quiet one needs a reading after the mark.
    pub(super) fn before_removal(app: &App, group: &str, cell: &str) -> Option<Self> {
        let views = GroupView::all(app);
        let view = views.iter().find(|view| view.group.id == group)?;
        let run = view.cell(cell)?;
        let answering = || ProxyDemand::of(app).read().is_some_and(|demand| demand.of_cell(run).running > 0);
        if !run.up && !answering() && app.on_demand.pages.demand().get(cell).is_none_or(|page| page.running == 0) {
            return None;
        }
        Some(Self { host: view.group.host.clone(), output: run.output.clone(), pid: run.pid })
    }

    pub(super) fn wait(self, app: &App, group: &str, cell: &str) {
        let mut swaps = app.on_demand.swaps();
        let swap = swaps.entry(group.to_string()).or_default();
        let mut eviction = Eviction::seen(app.now());
        eviction.removal = Some(self);
        for lane in swap.lanes.values() {
            if let Some(stop) = lane.stopping.as_ref().filter(|stop| stop.cell == cell) {
                eviction.stop = Some((stop.said.clone(), cell.to_string()));
            }
        }
        swap.evicting.insert(cell.to_string(), eviction);
    }

    /// Never carry a stop to a different machine, a new membership or a replacement process.
    pub(super) fn belongs(&self, app: &App, view: &GroupView, cell: &str) -> bool {
        if self.host != view.group.host {
            return false;
        }
        app.admin.read(|doc| {
            let kept = Kept::of(doc);
            if kept.standing(&view.group, cell).is_err() || kept.group_of(cell).is_some() {
                return false;
            }
            let Some(record) = kept.section("hosts").and_then(|hosts| hosts.get(&self.host)) else { return false };
            AssemblyRuns::nodes(record).into_iter().any(|(id, node)| {
                id == cell && AssemblyRuns::up(node) && self.pid.is_none_or(|pid| TransferStops::pid(node) == Some(pid))
            })
        })
    }

    pub(super) fn finished(&self, demand: &Demand, cell: &str) -> bool {
        demand.of_output(&self.output).running == 0
            && demand.of_page(cell).running == 0
            && demand.checks.get(cell).is_none_or(|check| check.running == 0)
    }
}
