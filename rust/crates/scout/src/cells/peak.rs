//! The most a cell's run held (issue #712): the scout asks every five seconds what the run's processes hold, from the launch of its
//! process on, and keeps the most of each figure with the moment a sample saw it rise. The machine's memory comes from the kernel's
//! own `memory.peak` of the run's scope, the largest the group held since it was made, so that no spike between two samples is
//! missed and a scout that came after the run reads what the run reached before it. The cards come from `nvidia-smi`'s compute apps,
//! the one answer the report shares, summed over the process tree and numbered as the board numbers the cards: the largest of the
//! samples, so that a spike shorter than the five seconds can pass between two of them.
//!
//! The run's view says it (`peak`, `rules::RunPeak`), the controller keeps the largest of the runs with the assembly, and a start of
//! an engine that has no rule of its own for the memory is weighed by it. Absence is said, never drawn as a figure: a run in no scope
//! of the kernel's, or on a kernel before 5.19, has no memory told, which is not 0, and a card `nvidia-smi` did not answer for is no
//! card read, which is not an empty one.

use crate::cells::Cells;
use crate::log::Log;
use crate::ticking::Ticking;
use rules::{CardPeak, PeakFigure, RunPeak};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

#[cfg(test)]
mod tests;

/// The most a run held, as this scout saw it, and the run it was seen on.
#[derive(Debug, Clone, PartialEq)]
pub struct PeakNote {
    /// The process of the run: a note of another run is no note of this one.
    pub pid: i64,
    /// What it held at most.
    pub figures: RunPeak,
}

/// The watch over the runs.
pub struct PeakWatch {
    cells: Arc<Cells>,
}

impl PeakWatch {
    /// How often a run is sampled: one look at the machine's cards in a turn (`Machine::look`), and only while some cell runs.
    pub const EVERY: Duration = Duration::from_secs(5);

    /// The watch over these cells.
    pub fn new(cells: Arc<Cells>) -> Self {
        Self { cells }
    }

    /// The watch over the cells, on a thread of its own: a turn every five seconds (`EVERY`).
    pub fn watch(cells: &Arc<Cells>) {
        let watch = Self::new(Arc::clone(cells));
        Ticking::in_background("peak", Self::EVERY, move || watch.tick());
    }

    /// One pass: each cell that runs is sampled, from the launch of its process, whoever launched it, and what the sample saw above
    /// what the run held before is noted.
    pub fn tick(&self) {
        for (id, cell) in self.cells.table.all() {
            let Some(pid) = cell.process.running_pid() else {
                continue;
            };
            let sample = self.sample(pid);
            let mut facts = cell.facts();
            let first = facts.peak.as_ref().is_none_or(|note| note.pid != pid);
            // absent-ok: a run with no note yet holds nothing that was read; the sample is then all there is.
            let held = facts.peak.take().filter(|note| note.pid == pid).map(|note| note.figures).unwrap_or_default();
            let figures = held.raised_by(&sample);
            if first && figures.is_read() && figures.ram.is_none() {
                Log::line(&format!(
                    "[peak] {id}: the kernel says no `memory.peak` for this run's scope: its memory peak is not read"
                ));
            }
            facts.peak = figures.is_read().then_some(PeakNote { pid, figures });
            // Only a look of now completes the measurement: the peak of the looks before it is of a run that was still loading.
            if sample.cards.is_some()
                && let Some(ready) = facts.cards_named_since()
            {
                Log::line(&format!(
                    "[ready] {id}: its cards were not named at its first answer, and are now: {}",
                    ready.figures.json()
                ));
            }
        }
    }

    /// The run of `pid` as it stands now: what its scope held at most, and what its processes hold on each card.
    fn sample(&self, pid: i64) -> RunPeak {
        let now = self.cells.clock.epoch() as i64;
        let ram = self.cells.processes.scope_of(pid).and_then(|scope| scope.peak_mib()).map(|mib| PeakFigure { mib, at: now });
        let mut tree: BTreeSet<i64> = self.cells.processes.descendants(pid).into_iter().collect();
        tree.insert(pid);
        let cards = self.cells.machine.compute_apps_read().and_then(|apps| self.cells.machine.cards_held(&apps, &tree));
        // A run that holds nothing on any card says no card: the peak of what was never taken is no figure.
        let cards = cards.filter(|held| !held.is_empty());
        let cards = cards
            .map(|held| held.into_iter().map(|(card, mib)| CardPeak { card, figure: PeakFigure { mib, at: now } }).collect());
        RunPeak { ram, cards }
    }
}
