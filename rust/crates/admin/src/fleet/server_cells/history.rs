//! Command history belongs to a saved cell and retains the previous execution environment.

use super::{BuildFields, Coerce, ServerCells, Value, json};
use crate::config::shown::ShownLine;
use crate::domain::build_fields::Field;

impl ServerCells<'_> {
    /// The commands a build was saved with before, as its row tells them: each whole, for «↺» puts it back into the form, and beside it as it is
    /// `shown`, its keys hidden like those of the line it starts with (#772).
    pub(crate) fn commands_before(slot: Option<&Value>) -> Vec<Value> {
        let kept = slot.and_then(|slot| slot.get("commandHistory")).and_then(Value::as_array).into_iter().flatten();
        let told = kept.map(|row| {
            let mut row = row.clone();
            let shown = ShownLine::text(&Coerce::text(row.get("command")));
            Coerce::put(&mut row, "shown", json!(shown));
            row
        });
        told.collect()
    }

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

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing, reason = "fixed input in a test stand")]

    use super::ServerCells;
    use serde_json::json;

    /// Issue #772: the page draws `shown`, and «↺» puts `command` back into the form.
    #[test]
    fn a_command_of_before_is_told_whole_and_as_it_is_shown() {
        let slot = json!({"commandHistory": [{"command": "run --api-key fake --port 1", "env": "A=1", "ts": 100}, {"command": "run 'fake"}, {}]});
        let told = ServerCells::commands_before(Some(&slot));
        assert_eq!(
            told,
            [
                json!({"command": "run --api-key fake --port 1", "env": "A=1", "ts": 100, "shown": "run --api-key •••• --port 1"}),
                json!({"command": "run 'fake", "shown": "••••"}),
                json!({"shown": ""}),
            ]
        );
        assert!(slot["commandHistory"][0].get("shown").is_none(), "negative: what is kept has no second spelling");
        assert!(ServerCells::commands_before(None).is_empty() && ServerCells::commands_before(Some(&json!({}))).is_empty());
    }
}
