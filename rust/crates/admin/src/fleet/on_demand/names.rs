//! What an assembly answers to at its machine's entry, and who else answers to it: a client tells the assemblies of a group apart by their names
//! alone, and a machine's entry takes two of one name for copies of one model.

use super::admission::GroupRules;
use crate::domain::on_demand::OnDemandGroup;
use crate::fleet::machine_cells::SlotModel;
use crate::paths::HostIds;
use rules::{Coerce, ModelName};
use serde_json::Value;

impl GroupRules<'_, '_> {
    /// The name `cell` of `slot` answers to and another assembly of `group` that answers to it too, where one does.
    pub(super) fn twin(&self, group: &OnDemandGroup, cell: &str, slot: &Value) -> Option<(String, String)> {
        let name = self.name(cell, slot);
        let others = group.cells.iter().filter(|other| *other != cell);
        let twin = others.into_iter().find(|other| self.kept.slot(other).is_some_and(|slot| self.name(other, slot) == name))?;
        Some((name, twin.clone()))
    }

    /// Another assembly of the group's machine, in no group of it, that answers to the name `cell` of `slot` answers to (issue #302):
    /// the machine's entry takes two of one name for two copies of one model, one output, and the group would hold the requests and
    /// stop the card of an assembly that is not its own.
    pub(super) fn machine_twin(&self, group: &OnDemandGroup, cell: &str, slot: &Value) -> Option<(String, String)> {
        let name = self.name(cell, slot);
        let slots = self.kept.section("serverSlots").into_iter().flatten();
        let mine = |other: &Value| HostIds::canonical(&Coerce::stripped(other.get("hostId"))) == group.host;
        let twin = slots
            .filter(|(other, kept)| *other != cell && !group.cells.contains(other) && mine(kept))
            .find(|(other, kept)| self.name(other, kept) == name)?;
        Some((name, twin.0.clone()))
    }

    /// What the assembly answers to at its machine's entry: the scout's own rule (`rules::ModelName`), over what the controller tells it
    /// of the cell (`MachineCells`).
    pub(super) fn name(&self, cell: &str, slot: &Value) -> String {
        ModelName::of(slot.get("config"), &SlotModel::path(self.app, slot), cell)
    }
}
