//! What the engine of a trial computes on, as its package says it (`devices.gpu_only`, `devices.cpu_only`, #414): where the scout may run
//! the trial. One rule for the controller, which reads it off the engine's row, and for the scout, which reads it off the plan.

use super::fields::TrialFields;
use serde_json::{Map, Value, json};

/// Where the engine of a trial may compute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialDevices {
    /// A card only (`devices.gpu_only`): with no card that has room the trial is refused in words, and never started on the processor —
    /// whisper's server loads its model on CUDA alone, and a trial there failed on CUDA's error, not on the room it had none of.
    CardOnly,
    /// A card with room, else the processor: what a package says by saying neither.
    CardOrCpu,
    /// The processor only (`devices.cpu_only`): the trial runs there, shown no card, whatever room the cards have — moonshine's models
    /// run on the processor, and a trial on a card with room named a card the engine never computed on.
    CpuOnly,
}

impl TrialDevices {
    /// What a package's two switches say, as a row or a plan carries them; the words of why where both are said: an engine on the
    /// processor alone takes no card. The format refuses such a package (`excludes`), and no controller plans both.
    pub fn of(gpu_only: bool, cpu_only: bool) -> Result<Self, String> {
        match (gpu_only, cpu_only) {
            (false, false) => Ok(Self::CardOrCpu),
            (true, false) => Ok(Self::CardOnly),
            (false, true) => Ok(Self::CpuOnly),
            (true, true) => {
                Err("a card only and the processor only at once: an engine on the processor alone takes no card".to_string())
            }
        }
    }

    /// As a plan says it: `gpuOnly` always, as every scout reads it; `cpuOnly` only where it is so — a scout before 2.73.0 refuses a
    /// plan by a field it does not know, and the plan of an engine that takes a card reads to it as it always did.
    pub(super) fn put(self, fields: &mut Map<String, Value>) {
        fields.insert("gpuOnly".to_string(), json!(self == Self::CardOnly));
        if self == Self::CpuOnly {
            fields.insert("cpuOnly".to_string(), json!(true));
        }
    }

    /// What a plan says: `gpuOnly`, required, and `cpuOnly` where it is said. A plan that does not say `cpuOnly` is not of an engine on
    /// the processor alone: a controller of before planned none. Both said is refused by the place of the second.
    pub(super) fn read(said: &TrialFields<'_>) -> Result<Self, String> {
        let cpu_only = said.optional_flag("cpuOnly")? == Some(true);
        Self::of(said.flag("gpuOnly")?, cpu_only).map_err(|why| format!("{}: {why}", said.place("cpuOnly")))
    }
}
