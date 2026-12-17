//! The maker's sets as the launch sets keep them: by model folder, its maker's numbers as values by alias ID (#651, plan B7).
//!
//! The maker's table says llama.cpp's flags (`ModelDefaults`), and a set says values by alias ID. Which alias a flag is depends on the
//! engine ID: each ID has commands of its own, and a new ID has none (the owner's word of 2026-12-08). So the flags are placed by the one
//! rule of advice (`AdvicePlaces`) on the ID a new llama.cpp build gets — the first ID of llama.cpp, as a save that names no ID keeps a
//! build. A flag no alias there takes is not a value of the set, and is named (`skipped`). A set's value is typed by its alias's
//! template, as the sets keep a number: `1.0` stays `1.0`, `0` stays `0`.

use crate::domain::aliases::{AdvicePlaces, AliasRecord, AliasTemplate, Aliases, BuildValue};
use crate::domain::engine_ids::EngineIds;
use crate::domain::runner::RunnerRegistry;
use crate::models::defaults::ModelDefaults;
use crate::store::base::Document;
use rules::AppError;
use serde_json::{Map, Number, Value, json};

/// The maker's sets of every folder the table names, on one engine ID.
pub struct MakerSets {
    /// The engine ID the flags were placed on; none where llama.cpp has no ID.
    engine_id: Option<String>,
    /// By folder, the values its flags give, by alias ID; a folder whose flags give none is not here.
    values: Map<String, Value>,
    /// By folder, the flags no alias of the ID takes, with why (`UnplacedAdvice::json`).
    skipped: Map<String, Value>,
}

impl MakerSets {
    /// The maker's sets on the ID a new llama.cpp build gets.
    pub fn of(doc: &Document, registry: &RunnerRegistry) -> Result<Self, AppError> {
        let first = EngineIds::first_of_engine(doc, registry, RunnerRegistry::DEFAULT)?;
        match first {
            Some(row) => Self::on(doc, registry, &row.number),
            None => Ok(Self { engine_id: None, values: Map::new(), skipped: Map::new() }),
        }
    }

    /// The maker's sets on engine ID `engine_id`.
    pub fn on(doc: &Document, registry: &RunnerRegistry, engine_id: &str) -> Result<Self, AppError> {
        let (aliases, _) = Aliases::rows(doc, registry)?;
        let mut values = Map::new();
        let mut skipped = Map::new();
        for folder in ModelDefaults::folders() {
            let places = AdvicePlaces::new(&aliases, engine_id, &ModelDefaults::advice(folder));
            let said: Map<String, Value> = places
                .placed()
                .iter()
                .filter_map(|(id, value)| {
                    let alias = aliases.iter().find(|alias| alias.id == *id)?;
                    Some((id.clone(), Self::typed(alias, value)))
                })
                .collect();
            if !said.is_empty() {
                values.insert(folder.to_string(), Value::Object(said));
            }
            if !places.unplaced().is_empty() {
                skipped.insert(folder.to_string(), json!(places.unplaced().iter().map(|one| one.json()).collect::<Vec<_>>()));
            }
        }
        Ok(Self { engine_id: Some(engine_id.to_string()), values, skipped })
    }

    /// A value as a set keeps it: a switch true or false, a number of a number's alias a number, any other word a word.
    fn typed(alias: &AliasRecord, value: &BuildValue) -> Value {
        match (value, &alias.template) {
            (BuildValue::Switch(on), _) => json!(on),
            (BuildValue::Placed(_), _) => value.json(),
            (BuildValue::Word(word), AliasTemplate::Number { .. }) => match word.parse::<i64>() {
                Ok(whole) => json!(whole),
                // A word the template took is a number; one no float reads stays the word, and the set's check names it.
                Err(_) => word.parse::<f64>().ok().and_then(Number::from_f64).map_or_else(|| json!(word), Value::Number),
            },
            (BuildValue::Word(word), _) => json!(word),
        }
    }

    /// The values the maker's flags give folder `model`; none where they give none.
    pub fn values_of(&self, model: &str) -> Option<&Value> {
        self.values.get(model)
    }

    /// Every folder's values.
    pub fn values(&self) -> &Map<String, Value> {
        &self.values
    }

    /// As the answer of the launch sets says them: `makerNow` the values by folder, `makerEngineId` the ID they were placed on (null
    /// where llama.cpp has none), `makerSkipped` by folder the flags no alias of it takes.
    pub fn answer(&self) -> (Value, Value, Value) {
        (Value::Object(self.values.clone()), json!(self.engine_id), Value::Object(self.skipped.clone()))
    }
}
