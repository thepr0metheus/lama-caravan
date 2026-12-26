//! The cards of a machine marked for on-demand models (issue #317, the owner's decisions of 2026-11-30): the marked cards of a machine
//! are the cards of its on-demand groups. A group holds one card or two, and a machine may have several groups, each on cards of its own:
//! a card marked makes the group of that card, and a card of a group is not unmarked — the group is deleted whole, with its cards.
//! The page of #453 marks no card any more («галочки на картах убрать»): it makes a group on a card by POST /api/on-demand/group/create,
//! and the route stays for the page of before, under the same rule.
//!
//! And where an assembly of a group runs: the card its group last put it on, kept with its slot (`OnDemandGroups::PLACED`), which every
//! start of it goes by — the switch's, its machine's watchdog's, its boot's — while it is one of a group's and its runner moves it.

use super::OnDemandGroups;
use super::admission::{GroupRules, Kept};
use crate::domain::on_demand::OnDemandGroup;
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

    /// What a person knows the group `id` by: it has no name, so its cards. None of a group that is gone or does not read.
    pub(crate) fn shown_as(doc: &Document, id: &str) -> Option<String> {
        Kept::of(doc).group(id).ok().map(|group| OnDemandGroup::words_of(group.cards()))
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
            let rules = GroupRules::of(self.app, doc);
            let Some(group) = rules.kept.group_of(cell) else {
                return false;
            };
            if (!group.on && group.cards().len() == 2) || !group.cards().contains(&card) {
                return false;
            }
            let Some(read) = rules.kept.slot(cell) else {
                return false;
            };
            let boards = rules.placed(read).on(group.cards());
            let position = match boards.as_deref() {
                Some([a, b]) if *a == card && group.cards().contains(a) && group.cards().contains(b) => json!([a, b]),
                Some([_]) if group.cards().contains(&card) => json!(card),
                _ => return false,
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

    /// The slot of assembly `cell` a start goes by, under the document's lock for the reading (`GroupRules::placed_slot`): with its
    /// settings on the card its group put it on, while it is one of a group's and its runner moves it; as it is saved otherwise.
    pub fn placed_slot(&self, cell: &str, slot: &Value) -> Value {
        self.app.admin.read(|doc| GroupRules::of(self.app, doc).placed_slot(cell, slot))
    }
}
