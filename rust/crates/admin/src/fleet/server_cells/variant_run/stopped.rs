//! A run with a check's passes that is over by the word of its machine (#778). A report sampled before the stop may come after it (#734): it names the
//! run as it was, up, on its way or fallen, and the slot keeps no run of a check by then. Read as it came, it would make a run of the build's own of it:
//! one that is measured, that says how the build's model loads, or that fell.
//!
//! So the machine's record keeps in the place of that run whose it was, and a late report is read without it. The first younger report takes the word
//! away, for it stands in the record's place. A report that is older still names the run before that one (`Before`), and is read without it too.

use super::before::Before;
use super::{Named, VariantRun};
use crate::fleet::server_cells::AssemblyRuns;
use rules::Coerce;
use serde_json::{Value, json};

/// What the node of a cell says of a check's run that was there last.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct StoppedRun {
    /// This controller's moment of the stop.
    at: i64,
    /// The runs of the build before it, while a report may name them still.
    before: Before,
    /// Its process; none where no report named one.
    process: Option<Named>,
    /// The node of its fall, as the last report before the stop said it; null where it said none.
    fall: Value,
    /// Whether the machine was asked for another run of the build since.
    next: bool,
}

impl StoppedRun {
    /// The field of the node, which no scout says.
    const FIELD: &'static str = "checkStopped";

    pub(super) fn of(node: &Value) -> Option<Self> {
        let said = node.get(Self::FIELD)?;
        let at = said.get("at").and_then(Value::as_i64)?;
        let fall = said.get("fall").cloned().unwrap_or(Value::Null);
        Some(Self { at, before: Before::kept(said), process: Named::kept(said), fall, next: Coerce::truthy(said.get("next")) })
    }

    /// Puts into a machine's `record` that `run` of `cell` stopped at `now`.
    pub(super) fn put(record: &mut Value, cell: &str, run: &VariantRun, now: i64) {
        let said = AssemblyRuns::node(record, cell);
        let fallen = said.filter(|node| VariantRun::marked(node).is_some() && AssemblyRuns::failed(node));
        let fall = fallen.map_or(Value::Null, Before::fall_of);
        let before = if run.is_young(now) { run.before.clone() } else { Before::default() };
        Self { at: now, before, process: run.process, fall, next: false }.write(record, cell);
    }

    /// The machine of `record` is asked for the next run of `cell`: what a report says from now on may be of that one.
    pub(super) fn followed(record: &mut Value, cell: &str) {
        if let Some(stopped) = AssemblyRuns::node(record, cell).and_then(Self::of) {
            Self { next: true, ..stopped }.write(record, cell);
        }
    }

    /// In the place of the check's run. A run of the build's own the record names still, for no report came since, stays named: its end is yet to be heard.
    fn write(&self, record: &mut Value, cell: &str) {
        let own = AssemblyRuns::node(record, cell).filter(|node| VariantRun::marked(node).is_none());
        let mut node = own.cloned().unwrap_or_else(|| json!({"id": cell, "running": false, "phase": ""}));
        let mut said = json!({"at": self.at, "fall": self.fall, "next": self.next, Before::FIELD: self.before.json()});
        Coerce::extend(&mut said, &Named::json(self.process.as_ref()));
        Coerce::put(&mut node, Self::FIELD, said);
        AssemblyRuns::say(record, cell, Some(&node));
    }

    /// Takes out of `report`, heard at `now` after `previous`, the runs that were over before it was sampled.
    pub(super) fn sift(previous: &Value, report: &mut Value, now: i64) {
        for (cell, node) in AssemblyRuns::nodes(previous) {
            let late = |stopped: &Self| AssemblyRuns::node(report, &cell).is_some_and(|said| stopped.is_in(said, now));
            if Self::of(node).as_ref().is_some_and(late) {
                AssemblyRuns::say(report, &cell, Some(node));
            }
        }
    }

    /// Whether `node`, heard at `now`, is of this run. A process says so itself. A fall, or a start with no process yet, says nothing of the kind: it is of
    /// this run until the machine is asked for the next one, and a fall in the very words of this one's after that too.
    fn is_in(&self, node: &Value, now: i64) -> bool {
        if now > self.at + Before::LATE_SECONDS {
            return false;
        }
        if self.before.says(node) {
            return true;
        }
        if AssemblyRuns::failed(node) {
            return !self.next || (!self.fall.is_null() && !AssemblyRuns::newly_failed(Some(&self.fall), node));
        }
        let process = self.process.zip(Named::of(node));
        AssemblyRuns::up(node) && process.map_or(!self.next, |(was, is)| was.is(&is))
    }
}
