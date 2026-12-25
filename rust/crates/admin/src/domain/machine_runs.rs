//! What a report of a machine makes of its runs (issue #737): which processes went on, which began, which ended and when. The one rule of it: the
//! strip under a card's name, the row of an assembly and the sums of both go by the runs it says (`domain/run_record.rs`).
//!
//! A run is a process of a cell: one number, one start. Another number is another process, however close the two starts. The same number with a
//! start after the report before is another too: machines give a number out again. The same number that says it began before that report is the
//! process that was there: a clock was put right, or the machine was silent meanwhile. A scout that says no number is told by the start, and one
//! that says neither by the cell alone. Files that are copied before a start are no run yet; a start that failed is one, once it had a process.
//!
//! Nobody says when a process ended: it was there at one report and is gone at the next. It ended by then, and before the next process of its
//! cell or its card began. A machine that was silent longer than a report speaks may have ended it at any moment of its silence: what is
//! known is that it ran at the last report before, and there its run ends.

use super::run_lines::{End, Run, Silent};
use crate::fleet::reports::HostReport;
use rules::Coerce;
use serde_json::Value;

/// A process of a cell, as a report of its machine names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    /// Its cell.
    pub cell: String,
    /// Its number on the machine; none from a scout that says none.
    pub pid: Option<i64>,
    /// When it began (`HostReport::started`); none where its scout does not say how long it runs.
    pub from: Option<i64>,
    /// The cards its machine finds it on; none while it holds no memory of one, or where the machine did not say.
    pub cards: Option<Vec<u32>>,
}

impl Process {
    /// The process a report's `node` of `cell` names; none where it names none: its files are still copied, it was stopped, it died.
    pub fn of(cell: &str, node: &Value, cards: Option<Vec<u32>>) -> Option<Self> {
        let number = |key: &str| node.get(key).and_then(Value::as_i64).filter(|said| *said > 0);
        let running = Coerce::truthy(node.get("running"));
        running.then(|| Self { cell: cell.to_string(), pid: number("pid"), from: number("startedAt"), cards })
    }

    /// Whether two moments of a start are one, as near as two reports put it.
    fn one_start(was: i64, is: i64) -> bool {
        (was - is).abs() <= HostReport::STEADY_SECONDS
    }

    /// Whether it is the process of `run`, which was there at the report heard at `before`: one that began after that report was not. One that
    /// says another start before it is: the two would have stood there at once.
    fn goes_on(&self, run: &Run, before: i64) -> bool {
        let number = run.pid.zip(self.pid).is_none_or(|(was, is)| was == is);
        let start = self.from.is_none_or(|is| match run.from {
            Some(was) => Self::one_start(was, is) || is < before - HostReport::STEADY_SECONDS,
            None => is <= before + HostReport::STEADY_SECONDS,
        });
        self.cell == run.cell && number && start
    }

    /// Whether it is the process of `run`, which is said to be over: a report missed it. Nothing is taken for granted: one that says neither a
    /// number nor a start is not told from the next one of its cell.
    fn came_back(&self, run: &Run) -> bool {
        let number = run.pid.zip(self.pid).map(|(was, is)| was == is);
        let start = run.from.zip(self.from).map(|(was, is)| Self::one_start(was, is));
        self.cell == run.cell && [number, start].into_iter().flatten().reduce(|one, other| one && other) == Some(true)
    }

    /// Its run, which begins with this report.
    fn begins(&self, id: i64, settled: Settled) -> Run {
        let Settled { name, cards, kept } = settled;
        let (found, cards) = (self.cards.is_some(), self.cards.clone().or(cards));
        Run { id, cell: self.cell.clone(), name, kept, cards, found, pid: self.pid, from: self.from, end: None }
    }

    /// `run`, which is of this process, with what this report adds to it: what was not known of it, the cards it is found on, and what its
    /// assembly is called, once the controller keeps a record of it.
    fn tells(&self, run: &Run, settle: impl FnOnce() -> Settled) -> Run {
        let mut now = Run { pid: run.pid.or(self.pid), from: run.from.or(self.from), end: None, ..run.clone() };
        if let Some(cards) = &self.cards {
            let was = now.cards.take().filter(|_| now.found);
            let mut all: Vec<u32> = was.into_iter().flatten().chain(cards.iter().copied()).collect();
            all.sort_unstable();
            all.dedup();
            (now.cards, now.found) = (Some(all), true);
        }
        if !now.kept
            && let Settled { name, cards, kept: true } = settle()
        {
            now.cards = now.cards.take().filter(|_| now.found).or(cards);
            (now.name, now.kept) = (name, true);
        }
        now
    }
}

/// What a report says of the deaths of a cell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Told {
    /// How many its scout counted, and the moment of the last by its machine's clock; none where it noted none.
    pub note: Option<(i64, Option<Value>)>,
    /// Whether the cell is named fallen.
    pub fallen: bool,
}

impl Told {
    /// Of a report's `node` of a cell, `fallen` or not.
    pub fn of(node: &Value, fallen: bool) -> Self {
        let note = node.get("crash").and_then(|crash| Some((crash.get("count")?.as_i64()?, crash.get("at").cloned())));
        Self { note, fallen }
    }

    /// The count alone.
    fn count(&self) -> i64 {
        self.note.as_ref().map_or(0, |(count, _)| *count) // absent-ok: a scout that noted no death counted none
    }
}

/// What the scout's count of the deaths of a cell (`crash.count`) says from one report to the next. The scout says that a process is gone at once,
/// and counts its death at its watchdog's next pass: a report between the two names the cell fallen with the count of before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Falls {
    /// The cell.
    pub cell: String,
    /// The count at the report before; 0 where nothing was counted.
    pub was: i64,
    /// The count now.
    pub is: i64,
    /// How many processes of it died between the two.
    pub died: usize,
    /// Whether the cell was named fallen at the report before: a death waits for its count only while every report since names it so.
    pub was_fallen: bool,
    /// Whether it is now.
    pub fallen: bool,
}

impl Falls {
    /// The most deaths of one cell between two reports of a machine heard steadily: its watchdog waits 10 s before each start, and a report
    /// speaks for three minutes. A count past that is no count of deaths.
    const MOST: i64 = 20;

    /// Of `cell`, from what the report before told to what this one tells. A start by hand begins the count anew.
    pub fn of(cell: &str, before: &Told, now: &Told) -> Self {
        let died = match (&before.note, &now.note) {
            (_, None) => 0,
            (Some(was), Some(is)) if was == is => 0,
            (Some((was, _)), Some((is, _))) if is > was => is - was,
            (_, Some((is, _))) => *is,
        };
        Self {
            cell: cell.to_string(),
            died: usize::try_from(died.clamp(0, Self::MOST)).unwrap_or(0), // absent-ok: a number between the two is always one
            was: before.count(),
            is: now.count(),
            was_fallen: before.fallen,
            fallen: now.fallen,
        }
    }
}

/// What the controller itself knows of an assembly: what it is called, and the cards a start of it lands on, none where its settings do not
/// say them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    /// Its name.
    pub name: String,
    /// The cards of its start.
    pub cards: Option<Vec<u32>>,
    /// Whether the controller keeps a record of it. A cell a scout started for a controller before this one has none until it is taken over.
    pub kept: bool,
}

/// What a report says of its machine's runs, beside the report before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunReport {
    /// When it was heard.
    pub at: i64,
    /// When the machine was heard before it.
    pub before: i64,
    /// Whose silence stood between the two, where it was longer than a report speaks.
    pub silent: Option<Silent>,
    /// The processes it names.
    pub processes: Vec<Process>,
    /// What became of the scout's count of each cell it names.
    pub falls: Vec<Falls>,
}

impl RunReport {
    /// Every run it says something new of, whole, as it is from now on: the ones that ended, then the ones it tells more of and the ones that
    /// begin. `open` are the runs of the machine at the report before, `last` is the last run of a cell that is over, `settle` what the controller
    /// knows of a cell — asked as its run begins, for its settings may be changed or deleted while it goes on —, `number` the number of a new run.
    pub fn changes(
        &self,
        open: &[Run],
        last: impl Fn(&str) -> Option<Run>,
        settle: impl Fn(&str) -> Settled,
        mut number: impl FnMut() -> i64,
    ) -> Vec<Run> {
        let mut gone = open.to_vec();
        let (mut told, mut began) = (Vec::new(), Vec::new());
        for process in &self.processes {
            let here = gone.iter().position(|run| process.goes_on(run, self.before)).map(|at| gone.remove(at));
            let Some(run) = here.or_else(|| last(&process.cell).filter(|run| process.came_back(run))) else {
                began.push(process.begins(number(), settle(&process.cell)));
                continue;
            };
            let now = process.tells(&run, || settle(&process.cell));
            told.extend((now != run).then_some(now));
        }
        let mut said: Vec<Run> = gone.iter().map(|run| self.over(run, &began)).collect();
        for falls in &self.falls {
            for _ in 0..falls.died.saturating_sub(Self::known(falls, open, &gone, &last)) {
                let Settled { name, cards, kept } = settle(&falls.cell);
                let cell = falls.cell.clone();
                let unheard = Run { id: number(), cell, name, kept, cards, found: false, pid: None, from: None, end: None };
                said.push(self.over(&unheard, &began));
            }
        }
        said.append(&mut told);
        said.append(&mut began);
        said
    }

    /// How many of the deaths counted now are of runs that were heard: of the one that is `gone` with this report; or, where the cell ran nothing
    /// at the report before, of the one that was gone already and not counted yet. The others are starts that began and died unheard.
    fn known(falls: &Falls, open: &[Run], gone: &[Run], last: impl Fn(&str) -> Option<Run>) -> usize {
        let of_cell = |runs: &[Run]| runs.iter().filter(|run| run.cell == falls.cell).count();
        let waited = || falls.was_fallen && last(&falls.cell).and_then(|run| run.end?.uncounted) == Some(falls.was);
        if of_cell(open) == 0 { usize::from(waited()) } else { of_cell(gone) }
    }

    /// `run`, which is gone from this report; `began` are the runs it names first.
    fn over(&self, run: &Run, began: &[Run]) -> Run {
        let heard = self.silent.is_none();
        let at = if heard {
            let since = began.iter().filter(|next| next.meets(run)).filter_map(|next| next.from);
            // A start said to be older than the report before is no start that followed this run.
            since.filter(|from| *from >= self.before - HostReport::STEADY_SECONDS).min().unwrap_or(self.at)
        } else {
            self.before
        };
        let at = run.from.map_or(at, |from| at.max(from));
        let falls = self.falls.iter().find(|falls| falls.cell == run.cell);
        let uncounted = falls.filter(|falls| falls.fallen && falls.died == 0).map(|falls| falls.is);
        Run { end: Some(End { at, heard, uncounted }), ..run.clone() }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
