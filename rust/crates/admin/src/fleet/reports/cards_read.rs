//! When a machine read its cards for a report (issue #751), by its own clock: after its runs, so what a run it calls ready holds is in the
//! figures. No word at all from a scout of before, which said figures of up to 10 s ago as those of now. Beside it the moment of the report itself
//! (#755): one it names that is later is of its clock before somebody set it back.

use rules::Coerce;
use serde_json::{Value, json};

/// The moment, as a report, a machine's state and its record say it.
pub struct CardsRead;

impl CardsRead {
    /// The field.
    pub const FIELD: &'static str = "gpusReadAt";
    /// The field of the report's own moment.
    const SAID: &'static str = "time";

    /// When the cards of `said` were read; none where it says no moment.
    pub fn of(said: &Value) -> Option<i64> {
        said.get(Self::FIELD).and_then(Value::as_i64)
    }

    /// When `said` itself was made, by the same clock.
    pub fn said_at(said: &Value) -> Option<i64> {
        said.get(Self::SAID).and_then(Value::as_i64)
    }

    /// The `record` of a report with the two moments its `payload` says; none of a scout that does not say the first.
    pub(super) fn with(mut record: Value, payload: &Value) -> Value {
        if let Some(at) = Self::of(payload) {
            Coerce::put(&mut record, Self::FIELD, json!(at));
            Coerce::put(&mut record, Self::SAID, json!(Self::said_at(payload)));
        }
        record
    }
}
