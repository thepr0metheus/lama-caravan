//! The cells' runs as the looks at the cards go by them (`machine::RunsNow`, issue #751).

use super::Cell;
use super::table::CellTable;
use crate::machine::{RunsHere, RunsNow};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::Ordering;

impl RunsHere for CellTable {
    /// A cell being stopped has its process until the process is gone.
    fn runs(&self) -> RunsNow {
        let stopped = self.left.load(Ordering::SeqCst);
        let run = |(id, cell): (String, Arc<Cell>)| {
            let pid = cell.process.status().get("pid").and_then(Value::as_i64);
            (id, pid, cell.unanswered())
        };
        RunsNow { cells: self.all().into_iter().map(run).collect(), stopped }
    }
}
