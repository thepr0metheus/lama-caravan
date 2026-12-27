//! What this machine's memory has left for a cell that keeps its weights in it.
//!
//! Some cells keep their whole model in RAM: Strata holds every expert there and streams the hot ones to the card. The card has its own check; the RAM had none, and a second such cell loaded its
//! model next to the first while the first was still loading: the machine swapped, the OOM killer took the scout, and the board hung (2026-10-14). What the kernel says is available must cover it,
//! with HEADROOM left for the system; and what the cells that run promised, and it itself, loaded yet or not, must fit in BUDGET of the machine's memory: that second rule is the one that sees a
//! cell still loading. A `llama.cpp` cell promises the part of its model its plan leaves off the cards (issue #166: two starts of one 70B
//! each found the same free memory, and the machine's OOM killer took the scout with the second model still loading); its mapped pages are
//! not what it promises, and not what this ledger counts — see `machine::resources` for what the machine says is used.

use crate::cells::table::CellTable;
use rules::Coerce;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// What the other cells of this scout promised of the machine's memory at one moment, in MiB: all of it, the sum a start's bound
/// subtracts (issue #203), and the part still on its way up, which the machine's figures do not hold yet (issue #316).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Promises {
    /// Every promise of a neighbour that is up or on its way up.
    pub all_mib: f64,
    /// The promises of the neighbours still on their way up (`CellTable::coming`).
    pub coming_mib: f64,
}

impl Promises {
    /// No neighbour promised anything: the cell is alone on its machine.
    pub const NONE: Self = Self { all_mib: 0.0, coming_mib: 0.0 };
}

/// What the machine's memory can still promise.
pub struct MemoryLedger<'a> {
    table: &'a CellTable,
    meminfo: &'a Path,
}

/// `/proc/meminfo` in MiB.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MemoryFigures {
    /// `MemTotal`.
    pub total: Option<f64>,
    /// `MemAvailable`.
    pub available: Option<f64>,
}

impl MemoryFigures {
    /// What was already resident of the machine when these figures were read, in MiB: its whole memory, less what the kernel
    /// itself says is free for new work (`MemTotal` − `MemAvailable`) — the same reading the machine table reports as `usedGb`
    /// (`machine::resources`). Residents, not reserved: these pages are held by programs the kernel counted, not by a share
    /// somebody fixed. Into the count comes the kernel and its services, whatever else the machine runs, and the cells another
    /// scout manages — everything that answered to no `MemoryLedger` when the read was taken. Out of it stays the growth the
    /// promised cells have not taken yet (their promises are subtracted separately, `rules::ScopeBound`), and whatever starts
    /// after the read. The figures belong to the moment they were read — and a cell's start reads them afresh at its own moment
    /// (issue #203, step A1.1: once at the scout's boot was how a restart was bounded against its own running memory), the cell's
    /// own previous scope leaving the count by `ScopeBound::own_scope_mib`. `None`: the machine did not say both of its figures;
    /// a resident drawn from half of them would be a guess.
    pub fn residents_mib(&self) -> Option<f64> {
        Some((self.total? - self.available?).max(0.0))
    }

    /// What the file at `path` says; nothing at all where it does not read.
    pub fn read(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut out = Self::default();
        for line in text.lines() {
            let Some((key, rest)) = line.split_once(':') else {
                continue;
            };
            let number =
                || rest.split_whitespace().next().and_then(|word| word.parse::<i64>().ok()).map(|kib| kib as f64 / 1024.0);
            match key {
                "MemTotal" => match number() {
                    Some(mib) => out.total = Some(mib),
                    None => return Self::default(),
                },
                "MemAvailable" => match number() {
                    Some(mib) => out.available = Some(mib),
                    None => return Self::default(),
                },
                _ => {}
            }
        }
        out
    }
}

impl<'a> MemoryLedger<'a> {
    /// Left for the system and the other cells' own growth: never promised. A cell whose engine promises nothing keeps
    /// the bound's own reserve free (`rules::ScopeBound::RESERVE_MIB`, issue #316), the same two GiB.
    pub const HEADROOM_MIB: f64 = 2048.0;
    /// The part of the machine's memory all the promises together may be.
    const BUDGET: f64 = 0.90;

    /// The ledger of these cells, on the figures of this file.
    pub fn new(table: &'a CellTable, meminfo: &'a Path) -> Self {
        Self { table, meminfo }
    }

    /// (how the operator knows it, MiB, whether it is still on its way up) of every other cell of this scout than `id` that is up or on
    /// its way up and has promised memory: a cell by the name its model has at the machine's entry, or its id when it has none — never a
    /// port, which the board does not show.
    fn promised(&self, id: &str) -> Vec<(String, f64, bool)> {
        let mut found = Vec::new();
        for (other, cell) in self.table.all() {
            // Read apart: `tracking` and `coming` ask for the same cell's lock.
            let (ram_mib, name) = {
                let facts = cell.facts();
                (facts.ram_mib, facts.name.clone())
            };
            if other != id && ram_mib != 0 && self.table.tracking(&other) {
                let coming = self.table.coming(&other);
                found.push((if name.is_empty() { other } else { name }, ram_mib as f64, coming));
            }
        }
        found
    }

    /// What every other cell of this scout has promised, summed, in MiB: all of it — the same promises `short` refuses by, given as
    /// one figure for the bound of a cell's scope (issue #203), a cell still loading counted, its model is on its way — and the part
    /// of the cells still on their way up, which the machine's free memory still counts as free (issue #316).
    pub fn promises(&self, id: &str) -> Promises {
        let found = self.promised(id);
        Promises {
            all_mib: found.iter().map(|(_, mib, _)| mib).sum(),
            coming_mib: found.iter().filter(|(_, _, coming)| *coming).map(|(_, mib, _)| mib).sum(),
        }
    }

    /// The refusal when the memory cannot hold what `want` reserves (`{reserveMiB, who, why}`); `None` when it can, or when this machine does not say what it has: no refusal then, as with no card.
    pub fn short(&self, id: &str, want: &Value) -> Option<Value> {
        let said = want.get("reserveMiB").filter(|value| Coerce::truthy(Some(*value)));
        let need = match said {
            Some(value) => Coerce::float(value)?,
            None => 0.0,
        };
        let figures = MemoryFigures::read(self.meminfo);
        let total = figures.total.filter(|total| *total != 0.0)?;
        let available = figures.available?;
        if need <= 0.0 {
            return None;
        }
        let who = Some(Coerce::text(want.get("who")))
            .filter(|who| !who.is_empty() && Coerce::truthy(want.get("who")))
            .unwrap_or_else(|| "the cell".to_string());
        let why = if Coerce::truthy(want.get("why")) { Coerce::text(want.get("why")) } else { String::new() };
        let held = self.promised(id);
        let holders: Vec<String> = held.iter().map(|(other, ..)| other.clone()).collect();
        let hint = if holders.is_empty() { String::new() } else { format!(" — stop {} first", holders.join(", ")) };
        let reason = if why.is_empty() { String::new() } else { format!(" ({why})") };
        let wants = format!("{who} wants {:.1} GiB of memory{reason}", need / 1024.0);
        if need > available - Self::HEADROOM_MIB {
            let error = format!(
                "{wants} but only {:.1} GiB is available (and {:.0} GiB stays for the system){hint}",
                available / 1024.0,
                Self::HEADROOM_MIB / 1024.0
            );
            return Some(json!({"ok": false, "error": error}));
        }
        let promised: f64 = held.iter().map(|(_, mib, _)| *mib).sum::<f64>() + need;
        if promised > total * Self::BUDGET {
            let error = format!(
                "{wants}, and with what the cells running here promised ({:.1} GiB) that is more than {:.0}% of the machine's {:.1} GiB{hint}",
                (promised - need) / 1024.0,
                Self::BUDGET * 100.0,
                total / 1024.0
            );
            return Some(json!({"ok": false, "error": error}));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::SystemCommands;
    use crate::models::files::SplitGguf;
    use crate::process::{HostProcesses, LogPatterns, MemoryScope, ProcessParts};
    use os::clock::SystemClock;
    use serde_json::Map;
    use std::sync::Arc;

    fn table() -> CellTable {
        let clock: Arc<dyn os::clock::Clock> = Arc::new(SystemClock::new());
        let parts = ProcessParts {
            clock: Arc::clone(&clock),
            scope: Arc::new(MemoryScope::new(Arc::new(SystemCommands::default()), false)),
            patterns: Arc::new(LogPatterns::new().unwrap()),
            meminfo: std::path::PathBuf::from("/no/such/meminfo"),
            processes: HostProcesses::new(std::path::PathBuf::from("/no/such/proc"), Arc::new(SystemCommands::default())),
            home: String::new(),
        };
        CellTable::new(parts, Arc::new(SplitGguf::new().unwrap()), clock)
    }

    fn figures(name: &str, total_mib: u64, available_mib: u64) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("scout-ledger-{}-{name}", std::process::id()));
        fs::write(&path, format!("MemTotal: {} kB\nMemAvailable: {} kB\nOther: 1 kB\n", total_mib * 1024, available_mib * 1024))
            .unwrap();
        path
    }

    #[test]
    fn what_the_machine_has_not_got_is_refused_by_the_words_that_name_it() {
        let table = table();
        let file = figures("short", 60_000, 10_000);
        let ledger = MemoryLedger::new(&table, &file);
        assert_eq!(ledger.short("c1", &json!({"reserveMiB": 1000})), None);
        let refusal = ledger.short("c1", &json!({"reserveMiB": 9000, "who": "Strata", "why": "experts"})).unwrap();
        assert_eq!(
            refusal.get("error").and_then(Value::as_str),
            Some("Strata wants 8.8 GiB of memory (experts) but only 9.8 GiB is available (and 2 GiB stays for the system)")
        );
        assert_eq!(ledger.short("c1", &json!({"reserveMiB": "x"})), None);
        assert_eq!(ledger.short("c1", &json!({})), None);
        drop(fs::remove_file(&file));
    }

    #[test]
    fn a_cell_still_loading_has_promised_its_memory() {
        let table = table();
        let file = figures("promised", 60_000, 50_000);
        let other = table.at("c3f9a02b1");
        other.facts().ram_mib = 40_000;
        other.facts().name = "strata-experts".to_string();
        let ledger = MemoryLedger::new(&table, &file);
        // Not up and not on its way up: its promise holds nothing.
        assert_eq!(ledger.short("c22002", &json!({"reserveMiB": 30_000})), None);
        table.say("c3f9a02b1", &json!({"phase": "loading"}));
        assert_eq!(
            ledger.promises("c22002"),
            Promises { all_mib: 40_000.0, coming_mib: 40_000.0 },
            "the loading cell's promise, one figure for the scope's bound (issue #203), and all of it still coming (issue #316)"
        );
        assert_eq!(ledger.promises("c3f9a02b1"), Promises::NONE, "a cell is not its own neighbour");
        let refusal = ledger.short("c22002", &json!({"reserveMiB": 30_000})).unwrap();
        let words = refusal.get("error").and_then(Value::as_str).unwrap();
        assert!(
            words.ends_with("that is more than 90% of the machine's 58.6 GiB — stop strata-experts first"),
            "named by its model, not a port: {words}"
        );
        // The cell's own promise is not in its own way.
        assert_eq!(ledger.short("c3f9a02b1", &json!({"reserveMiB": 30_000})), None);
        drop(fs::remove_file(&file));
    }

    /// Issue #316: a run this scout launched that has not answered its health yet does not hold its promise — the machine's free memory
    /// still counts it, and it is coming. Once the run is ready its pages are the machine's residents, and nothing of it is coming.
    #[test]
    fn a_run_on_its_way_up_is_coming_until_it_is_ready() {
        let table = table();
        let file = figures("coming", 60_000, 50_000);
        let other = table.at("c3f9a02b1");
        other.facts().ram_mib = 40_000;
        let sizing = rules::ScopeSizing::default();
        let started = other.process.start_command("exec sleep 30", Map::new(), None, &Map::new(), &sizing, Promises::NONE);
        assert_eq!(started["ok"], true, "{started}");
        let ledger = MemoryLedger::new(&table, &file);
        assert_eq!(
            ledger.promises("c22002"),
            Promises { all_mib: 40_000.0, coming_mib: 40_000.0 },
            "launched, not ready: all of its promise is still coming"
        );
        let (pid, _) = other.process.own_run().unwrap();
        let figures = rules::RunReady { at: 0, health_seconds: 1.0, vram_mib: None, ram_mib: None };
        other.facts().ready = Some(crate::cells::ready::ReadyNote { pid, figures });
        assert_eq!(
            ledger.promises("c22002"),
            Promises { all_mib: 40_000.0, coming_mib: 0.0 },
            "ready: its pages are resident, and its promise is counted by the bound alone"
        );
        let stopped = other.process.stop();
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(ledger.promises("c22002"), Promises::NONE, "negative: a stopped cell promises nothing");
        drop(fs::remove_file(&file));
    }

    #[test]
    fn a_machine_that_does_not_say_is_no_refusal() {
        let table = table();
        let missing = std::path::Path::new("/no/such/meminfo");
        assert_eq!(MemoryLedger::new(&table, missing).short("c1", &json!({"reserveMiB": 1_000_000})), None);
        assert_eq!(MemoryFigures::read(missing), MemoryFigures::default());
    }

    #[test]
    fn what_stands_resident_is_what_the_kernel_does_not_have() {
        // Residents are what the whole memory has minus what the kernel still offers to new work — the same reading
        // `machine::resources` reports to the board as usedGb, taken of the same file the cells' ledger reads.
        let file = figures("residents", 60_000, 41_000);
        assert_eq!(MemoryFigures::read(&file).residents_mib(), Some(19_000.0));
        drop(fs::remove_file(&file));
        // A machine that does not say both of its figures has no residents: absence, not zero drawn as a figure.
        assert_eq!(MemoryFigures::default().residents_mib(), None);
        assert_eq!(MemoryFigures { total: Some(60_000.0), available: None }.residents_mib(), None);
        // A kernel that offers more than it has is taken at its word for what it has, never under.
        assert_eq!(MemoryFigures { total: Some(60_000.0), available: Some(61_000.0) }.residents_mib(), Some(0.0));
    }
}
