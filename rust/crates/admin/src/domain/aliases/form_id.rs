//! What `GET /api/aliases` says of an engine ID for the build form, beside the ID's own row (`EngineIds::list`): the service flags no
//! alias command may write, whether a build on the ID starts from its values,
//! and the fields such a build keeps beside them (#651 step 5).

use super::{AliasCommandRule, ServiceFields};
use crate::domain::runner::RunnerRegistry;
use rules::Coerce;
use serde_json::{Value, json};

/// The words of an engine ID's row the build form reads.
pub(super) struct FormIdRow;

impl FormIdRow {
    /// Puts them on `item`, the row of an engine ID, by the runners of `registry`.
    pub(super) fn put(item: &mut Value, registry: &RunnerRegistry) {
        let engine = item.get("engine").and_then(Value::as_str).map(str::to_string);
        Coerce::put(item, "reservedFlags", json!(AliasCommandRule::reserved_flags(registry, engine.as_deref())));
        let runner = engine.as_deref().map(|engine| registry.get(engine));
        // Whether a build on the ID starts from its values, which the build form edits, or from its fields (#651 step 5).
        Coerce::put(item, "fromCommands", json!(runner.is_some_and(|runner| runner.starts_from_commands())));
        // The fields such a build keeps beside its values, which its form shows with them (#651 step 5, P5); null where its builds
        // start from their fields, and for a command-only ID.
        Coerce::put(item, "serviceFields", json!(runner.and_then(ServiceFields::of)));
    }
}
