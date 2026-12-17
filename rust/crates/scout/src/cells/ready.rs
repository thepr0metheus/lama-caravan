//! When a cell's run got ready, and what it held then (issue #301, epic #299 «On-demand models»): the scout that launched a run asks its
//! health once a second until the first healthy answer, and measures the run there — the seconds since its process was launched, the
//! memory each card held for its processes (`nvidia-smi`'s compute apps, by the board's numbers of the cards) and the machine's memory
//! they held (`ps`). The run's view says it (`ready`, `rules::RunReady`), the controller keeps the last one with the assembly, and an
//! on-demand group plans by it: the room and the time an assembly takes are what its last run took, never a formula of its engine.
//!
//! Only a run this scout launched is measured: one adopted after a restart was launched by another scout, at a moment nobody here saw,
//! and may have got ready long before — not measured is what it is. A reading that did not come is no reading: a machine whose
//! `nvidia-smi` or `ps` did not answer measures no card, which is not an empty card, and `ps` alone no memory, which is not 0.

use crate::cells::Cells;
use crate::log::Log;
use crate::machine::{GpuProbe, Machine};
use crate::process::HostProcesses;
use crate::ticking::Ticking;
use rules::{CellDoor, Coerce, RunReady};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

#[cfg(test)]
mod tests;

/// What a run took to get ready, as this scout measured it, and the run it was measured on.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadyNote {
    /// The process of the run: a note of another run is no note of this one.
    pub pid: i64,
    /// What it took.
    pub figures: RunReady,
}

/// The watch over the runs on their way.
pub struct ReadyWatch {
    cells: Arc<Cells>,
}

impl ReadyWatch {
    /// How often a run on its way is asked: a second, a third of the shortest start measured (#300: 3.5 s, llama.cpp from the NVMe cache).
    pub const EVERY: Duration = Duration::from_secs(1);
    /// How long one health answer may take: the next turn asks again.
    const ASK: Duration = Duration::from_secs(1);
    /// A MiB.
    const MIB: i64 = 1 << 20;

    /// The watch over these cells.
    pub fn new(cells: Arc<Cells>) -> Self {
        Self { cells }
    }

    /// The watch over the cells, on a thread of its own: a turn every second (`EVERY`).
    pub fn watch(cells: &Arc<Cells>) {
        let watch = Self::new(Arc::clone(cells));
        Ticking::in_background("ready", Self::EVERY, move || watch.tick());
    }

    /// One pass: each cell whose run this scout launched, that holds its port and has no note of this run yet, is asked its health; the
    /// first healthy answer notes the run with what it holds at that answer.
    pub fn tick(&self) {
        for (id, cell) in self.cells.table.all() {
            let Some((pid, launched)) = cell.process.own_run() else {
                continue;
            };
            if cell.facts().ready.as_ref().is_some_and(|note| note.pid == pid) {
                continue;
            }
            let (Some(port), Some(path)) = (cell.port(), self.health_path(&id)) else {
                continue;
            };
            if !self.healthy(port, &path) {
                continue;
            }
            let figures = self.weigh(pid, launched);
            Log::line(&format!(
                "[ready] {id} answered its health {:.1} s after its launch: {}",
                figures.health_seconds,
                figures.json()
            ));
            cell.facts().ready = Some(ReadyNote { pid, figures });
        }
    }

    /// Where its server says it is ready, as the start kept it in the cell's record; none until the record is written, a moment after
    /// the launch — the next turn asks.
    fn health_path(&self, id: &str) -> Option<String> {
        let record = self.cells.records.get(id);
        Some(Coerce::stripped(record.get("healthPath"))).filter(|path| path.starts_with('/'))
    }

    fn healthy(&self, port: i64, path: &str) -> bool {
        let url = format!("http://{}:{port}{path}", CellDoor::LISTEN);
        let answer = self.cells.http.answer("GET", &url, &[], &[], Self::ASK);
        answer.is_ok_and(|answer| (200..300).contains(&answer.head.status))
    }

    /// The run of `pid`, launched at `launched`, as it stands now: the seconds since the launch, and what its processes hold.
    fn weigh(&self, pid: i64, launched: f64) -> RunReady {
        let now = self.cells.clock.epoch();
        let table = Machine::processes_of(self.cells.commands.as_ref());
        let ram_mib = HostProcesses::resident(pid, table.as_ref()).map(|bytes| bytes / Self::MIB);
        let tree = table.as_ref().filter(|table| table.contains_key(&pid)).map(|table| HostProcesses::tree(pid, table));
        let vram_mib = tree.and_then(|tree| self.cards_held(&tree));
        RunReady { at: now as i64, health_seconds: (now - launched).max(0.0), vram_mib, ram_mib }
    }

    /// What the processes of `tree` hold on each card, by its number on the board, MiB, the cards they hold nothing on left out; none
    /// where `nvidia-smi` did not answer, or names no card to number them by.
    fn cards_held(&self, tree: &BTreeSet<i64>) -> Option<Vec<(i64, i64)>> {
        let apps = GpuProbe::apps_read(self.cells.commands.as_ref())?;
        let numbers: BTreeMap<String, i64> = self
            .cells
            .machine
            .gpus()
            .iter()
            .filter_map(|gpu| Some((Coerce::text(gpu.get("uuid")), gpu.get("index").and_then(Coerce::int)?)))
            .filter(|(uuid, _)| !uuid.is_empty())
            .collect();
        if numbers.is_empty() {
            return None;
        }
        let mut held: BTreeMap<i64, i64> = BTreeMap::new();
        for app in apps.iter().filter(|app| app.get("pid").and_then(Value::as_i64).is_some_and(|pid| tree.contains(&pid))) {
            let (Some(card), Some(mib)) =
                (numbers.get(&Coerce::text(app.get("gpuUuid"))), app.get("usedMiB").and_then(Value::as_i64))
            else {
                continue;
            };
            *held.entry(*card).or_default() += mib;
        }
        Some(held.into_iter().filter(|(_, mib)| *mib > 0).collect())
    }
}
