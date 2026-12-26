//! What the requests of each output are doing, as the proxy last said it in its state file (`state/agent-proxy-state.json`): the
//! requests waiting in an output's queue and since when, the answers it gives now, and when its last answer ended — what the rule of
//! turns of an on-demand group reads (issue #302). The proxy writes the file a quarter of a second after anything changed and every
//! 5 s at least; a file older than `STALE_SECONDS` is a proxy that does not say, and no turn is decided by it.
//!
//! What people write to the groups' assemblies on the machines' pages goes past the proxy, and is read beside its word (`Demand::pages`,
//! issue #746): one who writes to a model waits for its card in one queue with the programs (`Demand::of_cell`).

use super::view::CellView;
use crate::app::App;
use rules::Coerce;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

/// The requests of one output.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OutputDemand {
    /// How many wait in its queue.
    pub waiting: usize,
    /// When the oldest of them began to wait; none while none waits.
    pub waiting_since: Option<f64>,
    /// How many answers it gives now: a request past its queue.
    pub running: usize,
    /// When its last answer ended, of those the proxy still keeps; none where it keeps none.
    pub last_done: Option<f64>,
}

/// One reading of the proxy's state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Demand {
    /// When the proxy wrote it, its clock.
    pub at: f64,
    /// By the output's id.
    pub outputs: BTreeMap<String, OutputDemand>,
    /// What the machines' pages ask of the assemblies of the groups, by the assembly's cell, as of this reading (`PageMessages::demand`).
    pub pages: BTreeMap<String, OutputDemand>,
    /// The share of the checks of the nominations (#778), by the assembly's cell: a pass gives it (`wish_turn.rs`), and no reading of the proxy has it.
    pub(super) checks: BTreeMap<String, OutputDemand>,
}

impl OutputDemand {
    /// What both ask, in one queue.
    fn with(self, other: Self) -> Self {
        Self {
            waiting: self.waiting + other.waiting,
            waiting_since: self.waiting_since.into_iter().chain(other.waiting_since).min_by(f64::total_cmp),
            running: self.running + other.running,
            last_done: self.last_done.into_iter().chain(other.last_done).max_by(f64::total_cmp),
        }
    }
}

impl Demand {
    /// The phases of a request that talks to its output.
    const TALKING: [&'static str; 3] = ["upstream", "reading", "streaming"];

    /// The reading of the state file's document.
    pub fn of(state: &Value) -> Option<Self> {
        if state.get("missingDrains").is_some() {
            return None;
        }
        let at = state.get("time").and_then(Value::as_f64)?;
        // A fresh aggregate does not prove that every reader has seen the new hold yet.
        let at = state.get("oldestDrainAt").and_then(Value::as_f64).map_or(at, |older| older.min(at));
        let mut outputs: BTreeMap<String, OutputDemand> = BTreeMap::new();
        let agents = state.get("agents").and_then(Value::as_object).into_iter().flat_map(|agents| agents.values());
        for agent in agents {
            for item in agent.get("active").and_then(Value::as_array).into_iter().flatten() {
                let Some(output) = Self::output_of(item) else {
                    continue;
                };
                let phase = Coerce::text(item.get("phase"));
                let row = outputs.entry(output).or_default();
                if item.get("slotAt").is_some_and(|at| !at.is_null()) || Self::TALKING.contains(&phase.as_str()) {
                    row.running += 1;
                } else if phase == "queued" {
                    row.waiting += 1;
                    let since = item.get("queue").and_then(|queue| queue.get("since")).and_then(Value::as_f64);
                    let since = since.or_else(|| item.get("startedAt").and_then(Value::as_f64));
                    row.waiting_since = match (row.waiting_since, since) {
                        (Some(kept), Some(since)) => Some(kept.min(since)),
                        (kept, since) => kept.or(since),
                    };
                }
            }
            for item in agent.get("recent").and_then(Value::as_array).into_iter().flatten() {
                let (Some(output), Some(done)) = (Self::output_of(item), item.get("finishedAt").and_then(Value::as_f64)) else {
                    continue;
                };
                let row = outputs.entry(output).or_default();
                row.last_done = Some(row.last_done.map_or(done, |kept| kept.max(done)));
            }
        }
        Some(Self { at, outputs, ..Self::default() })
    }

    /// One request of the assembly `cell` more, which came at `now`.
    pub(crate) fn asks(&mut self, cell: &str, now: f64) {
        let said = self.pages.entry(cell.to_string()).or_default();
        said.waiting += 1;
        said.waiting_since.get_or_insert(now);
    }

    fn output_of(item: &Value) -> Option<String> {
        item.get("routedOutputId").and_then(Value::as_str).filter(|id| id.starts_with("mm:")).map(str::to_string)
    }

    /// The requests of output `id`; nothing of them is known is none waiting and none running.
    pub fn of_output(&self, id: &str) -> OutputDemand {
        // absent-ok: an output the proxy names in no request has none, in a reading that is fresh (`ProxyDemand::read`).
        self.outputs.get(id).cloned().unwrap_or_default()
    }

    /// What the machines' pages alone ask of the assembly `cell`.
    pub fn of_page(&self, cell: &str) -> OutputDemand {
        // absent-ok: this controller keeps every message of a page itself, and names each assembly one of them asks.
        self.pages.get(cell).cloned().unwrap_or_default()
    }

    /// The requests of a group's assembly: the programs' and the pages' in one queue, and a check's behind them.
    pub fn of_cell(&self, cell: &CellView) -> OutputDemand {
        // absent-ok: most assemblies are asked for by no check.
        self.live(cell).with(self.checks.get(&cell.cell).cloned().unwrap_or_default())
    }

    /// Those of them that somebody who works with the models sent: the programs' and the pages', and no check's.
    pub(super) fn live(&self, cell: &CellView) -> OutputDemand {
        self.of_output(&cell.output).with(self.of_page(&cell.cell))
    }
}

/// The last reading of the file, by the file's stamp: read again only when the proxy wrote it.
#[derive(Default)]
pub struct DemandMemory {
    kept: Mutex<Option<(SystemTime, Demand)>>,
}

impl DemandMemory {
    /// The reading let go: the next one reads the file whatever its stamp — a test writes it twice within one tick of the file system's clock.
    #[cfg(test)]
    pub fn forget(&self) {
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// The reader of the proxy's state file.
pub struct ProxyDemand<'app> {
    app: &'app App,
}

impl<'app> ProxyDemand<'app> {
    /// How old a reading may be and still be the proxy's word: it writes at least every 5 s.
    pub const STALE_SECONDS: f64 = rules::EntrySocket::STALE_SECONDS;

    /// The reader of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// What the proxy says now, and what the pages ask beside it; none where the proxy's file is gone, does not read, or is older than
    /// `STALE_SECONDS`: a proxy that does not say is not a proxy with no requests. The pages' share is read anew each time, whether or not
    /// the proxy wrote since; the reading's moment stays the proxy's own.
    pub fn read(&self) -> Option<Demand> {
        let mut demand = self.proxy_word()?;
        demand.pages = self.app.on_demand.pages.demand();
        Some(demand)
    }

    fn proxy_word(&self) -> Option<Demand> {
        let path = &self.app.paths.agent_proxy_state_file;
        let stamp = std::fs::metadata(path).and_then(|meta| meta.modified()).ok()?;
        let memory = &self.app.on_demand.demand;
        let mut kept = memory.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.as_ref().is_none_or(|(at, _)| *at != stamp) {
            let state: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
            *kept = Some((stamp, Demand::of(&state)?));
        }
        let demand = kept.as_ref().map(|(_, demand)| demand.clone())?;
        (self.app.now() - demand.at <= Self::STALE_SECONDS).then_some(demand)
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_proxy_s_requests_are_read_by_their_output() {
        let state = json!({"time": 1_000, "agents": {
            "client-a": {"active": [
                {"id": "1", "routedOutputId": "mm:a", "phase": "queued", "queue": {"since": 990.5}, "startedAt": 990},
                {"id": "2", "routedOutputId": "mm:a", "phase": "queued", "slotAt": 995.0, "queue": {"since": 980.0}},
                {"id": "3", "routedOutputId": "mm:b", "phase": "streaming", "startedAt": 970},
                {"id": "4", "routedOutputId": "cb:pool", "phase": "queued"},
                {"id": "5", "routedOutputId": "mm:b", "phase": "queued", "startedAt": 985},
            ], "recent": [{"routedOutputId": "mm:a", "finishedAt": 960}, {"routedOutputId": "mm:a", "finishedAt": 975}]},
            "client-b": {"active": [], "recent": [{"routedOutputId": "mm:b", "finishedAt": 999}]},
        }});
        let demand = Demand::of(&state).unwrap();
        assert_eq!(demand.at, 1_000.0);
        assert_eq!(
            Demand::of(&json!({"time": 1000, "oldestDrainAt": 996})).unwrap().at,
            996.0,
            "the new writer cannot confirm a hold on behalf of an older one"
        );
        assert_eq!(
            demand.of_output("mm:a"),
            OutputDemand { waiting: 1, waiting_since: Some(990.5), running: 1, last_done: Some(975.0) },
            "a request past its queue is an answer, not a wait"
        );
        assert_eq!(
            demand.of_output("mm:b"),
            OutputDemand { waiting: 1, waiting_since: Some(985.0), running: 1, last_done: Some(999.0) }
        );
        assert_eq!(demand.of_output("cb:pool"), OutputDemand::default(), "negative: a pool's own answer is no machine's output");
        assert_eq!(Demand::of(&json!({"agents": {}})), None, "negative: a file of no moment is no reading");
    }
}
