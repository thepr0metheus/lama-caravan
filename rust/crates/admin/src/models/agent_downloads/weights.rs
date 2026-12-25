//! An agent's import of an engine's weights into the library (#352), by the weights table the engine's package carries
//! (`Runner::weights_table`; today Moonshine's, `engines/moonshine/moonshine_models.json`): a language's recognizer, or one stock voice
//! of a locale with every file it speaks with; a set a table names by `model` (#518) is asked for the same way. Each file lands where the
//! engine's cell reads it and goes through the /hf page's own download queue with the size and the checksum its source gives
//! (`SourceSum`): the queue puts it into the library only once its bytes read to both, and reads a file that already lies there before it
//! counts. A row that gives no size, no checksum, no algorithm or no dated source refuses the whole set in words before anything is
//! fetched. The engine is the request's word, read through the runner registry: no engine is named here (#231).

mod plan;
mod table;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

pub use plan::WeightsPlan;
pub use table::{SetFile, WeightsTable};

use super::ModelRefusal;
use crate::app::App;
use crate::domain::engine_adds::EngineAdds;
use crate::store::agent_access::AgentRequest;
use serde_json::{Map, Value, json};

/// A set of an engine's weights an agent asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WeightsSet {
    /// The recognizer of a language (`en`, `es`, …).
    Language(String),
    /// A stock voice of a locale, with the files it speaks with.
    Voice {
        /// The locale, as the table names it (`en-us`).
        locale: String,
        /// The voice, as the table names it (`kokoro_af_heart`).
        voice: String,
    },
    /// A set the table names by a word of its own, with every file it needs (`xtts`, #518).
    Model(String),
}

impl WeightsSet {
    /// The ways a request names one set, as a refusal says them.
    const WAYS: &'static str = "a recognizer by `language`, a voice by `locale` and `voice`, or a set by `model`";

    /// From a request's fields: `language`, `locale` with `voice`, or `model`; `None` when it names none of them, which asks for the
    /// catalog. Refused in words that name each field the request gave, where they are not one set: two sets at once, or half a voice.
    pub fn read(
        language: Option<String>,
        locale: Option<String>,
        voice: Option<String>,
        model: Option<String>,
    ) -> Result<Option<Self>, ModelRefusal> {
        let given = [("language", &language), ("locale", &locale), ("voice", &voice), ("model", &model)];
        let named: Vec<&str> = given.iter().filter(|(_, said)| said.is_some()).map(|(field, _)| *field).collect();
        match (language, locale, voice, model) {
            (None, None, None, None) => Ok(None),
            (Some(language), None, None, None) => Ok(Some(Self::Language(language))),
            (None, Some(locale), Some(voice), None) => Ok(Some(Self::Voice { locale, voice })),
            (None, None, None, Some(model)) => Ok(Some(Self::Model(model))),
            _ => Err(ModelRefusal::new(
                400,
                "invalid_parameter",
                format!("name one set: {}; this request names {}", Self::WAYS, Self::listed(&named)),
            )),
        }
    }

    /// The fields `named`, in words: "`locale` alone", "`language` and `model`", "`locale`, `voice` and `model`".
    fn listed(named: &[&str]) -> String {
        let quoted: Vec<String> = named.iter().map(|field| format!("`{field}`")).collect();
        match quoted.split_last() {
            Some((last, [])) => format!("{last} alone"),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => "no field".to_string(),
        }
    }

    /// The refusal of an import that names no set: the sets of `engine` its catalog (`catalog`, as engine_weights_files answers it)
    /// holds, by the words that name them, so the absent choice is said with what there is to choose.
    pub fn unnamed(engine: &str, catalog: &Value) -> ModelRefusal {
        let words = |key: &str, field: &str| -> Vec<String> {
            let rows = catalog.get(key).and_then(Value::as_array).into_iter().flatten();
            rows.filter_map(|row| row.get(field).and_then(Value::as_str).map(str::to_string)).collect()
        };
        let locales: Vec<String> =
            catalog.get("voices").and_then(Value::as_object).into_iter().flatten().map(|(locale, _)| locale.clone()).collect();
        let mut ways = Vec::new();
        for (way, said) in
            [("a set by `model`", words("models", "model")), ("a recognizer by `language`", words("languages", "language"))]
        {
            if !said.is_empty() {
                ways.push(format!("{way}: {}", said.join(", ")));
            }
        }
        if !locales.is_empty() {
            ways.push(format!(
                "a stock voice by `locale` and `voice`, of the locales {}: engine_weights_files with a locale lists its voices",
                locales.join(", ")
            ));
        }
        let words = if ways.is_empty() {
            format!("name a set of {engine}: its table lists none")
        } else {
            format!("name a set of {engine}: {}", ways.join("; or "))
        };
        ModelRefusal::new(400, "invalid_parameter", words)
    }

    /// The fields the set is asked for by, as a refusal says them: "`language`", "`locale` and `voice`", "`model`".
    pub fn fields(&self) -> &'static str {
        match self {
            Self::Language(_) => "`language`",
            Self::Voice { .. } => "`locale` and `voice`",
            Self::Model(_) => "`model`",
        }
    }

    /// The set of `engine` in words, as a refusal and a job's title name it.
    pub fn words(&self, engine: &str) -> String {
        match self {
            Self::Language(language) => format!("{engine} {language}"),
            Self::Voice { locale, voice } => format!("{engine} voice {voice} of {locale}"),
            Self::Model(model) => format!("{engine} {model}"),
        }
    }

    /// The set of `engine` as the answers, the job and the journal say it.
    pub fn said(&self, engine: &str) -> Value {
        match self {
            Self::Language(language) => json!({"engine": engine, "language": language}),
            Self::Voice { locale, voice } => json!({"engine": engine, "locale": locale, "voice": voice}),
            Self::Model(model) => json!({"engine": engine, "model": model}),
        }
    }
}

/// An import an agent asks for: the store it lands in, the engine whose table is read, and the set — none where the request named none,
/// which is refused once the table says what there is to name (`WeightsSet::unnamed`).
pub struct WeightsAsk {
    /// The store's ID, the grant's target.
    pub store: String,
    /// The engine, as the request names it.
    pub engine: String,
    /// The set; none where the request named none.
    pub set: Option<WeightsSet>,
}

impl WeightsAsk {
    const FIELDS: [&'static str; 6] = ["storeId", "engine", "language", "locale", "voice", "model"];

    /// The words of a body's field: absent, or a word that is not empty.
    fn word(said: &Map<String, Value>, key: &str) -> Result<Option<String>, ModelRefusal> {
        match said.get(key) {
            None => Ok(None),
            Some(Value::String(text)) if !text.trim().is_empty() => Ok(Some(text.trim().to_string())),
            Some(_) => {
                Err(ModelRefusal::new(400, "invalid_parameter", format!("{key} is a word, as engine_weights_files names it")))
            }
        }
    }

    /// The body, its shape checked before any grant is read: the store, the engine, and at most one set.
    pub fn read(body: &Value) -> Result<Self, ModelRefusal> {
        let invalid = |words: String| ModelRefusal::new(400, "invalid_parameter", words);
        let said = body.as_object().ok_or_else(|| invalid("Expected an object".to_string()))?;
        if let Some(unknown) = said.keys().find(|key| !Self::FIELDS.contains(&key.as_str())) {
            return Err(invalid(format!("unknown field: {unknown}")));
        }
        let store = said.get("storeId").ok_or_else(|| invalid("storeId is required".to_string()))?;
        let store = AgentRequest::resource_id(store, "storeId").map_err(|error| invalid(error.message))?;
        let engine = Self::word(said, "engine")?.ok_or_else(|| invalid("engine is required".to_string()))?;
        let set = WeightsSet::read(
            Self::word(said, "language")?,
            Self::word(said, "locale")?,
            Self::word(said, "voice")?,
            Self::word(said, "model")?,
        )?;
        Ok(Self { store, engine, set })
    }

    /// The grant's target.
    pub fn target(&self) -> Value {
        json!({"storeId": self.store})
    }

    /// The table of the engine the import names, refused while nobody added the engine to the caravan (#523): a person agrees to its
    /// licence, and reads the licence of its weights beside it, when they add it on /engines, and an import of its weights comes after
    /// that. Added is what the set of added engines says, the set an install reads (`EngineAdds`).
    pub fn added_engine_table(&self, app: &App) -> Result<WeightsTable, ModelRefusal> {
        let table = WeightsTable::of(app, &self.engine)?;
        match app.admin.read(|doc| EngineAdds::is_added(doc, table.engine())) {
            Ok(true) => Ok(table),
            Ok(false) => {
                let words = format!(
                    "{} is not added to the caravan: a person adds it on /engines first — the licence of its weights is agreed to there",
                    table.engine()
                );
                Err(ModelRefusal::new(409, "engine_not_added", words))
            }
            Err(unread) => Err(ModelRefusal::new(unread.status, "operation_failed", unread.message)),
        }
    }

    /// What the journal keeps of the request: the store, the engine, the set as it names it (the language, the locale and the voice, or
    /// the model), and how many files the set has where the table was read that far.
    pub fn journalled(&self, files: Option<usize>) -> Value {
        let mut out = json!({"storeId": self.store, "engine": self.engine});
        if let (Value::Object(out), Some(Value::Object(set))) = (&mut out, self.set.as_ref().map(|set| set.said(&self.engine))) {
            out.extend(set);
        }
        if let (Value::Object(out), Some(files)) = (&mut out, files) {
            out.insert("files".to_string(), json!(files));
        }
        out
    }
}
