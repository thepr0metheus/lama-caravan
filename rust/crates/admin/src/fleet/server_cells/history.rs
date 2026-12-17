//! Command history belongs to a saved cell and retains the previous execution environment.

use super::{BuildFields, Coerce, ServerCells, Value, json};
use crate::domain::build_fields::Field;

impl ServerCells<'_> {
    pub(super) fn remember_old_command(slot: &mut Value, config: &BuildFields, now: i64) {
        let old = slot.get("config").cloned().unwrap_or(Value::Null);
        let (old_command, new_command) =
            (Coerce::stripped(Field::COMMAND.in_value(&old)), Coerce::stripped(config.get(Field::COMMAND)));
        if old_command.is_empty() || old_command == new_command {
            return;
        }
        let mut history: Vec<Value> = slot
            .get("commandHistory")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|row| row.is_object() && row.get("command").and_then(Value::as_str) != Some(old_command.as_str()))
            .cloned()
            .collect();
        history.insert(
            0,
            json!({
                "command": old_command, "env": Coerce::text(Field::ENV.in_value(&old)), "workdir": Coerce::text(Field::WORKDIR.in_value(&old)),
                "healthPath": Coerce::text(Field::HEALTH_PATH.in_value(&old)), "ts": now,
            }),
        );
        history.truncate(10);
        Coerce::put(slot, "commandHistory", Value::Array(history));
    }
}
