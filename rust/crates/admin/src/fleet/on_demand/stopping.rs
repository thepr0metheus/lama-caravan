//! A stop the switch asks of a machine, on a thread of its own (issue #772). A machine has 40 s to answer one (`ScoutStart::stop`), and one that froze
//! takes them all. Asked within a pass, under the lock that every group and every door to them waits for (`OnDemandMemory::membership`), it held up
//! the groups of the other machines, the settings of their assemblies and the page's list. And a machine that asked whether its fallen assembly may
//! start again heard no answer in time, and started it on a card given to another. The pass asks, goes on, and reads at a later one what became of
//! the stop. Until then the assembly stays held: it is gone in a moment, whoever changes their mind.

use super::lane::Lane;
use super::switch::{GroupSwap, OnDemandSwitch};
use super::view::GroupView;
use crate::app::App;
use plumbing::log::Log;
use rules::AppError;
use std::sync::{Arc, OnceLock};

/// What became of a stop.
#[derive(Debug, Clone)]
struct StopEnd {
    /// Whether the machine stopped the assembly, or its words where it did not.
    said: Result<(), AppError>,
    /// When it ended; none for one that was over as it was asked.
    at: Option<f64>,
}

/// A stop asked of a machine.
#[derive(Debug, Clone)]
pub struct StopAsked(Arc<OnceLock<StopEnd>>);

impl StopAsked {
    /// One that is over already.
    pub fn over(said: Result<(), AppError>) -> Self {
        Self(Arc::new(OnceLock::from(StopEnd { said, at: None })))
    }

    /// `stop` made on a thread of its own.
    pub(super) fn on_its_way(app: &App, stop: impl FnOnce(&App) -> Result<(), AppError> + Send + 'static) -> Self {
        let asked = Self(Arc::default());
        // Moved into the thread, and dropped with it where there is none, or where it broke off: a stop nobody ends would hold the card for ever.
        let promise = StopPromise(asked.clone());
        let Some(app) = app.shared() else {
            return asked;
        };
        let started = std::thread::Builder::new().name("group-stop".to_string()).spawn(move || {
            let said = stop(&app);
            promise.keep(said, app.now());
        });
        if let Err(error) = started {
            Log::line(&format!("[on-demand] no thread for a stop: {error}"));
        }
        asked
    }

    /// What the machine said, and when; none while it has not answered. One over as it was asked ended `now`.
    pub(super) fn end(&self, now: f64) -> Option<(Result<(), AppError>, f64)> {
        // absent-ok: such a one has no moment of its own.
        self.0.get().map(|end| (end.said.clone(), end.at.unwrap_or(now)))
    }
}

/// The word a stop's thread owes.
struct StopPromise(StopAsked);

impl StopPromise {
    fn keep(&self, said: Result<(), AppError>, at: f64) {
        // Told once: this is the only thread that says it.
        drop((self.0).0.set(StopEnd { said, at: Some(at) }));
    }
}

impl Drop for StopPromise {
    fn drop(&mut self) {
        // Nothing where the word was kept.
        drop((self.0).0.set(StopEnd { said: Err(AppError::new("the stop was not made: its thread is gone")), at: None }));
    }
}

/// The stop under way of an assembly that leaves a card.
#[derive(Debug, Clone)]
pub(super) struct Stopping {
    /// The assembly.
    pub(super) cell: String,
    /// The process its machine named as it was asked: a report of before may come after the stop.
    pub(super) pid: Option<i64>,
    /// When it was asked.
    pub(super) asked_at: f64,
    pub(super) said: StopAsked,
}

/// A stop that ended.
pub(super) struct Stopped {
    /// What was asked.
    pub(super) asked: Stopping,
    /// Whether the machine stopped it, or its words where it did not.
    pub(super) said: Result<(), AppError>,
    /// When it ended.
    pub(super) at: f64,
}

impl Lane {
    /// Whether its swap asked a stop: it goes through then. One whose stop is under way is let back to nobody, and one that stopped is gone.
    pub(super) fn stops(&self) -> bool {
        self.stopping.is_some() || !self.stopped.is_empty()
    }
}

impl GroupSwap {
    /// Whether the swap of card `card` asked a stop (`Lane::stops`).
    pub(super) fn stops_on(&self, card: u32) -> bool {
        self.lanes.get(&card).is_some_and(Lane::stops)
    }
}

impl OnDemandSwitch<'_> {
    /// What became of the stop of `cell`, which leaves card `card`: asked now, where it is not under way yet. None while its machine has not answered.
    pub(super) fn stopped(&self, view: &GroupView, swap: &mut GroupSwap, card: u32, cell: &str) -> Option<Stopped> {
        let lane = swap.lanes.entry(card).or_default();
        let asked = lane.stopping.take().unwrap_or_else(|| Stopping {
            cell: cell.to_string(),
            pid: view.cell(cell).and_then(|cell| cell.pid),
            asked_at: self.app.now(),
            said: self.hands.stop(&view.group.host, cell),
        });
        let Some((said, at)) = asked.said.end(self.app.now()) else {
            lane.stopping = Some(asked);
            return None;
        };
        Some(Stopped { asked, said, at })
    }
}
