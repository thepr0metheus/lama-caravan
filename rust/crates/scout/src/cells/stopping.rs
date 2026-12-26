//! Stopping cells: a stopped cell leaves the table and the registry, and the model cache loses those of its models that no running cell holds and the library can bring again, unless the cell keeps its models cached. A stop that could not verify must not erase the
//! registry entry: that would turn a recoverable cell into a genuinely unowned process.

use crate::cells::Cells;
use crate::cells::records::CellRecords;
use crate::cells::table::Cell;
use crate::log::Log;
use crate::process::{CellScope, HostProcesses};
use os::Signals;
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Keep starts from adopting a process that a stop is still ending, including during its final sweep.
struct StopTurn<'a>(&'a Cell);

impl<'a> StopTurn<'a> {
    fn begins(cell: &'a Cell) -> Self {
        *cell.one_start() += 1;
        Self(cell)
    }
}

impl Drop for StopTurn<'_> {
    fn drop(&mut self) {
        *self.0.one_start() -= 1;
    }
}

impl Cells {
    /// Stops one cell (`id`) or every cell, and says how each went.
    pub fn stop(&self, id: Option<&str>) -> Value {
        let ids: Vec<String> = match id {
            Some(id) => vec![id.to_string()],
            None => self.table.all().into_iter().map(|(id, _)| id).collect(),
        };
        let mut results = Vec::with_capacity(ids.len());
        let mut own: BTreeSet<PathBuf> = BTreeSet::new();
        for id in &ids {
            let cell = self.table.at(id);
            let _stop = StopTurn::begins(&cell);
            // The port its run holds, or, for a cell this scout holds no run of, the one its record says: what a process it lost track of may still serve.
            let port = cell.port().or_else(|| CellRecords::port_of(&self.records.get(id)));
            let mut result = self.end_run(id, &cell, port);
            if Self::went(&result) {
                self.table.say(id, &json!({"phase": "idle", "error": "", "downloadedBytes": 0, "totalBytes": 0}));
                self.gone(id, &cell);
                // A start at its last step made its process after that look for one. None begins once the cell left the table, so this look is the last.
                if cell.process.running_pid().is_some() {
                    result = self.end_run(id, &cell, port);
                }
            }
            let (stopped, stopped_nothing) = (Self::went(&result), Self::ran_nothing(&result));
            results.push(result);
            if !stopped {
                continue;
            }
            // A cell that keeps no cache lets go of its own models when a stop stopped it, the files its present start asked for, and of nothing else: the rest of the cache is the keeper's. A stop of nothing lets
            // go of nothing: the board removes a stopped cell with one more stop, and the purge that followed deleted every cached model no running cell held: 116 GB at one "Remove cell"; a stop of an Ollama
            // cell, whose model lives in the engine, deleted 92 GB more, and 101.5 GB again once its port's past starts counted as its own (2026-10-26).
            let (keeps_cache, asked) = {
                let facts = cell.facts();
                (facts.cache_models, facts.asked.clone())
            };
            if !keeps_cache && !stopped_nothing {
                own.extend(self.keeper.files_of(&asked));
            }
            self.records.forget(id);
            // What its server said of itself is that run's: a cell that takes the port next starts with none of it. (The names it served
            // need no forgetting: the entry keeps them for one run, by when it started.)
            if let Some(port) = port {
                self.probe.forget(port);
            }
            // What it made from its model goes the way its models go: kept with a cache, removed without one.
            if !keeps_cache {
                self.models.clear_scratch(id);
            }
        }
        // Once, after the stopped cells are dropped: a model still served by another cell is not let go of. The answer does not wait for the library's word on them.
        if !own.is_empty() {
            self.keeper.release(own.iter().map(|path| path.display().to_string()).collect());
        }
        match results.len() {
            1 => results.pop().unwrap_or(Value::Null),
            _ => json!({"ok": true, "results": results}),
        }
    }

    fn went(result: &Value) -> bool {
        result.get("ok") == Some(&Value::Bool(true))
    }

    fn ran_nothing(result: &Value) -> bool {
        result.get("detail").and_then(Value::as_str) == Some("not running")
    }

    /// Ends the run of `cell`: its process and what that left behind, or, where this scout holds none, whatever still serves its port.
    fn end_run(&self, id: &str, cell: &Cell, port: Option<i64>) -> Value {
        // Asked before the stop: with its process gone there is nothing to ask the way to its scope of.
        let scope = cell.process.status().get("pid").and_then(Value::as_i64).and_then(|pid| self.processes.scope_of(pid));
        let result = cell.process.stop();
        if Self::ran_nothing(&result) {
            return self.reclaim(cell, port, result);
        }
        if Self::went(&result) {
            self.sweep(id, scope.as_ref());
        }
        result
    }

    /// The stopped cell leaves the table, and is said stopped until its next start (`StoppedCells`). A start in its turn goes first, and is ended
    /// by this; one that waits its turn finds its cell gone. A cell another stop let go of meanwhile is not this one's.
    fn gone(&self, id: &str, cell: &Arc<Cell>) {
        let _one = cell.one_start();
        if self.table.holds(id, cell) {
            self.table.drop_cell(id);
            self.stopped.add(id);
        }
    }

    /// "not running" from a process with no handles means it consulted NOTHING: the cell's port may still be served by a process this scout lost track of (that is how a stop once reported success while
    /// 10.7 GB stayed occupied). Verifies the port; kills only what can be recognized as ours: first of all what carries this scout's mark for the cell, then what the record's marker or the `llama`
    /// binary says it is.
    fn reclaim(&self, cell: &Cell, port: Option<i64>, result: Value) -> Value {
        let id = cell.id.as_str();
        // absent-ok: a cell with no port has nothing listening for it; 0 is how `listener` says none.
        let listener = port.map_or(0, |port| self.processes.listener(port));
        // absent-ok: a cell no process carries the mark of has none to stop.
        let marked = self.processes.tagged_cells().remove(id).unwrap_or_default();
        if listener == 0 && marked.is_empty() {
            return result;
        }
        let mut targets = marked;
        if listener != 0 && !targets.contains(&listener) {
            if self.processes.cell_of(listener).as_deref() != Some(id) && !self.recognized(id, listener) {
                if cell.starting_up() {
                    Log::line(&format!("[llama-node] {id}: stopping the start, leaving the unrelated listener {listener} alone"));
                    self.terminate(&self.with_descendants(&targets));
                    return result;
                }
                return json!({
                    "ok": false,
                    "listenerPid": listener,
                    "error": format!("port {} is held by an unrecognized process (pid {listener}) — not killing it", Coerce::text(port.map(Value::from).as_ref())),
                });
            }
            targets.push(listener);
        }
        self.terminate(&self.with_descendants(&targets));
        let pid = if listener != 0 { Some(listener) } else { targets.first().copied() };
        json!({"ok": true, "reclaimed": true, "pid": pid})
    }

    fn recognized(&self, id: &str, listener: i64) -> bool {
        let line = self.processes.command_line(listener);
        let record = self.records.get(id);
        let marker = Coerce::text(record.get("marker"));
        let by_marker = Coerce::truthy(record.get("marker")) && HostProcesses::marker_matches(&marker, &line);
        // The build of before and the versions of the package alike (`LlamaServers::runs`, #229).
        by_marker || self.llama.runs(&line)
    }

    fn with_descendants(&self, roots: &[i64]) -> Vec<i64> {
        let mut all = Vec::new();
        for root in roots {
            all.push(*root);
            all.extend(self.processes.descendants(*root));
        }
        all
    }

    /// After a stop: whatever still carries this scout's mark for the cell, or stands in the cell's scope, goes too. A server that hands the card to a child leaves the child holding 31 GB when the parent's
    /// SIGTERM does not reach it; a stop that ends with a cell's memory still in use is no stop.
    fn sweep(&self, id: &str, scope: Option<&CellScope>) {
        // absent-ok: a cell no process carries the mark of is swept already.
        let mut left = self.processes.tagged_cells().remove(id).unwrap_or_default();
        for pid in scope.map(CellScope::pids).into_iter().flatten() {
            if !left.contains(&pid) {
                left.push(pid);
            }
        }
        if !left.is_empty() {
            Log::line(&format!(
                "[llama-node] {id} stopped, but {left:?} still carry its mark or stand in its scope — terminating them"
            ));
            self.terminate(&self.with_descendants(&left));
        }
    }

    /// SIGTERM, up to 10 s for them to go, then SIGKILL for the rest. Alive is asked of `ps`, as the stop of a cell it has no handle of always did: a signal-0 probe also says "alive" of a process that is a zombie
    /// until its parent reaps it.
    fn terminate(&self, pids: &[i64]) {
        const PATIENCE: f64 = 10.0;
        for pid in pids {
            // Gone already is what was asked.
            drop(Signals::terminate(*pid));
        }
        let deadline = self.clock.monotonic() + PATIENCE;
        while self.clock.monotonic() < deadline && pids.iter().any(|pid| !self.processes.command_line(*pid).is_empty()) {
            std::thread::sleep(Duration::from_millis(300));
        }
        for pid in pids.iter().filter(|pid| !self.processes.command_line(**pid).is_empty()) {
            drop(Signals::kill(*pid));
        }
    }
}

#[cfg(test)]
mod tests;
