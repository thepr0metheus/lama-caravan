//! Shared storage keys and input checks for aliases, groups and launch sets.
use crate::store::base::{Document, Store};
use rules::AppError;
use serde_json::{Value, json};

/// Common checks before changing a record.
pub struct ParamEntries;

impl ParamEntries {
    /// Missing JSON fields stay null so validation can name the missing or invalid fact.
    pub fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
        value.get(key).unwrap_or(&Value::Null)
    }

    /// Validate a value by the alias template, without coercing a string into a number.
    pub fn valid(kind: &Value, value: &Value) -> bool {
        if kind.pointer("/alternative/value").is_some_and(|word| word == value) {
            return true;
        }
        match kind.get("type").and_then(Value::as_str) {
            Some("number" | "integer") => value.as_f64().is_some_and(|n| {
                n.is_finite()
                    && (Self::at(kind, "type") != "integer" || n.fract() == 0.0)
                    && kind.get("min").and_then(Value::as_f64).is_none_or(|min| n >= min)
                    && kind.get("max").and_then(Value::as_f64).is_none_or(|max| n <= max)
            }),
            Some("boolean") => value.is_boolean(),
            Some("text") => value.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 160 && !s.chars().any(char::is_control)),
            _ => false,
        }
    }

    /// A config word, in the same representation as CellForm.
    pub fn word(value: &Value) -> String {
        match value {
            Value::String(s) => s.clone(),
            Value::Bool(b) => if *b { "1" } else { "0" }.into(),
            _ => value.to_string(),
        }
    }

    /// A malformed section must be repaired explicitly, never overwritten by Store::section.
    pub fn section<'a>(doc: &'a mut Document, key: &str) -> Result<&'a mut serde_json::Map<String, Value>, AppError> {
        if doc.get(key).is_some_and(|value| !value.is_object()) {
            return Err(AppError::new(format!("stored {key} is unreadable")));
        }
        Ok(Store::section(doc, key, &[]))
    }

    /// Identifiers are data keys, never paths.
    pub fn id(id: &str) -> Result<(), AppError> {
        if id.is_empty() || id.len() > 80 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(AppError::new("id must contain 1-80 letters, digits or hyphens"));
        }
        Ok(())
    }

    /// Human text keeps its language, with a bounded length and no controls.
    pub fn text(value: &Value, field: &str, max: usize) -> Result<String, AppError> {
        let s = value.get(field).and_then(Value::as_str).ok_or_else(|| AppError::new(format!("{field} must be text")))?;
        if s.trim() != s || s.is_empty() || s.chars().count() > max || s.chars().any(char::is_control) {
            return Err(AppError::new(format!(
                "{field} must contain 1-{max} characters without controls or surrounding whitespace"
            )));
        }
        Ok(s.into())
    }

    /// Last checked llama.cpp help, explicitly labelled by callers as a fallback, never this host's report.
    pub fn fallback() -> Value {
        let mut flags: Vec<&str> = include_str!("../../../../../contract/llama-server-help.txt")
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| s.starts_with("--"))
            .collect();
        flags.sort_unstable();
        flags.dedup();
        json!({"source": "last-checked", "flags": flags})
    }
}
