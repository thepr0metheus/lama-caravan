//! What an engine took while it was tried (#223): the memory of each card its processes held, by `nvidia-smi`'s compute apps, and the
//! memory of the machine they held, by `ps`, both at their peak. The engine is a tree — a launcher's shell, the server it starts, what that
//! starts — and the tree is weighed whole. A reading that did not come is no reading: a card never read is not weighed, which is not 0.

use crate::commands::Commands;
use crate::machine::{GpuProbe, Machine};
use crate::process::HostProcesses;
use rules::{Coerce, TrialFigures};
use serde_json::Value;

/// The peaks so far.
#[derive(Debug, Default)]
pub struct TrialGauge {
    /// The card the engine was shown, by its id and its index; none on the processor.
    card: Option<(String, i64)>,
    /// The most the engine held on its card, MiB, once a reading came.
    vram_mib: Option<i64>,
    /// The most it held of the machine's memory, MiB, once a reading came.
    ram_mib: Option<i64>,
}

impl TrialGauge {
    /// The gauge of an engine shown the card `card` (its id and its index), none on the processor.
    pub fn new(card: Option<(String, i64)>) -> Self {
        Self { card, ..Self::default() }
    }

    /// One reading of the tree under `root`: what `ps` and `nvidia-smi` say now. A table that does not hold the root is no reading of it:
    /// the engine's memory is not weighed by it, which is not 0.
    pub fn read(&mut self, commands: &dyn Commands, root: i64) {
        let Some(table) = Machine::processes_of(commands) else {
            return;
        };
        let Some(bytes) = HostProcesses::resident(root, Some(&table)) else {
            return;
        };
        let mib = bytes / (1 << 20);
        self.ram_mib = Some(self.ram_mib.map_or(mib, |most| most.max(mib)));
        let Some((uuid, _)) = &self.card else {
            return;
        };
        let Some(apps) = GpuProbe::apps_read(commands) else {
            return;
        };
        let tree = HostProcesses::tree(root, &table);
        let held: i64 = apps
            .iter()
            .filter(|app| Coerce::text(app.get("gpuUuid")) == *uuid)
            .filter(|app| app.get("pid").and_then(Value::as_i64).is_some_and(|pid| tree.contains(&pid)))
            .map(|app| app.get("usedMiB").and_then(Value::as_i64).unwrap_or(0)) // absent-ok: GpuProbe reads a figure that is no number as 0.
            .sum();
        self.vram_mib = Some(self.vram_mib.map_or(held, |most| most.max(held)));
    }

    /// The peaks into `figures`: the card's and the machine's, none for what never came.
    pub fn into_figures(self, figures: &mut TrialFigures) {
        figures.vram_mib = self.card.zip(self.vram_mib).map(|((_, index), mib)| vec![(index, mib)]);
        figures.ram_mib = self.ram_mib;
    }
}
