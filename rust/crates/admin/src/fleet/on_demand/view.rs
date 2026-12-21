//! What the switch of an on-demand group reads of the document at one pass (issue #302): each group with its machine's last report,
//! and each assembly with the output its machine's entry names it by, what its machine said of its run, and what its last run took;
//! and what else holds the group's cards (issue #333, `holders.rs`).
//! Read under the document's lock at once and let go: the switch asks scouts and the proxy over the network, and never with the lock.

use super::OnDemandGroups;
use super::admission::GroupRules;
use super::holders::CardHolder;
use super::placement::{CardRoom, Mover};
use super::transfer::TransferPlan;
use crate::app::App;
use crate::domain::assembly::AssemblyFields;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::gpu_release::GpuRelease;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::server_cells::{AssemblyRuns, RunMeasure};
use rules::Coerce;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// One assembly of a group, as the document says it now.
#[derive(Debug, Clone, PartialEq)]
pub struct CellView {
    /// Its cell's id.
    pub cell: String,
    /// The output its machine's entry names it by (`MachineOutputs::output_id`).
    pub output: String,
    /// Whether its machine's last report names its process running.
    pub up: bool,
    /// Whether the running assembly answered its health check on the scout.
    pub ready: bool,
    /// Whether its machine's last report names its start on its way, not running yet (`AssemblyRuns::up`).
    pub coming: bool,
    /// What its machine's last report said of a start that failed, and when the controller first heard the run end, if known.
    pub error: Option<(String, Option<i64>)>,
    /// What its last run took (`RunMeasure::of`).
    pub last_run: Value,
    /// What this running copy holds now, by card. Its startup measurement remains the cost of a future start.
    pub(super) resident_mib: Option<BTreeMap<u32, f64>>,
    /// What its card is chosen by (issue #317).
    pub mover: Mover,
    /// The card it runs on: where its group last started it (`OnDemandGroups::PLACED`), else the one card of its settings. Where it goes
    /// next is `mover`'s to choose.
    pub card: Option<u32>,
    /// Whether the old process is still reported up. None outside a transfer from another group's card (#734).
    pub(super) transfer_running: Option<bool>,
    /// The cell process itself, not an arbitrary GPU client.
    pub(super) pid: Option<i64>,
    /// One sighting of the process whose stop was accepted. It still reserves space but cannot prove readiness.
    pub(super) unconfirmed: bool,
}

impl CellView {
    /// The primary of a pair stays fixed. For a single board the last placement takes precedence over the settings.
    pub(super) fn current_card(slot: &Value, mover: &Mover) -> Option<u32> {
        let placed = slot.get(OnDemandGroups::PLACED).and_then(Value::as_u64).and_then(|card| u32::try_from(card).ok());
        mover.pair.map(|[primary, _]| primary).or(placed).or(mover.set_card)
    }

    /// What its last run held of the machine's memory, MiB; none where that run was not measured as the assembly stands.
    pub fn ram_mib(&self) -> Option<f64> {
        let measured = self.last_run.get("state").and_then(Value::as_str) == Some("measured");
        self.last_run.get("ramMiB").and_then(Value::as_f64).filter(|_| measured)
    }
}

/// One group, as the document says it now.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupView {
    /// The record.
    pub group: OnDemandGroup,
    /// Its assemblies that are kept, in the group's order: one whose slot is gone, or is another machine's, is no assembly of it here.
    pub cells: Vec<CellView>,
    /// When its machine last reported, this controller's clock; none for a machine not heard since this controller started.
    pub reported_at: Option<f64>,
    /// The machine's memory free at its last report, MiB; none where it said none.
    pub free_ram_mib: Option<f64>,
    /// The assemblies apart from the group's own that hold its cards, by that report (issue #333).
    pub held_by: Vec<CardHolder>,
    /// The machine's cards, as that report said them (issue #317).
    pub rooms: Vec<CardRoom>,
}

impl GroupView {
    /// A booking cannot extend a machine report's lifetime, even for a watchdog restart.
    pub(super) fn current_report(app: &App, reported_at: Option<f64>, now: f64) -> bool {
        reported_at.is_some_and(|at| now - at <= app.paths.host_report_ttl as f64)
    }

    /// The assembly `cell` of the group.
    pub fn cell(&self, cell: &str) -> Option<&CellView> {
        self.cells.iter().find(|view| view.cell == cell)
    }

    /// The cards of the group an assembly of no group holds (issue #333): every card of it where one holds cards nobody can name.
    pub fn held_cards(&self) -> BTreeSet<u32> {
        let named = self.held_by.iter().map(|holder| holder.cards.clone().unwrap_or_else(|| self.group.cards().to_vec()));
        named.flatten().collect()
    }

    /// Every group that reads, as the document says it now.
    pub fn all(app: &App) -> Vec<Self> {
        let Ok(fields) = AssemblyFields::read(&app.runners) else {
            return Vec::new();
        };
        app.admin.read(|doc| {
            let rules = GroupRules::of(app, doc);
            let groups = rules.kept.groups().into_iter().filter_map(|(_, read)| read.ok());
            groups.map(|group| Self::of(&rules, &fields, group)).collect()
        })
    }

    /// The view of `group` over one reading of the document.
    pub(super) fn of(rules: &GroupRules<'_, '_>, fields: &AssemblyFields, group: OnDemandGroup) -> Self {
        // absent-ok: a machine of no record reports nothing: no cell of it runs, and none was heard.
        let record = rules.kept.section("hosts").and_then(|hosts| hosts.get(&group.host)).cloned().unwrap_or(Value::Null);
        let nodes = AssemblyRuns::nodes(&record);
        // absent-ok: a machine of no record has no card an assembly's settings could name.
        let machine = rules.kept.machine(&group.host).unwrap_or_default();
        let cells = group
            .cells
            .iter()
            .filter_map(|cell| {
                let slot = rules.kept.standing(&group, cell).ok()?.slot;
                let node = nodes.iter().find(|(id, _)| id == cell).map(|(_, node)| *node);
                let pid = node.and_then(super::stopped::TransferStops::pid);
                let unconfirmed = rules.app.on_demand.stops.unconfirmed(&group.host, cell);
                let running = node.is_some_and(|node| Coerce::truthy(node.get("running")));
                let up = running && !unconfirmed;
                let ready = up && node.and_then(|node| node.get("ready")).is_some_and(Value::is_object);
                let coming = !running && node.is_some_and(AssemblyRuns::up);
                let error = node.filter(|node| AssemblyRuns::failed(node)).map(|node| {
                    (Coerce::stripped(node.get("lastError")), AssemblyRuns::last_stop(slot).get("at").and_then(Value::as_i64))
                });
                let output = MachineOutputs::output_id(&group.host, &rules.name(cell, slot));
                let last_run = RunMeasure::of(fields, slot);
                let resident_mib = node
                    .filter(|_| up && nodes.iter().filter(|(id, _)| id == cell).count() == 1)
                    .and_then(|node| GpuRelease::measured(&record, record.get("gpus")?.as_array()?, node));
                let mover = rules.mover(cell, slot, &machine, &last_run);
                let card = CellView::current_card(slot, &mover);
                let transfer_running = card
                    .filter(|card| {
                        slot.get(TransferPlan::REVISION).is_some_and(Value::is_string)
                            && rules.other_groups(&group).any(|other| other.cards().contains(card))
                    })
                    .map(|_| node.is_some_and(AssemblyRuns::up));
                Some(CellView {
                    cell: cell.clone(),
                    output,
                    up,
                    ready,
                    coming,
                    error,
                    last_run,
                    resident_mib,
                    mover,
                    card,
                    transfer_running,
                    pid,
                    unconfirmed,
                })
            })
            .collect();
        let reported_at = record.get("lastSeen").and_then(Value::as_f64);
        let ram = record.get("cpu").and_then(|cpu| cpu.get("ram"));
        let gb = |key: &str| ram.and_then(|ram| ram.get(key)).and_then(Coerce::float);
        let free_ram_mib = gb("totalGb").zip(gb("usedGb")).map(|(total, used)| (total - used).max(0.0) * 1024.0);
        let held_by = rules.holders(&group);
        Self { group, cells, reported_at, free_ram_mib, held_by, rooms: CardRoom::of_record(&record) }
    }
}

/// The evidence used both for transfer admission and for the panel. Only a complete report establishes absence.
pub(super) enum ReportedRun {
    Unknown,
    Stopped,
    Starting,
    /// Physical GPUs identified by the machine, if it could enumerate processes.
    Running(Option<Vec<u32>>),
}

impl ReportedRun {
    pub(super) fn of(record: &Value, cell: &str) -> Self {
        let Some(reported) = record.get("llamaNodes").and_then(Value::as_array) else { return Self::Unknown };
        let nodes = AssemblyRuns::nodes(record);
        // With no cells the scout's first_view is an anonymous idle row, copied into the empty list by HostReport.
        if nodes.len() != reported.len() {
            if let [only] = reported.as_slice()
                && nodes.is_empty()
                && only["phase"] == "idle"
                && only["running"] == false
                && only["id"].is_null()
                && only["port"].is_null()
                && only["pid"].is_null()
                && only.get("pids").is_none_or(|pids| pids.as_array().is_some_and(Vec::is_empty))
            {
                return Self::Stopped;
            }
            return Self::Unknown;
        }
        let mut mine = nodes.into_iter().filter(|(id, _)| id == cell);
        let Some((_, node)) = mine.next() else { return Self::Stopped };
        if mine.next().is_some() {
            return Self::Unknown;
        }
        let found = GroupRules::found_on(record, node);
        match (node.get("running").and_then(Value::as_bool), node.get("phase").and_then(Value::as_str)) {
            // The scout reports an empty phase for a stopped CellProcess.
            (Some(false), Some("" | "idle" | "stopped" | "error")) if found.is_none() => Self::Stopped,
            (Some(true), Some("running")) => Self::Running(found),
            (Some(false), _) if AssemblyRuns::up(node) => Self::Starting,
            _ => Self::Unknown,
        }
    }

    /// A pair is ordered by its primary device, not by the order of the machine's process list.
    pub(super) fn card(&self, cell: &CellView) -> Option<u32> {
        match self {
            Self::Running(None) => cell.card,
            Self::Running(Some(seen)) => match cell.mover.pair {
                Some([primary, _]) => seen.contains(&primary).then_some(primary),
                None if seen.len() == 1 => seen.first().copied(),
                None => None,
            },
            _ => None,
        }
    }
}
