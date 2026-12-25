//! The saved line in topology and at send time. Neither a launch command nor a health check promises a chat endpoint.
use crate::app::App;
use crate::common::model_jobs::ModelJobs;
use crate::domain::engine_ids::{EngineIds, OwnLine};
use crate::models::model_list::ModelList;
use crate::store::base::Document;
use rules::Coerce;
use serde_json::{Value, json};

/// An operator may try text on an uncatalogued engine with a text model. Registered runners retain their own modes.
pub(crate) struct SavedLine {
    line: Value,
    pub(super) try_text: bool,
}

impl SavedLine {
    /// Resolve only an explicit ID. The default ID of another build of this engine says nothing about this one.
    pub(crate) fn of(app: &App, doc: &Document, slot: &Value) -> Option<Self> {
        let number = EngineIds::kept_number(slot);
        let row = EngineIds::find(doc, &app.runners, number.as_str()?).ok()??;
        let engine = row.engine.as_deref()?;
        let runner = app.runners.get(engine);
        let line = OwnLine::of(&row, runner)?.form();
        let try_text = !app.runners.knows(engine)
            && runner
                .row()
                .model_field
                .is_some_and(|field| slot.get("config").is_some_and(|config| Self::text_model(app, config, field)));
        Some(Self { line, try_text })
    }

    /// A confirmed job for this file only. Never walk the library while holding the document lock.
    fn text_model(app: &App, config: &Value, field: &str) -> bool {
        let Some(file) = config.get(field).and_then(Value::as_str).filter(|s| !s.is_empty()) else { return false };
        ModelJobs::cell_jobs(&[], None, Some(config)).is_empty()
            && ModelList::of(app).last().is_some_and(|rows| {
                rows.iter().any(|r| {
                    r.get("path").and_then(Value::as_str) == Some(file)
                        && r.get("kind").and_then(Value::as_str) == Some("model")
                        && matches!(r.get("capability").and_then(Value::as_str), Some("text" | "vision_likely"))
                })
            })
    }

    /// A trial is distinct from the modes a package declares.
    pub(crate) fn form(mut self) -> Value {
        if self.try_text {
            Coerce::put(&mut self.line, "tryTextChat", json!(true));
        }
        self.line
    }
}
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
