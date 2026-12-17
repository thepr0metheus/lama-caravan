//! What a start carries of its machine's memory, and what it tells its engine of it (#166, #189, #203, #327, #342, #580): the half of a
//! start that weighs, apart from start.rs, which builds the request.

use super::ScoutStart;
use crate::config::builder::FoundFiles;
use crate::domain::build_fields::BuildFields;
use crate::fleet::ram_plan::{CellRamPlan, PlannedCell, train::Train};
use rules::{AppError, Coerce, ScopeCeiling};
use serde_json::{Value, json};

impl ScoutStart<'_> {
    /// What the start reserves on the card it lands on (`Runner::vram_reservation`), so that a start the card cannot hold is refused before
    /// it is attempted; and what it tells its engine of what it weighed there (#580, `Runner::card_env`): the count the reservation
    /// counts, which the engine would otherwise choose by itself at its start. `gpus`: the machine's cards as its scout reported them.
    pub(super) fn vram_part(&self, payload: &mut Value, config: &BuildFields, gpus: &[Value]) {
        let runner = self.app.runners.for_config(config);
        if let Some(reservation) = runner.vram_reservation(config, gpus).filter(|said| Coerce::truthy(Some(said))) {
            Coerce::put(payload, "vram", reservation);
        }
        Self::tell(payload, runner.card_env(config, gpus));
    }

    /// What the start promises of its machine's memory: the runner's own figure (`CellRamPlan::promise`), sent so the scout holds the cell to it
    /// from its first byte (issue #166: `llama.cpp` keeps in memory the part of the model it does not put on a card, and the scout weighed
    /// nothing), and beside it the whole of what the start will hold (`ram.need`, issue #189) — the scout sizes the scope the assembly runs
    /// under by that, so a cell cannot be drawn at one size and squeezed at another. `gpus`: the machine's cards as its scout reported them;
    /// no card there is a machine with no card, and the model whole is here. The machine's last report is read of `body`, and the need's
    /// engine-sized parts read the machine's spare from it, as the form reads it (issue #203 step A2.1). A start whose weighing leaves
    /// its engine no figure it takes is refused here, before the scout is asked (#342).
    pub(super) fn ram_part(
        &self,
        payload: &mut Value,
        config: &BuildFields,
        found: &FoundFiles,
        gpus: &[Value],
        body: &Value,
    ) -> Result<(), AppError> {
        let host = self.host_record(body);
        let host_id = Coerce::text(body.get("hostId"));
        // The cell this start starts, by the id it names, set aside as the form sets it aside; a trial names none (`trial_start`).
        let cell = PlannedCell::asked(body);
        let promise = CellRamPlan::promise(self.app, config, found, Some(&host), Some(gpus));
        let ram = if !self.trying && self.app.runners.for_config(config).row().llama_config && Train::requested(body) {
            Some(Train::prepare(self.app, body, &host_id)?.launch_ram(promise)?)
        } else {
            CellRamPlan::carried(self.app, config, found, promise, &host_id, Some(&host), &cell)
        };
        if let Some(ram) = ram {
            // What the engine is told of what was weighed, beside what the scout sizes its scope by (#327).
            Self::tell(
                payload,
                self.app.runners.for_config(config).need_env(&ram, ScopeCeiling::named_high_mib(config.as_map()))?,
            );
            Coerce::put(payload, "ram", ram);
        }
        Ok(())
    }

    /// `told` among the variables the scout starts the process with (`env`), which it makes where the payload has none.
    fn tell(payload: &mut Value, told: Vec<(String, String)>) {
        if !told.is_empty() && !payload.get("env").is_some_and(Value::is_object) {
            Coerce::put(payload, "env", json!({}));
        }
        if let Some(env) = payload.get_mut("env").and_then(Value::as_object_mut) {
            env.extend(told.into_iter().map(|(name, value)| (name, json!(value))));
        }
    }
}
