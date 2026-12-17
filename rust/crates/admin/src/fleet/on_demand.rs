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
//! An assembly taken out of a group stops: «и её остановка».
//!
//! A board belongs to one group at most. Admission is checked for every
//! assembly of the machine outside a group whether the add would take it, before any transfer (`admits`, `verdicts.rs`). A running one
//! from another card joins only where it may go on with its work on the group's card, which the group moves it onto
//! (`GroupRules::moves_in`).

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
use leaving::Leaving;
use net::Randomness;
use plumbing::log::Log;
use rules::{AppError, CellId, Coerce};
use serde_json::{Value, json};
pub use switch::{OnDemandMemory, OnDemandSwitch};
use view::GroupView;

mod admission;
mod beside;
mod cards;
mod clearing;
mod course;
mod demand;
mod evict;
mod failures;
mod hands;
mod holders;
mod lanes;
mod leaving;
mod marks;
mod pairs;
mod placement;
mod plan;
mod shelf;
mod swap;
mod switch;
mod switching;
#[cfg(test)]
mod tests;
mod trials;
mod verdicts;
mod view;

/// The desk.
pub struct OnDemandGroups<'app> {
    app: &'app App,
}

impl<'app> OnDemandGroups<'app> {
    /// Where the document keeps them, in its topology.
    pub const SECTION: &'static str = "onDemandGroups";
    /// The field of an assembly's slot that keeps the card its group last put it on (issue #317): a start of it — the switch's, its
    /// machine's watchdog's, its boot's — goes on that card while it is one of a group's and is moved (`placed_slot`).
    pub const PLACED: &'static str = "onDemandCard";
    /// How many times a new id is drawn before the draw is given up: four random bytes meet a taken name about never.
    const DRAWS: usize = 8;

    /// The desk of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Every group, or the groups of machine `host` where it names one, as the API says them (`shown`), in the order they were made. A
    /// record that does not read is said with why, whatever machine is asked of: which machine it is of does not read either.
    pub fn list(&self, host: &str) -> Result<Value, AppError> {
        let fields = AssemblyFields::read(&self.app.runners)?;
        let host = HostIds::canonical(host);
        let swaps = self.app.on_demand.swaps().clone();
        let groups: Vec<Value> = self.app.admin.read(|doc| {
            let rules = GroupRules::of(self.app, doc);
            let groups = rules.kept.groups();
            let wanted = |group: &OnDemandGroup| host.is_empty() || group.host == host;
            let views = Self::showing_views(
                &rules,
                &fields,
                groups.iter().filter_map(|(_, read)| read.as_ref().ok()).filter(|group| wanted(group)),
            );
            groups
                .into_iter()
                .filter_map(|(id, read)| match read {
                    Ok(group) => views
                        .iter()
                        .find(|view| view.group.id == group.id)
                        .map(|view| self.shown(&rules, &fields, view, &views, &swaps)),
                    Err(why) => Some(json!({"id": id, "unreadable": why})),
                })
                .collect()
        });
        Ok(json!({"ok": true, "groups": groups}))
    }

    /// A new group: `{hostId, cards, cellIds?, sliceMinutes?, waitSeconds?}` — the machine, the card the group shares (a list of one,
    /// issue #454), the assemblies it starts with, and the two figures, their defaults where the request names none. Beside the machine's
    /// other groups, on a card none of them holds; switched off, as every group is made (issue #460).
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
        let _membership = self.app.on_demand.membership();
        let (id, created_at) = (self.fresh_id()?, self.app.now_whole());
        let group = OnDemandGroup { id, host, cards, cells: Vec::new(), slice_minutes, wait_seconds, created_at, on: false };
        self.app.admin.read(|doc| GroupRules::of(self.app, doc).form(group.clone(), &asked))?;
        // The copies of the assemblies the group is made with are asked of its machine's shelf as they are for one added later (issue #303):
        // a shelf that cannot hold them is no machine to make this group on, and the words of that are heard before a group is made.
        let (machine, asked_cells) = (group.host.clone(), asked.clone());
        let copies = self.hold_copies(&group, &asked)?;
        let made = match self.app.admin.saving(|doc| {
            let group = GroupRules::of(self.app, &*doc).form(group, &asked)?;
            Self::put(doc, &group);
            Ok(group)
        }) {
            Ok(made) => made,
            Err(why) => {
                // A rule of the group refused what the shelf had already been told to hold: the word is taken back, and what the copies
                // brought, if they brought anything, is an ordinary copy of the shelf at once.
                for cell in &asked_cells {
                    drop(self.release_copies(&machine, cell));
                }
                return Err(why);
            }
        };
        let cards = OnDemandGroup::words_of(made.cards());
        Log::line(&format!(
            "[on-demand] group {} made on {}: {cards}, its assemblies {:?}, off until the operator switches it on",
            made.id, made.host, made.cells
        ));
        let mut answer = self.answer(&made)?;
        Coerce::put(&mut answer, "copies", copies);
        Ok(answer)
    }

    /// A group's card, its slice or its wait from now on: `{groupId, cards?, sliceMinutes?, waitSeconds?}`; what the request does not
    /// name stays. A new card is held to the machine, to the other groups and to every assembly of the group; the assembly on the card it
    /// leaves goes on with its work on the new one (`OnDemandSwitch::move_on`). A group stays on its machine.
    pub fn change(&self, body: &Value) -> Result<Value, AppError> {
        let id = Self::group_id(body)?;
        let _membership = self.app.on_demand.membership();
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
        self.answer(&changed)
    }

    /// The group named `groupId` deleted: its assemblies are no group's any more, and stay what they are — running ones keep running,
    /// as the group's window promises before the delete («сборки останутся там, где работают»). Unlike an assembly taken out of a group
    /// (`remove`), which stops: the owner's decision of 2026-11-30 names that one, and the delete is not decided yet.
    pub fn delete(&self, body: &Value) -> Result<Value, AppError> {
        let id = Self::group_id(body)?;
        let _membership = self.app.on_demand.membership();
        let removed = self.app.admin.saving(|doc| {
            let groups = doc.get_mut("topology").and_then(|topology| topology.get_mut(Self::SECTION));
            groups.and_then(Value::as_object_mut).and_then(|groups| groups.shift_remove(&id))
        });
        let Some(record) = removed else {
            return Err(AppError::with_status(format!("no on-demand group {id}"), 404));
        };
        self.app.on_demand.swaps().remove(&id);
        // The machine's shelf is told to stop holding the copies of a group that is no more, and it deletes nothing: the files its
        // assemblies left there stay, and are ordinary copies of the shelf from this moment (issue #303). A record that does not read as a
        // group — one of two cards, kept from before issue #454 — names its machine and its assemblies all the same (`named`).
        let copies = match OnDemandGroup::named(&record) {
            Ok((host, cells)) => self.released(&host, &cells),
            // A record that names neither machine nor assembly has no word to take back, and that is said here, not left out.
            Err(why) => json!({"asked": false, "why": format!("the record of the group {id} did not read: {why}")}),
        };
        Log::line(&format!("[on-demand] group {id} deleted"));
        Ok(json!({"ok": true, "groupId": id, "copies": copies}))
    }

    /// The assembly `cellId` added to the group `groupId`, held to every rule of an assembly of a group (`GroupRules::admit`): `{groupId,
    /// cellId, switchOn?}`. With `switchOn` true the group is switched on in the same change (issue #454, «взять в группу и включить»,
    /// `GroupRules::join`): the assembly that held the group's card, taken in, keeps running there as the group's own — two requests would
    /// let the group, still off, stop it between them. Its copies are asked of the group's machine's shelf before the group is written
    /// (issue #303): the copy of an assembly of a group begins when it joins it, so that the first change of assemblies does not wait on
    /// it, and a shelf that has no place for them answers in its own words with the group left exactly as it stood.
    pub fn add(&self, body: &Value) -> Result<Value, AppError> {
        let id = Self::group_id(body)?;
        let cell = ServerCells::asked_id(body)?;
        let switch_on = Self::switch_on(body)?;
        let _membership = self.app.on_demand.membership();
        let group = self.app.admin.read(|doc| {
            let rules = GroupRules::of(self.app, doc);
            rules.join(rules.kept.group(&id)?, &cell, switch_on)
        })?;
        let copies = self.hold_copies(&group, std::slice::from_ref(&cell))?;
        let joined = self.app.admin.saving(|doc| {
            let rules = GroupRules::of(self.app, &*doc);
            let before = rules.kept.group(&id)?;
            let was_on = before.on;
            let joined = rules.join(before, &cell, switch_on)?;
            Self::put(doc, &joined);
            Ok::<_, AppError>((joined, !was_on && switch_on))
        });
        let (group, switched) = match joined {
            Ok(joined) => joined,
            Err(why) => {
                // A rule of the group refused what the shelf had already been told to hold: the word is taken back, and the files the copy
                // brought, if it brought any, become an ordinary copy of the shelf at once.
                drop(self.release_copies(&group.host, &cell));
                return Err(why);
            }
        };
        let now = self.app.now_whole();
        self.app.on_demand.joined(&id, &cell, now);
        if switched {
            self.app.on_demand.reset_failures(&id, now);
            Log::line(&format!("[on-demand] {cell} taken into the group {id}, and the group switched on"));
        }
        let mut answer = self.answer(&group)?;
        Coerce::put(&mut answer, "copies", copies);
        Ok(answer)
    }

    /// The assembly `cellId` taken out of the group `groupId`: one on the group's machine stops (issue #333, the owner: «и её
    /// остановка»), whether it was on the cards or not, and keeps what its last run took. One gone from that machine — deleted, or moved
    /// to another — only leaves the list: no stop is sent anywhere (issue #354, `Leaving`). What was done is `stopped`; the group is no
    /// less without it where the stop failed.
    pub fn remove(&self, body: &Value) -> Result<Value, AppError> {
        let id = Self::group_id(body)?;
        let cell = ServerCells::asked_id(body)?;
        let _membership = self.app.on_demand.membership();
        let (group, leaving) = self.app.admin.saving(|doc| {
            let kept = Kept::of(&*doc);
            let mut group = kept.group(&id)?;
            let leaving = Leaving::of(kept.standing(&group, &cell));
            let before = group.cells.len();
            group.cells.retain(|other| *other != cell);
            if group.cells.len() == before {
                return Err(AppError::with_status(format!("{cell} is no assembly of the group {id}"), 404));
            }
            Self::put(doc, &group);
            // The card its group put it on is the group's word: out of the group, it starts as its settings say (issue #317).
            if let Some(slot) = Topology::of(doc).find_slot(&cell) {
                Coerce::take(slot, Self::PLACED);
            }
            Ok((group, leaving))
        })?;
        self.app.on_demand.left(&id, &cell);
        Log::line(&leaving.line(&cell, &id));
        let stopped = leaving.act(self.app, &cell);
        let mut answer = self.answer(&group)?;
        Coerce::put(&mut answer, "stopped", stopped);
        // The shelf of the group's machine stops holding the copies of an assembly that left the group, and deletes nothing: its files stay
        // where they lie, and a trim that needs the place may give them up from now on (issue #303, the owner: «этот наряд их не удаляет»).
        Coerce::put(&mut answer, "copies", self.released(&group.host, std::slice::from_ref(&cell)));
        Ok(answer)
    }

    /// Whether the assembly `cell` may take `config` as its settings (`CellOps::save_config`): while it is one of a group's, the group's
    /// rules hold for it (`GroupRules::keeps`).
    pub(super) fn keeps(&self, doc: &Document, cell: &str, config: &BuildFields) -> Result<(), AppError> {
        GroupRules::of(self.app, doc).keeps(cell, config)
    }

    /// The assembly `cell` taken out of every group: its slot is deleted (`ServerCells::delete_slot`), and a group would say it gone for
    /// ever. The groups it left, by their ids.
    pub fn let_go(doc: &mut Document, cell: &str) -> Vec<String> {
        Self::each(doc, |group| {
            let before = group.cells.len();
            group.cells.retain(|other| other != cell);
            group.cells.len() != before
        })
    }

    /// The groups of machine `from` go to machine `to` with its assemblies (`ServerCells::move_host_cells`): a group lives where its
    /// assemblies are. The groups that went, by their ids.
    pub fn follow_move(doc: &mut Document, from: &str, to: &str) -> Vec<String> {
        Self::each(doc, |group| {
            let moves = group.host == from;
            if moves {
                group.host = to.to_string();
            }
            moves
        })
    }

    /// `change` over each group that reads, kept where it says it changed the group; the ids of those.
    fn each(doc: &mut Document, mut change: impl FnMut(&mut OnDemandGroup) -> bool) -> Vec<String> {
        let groups = Kept::of(&*doc).groups();
        let mut changed = Vec::new();
        for (id, read) in groups {
            if let Ok(mut group) = read
                && change(&mut group)
            {
                Self::put(doc, &group);
                changed.push(id);
            }
        }
        changed
    }

    fn answer(&self, group: &OnDemandGroup) -> Result<Value, AppError> {
        let fields = AssemblyFields::read(&self.app.runners)?;
        let swaps = self.app.on_demand.swaps().clone();
        let shown = self.app.admin.read(|doc| {
            let rules = GroupRules::of(self.app, doc);
            let groups = rules.kept.groups();
            let neighbours = groups
                .iter()
                .filter_map(|(_, read)| read.as_ref().ok())
                .filter(|other| other.host == group.host && other.id != group.id);
            let views = Self::showing_views(&rules, &fields, neighbours);
            let view = GroupView::of(&rules, &fields, group.clone());
            self.shown(&rules, &fields, &view, &views, &swaps)
        });
        Ok(json!({"ok": true, "group": shown}))
    }

    fn put(doc: &mut Document, group: &OnDemandGroup) {
        Topology::of(doc).named(Self::SECTION).insert(group.id.clone(), group.json());
    }

    fn group_id(body: &Value) -> Result<String, AppError> {
        let id = Coerce::stripped(body.get("groupId"));
        if id.is_empty() { Err(AppError::new("groupId is required")) } else { Ok(id) }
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
