//! Whether each assembly of a group's machine outside the group may join it, said before any transfer (issue #454, the mock-ups of #453
//! the owner took on 2026-12-02): while an assembly is dragged over a group, the page knows whether dropping it there takes it in, and
//! why not, with no request in flight. The verdict is the add's own rule (`GroupRules::admit`) read over the list's reading of the
//! document, never a second copy of it: what the list says, the add answers — but for the machine's shelf, which only the add asks
//! (issue #303), and a change of the fleet between the two readings.

use super::admission::GroupRules;
use super::placement::CardRoom;
use crate::common::verdict::Verdict;
use crate::domain::assembly::AssemblyFields;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::server_cells::RunMeasure;
use serde_json::{Map, Value, json};

impl GroupRules<'_, '_> {
    /// Each assembly of `group`'s machine outside the group — in no group, or in another —, in the order the document keeps them:
    /// `{cellId, may, error, key, params, cardFit}`. `may` whether POST /api/on-demand/group/add would take it now; where it would not,
    /// its refusal as the add answers it — the words, and the key a page says them by with its params, null where the words have none —;
    /// all three null where it would. `cardFit` the cards of the group that take it and why the others do not, as its row says them once
    /// it is in (issue #356): a stopped one joins whatever its size, and goes nowhere where none takes it.
    pub(super) fn admits(&self, group: &OnDemandGroup, fields: &AssemblyFields) -> Vec<Value> {
        // absent-ok: a machine of no record, or of no card, names none; `admit` says that refusal itself, for every assembly of it alike.
        let machine = self.kept.machine(&group.host).unwrap_or_default();
        let record = self.kept.section("hosts").and_then(|hosts| hosts.get(&group.host));
        let rooms = record.map_or_else(Vec::new, CardRoom::of_record);
        let slots = self.kept.section("serverSlots").into_iter().flatten();
        let outside = slots.filter(|(cell, _)| !group.cells.contains(cell) && self.kept.standing(group, cell).is_ok());
        outside
            .map(|(cell, slot)| {
                let fit = self.mover(cell, slot, &machine, &RunMeasure::of(fields, slot)).fit(&rooms, group.cards()).json();
                // The verdict's own shape (`Verdict`), which a part of a model dragged over a lane says too (issue #504).
                let mut row = Map::new();
                row.insert("cellId".to_string(), json!(cell));
                row.extend(Verdict::of(&self.admit(group, cell)));
                row.insert("cardFit".to_string(), fit);
                Value::Object(row)
            })
            .collect()
    }
}
