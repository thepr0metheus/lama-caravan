//! The notes of an alias's values (`valueNotes`, issue #692): rows `{value, note}` in the order a person or an agent wrote them, kept at
//! the alias, one note to a value for every engine ID. A number, a file or a text row is a hint the value rules of the template accept;
//! a switch has the two values `on` and `off` (the keys of its command); a list row names a variant whose words live in
//! `commands[E].choices`. An alias nobody wrote a note for has no field at all.

use super::AliasTemplate;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// One row: a value and the words that say what it is for (empty for a hint nobody explained).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueNote {
    /// The value as the build form takes it: a number word, a path, a text, a variant, or `on`/`off`.
    pub value: String,
    /// What the value is good for, trimmed, `\n` for a line break.
    pub note: String,
}

/// The rows of one alias, in order. No row means no note: the stored record has no `valueNotes` then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueNotes {
    rows: Vec<ValueNote>,
}

impl ValueNotes {
    const ROWS_MAX: usize = 64;
    const NOTE_MAX: usize = 400;
    const WORD_MAX: usize = 80;
    /// The values of a switch, as `AliasCommand::Switch` names its two branches.
    const SWITCH: [&'static str; 2] = ["on", "off"];

    /// An alias with no note.
    pub fn none() -> Self {
        Self { rows: Vec::new() }
    }

    /// Whether no row says anything.
    pub fn is_none(&self) -> bool {
        self.rows.is_empty()
    }

    /// Read the field of a draft or of a stored row and check every value by the rule of `template`. An absent or `null` field is no note.
    /// A list or a switch keeps only the rows that say something: its values are named elsewhere, and a row of no words adds nothing.
    pub fn read(raw: Option<&Value>, template: &AliasTemplate) -> Result<Self, AppError> {
        let Some(raw) = raw.filter(|raw| !raw.is_null()) else {
            return Ok(Self::none());
        };
        let list = raw.as_array().ok_or_else(|| AppError::new("valueNotes must be a list of rows"))?;
        if list.len() > Self::ROWS_MAX {
            return Err(AppError::new(format!("valueNotes can have at most {} rows", Self::ROWS_MAX)));
        }
        let mut rows: Vec<ValueNote> = Vec::with_capacity(list.len());
        for item in list {
            let row = Self::read_row(item, template)?;
            if rows.iter().any(|seen| seen.value == row.value) {
                return Err(AppError::new(format!("value {:?} is listed twice in valueNotes", row.value)));
            }
            rows.push(row);
        }
        if matches!(template, AliasTemplate::List | AliasTemplate::Boolean) {
            rows.retain(|row| !row.note.is_empty());
        }
        Ok(Self { rows })
    }

    /// The notes a save leaves: the field when it came (an empty list clears), else what the alias had. A writer that does not know the field —
    /// an old client, an agent that left it out — must not wipe the words of the owner. What is kept goes through `read` again, so a row the
    /// bounds of the alias moved away from is refused with its key and never stored as a row nobody can read. A value of another kind has no
    /// rows to keep.
    pub fn resolve(
        raw: Option<&Value>,
        previous: Option<(&AliasTemplate, &Self)>,
        template: &AliasTemplate,
    ) -> Result<Self, AppError> {
        if raw.is_some_and(|raw| !raw.is_null()) {
            return Self::read(raw, template);
        }
        match previous {
            Some((was, notes)) if std::mem::discriminant(was) == std::mem::discriminant(template) => {
                Self::read(Some(&notes.json()), template)
            }
            _ => Ok(Self::none()),
        }
    }

    fn read_row(item: &Value, template: &AliasTemplate) -> Result<ValueNote, AppError> {
        let row = item.as_object().ok_or_else(|| AppError::new("each valueNotes row must be an object"))?;
        if row.keys().any(|key| key != "value" && key != "note") {
            return Err(AppError::new("unknown field in a valueNotes row: a row has value and note"));
        }
        let word = row.get("value").and_then(Value::as_str).ok_or_else(|| AppError::new("valueNotes value must be text"))?;
        let value = Self::check_value(word, template)?;
        let note = match row.get("note").filter(|note| !note.is_null()) {
            None => String::new(),
            Some(note) => Self::clean_note(note.as_str().ok_or_else(|| AppError::new("valueNotes note must be text"))?)?,
        };
        Ok(ValueNote { value, note })
    }

    /// The value by the rule its template gives a value: the bounds of a number, the endings of a file, the length of a text.
    fn check_value(word: &str, template: &AliasTemplate) -> Result<String, AppError> {
        match template {
            AliasTemplate::Number { .. } | AliasTemplate::File { .. } | AliasTemplate::Text => {
                template.check_input(&json!(word), None)?;
                Ok(word.to_string())
            }
            AliasTemplate::Boolean => {
                if Self::SWITCH.contains(&word) {
                    Ok(word.to_string())
                } else {
                    Err(AppError::new(format!("a switch has the values on and off, not {word:?}"))
                        .said("bvNotSwitch", std::iter::empty::<(&str, &str)>()))
                }
            }
            AliasTemplate::List => {
                let trimmed = Coerce::strip(word);
                if trimmed.is_empty() || trimmed.chars().count() > Self::WORD_MAX || trimmed.chars().any(char::is_control) {
                    return Err(AppError::new(format!(
                        "a list value in valueNotes must be 1–{} characters without control characters",
                        Self::WORD_MAX
                    )));
                }
                Ok(trimmed.to_string())
            }
        }
    }

    fn clean_note(text: &str) -> Result<String, AppError> {
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        if normalized.chars().any(|c| c != '\n' && c.is_control()) {
            return Err(AppError::new("a valueNotes note cannot contain control characters other than newlines"));
        }
        let trimmed = normalized.trim();
        if trimmed.chars().count() > Self::NOTE_MAX {
            return Err(AppError::new(format!("a valueNotes note must be at most {} characters", Self::NOTE_MAX)));
        }
        Ok(trimmed.to_string())
    }

    /// The stored field: a list of `{value, note}` rows, in order.
    pub fn json(&self) -> Value {
        Value::Array(self.rows.iter().map(|row| json!({"value": row.value, "note": row.note})).collect())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
