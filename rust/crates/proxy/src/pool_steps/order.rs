//! The order a usual request would go through a pool's rows, told before one comes: what Routing marks with a triangle (issue #754).
//!
//! It is a request's own way and no second rule of it. The rows are judged by the same `rows`, the one to go to is picked by the same `pick`,
//! and one that turns a request away at once is passed over as the request passes it over: it hears no and goes on. Only what a request learns
//! on its way is not learned here: a look asks no provider and no machine, and leaves nothing in the pools' memory.

use super::limits::Limits;
use super::rows::RowState;
use super::{PoolQuestion, PoolSteps};
use rules::{MachineOutput, Policy};
use serde_json::{Map, Value, json};

#[cfg(test)]
mod tests;

/// What a look at a pool says of its rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowsOrder {
    /// The rows a request would go to, one after another, each when the one before it did not answer.
    pub order: Vec<String>,
    /// Every row of the pool, in the pool's order, and the word on it: the ones a request leaves of its decision, and two of a look's own,
    /// `unread` and `turned_away`.
    pub reasons: Vec<(String, &'static str)>,
}

impl RowsOrder {
    /// As the state file says it.
    pub fn as_json(&self) -> Value {
        let reasons: Map<String, Value> = self.reasons.iter().map(|(id, reason)| (id.clone(), json!(reason))).collect();
        json!({"order": self.order, "reasons": reasons})
    }
}

impl PoolSteps {
    /// A row that hears no at once, from its group or from its machine's entry: the request goes on.
    const TURNED_AWAY: &'static str = "turned_away";
    /// The words on a pool's last resorts: a row that may serve now goes first. A fresh-dead output is re-checked only when nothing else fits — no
    /// request is spent on a doubtful cell while a sound one can answer (issue #209) —, and so are asked a provider no connection could be made to
    /// (issue #772) and one that failed a moment ago (issue #787).
    const LAST: [&'static str; 3] = ["probe", Self::UNREACHED, Self::FAILING];

    /// Which of the rows judged a request goes to, by its place among them; none when no row fits.
    pub(super) fn pick(rows: &[RowState], policy: &Policy) -> Option<usize> {
        let first = |fits: &dyn Fn(&RowState) -> bool| rows.iter().position(|row| row.eligible && fits(row));
        let waits = |row: &RowState| policy.queue.yield_sec > 0 && row.reason == "busy";
        first(&|row| row.reason == "ready" || row.reason == Self::UNREAD || waits(row))
            .or_else(|| first(&|row| !Self::LAST.contains(&row.reason)))
            .or_else(|| first(&|_| true))
    }

    /// How a request would go through the rows now. `turns_away`: whether a machine's model refuses one at once. A row whose limit was not read
    /// stands where it would serve: one before it in the order serves whatever is left of that limit.
    pub fn order(&self, ask: &PoolQuestion<'_>, turns_away: &dyn Fn(&MachineOutput) -> bool) -> RowsOrder {
        let judged = self.rows(ask, Limits::Last, self.clock.epoch()).into_iter();
        let refused = |row: &RowState| row.target.as_ref().is_some_and(turns_away);
        let mut left: Vec<RowState> = judged.map(|row| if refused(&row) { row.unfit(Self::TURNED_AWAY) } else { row }).collect();
        let reasons = left.iter().map(|row| (row.step_id.clone(), row.reason)).collect();
        let mut order = Vec::new();
        while let Some(at) = Self::pick(&left, &ask.settings.policy) {
            order.push(left.remove(at).step_id);
        }
        RowsOrder { order, reasons }
    }
}
