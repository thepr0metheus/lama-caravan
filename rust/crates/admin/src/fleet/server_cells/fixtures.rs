//! Slot factories used only in tests. Production callers must supply values explicitly.
use super::*;

impl ServerCells<'_> {
    /// Save a configured fixture with explicit empty values or reserve an empty slot.
    pub fn fixture_slot(
        &self,
        host_id: &str,
        id: &str,
        config: Option<&Value>,
        model: Option<&Value>,
        label: Option<&Value>,
    ) -> Result<Value, AppError> {
        self.fixture_on_engine(host_id, id, config, model, label, None)
    }

    /// Select a specific engine ID for a fixture.
    pub fn fixture_on_engine(
        &self,
        host_id: &str,
        id: &str,
        config: Option<&Value>,
        model: Option<&Value>,
        label: Option<&Value>,
        engine_id: Option<&Value>,
    ) -> Result<Value, AppError> {
        let empty = json!({});
        self.save_build(
            host_id,
            id,
            &BuildSave {
                config,
                values: config.map(|_| &empty),
                model: RecordModel::said(model),
                label,
                engine_id,
                ..BuildSave::default()
            },
        )
    }
}
