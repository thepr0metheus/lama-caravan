//! One start of a cell at a time (issue #755). Two starts asked in one second — a group's and a person's, a person's and the watchdog's — both
//! found the cell free: the second leased the port anew, broke off on the process of the first, and took the port and the phase from under
//! it. A start takes its turn before it looks whether the cell is busy, and lets go of it once the cell says the start is under way, or when
//! it is refused: there is no mark to forget. Every way of a start comes by here: the controller's request, the boot, the watchdog.

use super::StartRequest;
use crate::cells::Cells;
use crate::cells::table::{Cell, CellTable};
use crate::errors::AppError;
use crate::log::Log;
use serde_json::{Value, json};
use std::sync::{Arc, MutexGuard};

/// The turn of one start, from the look at whether its cell is busy until the cell says the start is under way.
pub(crate) struct StartTurn<'cell> {
    cells: &'cell Cells,
    cell: &'cell Cell,
    _one: MutexGuard<'cell, usize>,
}

impl StartTurn<'_> {
    /// The start is under way, `shown` the model its card names. The phase keeps the cell busy from here; how the runs before it ended says
    /// nothing of this one (#751), and a start refused before this leaves it said.
    pub(crate) fn begins(self, shown: &str) {
        self.cell.process.forget_end();
        self.cells.stopped.remove(&self.cell.id);
        let now = self.cells.clock.epoch() as i64;
        self.cells.table.say(&self.cell.id, &json!({"phase": "resolving", "modelPath": shown, "downloadedBytes": 0, "totalBytes": 0, "error": "", "startedAt": now}));
        self.cell.facts().crash = None;
    }
}

impl Cells {
    /// The turn of a start of `cell`, once the start before it said what came of it; the refusal when the cell is busy.
    pub(crate) fn turn<'cell>(&'cell self, cell: &'cell Arc<Cell>) -> Result<StartTurn<'cell>, Value> {
        let one = cell.one_start();
        match self.busy(cell, *one) {
            Some(busy) => Err(busy),
            None => Ok(StartTurn { cells: self, cell, _one: one }),
        }
    }

    /// What a start of `cell` goes on with once its files came; `None` when it ends there. One way for every kind of start (issue #763).
    pub(crate) fn goes_on<T>(&self, cell: &Arc<Cell>, came: Result<T, AppError>) -> Option<T> {
        match came {
            Ok(came) if self.table.holds(&cell.id, cell) => return Some(came),
            Ok(_) => Self::start_cancelled(cell),
            Err(error) => self.start_ended(cell, &error.message),
        }
        None
    }

    /// A start ended with no process: it says why, and gives its port back. A cell stopped meanwhile is another one now, and hears nothing of it.
    pub(crate) fn start_ended(&self, cell: &Arc<Cell>, words: &str) {
        if !self.table.holds(&cell.id, cell) {
            return Self::start_cancelled(cell);
        }
        self.table.say(&cell.id, &json!({"phase": "error", "error": words}));
        self.table.release(cell);
    }

    fn start_cancelled(cell: &Cell) {
        Log::line(&format!("[llama-node] {} start cancelled — the cell was stopped before its process began", cell.id));
    }

    /// The refusal when `cell` already runs or its start is under way: `underWay`, for whoever wanted the cell up, and how far it came
    /// (`phase`). A run being stopped is no such run. `None` when a start may go on.
    fn busy(&self, cell: &Arc<Cell>, stops: usize) -> Option<Value> {
        let id = &cell.id;
        // Its stop came while this start waited: whatever the cell says of itself, it is another one now.
        if !self.table.holds(id, cell) {
            return Some(json!({"ok": false, "error": format!("the cell {id} was stopped before this start began")}));
        }
        if stops > 0 {
            return Some(json!({"ok": false, "error": format!("the cell {id} is being stopped")}));
        }
        let on_its_way =
            |phase: &str, error: String| Some(json!({"ok": false, "error": error, "underWay": true, "phase": phase}));
        // The phase first, and the process after: a start makes its process, and says «running» a moment later. Looked at the other way round, one
        // whose process came between the two looks was found in neither.
        let startup = cell.facts().startup.clone();
        let phase = startup.get("phase").and_then(Value::as_str);
        if cell.process.running_pid().is_some() {
            let phase = if self.loading(cell) { "loading" } else { "running" };
            return on_its_way(phase, format!("the cell {id} is already running"));
        }
        if let Some(phase) = phase.filter(|phase| CellTable::LOADING.contains(phase)) {
            return on_its_way(phase, format!("startup already in progress for the cell {id} ({phase})"));
        }
        if cell.process.status().get("running") == Some(&Value::Bool(true)) {
            return Some(json!({"ok": false, "error": format!("the cell {id} is already running")}));
        }
        // A process of this cell that this scout started and lost track of still runs, a start that was loading when the scout was killed (2026-10-14). A second copy beside it loads its
        // model again and fights it for the card: it is held again instead, and the board shows it.
        let lost = self.survivor(id);
        if lost != 0 {
            self.adopt_found(id, lost);
            cell.facts().crash = None;
            let error = format!(
                "the cell {id} is already running (pid {lost}, started by this scout and lost track of) — it is held again; stop it from the board to start it anew"
            );
            return Some(
                json!({"ok": false, "underWay": true, "phase": "running", "adopted": true, "pid": lost, "error": error}),
            );
        }
        None
    }
}

/// The background half of a start: whichever way it breaks off, the cell says so and gives its port back. One left «resolving» would refuse
/// every start after it for good.
struct LaunchEnd {
    table: Arc<CellTable>,
    cell: Arc<Cell>,
    over: bool,
}

impl LaunchEnd {
    /// It went to its end, and said itself what came of it.
    fn over(mut self) {
        self.over = true;
    }
}

impl Drop for LaunchEnd {
    fn drop(&mut self) {
        let id = &self.cell.id;
        if self.over || !self.table.holds(id, &self.cell) || self.cell.process.running_pid().is_some() {
            return;
        }
        Log::line(&format!("[llama-node] {id}: its start broke off inside the scout"));
        self.table.say(id, &json!({"phase": "error", "error": "the start broke off inside the scout: its journal says where"}));
        self.table.release(&self.cell);
    }
}

impl StartRequest {
    /// The launch of `cell`, on a thread of its own. A system that gives no thread says it on the cell's card.
    pub(crate) fn in_background(&self, cell: &Arc<Cell>, launch: impl FnOnce() + Send + 'static) {
        let end = LaunchEnd { table: Arc::clone(&self.cells.table), cell: Arc::clone(cell), over: false };
        let started = std::thread::Builder::new().name(format!("start-{}", cell.id)).spawn(move || {
            launch();
            end.over();
        });
        if let Err(error) = started {
            self.cells.table.say(&cell.id, &json!({"phase": "error", "error": error.to_string()}));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
