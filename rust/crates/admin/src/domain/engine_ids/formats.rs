//! Per-engine-ID weight file extensions (`engineIds.ids[*].weightFormats`, issue #719 step 4).
//!
//! Each engine ID may declare its own list of weight file extensions (e.g. `["strata"]`), independent of other IDs for the same engine.
//! Words are normalized and validated by the single rule of `WeightEndings::word` (#722) so the fleet never holds two rules for one word.

use super::EngineIdRow;
use crate::domain::runner::RunnerRegistry;
use crate::domain::weight_endings::WeightEndings;
use rules::{AppError, Coerce};
use serde_json::{Map, Value};

/// Reader, validator, and collector for per-engine-ID `weightFormats`.
pub(super) struct EngineIdFormats;

impl EngineIdFormats {
    /// Read the optional `weightFormats` array from a stored `engineIds.ids[*]` record.
    pub(super) fn read_stored(raw: Option<&Value>) -> Result<Vec<String>, String> {
        match raw {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::Array(items)) => {
                if items.len() > WeightEndings::MOST {
                    return Err(format!("too many weightFormats ({})", items.len()));
                }
                let mut words = Vec::with_capacity(items.len());
                for item in items {
                    let raw = item.as_str().ok_or_else(|| "weightFormats item is not text".to_string())?;
                    let word = WeightEndings::word(raw).map_err(|err| err.message)?;
                    if !words.contains(&word) {
                        words.push(word);
                    }
                }
                Ok(words)
            }
            Some(_) => Err("weightFormats is not a list".to_string()),
        }
    }

    /// Parse `weightFormats` from a `put` / `preview` request body.
    /// Omitting the key preserves the existing engine ID's list; `null` or `[]` clears it.
    pub(super) fn parse_field(fields: &Map<String, Value>, existing: Option<&EngineIdRow>) -> Result<Vec<String>, AppError> {
        if !fields.contains_key("weightFormats") {
            return Ok(match existing {
                Some(row) => row.weight_formats.clone(),
                None => Vec::new(),
            });
        }
        match fields.get("weightFormats") {
            None | Some(Value::Null) => Ok(Vec::new()),
            Some(Value::Array(rows)) => {
                if rows.len() > WeightEndings::MOST {
                    return Err(AppError::new(format!("at most {} endings, {} were sent", WeightEndings::MOST, rows.len()))
                        .said(
                            "weightEndingsMost",
                            [("most", WeightEndings::MOST.to_string()), ("count", rows.len().to_string())],
                        ));
                }
                let mut words = Vec::with_capacity(rows.len());
                for row in rows {
                    let word = WeightEndings::word(row.as_str().ok_or_else(|| AppError::new("each ending must be a word"))?)?;
                    if !words.contains(&word) {
                        words.push(word);
                    }
                }
                Ok(words)
            }
            Some(_) => Err(AppError::new("weightFormats must be a list of words or null")),
        }
    }

    /// Collect all weight formats declared across every engine ID, deduplicated in tab order.
    pub(super) fn collect(rows: &[EngineIdRow]) -> Vec<String> {
        let mut out = Vec::new();
        for row in rows {
            for word in &row.weight_formats {
                if !out.contains(word) {
                    out.push(word.clone());
                }
            }
        }
        out
    }

    /// Attach weight-ending warnings (`WeightEndings::warnings`, #722) to an engine-ID answer when non-empty.
    /// Omitted when empty so clean responses stay unchanged.
    pub(super) fn attach_warnings(out: &mut Value, words: &[String], runners: &RunnerRegistry) {
        let warnings = WeightEndings::warnings(words, runners);
        if !warnings.is_empty() {
            Coerce::put(out, "warnings", Value::Array(warnings));
        }
    }
}
