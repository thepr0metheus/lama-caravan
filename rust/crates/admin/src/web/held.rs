//! What an exchange holds for the journal of actions until its answer has gone (issue #488).

use super::journal::Journalled;
use rules::Coerce;
use serde_json::{Value, json};

/// What the journal of actions keeps of one exchange: what the route was given, and what it answered. Both are needed because many of
/// these routes answer 200 with `ok: false`: only the answer says whether the action went (issue #488).
#[derive(Debug, Default)]
pub struct Held {
    /// The moment the request was asked: the journal's record is dated then, not when the answer was written — a job the request
    /// started may have changed the clock, and its seconds are not the request's.
    pub at: i64,
    /// Only the public target of the request.
    pub target: Value,
    /// The status of the answer, where an answer started.
    pub status: Option<u16>,
    /// Only the outcome fields of a JSON answer.
    pub answer: Option<Value>,
}

impl Held {
    /// Only the outcome of an answer is recorded: whether it went, its job, and a refusal in one word — never a route's diagnostic.
    pub(crate) fn capture(&mut self, payload: &Value) {
        let mut public = json!({});
        for key in ["ok", "jobId"] {
            if let Some(field) = payload.get(key) {
                Coerce::put(&mut public, key, field.clone());
            }
        }
        if payload.get("error").is_some_and(|error| !error.is_null()) {
            Coerce::put(&mut public, "error", Journalled::refusal(&self.target));
        }
        self.answer = Some(public);
    }
}
