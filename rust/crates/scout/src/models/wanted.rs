//! Whether the work a shelf does for somebody is still wanted (issue #763). A start used to ask that before its files and after them: one
//! stopped between the two went on comparing copies for a quarter of an hour, and then copied its model of 64 GiB to the end of the file.

use super::ModelFetcher;
use super::last_copy::{Pair, Round};
use crate::errors::AppError;
use crate::http_client::Turns;
use crate::log::Log;
use crate::process::{CellLog, RunLog};
use os::clock::Clock;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Whether whoever asked for the work still wants it. A start wants its files while its cell stands (`CellTable::caller`); the copies of an
/// on-demand group and a question of the controller's are wanted always: no stop of a cell ends them.
#[derive(Clone, Default)]
pub struct Wanted(Option<Arc<dyn Fn() -> bool + Send + Sync>>);

impl Wanted {
    /// The words of a start stopped on its way.
    const STOPPED: &'static str = "the start was stopped";
    /// How often whoever waits looks whether it is worth waiting: a stop is heard within this.
    pub(super) const LOOK: Duration = Duration::from_millis(if cfg!(test) { 5 } else { 500 });

    /// Wanted for as long as `still` says so.
    pub fn while_it(still: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(still)))
    }

    /// Whether it is wanted now.
    pub fn still(&self) -> bool {
        (self.go_on())()
    }

    /// The same question, for whoever asks it as it waits.
    pub(super) fn go_on(&self) -> &dyn Fn() -> bool {
        match &self.0 {
            Some(still) => still.as_ref(),
            None => &|| true,
        }
    }

    /// Goes on, or the refusal of a start that was stopped.
    pub(super) fn check(&self) -> Result<(), AppError> {
        if self.still() { Ok(()) } else { Err(Self::stopped()) }
    }

    pub(super) fn stopped() -> AppError {
        AppError::with_status(Self::STOPPED, 409)
    }

    /// How a question to the controller waits for its answer: up to `limit` of silence, and no longer than `go_on` says.
    pub(super) fn turns(limit: Duration, go_on: &dyn Fn() -> bool) -> Turns<'_> {
        Turns { turn: Self::LOOK, limit, go_on }
    }
}

impl std::fmt::Debug for Wanted {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(if self.0.is_some() { "while its cell stands" } else { "always" })
    }
}

/// What whoever asked for files is told of them, a line each: a start puts the lines at the head of its cell's log, where the machine's page shows them.
#[derive(Debug, Clone, Default)]
pub struct Told {
    words: Arc<Mutex<Vec<String>>>,
    samples: Arc<Mutex<Vec<(PathBuf, u64)>>>,
}

impl Told {
    /// One line more. The scout's journal says it too.
    pub(super) fn hears(&self, words: &str) {
        Log::line(&format!("[llama-node] {words}"));
        self.words.lock().unwrap_or_else(PoisonError::into_inner).push(words.to_string());
    }

    pub(super) fn sample(&self, files: &[(PathBuf, u64)]) {
        self.samples.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(files);
    }

    /// Only an actual launch opens this log. Check all its kept files within one deadline, without delaying the process.
    pub(crate) fn run_log(&self, path: &Path, models: &Arc<ModelFetcher>) -> RunLog {
        let log = RunLog::new(path, self.lines());
        let copies = self.samples.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if copies.is_empty() {
            return log;
        }
        let models = Arc::clone(models);
        log.when_open(move |mut file| {
            let spawned = std::thread::Builder::new().name("start-copies".into()).spawn(move || {
                let round = Round::new(&models, ModelFetcher::START_ASKS, &|| true);
                for (path, bytes) in copies {
                    if matches!(round.standing(&path, bytes), Err(Pair::Other)) {
                        let words = format!("{}: the library has another file or cannot confirm that its file is complete. The assembly runs from the copy here. To use the library's file, stop the assembly and move the copy aside.", path.display());
                        Log::line(&format!("[llama-node] {words}"));
                        if let Err(error) = CellLog::note(&mut file, &words) {
                            Log::line(&format!("[llama-node] could not write the copy notice: {error}"));
                        }
                    }
                }
            });
            if let Err(error) = spawned {
                Log::line(&format!("[llama-node] could not compare the copies: {error}"));
            }
        })
    }

    /// The lines, in the order they were said.
    pub fn lines(&self) -> Vec<String> {
        self.words.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// For whom files are brought: the cell whose card shows the copy, whether it still wants them, and what it is told of them.
#[derive(Debug, Clone)]
pub struct Caller {
    /// The cell, by its name.
    pub cell: String,
    /// Whether it still wants them.
    pub wanted: Wanted,
    /// What was said of them so far.
    pub told: Told,
}

impl Caller {
    /// The cell `cell`, that wants its files for as long as `wanted` says, and was told nothing yet.
    pub fn new(cell: &str, wanted: Wanted) -> Self {
        Self { cell: cell.to_string(), wanted, told: Told::default() }
    }

    /// Files no stop of `cell` ends: the copies its on-demand group asked for.
    pub fn always(cell: &str) -> Self {
        Self::new(cell, Wanted::default())
    }
}

/// How long whoever asked for room waits until it is made: to a moment of the monotonic clock, and no longer than they want it.
pub struct Patience<'a> {
    /// The moment.
    pub until: f64,
    /// Whether they still want it.
    pub go_on: &'a dyn Fn() -> bool,
}

impl Patience<'_> {
    /// Goes on, or the words of why not.
    pub(super) fn lasts(&self, clock: &dyn Clock) -> Result<(), String> {
        if !(self.go_on)() {
            return Err(Wanted::STOPPED.into());
        }
        if self.is_over(clock) {
            return Err("model comparison in progress, check again".into());
        }
        Ok(())
    }

    /// Whether its moment has come.
    pub(super) fn is_over(&self, clock: &dyn Clock) -> bool {
        clock.monotonic() >= self.until
    }
}

/// What work does that nobody needs any more: it stands still for a few seconds, for a cell saved and started again finds its copy half way,
/// and then ends. From a stop to the end of its work there are five seconds at most: a look, these, and a look.
#[derive(Default)]
pub(super) struct Grace {
    over: Cell<bool>,
}

impl Grace {
    const SECONDS: f64 = 3.0;

    /// Goes on at once while the work is `needed`; else waits for somebody to need it. Once over it stays over: what was done is being undone.
    pub(super) fn goes_on(&self, clock: &dyn Clock, needed: impl Fn() -> bool) -> bool {
        let since = clock.monotonic();
        while !self.over.get() {
            // Read before the question: somebody who came for the work came before any later moment of the clock.
            let now = clock.monotonic();
            if needed() {
                return true;
            }
            if now - since >= Self::SECONDS {
                self.over.set(true);
            } else {
                std::thread::sleep(Wanted::LOOK);
            }
        }
        false
    }
}
