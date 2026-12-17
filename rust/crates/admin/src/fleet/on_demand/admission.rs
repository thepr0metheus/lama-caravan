//! The rules an assembly joins an on-demand group by and keeps while it is one of it (issue #301), and the reading of the document they
//! are held to: the groups as they are kept, the machine's cards as its reports said them, the slots of its assemblies, the name each
//! answers to at the entry. Apart from the desk (`OnDemandGroups`), which makes the changes they let through, each under the document's
//! one lock with the reading that checked it.

use super::OnDemandGroups;
use super::placement::CardRoom;
use crate::app::App;
use crate::domain::aliases::AliasRoles;
use crate::domain::assembly::AssemblyFields;
use crate::domain::build_fields::BuildFields;
use crate::domain::on_demand::OnDemandGroup;
use crate::domain::runner::RunCards;
use crate::fleet::machine_cells::SlotModel;
use crate::fleet::server_cells::{AssemblyRuns, KeptCells, RunMeasure};
use crate::paths::HostIds;
use crate::store::base::Document;
use rules::{AppError, Coerce, ModelName};
use serde_json::{Map, Value, json};

/// What the rules read of the document, as it is kept: a read here makes no section that the writer would then write (issue #85).
pub(super) struct Kept<'doc> {
    doc: &'doc Document,
}

impl<'doc> Kept<'doc> {
    /// The reading of `doc`.
    pub(super) fn of(doc: &'doc Document) -> Self {
        Self { doc }
    }

    /// The document itself, for a reader of a fact kept outside the topology: a trial handed to a machine (#361).
    pub(super) fn doc(&self) -> &'doc Document {
        self.doc
    }

    /// A section of the topology, where there is one.
    pub(super) fn section(&self, name: &str) -> Option<&'doc Map<String, Value>> {
        self.doc.get("topology").and_then(|topology| topology.get(name)).and_then(Value::as_object)
    }

    /// The slot of `cell`, where it is kept.
    pub(super) fn slot(&self, cell: &str) -> Option<&'doc Value> {
        self.section("serverSlots")?.get(cell).filter(|slot| slot.is_object())
    }

    /// Every group the document keeps, by its id, in the order they were made: each read, or what does not read in it.
    pub(super) fn groups(&self) -> Vec<(String, Result<OnDemandGroup, String>)> {
        let kept = self.section(OnDemandGroups::SECTION).into_iter().flatten();
        kept.map(|(id, record)| (id.clone(), OnDemandGroup::read(id, record))).collect()
    }

    /// The group `id`: not found, or one that does not read, refused in words.
    pub(super) fn group(&self, id: &str) -> Result<OnDemandGroup, AppError> {
        let record = self.section(OnDemandGroups::SECTION).and_then(|groups| groups.get(id));
        let record = record.ok_or_else(|| AppError::with_status(format!("no on-demand group {id}"), 404))?;
        OnDemandGroup::read(id, record)
            .map_err(|why| AppError::with_status(format!("the on-demand group {id} does not read: {why}"), 500))
    }

    /// The group that holds `cell`, where one does: a record that does not read holds nothing here — the list says it, with why.
    pub(super) fn group_of(&self, cell: &str) -> Option<OnDemandGroup> {
        let held = self.groups().into_iter().filter_map(|(_, read)| read.ok());
        held.into_iter().find(|group| group.cells.iter().any(|other| other == cell))
    }

    /// The cards machine `host` has, by their numbers, as its last report said them: a machine that never reported is not found, and
    /// one that reported no card has none to share.
    pub(super) fn machine(&self, host: &str) -> Result<Vec<u32>, AppError> {
        let record = self.section("hosts").and_then(|hosts| hosts.get(host));
        let record = record.ok_or_else(|| AppError::with_status(format!("no machine {host}: its scout never reported"), 404))?;
        let gpus = record.get("gpus").and_then(Value::as_array).into_iter().flatten();
        let mut cards: Vec<u32> = gpus.filter_map(|gpu| Coerce::strip(&Coerce::str_of(gpu.get("index"))).parse().ok()).collect();
        cards.sort_unstable();
        cards.dedup();
        if cards.is_empty() {
            return Err(AppError::with_status(
                format!("{host} has reported no card: a group shares the cards of its machine"),
                409,
            ));
        }
        Ok(cards)
    }

    /// Where the assembly `cell` stands to `group`: on the group's machine, or gone from it, and why (issue #354). One reading for the
    /// row the list says `gone`, the view the switch works on, a join, and the stop of a removal: a row said gone is never stopped.
    pub(super) fn standing(&self, group: &OnDemandGroup, cell: &str) -> Result<Here<'doc>, Gone> {
        let slot = self.slot(cell).ok_or(Gone::Missing)?;
        let host = Coerce::stripped(slot.get("hostId"));
        let machine = HostIds::canonical(&host);
        if machine == group.host { Ok(Here { slot, host }) } else { Err(Gone::Elsewhere(machine)) }
    }
}

/// An assembly a group keeps, on the group's machine (`Kept::standing`).
pub(super) struct Here<'doc> {
    /// Its slot.
    pub(super) slot: &'doc Value,
    /// The machine as its slot names it: where a stop of it goes.
    pub(super) host: String,
}

/// An assembly a group keeps that is not on the group's machine (`Kept::standing`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Gone {
    /// No slot keeps it: it was deleted.
    Missing,
    /// Its slot is another machine's now, this one: it was moved there.
    Elsewhere(String),
}

impl Gone {
    /// Why the group's row of it says it gone, in words.
    pub(super) fn words(&self) -> String {
        match self {
            Self::Missing => "no such assembly".to_string(),
            Self::Elsewhere(host) => format!("an assembly of {host} now"),
        }
    }
}

/// The rules, over one reading of the document.
pub(super) struct GroupRules<'app, 'doc> {
    pub(super) app: &'app App,
    /// The reading.
    pub(super) kept: Kept<'doc>,
}

impl<'app, 'doc> GroupRules<'app, 'doc> {
    /// The rules of `app` over `doc`.
    pub(super) fn of(app: &'app App, doc: &'doc Document) -> Self {
        Self { app, kept: Kept::of(doc) }
    }

    /// Checks a new group before any copy is asked for and again before writing the group. A machine has a group on each card it gives
    /// one (issue #454): what a new group is held to of the others is its card, no other group's (`cards_free`). It is made as it came,
    /// switched off, whatever holds its card (issue #460): the operator switches it on.
    pub(super) fn form(&self, mut group: OnDemandGroup, cells: &[String]) -> Result<OnDemandGroup, AppError> {
        if self.kept.section(OnDemandGroups::SECTION).is_some_and(|groups| groups.contains_key(&group.id)) {
            return Err(AppError::with_status("no free id for a new group", 500));
        }
        self.cards_free(&group)?;
        for cell in cells {
            self.admit(&group, cell)?;
            group.cells.push(cell.clone());
        }
        Ok(group)
    }

    /// Whether the assembly `cell` may join `group`: a slot of the group's machine, in no group yet, landing on the group's card alone,
    /// answering at the entry to a name no other assembly of the group nor of its machine answers to, and — running on a card outside
    /// the group — one that may go on with its work on the group's card (`moves_in`). The refusal in words otherwise, under the key a
    /// page says them by where the page meets it: the list says each of them before a transfer (`admits`, issue #454).
    pub(super) fn admit(&self, group: &OnDemandGroup, cell: &str) -> Result<(), AppError> {
        let refused = |words: String, key: &'static str, params: Vec<(&'static str, String)>| -> Result<(), AppError> {
            Err(AppError::with_status(words, 409).said(key, params))
        };
        let slot = match self.kept.standing(group, cell) {
            Ok(here) => here.slot,
            Err(Gone::Missing) => return Err(AppError::with_status(format!("no assembly {cell} on this controller"), 404)),
            Err(Gone::Elsewhere(host)) => {
                let words = format!("{cell} is an assembly of {host}, the group is on {}", group.host);
                return Err(AppError::with_status(words, 409));
            }
        };
        // A record that waits is no assembly yet: what it would be is the request its scout keeps, which this controller could not take
        // (the review's findings 3 and 4 on !1149).
        if let Some(waits) = KeptCells::refusal(slot) {
            return Err(AppError::with_status(format!("{cell} is no assembly a group can take: {}", waits.message), 409));
        }
        if group.cells.iter().any(|other| other == cell) {
            return Err(AppError::with_status(format!("{cell} is in this group already"), 409));
        }
        if let Some(other) = self.kept.group_of(cell).filter(|other| other.id != group.id) {
            let words = format!("{cell} is in the group {} already: an assembly is in one group at most", other.id);
            return refused(words, "onDemandJoinOtherGroup", vec![("cell", cell.to_string()), ("group", other.id)]);
        }
        let machine = self.kept.machine(&group.host)?;
        self.fits(slot, group, cell, &machine)?;
        if let Some((name, twin)) = self.twin(group, cell, slot) {
            let words = format!(
                "{cell} answers to «{name}» at the entry, and so does {twin} of the group: a client could not tell them apart — give one of them a name of its own (MODEL_NAME)"
            );
            return refused(words, "onDemandJoinTwin", vec![("cell", cell.to_string()), ("name", name), ("twin", twin)]);
        }
        if let Some((name, twin)) = self.machine_twin(group, cell, slot) {
            let words = format!(
                "{cell} answers to «{name}» at the entry, and so does {twin} of {}: its entry would take them for copies of one model — give one of them a name of its own (MODEL_NAME)",
                group.host
            );
            let params = vec![("cell", cell.to_string()), ("name", name), ("twin", twin), ("host", group.host.clone())];
            return refused(words, "onDemandJoinMachineTwin", params);
        }
        self.moves_in(group, cell, slot, &machine)
    }

    /// The group with the assembly `cell` taken into it, held to every rule of an assembly of a group (`admit`) — and switched on with it
    /// where `switch_on` asks, in the same change of the document (issue #454, «взять в группу и включить»): asked as two requests, the
    /// group, still off, would stop the assembly between them (`OnDemandSwitch::off`). It is switched on only while nothing outside it
    /// holds its card once the assembly is in it (`cards_clear`): the one that held the card, taken in, holds it no more. The refusal
    /// otherwise, and nothing of the change is kept.
    pub(super) fn join(&self, mut group: OnDemandGroup, cell: &str, switch_on: bool) -> Result<OnDemandGroup, AppError> {
        self.admit(&group, cell)?;
        group.cells.push(cell.to_string());
        if switch_on && !group.on {
            self.cards_clear(&group)?;
            group.on = true;
        }
        Ok(group)
    }

    /// Whether the assembly `cell` of `slot`, where its machine's last report names it up on a card outside `group`, may go on with its
    /// work on the group's card (issue #454, the coordinator's decision of 2026-12-02, which the owner may still change): the group moves
    /// it there itself — it stops on its card once its answers end and starts on the group's at once, its requests waiting in its queue
    /// meanwhile (`OnDemandSwitch::leaving`) —, so the group's card must take it by its last run (`Mover::fit`: its size, NVFP4), and
    /// nothing outside the group may hold that card (`cards_clear`: the refusal switching the group on hears). One that is stopped joins
    /// as before, whatever its size: it comes onto the card when a request does, and its row says why no card takes it where none does.
    fn moves_in(&self, group: &OnDemandGroup, cell: &str, slot: &Value, machine: &[u32]) -> Result<(), AppError> {
        // absent-ok: `admit` read the machine's cards off this record before, and a machine of no record was refused there.
        let Some(record) = self.kept.section("hosts").and_then(|hosts| hosts.get(&group.host)) else {
            return Ok(());
        };
        let up = AssemblyRuns::nodes(record).into_iter().any(|(id, node)| id == cell && AssemblyRuns::up(node));
        let lands = self.placed(slot).on(machine);
        if !up || lands.is_none_or(|cards| cards.iter().all(|card| group.cards().contains(card))) {
            return Ok(());
        }
        let fields = AssemblyFields::read(&self.app.runners)?;
        let fit =
            self.mover(cell, slot, machine, &RunMeasure::of(&fields, slot)).fit(&CardRoom::of_record(record), group.cards());
        if let Some(words) = fit.refusal() {
            let params = [("cell", cell.to_string()), ("cards", OnDemandGroup::words_of(group.cards()))];
            return Err(AppError::with_status(words, 409).said("onDemandJoinCardFit", params));
        }
        let mut joined = group.clone();
        joined.cells.push(cell.to_string());
        self.cards_clear(&joined)
    }

    /// Whether the assembly `cell` of a group may take `config` as its settings: the rules it joined by (`admit`) hold for as long as it
    /// is one of the group's — it lands on the group's cards, and answers to a name of its own. An assembly of no group may take any.
    /// Where its machine's cards are not known now, where it lands is not held to them: a save is no place to refuse what nobody can tell.
    pub(super) fn keeps(&self, cell: &str, config: &BuildFields) -> Result<(), AppError> {
        let Some(group) = self.kept.group_of(cell) else {
            return Ok(());
        };
        let within =
            |words: String| AppError::with_status(format!("{cell} is in the on-demand group {}: {words}", group.id), 409);
        let slot = json!({"hostId": group.host, "config": config});
        if let Ok(machine) = self.kept.machine(&group.host) {
            let away = |error: AppError| {
                let words = format!("{} — keep it on the group's cards, or take it out of the group first", error.message);
                let mut refused = AppError { said: error.said, ..within(words) };
                if let Some(said) = &mut refused.said {
                    said.params.insert("keepGroup".to_string(), group.id.clone());
                }
                refused
            };
            self.fits(&slot, &group, cell, &machine).map_err(away)?;
        }
        // A controller restart loses lanes. The last report still owns the pair until a report says it stopped.
        let before = self.kept.slot(cell).and_then(|s| self.placed(s).on(group.cards()));
        let after = self.placed(&slot).on(group.cards());
        let pair = |boards: &Option<Vec<u32>>| boards.as_ref().is_some_and(|v| v.len() == 2);
        if (pair(&before) || pair(&after)) && before != after {
            let up = self.kept.section("hosts").and_then(|hosts| hosts.get(&group.host)).is_some_and(|record| {
                AssemblyRuns::nodes(record).into_iter().any(|(id, node)| id == cell && AssemblyRuns::up(node))
            });
            if up || self.app.on_demand.swap_of(&group.id).lane_of(cell).is_some() {
                return Err(within("stop the assembly before changing its reserved pair".into())
                    .said("trainStop", [("cell", cell), ("group", group.id.as_str())]));
            }
        }
        match self.twin(&group, cell, &slot) {
            Some((name, twin)) => Err(within(format!(
                "it would answer to «{name}» at the entry, as {twin} of the group does — give it a name of its own"
            ))),
            None => Ok(()),
        }
    }

    /// The name `cell` of `slot` answers to and another assembly of `group` that answers to it too, where one does.
    fn twin(&self, group: &OnDemandGroup, cell: &str, slot: &Value) -> Option<(String, String)> {
        let name = self.name(cell, slot);
        let others = group.cells.iter().filter(|other| *other != cell);
        let twin = others.into_iter().find(|other| self.kept.slot(other).is_some_and(|slot| self.name(other, slot) == name))?;
        Some((name, twin.clone()))
    }

    /// Another assembly of the group's machine, in no group of it, that answers to the name `cell` of `slot` answers to (issue #302):
    /// the machine's entry takes two of one name for two copies of one model, one output, and the group would hold the requests and
    /// stop the card of an assembly that is not its own.
    fn machine_twin(&self, group: &OnDemandGroup, cell: &str, slot: &Value) -> Option<(String, String)> {
        let name = self.name(cell, slot);
        let slots = self.kept.section("serverSlots").into_iter().flatten();
        let mine = |other: &Value| HostIds::canonical(&Coerce::stripped(other.get("hostId"))) == group.host;
        let twin = slots
            .filter(|(other, kept)| *other != cell && !group.cells.contains(other) && mine(kept))
            .find(|(other, kept)| self.name(other, kept) == name)?;
        Some((name, twin.0.clone()))
    }

    /// A named pair stays together. Only a single card can be replaced by a temporary pin.
    pub(super) fn fits(&self, slot: &Value, group: &OnDemandGroup, cell: &str, machine: &[u32]) -> Result<(), AppError> {
        let placed = self.placed(slot);
        if let Some(cards) = placed.on(machine).filter(|cards| cards.len() > 1) {
            if !matches!(placed, RunCards::Named(_)) {
                return Err(AppError::with_status(format!("{cell} must name both cards explicitly"), 409)
                    .said("trainBoth", [("cell", cell)]));
            }
            if cards.len() != 2 || cards.iter().any(|card| !machine.contains(card)) {
                let names = OnDemandGroup::words_of(&cards);
                let words = format!("{cell}: {names} unavailable on {}", group.host);
                return Err(AppError::with_status(words, 409)
                    .said("trainAway", [("cell", cell), ("cards", &names), ("host", &group.host)]));
            }
            group.fits(cell, &placed, machine)?;
            let record =
                self.kept.section("hosts").and_then(|h| h.get(&group.host)).ok_or_else(|| AppError::new("missing machine"))?;
            let fit = self.mover(cell, slot, machine, &Value::Null).fit(&CardRoom::of_record(record), group.cards());
            if let Some(why) = fit.refusal() {
                return Err(AppError::with_status(why, 409)
                    .said("trainFitPair", [("cell", cell.to_string()), ("cards", fit.missed_cards())]));
            }
            return Ok(());
        }
        let config = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        let moved = placed
            .on(machine)
            .and_then(|cards| cards.first().copied())
            .is_some_and(|card| self.app.runners.for_config(&config).on_card(&config, card).is_some());
        if moved {
            return Ok(());
        }
        group.fits(cell, &placed, machine)
    }

    /// Where a start of the assembly of `slot` lands, as its runner reads its settings (`Runner::cards`).
    pub(super) fn placed(&self, slot: &Value) -> RunCards {
        let config = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        self.app.runners.for_config(&config).cards(&config)
    }

    /// The slot of the assembly `cell` a start goes by: with its settings on the card its group put it on (`OnDemandGroups::PLACED`), while
    /// it is one of a group's and its runner moves it (`Runner::on_card`); as it is saved otherwise — an assembly of no group, or one never
    /// put anywhere. One reading for every start (`OnDemandGroups::placed_slot`) and for the cards an assembly of another group of the
    /// machine holds (`holders`, issue #454): one its group moved is where its group put it, not where its settings would put it.
    pub(super) fn placed_slot(&self, cell: &str, slot: &Value) -> Value {
        if matches!(self.placed(slot),RunCards::Named(cards) if cards.len()>1) {
            return slot.clone();
        }
        let card = slot.get(OnDemandGroups::PLACED).and_then(Value::as_u64).and_then(|card| u32::try_from(card).ok());
        let Some(card) = card.filter(|_| self.kept.group_of(cell).is_some()) else {
            return slot.clone();
        };
        let config = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        let Some(moved) = self.app.runners.for_config(&config).on_card(&config, card) else {
            return slot.clone();
        };
        let mut placed = slot.clone();
        Coerce::put(&mut placed, "config", Value::Object(moved.into_map()));
        let _unread = AliasRoles::place_card(self.kept.doc(), &self.app.runners, &mut placed, card);
        placed
    }

    /// The group's card held to its machine and to the other groups of it: a card the machine has, and no other group's. A machine has
    /// several groups since issue #454, one a card: the one rule left of a group's neighbours on its machine is this one.
    pub(super) fn cards_free(&self, group: &OnDemandGroup) -> Result<(), AppError> {
        let machine = self.kept.machine(&group.host)?;
        if let Some(card) = group.cards().iter().find(|card| !machine.contains(card)) {
            let words = format!("{} has no GPU {card}: its cards are {}", group.host, OnDemandGroup::words_of(&machine));
            return Err(AppError::with_status(words, 409));
        }
        for (id, read) in self.kept.groups() {
            // A record that does not read holds no card here: the list says it, with why.
            let Ok(other) = read else {
                continue;
            };
            let shared = group
                .cards()
                .iter()
                .find(|card| other.host == group.host && other.id != group.id && other.cards().contains(card));
            if let Some(card) = shared {
                let words = format!("GPU {card} of {} is in the group {id} already: a card is one group's at most", group.host);
                return Err(AppError::with_status(words, 409)
                    .said("onDemandCardTaken", [("card", format!("GPU {card}")), ("group", id.clone())]));
            }
        }
        Ok(())
    }

    /// What the assembly answers to at its machine's entry: the scout's own rule (`rules::ModelName`), over what the controller tells it
    /// of the cell (`MachineCells`).
    pub(super) fn name(&self, cell: &str, slot: &Value) -> String {
        ModelName::of(slot.get("config"), &SlotModel::path(self.app, slot), cell)
    }
}
