//! A removal ends membership immediately. A running answer keeps the process until the proxy has heard the new mark (#772).
//! The same eviction as for an outside holder owns the stop, including one sent before the removal.
use super::admission::{GroupRules, Kept};
use super::demand::{Demand, ProxyDemand};
use super::evict::Eviction;
use super::stopped::TransferStops;
use super::view::GroupView;
use crate::app::App;
use crate::fleet::server_cells::AssemblyRuns;
use rules::OnDemandState;

/// What the name of a removed assembly says to a request while the assembly leaves (#793). The marks are the name's, and its machine's entry gives a
/// request to any running assembly that answers to it: nobody chooses which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Name {
    /// Nobody else answers to it: it is closed.
    Closed,
    /// Another assembly that answers to it runs: it stays open, and the one that leaves waits for a moment without an answer on the name.
    Shared,
    /// That moment came, or the time for it is over: the requests wait until the one that leaves has stopped, and the other answers them.
    Held,
}

#[derive(Debug, Clone)]
pub(super) struct Departure {
    host: String,
    pub(super) output: String,
    pid: Option<i64>,
    name: Name,
    /// How long an open name waits for a moment without an answer: as long as the group waits for an agent of its own.
    open_till: f64,
    /// Whether that is over, or somebody of the group waited for the card before: the name opens no more while this one leaves.
    due: bool,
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
        let open_till = app.now() + view.group.stay().wait;
        let (host, output) = (view.group.host.clone(), run.output.clone());
        Some(Self { host, output, pid: run.pid, name: Name::Closed, open_till, due: false })
    }

    pub(super) fn wait(mut self, app: &App, group: &str, cell: &str) {
        let shared = self.twin_runs(app, cell);
        let mut swaps = app.on_demand.swaps();
        let swap = swaps.entry(group.to_string()).or_default();
        let mut eviction = Eviction::seen(app.now());
        // Taken out, put back and taken out again before its machine answered: it was told once (#793).
        eviction.stop = swap.evicting.remove(cell).and_then(|before| before.stop);
        for lane in swap.lanes.values() {
            if let Some(stop) = lane.stopping.as_ref().filter(|stop| stop.cell == cell) {
                eviction.stop = Some((stop.said.clone(), cell.to_string()));
            }
        }
        if shared {
            self.name = if eviction.stop.is_some() { Name::Held } else { Name::Shared };
        }
        eviction.removal = Some(self);
        swap.evicting.insert(cell.to_string(), eviction);
    }

    /// The mark of its name while it leaves; none where the name stays open.
    pub(super) fn mark(&self) -> Option<OnDemandState> {
        match self.name {
            Name::Closed => Some(OnDemandState::Off("removed from the group".to_string())),
            Name::Shared => None,
            Name::Held => Some(OnDemandState::Held),
        }
    }

    /// Whether another assembly answers to its name.
    pub(super) fn shares_its_name(&self) -> bool {
        self.name != Name::Closed
    }

    /// What its name says from now on: `quiet` when nothing runs on it by the machine's and the proxy's last word, `waited` when somebody of the group
    /// waits for the card. Whether that changed: the proxy has yet to hear it. A request that came in before a hold was heard is answered, with the
    /// name open again — until its time is over: under answers that overlap no quiet moment comes, and the card was the leaving one's for ever.
    /// Nothing is held while the machine is not `heard`: nobody stops the one that leaves then, and a request would wait with no end.
    pub(super) fn turns_its_name(&mut self, app: &App, cell: &str, heard: bool, quiet: bool, waited: bool) -> bool {
        self.due |= waited || app.now() >= self.open_till;
        let next = if !self.twin_runs(app, cell) {
            Name::Closed
        } else if quiet || (self.due && heard) {
            Name::Held
        } else {
            Name::Shared
        };
        std::mem::replace(&mut self.name, next) != next
    }

    /// Whether another assembly of its machine runs under its name: the one the machine serves it by now, whatever is saved for its next launch.
    fn twin_runs(&self, app: &App, cell: &str) -> bool {
        app.admin.read(|doc| {
            let rules = GroupRules::of(app, doc);
            let Some(record) = rules.kept.section("hosts").and_then(|hosts| hosts.get(&self.host)) else { return false };
            let output = |other: &str| rules.kept.slot(other).map(|slot| rules.output_of(&self.host, record, other, slot));
            let mut others =
                AssemblyRuns::nodes(record).into_iter().filter(|(other, node)| other != cell && AssemblyRuns::up(node));
            others.any(|(other, _)| output(&other).as_ref() == Some(&self.output))
        })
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
