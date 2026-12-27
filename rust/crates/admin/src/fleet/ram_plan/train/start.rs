//! What a placed build is told at its start, and whether that start would go (#753): the fields of the place itself that follow the model to other
//! boards, the word of the machine's memory, and the word of the whole start.

use super::super::gate::{Lack, StartGate};
use super::super::start_memory::StartMemory;
use super::*;
use crate::config::threads::LaunchThreads;
use crate::fleet::cell_ops::CellOps;
use crate::store::topology::Topology;

impl Train<'_> {
    /// The least llama.cpp is told to leave free on a card, for what no estimate counts: the page's own (`PlacementPlan.FLOOR_MARGIN_MIB`).
    const MARGIN_MIB: f64 = 256.;
    /// The name a build nobody keeps yet is asked about by: a start names its cell, and it has none.
    const NO_CELL: &'static str = "c00000000";

    /// Whether llama.cpp puts in the machine's memory what the card does not hold: it fits itself, and nobody told it how many layers go where, nor
    /// in what shares.
    pub(super) fn yields(&self) -> bool {
        let roles = self.aliases.roles.words_of(&self.values, &self.id);
        self.app.runners.for_config(&self.fields).row().llama_config
            && self.fields.word(Field::FIT) != "0"
            && matches!(self.fields.word(Field::N_GPU_LAYERS).as_str(), "" | "auto" | "-1")
            && roles.word(rules::AliasRole::GpuSplitProportions).is_none()
            && !crate::domain::runner::LlamaLayers::of(&self.fields, &roles, &self.header).selects()
    }

    /// MiB on the card of `lane` that the margin written in the build keeps free past what a start there needs. A margin counted for an emptier
    /// moment, or for another card, sends to the machine's memory what this one has room for; one written by nobody is llama.cpp's to choose. A model
    /// that goes to other boards leaves it behind: `settle` writes a new one there.
    pub(super) fn held_back(&self, lane: &Value) -> f64 {
        let card = lane.get("card").and_then(Value::as_u64);
        let is_kept = self.yields() && !self.unsettles();
        let Some(at) = self.model_cards().iter().position(|n| Some(u64::from(*n)) == card).filter(|_| is_kept) else {
            return 0.;
        };
        let written = self.fields.word(Field::FIT_TARGET);
        let margins: Vec<Option<f64>> = written.split(',').map(|word| word.trim().parse().ok()).collect();
        // One figure is every card's, as llama.cpp reads it.
        let Some(margin) = margins.get(at).or(margins.first()).copied().flatten() else { return 0. };
        // absent-ok: a lane with no figure of the parts beside the layers has none to keep room for.
        let beside = lane.get("partsBytes").and_then(Value::as_f64).unwrap_or(0.) / CellRamPlan::MIB;
        (margin - beside - Self::MARGIN_MIB).max(0.)
    }

    /// Whether what a place tells its model is to be written anew: a llama.cpp model that went to other boards. The margin and the threads were
    /// counted for the ones it left: with the old ones what fits whole here would lie in the machine's memory in part, and one thread would
    /// compute it there.
    fn unsettles(&self) -> bool {
        self.moved && self.app.runners.for_config(&self.fields).row().llama_config
    }

    /// The settings a save of the gesture itself keeps: the ones its preview proposes, and no others. `None` where the candidate has them already.
    pub(super) fn settled(&self, host_id: &str, cell: &PlannedCell) -> Result<Option<Value>, AppError> {
        if !self.unsettles() {
            return Ok(None);
        }
        Ok(self.preview(host_id, cell)?.pointer("/train/config").cloned())
    }

    /// Writes into the proposed settings of `result`, and into its line, the threads of the new place and the margin on its cards. A margin is
    /// llama.cpp's to keep only where it fits the model itself, so beside layers or shares set by hand the written one stays as it is.
    pub(super) fn settle(&self, result: &mut Value) -> Result<(), AppError> {
        if !self.unsettles() {
            return Ok(());
        }
        let memory = result.get("memory");
        let lanes = memory.and_then(|memory| memory.get("cards")).and_then(Value::as_array).into_iter().flatten();
        let cards = self.model_cards();
        let mine: Vec<&Value> =
            lanes.filter(|lane| cards.iter().any(|n| Some(u64::from(*n)) == lane.get("card").and_then(Value::as_u64))).collect();
        let is_over = |lane: &&Value| lane.get("shortGiB").and_then(Value::as_f64).is_none_or(|gib| gib > 0.);
        let in_ram = memory.and_then(|memory| memory.get("ramWeightsBytes")).and_then(Value::as_u64) != Some(0);
        let threads = if cards.is_empty() || in_ram || mine.iter().any(is_over) { self.cores() } else { 1 };
        // absent-ok: the size of a part nobody knows leaves the least margin.
        let beside = |lane: &Value| lane.get("partsBytes").and_then(Value::as_f64).unwrap_or(0.) / CellRamPlan::MIB;
        let margins = mine.iter().map(|lane| (Self::MARGIN_MIB + beside(lane)).ceil().to_string()).collect::<Vec<_>>().join(",");
        let has_margin = cards.is_empty() || self.yields();
        let told = |mut fields: BuildFields| {
            if has_margin {
                fields.put(Field::FIT_TARGET, json!(margins));
            }
            fields.put_named(LaunchThreads::PLACE.to_string(), json!(threads.to_string()));
            fields
        };
        if self.argv.is_some() {
            Coerce::put(result, "argv", json!(self.line(&told(self.fields.clone()))?));
        }
        let config = result.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        Coerce::put(result, "config", told(config).to_value());
        Ok(())
    }

    /// The cores a part in the machine's memory is computed by: those the machine may use, and no more than its physical ones, whose
    /// hyperthreads rarely help (`ComputeFields.cores`, the page's own reading of the same report).
    fn cores(&self) -> i64 {
        let cpu = self.host.as_ref().and_then(|host| host.get("cpu"));
        let said = |key: &str| cpu.and_then(|cpu| Coerce::int(cpu.get(key)?)).filter(|cores| *cores > 0);
        match (said("availableCores"), said("physicalCores")) {
            (Some(may), Some(has)) => may.min(has),
            (one, other) => one.or(other).or_else(|| said("logicalCores")).or_else(|| said("ncpu")).unwrap_or(1), // absent-ok: a machine has one.
        }
    }

    /// The plan of the build as it is placed here, with the word of its start beside the figures: the page closes its buttons by that word (#753).
    pub(crate) fn plan(&self, host_id: &str, cell: &PlannedCell) -> Result<Value, AppError> {
        let mut plan = self.preview(host_id, cell)?;
        // The start goes by the settings the preview proposes. A line of its own that nobody moved has none, and goes as it was asked.
        let laid = plan.get("train").cloned().unwrap_or_else(|| self.candidate(&json!({})));
        Coerce::put(&mut plan, "start", self.start_word(host_id, cell, &laid));
        Ok(plan)
    }

    /// Whether a start of `cell` by the settings of `laid` would go once the runs its plan names are stopped: all that refuses it on this side
    /// (`CellOps::would_start`), then the checks its machine's scout makes before it leases a port (`StartGate`). Nobody is stopped for a start that
    /// is refused after it. `{starts, card, ram, refusal}`; null for a machine nobody heard from.
    fn start_word(&self, host_id: &str, cell: &PlannedCell, laid: &Value) -> Value {
        let Some(host) = self.host.as_ref() else { return Value::Null };
        let id = if let PlannedCell::Named(id) = cell { id.as_str() } else { Self::NO_CELL };
        let kept = self.app.admin.read(|doc| Topology::slots_in(doc)?.get(id).cloned());
        let mut slot = kept.unwrap_or_else(|| json!({}));
        for key in ["config", "values", "engineId"] {
            Coerce::put(&mut slot, key, laid.get(key).cloned().unwrap_or(Value::Null));
        }
        Coerce::put(&mut slot, "hostId", json!(host_id));
        let gate = StartGate { app: self.app, host_id, host, cell };
        let request = CellOps::of(self.app).would_start((host_id, host), id, &slot);
        request.map_or_else(|why| Lack::refused(&why), |request| gate.lack_of(&request).json())
    }

    /// Whether its machine has the memory for a start of the build as it is placed here, by its last report: the checks of its scout alone
    /// (`StartGate`), with the running copy of `cell` set aside. What refuses the start at any place is no word on this one. The same fields as
    /// `start_word`.
    pub(super) fn room_word(&self, host_id: &str, cell: &PlannedCell) -> Value {
        let Some(host) = self.host.as_ref() else { return Value::Null };
        // The line of an engine ID says nothing of memory to the scout (`ScoutStart::engine_id_launch_part`).
        let is_own_line = CellRamPlan::custom_launch_by_id(self.app, &self.id).is_some();
        let memory = if is_own_line {
            Ok(StartMemory::default())
        } else {
            StartMemory::of(self.app, &self.fields, &self.found, (host_id, host), cell, Some(self))
        };
        let gate = StartGate { app: self.app, host_id, host, cell };
        memory.map_or_else(|why| Lack::refused(&why), |memory| gate.lack(&self.fields, &memory).json())
    }
}
