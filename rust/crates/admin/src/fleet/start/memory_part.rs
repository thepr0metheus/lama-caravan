//! What a start carries of its machine's memory, and what it tells its engine of it (`StartMemory`): the half of a start that weighs,
//! apart from start.rs, which builds the request.

use super::ScoutStart;
use crate::config::builder::FoundFiles;
use crate::domain::build_fields::BuildFields;
use crate::fleet::ram_plan::{PlannedCell, StartMemory, train::Train};
use rules::{AppError, Coerce};
use serde_json::{Value, json};

impl ScoutStart<'_> {
    /// Puts into `payload` what the start of `body` takes of its machine's memory. `config`: the build as the start weighs it
    /// (`ScoutStart::weighed`). The cell this start starts is set aside by the id it names, as the form sets it aside.
    pub(super) fn memory_part(
        &self,
        payload: &mut Value,
        config: &BuildFields,
        found: &FoundFiles,
        body: &Value,
    ) -> Result<(), AppError> {
        let host = self.host_record(body);
        let host_id = Coerce::text(body.get("hostId"));
        let is_placed = self.app.runners.for_config(config).row().llama_config && Train::requested(body);
        let mut placed = is_placed.then(|| Train::prepare(self.app, body, &host_id)).transpose()?;
        if let (Some(train), Some(machine)) = (&mut placed, self.machine) {
            train.stand_on(machine);
        }
        let cell = PlannedCell::asked(body);
        let memory = StartMemory::of(self.app, config, found, (&host_id, &host), &cell, placed.as_ref())?;
        for (key, said) in [("vram", memory.vram), ("ram", memory.ram)] {
            if let Some(said) = said {
                Coerce::put(payload, key, said);
            }
        }
        Self::tell(payload, memory.env);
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
