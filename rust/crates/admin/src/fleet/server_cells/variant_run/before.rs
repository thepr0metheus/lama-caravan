//! The runs of a build before its machine was asked for one with a check's passes (#778). A report sampled then may come after that asking, and after
//! the machine named the new run too (#734, #781). It names the run of before as it was, and nothing in it says that it is late. Read as it came,
//! another process is there: the record of the check's run would go, and a run with other passes would serve everybody, stopped by nobody.
//!
//! So the record keeps what such a report can say. The processes are those of the record of runs, for a machine names a run no more once it stopped,
//! and it stopped before the asking. Their starts alone would not do: a start is reckoned from when its report came, and a late one has it so much later.

use super::{Named, VariantRun};
use crate::app::App;
use crate::fleet::machine_runs::MachineRuns;
use crate::fleet::server_cells::AssemblyRuns;
use crate::store::topology::Topology;
use rules::Coerce;
use serde_json::{Value, json};

/// The runs of a build its machine named before the one it is asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Before {
    /// The processes, of the ones a report may name still.
    processes: Vec<Named>,
    /// The fall it said last (`fall_of`), where it has a crash note; null where it has none. The next fall in the same words is told from it by the note.
    fall: Value,
}

impl Before {
    /// The field of whoever keeps them.
    pub(super) const FIELD: &'static str = "before";
    /// How much later than it was sampled a report comes: a machine whose models hang sent one 59 s late (issue #781).
    pub(super) const LATE_SECONDS: i64 = 60;

    /// The runs of build `cell`, whose machine is about to be asked for another. The document is let go before the record of runs is asked.
    pub(super) fn now(app: &App, cell: &str) -> Self {
        let said = app.admin.read(|doc| {
            let host = VariantRun::host_of(Topology::slots_in(doc)?.get(cell)?);
            let record = Topology::hosts_in(doc).and_then(|hosts| hosts.get(&host));
            let noted = |node: &&Value| AssemblyRuns::failed(node) && Coerce::truthy(node.get("crash"));
            let fallen = record.and_then(|record| AssemblyRuns::node(record, cell)).filter(noted);
            Some((host, fallen.map_or(Value::Null, Self::fall_of)))
        });
        // absent-ok: a build that is kept no more had no run, and is asked for none.
        let Some((host, fall)) = said else { return Self::default() };
        let runs = MachineRuns::of(app, app.now_whole()).lately(&host, cell, Self::LATE_SECONDS);
        Self { processes: runs.iter().filter_map(|run| Named::known(run.pid, run.from)).collect(), fall }
    }

    /// What tells the fall `node` says from any other (`AssemblyRuns::newly_failed`): its words and its crash note, where it has one.
    pub(super) fn fall_of(node: &Value) -> Value {
        let mut fall = json!({"phase": "error"});
        for key in ["lastError", "crash"] {
            if let Some(said) = node.get(key) {
                Coerce::put(&mut fall, key, said.clone());
            }
        }
        fall
    }

    /// One more of them: `process`, whose place another one has.
    pub(super) fn add(&mut self, process: Named) {
        self.processes.push(process);
    }

    /// Whether `node` says one of them.
    pub(super) fn says(&self, node: &Value) -> bool {
        if AssemblyRuns::failed(node) {
            return !self.fall.is_null() && !AssemblyRuns::newly_failed(Some(&self.fall), node);
        }
        AssemblyRuns::up(node) && Named::of(node).is_some_and(|is| self.processes.iter().any(|was| was.is(&is)))
    }

    /// The ones `said` keeps; none where it keeps none.
    pub(super) fn kept(said: &Value) -> Self {
        let Some(said) = said.get(Self::FIELD) else { return Self::default() };
        let processes = said.get("processes").and_then(Value::as_array).into_iter().flatten();
        // absent-ok: where no fall is kept, none was said.
        Self { processes: processes.filter_map(Named::kept).collect(), fall: said.get("fall").cloned().unwrap_or_default() }
    }

    pub(super) fn json(&self) -> Value {
        json!({"processes": self.processes.iter().map(|named| Named::json(Some(named))).collect::<Vec<_>>(), "fall": self.fall})
    }
}
