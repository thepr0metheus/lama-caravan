//! What the model a placement names is to its engine (issue #519): a model of the library, by its path, or a word of the engine's own
//! that its model field takes — one of its package's closed set (`models.choices`: the engines of the voice clone) or a word its table
//! of models knows (Moonshine's language, whisper's size, NLLB's repository: `ModelTables::choose`, the start's own reading of the
//! field, #437). Only a model of the library is looked for in the library; a word of the engine's own is held to the engine's rule, and
//! its field takes it in the engine's spelling. The draft, the catalog and a start of a draft read it here. Before #519 every word was
//! looked for in the library: a draft of Moonshine or of the voice clone was `model_not_in_library` whatever word it named, though its
//! engine would have run.

use super::fleet_view::FleetView;
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::RunnerRow;
use crate::models::model_tables::ModelTables;
use rules::{AppError, PyRepr};
use serde_json::{Value, json};

/// The model of a placement, as its engine's model field takes it.
pub enum DraftModel<'a> {
    /// A model of the library: the field takes a path the library holds.
    Library {
        /// The engine's model field.
        field: &'static str,
        /// The model's path in the library, as the agent named it.
        path: &'a str,
    },
    /// A word of the engine's own: one of its package's closed set, or a word its table knows.
    Engine {
        /// The engine's model field.
        field: &'static str,
        /// The word as the agent named it.
        id: &'a str,
        /// The word as the field takes it: the engine's own spelling of it.
        word: String,
    },
}

impl<'a> DraftModel<'a> {
    /// `id` as the model field of `row` takes it. Refused in words where the engine takes no model by a field, and where its field takes
    /// a word of its own and `id` is none of them: the closed set's refusal names the words it takes, the table's is the start's own.
    pub fn read(row: &RunnerRow, id: &'a str) -> Result<Self, AppError> {
        let field = row.model_field.ok_or_else(|| AppError::new("this engine takes no model by a field"))?;
        if !row.model_choices.is_empty() {
            let choice = row.model_choices.iter().find(|choice| choice.eq_ignore_ascii_case(id)).ok_or_else(|| {
                let choices = row.model_choices.join(", ");
                AppError::new(format!("{field} of {} must be one of {choices}, not {}", row.id, PyRepr::of(id)))
            })?;
            return Ok(Self::Engine { field, id, word: (*choice).to_string() });
        }
        let said = BuildFields::from_iter([(field.to_string(), json!(id))]);
        if let Some(pick) = ModelTables::choose(row, &said)? {
            return Ok(Self::Engine { field, id, word: pick.word().to_string() });
        }
        Ok(Self::Library { field, path: id })
    }

    /// The engine's model field.
    pub fn field(&self) -> &'static str {
        match self {
            Self::Library { field, .. } | Self::Engine { field, .. } => field,
        }
    }

    /// What the field holds: the library's path as the agent named it, or the engine's own spelling of its word.
    pub fn word(&self) -> &str {
        match self {
            Self::Library { path, .. } => path,
            Self::Engine { word, .. } => word,
        }
    }

    /// The model as an agent reads it: the library's (`FleetView::model_brief`, `null` where it holds no such model), or the engine's own
    /// word, its source the engine.
    pub fn brief(&self, view: &FleetView) -> Value {
        match self {
            Self::Library { path, .. } => view.model_brief(path),
            Self::Engine { id, .. } => json!({"id": id, "source": {"kind": "engine"}}),
        }
    }

    /// Why the model cannot run now: a model of the library the library does not hold. A word of the engine's own is never looked for
    /// there: its engine finds its weights itself, by its own table.
    pub fn reasons(&self, view: &FleetView) -> Vec<Value> {
        match self {
            Self::Library { path, .. } if view.model(path).is_none() => vec![json!({"code": "model_not_in_library"})],
            Self::Library { .. } | Self::Engine { .. } => Vec::new(),
        }
    }

    /// What a catalog says of the model a placement of `row` names: its entry of `models` — the model as an agent reads it, or
    /// `{id, source: null, reasons}` where there is none —, and why the placement cannot run now by it. A word the engine does not take is
    /// its refusal (`engine_refuses`), in the words a draft of it is refused with.
    pub fn listed(row: &RunnerRow, id: &str, view: &FleetView) -> (Value, Vec<Value>) {
        let (brief, reasons) = match DraftModel::read(row, id) {
            Ok(model) => (model.brief(view), model.reasons(view)),
            Err(refused) => (Value::Null, vec![json!({"code": "engine_refuses", "message": refused.message})]),
        };
        let entry = if brief.is_null() { json!({"id": id, "source": null, "reasons": reasons}) } else { brief };
        (entry, reasons)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "fixed input in a test")]

    use super::DraftModel;
    use crate::domain::agent_assembly::FleetView;
    use crate::tests::{TestApp, TestFolder};
    use serde_json::{Map, Value, json};
    use std::sync::Arc;

    /// A fleet whose library holds one model, `m/q.gguf`, in the controller's own folder.
    fn view() -> FleetView {
        let models = vec![json!({"kind": "model", "path": "m/q.gguf", "name": "q", "size": 1_048_576})];
        FleetView::new(Vec::new(), Arc::new(models), Map::new())
    }

    /// Issue #519: the voice clone's field takes one of its package's closed set, Moonshine's and whisper's a word their tables know, each
    /// in the engine's own spelling and never looked for in the library; llama.cpp's takes a path of the library, looked for there.
    #[test]
    fn a_word_of_the_engine_s_own_is_the_engine_s_and_a_path_is_the_library_s() {
        let folder = TestFolder::new("draft-model-words");
        let app = TestApp::over(&folder.path, &[]);
        let view = view();
        for (engine, said, field, word) in [
            ("voice-clone", "xtts", "TTS_ENGINE", "xtts"),
            ("voice-clone", "CosyVoice", "TTS_ENGINE", "cosyvoice"),
            ("moonshine", "en", "MOONSHINE_MODEL", "en"),
            ("moonshine", "ES", "MOONSHINE_MODEL", "es"),
            ("whisper", "small", "WHISPER_MODEL", "small"),
            ("translate", "facebook/nllb-200-distilled-600M", "TRANSLATE_MODEL", "facebook/nllb-200-distilled-600M"),
        ] {
            let model = DraftModel::read(app.runners.get(engine).row(), said).unwrap();
            assert_eq!((model.field(), model.word()), (field, word), "{engine} {said}");
            assert_eq!(model.reasons(&view), Vec::<Value>::new(), "{engine} {said}: a library without it is no reason");
            assert_eq!(model.brief(&view), json!({"id": said, "source": {"kind": "engine"}}), "{engine} {said}");
        }
        let llama = app.runners.get("llama-server").row();
        let held = DraftModel::read(llama, "m/q.gguf").unwrap();
        assert_eq!((held.field(), held.word(), held.reasons(&view)), ("MODEL_FILE", "m/q.gguf", Vec::new()));
        assert_eq!(held.brief(&view)["source"], json!({"kind": "models-folder"}));
        let gone = DraftModel::read(llama, "en").unwrap();
        assert_eq!(gone.reasons(&view), vec![json!({"code": "model_not_in_library"})], "negative: a path the library lacks");
        assert_eq!(gone.brief(&view), Value::Null);
    }

    /// A word the engine does not take is refused in words, and the catalog says the same words as the engine's refusal; an engine that
    /// takes no model by a field is refused as before #519.
    #[test]
    fn a_word_the_engine_does_not_take_is_refused_in_words_and_listed_as_the_engine_s_refusal() {
        let folder = TestFolder::new("draft-model-refused");
        let app = TestApp::over(&folder.path, &[]);
        let view = view();
        let voice = app.runners.get("voice-clone").row();
        let words = "TTS_ENGINE of voice-clone must be one of xtts, cosyvoice, f5, not 'zipvoice'";
        assert_eq!(DraftModel::read(voice, "zipvoice").err().unwrap().message, words);
        let (entry, reasons) = DraftModel::listed(voice, "zipvoice", &view);
        assert_eq!(reasons, vec![json!({"code": "engine_refuses", "message": words})]);
        assert_eq!(entry, json!({"id": "zipvoice", "source": null, "reasons": reasons}));
        assert_eq!(DraftModel::listed(voice, "xtts", &view), (json!({"id": "xtts", "source": {"kind": "engine"}}), Vec::new()));
        let llama = app.runners.get("llama-server").row();
        let (entry, _) = DraftModel::listed(llama, "m/gone.gguf", &view);
        assert_eq!(entry, json!({"id": "m/gone.gguf", "source": null, "reasons": [{"code": "model_not_in_library"}]}));

        let moonshine = DraftModel::read(app.runners.get("moonshine").row(), "xx").err().unwrap().message;
        assert!(moonshine.contains("xx"), "the start's own words: {moonshine}");
        let custom = app.runners.get("custom").row();
        assert_eq!(DraftModel::read(custom, "m/q.gguf").err().unwrap().message, "this engine takes no model by a field");
    }
}
