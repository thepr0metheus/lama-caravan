//! The cells of this machine by their own names. A cell comes into being the first time anything starts or asks about it, and goes when it is stopped. Its identity is the cancellation token of a
//! start: a start that finds its cell replaced knows it was stopped while it worked. It is the part of the cells that asks nothing of the others, so that the cache can ask it what is in use. The port a
//! cell runs on is leased here, under the table's lock, so that two starts never take one (`PortLease`).

use crate::cells::lease::PortLease;
use crate::cells::peak::PeakNote;
use crate::cells::reading::{MapLook, RunPace};
use crate::cells::ready::ReadyNote;
use crate::cells::watchdog::CrashNote;
use crate::errors::{AppError, PyRepr};
use crate::models::files::SplitGguf;
use crate::models::keeper::CellsInUse;
use crate::models::{Caller, Wanted};
use crate::process::{CellProcess, ProcessParts};
use os::clock::Clock;
use rules::{CellId, Coerce, ScopeSizing};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What a cell knows of itself, behind its one lock.
#[derive(Debug)]
pub struct CellFacts {
    /// How its start is going.
    pub startup: Map<String, Value>,
    /// Whether its model files stay cached when it stops.
    pub cache_models: bool,
    /// The memory its start promised to keep resident, in MiB; 0 = none promised.
    pub ram_mib: i64,
    /// What the memory scope above its process is sized by: what its start will hold of the machine's memory, part by part, and
    /// the ceiling its operator wrote for the cell (issue #189 weighed the parts; #192 let the operator name the ceiling). The
    /// promise above is what the ledger refuses other starts by — two figures, two purposes.
    pub ram_sizing: ScopeSizing,
    /// Crashes since it was last started by hand.
    pub crash: Option<CrashNote>,
    /// Whether THIS run's port has listened yet: `None` = not watched (the machine will not say what listens, or the cell holds no port), `Some(false)` = watched and silent so far, `Some(true)` = it
    /// listened, the run got ready.
    pub listened: Option<bool>,
    /// What its model is called at the machine's entry, from the start that made it; "" for a cell no start of this scout made (its record keeps the name).
    pub name: String,
    /// The files its present start asked the cache for, as the controller named them: what its stop lets go of when it keeps no cache. Empty for a start that asked for none (a cell in an engine) and for
    /// a cell no start of this scout made: its stop lets go of nothing, and the keeper trims the cache in its time.
    pub asked: Vec<String>,
    /// How fast its run reads its model while it loads.
    pub reading: RunPace,
    /// What its run maps of its model files, and how much of that is in memory (#502).
    pub mapped: MapLook,
    /// The request its present start came with: what the settings saved since are held against.
    pub request: Option<Map<String, Value>>,
    /// What its run took to get ready, once it was (`ReadyWatch`, issue #301): none while no run of it answered healthy, and a note of
    /// another run — its pid says which — is none of the run that runs now.
    pub ready: Option<ReadyNote>,
    /// The most its run held, memory and cards (`PeakWatch`, issue #712): none while nothing was read of the run that runs now, and a
    /// note of another run — its pid says which — is none of this one.
    pub peak: Option<PeakNote>,
}

impl CellFacts {
    /// The measurement of the run names no card, and a look taken after it did (`PeakWatch`): it names those cards from now on, and that is
    /// said. `nvidia-smi` leaves a process out of its list for a moment, and a model that «needs no card» was put beside a neighbour that had
    /// the card (#772). A run no look ever names on a card is one that needs none.
    pub(super) fn cards_named_since(&mut self) -> Option<&ReadyNote> {
        let peak = self.peak.as_ref()?;
        let ready = self.ready.as_mut().filter(|note| note.pid == peak.pid)?;
        if ready.figures.vram_mib.as_ref().is_some_and(|cards| !cards.is_empty()) {
            return None;
        }
        let cards = peak.figures.cards.as_ref()?;
        ready.figures.vram_mib = Some(cards.iter().map(|card| (card.card, card.figure.mib)).collect());
        Some(ready)
    }
}

/// Permission to repeat this run. The watchdog asks over HTTP without the lock, then checks the run again
/// and holds this separate lock through its decision. A stop drops the entire cell, a new launch replaces the run.
#[derive(Default)]
pub(crate) struct Restart {
    pub(crate) run: u64,
    pub(crate) revoked: bool,
}

/// One cell. A machine can hold several at once, a translator and a whisper cell, say; each keeps its own process, startup record, lock and flag.
pub struct Cell {
    /// Its own name: what the board, the controller and the mark of its processes know it by.
    pub id: String,
    /// Its process.
    pub process: CellProcess,
    facts: Mutex<CellFacts>,
    restart: Mutex<Restart>,
    /// One start at a time. While nonzero, that many stops are still ending this run.
    starting: Mutex<usize>,
    /// The port its run holds: leased by its start and given back when the cell stops or its start fails, set by nothing but the table.
    port: Mutex<Option<i64>>,
}

impl Cell {
    fn new(id: &str, parts: ProcessParts) -> Self {
        let mut startup = Map::new();
        startup.insert("phase".to_string(), json!("idle"));
        let facts = CellFacts {
            startup,
            cache_models: false,
            ram_mib: 0,
            ram_sizing: ScopeSizing::default(),
            crash: None,
            listened: None,
            name: String::new(),
            asked: Vec::new(),
            reading: RunPace::default(),
            mapped: MapLook::default(),
            request: None,
            ready: None,
            peak: None,
        };
        let process = CellProcess::new(parts, id);
        Self {
            id: id.to_string(),
            process,
            facts: Mutex::new(facts),
            restart: Mutex::default(),
            starting: Mutex::default(),
            port: Mutex::new(None),
        }
    }

    /// Serializes the final restart with a confirmed move or deletion, without holding the facts or process lock.
    pub(crate) fn restart(&self) -> MutexGuard<'_, Restart> {
        self.restart.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Held by a start until the cell says it is under way, and by a stop as the cell leaves the table.
    pub(crate) fn one_start(&self) -> MutexGuard<'_, usize> {
        self.starting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What it knows of itself, under its lock.
    pub fn facts(&self) -> MutexGuard<'_, CellFacts> {
        self.facts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The port it holds now; `None` when it holds none: no start of this scout leased it one, its start failed, or it was found again with no word of its port.
    pub fn port(&self) -> Option<i64> {
        *self.port.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_port(&self, port: Option<i64>) {
        *self.port.lock().unwrap_or_else(PoisonError::into_inner) = port;
    }

    /// How words to the operator name the cell of `id`: by its port while it holds one, as the board shows a cell that runs (`:22003`), by its name otherwise.
    pub fn words(id: &str, port: Option<i64>) -> String {
        port.map_or_else(|| id.to_string(), |port| format!(":{port}"))
    }

    /// The words for this cell.
    pub fn called(&self) -> String {
        Self::words(&self.id, self.port())
    }

    pub(super) fn starting_up(&self) -> bool {
        CellTable::LOADING.contains(&self.phase().as_str())
    }

    fn phase(&self) -> String {
        let facts = self.facts();
        if Coerce::truthy(facts.startup.get("phase")) { Coerce::text(facts.startup.get("phase")) } else { String::new() }
    }

    fn is_running(&self) -> bool {
        self.process.status().get("running") == Some(&Value::Bool(true))
    }

    /// Whether the run it has now still loads: its launch is known, and it has not answered its health (`ReadyNote`). False for no run, and for
    /// one adopted with no word that it loads: it was up before this scout came.
    pub(super) fn unanswered(&self) -> bool {
        self.process.own_run().is_some_and(|(pid, _)| !self.answered(pid))
    }

    /// Whether the run of `pid` answered its health.
    pub(super) fn answered(&self, pid: i64) -> bool {
        self.facts().ready.as_ref().is_some_and(|note| note.pid == pid)
    }
}

/// The table.
pub struct CellTable {
    by_id: Mutex<Vec<(String, Arc<Cell>)>>,
    /// How many cells left it (`RunsNow::stopped`).
    pub(super) left: AtomicU64,
    parts: ProcessParts,
    splits: Arc<SplitGguf>,
    clock: Arc<dyn Clock>,
}

impl CellTable {
    /// The phases of a start whose files are still coming, found, copied, read: the cache's folder does not move under them.
    pub(crate) const LOADING: [&'static str; 3] = ["resolving", "downloading", "loading"];
    /// The phases of a start that has asked the cache for its files and not let go of them.
    const STARTING: [&'static str; 4] = ["resolving", "downloading", "loading", "running"];

    /// An empty table.
    pub fn new(parts: ProcessParts, splits: Arc<SplitGguf>, clock: Arc<dyn Clock>) -> Self {
        Self { by_id: Mutex::new(Vec::new()), left: AtomicU64::new(0), parts, splits, clock }
    }

    /// The cell a request names in `cellId`: its name, or the refusal of a request that names none, or names it in no cell's words.
    pub fn named(said: Option<&Value>) -> Result<String, AppError> {
        let said = said.filter(|said| !said.is_null()).ok_or_else(|| AppError::new("cellId is required"))?;
        CellId::read(said).ok_or_else(|| AppError::new(format!("cellId is not a cell's name: {}", PyRepr::of_value(said))))
    }

    fn rows(&self) -> MutexGuard<'_, Vec<(String, Arc<Cell>)>> {
        self.by_id.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The cell `id`, made on first use.
    pub fn at(&self, id: &str) -> Arc<Cell> {
        let mut rows = self.rows();
        if let Some((_, cell)) = rows.iter().find(|(other, _)| other == id) {
            return Arc::clone(cell);
        }
        let cell = Arc::new(Cell::new(id, self.parts.clone()));
        rows.push((id.to_string(), Arc::clone(&cell)));
        cell
    }

    /// The cell `id` when there is one: asked this way, an empty cell is not made of a name nobody started.
    pub fn find(&self, id: &str) -> Option<Arc<Cell>> {
        self.rows().iter().find(|(other, _)| other == id).map(|(_, cell)| Arc::clone(cell))
    }

    /// (id, cell) pairs in the order the cells came: a copy.
    pub fn all(&self) -> Vec<(String, Arc<Cell>)> {
        self.rows().clone()
    }

    /// The cell leaves the table, and with it the port it held.
    pub fn drop_cell(&self, id: &str) {
        self.rows().retain(|(other, _)| other != id);
        self.left.fetch_add(1, Ordering::SeqCst);
    }

    /// True while `cell` is still THE cell of this name. A stop replaces or removes the cell object, so identity is the cheapest cancellation token for a start's worker: no flags, no epochs.
    pub fn holds(&self, id: &str, cell: &Arc<Cell>) -> bool {
        self.find(id).is_some_and(|current| Arc::ptr_eq(&current, cell))
    }

    /// A start of `cell`, as the shelves know whoever they bring files for: it wants them while the cell is still THE cell of its name.
    pub(crate) fn caller(self: &Arc<Self>, cell: &Arc<Cell>) -> Caller {
        let (table, held) = (Arc::clone(self), Arc::clone(cell));
        Caller::new(&cell.id, Wanted::while_it(move || table.holds(&held.id, &held)))
    }

    /// A port for `cell`'s run, from `lease`'s range: the lowest no other cell of the table holds, no other cell's record names (`recorded`) and nothing listens on, one the system keeps connections on
    /// (`connected`) after every other. Chosen and taken under the table's lock, so that two starts at once never take one port; a port the cell held before is no other cell's, and may be its again. The
    /// refusal's words when every port is taken.
    pub fn lease(
        &self,
        cell: &Arc<Cell>,
        lease: &PortLease,
        recorded: &BTreeSet<i64>,
        listening: Option<&BTreeSet<i64>>,
        connected: Option<&BTreeSet<i64>>,
    ) -> Result<i64, String> {
        let rows = self.rows();
        let held: BTreeSet<i64> = rows.iter().filter(|(id, _)| *id != cell.id).filter_map(|(_, other)| other.port()).collect();
        let port = lease.pick(&held, recorded, listening, connected)?;
        cell.set_port(Some(port));
        Ok(port)
    }

    /// `cell` holds `port` without a lease: the port of a process found again, as its record or its own mark says it. Under the table's lock, as a lease is.
    pub fn hold(&self, cell: &Cell, port: Option<i64>) {
        let _rows = self.rows();
        cell.set_port(port);
    }

    /// `cell` gives its port back: its start failed, and no run of it holds the port.
    pub fn release(&self, cell: &Cell) {
        cell.set_port(None);
    }

    /// The ports the table's cells hold.
    pub fn ports(&self) -> BTreeSet<i64> {
        self.rows().iter().filter_map(|(_, cell)| cell.port()).collect()
    }

    /// A start says how it is going: fields merged into the record of the cell that is there. True when they were kept. A report never makes a cell: a stopped start may finish a file somebody else
    /// needs, and each report of such a copy used to make the stopped cell again: a start under way for good with nothing behind it (2026-10-19). What reports is the start that holds the
    /// cell; the one that does not is late, and its words are dropped.
    pub fn report(&self, id: &str, fields: Map<String, Value>) -> bool {
        let Some(cell) = self.find(id) else {
            return false;
        };
        cell.facts().startup.extend(fields);
        true
    }

    /// A report given as a JSON object.
    pub fn say(&self, id: &str, fields: &Value) -> bool {
        // absent-ok: only this program's own literals come here, and they are objects.
        self.report(id, fields.as_object().cloned().unwrap_or_default())
    }

    /// The shelves' progress reporter: the model files are the cells' — a download's words go into the cell's startup
    /// record this table keeps, and a purge keeps what a running cell holds.
    pub fn progress(self: &Arc<Self>) -> crate::models::Progress {
        let table = Arc::clone(self);
        Arc::new(move |id, fields| {
            table.report(id, fields);
        })
    }

    /// A copy of the cell's startup record.
    pub fn startup(&self, id: &str) -> Map<String, Value> {
        self.at(id).facts().startup.clone()
    }

    /// Whether a cell of this scout of this name runs, or its start is under way: what it holds, as far as the scout knows.
    pub fn tracking(&self, id: &str) -> bool {
        let Some(cell) = self.find(id) else {
            return false;
        };
        cell.is_running() || cell.starting_up()
    }

    /// Whether a cell of this scout of this name is on its way up and does not hold what it promised yet (issue #316): its files
    /// are still coming (`LOADING`), or its run was launched and has not answered its health (`Cell::unanswered`). The machine's figures do
    /// not count its pages yet.
    pub fn coming(&self, id: &str) -> bool {
        let Some(cell) = self.find(id) else {
            return false;
        };
        cell.starting_up() || cell.unanswered()
    }

    /// The clock its cells read.
    pub fn now(&self) -> f64 {
        self.clock.epoch()
    }

    /// A monotonic reading, for the paces.
    pub fn monotonic(&self) -> f64 {
        self.clock.monotonic()
    }

    /// The rule of split files.
    pub fn splits(&self) -> &SplitGguf {
        &self.splits
    }
}

impl CellsInUse for CellTable {
    fn requested(&self) -> Vec<(String, Vec<String>)> {
        let live = self.live_cells();
        self.all().into_iter().filter(|(id, _)| live.contains(id)).map(|(id, cell)| (id, cell.facts().asked.clone())).collect()
    }

    fn named_files(&self) -> Vec<(String, Vec<String>)> {
        self.all()
            .into_iter()
            .filter_map(|(id, cell)| {
                let files: Vec<String> = cell.process.named_files().iter().flat_map(|path| self.splits.parts(path)).collect();
                (!files.is_empty()).then_some((id, files))
            })
            .collect()
    }

    fn live_cells(&self) -> BTreeSet<String> {
        self.all()
            .into_iter()
            .filter(|(_, cell)| Self::STARTING.contains(&cell.phase().as_str()) || cell.is_running())
            .map(|(id, _)| id)
            .collect()
    }

    fn loading_cells(&self) -> BTreeSet<String> {
        self.all().into_iter().filter(|(_, cell)| cell.starting_up()).map(|(id, _)| id).collect()
    }

    fn called(&self, cells: &BTreeSet<String>) -> Vec<String> {
        cells.iter().map(|id| Cell::words(id, self.find(id).and_then(|cell| cell.port()))).collect()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::process::{HostProcesses, LogPatterns, MemoryScope};
    use crate::tests::NoTools;
    use os::clock::SystemClock;

    fn table() -> Arc<CellTable> {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
        let parts = ProcessParts {
            clock: Arc::clone(&clock),
            scope: Arc::new(MemoryScope::new(Arc::new(NoTools), false)),
            patterns: Arc::new(LogPatterns::new().unwrap()),
            meminfo: std::path::PathBuf::from("/no/such/meminfo"),
            processes: HostProcesses::new(std::path::PathBuf::from("/no/such/proc"), Arc::new(NoTools)),
            home: String::new(),
        };
        Arc::new(CellTable::new(parts, Arc::new(SplitGguf::new().unwrap()), clock))
    }

    fn range(base: i64, upper: i64) -> PortLease {
        PortLease::of(Some(&json!({"base": base, "upper": upper}))).unwrap()
    }

    #[test]
    fn a_port_a_cell_holds_is_no_other_cell_s_until_the_cell_goes() {
        let table = table();
        let (none, lease) = (BTreeSet::new(), range(22001, 22003));
        let first = table.at("c1");
        assert_eq!(table.lease(&first, &lease, &none, None, None), Ok(22001));
        let second = table.at("c2");
        assert_eq!(table.lease(&second, &lease, &none, None, None), Ok(22002), "the first cell holds 22001");
        assert_eq!(
            table.lease(&first, &lease, &none, None, None),
            Ok(22001),
            "a cell's own port is no other cell's: it may be its again"
        );
        assert_eq!(table.ports(), BTreeSet::from([22001, 22002]));
        table.drop_cell("c1");
        let third = table.at("c3");
        assert_eq!(
            table.lease(&third, &lease, &none, None, None),
            Ok(22001),
            "freed at the stop: the cell left the table, and its port with it"
        );
        table.release(&second);
        assert_eq!(second.port(), None, "a start that failed holds no port");
        assert_eq!(table.lease(&table.at("c4"), &lease, &none, None, None), Ok(22002), "and its port is free again");
        assert_eq!(table.lease(&table.at("c5"), &lease, &none, None, None), Ok(22003));
        assert_eq!(
            table.lease(&table.at("c6"), &lease, &none, None, None),
            Err("no free port for a cell in 22001–22003".to_string()),
            "every port held: refused, and nothing is taken"
        );
        assert_eq!(table.find("c6").and_then(|cell| cell.port()), None);
    }

    #[test]
    fn two_starts_at_once_never_take_one_port() {
        let table = table();
        let starts: Vec<_> = (0..24)
            .map(|at| {
                let table = Arc::clone(&table);
                std::thread::spawn(move || {
                    let cell = table.at(&format!("c{at}"));
                    table.lease(&cell, &range(22001, 22100), &BTreeSet::new(), None, None).unwrap()
                })
            })
            .collect();
        let ports: BTreeSet<i64> = starts.into_iter().map(|start| start.join().unwrap()).collect();
        assert_eq!(ports.len(), 24, "each start a port of its own: {ports:?}");
        assert_eq!(ports.last(), Some(&22024), "and the lowest ones");
    }

    #[test]
    fn a_cell_found_again_holds_the_port_it_was_found_on() {
        let table = table();
        let found = table.at("c22007");
        table.hold(&found, Some(22007));
        let lease = range(22007, 22008);
        assert_eq!(table.lease(&table.at("c9"), &lease, &BTreeSet::new(), None, None), Ok(22008));
        assert_eq!(Cell::words("c9", Some(22008)), ":22008", "a cell that holds a port is said by it");
        assert_eq!(Cell::words("c9", None), "c9", "and one that holds none by its name");
    }
}
