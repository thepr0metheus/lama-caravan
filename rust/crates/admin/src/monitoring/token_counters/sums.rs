//! One answer of the token counters: a sum of the stored rows of a day, a provider or a model (issue #184).
//!
//! The figures are `Option` here on purpose. A row that names no figure measured nothing — a whisper or a TTS request, an engine
//! that answers with neither timings nor usage — and a sum of such rows has nothing to say, which is a different fact from a sum of
//! zero tokens. The page turns the first into words and the second into a nought.

use serde_json::{Map, Value, json};

/// A sum of rows: requests always, and each token figure only where some row of the group measured it — so a group whose answers never
/// stated tokens has no figure to answer with, which is what the page turns into words rather than into a zero.
#[derive(Clone, Default)]
pub struct Sums {
    requests: i64,
    generated: Option<i64>,
    prompt: Option<i64>,
    cached: Option<i64>,
}

impl Sums {
    /// Takes one stored row into the sum. A figure the row does not hold measured nothing.
    pub fn add(&mut self, row: &Map<String, Value>) {
        // absent-ok: `requests` is written for every tally (`Self::place`); a row of a foreign shape counts no request.
        self.requests += row.get("requests").and_then(Value::as_i64).unwrap_or_default();
        for (word, held) in [("generated", &mut self.generated), ("prompt", &mut self.prompt), ("cached", &mut self.cached)] {
            if let Some(said) = row.get(word).and_then(Value::as_i64) {
                // absent-ok: a figure none of the rows held is none of them.
                *held = Some(held.unwrap_or_default() + said);
            }
        }
    }

    /// Takes another sum into this one: a total of sums answers the way a sum of the same rows would.
    pub fn merge(&mut self, other: &Self) {
        self.requests += other.requests;
        for (held, said) in
            [(&mut self.generated, other.generated), (&mut self.prompt, other.prompt), (&mut self.cached, other.cached)]
        {
            if let Some(said) = said {
                // absent-ok: as in `add` — nothing held yet is nothing held.
                *held = Some(held.unwrap_or_default() + said);
            }
        }
    }

    /// The sum as an answer: what some row measured is a number, what none ever measured is not there at all.
    pub fn json(&self) -> Value {
        Value::Object(self.map())
    }

    /// The same answer as fields, for an answer that carries more than the sum: a day of the window says which day it is as well.
    pub fn map(&self) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert("requests".to_string(), json!(self.requests));
        for (word, held) in [("generated", self.generated), ("prompt", self.prompt), ("cached", self.cached)] {
            if let Some(said) = held {
                out.insert(word.to_string(), json!(said));
            }
        }
        out
    }

    /// What to order rows by: what was written, so the models that worked stand first.
    pub fn weight(&self) -> i64 {
        // absent-ok: a model that never stated its tokens has written nothing anyone knows of, and stands after those that did.
        self.generated.unwrap_or_default()
    }
}
