//! What `GET /api/aliases` says of an engine ID for the build form, beside the ID's own row (`EngineIds::list`): the service flags no
//! alias command may write, whether a build on the ID starts from its values,
//! and the fields such a build keeps beside them (#651 step 5); of an ID that starts by its own line, what the window reads of the line
//! (`OwnLine`, #721).

use super::{AliasCommandRule, ServiceFields};
use crate::domain::engine_ids::{EngineIdRow, OwnLine};
use crate::domain::runner::RunnerRegistry;
use rules::Coerce;
use serde_json::{Value, json};

/// The words of an engine ID's row the build form reads.
pub(super) struct FormIdRow;

impl FormIdRow {
    /// Puts them on `item`, the row of engine ID `row`, by the runners of `registry`.
    pub(super) fn put(item: &mut Value, row: Option<&EngineIdRow>, registry: &RunnerRegistry) {
        let engine = item.get("engine").and_then(Value::as_str).map(str::to_string);
        Coerce::put(item, "reservedFlags", json!(AliasCommandRule::reserved_flags(registry, engine.as_deref())));
        let runner = engine.as_deref().map(|engine| registry.get(engine));
        // An ID with its own line starts by the line, its runner or not (`ScoutStart::engine_id_launch_part`): the window reads the
        // line's word on its start, and keeps values and fields as the line's start reads them.
        if let Some(line) = row.zip(runner).and_then(|(row, runner)| OwnLine::of(row, runner)) {
            Coerce::put(item, "ownLine", line.form());
            Coerce::put(item, "fromCommands", json!(line.keeps_values()));
            Coerce::put(item, "serviceFields", json!(ServiceFields::of_line(&line)));
            return;
        }
        // Whether a build on the ID starts from its values, which the build form edits, or from its fields (#651 step 5).
        Coerce::put(item, "fromCommands", json!(runner.is_some_and(|runner| runner.starts_from_commands())));
        // The fields such a build keeps beside its values, which its form shows with them (#651 step 5, P5); null where its builds
        // start from their fields, and for a command-only ID.
        Coerce::put(item, "serviceFields", json!(runner.and_then(ServiceFields::of)));
    }
}
