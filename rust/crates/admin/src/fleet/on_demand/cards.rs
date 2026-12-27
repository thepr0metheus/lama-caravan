//! The cards of a machine marked for on-demand models (issue #317, the owner's decisions of 2026-11-30): the marked cards of a machine
//! are the cards of its on-demand groups. A group holds one card or two, and a machine may have several groups, each on cards of its own:
//! a card marked makes the group of that card, and a card of a group is not unmarked — the group is deleted whole, with its cards.
//! The page of #453 marks no card any more («галочки на картах убрать»): it makes a group on a card by POST /api/on-demand/group/create,
//! and the route stays for the page of before, under the same rule.
//!
//! And where an assembly of a group runs: the card its group last put it on, kept with its slot (`OnDemandGroups::PLACED`), which every
//! start of it goes by — the switch's, its machine's watchdog's, its boot's — while it is one of a group's and its runner moves it.

use super::admission::{GroupRules, Kept};
use super::{OnDemandGroup, OnDemandGroups};
use crate::fleet::engine_moves::EngineMoves;
use crate::fleet::server_cells::{AssemblyRuns, ServerCells};
use crate::paths::HostIds;
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::BTreeSet;

impl OnDemandGroups<'_> {
    /// Group membership and cards when the move was saved.
    pub(crate) fn restart_place(doc: &Document, cell: &str) -> Value {
        Kept::of(doc).group_of(cell).map_or(Value::Null, |g| json!({"id":g.id,"cards":g.cards(),"on":g.on}))
    }

    /// Whether assembly `cell` may stand where `slot` says a group put it (`PLACED`), by its group in `doc`: that group holds the card, or both of a pair.
    /// One never put stands where its settings say.
    pub(crate) fn may_stand(doc: &Document, cell: &str, slot: &Value) -> bool {
        let Some(group) = Kept::of(doc).group_of(cell) else { return false };
        let holds = |card: &Value| card.as_u64().is_some_and(|card| group.cards().iter().any(|held| u64::from(*held) == card));
        match slot.get(Self::PLACED) {
            None => true,
            Some(Value::Array(pair)) => pair.iter().all(holds),
            Some(card) => holds(card),
        }
    }

    /// Take the assembly's turn first. Keep membership only for this check or the write it protects, never across the scout call.
    pub(super) fn accept_restarts<'c>(
        &self,
        group: Option<&str>,
        cells: impl IntoIterator<Item = &'c str>,
    ) -> Result<std::sync::MutexGuard<'_, ()>, AppError> {
        let membership = self.app.on_demand.membership();
        let moves = EngineMoves::of(self.app);
        if let Some(id) = group {
            moves.reserved(id)?;
        }
        for cell in cells {
            moves.accept_cell(cell)?;
        }
        Ok(membership)
    }

    /// The same of a group that is deleted, or that `cell` leaves: a restart whose machine went silent does not hold it.
    pub(super) fn accept_leaving(&self, group: &str, cell: Option<&str>) -> Result<std::sync::MutexGuard<'_, ()>, AppError> {
        let membership = self.app.on_demand.membership();
        EngineMoves::of(self.app).lets_go(group, cell)?;
        Ok(membership)
    }

    /// Whether the card of the assembly `cell` is another's of its group now, or may be: one that runs, by its machine's last report, or a change of the group's
    /// cards under way, `changing` naming such groups (`OnDemandMemory::changing`). Of two whose cards are not both known, one runs and the other waits for its
    /// request.
    pub(crate) fn card_taken(doc: &Document, cell: &str, changing: &BTreeSet<String>) -> bool {
        let kept = Kept::of(doc);
        let Some(group) = kept.group_of(cell) else { return false };
        let card = |cell: &str| kept.slot(cell).and_then(Self::put_card);
        let mine = card(cell);
        let up = AssemblyRuns::up_on(doc, &group.host);
        changing.contains(&group.id)
            || group.cells.iter().any(|other| {
                other != cell && up.contains(other) && mine.zip(card(other)).is_none_or(|(mine, other)| mine == other)
            })
    }

    pub(super) fn group_id(body: &Value) -> Result<String, AppError> {
        let id = Coerce::stripped(body.get("groupId"));
        if id.is_empty() { Err(AppError::new("groupId is required")) } else { Ok(id) }
    }

    /// The one card its group last put the assembly of `slot` on; none for one never put, or put on a pair.
    pub(super) fn put_card(slot: &Value) -> Option<u32> {
        slot.get(Self::PLACED).and_then(Value::as_u64).and_then(|card| u32::try_from(card).ok())
    }

    /// Card `card` of machine `hostId` marked for on-demand models or not: `{hostId, card, on}`. Marked, a card of no group makes the group
    /// of that card, as `create` makes it, whatever other groups the machine has; a card of a group is marked already. Unmarked, a card of
    /// a group is refused in words — the group is deleted whole —, and a card of no group is unmarked already. Answers
    /// the group of the card as the list says it; `group` null for a card of no group unmarked.
    pub fn mark(&self, body: &Value) -> Result<Value, AppError> {
        let host = HostIds::canonical(&Coerce::stripped(body.get("hostId")));
        if host.is_empty() {
            return Err(AppError::new("hostId is required"));
        }
        ServerCells::refuse_controller_host(&host)?;
        let card = body.get("card").and_then(Value::as_u64).and_then(|card| u32::try_from(card).ok());
        let Some(card) = card else {
            return Err(AppError::new("card must name a card by its number on the board, as 1"));
        };
        let Some(on) = body.get("on").and_then(Value::as_bool) else {
            return Err(AppError::new("on must be true or false"));
        };
        // A card is one group's at most (`GroupRules::cards_free`): the group of the card, where there is one, is the only one.
        let group = self.app.admin.read(|doc| {
            let kept = Kept::of(doc).groups().into_iter().filter_map(|(_, read)| read.ok());
            kept.into_iter().find(|group| group.host == host && group.cards().contains(&card))
        });
        match (group, on) {
            (Some(group), true) => self.answer(&group),
            (Some(group), false) => {
                let words =
                    format!("GPU {card} is the card of the on-demand group {}: delete the group to give the card up", group.id);
                Err(AppError::with_status(words, 409))
            }
            (None, true) => self.create(&json!({"hostId": host, "cards": [card]})),
            (None, false) => Ok(json!({"ok": true, "group": null})),
        }
    }

    /// Assembly `cell` goes on card `card`, kept with its slot: what each start of it goes by (`placed_slot`). The words where its slot is
    /// gone.
    pub(super) fn place(&self, cell: &str, card: u32) -> Result<(), String> {
        let kept = self.app.admin.saving(|doc| {
            let Some(position) = GroupRules::of(self.app, doc).position(cell, card) else {
                return false;
            };
            let mut topology = Topology::of(doc);
            let Some(slot) = topology.find_slot(cell).filter(|slot| slot.is_object()) else {
                return false;
            };
            Coerce::put(slot, Self::PLACED, position);
            true
        });
        if kept { Ok(()) } else { Err(format!("no assembly {cell} on this controller")) }
    }

    /// The slot a start of assembly `cell` on card `card` would go by, looked at before anybody leaves the card for it (issue #787): as `place` would leave
    /// it, and nothing is written. None where `place` would find no such assembly.
    pub(super) fn slot_on(&self, cell: &str, card: u32) -> Option<Value> {
        self.app.admin.read(|doc| {
            let rules = GroupRules::of(self.app, doc);
            let position = rules.position(cell, card)?;
            let mut slot = rules.kept.slot(cell)?.clone();
            Coerce::put(&mut slot, Self::PLACED, position);
            Some(rules.placed_slot(cell, &slot))
        })
    }

    /// The slot of assembly `cell` a start goes by, under the document's lock for the reading (`GroupRules::placed_slot`): with its
    /// settings on the card its group put it on, while it is one of a group's and its runner moves it; as it is saved otherwise.
    pub fn placed_slot(&self, cell: &str, slot: &Value) -> Value {
        self.app.admin.read(|doc| GroupRules::of(self.app, doc).placed_slot(cell, slot))
    }

    /// The same where a page asks of a start to come (#753): an assembly its group never put anywhere yet goes to the group's card, whatever its
    /// settings say. Which of two cards it gets the group says at the start, so with two it stays where it is.
    pub(crate) fn slot_to_be(&self, cell: &str, slot: &Value) -> Value {
        self.app.admin.read(|doc| {
            let rules = GroupRules::of(self.app, doc);
            let mut to_be = slot.clone();
            if let Some([card]) = rules.kept.group_of(cell).as_ref().map(OnDemandGroup::cards) {
                Coerce::put(&mut to_be, Self::PLACED, json!(card));
            }
            rules.placed_slot(cell, &to_be)
        })
    }
}

impl GroupRules<'_, '_> {
    /// Where a start of assembly `cell` on card `card` stands, as its slot keeps it (`OnDemandGroups::PLACED`): that card, or both of a pair, the first of
    /// which is `card`. None where its group puts it on no such card.
    fn position(&self, cell: &str, card: u32) -> Option<Value> {
        let group = self.kept.group_of(cell)?;
        if (!group.on && group.cards().len() == 2) || !group.cards().contains(&card) {
            return None;
        }
        match self.placed(self.kept.slot(cell)?).on(group.cards()).as_deref() {
            Some([a, b]) if *a == card && group.cards().contains(b) => Some(json!([a, b])),
            Some([_]) => Some(json!(card)),
            _ => None,
        }
    }
}
