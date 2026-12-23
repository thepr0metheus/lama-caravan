//! Which row of each pool takes its next request: what Routing marks with a triangle before the request comes (issue #754).
//!
//! The proxy chooses the row of a request, so it says the order one would go in, with a word on every row (`nextRows` of its state file,
//! `rust/crates/proxy/src/next_rows.rs`). Two rows of that order it cannot tell from the rest, and the controller can: a model of a machine
//! that went silent, which a request tries in vain and leaves, and a model no card of its group takes, which its group refuses once a request
//! asks for it. They are passed over here, and nothing else is: the rule stays the proxy's.

use crate::app::App;
use crate::fleet::on_demand::OnDemandSwitch;
use rules::{Coerce, EntrySocket, OnDemandMark, OnDemandState};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

/// The outputs whose rows a request passes over by what only the controller knows, each with the word on it.
pub struct NextRow {
    passed: BTreeMap<String, &'static str>,
}

impl NextRow {
    /// No card of its group takes the model.
    const NO_CARD: &'static str = "no_card";
    /// Its machine does not report.
    const SILENT: &'static str = "machine_silent";
    /// The proxy's word on a row whose account's limit was never read.
    const UNREAD: &'static str = "unread";

    /// What the board knows now: the outputs of `routers` as they follow it, and the machines of `hosts` with whether each reports.
    pub fn of(app: &App, routers: Option<&Value>, hosts: &[Value]) -> Self {
        // A machine not heard since this controller started may be on its way for as long as a last report speaks, and no longer.
        let unheard = app.now() - app.services.since() > app.paths.host_report_ttl as f64;
        let quiet = |host: &&Value| match host.get("state").and_then(Value::as_str) {
            Some("stale") => true,
            Some("waiting") => unheard,
            _ => false,
        };
        let silent: BTreeSet<String> = hosts.iter().filter(quiet).map(|host| Coerce::text(host.get("id"))).collect();
        let nowhere = OnDemandSwitch::of(app).nowhere();
        let mut passed = BTreeMap::new();
        for router in routers.and_then(Value::as_array).into_iter().flatten() {
            for output in router.get("outputs").and_then(Value::as_array).into_iter().flatten() {
                let id = Coerce::text(output.get("id"));
                // One off the card is waited for: its group decides nothing without a report, and refuses nothing either.
                let waited = || OnDemandMark::read(output).is_some_and(|mark| mark.state == OnDemandState::Held);
                if nowhere.contains(&id) {
                    passed.insert(id, Self::NO_CARD);
                } else if silent.contains(&Coerce::text(output.get("hostId"))) && !waited() {
                    passed.insert(id, Self::SILENT);
                }
            }
        }
        Self { passed }
    }

    /// The answer of each of `pools`, by its id: `row` with its `stepId`, `nobody`, or `unknown` and `why`; and the word on every row
    /// (`reasons`), of the same moment. `state` is the proxy's file: one written too long ago says nothing.
    pub fn answers(&self, pools: &Value, state: Option<&Value>, now: f64) -> Value {
        let written = |state: &&Value| state.get("time").and_then(Coerce::float);
        let alive = state.filter(|state| written(state).is_some_and(|at| now - at <= EntrySocket::STALE_SECONDS));
        let answers = pools.as_array().into_iter().flatten().map(|pool| {
            let id = Coerce::text(pool.get("id"));
            let said = alive.map(|state| state.get("nextRows").and_then(|next| next.get(&id)));
            let answer = match said {
                None => json!({"answer": "unknown", "why": "proxy_silent"}),
                Some(None) => json!({"answer": "unknown", "why": "not_counted"}),
                Some(Some(rows)) => self.answer(pool, rows),
            };
            (id, answer)
        });
        Value::Object(answers.collect())
    }

    fn answer(&self, pool: &Value, rows: &Value) -> Value {
        let mut reasons = Coerce::fields(rows.get("reasons").unwrap_or(&Value::Null));
        let mut order: Vec<String> = Coerce::list(rows.get("order")).iter().map(|id| Coerce::text(Some(id))).collect();
        for step in pool.get("steps").and_then(Value::as_array).into_iter().flatten() {
            let (id, output) = (Coerce::text(step.get("id")), Coerce::text(step.get("output")));
            if let Some(word) = self.passed.get(&output).filter(|_| order.contains(&id)) {
                order.retain(|row| *row != id);
                reasons.insert(id, json!(word));
            }
        }
        let mut answer = match order.first() {
            None => json!({"answer": "nobody"}),
            Some(id) if reasons.get(id).and_then(Value::as_str) == Some(Self::UNREAD) => {
                json!({"answer": "unknown", "why": "limit_unread", "stepId": id})
            }
            Some(id) => json!({"answer": "row", "stepId": id}),
        };
        Coerce::put(&mut answer, "reasons", Value::Object(reasons));
        answer
    }
}
