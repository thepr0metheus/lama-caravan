//! What this controller knows of the runs, and what of it the journal's file is still to be told: the state behind `RunJournal`, with no disk and no
//! document in it. What goes to the file and when is decided here; whoever has the file does it, and says how it went.

use crate::domain::machine_runs::{Falls, Process, RunReport, Settled, Told};
use crate::domain::run_lines::RunLine;
use crate::domain::run_record::RunRecord;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What this process knows of the machines' runs, and of their journal's file.
pub struct RunsMemory {
    pub(super) known: Mutex<Known>,
    /// The file, in one pair of hands: how many lines it holds.
    pub(super) file: Mutex<usize>,
    #[cfg(test)]
    pub(crate) disk: crate::tests::DiskInHand,
}

impl RunsMemory {
    /// Of a controller that starts at `now`: its record begins there, until the file says more. `way_out`: how long the way out of the one before took,
    /// as that one handed it (`hand_over.rs`).
    pub fn begun(now: i64, way_out: Option<Duration>) -> Self {
        let known = Known {
            record: RunRecord::begun(now),
            unheard: way_out,
            told: BTreeMap::new(),
            unread: Some(VecDeque::new()),
            waiting: Some(Vec::new()),
            anew: false,
            marked: None,
            refused: None,
            followed: 0,
            left: false,
        };
        Self {
            known: Mutex::new(known),
            file: Mutex::new(0),
            #[cfg(test)]
            disk: crate::tests::DiskInHand::default(),
        }
    }
}

/// What a report says of one cell.
pub struct Named {
    /// The cell.
    pub cell: String,
    /// Its process, where it names one.
    pub process: Option<Process>,
    /// What is told of its deaths.
    pub told: Told,
}

/// What the document says beside a report, copied out of it: the record of runs is never followed under the document's lock.
pub struct Beside {
    /// What the controller knows of each cell the report names.
    pub settled: BTreeMap<String, Settled>,
    /// What the document's last report of the machine told of the deaths of its cells; none where it knows no such machine.
    pub told: Option<BTreeMap<String, Told>>,
}

/// A report heard while the file is not read.
pub(super) struct Heard {
    pub(super) host: String,
    /// Whether the document knew the machine before it.
    pub(super) held: bool,
    /// Whether it is the first of its machine to this controller: what was before it the file says.
    pub(super) first: bool,
    pub(super) report: RunReport,
    /// What the controller knew then of the cells it names.
    pub(super) settled: BTreeMap<String, Settled>,
}

pub(super) struct Known {
    pub(super) record: RunRecord,
    /// How long nobody listened to the machines till this controller did: the way out of the one before, which handed it its place, and what this one did
    /// first (`listens`). None where nobody says: the container started this one, or a release that says no such thing, or one that did not get its last
    /// word into the file.
    pub(super) unheard: Option<Duration>,
    /// What the last report of each machine to this controller noted of the deaths of its cells: the next one is counted from it. The document's
    /// word is asked for the first alone: two reports at once would count one death twice by it.
    pub(super) told: BTreeMap<String, BTreeMap<String, Told>>,
    /// What was heard while the file is not read, the oldest first; none once it is.
    pub(super) unread: Option<VecDeque<Heard>>,
    /// The lines said and not in the file yet, the oldest first; none where more waited than are kept: only a file written anew has them.
    pub(super) waiting: Option<Vec<Arc<RunLine>>>,
    /// Whether the file is to be written anew for another reason: it is not there yet, a line of it does not read, a write of it failed.
    pub(super) anew: bool,
    /// When this controller last told the file when each machine was heard; none before the first time, which is at once: a last word of the
    /// controller before is the last line no more, and does not vouch for this one.
    pub(super) marked: Option<i64>,
    /// When the disk last refused; none while it does what it is asked.
    pub(super) refused: Option<i64>,
    /// How many reports this controller took.
    pub(super) followed: u64,
    /// Whether the last word is said, and in the file: this controller ends, takes no report any more, and the file is the next one's.
    pub(super) left: bool,
}

/// What the file is to be told.
pub(super) struct Task {
    /// Every line it is to hold, where it is written anew.
    pub(super) anew: Option<Vec<Arc<RunLine>>>,
    /// The lines to go at its end, where it has room for them and all of them are known.
    pub(super) more: Option<Vec<Arc<RunLine>>>,
    /// How many of the lines that wait this is; none where more waited than are kept.
    pub(super) waited: Option<usize>,
    /// Whether it says when each machine was last heard.
    pub(super) marks: bool,
    /// How many reports the last word of this controller vouches for; none where the task does not end with one.
    pub(super) vouches: Option<u64>,
}

impl Known {
    /// How often the file is told when each machine was last heard: a power cut takes no more of it than that.
    pub(super) const MARK_SECONDS: i64 = 600;
    /// How long a disk that refused is left alone: every refusal is said in the log.
    pub(super) const AGAIN_SECONDS: i64 = 60;
    /// How many lines wait for the disk at the most.
    pub(super) const QUEUE: usize = 1_000;
    /// How many reports wait for the file to be read at the most.
    pub(super) const REPORTS: usize = 2_000;
    /// Up to how many lines the file is added to: some past the runs the memory keeps, so that writing it anew is rare. Written anew it holds what the
    /// memory does (`RunRecord::whole`): besides them the last runs of assemblies that ran before, the runs that go on, and the marks.
    pub(super) const CEILING: usize = RunRecord::KEPT + 500;
    /// From how long on nobody can say what the machines did while nobody listened. An ordinary release takes less (1 to 2 s), and a run that came and went
    /// in less is not looked for.
    pub(super) const BELIEVED: Duration = Duration::from_secs(3);

    /// This controller listens to the machines from now on, `took` after its program began.
    pub(super) fn listens(&mut self, took: Duration) {
        self.unheard = self.unheard.map(|way_out| way_out.saturating_add(took));
    }

    /// Whether the last word of the controller before is believed where nobody listened for `unheard`. It says that all that one heard is in the file, and
    /// nothing of what the machines said after it.
    pub(super) fn believes(unheard: Option<Duration>) -> bool {
        unheard.is_some_and(|unheard| unheard < Self::BELIEVED)
    }

    /// The same in the log's words: how long a release takes on this machine is read there.
    pub(super) fn trust(unheard: Option<Duration>) -> String {
        let how_long = unheard.map_or("nobody says for how long the machines were not listened to".to_string(), |unheard| {
            format!("nobody listened to the machines for {} ms", unheard.as_millis())
        });
        let so = if Self::believes(unheard) {
            "the last word of the controller before is believed"
        } else {
            "a time with no data stands before the next report of each"
        };
        format!("{how_long}: {so} (believed under {} ms)", Self::BELIEVED.as_millis())
    }

    /// What changes with everything known of machine `host` but the clock: with every report that says something new, and as the file is read.
    pub(super) fn changes(&self, host: &str) -> String {
        format!("{}{}", if self.unread.is_some() { "unread-" } else { "" }, self.record.changes(host))
    }

    /// What became of the deaths of the `cells` a report of machine `host` names since its report before: by this controller's memory of it, and for
    /// its first by the `document`. What fell before anybody heard of the machine fell at a moment nobody knows.
    pub(super) fn count(&mut self, host: &str, cells: &[Named], document: Option<BTreeMap<String, Told>>) -> Vec<Falls> {
        let now = cells.iter().map(|named| (named.cell.clone(), named.told.clone())).collect();
        let before = self.told.insert(host.to_string(), now).or(document);
        let falls = |named: &Named| {
            let nothing = Told::default();
            let was = before.as_ref().map_or(&named.told, |before| before.get(&named.cell).unwrap_or(&nothing));
            Falls::of(&named.cell, was, &named.told)
        };
        cells.iter().map(falls).collect()
    }

    pub(super) fn wait(&mut self, lines: &[Arc<RunLine>]) {
        if let Some(waiting) = &mut self.waiting {
            waiting.extend(lines.iter().cloned());
            if waiting.len() > Self::QUEUE {
                self.waiting = None;
            }
        }
    }

    /// Keeps a report till the file is read. Past the most the oldest goes, and the record begins after it: nothing else says what it said.
    pub(super) fn note(&mut self, heard: Heard) {
        let Some(unread) = &mut self.unread else {
            return;
        };
        unread.push_back(heard);
        if unread.len() > Self::REPORTS {
            unread.pop_front();
        }
    }

    /// Whether the disk may be asked at `now`. A controller that ends (`last`) asks one that refused too: there is no later.
    pub(super) fn may_ask(&self, now: i64, last: bool) -> bool {
        !self.left && (last || self.refused.is_none_or(|at| (now - at).abs() >= Self::AGAIN_SECONDS))
    }

    /// What the file, of `held` lines, is to be told at `now`; none where it knows it all. `last`: this controller ends, and its last word goes after
    /// what waits. Reports are taken while the disk writes it: whether it was the last word, `done` says.
    pub(super) fn task(&mut self, held: usize, now: i64, last: bool) -> Option<Task> {
        let marks = last || self.marked.is_none_or(|at| (now - at).abs() >= Self::MARK_SECONDS);
        let left = last.then(|| Arc::new(self.record.left(now)));
        let end = self.record.mark(now).filter(|_| marks).map(Arc::new).into_iter().chain(left.clone());
        let more = self.waiting.as_ref().map(|waiting| waiting.iter().cloned().chain(end).collect::<Vec<_>>());
        let more = more.filter(|more| held + more.len() <= Self::CEILING);
        let anew = self.anew || more.is_none();
        if !anew && more.as_ref().is_none_or(Vec::is_empty) {
            return None;
        }
        let waited = self.waiting.as_ref().map(Vec::len);
        // What is said while the disk writes waits after what it writes.
        self.waiting.get_or_insert_default();
        let anew = anew.then(|| self.record.whole(now).into_iter().chain(left).collect());
        Some(Task { anew, more, waited, marks, vouches: last.then_some(self.followed) })
    }

    /// The disk did `task`: `written` — the lines are in the file —, `refused` — it did not do all of it.
    pub(super) fn done(&mut self, task: &Task, (written, refused): (bool, bool), now: i64) {
        if written {
            if let (Some(waiting), Some(waited)) = (&mut self.waiting, task.waited) {
                waiting.drain(..waited);
            }
            self.marked = if task.marks { Some(now) } else { self.marked };
            // A report that came while the disk wrote is not above that word: another one is said after it.
            self.left |= task.vouches == Some(self.followed);
        } else if task.waited.is_none() {
            self.waiting = None;
        }
        // A write that failed may have left a piece of a line.
        self.anew = refused;
        self.refused = refused.then_some(now);
    }
}
