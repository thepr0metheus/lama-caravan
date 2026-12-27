//! The on-demand groups of the fleet (issue #301, epic #299): made, changed and deleted, an assembly added to one and taken out of it,
//! each refused in words where it cannot be. The record is `domain::on_demand::OnDemandGroup`; this is the controller's desk over the
//! document that keeps the groups (`topology.onDemandGroups`, by id). What it holds a change to — the machine's cards, the other groups,
//! the slots of the assemblies, their names at the entry — is `admission::GroupRules`. A check and the write it lets through are one
//! change of the document, under its one lock: two requests at once never put one assembly, or one card, in two groups.
//!
//! A group is switched on or off (issue #333, the owner's decisions of 2026-11-30), and is made off (issue #460, the mock-ups of #453):
//! made on, an empty group held a free card for nobody — an assembly of no group refused its start there, and stopped where it came. The
//! operator switches it on, and the warning comes then. It is switched on only while none holds its cards (`GroupRules::cards_clear`), or
//! with the one that holds them stopped first by the same request (issue #459, `clearing.rs`); while it is on no assembly of no group
//! starts on them (`lets_start`), and one that came onto them past the rule, on them alone, the controller stops (issue #355, `evict.rs`).
//! An assembly taken out of a group stops: «и её остановка». A board belongs to one group at most. Ordinary admission and transfer have
//! separate verdicts (verdicts.rs).

use crate::app::App;
use crate::domain::assembly::AssemblyFields;
use crate::domain::build_fields::BuildFields;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::server_cells::ServerCells;
use crate::paths::HostIds;
use crate::store::base::Document;
use crate::store::topology::Topology;
use admission::{GroupRules, Kept};
pub use hands::{CardHands, Readiness};
use net::Randomness;
pub use page_talk::PageTalk;
use pending::Pending;
use plumbing::log::Log;
use rules::{AppError, CellId, Coerce};
use serde_json::{Value, json};
use shelf::Ask;
pub use switch::{OnDemandMemory, OnDemandSwitch};
pub(crate) use view::GroupView;
pub(crate) use wishes::Wishes;

pub(in crate::fleet) mod absence;
mod admission;
mod after_fall;
mod at_work;
mod awaiting;
mod beside;
mod by_hand;
mod cards;
mod clearing;
mod course;
pub(crate) mod demand;
mod departure;
mod disk_look;
mod evict;
mod failures;
pub(crate) mod hands;
mod holders;
mod joining;
mod joins;
mod lane;
mod lanes;
mod leaving;
mod marks;
mod message_end;
mod message_number;
mod names;
mod nowhere;
mod page_messages;
mod page_talk;
mod pair_files;
mod pairs;
mod pending;
mod place;
mod placement;
mod plan;
mod reported_run;
mod shelf;
pub mod silence;
mod starting;
mod stopped;
mod stopping;
mod swap;
mod switch;
mod switching;
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
mod transfer;
mod turns;
mod verdicts;
mod view;
mod waits;
mod wish_turn;
mod wishes;
mod word;

/// The desk.
pub struct OnDemandGroups<'app> {
    app: &'app App,
}

impl<'app> OnDemandGroups<'app> {
    /// Where the document keeps them, in its topology.
    pub const SECTION: &'static str = "onDemandGroups";
    /// Beside them: the assemblies whose group's machine has yet to say it keeps their files (issue #763, `pending.rs`), by the assembly's id.
    pub const JOINS: &'static str = "onDemandJoins";
    /// The field of an assembly's slot that keeps the card its group last put it on (issue #317): a start of it — the switch's, its
    /// machine's watchdog's, its boot's — goes on that card while it is one of a group's and is moved (`placed_slot`).
    pub const PLACED: &'static str = "onDemandCard";
    /// How many times a new id is drawn before the draw is given up: four random bytes meet a taken name about never.
    const DRAWS: usize = 8;

    /// The group desk of this controller.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Every group, or the groups of machine `host` where it names one, as the API says them (`shown`), in the order they were made. A
    /// record that does not read is said with why, whatever machine is asked of: which machine it is of does not read either.
    pub fn list(&self, host: &str) -> Result<Value, AppError> {
        let host = HostIds::canonical(host);
        self.read_pairs(None);
        self.listing(&host, verdicts::MissingFiles::of(self.app, &host), false)
    }

    /// The panel requests a consistent view across the membership change and switch passes (#734).
    pub fn list_with_transfers(&self, host: &str) -> Result<Value, AppError> {
        let host = HostIds::canonical(host);
        self.read_pairs(None);
        let missing = verdicts::MissingFiles::of(self.app, &host);
        let _membership = self.app.on_demand.membership();
        self.listing(&host, missing, true)
    }

    /// A new group: `{hostId, cards, cellIds?, sliceMinutes?, waitSeconds?}` — the machine, the card or the two the group shares, the
    /// assemblies it starts with, and the two figures, their defaults where the request names none. Beside the machine's other groups, on
    /// cards none of them holds; switched off, as every group is made (issue #460). An assembly whose machine still looks for room for its files
    /// is no assembly of the group yet: the answer names it among those that wait (`joining`, issue #763).
    pub fn create(&self, body: &Value) -> Result<Value, AppError> {
        let host = HostIds::canonical(&Coerce::stripped(body.get("hostId")));
        if host.is_empty() {
            return Err(AppError::new("hostId is required"));
        }
        ServerCells::refuse_controller_host(&host)?;
        let cards = OnDemandGroup::cards_of(body.get("cards"))?;
        let (slice_minutes, wait_seconds) =
            (OnDemandGroup::slice_of(body.get("sliceMinutes"))?, OnDemandGroup::wait_of(body.get("waitSeconds"))?);
        let asked = Self::cells_of(body.get("cellIds"))?;
        self.read_pairs(None);
        let turn = self.app.on_demand.turns.take(&asked);
        drop(self.accept_restarts(None, asked.iter().map(String::as_str))?);
        let (id, created_at) = (self.fresh_id()?, self.app.now_whole());
        let group = OnDemandGroup { id, host, cards, cells: Vec::new(), slice_minutes, wait_seconds, created_at, on: false };
        self.app.admin.read(|doc| GroupRules::of(self.app, doc).form(group.clone(), &asked))?;
        // The copies of the assemblies the group is made with are asked of its machine's shelf as they are for one added later (issue #303):
        // a shelf that cannot hold them is no machine to make this group on, and the words of that are heard before a group is made.
        let mut held = self.hold_copies(&turn, &group, &asked, &Ask::PRESS);
        let made = self.write_group(&group.id, asked.iter().map(String::as_str), |doc| {
            let rules = GroupRules::of(self.app, &*doc);
            let mut made = rules.form(group.clone(), &asked)?;
            if !asked.is_empty() {
                rules.folder(&made)?;
            }
            // Those whose files the machine has yet to say it keeps join the group as it answers (issue #763). One it refuses makes no group.
            let waits = held.waits(self.app, doc)?;
            made.cells.retain(|cell| !waits.contains(cell));
            // One that another group refused is no longer said there: it is this one's.
            for cell in &made.cells {
                Pending::take(doc, cell);
            }
            for cell in &waits {
                Pending::waits(cell, &made.id, false).put(doc);
            }
            Ok(made)
        });
        let made = made.inspect_err(|_| self.forgo(&turn, &held))?;
        let cards = OnDemandGroup::words_of(made.cards());
        let waiting = self.waiting(&turn, &held);
        Log::line(&format!(
            "[on-demand] group {} made on {}: {cards}, its assemblies {:?}{waiting}, off until the operator switches it on",
            made.id, made.host, made.cells
        ));
        let mut answer = self.answer(&made)?;
        Coerce::put(&mut answer, "copies", held.json());
        Ok(answer)
    }

    /// A group's card, its slice or its wait from now on: `{groupId, cards?, sliceMinutes?, waitSeconds?}`; what the request does not
    /// name stays. A new card is held to the machine, to the other groups and to every assembly of the group; the assembly on the card it
    /// leaves goes on with its work on the new one (`OnDemandSwitch::move_on`). A group stays on its machine.
    pub fn change(&self, body: &Value) -> Result<Value, AppError> {
        let id = Self::group_id(body)?;
        self.read_pairs(None);
        let membership = self.app.on_demand.membership();
        crate::fleet::engine_moves::EngineMoves::of(self.app).reserved(&id)?;
        let said = |key: &str| body.get(key).filter(|said| !said.is_null());
        let cards = said("cards").map(|cards| OnDemandGroup::cards_of(Some(cards))).transpose()?;
        let slice = said("sliceMinutes").map(|slice| OnDemandGroup::slice_of(Some(slice))).transpose()?;
        let wait = said("waitSeconds").map(|wait| OnDemandGroup::wait_of(Some(wait))).transpose()?;
        let moved = HostIds::canonical(&Coerce::stripped(body.get("hostId")));
        let (changed, card_changed) = self.app.admin.saving(|doc| {
            let rules = GroupRules::of(self.app, &*doc);
            let mut group = rules.kept.group(&id)?;
            if !moved.is_empty() && moved != group.host {
                let words = format!("the group {id} stays on {}: make a group on {moved} for {moved}'s cards", group.host);
                return Err(AppError::with_status(words, 409));
            }
            let card_changed = cards.as_ref().is_some_and(|cards| cards != group.cards());
            if let Some(cards) = cards {
                group.cards = cards;
                rules.cards_free(&group)?;
                let machine = rules.kept.machine(&group.host)?;
                for (cell, slot) in group.cells.iter().filter_map(|cell| Some((cell, rules.kept.slot(cell)?))) {
                    rules.fits(slot, &group, cell, &machine)?;
                }
                // A group switched on takes no card an assembly of no group holds, by a change of its cards no more than by its switch.
                if group.on {
                    rules.cards_clear(&group)?;
                }
            }
            group.slice_minutes = slice.unwrap_or(group.slice_minutes);
            group.wait_seconds = wait.unwrap_or(group.wait_seconds);
            Self::put(doc, &group);
            Ok((group, card_changed))
        })?;
        if card_changed {
            self.app.on_demand.reset_failures(&id, self.app.now_whole());
        }
        drop(membership);
        self.answer(&changed)
    }

    /// Whether the assembly `cell` may take `config` as its settings (`CellOps::save_config`): while it is one of a group's, the group's
    /// rules hold for it (`GroupRules::keeps`).
    pub(super) fn keeps(&self, doc: &Document, cell: &str, config: &BuildFields) -> Result<(), AppError> {
        GroupRules::of(self.app, doc).keeps(cell, config)
    }

    fn answer(&self, group: &OnDemandGroup) -> Result<Value, AppError> {
        let fields = AssemblyFields::read(&self.app.runners)?;
        let swaps = self.app.on_demand.swaps().clone();
        let demand = demand::ProxyDemand::of(self.app).read();
        let missing = verdicts::MissingFiles::of(self.app, &group.host);
        let shown = self.app.admin.read(|doc| {
            let mut rules = GroupRules::of(self.app, doc);
            rules.missing = missing;
            let groups = rules.kept.groups();
            let neighbours = groups
                .iter()
                .filter_map(|(_, read)| read.as_ref().ok())
                .filter(|other| other.host == group.host && other.id != group.id);
            let views = Self::showing_views(&rules, &fields, neighbours);
            let view = GroupView::of(&rules, &fields, group.clone());
            Self::shown(&rules, &fields, &view, &views, &swaps, demand.as_ref(), false)
        });
        Ok(json!({"ok": true, "group": shown}))
    }

    /// A group written as `change` makes it of the document, the switch's passes held out of the change.
    fn write_group<'c>(
        &self,
        id: &str,
        cells: impl IntoIterator<Item = &'c str>,
        change: impl FnOnce(&mut Document) -> Result<OnDemandGroup, AppError>,
    ) -> Result<OnDemandGroup, AppError> {
        let _membership = self.accept_restarts(Some(id), cells)?;
        let group = self.app.admin.saving(|doc| {
            let group = change(doc)?;
            Self::put(doc, &group);
            Ok::<_, AppError>(group)
        })?;
        self.app.on_demand.stops_follow(&group);
        Ok(group)
    }

    fn put(doc: &mut Document, group: &OnDemandGroup) {
        Topology::of(doc).named(Self::SECTION).insert(group.id.clone(), group.json());
    }

    /// The assemblies a new group starts with: none where the request names none, else every one by its id.
    fn cells_of(said: Option<&Value>) -> Result<Vec<String>, AppError> {
        let Some(said) = said.filter(|said| !said.is_null()) else {
            return Ok(Vec::new());
        };
        let list = said.as_array().ok_or_else(|| AppError::new("cellIds must be a list of the assemblies' ids"))?;
        let read = |cell: &Value| {
            CellId::read(cell).ok_or_else(|| AppError::new(format!("{} is no assembly's id", Coerce::str_of(Some(cell)))))
        };
        list.iter().map(read).collect()
    }

    /// A new group's id: four bytes of the system's randomness, drawn again for one taken.
    fn fresh_id(&self) -> Result<String, AppError> {
        for _ in 0..Self::DRAWS {
            let Some(id) = Randomness::bytes(4).and_then(|bytes| OnDemandGroup::fresh_id(&bytes)) else {
                return Err(AppError::with_status("the system gave no randomness for a new group's id", 500));
            };
            let taken =
                self.app.admin.read(|doc| Kept::of(doc).section(Self::SECTION).is_some_and(|groups| groups.contains_key(&id)));
            if !taken {
                return Ok(id);
            }
        }
        Err(AppError::with_status("no free id for a new group", 500))
    }
}
