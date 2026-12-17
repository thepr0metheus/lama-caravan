//! How loaded this machine is and how much memory it has: `Machine.cpu_ram`.

use crate::commands::Commands;
use os::Cpu;
use rules::VmStat;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

/// `round(value, digits)`: the digits of the exact binary value, as Python's does.
pub struct Rounded;

impl Rounded {
    /// `value` to `digits` places.
    pub fn to(value: f64, digits: usize) -> f64 {
        format!("{value:.digits$}").parse().unwrap_or(value)
    }
}

/// The figures of one look.
pub struct Resources<'a> {
    commands: &'a dyn Commands,
    linux: bool,
    /// Where this machine's kernel says how much memory it has — `ScoutPaths::meminfo`, so that the RAM the board shows is the same
    /// reading the ledger and the bound of a start weigh by (issue #212).
    meminfo: &'a Path,
}

impl<'a> Resources<'a> {
    const GIB_IN_KIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    /// How long a Mac's `sysctl` and `vm_stat` may take to answer.
    const ASK: Duration = Duration::from_secs(4);

    /// A look through `commands`, at a machine whose kernel's word on the memory lies at `meminfo`.
    pub fn new(commands: &'a dyn Commands, linux: bool, meminfo: &'a Path) -> Self {
        Self { commands, linux, meminfo }
    }

    /// Core counts for the controller's compute-target picker: `availableCores` is what this process may use, on a core-pinned VM its slice and not the host's total.
    pub fn reading(&self) -> Value {
        let cores = Cpu::count();
        let mut info = Map::new();
        if let Some(load) = Cpu::load_1min() {
            info.insert("loadPct".to_string(), json!(Rounded::to((load / cores as f64 * 100.0).min(100.0), 1)));
            info.insert("load1".to_string(), json!(Rounded::to(load, 2)));
            info.insert("ncpu".to_string(), json!(cores));
        }
        info.insert("logicalCores".to_string(), json!(cores));
        info.insert("availableCores".to_string(), json!(Cpu::available()));
        info.insert("physicalCores".to_string(), json!(Self::physical_cores().filter(|count| *count > 0).unwrap_or(cores)));
        if let Some(memory) = self.memory() {
            info.insert("ram".to_string(), memory);
        }
        Value::Object(info)
    }

    fn physical_cores() -> Option<usize> {
        let text = std::fs::read_to_string("/proc/cpuinfo").ok()?;
        let mut cores = BTreeSet::new();
        let mut package = "";
        for line in text.lines() {
            let word = line.split_once(':').map(|(_, word)| word.trim());
            if line.starts_with("physical id") {
                // absent-ok: a line with no colon names no package: the one before stands, or none.
                package = word.unwrap_or(package);
            } else if line.starts_with("core id") {
                cores.insert((package, word));
            }
        }
        Some(cores.len())
    }

    /// The RAM: a Linux's from the file the run names (`ScoutPaths::meminfo`, `/proc/meminfo` unless the environment says another); a Mac's
    /// total from `sysctl`, and what is used of it from `vm_stat` by `rules::VmStat`, the rule the controller on a Mac counts its own by.
    /// `None` when the total cannot be read — a machine that does not say its memory is not refusing starts, it is saying nothing.
    fn memory(&self) -> Option<Value> {
        if self.linux
            && let Ok(text) = std::fs::read_to_string(self.meminfo)
        {
            return Some(Self::of_meminfo(&text));
        }
        let ran = self.commands.run(&["sysctl", "-n", "hw.memsize"], Self::ASK).ok().filter(|ran| ran.ok())?;
        let bytes = ran.stdout.trim().parse::<f64>().ok()?;
        // absent-ok: a `vm_stat` that does not answer, or says what `VmStat` does not read, leaves the used memory unmeasured: null, which
        // the board draws as a dash, where a 0 would draw a machine with nothing in use.
        let used = self.used_by_vm_stat().map(Self::gb);
        Some(json!({"usedGb": used, "totalGb": Self::gb(bytes)}))
    }

    /// The bytes in use as `vm_stat` counts them; `None` when it does not answer or says what `VmStat` does not read.
    fn used_by_vm_stat(&self) -> Option<f64> {
        let ran = self.commands.run(&["vm_stat"], Self::ASK).ok().filter(|ran| ran.ok())?;
        VmStat::of(&ran.stdout).map(|stat| stat.used_bytes())
    }

    /// `bytes` in GiB to one place, as the board shows a machine's RAM.
    fn gb(bytes: f64) -> f64 {
        Rounded::to(bytes / Self::GIB, 1)
    }

    /// `MemTotal` and `MemAvailable`. Used is what the kernel could not hand out now: a page cache of models is not memory taken.
    ///
    /// This is the rule the board's «free» and the memory ledger both start from (issue #166 asked whether it is the right one). It is kept, with its
    /// cost said out loud: a running `llama.cpp` maps its file, the kernel counts those pages as reclaimable, and MemAvailable stays high while the
    /// model is there — a second model of the same size reads «room», and the two of them swap. What keeps the machine standing is not this figure but
    /// the promise each start carries and the ledger holds (`cells::MemoryLedger`): the second start meets the first's promise there, whatever the
    /// page cache looks like now.
    pub fn of_meminfo(text: &str) -> Value {
        let figure = |name: &str| -> f64 {
            let said = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'));
            // absent-ok: `mem.get(name, "0 kB")`: a kernel that does not say reads 0 there too.
            said.and_then(|said| said.split_whitespace().next()?.parse().ok()).unwrap_or(0.0)
        };
        let (total, available) = (figure("MemTotal"), figure("MemAvailable"));
        let used = (total - available).max(0.0);
        json!({"usedGb": Rounded::to(used / Self::GIB_IN_KIB, 1), "totalGb": Rounded::to(total / Self::GIB_IN_KIB, 1)})
    }
}

#[cfg(test)]
mod tests;
