//! Which kept cell a build is, by the rule of one assembly (issue #110, #724): the cell a question or a save names instead of a second
//! copy, and the copies the board marks. Apart from the bookkeeping of the slots, as the one place where the rule meets them.

use super::*;
use crate::domain::assembly::Assembly;

impl ServerCells<'_> {
    /// The cell of `host_id` whose saved build is the assembly of `config` with `values` on engine ID `engine_id` (issue #110: a machine
    /// keeps no second copy of one), by its id; `None` when the machine keeps none. A build is kept on an engine ID, and the same build on
    /// another ID is another assembly (#724): the ID asked — none asked, the one a save keeps the build on — against each kept build's
    /// (`EngineIds::kept_on`). A build asked with its values is one with a kept build's values too (`AssemblyFields::with_values`, #651
    /// step 5), the value of the holder of a role of the place where it lies (`placed_by`); one asked by its fields alone is read by the
    /// fields of each, as a save that sends no values decides the build by them (`BuildSave`). Values asked of a caravan whose aliases do
    /// not read are refused with the reason, as their save is (`BuildSave::kept_values`).
    pub fn same_assembly(
        &self,
        host_id: &str,
        config: &BuildFields,
        values: Option<&Value>,
        engine_id: Option<&Value>,
    ) -> Result<Option<String>, AppError> {
        let fields = AssemblyFields::read(&self.app.runners)?;
        let values = values.filter(|values| !values.is_null());
        let fields = match values {
            Some(_) => fields.placed_by(&self.app.admin.read(|doc| AliasRoles::of(doc, &self.app.runners))?),
            None => fields,
        };
        let needs_values = values.is_some() && self.app.runners.for_config(config).starts_from_commands();
        let host = HostIds::canonical(host_id);
        let slots = self.app.admin.change(|doc| Topology::of(doc).slots().clone());
        let registry = &self.app.runners;
        self.app.admin.read(|doc| {
            let on = EngineIds::kept_on(doc, registry, engine_id, config)?;
            let wanted = fields.assembly(&AssemblyFields::with_values(config, values)).on(on.as_deref());
            for (id, slot) in &slots {
                let mine = HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == host;
                let valued = !needs_values || matches!(BuildValues::stored(slot), Ok(Some(_)));
                let Some(saved) =
                    slot.get("config").filter(|config| mine && valued && config.is_object()).map(BuildFields::of_value)
                else {
                    continue;
                };
                let kept = values.and_then(|_| slot.get(BuildValues::KEY));
                let on = EngineIds::kept_on(doc, registry, slot.get("engineId"), &saved)?;
                if fields.assembly(&AssemblyFields::with_values(&saved, kept)).on(on.as_deref()).same_as(&wanted) {
                    return Ok(Some(id.clone()));
                }
            }
            Ok(None)
        })
    }

    /// Every kept cell that repeats the assembly of another cell of its machine, by its id, with that other cell's id
    /// (`Assembly::repeats`, the rule `same_assembly` asks, on the engine ID each build is kept on). The board's answer carries it, so the
    /// page marks such a copy by the controller's word (issue #122). A slot with no config — one only reserved — keeps no assembly to
    /// repeat. The marks read the holders of the roles of the place (`placed_by`); aliases that do not read give none, and two builds
    /// apart only by where their values lay them go unmarked until they read: a mark missed, where a refusal would take the whole board
    /// away. So does a build whose engine ID is not read (`EngineIds::kept_on` of one that names none, over engine IDs that do not read).
    pub fn repeated_assemblies(&self) -> Result<BTreeMap<String, String>, AppError> {
        // absent-ok: aliases that do not read hold no role of the place — a mark missed, not the board refused (above)
        let roles = self.app.admin.read(|doc| AliasRoles::of(doc, &self.app.runners)).unwrap_or_default();
        let fields = AssemblyFields::read(&self.app.runners)?.placed_by(&roles);
        let slots = self.app.admin.change(|doc| Topology::of(doc).slots().clone());
        let kept: Vec<(String, String, Assembly)> = self.app.admin.read(|doc| {
            slots
                .iter()
                .filter_map(|(id, slot)| {
                    slot.get("config").and_then(Value::as_object)?;
                    let config = AssemblyFields::of_slot(slot);
                    // absent-ok: a build whose engine ID does not read is left out — a mark missed, not the board refused (above)
                    let on = EngineIds::kept_on(doc, &self.app.runners, slot.get("engineId"), &config).ok()?;
                    let host = HostIds::canonical(&Coerce::stripped(slot.get("hostId")));
                    Some((id.clone(), host, fields.assembly(&config).on(on.as_deref())))
                })
                .collect()
        });
        Ok(Assembly::repeats(&kept))
    }
}
