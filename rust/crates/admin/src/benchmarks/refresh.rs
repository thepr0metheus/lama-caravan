//! The reading behind the benchmarks page (#776): what is asked for again and when, and the one thread that asks.
//!
//! A page that opens asks how the sources stand, and that question has what is due read (`Attempt::due`): a source or a model's card that
//! was never read, is older than twelve hours, or failed ten minutes ago or more; and the list of the index, when a model was not looked for
//! on it. The button has every source read. One reading runs at a time, and what is asked for while it runs joins it.
//!
//! The cards come first and take thirty seconds at the most (`Pace`): the page looks again only while a source is reading, so the names must
//! be there before the last source is, and a hub that is silent holds the sources up no longer than that. The index of Artificial
//! Analysis comes last, when the reading is over for the page: its site may be silent, and the next reading does not wait.

use super::arena::Arena;
use super::cards::{CardPass, Pace};
use super::coding::CodingAgents;
use super::livebench::LiveBench;
use super::naming::{BenchName, Naming};
use super::osworld::OsWorld;
use super::ours::{OurModel, OurModels};
use super::quality::{OpenLeaderboard, QualityIndex};
use super::sources::{Reading, Shortfall};
use super::swebench::SweBench;
use super::tau::TauBench;
use super::terminal::TerminalBench;
use crate::app::App;
use plumbing::Log;
use std::sync::Arc;

/// One source's read: the whole of it, from fetch to parsed rows.
type Reader = fn(&App) -> Result<Reading, Shortfall>;

/// The reading.
pub(super) struct BenchRefresh<'app> {
    app: &'app App,
    /// How long the models' cards may take.
    pace: Pace,
}

impl<'app> BenchRefresh<'app> {
    /// The sources the page reads itself, in the order a reading takes them.
    const SOURCES: [(&'static str, Reader); 7] = [
        ("livebench", |app| Ok(LiveBench::of(app).read()?)),
        (Arena::ID, |app| Arena::of(app).read()),
        ("swebench", |app| Ok(SweBench::of(app).read()?)),
        ("tbench", |app| Ok(TerminalBench::of(app).read()?)),
        ("tau", |app| Ok(TauBench::of(app).read()?)),
        ("osworld", |app| Ok(OsWorld::of(app).read()?)),
        ("aa-coding", |app| Ok(CodingAgents::of(app).read()?)),
    ];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app, pace: Pace::OWN }
    }

    /// The ids of the sources, in their order.
    pub fn ids() -> impl Iterator<Item = &'static str> {
        Self::SOURCES.into_iter().map(|(id, _)| id)
    }

    /// Has every source read: gives those that were not waiting for it already.
    pub fn all(&self) -> Result<Vec<&'static str>, String> {
        self.read(Self::ids())
    }

    /// Has what is due read, and nothing when nothing is.
    pub fn due(&self) {
        let now = self.app.now();
        let sources: Vec<&'static str> = {
            let held = self.app.bench_page.held();
            Self::ids().filter(|id| held.states.get(*id).is_none_or(|state| !state.loading && state.tried.due(now))).collect()
        };
        if sources.is_empty() && !self.names_due(now) {
            return;
        }
        if let Err(words) = self.read(sources.into_iter()) {
            Log::line(&format!("benchmarks page: the read did not start: {words}"));
        }
    }

    /// Whether a model has something read though no source is due: a card its name waits for, or the index.
    fn names_due(&self, now: f64) -> bool {
        let ours = OurModels::of(self.app).list();
        let index = || QualityIndex::of(self.app).due(Self::names(self.app, &ours).iter().filter_map(BenchName::slug));
        CardPass::due(self.app, &ours, now) || index()
    }

    /// Whose scores each of `models` bears, as the cards that came have it.
    fn names(app: &App, models: &[OurModel]) -> Vec<BenchName> {
        let cards = app.bench_page.cards.said();
        let naming = Naming { memory: &app.bench, cards: &cards };
        models.iter().map(|model| model.bench_name(&naming)).collect()
    }

    /// Marks `sources` as being read, so that a state asked for right after says so, and starts a reading unless one runs: that one takes
    /// them then.
    fn read(&self, sources: impl Iterator<Item = &'static str>) -> Result<Vec<&'static str>, String> {
        let (marked, runs) = self.mark(sources);
        if !runs {
            self.start()?;
        }
        Ok(marked)
    }

    /// Those of `sources` that were not marked yet, and whether a reading was running.
    fn mark(&self, sources: impl Iterator<Item = &'static str>) -> (Vec<&'static str>, bool) {
        let mut held = self.app.bench_page.held();
        let mut marked = Vec::new();
        for id in sources {
            let state = held.states.entry(id.to_string()).or_default();
            if !state.loading {
                state.loading = true;
                marked.push(id);
            }
        }
        (marked, std::mem::replace(&mut held.reading, true))
    }

    fn start(&self) -> Result<(), String> {
        // Let go when no thread takes it: the sources' states are again what they were.
        let turn = Turn { app: self.app, over: false };
        let app = self.app.shared().ok_or_else(|| "the controller is ending".to_string())?;
        let (thread, pace) = (std::thread::Builder::new().name("bench-page-read".to_string()), self.pace);
        thread.spawn(move || Self::run(&app, pace)).map_err(|error| error.to_string())?;
        turn.handed_over();
        Ok(())
    }

    /// The thread's work. A failure is the source's own state; it never takes another source's reading away.
    fn run(app: &Arc<App>, pace: Pace) {
        let mut turn = Turn { app, over: false };
        let ours = OurModels::of(app).list();
        CardPass { app, pace }.read(&ours);
        while let Some((id, read)) = turn.next() {
            turn.put(id, read(app));
        }
        QualityIndex::of(app).read(Self::names(app, &ours).iter().filter_map(BenchName::slug));
        OpenLeaderboard::of(app).ensure();
    }
}

/// The one reading's turn. It ends when no source waits any more, and is let go when its thread breaks off or never starts: the sources
/// it leaves are not said to be reading for good.
struct Turn<'app> {
    app: &'app App,
    over: bool,
}

impl Turn<'_> {
    /// The next source that waits. When none does the turn ends in the same breath: what is asked for after that starts a reading of its own.
    fn next(&mut self) -> Option<(&'static str, Reader)> {
        let mut held = self.app.bench_page.held();
        let next = BenchRefresh::SOURCES.into_iter().find(|(id, _)| held.states.get(*id).is_some_and(|state| state.loading));
        if next.is_none() {
            held.reading = false;
            self.over = true;
        }
        next
    }

    /// Puts down what came of a source.
    fn put(&self, id: &str, came: Result<Reading, Shortfall>) {
        let now = self.app.now();
        self.app.bench_page.held().states.entry(id.to_string()).or_default().came(came, now);
    }

    /// The thread that started has the turn now.
    fn handed_over(mut self) {
        self.over = true;
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        if self.over {
            return;
        }
        let mut held = self.app.bench_page.held();
        held.reading = false;
        held.states.values_mut().for_each(|state| state.loading = false);
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
