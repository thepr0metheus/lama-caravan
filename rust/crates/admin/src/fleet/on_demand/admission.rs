//! The rules an assembly joins an on-demand group by and keeps while it is one of it (issue #301), and the reading of the document they
//! are held to: the groups as they are kept, the machine's cards as its reports said them, the slots of its assemblies, the name each
//! answers to at the entry. Apart from the desk (`OnDemandGroups`), which makes the changes they let through, each under the document's
//! one lock with the reading that checked it.

use super::OnDemandGroups;
use super::pending::{Pending, Stands};
use super::placement::CardRoom;
use super::transfer::Admission;
use crate::app::App;
use crate::domain::aliases::AliasRoles;
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_ids::EngineIds;
use crate::domain::on_demand::OnDemandGroup;
use crate::domain::runner::RunCards;
use crate::fleet::server_cells::{AssemblyRuns, KeptCells, ServerCells};
use crate::paths::HostIds;
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::cell::OnceCell;

type GroupReading = (String, Result<OnDemandGroup, String>);

/// What the rules read of the document, as it is kept: a read here makes no section that the writer would then write (issue #85).
pub(super) struct Kept<'doc> {
    doc: &'doc Document,
    groups: OnceCell<Vec<GroupReading>>,
}

impl<'doc> Kept<'doc> {
    /// The reading of `doc`.
    pub(super) fn of(doc: &'doc Document) -> Self {
        Self { doc, groups: OnceCell::new() }
    }

    /// The document itself, for a reader of a fact kept outside the topology: the roles of the aliases, a machine's shown name.
    pub(super) fn doc(&self) -> &'doc Document {
        self.doc
    }

    /// A section of the topology, where there is one.
    pub(super) fn section(&self, name: &str) -> Option<&'doc Map<String, Value>> {
        self.doc.get("topology").and_then(|topology| topology.get(name)).and_then(Value::as_object)
    }

    /// A slot the group may admit.
    pub(super) fn candidate(&self, group: &OnDemandGroup, cell: &str) -> Result<&'doc Value, AppError> {
        let slot = match self.standing(group, cell) {
            Ok(here) => here.slot,
            Err(Gone::Missing) => return Err(ServerCells::gone(cell)),
            Err(Gone::Elsewhere(host)) => {
                let words = format!("{cell} is an assembly of {host}, the group is on {}", group.host);
                let params = [("cell", cell.to_string()), ("host", host), ("groupHost", group.host.clone())];
                return Err(AppError::with_status(words, 409).said("onDemandJoinElsewhere", params));
            }
        };
        // A record that waits is no assembly yet: what it would be is the request its scout keeps, which this controller could not take
        // (the review's findings 3 and 4 on !1149).
        if let Some(waits) = KeptCells::refusal(slot) {
            return Err(AppError::with_status(format!("{cell} is no assembly a group can take: {}", waits.message), 409));
        }
        Ok(slot)
    }

    /// The slot of `cell`, where it is kept.
    pub(super) fn slot(&self, cell: &str) -> Option<&'doc Value> {
        self.section("serverSlots")?.get(cell).filter(|slot| slot.is_object())
    }

    /// Every group the document keeps, by its id, in the order they were made: each read, or what does not read in it.
    pub(super) fn groups(&self) -> Vec<GroupReading> {
        let kept = self.section(OnDemandGroups::SECTION).into_iter().flatten();
        kept.map(|(id, record)| (id.clone(), OnDemandGroup::read(id, record))).collect()
    }

    /// All candidates in a list share one decoding of the immutable document.
    pub(super) fn readings(&self) -> &[GroupReading] {
        self.groups.get_or_init(|| self.groups())
    }

    /// The group `id`: not found, or one that does not read, refused in words.
    pub(super) fn group(&self, id: &str) -> Result<OnDemandGroup, AppError> {
        let record = self.section(OnDemandGroups::SECTION).and_then(|groups| groups.get(id));
        let record = record.ok_or_else(|| AppError::with_status(format!("no on-demand group {id}"), 404))?;
        let cached = self.groups.get().and_then(|groups| groups.iter().find(|(key, _)| key == id));
        cached
            .map_or_else(|| OnDemandGroup::read(id, record), |(_, read)| read.clone())
            .map_err(|why| AppError::with_status(format!("the on-demand group {id} does not read: {why}"), 500))
    }

    /// The group `asked` as it stands now, while it is on the machine that was asked for it: a machine takes its time to answer, and the group may
    /// go to another one meanwhile with all of its assemblies (`OnDemandGroups::follow_move`). What was answered is no word of that one.
    pub(super) fn still_there(&self, asked: &OnDemandGroup) -> Result<OnDemandGroup, AppError> {
        let group = self.group(&asked.id)?;
        if group.host == asked.host {
            return Ok(group);
        }
        let words = format!("the group {} went to {} while {} looked for room: add it again", group.id, group.host, asked.host);
        let params = [("group", group.id), ("host", asked.host.clone()), ("groupHost", group.host)];
        Err(AppError::with_status(words, 409).said("onDemandJoinGroupLeft", params))
    }

    /// The group that holds `cell`, where one does: a record that does not read holds nothing here — the list says it, with why.
    pub(super) fn group_of(&self, cell: &str) -> Option<OnDemandGroup> {
        let held = self.readings().iter().filter_map(|(_, read)| read.as_ref().ok());
        held.into_iter().find(|group| group.cells.iter().any(|other| other == cell)).cloned()
    }

    /// The cards machine `host` has, by their numbers, as its last report said them: a machine that never reported is not found, and
    /// one that reported no card has none to share.
    pub(super) fn machine(&self, host: &str) -> Result<Vec<u32>, AppError> {
        let record = self.section("hosts").and_then(|hosts| hosts.get(host));
        let record = record.ok_or_else(|| AppError::with_status(format!("no machine {host}: its scout never reported"), 404))?;
        let cards = Self::cards_of(record);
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
    /// The moment of this reading, one for everything it says (`now`).
    read_at: OnceCell<f64>,
    /// Missing files the list knows about before it reads the group.
    pub(super) missing: super::verdicts::MissingFiles,
}

impl<'app, 'doc> GroupRules<'app, 'doc> {
    /// The rules of `app` over `doc`.
    pub(super) fn of(app: &'app App, doc: &'doc Document) -> Self {
        Self { app, kept: Kept::of(doc), read_at: OnceCell::new(), missing: super::verdicts::MissingFiles::default() }
    }

    /// The moment of this reading: every run, load and transfer verdict in it is weighed against the same instant (#734).
    pub(super) fn now(&self) -> f64 {
        *self.read_at.get_or_init(|| self.app.now())
    }

    /// Whether the report heard `at` is still the machine's word at that moment.
    pub(super) fn current_transfer_report(&self, at: Option<f64>) -> bool {
        let now = self.now();
        super::view::GroupView::current_report(self.app, at, now) && at.is_some_and(|seen| seen <= now)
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
            self.admit_for(&group, cell, Admission::Add)?;
            group.cells.push(cell.clone());
        }
        Ok(group)
    }

    /// The rules an assembly is taken into `group` by. Ordinary admission never takes an assembly from another group.
    pub(super) fn admit_for(&self, group: &OnDemandGroup, cell: &str, mode: Admission<'_>) -> Result<(), AppError> {
        let (slot, machine) = self.belongs(group, cell, &mode)?;
        self.moves_in(group, cell, slot, &machine, mode)
    }

    /// The same, but for what runs on the cards now: an assembly that waits for its machine is held to these at every ask (`joins.rs`). Its slot,
    /// and the cards of the group's machine.
    pub(super) fn belongs(
        &self,
        group: &OnDemandGroup,
        cell: &str,
        mode: &Admission<'_>,
    ) -> Result<(&'doc Value, Vec<u32>), AppError> {
        let refused = |words: String, key: &'static str, params: Vec<(&'static str, String)>| {
            Err(AppError::with_status(words, 409).said(key, params))
        };
        let slot = self.kept.candidate(group, cell)?;
        if group.cells.iter().any(|other| other == cell) {
            return Err(AppError::with_status(format!("{cell} is in this group already"), 409));
        }
        if let Some(other) =
            self.kept.group_of(cell).filter(|other| other.id != group.id && !mode.leaves(&other.id, cell, &group.id))
        {
            let words = format!("{cell} is in the group {} already: an assembly is in one group at most", other.id);
            return refused(words, "onDemandJoinOtherGroup", vec![("cell", cell.to_string()), ("group", other.id)]);
        }
        if let Some(Stands::Waits { group: other, .. }) =
            Pending::of(self.kept.doc(), cell).map(|row| row.stands).filter(|_| matches!(mode, Admission::Add))
            && other != group.id
        {
            let words =
                format!("{cell} waits to join the group {other}: it joins it by itself, or the wait is cancelled there first");
            return refused(words, "onDemandJoinWaits", vec![("cell", cell.to_string()), ("group", other)]);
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
        Ok((slot, machine))
    }

    /// Join and optionally switch on together (#454). Only outsiders still holding cards after admission can block the switch.
    pub(super) fn join(&self, mut group: OnDemandGroup, cell: &str, switch_on: bool) -> Result<OnDemandGroup, AppError> {
        self.admit_for(&group, cell, Admission::Add)?;
        group.cells.push(cell.to_string());
        if switch_on && !group.on {
            self.cards_clear(&group)?;
            group.on = true;
        }
        Ok(group)
    }

    /// Whether the assembly `cell` of a group may take `config` as its settings: the rules it joined by (`admit_for`) hold for as long as it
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

    /// A named pair stays together. Only a single card can be replaced by a temporary pin. The refusal says the assembly by its name (#787).
    pub(super) fn fits(&self, slot: &Value, group: &OnDemandGroup, cell: &str, machine: &[u32]) -> Result<(), AppError> {
        let (placed, name) = (self.placed(slot), self.name(cell, slot));
        if let Some(cards) = placed.on(machine).filter(|cards| cards.len() > 1) {
            if !matches!(placed, RunCards::Named(_)) {
                return Err(AppError::with_status(format!("{name} must name both cards explicitly"), 409)
                    .said("trainBoth", [("cell", name)]));
            }
            if cards.len() != 2 || cards.iter().any(|card| !machine.contains(card)) {
                let names = OnDemandGroup::words_of(&cards);
                let words = format!("{name}: {names} unavailable on {}", group.host);
                return Err(AppError::with_status(words, 409)
                    .said("trainAway", [("cell", &name), ("cards", &names), ("host", &group.host)]));
            }
            group.fits(&name, &placed, machine)?;
            let record =
                self.kept.section("hosts").and_then(|h| h.get(&group.host)).ok_or_else(|| AppError::new("missing machine"))?;
            let fit = self.mover(cell, slot, machine, &Value::Null).fit(&CardRoom::of_record(record), group.cards());
            if let Some(why) = fit.refusal() {
                return Err(AppError::with_status(why, 409).said("trainFitPair", [("cell", name), ("cards", fit.missed_cards())]));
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
        group.fits(&name, &placed, machine)
    }

    /// Where a start of the assembly of `slot` lands, as its runner reads its settings (`Runner::cards`).
    pub(super) fn placed(&self, slot: &Value) -> RunCards {
        let config = EngineIds::placement_config(self.kept.doc(), &self.app.runners, slot);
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
        let Some(card) = OnDemandGroups::put_card(slot).filter(|_| self.kept.group_of(cell).is_some()) else {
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
        for (id, read) in self.kept.readings() {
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
}
