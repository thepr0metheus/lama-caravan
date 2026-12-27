//! Batch refresh for nominations. The cards establish model identities before the boards and
//! the shared index list are read. One thread drains the queue, including requests that joined it.
use super::arena::Arena;
use super::cards::{CardPass, Pace};
use super::kept::KeptReadings;
use super::kodus::Kodus;
use super::livebench::LiveBench;
use super::ours::OurModel;
use super::quality::QualityIndex;
use super::sources::Reading;
use crate::app::App;
use plumbing::Log;
use std::sync::Arc;

/// One source's read: the whole of it, from fetch to parsed rows.
type Reader = fn(&App) -> Result<Reading, String>;

/// The reading.
pub(super) struct BenchRefresh<'app> {
    app: &'app App,
    /// How long the models' cards may take.
    pace: Pace,
}

impl<'app> BenchRefresh<'app> {
    /// The sources the page reads itself, in the order a reading takes them.
    const SOURCES: [(&'static str, Reader); 3] =
        [("livebench", |app| LiveBench::of(app).read()), (Arena::ID, |app| Arena::of(app).read()), (Kodus::ID, Kodus::read)];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app, pace: Pace::OWN }
    }

    /// The ids of the sources, in their order.
    pub fn ids() -> impl Iterator<Item = &'static str> {
        Self::SOURCES.into_iter().map(|(id, _)| id)
    }

    /// Queue cards only for participants eligible for external scores.
    pub(super) fn nominations(&self, models: Vec<OurModel>) {
        if CardPass::due(self.app, &models, self.app.now()) {
            let mut held = self.app.bench_page.held();
            if !held.cards_loading {
                held.pending_cards = Some(models);
            }
        }
        let columns = QualityIndex::of(self.app).columns_due().then_some(QualityIndex::ID);
        self.due_for(Self::ids().chain(columns));
    }

    fn due_for(&self, ids: impl Iterator<Item = &'static str>) {
        let sources: Vec<&'static str> = {
            // The time of now after the turn at the states: an answer that came meanwhile is not later than it.
            let held = self.app.bench_page.held();
            let now = self.app.now();
            ids.filter(|id| held.states.get(*id).is_none_or(|state| !state.loading && state.tried.due(now))).collect()
        };
        if sources.is_empty() && self.app.bench_page.held().pending_cards.is_none() {
            return;
        }
        if let Err(words) = self.read(sources.into_iter()) {
            Log::line(&format!("benchmarks page: the read did not start: {words}"));
        }
    }

    /// Marks `sources` as being read, so that a state asked for right after says so, and starts a reading unless one runs: that one takes
    /// them then.
    fn read(&self, sources: impl Iterator<Item = &'static str>) -> Result<(), String> {
        let runs = self.mark(sources);
        if !runs {
            self.start()?;
        }
        Ok(())
    }

    /// Mark the sources pending and return whether a thread is already draining the queue.
    fn mark(&self, sources: impl Iterator<Item = &'static str>) -> bool {
        let mut held = self.app.bench_page.held();
        for id in sources {
            held.states.entry(id.to_string()).or_default().loading = true;
        }
        std::mem::replace(&mut held.reading, true)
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
        let (cards, kept) = (CardPass { app, pace }, KeptReadings::of(app));
        while let Some(work) = turn.next() {
            match work {
                Work::Cards(models) => {
                    cards.read(&models);
                    app.bench_page.held().cards_loading = false;
                    kept.save();
                }
                Work::Source(id, read) => {
                    turn.put(id, read(app));
                    kept.save();
                }
                Work::Columns => {
                    QualityIndex::of(app).read_columns();
                    if let Some(state) = app.bench_page.held().states.get_mut(QualityIndex::ID) {
                        state.loading = false;
                    }
                }
            }
        }
    }
}

/// The index list has its own disk cache and retry time, but shares the turn and its cancellation.
enum Work {
    Cards(Vec<OurModel>),
    Source(&'static str, Reader),
    Columns,
}

/// The one reading's turn. It ends when no source waits any more, and is let go when its thread breaks off or never starts: the sources
/// it leaves are not said to be reading for good.
struct Turn<'app> {
    app: &'app App,
    over: bool,
}

impl Turn<'_> {
    /// The next source that waits. When none does the turn ends in the same breath: what is asked for after that starts a reading of its own.
    fn next(&mut self) -> Option<Work> {
        let mut held = self.app.bench_page.held();
        if let Some(models) = held.pending_cards.take() {
            held.cards_loading = true;
            return Some(Work::Cards(models));
        }
        let next = BenchRefresh::SOURCES.into_iter().find(|(id, _)| held.states.get(*id).is_some_and(|state| state.loading));
        if let Some((id, read)) = next {
            return Some(Work::Source(id, read));
        }
        if held.states.get(QualityIndex::ID).is_some_and(|s| s.loading) {
            return Some(Work::Columns);
        }
        held.reading = false;
        self.over = true;
        None
    }

    /// Puts down what came of a source.
    fn put(&self, id: &str, came: Result<Reading, String>) {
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
        held.pending_cards = None;
        held.cards_loading = false;
        held.states.values_mut().for_each(|state| state.loading = false);
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
