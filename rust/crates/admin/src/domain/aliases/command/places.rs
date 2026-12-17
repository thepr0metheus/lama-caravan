//! Complete alternatives for file and part commands (#659). The base command remains the launch command.
use super::{AliasCommand, AliasCommandRule};
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

impl AliasCommandRule {
    /// Base commands keep their existing wire format. The place editor also needs the exact ID and field.
    pub(super) fn place_error(error: AppError, id: &str, field: &str, key: &'static str) -> AppError {
        if field.starts_with("places.") { error.said(key, [("id", id), ("field", field)]) } else { error }
    }

    pub(super) fn places(
        raw: &Value,
        engine_id: &str,
        needs_value: Option<bool>,
    ) -> Result<BTreeMap<String, Vec<String>>, AppError> {
        const PLACES: [&str; 3] = ["card", "ram", "ssd"];
        let obj = raw
            .as_object()
            .filter(|obj| obj.len() == PLACES.len() && PLACES.iter().all(|p| obj.contains_key(*p)))
            .ok_or_else(|| {
                AppError::new(format!("{engine_id}: places requires exactly card, ram and ssd"))
                    .said("paramsPlaceShape", [("id", engine_id)])
            })?;
        let mut places = BTreeMap::new();
        for (place, list) in obj {
            let field = format!("places.{place}");
            let words = Self::read_word_list(Some(list), engine_id, &field, true, needs_value)?;
            for word in &words {
                // A computed flag name could hide a service flag from flag_of.
                if word.starts_with('-') && word.split('=').next().is_some_and(|name| name.contains('{')) {
                    return Err(AppError::new(format!("{engine_id}: variable flag in {field}"))
                        .said("paramsPlaceName", [("id", engine_id), ("field", &field), ("word", word)]));
                }
                let mut literal = word.replace("{v}", "_").replace("{layers}", "_");
                if place == "card" {
                    literal = literal.replace("{card}", "_");
                }
                if literal.contains(['{', '}']) {
                    return Err(AppError::new(format!("{engine_id}: invalid placeholder in {field}: {word}"))
                        .said("paramsPlaceVariable", [("id", engine_id), ("field", &field), ("word", word)]));
                }
            }
            places.insert(place.clone(), words);
        }
        Ok(places)
    }
}

impl AliasCommand {
    /// Validate new alternatives on write; old rows must stay visible for repair.
    pub(crate) fn check_places(&self, role: Option<rules::AliasRole>, engine: &str) -> Result<(), AppError> {
        if role == Some(rules::AliasRole::LazyMode)
            && let Self::Placed { places, .. } = self
        {
            for (place, words) in places {
                crate::domain::runner::LazyTable::check_command(engine, place, words)?;
            }
        }
        Ok(())
    }

    pub(super) fn reserved_error(&self, engine_id: &str, flag: &str, who: &str) -> AppError {
        let error = AppError::new(format!("{engine_id}: flag {flag} is reserved by Caravan for {who}"));
        if let AliasCommand::Placed { places, .. } = self
            && let Some((place, _)) =
                places.iter().find(|(_, words)| words.iter().any(|word| AliasCommandRule::flag_of(word) == Some(flag)))
        {
            return error.said(
                "paramsPlaceReserved",
                [("id", engine_id), ("field", &format!("places.{place}")), ("flag", flag), ("engine", who)],
            );
        }
        error
    }

    pub(super) fn place_examples(places: &BTreeMap<String, Vec<String>>, sample: &str) -> Value {
        let mut lines = Map::new();
        for (place, tokens) in places {
            if tokens.is_empty() {
                lines.insert(place.clone(), json!({"supported": false}));
                continue;
            }
            // Substitute the file last: braces in a path are data.
            let rendered: Vec<_> =
                tokens.iter().map(|w| w.replace("{card}", "1").replace("{layers}", "32").replace("{v}", sample)).collect();
            let mut line = json!({"supported": true, "words": rendered, "line": Self::join_shell(&rendered)});
            if place == "card" {
                Coerce::put(&mut line, "namesCard", json!(tokens.iter().any(|w| w.contains("{card}"))));
            }
            lines.insert(place.clone(), line);
        }
        Value::Object(lines)
    }
}
