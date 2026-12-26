//! The key of one making of an engine ID's row (`rowId`, #714). The caravan gives a freed number to the next new row (#708), and the
//! revisions of a new row's adapter start at 1 again: by its number alone, a row made again is the row that left. A request that
//! continues work on a row — an edit, an adapter's revision or its review, a choice of commands — names the key it was shown, and the
//! caravan refuses it with 409 when the row of that number is another making.

use super::EngineIdRow;
use net::Randomness;
use rules::AppError;
use serde_json::{Map, Value};

/// Which making of a row it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKey {
    /// Given at the row's making: `r-` and 16 lowercase hex digits, stored as `rowId`.
    Given(String),
    /// A row made before keys, or by a caravan that does not keep them (a rollback drops `rowId`): read as `legacy-<number>`, never
    /// stored. A row made with a key never reads so, so the two cannot meet.
    Legacy,
}

impl RowKey {
    /// The field of a stored row, and of the bodies that name it.
    pub const FIELD: &'static str = "rowId";
    const PREFIX: &'static str = "r-";
    const LEGACY: &'static str = "legacy-";
    const BYTES: usize = 8;

    /// The key the request for a new row gives it, drawn as `fresh` draws one; `None` where it gives none. A browser whose connection
    /// closed with no answer says the request again by itself, and by the key it is one row and not two (#772).
    pub(super) fn of_new(body: &Value) -> Result<Option<Self>, AppError> {
        match body.get(Self::FIELD) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(key)) if Self::holds(key) => Ok(Some(Self::Given(key.clone()))),
            Some(_) => Err(AppError::new(format!(
                "{} of a new engine id must be {} and {} lowercase hex digits",
                Self::FIELD,
                Self::PREFIX,
                Self::BYTES * 2
            ))),
        }
    }

    /// A key no row had: 8 random bytes of the system. What matters of a key is its form and that it differs from every key before it,
    /// and a stand-in that counts would hand a reissued number the key it had before a rollback.
    pub fn fresh() -> Result<Self, AppError> {
        let bytes = Randomness::bytes(Self::BYTES)
            .ok_or_else(|| AppError::with_status("the system gave no randomness for an engine id's key", 500))?;
        Ok(Self::Given(format!("{}{}", Self::PREFIX, bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>())))
    }

    /// The key of `number`'s row as a list and a refusal say it.
    pub fn word(&self, number: &str) -> String {
        match self {
            Self::Given(key) => key.clone(),
            Self::Legacy => format!("{}{number}", Self::LEGACY),
        }
    }

    /// The key a stored row keeps: none for an old row; one of another form makes the table unreadable, as any field of it does.
    pub(super) fn read_stored(raw: Option<&Value>) -> Result<Self, String> {
        match raw {
            None => Ok(Self::Legacy),
            Some(Value::String(key)) if Self::holds(key) => Ok(Self::Given(key.clone())),
            Some(_) => Err(format!("{} is not a key of a row", Self::FIELD)),
        }
    }

    /// Writes the key into a stored row: only a given one.
    pub(super) fn store(&self, row: &mut Map<String, Value>) {
        if let Self::Given(key) = self {
            row.insert(Self::FIELD.to_string(), Value::String(key.clone()));
        }
    }

    fn holds(key: &str) -> bool {
        key.strip_prefix(Self::PREFIX).is_some_and(|hex| {
            hex.len() == Self::BYTES * 2 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
    }

    /// Whether `body` may continue work on `row`: a body that names no key may, as before keys (an edit, an adapter's revision); one
    /// that names another refuses with 409 and changes nothing. `required` for the requests that came only after keys: their key is
    /// asked (400 without it).
    pub fn check(row: &EngineIdRow, body: &Value, required: bool) -> Result<(), AppError> {
        Self::check_said(row, Self::FIELD, body.get(Self::FIELD), required)
    }

    /// `check` of the key a body says in `field` (`fromRowId`, the key of a source).
    pub fn check_said(row: &EngineIdRow, field: &str, said: Option<&Value>, required: bool) -> Result<(), AppError> {
        let said = match said {
            None | Some(Value::Null) if required => return Err(AppError::new(format!("{field} is required"))),
            None | Some(Value::Null) => return Ok(()),
            Some(Value::String(key)) => key,
            Some(_) => return Err(AppError::new(format!("{field} must be text"))),
        };
        if *said == row.row_id() {
            return Ok(());
        }
        // The key the row has now is not said: a caller that took it from a refusal would continue the other row unseen.
        Err(AppError::with_status(format!("engine id {} was made again since it was shown: open it again", row.number), 409))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
