//! Whether the scout of a machine would refuse a start for want of memory, asked of the machine's last report before anybody presses
//! (#753). The scout makes its checks before it leases a port (`StartRequest::{short_of_vram, short_of_ram, above_bound}`), by the rules
//! both programs share (`rules::PromiseRoom`, `rules::ScopeSizing`); here they are asked with the cell's own running copy set aside, as a
//! restart stops it first. So a button is closed exactly where the machine would refuse, and a running model is not stopped for a start
//! that would not go.
//!
//! A figure the report does not say refuses nothing, as it refuses nothing there: the start itself answers then.

use super::{CellRamPlan, PlannedCell, StartMemory};
use crate::app::App;
use crate::domain::build_fields::BuildFields;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::gpu_release::GpuRelease;
use crate::fleet::server_cells::ServerCells;
use crate::topology::nodes::TopologyNodes;
use rules::{AppError, Coerce, RoomGap, ScopeSizing};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The running copy a start of a cell replaces, by what it holds of each card.
pub(super) enum OwnCopy {
    /// None runs.
    Absent,
    /// One runs, or more than one, and the report does not say what it alone holds.
    Unmeasured,
    /// MiB by card.
    Holds(BTreeMap<u32, f64>),
}

impl OwnCopy {
    /// Of `cell` in `host`'s report. Only a cell named by its id has one: a matching configuration alone can also mean a second copy.
    pub(super) fn of(app: &App, host: &Value, gpus: &[Value], cell: &PlannedCell) -> Self {
        let PlannedCell::Named(id) = cell else { return Self::Absent };
        let nodes = host.get("llamaNodes").and_then(Value::as_array).into_iter().flatten();
        let mut copies = nodes.filter(|node| ServerCells::node_cell(node).as_ref() == Some(id) && CellRamPlan::node_up(node));
        let Some(node) = copies.next() else { return Self::Absent };
        let alone = copies.next().is_none();
        let held = GpuRelease::measured(host, gpus, node).or_else(|| Self::on_processor(app, id, host, gpus, node));
        held.filter(|_| alone).map_or(Self::Unmeasured, Self::Holds)
    }

    /// Nothing of each card, for a copy that computes on the processor: its settings name no card, and its machine names no process of it on one. The
    /// report alone does not tell that from a probe that failed (`GpuRelease::measured`).
    fn on_processor(app: &App, id: &str, host: &Value, gpus: &[Value], node: &Value) -> Option<BTreeMap<u32, f64>> {
        let own = TopologyNodes::pids_of(node);
        let mut pids = host.get("computeApps")?.as_array()?.iter().map(|process| process.get("pid").and_then(Value::as_i64));
        let is_on_card = pids.any(|pid| pid.is_none_or(|pid| own.contains(&pid)));
        let (_, slot) = CellOps::of(app).placed_by_id(id).ok()?;
        let fields = BuildFields::of_value(slot.get("config")?);
        let is_cpu = app.runners.for_config(&fields).row().llama_config && rules::CudaCards::of(fields.as_map()).is_cpu();
        let cards = gpus.iter().filter_map(|gpu| Some((Coerce::str_of(gpu.get("index")).parse().ok()?, 0.)));
        (is_cpu && !is_on_card).then(|| cards.collect())
    }

    /// Whether there is one.
    pub(super) fn runs(&self) -> bool {
        !matches!(self, Self::Absent)
    }

    /// What its stop frees on `card`, in MiB; `None` where the report does not say.
    pub(super) fn frees(&self, card: u32) -> Option<f64> {
        match self {
            Self::Absent => Some(0.),
            Self::Unmeasured => None,
            Self::Holds(cards) => cards.get(&card).copied(),
        }
    }
}

/// What a machine lacks for one start: of the card it reserves on, and of the memory. Neither, and the start may go.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Lack {
    pub(super) card: Option<(u32, RoomGap)>,
    pub(super) ram: Option<RoomGap>,
}

impl Lack {
    fn gap(gap: RoomGap) -> Value {
        json!({"needMiB": gap.need_mib.ceil() as i64, "roomMiB": gap.room_mib.trunc() as i64, "shortMiB": gap.mib().ceil() as i64})
    }

    /// Whether the start would be refused.
    pub(super) fn refuses(&self) -> bool {
        self.card.is_some() || self.ram.is_some()
    }

    /// As an answer says it: `{starts, card, ram, refusal}`.
    pub(super) fn json(&self) -> Value {
        let card = self.card.map(|(card, gap)| {
            let mut said = Self::gap(gap);
            Coerce::put(&mut said, "card", json!(card));
            said
        });
        json!({"starts": !self.refuses(), "card": card, "ram": self.ram.map(Self::gap), "refusal": null})
    }

    /// The same of a start the controller itself refuses before the scout is asked: its words, and no figure.
    pub(super) fn refused(error: &AppError) -> Value {
        json!({"starts": false, "card": null, "ram": null, "refusal": error.answer()})
    }
}

/// The three checks of one machine for a start of one cell.
pub(super) struct StartGate<'a> {
    pub(super) app: &'a App,
    pub(super) host_id: &'a str,
    /// The machine's last report.
    pub(super) host: &'a Value,
    pub(super) cell: &'a PlannedCell,
}

impl StartGate<'_> {
    /// What the machine lacks for a start of `config` that says `memory` to its scout.
    pub(super) fn lack(&self, config: &BuildFields, memory: &StartMemory) -> Lack {
        Lack { card: self.card(memory.vram.as_ref()), ram: self.ram(config, memory.ram.as_ref()) }
    }

    /// The same for the very request a start sends (`ScoutStart::payload`).
    pub(super) fn lack_of(&self, request: &Value) -> Lack {
        let said = |key: &str| request.get(key).filter(|said| !said.is_null()).cloned();
        let config = request.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        self.lack(&config, &StartMemory { vram: said("vram"), ram: said("ram"), env: Vec::new() })
    }

    /// The card the start reserves on, held to what it has free once the copy the start replaces is gone.
    fn card(&self, vram: Option<&Value>) -> Option<(u32, RoomGap)> {
        let card = Coerce::str_of(vram?.get("device")).parse::<u32>().ok()?;
        let need_mib = vram?.get("reserveMiB").and_then(Coerce::float).filter(|mib| *mib > 0.)?;
        let gpus = Coerce::list(self.host.get("gpus"));
        let gpu = gpus.iter().find(|gpu| Coerce::str_of(gpu.get("index")).parse() == Ok(card))?;
        let free = gpu.get("memoryFreeMiB").and_then(Coerce::float)?;
        let room_mib = free + OwnCopy::of(self.app, self.host, &gpus, self.cell).frees(card)?;
        let gap = RoomGap { need_mib, room_mib };
        (gap.mib() > 0.).then_some((card, gap))
    }

    /// The machine's memory: the promise against what is free and what the neighbours promised, then the whole need against the bound. The
    /// wider of the two gaps is the one to say: closing it closes both.
    fn ram(&self, config: &BuildFields, ram: Option<&Value>) -> Option<RoomGap> {
        let bound = CellRamPlan::start_bound(self.app, self.host_id, Some(self.host), config, self.cell);
        let promise = CellRamPlan::promised_mib(ram);
        let sizing = ScopeSizing::carried(ram.and_then(|ram| ram.get("need")), promise, config.as_map());
        let gaps = [bound.promise_room().and_then(|room| room.short(promise)), sizing.short(&bound)];
        gaps.into_iter().flatten().max_by(|one, other| one.mib().total_cmp(&other.mib()))
    }
}
