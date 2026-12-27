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
mod same;
pub use runs::AssemblyRuns;

mod run_engine;
pub(crate) use run_engine::RunEngine;

mod opened;
pub(crate) use opened::OpenedBuild;

mod variant_run;
pub(crate) use variant_run::VariantRun;

mod measure;
pub use measure::{RunMeasure, peak::PeakKeep};

mod build_read;
pub(crate) use build_read::BuildRead;

mod save;
use save::BuildBefore;
pub use save::BuildSave;
pub(crate) use save::HeldValues;

mod record_model;
pub use record_model::RecordModel;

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

    /// The refusal of a request for a build this controller keeps no more: a page showed it still, and it was deleted from another one (#787).
    pub(crate) fn gone(id: &str) -> AppError {
        AppError::with_status(format!("no cell {id}"), 404).said("cellGone", [] as [(&str, &str); 0])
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
        if edit.is_some() {
            OnDemandGroups::of(self.app).read_pairs(edit);
        }
        let _membership = edit.map(|_| self.app.on_demand.membership());
        self.app.admin.saving(|doc| {
            let mut slot = self.saved_slot(doc, host_id, id, save, held)?;
            if let Some(marks) = save.marks {
                Self::lay_marks(&mut slot, marks);
            }
            OpenedBuild::hold(doc, &self.app.runners, id, Some(&slot), save.read)?;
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

    /// Prepare a slot under the document lock. Adoption adds its marks before publishing the slot, and a move of many builds writes them all at once.
    pub(crate) fn saved_slot(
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
        if let RecordModel::Said(said) = model {
            RecordModel::put(&mut slot, &Coerce::str_of(Some(said)));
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
            if matches!(model, RecordModel::OfSettings) {
                RecordModel::follow(&mut slot, &self.app.runners, &config, &kept);
            }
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
            return Err(Self::gone(id));
        }
        Ok(json!({"cellId": id, "note": note}))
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
        let membership = self.app.on_demand.membership();
        let (moved, leaving, outputs) = self.app.admin.saving(|doc| {
            let outputs = CellOutputs::in_doc(self.app, doc);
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
            if let Some(host) = topology.hosts().get_mut(&source) {
                CellOutputs::forget(host, |id| moved.iter().any(|cell| cell == id));
            }
            // An on-demand group lives where its assemblies are (issue #301): it goes with them.
            let leaving = if moved.is_empty() { Vec::new() } else { OnDemandGroups::follow_move(doc, &source, &target) };
            Ok((moved, leaving, outputs))
        })?;
        drop(membership);
        if moved.is_empty() {
            return Err(AppError::with_status(format!("no cells are configured on {source}"), 404));
        }
        outputs.moved(&moved, &target);
        // The machine they came from keeps their files and no word about them: every copy becomes an ordinary copy of that shelf, which a
        // trim that needs the place may take (issue #303).
        drop(OnDemandGroups::of(self.app).released(&source, &leaving));
        Ok(json!({"ok": true, "from": source, "to": target, "cells": moved}))
    }

    /// A cell's slot forgotten, with a date on its model when it was the only copy, and its place in an on-demand group
    /// (issue #301); whether there was one.
    pub fn delete_slot(&self, id: &str) -> bool {
        self.delete_answered(id, &crate::cloud::replacements::PoolChanges::default())
    }

    pub(super) fn delete_answered(&self, id: &str, answers: &crate::cloud::replacements::PoolChanges) -> bool {
        let membership = self.app.on_demand.membership();
        let (removed, left, outputs) = self.app.admin.saving(|doc| {
            let outputs = CellOutputs::in_doc(self.app, doc);
            let mut topology = Topology::of(doc);
            let removed = topology.drop_slot(id);
            if let Some(host) =
                removed.as_ref().and_then(|slot| slot.get("hostId")?.as_str()).and_then(|h| topology.hosts().get_mut(h))
            {
                CellOutputs::forget(host, |cell| cell == id);
            }
            let left = if removed.is_some() { OnDemandGroups::let_go(doc, id) } else { Vec::new() };
            (removed, left, outputs)
        });
        drop(membership);
        let Some(slot) = removed else {
            return false;
        };
        let host_id = Coerce::stripped(slot.get("hostId"));
        for group in &left {
            Log::line(&format!("[cells] {id} deleted: it left the on-demand group {}", group.id));
            // The shelf of the group's machine is told to stop holding what the group held of this assembly: the files stay where they
            // lie and are ordinary copies of the shelf from now on, as they are for an assembly taken out of a group (issue #303).
            drop(OnDemandGroups::of(self.app).released(&group.host, &[id.to_string()]));
        }
        let followed = outputs.answered(id, Some(&host_id), answers);
        if let Some(pools) = followed.get("pools").and_then(Value::as_array).filter(|pools| !pools.is_empty()) {
            Log::line(&format!("[cells] {id} deleted: the model's rows changed in pools {pools:?}"));
        }
        true
    }
}

#[cfg(not(feature = "half_one"))]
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
