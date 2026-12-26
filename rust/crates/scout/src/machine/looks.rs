//! How long an answer about the machine is kept: for a while, and about the cards only as long as the cells' runs stand as they were when it
//! was asked (issue #751).

use rules::Coerce;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// An answer kept for a while, and when it was asked: 0 for never.
#[derive(Debug, Default)]
pub(super) struct Kept<T> {
    pub(super) answer: T,
    pub(super) at: f64,
}

impl<T: Clone> Kept<T> {
    pub(super) fn fresh(&self, now: f64, lasts: f64) -> Option<T> {
        (self.at != 0.0 && now - self.at < lasts).then(|| self.answer.clone())
    }
}

/// The cells' runs on this machine, in words that change when one comes, answers its health or goes: what moves the cards' memory by this
/// scout's own doing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunsNow {
    /// Each cell, the process it has, and whether that one still loads.
    pub cells: Vec<(String, Option<i64>, bool)>,
    /// How many cells were stopped so far: a stop also ends processes no cell held.
    pub stopped: u64,
}

/// Who knows the cells' runs.
pub trait RunsHere: Send + Sync {
    /// The runs as they stand now.
    fn runs(&self) -> RunsNow;
}

/// An answer about the cards: good for the runs it was asked with and no others (issue #751). A look of before a stop refused the start right
/// after it, and one of before a load let a second model onto a card the first had just filled.
#[derive(Debug, Default)]
pub(super) struct OfRuns<T> {
    kept: Kept<T>,
    runs: RunsNow,
    /// Whether the look before this one was asked with the same runs.
    settled: bool,
}

impl<T: Clone> OfRuns<T> {
    /// How long the first look after a change is kept: the driver may give the memory of a process back a moment after it is gone.
    const FIRST_LASTS: f64 = 2.0;

    pub(super) fn fresh(&self, runs: &RunsNow, now: f64, lasts: f64) -> Option<T> {
        let lasts = if self.settled { lasts } else { Self::FIRST_LASTS };
        self.kept.fresh(now, lasts).filter(|_| self.runs == *runs)
    }

    pub(super) fn keep(&mut self, answer: T, runs: RunsNow, now: f64) {
        *self = Self { kept: Kept { answer, at: now }, settled: self.runs == runs, runs };
    }
}

/// One look at the cards and at what the processes on them hold: figures of one moment (issue #761). Read apart, each kept for a time of its own, they gave
/// a card free as before a model grew beside a model that held its memory already, and a second one was put into room that was not there.
#[derive(Debug, Clone, Default)]
pub struct CardsLook {
    /// What each process holds on each card (`GpuProbe::apps_read`); none where `nvidia-smi` did not answer that.
    pub apps: Option<Vec<Value>>,
    /// The cards; none where nothing names one.
    pub cards: Vec<Value>,
    /// Why `nvidia-smi` named no card, in its own words; "" when it named them, or is not installed here.
    pub error: String,
    /// When they were asked, by this machine's clock: a run that was ready by then holds what they say.
    pub at: f64,
}

impl CardsLook {
    /// The look at `at`, its two answers put together as of one moment. The processes were asked first: memory one of them gave back before the cards were asked is free of the
    /// card and still said to be held, and a second model was put into room counted twice (#772). It is taken as held: the next look, five seconds later at most, says it free.
    pub fn of(apps: Option<Vec<Value>>, mut cards: Vec<Value>, error: String, at: f64) -> Self {
        // One figure of a process on a card: `nvidia-smi` may name it twice, by its two kinds of work.
        let mut held: BTreeMap<(String, i64), i64> = BTreeMap::new();
        for app in apps.iter().flatten() {
            if let (Some(pid), Some(mib)) = (app.get("pid").and_then(Value::as_i64), app.get("usedMiB").and_then(Value::as_i64)) {
                let one = held.entry((Coerce::text(app.get("gpuUuid")), pid)).or_default();
                *one = mib.max(*one);
            }
        }
        for card in &mut cards {
            let uuid = Coerce::text(card.get("uuid"));
            let by_processes: i64 = held.iter().filter(|((on, _), _)| *on == uuid).map(|(_, mib)| mib).sum();
            let figure = |key: &str| card.get(key).and_then(Coerce::int);
            let (Some(used), Some(free)) = (figure("memoryUsedMiB"), figure("memoryFreeMiB")) else {
                continue;
            };
            let twice = by_processes - used;
            if twice > 0 {
                Coerce::put(card, "memoryUsedMiB", json!(by_processes.to_string()));
                Coerce::put(card, "memoryFreeMiB", json!((free - twice).max(0).to_string()));
            }
        }
        Self { apps, cards, error, at }
    }
}
