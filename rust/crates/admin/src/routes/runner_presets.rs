//! The launch builder's per-model runner marks: written by an administrator and read through the launch sets.

use crate::app::App;
use crate::domain::runner_presets::RunnerPresets;
use crate::web::{Exchange, Routes};
use rules::AppError;
use serde_json::{Value, json};

/// The operator's shared choices.
pub struct RunnerPresetRoutes;

impl RunnerPresetRoutes {
    /// Marking a runner uses the normal session and administrator write access.
    pub const ROUTES: Routes = Routes { get: &[], post: &[("/api/model-runner-warning", Self::mark)], delete: &[] };

    fn word<'a>(body: &'a Value, key: &str) -> Result<&'a str, AppError> {
        body.get(key).and_then(Value::as_str).ok_or_else(|| AppError::new(format!("{key} must be a string")))
    }

    fn mark(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let unwanted =
            body.get("unwanted").and_then(Value::as_bool).ok_or_else(|| AppError::new("unwanted must be a boolean"))?;
        app.admin.saving(|doc| {
            RunnerPresets::mark(doc, &app.runners, Self::word(&body, "model")?, Self::word(&body, "runner")?, unwanted)
        })?;
        h.ok(&json!({"ok": true}));
        Ok(())
    }
}
