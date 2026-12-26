//! The model the record of a build names (`model`), beside its settings: what a save writes there (#772).

use crate::domain::build_fields::BuildFields;
use crate::domain::runner::RunnerRegistry;
use rules::Coerce;
use serde_json::{Value, json};

/// What a save writes as the model of the build's record (`model`): the word the clean-up and a rename find its files by, the name of a build
/// nobody named, and what a release of before #772 starts.
#[derive(Debug, Clone, Copy, Default)]
pub enum RecordModel<'req> {
    /// The word it has: the save is of no settings — a reservation, another engine ID alone —, or its caller names no model.
    #[default]
    AsItStands,
    /// The caller's word: what a start ran, what the request of a cell taken from its scout or added by hand names.
    Said(&'req Value),
    /// The model the settings saved name (`follow`).
    OfSettings,
}

impl<'req> RecordModel<'req> {
    /// The letters of a model a record has room for.
    const LETTERS: usize = 300;

    /// The word `said`; none, or `null`, leaves the record its own.
    pub fn said(said: Option<&'req Value>) -> Self {
        said.filter(|said| !said.is_null()).map_or(Self::AsItStands, Self::Said)
    }

    /// `model` written as the model of the record of `slot`.
    pub(super) fn put(slot: &mut Value, model: &str) {
        Coerce::put(slot, "model", json!(Coerce::first_letters(model, Self::LETTERS)));
    }

    /// The record of `slot`, which still holds the settings of before this save, names the model of the ones saved (`OfSettings`): sent as `sent`,
    /// kept as `kept`. That is the word of the field the runner the save leaves the build on keeps it in. Settings that name none take the
    /// record's word away where they have the field, or had it before this save: that word was the field's, and the clean-up would hold a model
    /// the build does not run. With the field in neither the word is all that names the model — of a build of before, of a typed command —
    /// and stays.
    pub(super) fn follow(slot: &mut Value, registry: &RunnerRegistry, sent: &BuildFields, kept: &BuildFields) {
        let runner = registry.for_config(kept);
        let named = runner.model_ref(kept);
        let field_in = |fields: &BuildFields, field: Option<&str>| field.is_some_and(|field| fields.has_named(field));
        let was = slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        if !named.is_empty() {
            Self::put(slot, &named);
        } else if field_in(sent, runner.row().model_field) || field_in(&was, registry.for_config(&was).row().model_field) {
            Coerce::take(slot, "model");
        }
    }
}
