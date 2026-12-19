//! What a cell's own scope says about memory: how much the group holds, the ceilings it was given, and how often it was pushed
//! under them. Numbers only — the board decides what a squeeze is, so its card, the cell's window and the row of running cells
//! cannot answer that differently (issue #183, 2026-11-18: a cell holding 42.4 GiB in a scope whose soft ceiling was 42.3 GiB ran
//! twenty to fifty times slower for an evening, and the board said nothing about it).

use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// What the folder of one scope says of the memory it accounts for.
pub struct ScopeMemory {
    /// What the group holds now (`memory.current`): its charge, counted by the kernel over everything it holds, so it is more
    /// than the RSS of its processes — the pages of a mapped model count here and are the ones the kernel takes back.
    charge_bytes: i64,
    /// The soft ceiling (`memory.high`): above it the kernel reclaims from this group while it runs. `None` where there is none.
    high_bytes: Option<i64>,
    /// The hard ceiling (`memory.max`): above it the group's own processes are killed. `None` where there is none.
    max_bytes: Option<i64>,
    /// How many times the charge crossed the soft ceiling since the scope was made (`memory.events`: `high`).
    high_events: Option<i64>,
    /// How long the kernel held this group on memory stalls, in microseconds since the scope was made (`memory.pressure`: `some`).
    stall_micros: Option<i64>,
}

impl ScopeMemory {
    /// What the folder of a scope says. `None` when it does not even say what the group holds: a group the system accounts no
    /// memory for has no charge to weigh and no ceiling to be squeezed by — and "not told" is not "nothing".
    pub fn read(folder: &Path) -> Option<ScopeMemory> {
        let charge_bytes = Self::bytes(folder, "memory.current")?;
        Some(ScopeMemory {
            charge_bytes,
            high_bytes: Self::bytes(folder, "memory.high"),
            max_bytes: Self::bytes(folder, "memory.max"),
            high_events: Self::counter(folder, "memory.events", "high"),
            stall_micros: Self::stall(folder, "memory.pressure"),
        })
    }

    /// What the controller and the board read. The ceilings and the counters are `null` where the system does not say them:
    /// `memory.high` says `max` for a group with no soft ceiling, which is no ceiling, and no number.
    ///
    /// `high_said` names who wrote the soft ceiling — `ScopeCeiling::SAID_BY_OPERATOR` where the cell's `MEMORY_CEILING_GB` did,
    /// `SAID_BY_RULE` where the scout sized it at the start. The cgroup says only the figure; a card that shows 46 GiB without
    /// saying whose 46 it is cannot answer the question an operator asks it after a restart (issue #192), and the scout is the one
    /// place that knows which of the two it wrote.
    pub fn json(&self, high_said: &'static str) -> Value {
        json!({
            "chargeBytes": self.charge_bytes,
            "highBytes": self.high_bytes,
            "maxBytes": self.max_bytes,
            "highEvents": self.high_events,
            "stallMicros": self.stall_micros,
            "highSaid": high_said,
        })
    }

    /// The charge in MiB: the unit `rules::ScopeBound` counts footprints in — what the cell being started holds in its own
    /// previous scope comes off the machine's residents, a cell being no neighbour of itself (issue #203, step A1.1).
    pub fn charge_mib(&self) -> f64 {
        self.charge_bytes.max(0) as f64 / (1024.0 * 1024.0)
    }

    /// The most the group held since it was made, bytes: the kernel's own `memory.peak` (Linux 5.19), counting what the charge counts,
    /// the file cache and the shared pages with the rest. `None` where the file is not there — an older kernel, or a group the system
    /// accounts no memory for: "not told" is not "nothing" (#712).
    pub fn peak_bytes(folder: &Path) -> Option<i64> {
        Self::bytes(folder, "memory.peak")
    }

    /// A file of one figure. `max` is the system's word for no ceiling, and no figure: never a zero, which would read as a
    /// ceiling of nothing.
    fn bytes(folder: &Path, file: &str) -> Option<i64> {
        fs::read_to_string(folder.join(file)).ok()?.trim().parse::<i64>().ok()
    }

    /// One counter of a file of `name value` pairs (`memory.events`: `low 0 high 6642355 max 0 …`).
    fn counter(folder: &Path, file: &str, name: &str) -> Option<i64> {
        let said = fs::read_to_string(folder.join(file)).ok()?;
        let words: Vec<&str> = said.split_whitespace().collect();
        words.iter().position(|word| *word == name).and_then(|at| words.get(at + 1)?.parse::<i64>().ok())
    }

    /// The stall time of `some` — the time at least one task of the group waited on memory. `full` counts the time nothing at
    /// all could go on, which a group of one cell does not answer for; `avg10` and its brothers are the system's averages over
    /// a window, and the board has its own window.
    fn stall(folder: &Path, file: &str) -> Option<i64> {
        let said = fs::read_to_string(folder.join(file)).ok()?;
        let mut some = false;
        for word in said.split_whitespace() {
            match word {
                "some" => some = true,
                "full" => break,
                _ if some => {
                    if let Some(total) = word.strip_prefix("total=") {
                        return total.parse::<i64>().ok();
                    }
                }
                _ => {}
            }
        }
        None
    }
}
