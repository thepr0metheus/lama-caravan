//! Server slot and cell bookkeeping. A slot is what the board keeps of a cell, whether it runs or not: under the cell's own id
//! (`rules::CellId`), with its machine as a field and no port — the scout leases one when the cell starts and takes it back when the
//! cell stops (Papyrus `caravan-scout-port-lease`, step 2). So nothing here picks, checks or swaps a port.

use super::cell_outputs::CellOutputs;
use super::launch_lines::LaunchLines;
use super::on_demand::OnDemandGroups;
use crate::app::App;
use crate::config::args::LlamaFields;
use crate::config::builder::CellCommand;
use crate::domain::aliases::{AliasRoles, BuildValues};
use crate::domain::assembly::AssemblyFields;
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::RunnerRegistry;
use crate::paths::HostIds;
use crate::store::topology::Topology;
use net::Randomness;
use plumbing::log::Log;
use rules::{AppError, CellId, Coerce};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod fixtures;
mod history;
mod kept;
pub use kept::KeptCells;

mod runs;
pub use runs::AssemblyRuns;

mod measure;
pub use measure::{RunMeasure, peak::PeakKeep};

mod save;
use save::BuildBefore;
pub use save::BuildSave;
pub(crate) use save::HeldValues;

mod marks;

/// The slots of this controller.
pub struct ServerCells<'app> {
    app: &'app App,
}

impl<'app> ServerCells<'app> {
    const RUNS_NO_CELLS: &'static str =
        "the controller runs no cells — its machine's cells run through its scout, on that machine's node";
    /// How many times a new id is drawn before the draw is given up: four random bytes meet a taken name about never.
    const DRAWS: usize = 8;

    /// The slots of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The cell a scout's report names: its `id`, or — from a scout of before the cells had names — its port, as that cell's name.
    /// `None` for a report that names neither.
    pub fn node_cell(node: &Value) -> Option<String> {
        node.get("id").and_then(CellId::read).or_else(|| node.get("port").and_then(CellId::read))
    }

    /// The id a cell in a request names: `cellId`; a request that names none names no cell, and the caller refuses it.
    pub fn asked_id(body: &Value) -> Result<String, AppError> {
        body.get("cellId").and_then(CellId::read).ok_or_else(|| AppError::new("cellId is required"))
    }

    /// A new cell's id: four bytes of the system's randomness, drawn again for a name already taken. A system that gives no
    /// randomness makes no cell: nothing here guesses its way around it.
    pub fn fresh_id(&self) -> Result<String, AppError> {
        for _ in 0..Self::DRAWS {
            let drawn = Randomness::bytes(4).and_then(|bytes| CellId::fresh(&bytes));
            let Some(id) = drawn else {
                return Err(AppError::with_status("the system gave no randomness for a new cell's id", 500));
            };
            if !self.app.admin.change(|doc| {
                let mut topology = Topology::of(doc);
                topology.has_slot(&id) || topology.deleted(&id)
            }) {
                return Ok(id);
            }
        }
        Err(AppError::with_status("no free id for a new cell", 500))
    }

    /// The ports the fleet's cells hold now, as the machines' reports say them: a cell holds one only while it runs or starts.
    pub fn held_ports(&self) -> BTreeSet<i64> {
        let hosts = self.app.admin.change(|doc| Topology::of(doc).hosts().clone());
        hosts
            .values()
            .flat_map(|host| host.get("llamaNodes").and_then(Value::as_array).into_iter().flatten())
            .filter_map(|node| node.get("port").and_then(Value::as_i64).filter(|port| *port > 0))
            .collect()
    }

    /// The machine of cell `id`: the one its slot names, else the one whose report names it — a cell this controller does not keep is
    /// a row of the board all the same, and its log is read as any other's. "" for a cell neither names.
    pub fn host_of(&self, id: &str) -> String {
        let kept = self.app.admin.change(|doc| Coerce::stripped(Topology::of(doc).slot(id).get("hostId")));
        if !kept.is_empty() {
            return kept;
        }
        let hosts = self.app.admin.change(|doc| Topology::of(doc).hosts().clone());
        let names = |host: &Value| {
            let nodes = host.get("llamaNodes").and_then(Value::as_array).into_iter().flatten();
            nodes.filter_map(Self::node_cell).any(|cell| cell == id)
        };
        // absent-ok: "" is how this says that no machine names the cell.
        hosts.iter().find(|(_, host)| names(host)).map(|(host_id, _)| host_id.clone()).unwrap_or_default()
    }

    /// Refuses a cell of the controller's own host id, saying why: not a slot nobody would ever start.
    pub fn refuse_controller_host(host_id: &str) -> Result<(), AppError> {
        if HostIds::is_controller(host_id) { Err(AppError::new(Self::RUNS_NO_CELLS)) } else { Ok(()) }
    }

    /// Record or refresh cell `id`'s slot on `host_id` with what save `save` sends (`BuildSave`): its fields, its values by alias ID,
    /// its model, its name and its engine ID.
    pub fn save_build(&self, host_id: &str, id: &str, save: &BuildSave<'_>) -> Result<Value, AppError> {
        // Whether the values the build keeps say the line of its fields, read before the document is held: the check of lines reads it.
        let held = HeldValues::read(self.app, id, save)?;
        self.save_held(host_id, id, save, held.as_ref())
    }

    /// The write of save `save` of cell `id`, under the document's lock, with what the save read of the build before it held the
    /// document (`held`, `HeldValues::read`): what the save decides it decides on the document as the lock holds it, and what it read
    /// before is checked against it there. Apart from `save_build` so a test changes the document between the reading and the write.
    pub(crate) fn save_held(
        &self,
        host_id: &str,
        id: &str,
        save: &BuildSave<'_>,
        held: Option<&HeldValues>,
    ) -> Result<Value, AppError> {
        Self::refuse_controller_host(host_id)?;
        // Hold the switch out of an edit. A start already holds membership and only records its result.
        let edit = save.config.filter(|_| save.kept && save.started.is_none());
        let _membership = edit.map(|_| self.app.on_demand.membership());
        self.app.admin.saving(|doc| {
            let slot = self.saved_slot(doc, host_id, id, save, held)?;
            if edit.is_some()
                && let Some(fields) = BuildFields::of_object(slot.get("config"))
            {
                OnDemandGroups::of(self.app).keeps(doc, id, &fields)?;
            }
            if !slot.is_null() {
                Topology::of(doc).put_slot(id, slot.clone());
            }
            Ok(slot)
        })
    }

    /// Prepare a slot under the document lock. Adoption adds its marks before publishing the slot.
    fn saved_slot(
        &self,
        doc: &mut crate::store::base::Document,
        host_id: &str,
        id: &str,
        save: &BuildSave<'_>,
        held: Option<&HeldValues>,
    ) -> Result<Value, AppError> {
        let now = self.app.now_whole();
        let BuildSave { config, model, label, engine_id, .. } = *save;
        let free_form = config
            .filter(|config| config.is_object())
            .map(BuildFields::of_value)
            .is_some_and(|config| CellCommand::of(self.app).is_command_cell(&config));

        let existing = Topology::of(doc).find_slot(id).cloned();
        if let Some(stands) = save.finds(host_id, id, existing.as_ref())? {
            return Ok(stands);
        }
        if save.started.is_none() {
            save.require_values(doc, &self.app.runners, existing.as_ref())?;
        }
        let resolved =
            EngineIds::resolve_for_slot(doc, &self.app.runners, existing.as_ref(), config.and_then(Value::as_object), engine_id)?;
        let mut slot = existing.filter(|slot| Coerce::truthy(Some(slot))).unwrap_or_else(|| {
            let mut made = json!({"createdAt": now});
            AssemblyRuns::made(&mut made, now);
            made
        });
        let before = BuildBefore::of(&slot);
        Coerce::put(&mut slot, "id", json!(id));
        Coerce::put(&mut slot, "hostId", json!(HostIds::canonical(host_id)));
        Coerce::take(&mut slot, "port");
        Coerce::put(&mut slot, "updatedAt", json!(now));
        if let Some(row) = &resolved {
            Coerce::put(&mut slot, "engineId", json!(row.number));
        }
        if let Some(model) = model.filter(|model| !model.is_null()) {
            Coerce::put(&mut slot, "model", json!(Coerce::str_of(Some(model)).chars().take(300).collect::<String>()));
        }
        if let Some(label) = label.filter(|label| !label.is_null()) {
            Coerce::put(&mut slot, "label", json!(Coerce::str_of(Some(label)).chars().take(120).collect::<String>()));
        }
        if let Some(config) = config.filter(|config| config.is_object()).map(BuildFields::of_value) {
            // Settings saved are the cell's record now: the reason its record waited with goes (`KeptCells::REFUSED`).
            Coerce::take(&mut slot, KeptCells::REFUSED);
            if free_form {
                Self::remember_old_command(&mut slot, &config, now);
            }
            let engine = resolved.as_ref().and_then(|row| row.engine.as_deref());
            let kept = Self::kept_config(&self.app.runners, &config, engine);
            Coerce::put(&mut slot, "config", Value::Object(kept.into_map()));
        }
        // The values sent go in with the fields, in one change: a save whose values are refused writes nothing of the build.
        save.decide(doc, &self.app.runners, &mut slot, &before, held)?;
        Ok(slot)
    }

    /// A person's note on a cell.
    pub fn set_note(&self, id: &str, note: Option<&Value>) -> Result<Value, AppError> {
        let note: String = Coerce::stripped(note).chars().take(280).collect();
        let note = Coerce::strip(&note).to_string();
        let now = self.app.now_whole();
        let done = self.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let Some(slot) = topology.find_slot(id) else {
                return false;
            };
            if note.is_empty() {
                Coerce::take(slot, "note");
            } else {
                Coerce::put(slot, "note", json!(note));
            }
            Coerce::put(slot, "updatedAt", json!(now));
            true
        });
        if !done {
            return Err(AppError::with_status(format!("no cell {id}"), 404));
        }
        Ok(json!({"cellId": id, "note": note}))
    }

    /// The cell of `host_id` whose saved build is the assembly of `config` with `values` (issue #110: a machine keeps no second copy of
    /// one), by its id; `None` when the machine keeps none. A build asked with its values is one with a kept build's values too
    /// (`AssemblyFields::with_values`, #651 step 5), the value of the holder of a role of the place where it lies (`placed_by`); one
    /// asked by its fields alone is read by the fields of each, as a save that sends no values decides the build by them (`BuildSave`).
    /// Values asked of a caravan whose aliases do not read are refused with the reason, as their save is (`BuildSave::kept_values`).
    pub fn same_assembly(&self, host_id: &str, config: &BuildFields, values: Option<&Value>) -> Result<Option<String>, AppError> {
        self.same_assembly_on(host_id, config, values, None)
    }

    /// A draft can reuse a measurement and exclude a neighbour only on the ID its commands were resolved for.
    pub(crate) fn same_assembly_on(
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
        let wanted = fields.assembly(&AssemblyFields::with_values(config, values));
        let host = HostIds::canonical(host_id);
        let slots = self.app.admin.change(|doc| Topology::of(doc).slots().clone());
        let mine = |slot: &Value| HostIds::canonical(&Coerce::stripped(slot.get("hostId"))) == host;
        let same = |slot: &Value| {
            if engine_id.is_some_and(|id| slot.get("engineId") != Some(id))
                || (needs_values && !matches!(BuildValues::stored(slot), Ok(Some(_))))
            {
                return false;
            }
            let kept = values.and_then(|_| slot.get(BuildValues::KEY));
            let saved = slot.get("config").filter(|config| config.is_object()).map(BuildFields::of_value);
            saved.is_some_and(|saved| fields.assembly(&AssemblyFields::with_values(&saved, kept)).same_as(&wanted))
        };
        Ok(slots.iter().find(|(_, slot)| mine(slot) && same(slot)).map(|(id, _)| id.clone()))
    }

    /// Every kept cell that repeats the assembly of another cell of its machine, by its id, with that other cell's id
    /// (`AssemblyFields::repeats`, the rule `same_assembly` asks). The board's answer carries it, so the page marks such a copy by the
    /// controller's word (issue #122). A slot with no config — one only reserved — keeps no assembly to repeat. The marks read the holders
    /// of the roles of the place (`placed_by`); aliases that do not read give none, and two builds apart only by where their values lay
    /// them go unmarked until they read: a mark missed, where a refusal would take the whole board away.
    pub fn repeated_assemblies(&self) -> Result<BTreeMap<String, String>, AppError> {
        // absent-ok: aliases that do not read hold no role of the place — a mark missed, not the board refused (above)
        let roles = self.app.admin.read(|doc| AliasRoles::of(doc, &self.app.runners)).unwrap_or_default();
        let fields = AssemblyFields::read(&self.app.runners)?.placed_by(&roles);
        let slots = self.app.admin.change(|doc| Topology::of(doc).slots().clone());
        let kept: Vec<(String, String, BuildFields)> = slots
            .iter()
            .filter_map(|(id, slot)| {
                slot.get("config").and_then(Value::as_object)?;
                Some((id.clone(), HostIds::canonical(&Coerce::stripped(slot.get("hostId"))), AssemblyFields::of_slot(slot)))
            })
            .collect();
        Ok(fields.repeats(&kept))
    }

    /// A new cell reserved on a machine: a slot of its own id, with no port and, for an engine's cell, the engine's config.
    pub fn reserve(&self, body: &Value) -> Result<Value, AppError> {
        let host_id = Coerce::stripped(body.get("hostId"));
        if host_id.is_empty() {
            return Err(AppError::new("hostId is required"));
        }
        Self::refuse_controller_host(&host_id)?;
        let host = self.app.admin.change(|doc| Topology::of(doc).hosts().get(&HostIds::canonical(&host_id)).cloned());
        let config = super::engine_cells::EngineCellPlan::from_body(self.app, host.as_ref(), body)
            .map(|plan| plan.config())
            .transpose()?;
        let id = self.fresh_id()?;
        let save = BuildSave {
            config: config.as_ref(),
            values: body.get("values"),
            label: body.get("label"),
            engine_id: body.get("engineId"),
            ..BuildSave::default()
        };
        self.save_build(&host_id, &id, &save)?;
        let slot = self.marked(&id, &Map::new())?;
        Ok(json!({"ok": true, "cell": slot}))
    }

    /// Every cell configured on machine `from` goes to machine `to`, under the ids it has.
    pub fn move_host_cells(&self, body: &Value) -> Result<Value, AppError> {
        let source = HostIds::canonical(&Coerce::stripped(body.get("from")));
        let target = HostIds::canonical(&Coerce::stripped(body.get("to")));
        if source.is_empty() || target.is_empty() {
            return Err(AppError::new("both machines are required: from and to"));
        }
        if source == target {
            return Err(AppError::new("from and to are the same machine"));
        }
        Self::refuse_controller_host(&source)?;
        Self::refuse_controller_host(&target)?;
        let now = self.app.now_whole();
        // What the shelf of the machine these groups leave was told to hold: a word given to a disk the assemblies no longer live on would
        // keep their files there forever (issue #303). Asked before the move, while the document still says whose machine is whose.
        let _membership = self.app.on_demand.membership();
        let leaving = OnDemandGroups::of(self.app).assemblies_of_machine(&source);
        let moved = self.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            // A record that waits is its machine's (the review's finding 3 on !1149): no cell of the machine moves while one waits.
            if let Some(refused) = KeptCells::unmovable(topology.slots(), &source) {
                return Err(refused);
            }
            let mut moved = Vec::new();
            for (id, slot) in topology.slots().iter_mut() {
                if slot.get("hostId").and_then(Value::as_str) != Some(source.as_str()) {
                    continue;
                }
                Coerce::put(slot, "hostId", json!(target));
                Coerce::put(slot, "updatedAt", json!(now));
                moved.push(id.clone());
            }
            // An on-demand group lives where its assemblies are (issue #301): it goes with them.
            if !moved.is_empty() {
                OnDemandGroups::follow_move(doc, &source, &target);
            }
            Ok(moved)
        })?;
        if moved.is_empty() {
            return Err(AppError::with_status(format!("no cells are configured on {source}"), 404));
        }
        // The machine they came from keeps their files and no word about them: every copy becomes an ordinary copy of that shelf, which a
        // trim that needs the place may take (issue #303).
        for cell in &leaving {
            drop(OnDemandGroups::of(self.app).release_copies(&source, cell));
        }
        Ok(json!({"ok": true, "from": source, "to": target, "cells": moved}))
    }

    /// A cell's slot forgotten, with the cable of its model when it was that model's only copy, and its place in an on-demand group
    /// (issue #301); whether there was one.
    pub fn delete_slot(&self, id: &str) -> bool {
        let _membership = self.app.on_demand.membership();
        let (removed, left) = self.app.admin.saving(|doc| {
            let removed = Topology::of(doc).drop_slot(id);
            let left = if removed.is_some() { OnDemandGroups::let_go(doc, id) } else { Vec::new() };
            if !left.is_empty() {
                Log::line(&format!("[cells] {id} deleted: it left the on-demand groups {left:?}"));
            }
            (removed, left)
        });
        let Some(slot) = removed else {
            return false;
        };
        let host_id = Coerce::stripped(slot.get("hostId"));
        if !left.is_empty() {
            // The shelf of the machine it lived on is told to stop holding what a group held of this assembly: the files stay where they
            // lie and are ordinary copies of the shelf from now on, as they are for an assembly taken out of a group (issue #303).
            drop(OnDemandGroups::of(self.app).release_copies(&host_id, id));
        }
        let followed = CellOutputs::of(self.app).dropped(id, Some(&host_id));
        if let Some(pools) = followed.get("pools").and_then(Value::as_array).filter(|pools| !pools.is_empty()) {
            Log::line(&format!("[cells] {id} deleted: the rows of its model's only copy left the pools {pools:?}"));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_kept_under_its_id_with_no_port() {
        let folder = crate::tests::TestFolder::new("slot-by-id");
        let app = crate::tests::TestApp::over(&folder.path, &[]);
        let cells = ServerCells::of(&app);
        let id = cells.fresh_id().unwrap();
        assert!(CellId::is_name(&id) && id.len() == 9, "c and eight hex digits: {id}");
        let slot = cells.fixture_slot("box", &id, Some(&json!({"MODEL_FILE": "m.gguf", "PORT": "22020"})), None, None).unwrap();
        assert_eq!(slot["id"], json!(id));
        assert_eq!(slot["hostId"], "box");
        assert_eq!(slot.get("port"), None, "negative: a slot holds no port");
        assert_eq!(slot["config"], json!({"MODEL_FILE": "m.gguf"}), "negative: nor does its config");
        cells.set_note(&id, Some(&json!("for the coder"))).unwrap();
        assert_eq!(app.admin.change(|doc| Topology::of(doc).slot(&id))["note"], "for the coder");
        assert_eq!(cells.host_of(&id), "box");
        app.admin.saving(|doc| {
            Topology::of(doc)
                .hosts()
                .insert("far".to_string(), json!({"llamaNodes": [{"id": "c3f9a02b1", "port": 22007}, {"port": 22008}]}));
        });
        assert_eq!(cells.host_of("c3f9a02b1"), "far", "a cell the controller does not keep: the machine whose report names it");
        assert_eq!(cells.host_of("c22008"), "far", "and a scout of before names it by its port");
        assert_eq!(cells.host_of("c0badcafe"), "", "negative: a cell nobody names has no machine");
        assert!(cells.delete_slot(&id));
        assert!(!cells.delete_slot(&id), "negative: a cell deleted is not there to delete again");
        assert_eq!(cells.set_note(&id, Some(&json!("x"))).unwrap_err().status, 404);
    }

    #[test]
    fn a_report_names_its_cell_by_id_or_by_the_port_of_before() {
        assert_eq!(ServerCells::node_cell(&json!({"id": "c3f9a02b1", "port": 22001})), Some("c3f9a02b1".to_string()));
        assert_eq!(ServerCells::node_cell(&json!({"port": 22001})), Some("c22001".to_string()), "a scout of before names a port");
        assert_eq!(ServerCells::node_cell(&json!({"port": null})), None, "negative: a report that names neither names no cell");
        assert_eq!(ServerCells::asked_id(&json!({"cellId": "c22001"})).unwrap(), "c22001");
        assert!(ServerCells::asked_id(&json!({"port": 22001})).is_err(), "negative: a request by port names no cell");
    }

    #[test]
    fn an_old_command_goes_to_the_history() {
        let mut slot =
            json!({"config": {"COMMAND": "old", "ENV": "A=1"}, "commandHistory": [{"command": "old"}, {"command": "older"}, 5]});
        let config = json!({"COMMAND": "new"});
        ServerCells::remember_old_command(&mut slot, &BuildFields::of_value(&config), 9);
        assert_eq!(slot["commandHistory"][0]["command"], "old");
        assert_eq!(slot["commandHistory"][0]["env"], "A=1");
        assert_eq!(slot["commandHistory"][1], json!({"command": "older"}));
        assert_eq!(slot["commandHistory"].as_array().unwrap().len(), 2);
    }
}
