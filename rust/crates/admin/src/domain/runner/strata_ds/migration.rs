//! Field line frozen for #651 migration (2026-12-14, 0bc5ae062).
use super::*;

impl StrataDeepSeekRunner {
    /// The `run_strata.sh` line of a set on its fields, with the window the model was trained for, which an empty context field asks
    /// for. The line of a set on values is its service part (`command_service`) around the commands of its aliases (#651 step 4).
    pub(super) fn command_with(&self, config: &BuildFields, trained: Option<i64>) -> Result<String, AppError> {
        let config = &BuildRoles::before(&self.row, config);
        let mut parts = self.head_words(config)?;
        // The window asked for: the build's, and for none the window the model was trained for (the owner's rule of 2026-10-26).
        if let Some(window) = BuildRoles::of(&self.row, config).window(trained)? {
            parts.extend(["--context".to_string(), window.to_string()]);
        }
        StrataRunner::finish_line(parts, &self.row, config)
    }
}
