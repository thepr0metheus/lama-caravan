//! Where a trial runs (#223): a card with room for it, as `nvidia-smi` reads the cards at the trial's own moment, or the processor when the
//! engine's package does not say it needs a card — and at once the processor, whatever room the cards have, when its package says the
//! engine computes there alone (#414). A trial never takes a card from a running assembly and never waits for one: with no room on any
//! card it is refused in words that say each card's room and the trial's need. Nor does it take a card an on-demand group switched on
//! holds (#345), however much room the card has: the plan names those cards (`TrialPlan::held_cards`), as the controller alone knows them.

use rules::{Coerce, TrialDevices, TrialHeldCard, TrialOn};
use serde_json::Value;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// One card a trial may run on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialCard {
    /// Its index, as `nvidia-smi` numbers it and `CUDA_VISIBLE_DEVICES` names it.
    pub index: i64,
    /// Its id: the processes on it are told by it.
    pub uuid: String,
    /// Its model.
    pub name: String,
    /// What it has free now, MiB.
    pub free_mib: i64,
}

/// Where a trial runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrialPlace {
    /// On this card alone: the only one the engine sees.
    Card(TrialCard),
    /// On the processor, no card shown to it.
    Cpu,
}

impl TrialPlace {
    /// As a verdict says it.
    pub fn on(&self) -> TrialOn {
        match self {
            Self::Card(card) => TrialOn::Card { index: card.index, name: card.name.clone() },
            Self::Cpu => TrialOn::Cpu,
        }
    }

    /// What the engine is shown of the cards: `CUDA_VISIBLE_DEVICES`, the one card or none.
    pub fn visible(&self) -> String {
        match self {
            Self::Card(card) => card.index.to_string(),
            Self::Cpu => String::new(),
        }
    }
}

/// Where the trial that runs now runs (#362): the place it chose, said by every status of the job beside its lines, so that a report
/// names the card a trial holds while it runs — the controller switches an on-demand group on against that card alone —, and not only,
/// once it ended, in its verdict. Chosen and cleared on the job's thread; none before the trial chose, and none while no trial runs.
#[derive(Clone, Default)]
pub(super) struct PlaceNow(Arc<Mutex<Option<TrialOn>>>);

impl PlaceNow {
    /// The trial chose `on`: the card it starts the engine on, or the processor.
    pub(super) fn chose(&self, on: TrialOn) {
        *self.held() = Some(on);
    }

    /// The trial ended: where it ran is its verdict's to say from now on.
    pub(super) fn ended(&self) {
        *self.held() = None;
    }

    /// As a status says it: `{card, name}` or `{cpu: true}`, the shape of the verdict's `on`; null while no place is chosen.
    pub(super) fn json(&self) -> Value {
        self.held().as_ref().map_or(Value::Null, TrialOn::json) // absent-ok: no place chosen now is said as null, never as a card.
    }

    fn held(&self) -> MutexGuard<'_, Option<TrialOn>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The rule.
pub struct TrialRoom;

impl TrialRoom {
    /// Where a trial of an engine that computes on `devices` and asks `need_mib` free (none where nothing weighs it) runs, among `cards`
    /// as `nvidia-smi` reads them now and the processes `apps` it reads on them, apart from the cards `held` that on-demand groups switched
    /// on hold (#345). The processor, with no card looked at, for an engine on the processor alone (#414). Else the card with room and the
    /// most free, and where nothing weighs the need, the card with the most free that nobody computes on. With none, the processor for an
    /// engine that is not on a card only; else the refusal, in words — the card and the group, where a held card alone has the room. A
    /// held card is never taken for its room: its group's assemblies start on it at a request.
    pub fn choose(
        cards: &[Value],
        apps: &[Value],
        need_mib: Option<i64>,
        devices: TrialDevices,
        held: &[TrialHeldCard],
    ) -> Result<TrialPlace, String> {
        if devices == TrialDevices::CpuOnly {
            return Ok(TrialPlace::Cpu);
        }
        let read: Vec<TrialCard> = cards.iter().filter_map(Self::card).collect();
        let holder = |card: &TrialCard| held.iter().find(|held| i64::from(held.card) == card.index);
        let busy = |card: &TrialCard| apps.iter().any(|app| Coerce::text(app.get("gpuUuid")) == card.uuid);
        let roomy = |card: &&TrialCard| match need_mib {
            Some(need) => card.free_mib >= need,
            None => !busy(card),
        };
        let free = read.iter().filter(|card| holder(card).is_none());
        if let Some(best) = free.filter(roomy).max_by_key(|card| card.free_mib) {
            return Ok(TrialPlace::Card(best.clone()));
        }
        if devices == TrialDevices::CardOrCpu {
            return Ok(TrialPlace::Cpu);
        }
        if read.is_empty() {
            return Err("no card this trial can read on this machine, and the engine runs on a card only".to_string());
        }
        let need = match need_mib {
            Some(need) => format!("the trial needs {need} MiB"),
            None => "the trial needs a card nobody computes on".to_string(),
        };
        let held_roomy: Vec<String> = read
            .iter()
            .filter(roomy)
            .filter_map(|card| {
                let held = holder(card)?;
                Some(format!(
                    "card {} ({}), which the on-demand group {} holds while it is on",
                    card.index, card.name, held.group
                ))
            })
            .collect();
        if !held_roomy.is_empty() {
            return Err(format!(
                "the room is only on {}: a trial never takes a card of a group switched on — free another card, or switch the group off; {need}",
                held_roomy.join(" and ")
            ));
        }
        let rooms: Vec<String> = read
            .iter()
            .map(|card| match holder(card) {
                Some(held) => format!("card {} ({}) is held by the on-demand group {}", card.index, card.name, held.group),
                None => format!("card {} ({}) has {} MiB free", card.index, card.name, card.free_mib),
            })
            .collect();
        Err(format!("no room on any card: {}; {need}", rooms.join(", ")))
    }

    /// A card of `nvidia-smi`'s with its free memory said: a card `lspci` found with no driver to read it is no room.
    fn card(said: &Value) -> Option<TrialCard> {
        let number = |key: &str| Coerce::text(said.get(key)).parse::<i64>().ok();
        (Coerce::text(said.get("vendor")) == "nvidia").then_some(())?;
        Some(TrialCard {
            index: number("index")?,
            uuid: Coerce::text(said.get("uuid")),
            name: Coerce::text(said.get("name")),
            free_mib: number("memoryFreeMiB")?,
        })
    }
}
