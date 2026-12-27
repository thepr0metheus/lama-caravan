//! What a start of a cell starts from (issue #344): the one place every start of a cell takes its body, the board's and its machine's
//! own alike, and the one place the on-demand groups let a start through — and the rule of a start on a version of its package (#424).

use super::{CellAutostart, CellOps};
use crate::config::text::ConfigText;
use crate::domain::aliases::{AliasRoles, BuildRoles, BuildValues};
use crate::domain::build_fields::Field;
use crate::domain::engine_ids::{EngineIds, OwnLine};
use crate::domain::runner::OtherPasses;
use crate::fleet::adapter_assets::AdapterAssets;
use crate::fleet::machine_cells::SlotModel;
use crate::fleet::model_cache::MachineShelves;
use crate::fleet::on_demand::OnDemandGroups;
use crate::fleet::reports::FleetReads;
use crate::fleet::server_cells::{KeptCells, RunEngine, VariantRun};
use crate::fleet::start::ScoutStart;
use crate::models::model_list::ModelList;
use crate::models::model_tables::ModelTables;
use crate::paths::HostIds;
use crate::store::topology::Topology;
use plumbing::log::Log;
use rules::{AliasRole, AppError, Coerce};
use serde_json::{Value, json};
use std::path::Path;

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;

/// Why a cell does not start now.
pub enum NoStart {
    /// The on-demand groups refuse the start (issues #333, #344), or it would run on no version of its engine's package (#424): no path
    /// starts it — the request its machine kept for its boot neither, which may run what the machine ran before the package.
    Refused(AppError),
    /// Its settings make no start as they stand: its machine may go by the request it kept.
    Unmade(AppError),
}

impl From<NoStart> for AppError {
    fn from(why: NoStart) -> Self {
        match why {
            NoStart::Refused(error) | NoStart::Unmade(error) => error,
        }
    }
}

/// How the asking for a start of a cell ended.
pub(super) enum Launch {
    /// The machine's answer to the start.
    Asked(Value),
    /// A restart whose stop failed: the run is what it was, and nothing was started.
    StillRuns(Value),
}

impl CellOps<'_> {
    /// The machine of cell `id`, and its slot as a start reads it: on the card its on-demand group put it on.
    pub(crate) fn placed_by_id(&self, id: &str) -> Result<(String, Value), AppError> {
        let (_, host, saved) = self.slot_by_id(id.to_string())?;
        let slot = OnDemandGroups::of(self.app).placed_slot(id, &saved);
        Ok((host, slot))
    }

    /// The request a start of cell `id` would send now with its slot so, on its machine named and as the asker weighs it — after the stops of a plan —,
    /// or why there would be none: what `launch` makes, with nothing asked of the machine and nothing written down. A page asks it to know whether to
    /// offer the start, and whether to stop anybody for it (#753).
    pub(crate) fn would_start(&self, (host, machine): (&str, &Value), id: &str, slot: &Value) -> Result<Value, AppError> {
        let lets = || OnDemandGroups::of(self.app).would_refuse(id, slot).map_or(Ok(()), Err);
        self.request_seen(&ScoutStart::on(self.app, machine), host, id, slot, lets)
    }

    /// What keeps cell `id` from starting by `slot`, its own on the card it goes on, where this controller sees it without asking its machine (issue
    /// #787): an on-demand group takes no running model off its card for such a start. All that refuses the start itself refuses it here, but for the
    /// group, which asks, and for the free memory, which the group makes. What is not known refuses nothing: the machine says it.
    pub(crate) fn check_start(&self, id: &str, slot: &Value) -> Result<(), AppError> {
        let (cell, host, _) = self.slot_by_id(id.to_string())?;
        self.request_seen(&ScoutStart::of(self.app), &host, &cell, slot, || Ok(())).map(drop)
    }

    /// The request `start` makes of cell `id` with its slot so, `lets` for the word of the on-demand groups, or what refuses it on this side: all that
    /// refuses a start here, and a file of its model nobody has, which its machine would find out after everybody was stopped for it.
    fn request_seen(
        &self,
        start: &ScoutStart<'_>,
        host: &str,
        id: &str,
        slot: &Value,
        lets: impl FnOnce() -> Result<(), AppError>,
    ) -> Result<Value, AppError> {
        let payload = start.payload(&self.body_let_by(host, id, slot, lets)?)?;
        // The files the machine brings: of a command those it is told, of llama.cpp's own server its model.
        let model = payload.get("modelPath").map_or(&[][..], std::slice::from_ref);
        let files = payload.get("modelFiles").and_then(Value::as_array).map_or(model, Vec::as_slice);
        let (root, formats) = (self.app.models_dir(), self.app.runners.weight_formats());
        let (locations, shelves) = (ModelList::locations(self.app, true), MachineShelves::read(self.app));
        let gone = |file: &&str| {
            formats.walked(file) && Path::new(file).is_relative() && locations.lacks(file, &root) && shelves.lacks(host, file)
        };
        match files.iter().filter_map(Value::as_str).find(gone) {
            Some(file) => Err(Self::no_file(file)),
            None => Ok(payload),
        }
    }

    fn no_file(file: &str) -> AppError {
        AppError::with_status(format!("{file}: model file missing"), 409).said("engineRestartFile", [("file", file)])
    }

    /// Prepare the actual start before a move stops the running process.
    pub(crate) fn check_restart(&self, id: &str) -> Result<(), AppError> {
        let (host, slot) = self.placed_by_id(id)?;
        let body = self.start_body(&host, id, &slot)?;
        let payload = ScoutStart::of(self.app).payload(&body)?;
        let root = self.app.models_dir();
        let locations = ModelList::locations(self.app, true);
        for file in payload.get("modelFiles").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            if Path::new(file).is_relative()
                && !root.join(file).is_dir()
                && locations
                    .locate(file, &root.to_string_lossy())
                    .is_some_and(|at| at.place == crate::models::locator::Place::Missing)
            {
                return Err(Self::no_file(file));
            }
        }
        let record = self.app.admin.read(|doc| Topology::hosts_in(doc).and_then(|hosts| hosts.get(&host)).cloned());
        if let Some(short) = super::EngineCellFit::short(self.app, record.as_ref(), slot.get("config")) {
            return Err(
                AppError::with_status(short.to_string(), 409).said("engineRestartMemory", std::iter::empty::<(&str, &str)>())
            );
        }
        Ok(())
    }

    /// Asks the machine for the start `start_body` of its cell, with `other` passes than the build's own where a check asks for them (#778); with
    /// `again` its run is stopped first. Said to the on-demand groups before that stop: until the machine names the new run, its card is not free
    /// (#751).
    pub(super) fn launch(
        &self,
        (host_id, id): (&str, &str),
        (start_body, other): (&Value, Option<&OtherPasses>),
        (placed, saved): (&Value, &Value),
        again: bool,
    ) -> Result<Launch, AppError> {
        let start = ScoutStart::of(self.app);
        let machine = HostIds::canonical(host_id);
        let record = self.app.admin.read(|doc| Topology::hosts_and_aliases(doc).0.get(&machine).cloned());
        // absent-ok: a machine of no record named no run.
        let asked = self.app.on_demand.starts_by_hand(&machine, id, &record.unwrap_or_default());
        if again {
            let stopped = start.stop(&json!({"hostId": host_id, "cellId": id}))?;
            if !Coerce::truthy(stopped.get("ok")) {
                let words = stopped.get("error").filter(|said| Coerce::truthy(Some(*said))).unwrap_or(&stopped);
                let error = format!("the stop before the start failed: {}", Coerce::str_of(Some(words)));
                return Ok(Launch::StillRuns(json!({"ok": false, "error": error, "stop": stopped})));
            }
        }
        let sent = RunEngine::of_sent(self.app, saved);
        let started = match other {
            Some(other) => start.start_passes(start_body, other)?,
            None => start.start(start_body, placed)?,
        };
        if Coerce::truthy(started.get("ok")) {
            // A temporary check and the return to its resident both start from the saved build, before group placement.
            if let Some(port) = started.get("port") {
                RunEngine::accepted(self.app, (host_id, id), sent, port);
            }
            asked.taken(self.app.now());
            // Its next beat may be a minute away, and the card it goes on looks free until then.
            FleetReads::of(self.app).pull_after(&machine, "the start");
            if other.is_some() {
                self.keep_saved_line(host_id, id);
            }
        }
        Ok(Launch::Asked(started))
    }

    /// Whether a start of cell `id` can say `other` passes: what its machine would be asked is made, and not sent (#778).
    pub(crate) fn takes_passes(&self, id: &str, other: &OtherPasses) -> Result<(), AppError> {
        let (id, host_id, saved) = self.slot_by_id(id.to_string())?;
        let slot = OnDemandGroups::of(self.app).placed_slot(&id, &saved);
        let body = self.scout_start_body(&host_id, &id, &slot, false)?;
        ScoutStart::of(self.app).payload_of_passes(&body, other).map(drop)
    }

    /// The machine of a cell with autostart keeps the request it started that cell with last, for its boot: after a start with a check's passes it is
    /// given the saved one again.
    fn keep_saved_line(&self, host_id: &str, id: &str) {
        let autostart = CellAutostart::of(self.app);
        if !autostart.kept(host_id, id) {
            return;
        }
        let said = autostart.set(id, true);
        if !Coerce::truthy(said.get("ok")) {
            Log::line(&format!("[cells] {host_id}: {id} may start with a check's passes at its machine's boot: {said}"));
        }
    }

    /// What a machine hears before it starts a cell by itself: at its boot, or as its watchdog, which says that the cell `fell` (#755). A scout of
    /// before never says it, and no group is asked whether the cell may come back. While the settings are unread (`Store::unread`) nobody can say that
    /// there is no such cell: of one the memory lacks the answer is no word at all (`Unread::no_word`).
    pub fn start_asked(&self, host_id: &str, id: &str, fell: bool) -> Result<Value, AppError> {
        let here = || self.app.admin.read(|doc| Topology::slots_in(doc).is_some_and(|slots| slots.contains_key(id)));
        if let Some(unread) = self.app.admin.store().unread().filter(|_| !here()) {
            return Err(unread.no_word());
        }
        Ok(if fell { self.start_after_fall(host_id, id) } else { self.start_request(host_id, id) })
    }

    /// What a machine asks before it starts a cell by itself, its watchdog or its boot: the request of the cell's settings as they are saved now, for the settings are this controller's (the owner, 2026-11-02).
    /// `request` null: no such cell here. Not ok: the cell cannot be started as it stands, and the machine goes by what it has — unless
    /// the answer says `refused`: the on-demand groups refuse its start (issue #344), or no version of its package is in use there (#424),
    /// and the machine starts nothing, its kept request neither, and says the words in its journal.
    pub fn start_request(&self, host_id: &str, id: &str) -> Value {
        let (slot, deleted) = self.app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            (topology.find_slot(id).cloned(), topology.deleted(id))
        });
        let Some(slot) = slot else {
            return if deleted { rules::AutostartRecovery::forget() } else { json!({"ok": true, "request": null}) };
        };
        let owner = HostIds::canonical(&Coerce::text(slot.get("hostId")));
        let host = HostIds::canonical(host_id);
        if host.is_empty() || owner.is_empty() {
            return json!({"ok": false, "refused": true, "error": "The cell's machine is unknown."});
        }
        if owner != host {
            return rules::AutostartRecovery::forget();
        }
        // Whatever its last run was, the one the machine makes now goes by the saved line (#778).
        VariantRun::over(self.app, id);
        let told = RunEngine::of_sent(self.app, &slot);
        // A watchdog's start and a boot's go on the card the group put the assembly on, as the switch's own (issue #317).
        let slot = OnDemandGroups::of(self.app).placed_slot(id, &slot);
        let made = self.start_body(host_id, id, &slot);
        match made.and_then(|body| ScoutStart::of(self.app).payload(&body).map_err(NoStart::Unmade)) {
            Ok(request) => {
                RunEngine::told(self.app, (&host, id), told);
                json!({"ok": true, "request": request})
            }
            Err(NoStart::Refused(error)) => Self::refused(&error),
            Err(NoStart::Unmade(error)) => json!({"ok": false, "error": error.message}),
        }
    }

    /// The same for a cell that fell: its on-demand group lets it back only where a request would put it
    /// now (`OnDemandGroups::lets_back`). From the answer on it is on its way. A run with a check's passes stays down (#778): the check hears that it
    /// fell, and may be over by the time the machine asks.
    pub fn start_after_fall(&self, host_id: &str, id: &str) -> Value {
        let kept = self.app.admin.read(|doc| Topology::slots_in(doc)?.get(id).and_then(VariantRun::kept));
        if kept.is_some() {
            return Self::refused(&AppError::with_status(
                format!("the run of {id} that fell was a check's: nobody brings it back"),
                409,
            ));
        }
        let back = match OnDemandGroups::of(self.app).lets_back(&HostIds::canonical(host_id), id) {
            Ok(back) => back,
            Err(error) => return Self::refused(&error),
        };
        let said = self.start_request(host_id, id);
        // Not ok and not refused: the machine goes by the request it kept, and that is a start too.
        if let Some(back) = back.filter(|_| said.get("refused").is_none()) {
            back.taken(self.app.now());
        }
        said
    }

    /// A start refused, as its machine reads it: the words, and the key the board says them by with its params, where there is one.
    fn refused(error: &AppError) -> Value {
        let mut said = json!({"ok": false, "refused": true});
        Coerce::extend(&mut said, &error.answer());
        said
    }

    /// What a start of cell `id` of `host_id` starts from now, its slot as the start reads it (issue #344): none of a cell whose record
    /// waits with the reason it was not taken (`KeptCells::refusal`); the start let through by the on-demand groups
    /// (`OnDemandGroups::lets_start`) and by the version of its package in use on the machine (`ScoutStart::cell_on_a_version`,
    /// #424) — both before its settings are read, so that a cell its settings cannot start is still refused, and its machine starts nothing
    /// of before in its place —, then the body its settings make (`scout_start_body`). Every start of a cell
    /// takes its body here — the board's button and the switch (`action`), and the start its machine asks for before its
    /// watchdog's restart and at its boot (`start_request`) —, so no path of a start passes by the cards of a group switched on: a
    /// new path that builds its body anywhere else is the bug of #344 again. An autostart turned on starts nothing, and is no start.
    pub(super) fn start_body(&self, host_id: &str, id: &str, slot: &Value) -> Result<Value, NoStart> {
        self.body_let_by(host_id, id, slot, || OnDemandGroups::of(self.app).lets_start(id, slot))
    }

    /// The same, with `lets` for the word of the on-demand groups.
    fn body_let_by(
        &self,
        host_id: &str,
        id: &str,
        slot: &Value,
        lets: impl FnOnce() -> Result<(), AppError>,
    ) -> Result<Value, NoStart> {
        // A cell whose record its scout keeps waits with the reason it was not taken (the reader's B on !1149): no guess starts it, and
        // its machine keeps the request it has.
        if let Some(waits) = KeptCells::refusal(slot) {
            return Err(NoStart::Refused(waits));
        }
        lets().map_err(NoStart::Refused)?;
        ScoutStart::of(self.app).check_kept_start(host_id, slot).map_err(NoStart::Refused)?;
        self.scout_start_body(host_id, id, slot, true).map_err(|error| {
            if crate::fleet::ram_plan::train::Train::checked(self.app, slot) {
                NoStart::Refused(error)
            } else {
                NoStart::Unmade(error)
            }
        })
    }

    /// What starts a scout's cell, from its saved slot: for a start and for its autostart alike. It names the cell and no port: the
    /// scout leases one in the range given here (`ports`).
    pub fn scout_start_body(&self, host_id: &str, id: &str, slot: &Value, check: bool) -> Result<Value, AppError> {
        if check && crate::fleet::ram_plan::train::Train::checked(self.app, slot) {
            crate::fleet::ram_plan::train::Train::prepare(self.app, slot, host_id)?;
        } else if check {
            crate::fleet::ram_plan::train::Train::check_pack_words(self.app, slot)?;
        }
        let launch_row = self.app.admin.read(|doc| {
            EngineIds::slot_target(doc, &self.app.runners, slot)
                .ok()
                .and_then(|(_, _, row)| row)
                .filter(|row| row.launch.is_some())
        });
        let fields = self.app.admin.read(|doc| EngineIds::slot_config(doc, &self.app.runners, slot));
        let roles = BuildRoles::of(self.app.runners.for_config(&fields).row(), &fields);
        let ctx = match roles.word(AliasRole::Context) {
            Some(said) => Coerce::int(&json!(said)).ok_or_else(|| {
                AppError::with_status(format!("{} is no number: {said}", roles.said_as(AliasRole::Context)), 500)
            })?,
            None => 4096,
        };
        // The scout is handed the build's fields: its role words are the controller's view of its values (#650 step 2).
        let mut sent = fields.clone();
        AliasRoles::unlay(sent.as_map_mut());
        let config = Value::Object(sent.into_map());
        // The word of the engine's own field, by the one rule of the form, the board and the preview (#772): the record's `model` may be the one of
        // the engine the build was on before.
        let runner = self.app.runners.for_config(&fields);
        let model = match launch_row.as_ref().and_then(|row| row.launch.as_ref()) {
            // An engine ID's own line takes a place of the library or a path: a word of the engine's own — a size of whisper's, a voice engine —
            // is neither. The machine looked for a folder of that name, and the start failed there as a download that did not come.
            Some(line) if line.uses_model() && !ModelTables::field_is_a_path(runner.row(), &fields) => String::new(),
            Some(_) => runner.model_ref(&fields),
            None => SlotModel::of(runner, &fields, slot),
        };
        if check {
            Self::preflight_slot(self.app, launch_row.as_ref(), &fields, &model)?;
        }
        let mut out = json!({
            "hostId": host_id, "cellId": id, "modelPath": model,
            "gpuLayers": ConfigText::gpu_layers_int(Field::N_GPU_LAYERS.in_value(&config), 999), "ctxSize": ctx,
            "cacheModels": Coerce::truthy(slot.get("cacheModels")), "config": config,
        });
        if let Some(eng_id) = slot.get("engineId").filter(|v| !v.is_null()) {
            Coerce::put(&mut out, "engineId", eng_id.clone());
        }
        // A build on values goes with its values: the controller builds its line from them (`ScoutStart::server_part`, #651).
        let uses_values = OwnLine::values_kept(launch_row.as_ref(), self.app.runners.for_config(&fields));
        if uses_values && let Some(values) = BuildValues::stored(slot)? {
            Coerce::put(&mut out, BuildValues::KEY, values.json());
        }
        Ok(out)
    }

    fn preflight_slot(
        app: &crate::app::App,
        launch_row: Option<&crate::domain::engine_ids::EngineIdRow>,
        fields: &crate::domain::build_fields::BuildFields,
        model: &str,
    ) -> Result<(), AppError> {
        let runner = app.runners.for_config(fields);
        let missing = || AppError::new("cell has no saved model — configure it first");
        if let Some(row) = launch_row {
            AdapterAssets::payload_assets(row)?;
            if row.launch.as_ref().is_some_and(|l| l.uses_model()) && model.is_empty() {
                if !ModelTables::field_is_a_path(runner.row(), fields) {
                    return Err(AppError::new("the launch line needs a model file or folder path — select one first"));
                }
                return Err(missing());
            }
            return Ok(());
        }
        if runner.row().command_path {
            runner.preflight_start(fields, model)
        } else if model.is_empty() {
            Err(missing())
        } else {
            Ok(())
        }
    }
}
