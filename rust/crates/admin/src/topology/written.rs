//! What the clients' file holds of the routers' outputs, and the write of them that is owed (issue #769). The proxy goes by that file: a model marked
//! stopped answers nobody, one held for another keeps its requests waiting. A write the file refused was forgotten, so a model started meanwhile was
//! refused for good after the file was repaired, and a group stopped a model its requests still came to and held those of the one it had started.

use plumbing::Log;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// What the outputs were last written with, whoever wrote them.
#[derive(Default)]
pub struct WrittenOutputs {
    /// Only followers take this turn. Readers of published marks never wait for a model probe.
    pub(super) following: Mutex<()>,
    written: Mutex<Written>,
}

#[derive(Default)]
struct Written {
    /// The marks of the on-demand groups and of the engines' moves. A pass of the groups that remembered its own writes alone left a mark of a moment
    /// before in the file, and the requests went to a model that was no more (#755).
    marks: BTreeMap<String, Value>,
    owed: Option<Owed>,
    /// When the file last took outputs it was owed; the start of time while it never was.
    back: f64,
    /// Whether the journal was told of the write that failed.
    told: bool,
    /// What they were last brought in line with; none before the first look.
    seen: Option<Seen>,
    /// The models at work that had not said what they are as they were assembled. The file is whole, and nobody waits: nothing here is owed.
    silences: Silences,
}

/// The models that were silent as the outputs were assembled, and when they are asked again.
///
/// A model that hangs takes a question and answers none, and a scout older than 2.83.0 holds each of them open until it does: asked by every pass of the
/// tick it took all the files the scout may open in 20 minutes, and the whole machine went silent. So the pause grows with the silence.
#[derive(Default)]
struct Silences {
    /// Each by its run (`FleetCells::unsaid`), with the moment of the first assembly it was silent in.
    since: BTreeMap<String, f64>,
    /// When they are asked again.
    again: f64,
}

impl Silences {
    /// The least pause, in seconds: a pass of the tick (`BoardWatch::pass`).
    const PASS: f64 = 5.0;
    /// The longest one, in seconds.
    const MOST: f64 = 900.0;

    /// The outputs were assembled at `now`, and `unsaid` were silent. The pause is as long as the last to fall silent has been so: by the time, not by the
    /// assemblies, of which a person may cause ten in a minute. The pass nearest to its end asks, half a pass before it or after: the first one after it
    /// left a model that had been silent for 12 s without its words for 14 s more.
    fn heard(&mut self, unsaid: &[String], now: f64) {
        // By a clock set back a silence began later than now: every pause was the least until the clock had caught up.
        self.since = unsaid.iter().map(|run| (run.clone(), self.since.get(run).map_or(now, |since| since.min(now)))).collect();
        let last = self.since.values().copied().fold(f64::NEG_INFINITY, f64::max);
        self.again = now + (now - last).clamp(Self::PASS, Self::MOST) - Self::PASS / 2.0;
    }

    /// Whether one is silent, and the pause is over at `now`. None is longer than `MOST`: one that seems so is of before the clock was set back.
    fn over(&self, now: f64) -> bool {
        let left = self.again - now;
        !self.since.is_empty() && (left <= 0.0 || left > Self::MOST)
    }
}

/// What the outputs are made of, each part by what tells one state of it from another.
#[derive(PartialEq, Eq)]
pub(super) struct Seen {
    /// The machines, their engines, the builds and their facts: how often the settings file was written.
    pub settings: usize,
    /// The routers themselves, and the pools: which look at their files it was.
    pub clients: u64,
    pub pools: u64,
    /// The models' own facts: the stamp of their list.
    pub models: Option<String>,
}

/// What the file does not hold yet.
#[derive(Clone, Copy)]
enum Owed {
    /// The outputs of now, and when they may be tried again.
    Outputs(f64),
    /// The pools among them: their file did not read, and those of before stand in their place.
    Pools,
}

impl WrittenOutputs {
    /// How long after a write that failed the next one is tried, in seconds.
    const AGAIN: f64 = 5.0;

    /// How long a proxy has, after the hold is written, to say the requests that came before it: a request let in just before the
    /// proxy read the hold is an answer the drain waits for.
    const HOLD_SEEN: f64 = 1.0;

    fn held(&self) -> MutexGuard<'_, Written> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("WrittenOutputs");
        self.written.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The file took the outputs with `marks` at `now`, and `unsaid` of them: the models at work that had not said what they are (`FleetCells::unsaid`).
    /// Said in its writers' turn, once the text is there.
    pub(crate) fn wrote(&self, marks: BTreeMap<String, Value>, unsaid: &[String], now: f64) {
        let mut held = self.held();
        held.marks = marks;
        held.silences.heard(unsaid, now);
        if matches!(held.owed.take(), Some(Owed::Outputs(_))) {
            held.back = now;
        }
        if std::mem::take(&mut held.told) {
            Log::line("[outputs] the outputs of the routers are written again");
        }
    }

    /// Their write failed at `now`: it is tried again a while later, and the journal hears of the first alone.
    pub(super) fn failed(&self, now: f64, why: &str) {
        let mut held = self.held();
        held.owed = Some(Owed::Outputs(now + Self::AGAIN));
        if !std::mem::replace(&mut held.told, true) {
            Log::line(&format!("[outputs] the outputs of the routers are not written: {why} — tried again until they are"));
        }
    }

    /// The clients' file does not read: whoever repairs it may bring the outputs of an hour ago back, so they are owed from the moment it reads.
    pub(super) fn owe(&self, now: f64) {
        self.held().owed = Some(Owed::Outputs(now));
    }

    /// The pools' file does not read: whoever repairs it may bring other pools.
    pub(super) fn owe_pools(&self) {
        self.held().owed.get_or_insert(Owed::Pools);
    }

    /// Whether what is owed can be written at `now`; the pools once their file reads (`pools_read`).
    pub(super) fn due(&self, now: f64, pools_read: bool) -> bool {
        self.held().owed.is_some_and(|owed| match owed {
            Owed::Outputs(at) => now >= at,
            Owed::Pools => pools_read,
        })
    }

    /// Whether something the outputs are made of changed since the last look.
    pub(super) fn moved(&self, now: Seen) -> bool {
        let mut held = self.held();
        let same = held.seen.as_ref() == Some(&now);
        held.seen = Some(now);
        !same
    }

    /// Whether they lack what a model at work had not said of itself, and it is asked again at `now`. Not while they are owed: whoever makes them good asks
    /// it.
    pub(crate) fn unsaid(&self, now: f64) -> bool {
        let held = self.held();
        held.silences.over(now) && !matches!(held.owed, Some(Owed::Outputs(_)))
    }

    /// Whether the file holds the last outputs that were to be written, marks and all.
    pub(super) fn stand(&self) -> bool {
        !matches!(self.held().owed, Some(Owed::Outputs(_)))
    }

    /// Whether they were last written with `marks`.
    pub(crate) fn marked(&self, marks: &BTreeMap<String, Value>) -> bool {
        self.held().marks == *marks
    }

    /// Whether what the proxy said at `said` it said by a hold decided at `since`, so that the requests let in before it are among its answers. A hold the
    /// file took late counts from then: until then its requests still came.
    pub(crate) fn heard(&self, since: f64, said: f64) -> bool {
        said >= since.max(self.held().back) + Self::HOLD_SEEN
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_write_that_failed_is_tried_again_a_while_later_until_the_file_takes_it() {
        let (outputs, marks) = (WrittenOutputs::default(), BTreeMap::from([("mm:a".to_string(), json!({"state": "held"}))]));
        assert!(outputs.stand() && !outputs.due(10.0, true) && !outputs.marked(&marks), "negative: nothing is owed yet");
        outputs.failed(10.0, "no room on the disk");
        assert!(!outputs.stand(), "what was to be written is not there");
        assert_eq!([12.0, 14.9, 15.0].map(|now| outputs.due(now, true)), [false, false, true]);
        outputs.wrote(marks.clone(), &[], 15.0);
        assert!(outputs.stand() && !outputs.due(20.0, true) && outputs.marked(&marks));
        outputs.owe(20.0);
        assert!(!outputs.stand() && outputs.due(20.0, false), "a file that did not read is written as soon as it reads");
    }

    #[test]
    fn pools_nobody_read_are_owed_until_their_file_reads_and_hold_up_no_mark() {
        let outputs = WrittenOutputs::default();
        outputs.owe_pools();
        assert!(outputs.stand(), "the marks are in the file");
        assert_eq!([false, true].map(|read| outputs.due(10.0, read)), [false, true]);
        outputs.owe(10.0);
        outputs.owe_pools();
        assert!(!outputs.stand(), "the outputs are owed whole, whatever the pools' file says");
        outputs.wrote(BTreeMap::new(), &[], 11.0);
        assert!(!outputs.due(12.0, true));
    }

    #[test]
    fn outputs_a_model_had_not_said_all_of_are_whole_and_hold_up_nobody() {
        let outputs = WrittenOutputs::default();
        assert!(!outputs.unsaid(f64::MAX), "negative: nobody was asked yet");
        outputs.wrote(BTreeMap::new(), &["c1".to_string()], 10.0);
        assert!(outputs.unsaid(15.0), "the model is asked again");
        assert!(outputs.stand() && !outputs.due(100.0, true), "and nothing is owed: a group and an engine's move go on");
        outputs.owe(11.0);
        assert!(!outputs.unsaid(f64::MAX), "owed whole: whoever makes them good asks the model");
        outputs.wrote(BTreeMap::new(), &[], 12.0);
        assert!(!outputs.unsaid(f64::MAX), "written by whomever, with each model's word: nobody is asked");
    }

    #[test]
    fn the_pause_before_a_silent_model_is_asked_again_is_as_long_as_its_silence() {
        let outputs = WrittenOutputs::default();
        let written = |unsaid: &[&str], now: f64| {
            outputs.wrote(BTreeMap::new(), &unsaid.iter().map(ToString::to_string).collect::<Vec<_>>(), now);
        };
        let asked = |passes: [f64; 2]| passes.map(|now| outputs.unsaid(now));
        // Ten changes a person made in a minute.
        (0..=10).for_each(|change| written(&["a"], 1000.0 + 6.0 * f64::from(change)));
        assert_eq!(asked([1115.0, 1120.0]), [false, true], "silent for a minute, whatever was written in it: asked in a minute");
        written(&["a"], 9000.0);
        assert_eq!(asked([9895.0, 9900.0]), [false, true], "silent for hours: asked in a quarter of an hour");
        written(&["a", "b"], 9900.0);
        assert_eq!(
            asked([9900.0, 9905.0]),
            [false, true],
            "another one fell silent: its pauses are those of a silence that began"
        );
        written(&["a"], 9905.0);
        assert_eq!(asked([10_800.0, 10_805.0]), [false, true], "it answered, and the first is silent as long as ever");
        written(&[], 10_805.0);
        assert_eq!(asked([10_805.0, f64::MAX]), [false, false], "negative: all have said");
        written(&["a"], 20_000.0);
        assert_eq!(asked([20_000.0, 20_005.0]), [false, true], "silent anew: the pauses begin anew");
    }

    #[test]
    fn a_clock_set_back_leaves_no_pause_too_long_and_none_too_short() {
        let outputs = WrittenOutputs::default();
        let written = |now: f64| outputs.wrote(BTreeMap::new(), &["a".to_string()], now);
        let asked = |passes: [f64; 2]| passes.map(|now| outputs.unsaid(now));
        written(10_000.0);
        written(10_600.0);
        assert_eq!(asked([11_195.0, 11_200.0]), [false, true], "negative: silent for ten minutes, asked in ten");
        assert!(outputs.unsaid(9_000.0), "set back by more than the longest pause: asked at once");
        written(9_000.0);
        assert_eq!(asked([9_000.0, 9_005.0]), [false, true], "its silence begins at the clock's new time");
        written(9_005.0);
        written(9_040.0);
        assert_eq!(asked([9_075.0, 9_080.0]), [false, true], "and the pauses grow from there");
    }

    #[test]
    fn a_hold_is_heard_a_second_after_the_file_took_it() {
        let outputs = WrittenOutputs::default();
        outputs.wrote(BTreeMap::new(), &[], 10.0);
        assert_eq!([10.9, 11.0].map(|said| outputs.heard(10.0, said)), [false, true], "one written as it was decided");
        outputs.owe(12.0);
        outputs.wrote(BTreeMap::new(), &[], 30.0);
        assert_eq!([11.0, 30.9, 31.0].map(|said| outputs.heard(10.0, said)), [false, false, true], "one the file took at 30 s");
        assert_eq!(
            [40.9, 41.0].map(|said| outputs.heard(40.0, said)),
            [false, true],
            "negative: the next one counts from its own time"
        );
    }
}
