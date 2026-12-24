//! Which version of a stored list or pool a page was shown, and the refusal of a save made from another one.

use net::Sha256;
use rules::{AppError, Coerce, PythonJson};
use serde_json::{Map, Value};

/// The version of a stored value: a digest of what the file holds. Nothing of it stands in the file, so an older release reads the file as
/// it always did.
pub struct Revision;

impl Revision {
    fn sorted(value: &Value) -> Value {
        match value {
            Value::Object(fields) => {
                let mut keys: Vec<&String> = fields.keys().collect();
                keys.sort();
                let out: Map<String, Value> =
                    keys.into_iter().filter_map(|key| fields.get(key).map(|item| (key.clone(), Self::sorted(item)))).collect();
                Value::Object(out)
            }
            Value::Array(items) => Value::Array(items.iter().map(Self::sorted).collect()),
            other => other.clone(),
        }
    }

    /// `json.dumps(value, sort_keys=True, …)`'s digest, the first of it.
    pub fn of(value: Option<&Value>) -> String {
        let text = PythonJson::compact_letters(&Self::sorted(value.unwrap_or(&Value::Null)));
        Coerce::first_letters(&Sha256::of(text.as_bytes()), 16).to_string()
    }
}

/// A change made from an older version than the stored one: refused, nothing is overwritten and nothing is deleted.
pub struct StaleCopy;

impl StaleCopy {
    /// What every such refusal says, and is known by.
    const WORDS: &'static str = "changed since this page read them";

    fn said(what: &str, then: &str) -> AppError {
        AppError::with_status(format!("the {what} {}: {then}", Self::WORDS), 409)
    }

    /// The refusal of a save only a page makes, and makes again by itself.
    pub fn refusal(what: &str) -> AppError {
        Self::said(what, "nothing was saved — the page makes its change again on the current version")
    }

    /// The refusal of a save a script or an agent makes too: nobody makes it again for them.
    pub fn to_make_again(what: &str) -> AppError {
        Self::said(what, "nothing was saved — make the change again on the current version")
    }

    /// The refusal of a deletion a page asked about by what it read: `now` says what it did not know.
    pub fn nothing_deleted(what: &str, now: &str) -> AppError {
        Self::said(what, &format!("nothing was deleted — {now}"))
    }

    /// Whether `seen`, the version the page was shown, is another than `held`'s. None said is no other: a script that names no version
    /// changes what the file holds, whatever it is.
    pub fn is_other(held: Option<&Value>, seen: Option<&Value>) -> bool {
        seen.filter(|seen| Coerce::truthy(Some(*seen))).is_some_and(|seen| Coerce::str_of(Some(seen)) != Revision::of(held))
    }

    /// Whether a refusal is this one: the page takes the board it should have read.
    pub fn is(refusal: &AppError) -> bool {
        refusal.status == 409 && refusal.message.contains(Self::WORDS)
    }
}
