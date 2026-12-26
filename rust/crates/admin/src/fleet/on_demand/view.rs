//! What the switch of an on-demand group reads of the document at one pass (issue #302): each group with its machine's last report,
//! and each assembly with the output its machine's entry names it by, what its machine said of its run, and what its last run took;
//! and what else holds the group's cards (issue #333, `holders.rs`).
//! Read under the document's lock at once and let go: the switch asks scouts and the proxy over the network, and never with the lock.

use super::OnDemandGroups;
use super::admission::GroupRules;
use super::at_work::AtWork;
use super::holders::CardHolder;
use super::placement::{CardRoom, Mover};
use super::silence::Silence;
use super::stopped::TransferStops;
use super::switch::OnDemandSwitch;
use super::transfer::TransferPlan;
use super::wish_turn::{OtherRun, Wished};
use crate::app::App;
use crate::domain::assembly::AssemblyFields;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::gpu_release::GpuRelease;
use crate::fleet::machine_models::{MachineModels, MachineOutputs};
use crate::fleet::reports::CardsRead;
use crate::fleet::server_cells::{AssemblyRuns, RunMeasure, VariantRun};
use rules::Coerce;
use rules::on_demand::Room;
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
    /// Whether its machine's last report names its start on its way, not running yet (`AssemblyRuns::up`), or it was asked past the switch
    /// and no report names it yet (`StartsByHand`).
    pub coming: bool,
    /// Whether that report says its run still loads its model (#751): its memory is not all taken yet, whatever the card says is free. No
    /// longer than a start may take (`OnDemandSwitch::START_LIMIT`), and never of a scout that does not say it.
    pub loading: bool,
    /// Whether its run is known to have taken all it takes (#751): it got ready, or its scout says which runs load and names it as none.
    loaded: bool,
    /// Whether that report itself names a start of it, or a run that loads (#755): `coming` is said of a start still asked too.
    pub(super) on_its_way: bool,
    /// How many starts of it in a row did not take, by that report (`AssemblyRuns::falls`).
    pub(super) falls: i64,
    /// When its run got ready, the machine's clock; none for a run its scout did not see get ready.
    pub(super) ready_at: Option<i64>,
    /// When its run began, this controller's clock (`HostReport::started`).
    pub(super) started_at: Option<i64>,
    /// What its machine's last report said of a start that failed, and when the controller first heard the run end, if known.
    pub error: Option<(String, Option<i64>)>,
    /// What its last run took (`RunMeasure::of`).
    pub last_run: Value,
    /// What this running copy holds now. Its startup measurement remains the cost of a future start.
    now: HeldNow,
    /// The most its runs were seen to hold of a card (#761).
    pub(super) at_work: AtWork,
    /// Whether its machine's last report lists a process of it on a card, however much that one holds.
    listed: bool,
    /// The settings its next start goes by, in one word (`RunMeasure::settings_of`).
    pub(super) settings: String,
    /// What its card is chosen by (issue #317).
    pub mover: Mover,
    /// The card it runs on: where its group last started it (`OnDemandGroups::PLACED`), else where its machine finds its process, else the
    /// one card of its settings. Where it goes next is `mover`'s to choose.
    pub card: Option<u32>,
    /// Whether the old process is still reported up. None outside a transfer from another group's card (#734).
    pub(super) transfer_running: Option<bool>,
    /// The cell process itself, not an arbitrary GPU client.
    pub(super) pid: Option<i64>,
    /// One sighting of the process whose stop was accepted. It still reserves space but cannot prove readiness.
    pub(super) unconfirmed: bool,
    /// Its run, or the start its machine is asked for, where a check of the nominations asked for it with passes of its own (#778). Nothing of such a run
    /// is a word on the build: neither that it got ready nor that it fell.
    pub(super) other_run: Option<OtherRun>,
    /// Whether such a run stopped since the report this view goes by: the memory it held is not free by that report yet.
    pub(super) stopped_since: bool,
    /// What a check asks of it at this pass (`wish_turn.rs`); none in a view no pass goes by.
    pub(super) wished: Option<Wished>,
}

/// What a run holds now by its machine's last report, MiB each; none of a figure the report does not say.
#[derive(Debug, Clone, PartialEq)]
struct HeldNow {
    /// Of each card.
    cards: Option<BTreeMap<u32, f64>>,
    /// Of the machine's memory, the files its processes read with the rest (`ramBytes`).
    ram: Option<f64>,
    /// What of that is its processes' own, and the machine gets back when they go (`ownRamBytes`, #761); none while the run may load still.
    own_ram: Option<f64>,
}

impl HeldNow {
    /// Of the run `node` in the report `record`; `up` and `loaded` as its machine's word has it.
    fn of(record: &Value, node: Option<&Value>, up: bool, loaded: bool) -> Self {
        let mib = |bytes: &str| Some(node?.get(bytes)?.as_f64()? / f64::from(1 << 20));
        let cards = |node: &Value| GpuRelease::measured(record, record.get("gpus")?.as_array()?, node);
        Self { cards: node.filter(|_| up).and_then(cards), ram: mib("ramBytes"), own_ram: mib("ownRamBytes").filter(|_| loaded) }
    }
}

/// What a group's machine said last, as its assemblies are read from it.
struct MachineSaid<'a> {
    record: &'a Value,
    /// Its cells by their id.
    nodes: Vec<(String, &'a Value)>,
    /// Its cards.
    machine: &'a [u32],
}

impl<'a> MachineSaid<'a> {
    /// What it said of `cell`, and whether it named that cell no more than once.
    fn node(&self, cell: &str) -> (Option<&'a Value>, bool) {
        let mut named = self.nodes.iter().filter(|(id, _)| id == cell).map(|(_, node)| *node);
        (named.next(), named.next().is_none())
    }
}

impl CellView {
    /// The assembly `cell` of `group` by the word of its machine; none where its slot is gone or stands elsewhere.
    fn of(
        rules: &GroupRules<'_, '_>,
        fields: &AssemblyFields,
        group: &OnDemandGroup,
        cell: &str,
        said: &MachineSaid<'_>,
    ) -> Option<Self> {
        let slot = rules.kept.standing(group, cell).ok()?.slot;
        let (node, alone) = said.node(cell);
        let whole = |word: Option<&Value>| word.and_then(Value::as_i64);
        let unconfirmed = rules.app.on_demand.stops.unconfirmed(&group.host, cell);
        let running = node.is_some_and(|node| Coerce::truthy(node.get("running")));
        let up = running && !unconfirmed;
        let asked = rules.app.on_demand.by_hand.under_way(&group.host, cell);
        let started_at = node.and_then(|node| whole(node.get("startedAt")));
        let loads = node.and_then(|node| node.get(MachineModels::LOADING)) == Some(&Value::Bool(true));
        let loading = up && loads && started_at.is_none_or(|at| rules.now() - at as f64 <= OnDemandSwitch::START_LIMIT);
        let ready = up && node.and_then(|node| node.get("ready")).is_some_and(Value::is_object);
        let loaded = up && !loading && (ready || CardsRead::of(said.record).is_some());
        let starts = !running && node.is_some_and(AssemblyRuns::up);
        let other_run = OtherRun::of(slot, node);
        let own = node.filter(|_| other_run.is_none());
        let last_run = RunMeasure::of(fields, slot);
        let mover = rules.mover(cell, slot, said.machine, &last_run);
        let found = node.filter(|_| running).and_then(|node| GroupRules::found_on(said.record, node));
        let card = Self::current_card(slot, &mover, found.as_deref());
        let transfer_running = card
            .filter(|card| {
                slot.get(TransferPlan::REVISION).is_some_and(Value::is_string)
                    && rules.other_groups(group).any(|other| other.cards().contains(card))
            })
            .map(|_| node.is_some_and(AssemblyRuns::up));
        Some(Self {
            cell: cell.to_owned(),
            output: MachineOutputs::output_id(&group.host, &rules.name(cell, slot)),
            up,
            ready: ready && own.is_some(),
            coming: asked || starts,
            loading,
            loaded,
            on_its_way: (starts || loading) && own.is_some(),
            falls: own.map_or(0, AssemblyRuns::falls), // absent-ok: a cell its machine does not name has no start that fell.
            ready_at: node.and_then(|node| whole(node.get("ready")?.get("at"))),
            started_at,
            error: own.and_then(|node| Self::failure(slot, node)),
            last_run,
            now: HeldNow::of(said.record, node, up && alone, loaded && alone),
            at_work: AtWork::of(fields, slot, node),
            listed: found.is_some(),
            settings: RunMeasure::settings_of(fields, slot),
            mover,
            card,
            transfer_running,
            pid: node.and_then(TransferStops::pid),
            unconfirmed,
            other_run,
            stopped_since: node.is_some_and(VariantRun::stopped_since),
            wished: None,
        })
    }

    /// Why `node` failed, and when the controller first heard the run end; none where it did not.
    fn failure(slot: &Value, node: &Value) -> Option<(String, Option<i64>)> {
        let heard = || AssemblyRuns::last_stop(slot).get("at").and_then(Value::as_i64);
        AssemblyRuns::failed(node).then(|| (AssemblyRuns::why_failed(node), heard()))
    }

    /// Its run is over, whatever the last report says of it.
    pub(super) fn fell(&mut self) {
        (self.up, self.ready, self.loading, self.loaded, self.coming, self.on_its_way) =
            (false, false, false, false, false, false);
    }

    /// Whether its machine's word has it on its way onto its card: its start, or its run that still loads.
    pub(super) fn arriving(&self) -> bool {
        self.coming || self.loading
    }

    /// Whether it comes onto another card than `card` already, started past the switch: nobody leaves `card` for it, and it is not started there.
    pub(super) fn elsewhere(&self, card: u32) -> bool {
        self.arriving() && self.mover.pair.is_none() && self.card != Some(card)
    }

    /// The primary of a pair stays fixed. For a single board the last placement takes precedence over the settings, and where there is none
    /// the one board its process was `found` on: the settings may have changed since its start (#751).
    pub(super) fn current_card(slot: &Value, mover: &Mover, found: Option<&[u32]>) -> Option<u32> {
        let seen = found.and_then(|cards| if let [one] = cards { Some(*one) } else { None });
        mover.pair.map(|[primary, _]| primary).or(OnDemandGroups::put_card(slot)).or(seen).or(mover.set_card)
    }

    /// What its last run held of the machine's memory, MiB; none where that run was not measured as the assembly stands.
    pub fn ram_mib(&self) -> Option<f64> {
        let measured = self.last_run.get("state").and_then(Value::as_str) == Some("measured");
        self.last_run.get("ramMiB").and_then(Value::as_f64).filter(|_| measured)
    }

    /// Whether the measurement kept is that of the very run its machine's report names, whatever settings were saved since.
    fn measured_as_it_runs(&self) -> bool {
        self.ready_at.is_some_and(|ready| self.last_run.get("at").and_then(Value::as_i64) == Some(ready))
    }

    /// Whether its run is known to be of other settings than the ones saved now.
    pub(super) fn of_old_settings(&self) -> bool {
        self.measured_as_it_runs() && self.last_run.get("state").and_then(Value::as_str) == Some("stale")
    }

    /// What its run took of its card as it got ready; none where nobody measured that. One measured on no card is not believed to hold nothing while
    /// the report lists it on one without a figure.
    pub(super) fn took_of_card(&self) -> Option<f64> {
        let own = || self.mover.card_mib.filter(|_| self.measured_as_it_runs());
        self.start_need().card.or_else(own).filter(|mib| *mib > 0.0 || !self.listed)
    }

    /// What its run holds of card `card` and of its machine, and gives back when it stops (#751). Settings changed since its start are those
    /// of the next one, and change nothing here: the machine says what it holds now, else the measurement of that very run does. None of the
    /// card where neither says it, nor while it may load still; and none of the machine then, for a run of no measure is moved by nobody.
    ///
    /// Of the machine's memory it gives back what is its own now, by the report its free memory is read from (#761); where that is not said, what it
    /// took at its start. Never the most it held (`PeakKeep`): the files it read are in it, and the machine calls their place free already.
    pub(super) fn holds(&self, card: u32) -> Room {
        let need = self.start_need();
        let own = self.measured_as_it_runs();
        let now = self.now.cards.as_ref().and_then(|cards| cards.get(&card)).copied();
        let on_card = now.filter(|_| self.loaded || need.card.is_some()).or_else(|| self.took_of_card());
        let at_start = need.ram.or_else(|| self.last_run.get("ramMiB").and_then(Value::as_f64).filter(|_| own));
        let known = on_card.is_some() || at_start.is_some();
        let ram = self.now.own_ram.or(at_start).or(self.now.ram).filter(|_| known);
        Room { card: on_card, ram }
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
    /// Its machine is silent (#761): nothing is known of its assemblies now. None while it is heard, or may be.
    pub(super) silence: Option<Silence>,
    /// When the machine read its cards for that report, its own clock (#751, `CardsRead`); none for a scout that does not say.
    pub(super) cards_read_at: Option<i64>,
    /// When it made that report, by the same clock.
    said_at: Option<i64>,
    /// The machine's memory free at its last report, MiB; none where it said none.
    pub free_ram_mib: Option<f64>,
    /// The assemblies apart from the group's own that hold its cards, by that report (issue #333).
    pub held_by: Vec<CardHolder>,
    /// The machine's cards, as that report said them (issue #317).
    pub rooms: Vec<CardRoom>,
}

impl GroupView {
    /// Whether a check must leave the machine alone because its last report is stale.
    pub(crate) fn silent(&self) -> bool {
        self.silence.is_some()
    }

    /// A booking cannot extend a machine report's lifetime, even for a watchdog restart.
    pub(super) fn current_report(app: &App, reported_at: Option<f64>, now: f64) -> bool {
        reported_at.is_some() && Silence::since(app, reported_at, now).is_none()
    }

    /// Whether `cell` got ready after the machine read its cards for that report: what it holds is not in their figures. One said to have got ready
    /// after the report itself did so before the machine's clock was set back (#755).
    pub(super) fn ready_since(&self, cell: &CellView) -> bool {
        let after = |moment: Option<i64>| cell.ready_at.zip(moment).is_some_and(|(ready, moment)| ready > moment);
        after(self.cards_read_at) && !after(self.said_at)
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
        // absent-ok: a machine of no record has no card an assembly's settings could name.
        let machine = rules.kept.machine(&group.host).unwrap_or_default();
        let said = MachineSaid { record: &record, nodes: AssemblyRuns::nodes(&record), machine: &machine };
        let cells = group.cells.iter().filter_map(|cell| CellView::of(rules, fields, &group, cell, &said)).collect();
        let reported_at = record.get("lastSeen").and_then(Value::as_f64);
        let silence = Silence::of_host(rules.app, rules.kept.doc(), &group.host, rules.now());
        let (cards_read_at, said_at) = (CardsRead::of(&record), CardsRead::said_at(&record));
        let ram = record.get("cpu").and_then(|cpu| cpu.get("ram"));
        let gb = |key: &str| ram.and_then(|ram| ram.get(key)).and_then(Coerce::float);
        let free_ram_mib = gb("totalGb").zip(gb("usedGb")).map(|(total, used)| (total - used).max(0.0) * 1024.0);
        let held_by = rules.holders(&group);
        let rooms = CardRoom::of_record(&record);
        Self { group, cells, reported_at, silence, cards_read_at, said_at, free_ram_mib, held_by, rooms }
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
