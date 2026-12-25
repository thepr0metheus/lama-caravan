//! All that is known of the runs of the assemblies (issue #737), in the memory of the controller: the one owner of when each of them began and
//! ended. The strip under a card's name, the row of an assembly and the sums of both read it; the journal's file is its copy, kept for the next
//! controller (`store/run_journal.rs`).
//!
//! It is what its lines say together: a report is followed by the rule of `domain/machine_runs.rs`, what the rule says becomes lines, and those are
//! heard here the way the lines of the file are. A run that goes on is known by its last line; so nothing of it is asked anew after a restart.
//!
//! It is bounded: the newest `KEPT` of the runs that ended and of the silences, the runs that go on, and the last run of each assembly, which its
//! row says for as long as the assembly stands. What went leaves its mark: from `since` on nothing is missing, and before it nobody can say that
//! nothing ran.
//!
//! What another controller heard and did not write down leaves its mark too, and so does what the machines did while no controller listened to them. The
//! last line of the file says that all its controller heard is above, and whoever reads the file knows whether anybody listened soon enough after it.
//! Where the one or the other is not so, or a stop in the document is later than all the file knows of its machine, the first report of each such
//! machine later than that has a silence before it, however short (`misses`).

use super::machine_runs::{RunReport, Settled};
use super::run_lines::{End, Gap, Run, RunLine, Said};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

/// What is known of one machine.
#[derive(Debug, Clone, Default)]
struct Machine {
    /// Its runs that go on, each by its last line.
    open: Vec<Arc<RunLine>>,
    /// When it was last heard; none for one nobody heard.
    heard: Option<i64>,
    /// How many reports said something new of its runs, since the record was made.
    changes: u64,
    /// Whether it may have said something after that moment to another controller, which is not here.
    missed: bool,
}

/// The record.
#[derive(Debug, Clone, Default)]
pub struct RunRecord {
    /// From when on it holds every run that ended and every silence.
    since: i64,
    /// Those of them it holds, by when they were said, the oldest first.
    lines: VecDeque<Arc<RunLine>>,
    /// The last run of each cell that is over, by its machine and the cell: one of `lines`, or one that went from them.
    last: BTreeMap<(String, String), Arc<RunLine>>,
    machines: BTreeMap<String, Machine>,
    /// Whether the same may be so of a machine that is not among them.
    missed: bool,
    /// The number given last.
    numbered: i64,
}

impl RunRecord {
    /// How many lines of the runs that ended and of the silences it holds at the most.
    pub const KEPT: usize = 5_000;
    /// Of how many cells it holds the last run at the most: many times what a fleet has, so that only assemblies long deleted go.
    const LASTS: usize = 1_000;

    /// One that begins at `since`, with nothing known.
    pub fn begun(since: i64) -> Self {
        Self { since, ..Self::default() }
    }

    /// What the lines of a file say, the oldest first, none for one that does not read; and how many do not. It holds everything from its beginning
    /// on, which its first line says; and nothing is taken for whole before a line that stands after one nobody can read. Where no line follows that
    /// one, it was the last word of a controller the power left: what it said the first report to the next one says again. `begins`: the
    /// beginning of a file with no line.
    ///
    /// The last line says whether its controller vouches for the file (`Said::Left`), and `believed` whether the one that reads it listened to the machines
    /// soon enough after that word. Where either is not so, every machine may have said more than is here.
    pub fn read<'a>(lines: impl Iterator<Item = Option<&'a Value>>, begins: i64, believed: bool) -> (Self, usize) {
        let (mut record, mut unread, mut anew) = (Self::begun(begins), 0, true);
        let mut left = Some(BTreeSet::new());
        for line in lines {
            let line = line.and_then(RunLine::read);
            left = line.as_ref().and_then(|line| match &line.said {
                Said::Left(missed) if believed => Some(missed.clone()),
                _ => None,
            });
            let Some(line) = line else {
                (unread, anew) = (unread + 1, true);
                continue;
            };
            if anew {
                record.since = line.at;
            }
            anew = false;
            record.hear(&Arc::new(line));
        }
        record.missed = left.is_none();
        let missed = left.unwrap_or_else(|| record.machines.keys().cloned().collect());
        missed.iter().for_each(|host| record.machine(host).missed = true);
        (record, unread)
    }

    /// From when on it holds everything.
    pub fn since(&self) -> i64 {
        self.since
    }

    /// When machine `host` was last heard; none where nobody heard it.
    pub fn heard(&self, host: &str) -> Option<i64> {
        self.machines.get(host)?.heard
    }

    /// Whether machine `host` may have said something after that moment that is not here. So it is until its next report later than that: what it said till
    /// then nobody can say any more.
    pub fn misses(&self, host: &str) -> bool {
        self.machines.get(host).map_or(self.missed, |machine| machine.missed)
    }

    /// Whether all that machine `host` did at `at` is here: the record is whole there, the machine was heard then or later, and no silence lies over it.
    pub fn knows(&self, host: &str, at: i64) -> bool {
        let heard = self.heard(host).is_some_and(|heard| (self.since..=heard).contains(&at));
        heard && !self.gaps(host, at).iter().any(|gap| gap.from < at && at < gap.to)
    }

    /// How many reports of machine `host` said something new of its runs since the record was made.
    pub fn changes(&self, host: &str) -> u64 {
        self.machines.get(host).map_or(0, |machine| machine.changes) // absent-ok: a machine nobody heard said nothing
    }

    /// The runs of machine `host` that go on.
    pub fn open(&self, host: &str) -> impl Iterator<Item = &Run> {
        let lines = self.machines.get(host).into_iter().flat_map(|machine| &machine.open);
        lines.filter_map(|line| line.run()).map(|(_, run)| run)
    }

    /// The last run of `cell` of machine `host` that is over.
    pub fn last(&self, host: &str, cell: &str) -> Option<&Run> {
        self.last.get(&(host.to_string(), cell.to_string()))?.run().map(|(_, run)| run)
    }

    /// The runs of machine `host` that ended after `after`, the oldest first, then the ones that go on.
    pub fn runs(&self, host: &str, after: i64) -> Vec<Run> {
        let ended = self.lines.iter().filter_map(|line| line.run());
        let ended = ended.filter(|(of, run)| *of == host && run.end.is_some_and(|end| end.at >= after)).map(|(_, run)| run);
        ended.chain(self.open(host)).cloned().collect()
    }

    /// The times machine `host` was not heard that ended after `after`.
    pub fn gaps(&self, host: &str, after: i64) -> Vec<Gap> {
        let gaps =
            self.lines.iter().filter_map(|line| if let Said::Silence(of, gap) = &line.said { Some((of, *gap)) } else { None });
        gaps.filter(|(of, gap)| *of == host && gap.to >= after).map(|(_, gap)| gap).collect()
    }

    /// Follows `report` of machine `host`, and says what it made of the machine's runs: the lines, which are in the record already. `settle`: what
    /// the controller knows of a cell.
    pub fn follow(&mut self, host: &str, report: &RunReport, settle: impl Fn(&str) -> Settled) -> Vec<Arc<RunLine>> {
        let open: Vec<Run> = self.open(host).cloned().collect();
        let later = self.heard(host) < Some(report.at);
        let mut numbered = self.numbered;
        let changes = report.changes(
            &open,
            |cell| self.last(host, cell).cloned(),
            settle,
            || {
                numbered += 1;
                numbered
            },
        );
        let runs = changes.into_iter().map(|run| Said::Run(host.to_string(), run));
        let silence = report.silent.map(|silent| Gap { from: report.before, to: report.at, silent });
        let said = runs.chain(silence.map(|gap| Said::Silence(host.to_string(), gap)));
        let lines: Vec<Arc<RunLine>> = said.map(|said| Arc::new(RunLine { at: report.at, said })).collect();
        lines.iter().for_each(|line| self.hear(line));
        let machine = self.machine(host);
        // One no later than the last word on the machine has no silence before it: the clock was put back. The next that is later has.
        machine.missed &= !later;
        machine.heard = machine.heard.max(Some(report.at));
        machine.changes += u64::from(!lines.is_empty());
        lines
    }

    /// Takes in a line. One of a run says all that is known of it, and holds instead of the ones before.
    fn hear(&mut self, line: &Arc<RunLine>) {
        match &line.said {
            Said::Since => self.since = line.at,
            Said::Heard(hosts) => hosts.iter().for_each(|(host, at)| self.heard_at(host, *at)),
            // It speaks of the end of the file alone (`read`).
            Said::Left(_) => {}
            Said::Silence(host, _) => {
                self.heard_at(host, line.at);
                self.keep(line);
            }
            Said::Run(host, run) => {
                self.numbered = self.numbered.max(run.id);
                self.heard_at(host, line.at);
                self.forget(host, run);
                if run.end.is_some() {
                    self.keep_last((host.clone(), run.cell.clone()), line);
                    self.keep(line);
                } else {
                    self.machine(host).open.push(Arc::clone(line));
                }
            }
        }
    }

    /// The line before of this run goes, whichever it was: of one that went on, or of one said to be over that a report had missed.
    fn forget(&mut self, host: &str, run: &Run) {
        let of_it = |line: &Arc<RunLine>| line.run().is_some_and(|(_, other)| other.id == run.id);
        self.machine(host).open.retain(|line| !of_it(line));
        let last = (host.to_string(), run.cell.clone());
        if self.last.get(&last).is_some_and(of_it) {
            self.last.remove(&last);
            if let Some(at) = self.lines.iter().rposition(of_it) {
                self.lines.remove(at);
            }
        }
    }

    fn keep(&mut self, line: &Arc<RunLine>) {
        self.lines.push_back(Arc::clone(line));
        while self.lines.len() > Self::KEPT {
            self.lines.pop_front();
            self.since = self.lines.front().map_or(line.at, |oldest| self.since.max(oldest.at));
        }
    }

    fn keep_last(&mut self, cell: (String, String), line: &Arc<RunLine>) {
        self.last.insert(cell, Arc::clone(line));
        let oldest = || self.last.iter().min_by_key(|(_, line)| line.at).map(|(cell, _)| cell.clone());
        if self.last.len() > Self::LASTS
            && let Some(oldest) = oldest()
        {
            self.last.remove(&oldest);
        }
    }

    fn machine(&mut self, host: &str) -> &mut Machine {
        self.machines.entry(host.to_string()).or_default()
    }

    fn heard_at(&mut self, host: &str, at: i64) {
        let machine = self.machine(host);
        machine.heard = machine.heard.max(Some(at));
    }

    /// Takes in what the controller's document says that this record, just read, does not: `cell` of machine `host` stopped at `at`, after the last word
    /// on that machine. Another release ran then, which keeps no journal, or the power took the last lines: what else the machine said is not here
    /// either. A run that went on by the record ended there. The line it made of it, where it made one: it is said as of that last word, for nothing
    /// says that the machine was heard till the stop.
    pub fn stopped_since(&mut self, host: &str, cell: &str, at: i64) -> Option<Arc<RunLine>> {
        let heard = self.heard(host).unwrap_or(self.since);
        if at <= heard {
            return None;
        }
        self.machine(host).missed = true;
        let run = self.open(host).find(|run| run.cell == cell && run.from.is_none_or(|from| from <= at)).cloned()?;
        let end = Some(End { at, heard: true, uncounted: None });
        let line = Arc::new(RunLine { at: heard, said: Said::Run(host.to_string(), Run { end, ..run }) });
        self.hear(&line);
        Some(line)
    }

    /// Goes on from `other`, which followed the same machines meanwhile: when each of them was last heard. Not of one that is missed still: the silence
    /// before its next report begins with the last word on it here.
    pub fn catch_up(&mut self, other: &Self) {
        for (host, at) in other.machines.iter().filter_map(|(host, machine)| Some((host, machine.heard?))) {
            if !self.misses(host) {
                self.heard_at(host, at);
            }
        }
    }

    /// What was said before `at` is not all in it.
    pub fn begins_anew(&mut self, at: i64) {
        self.since = self.since.max(at);
    }

    /// The line that says when each machine was last heard; none while none was.
    pub fn mark(&self, now: i64) -> Option<RunLine> {
        let hosts: BTreeMap<String, i64> =
            self.machines.iter().filter_map(|(host, machine)| Some((host.clone(), machine.heard?))).collect();
        (!hosts.is_empty()).then_some(RunLine { at: now, said: Said::Heard(hosts) })
    }

    /// The last word of a controller that ends at `now`, and has told the file all it heard.
    pub fn left(&self, now: i64) -> RunLine {
        let missed = self.machines.iter().filter(|(_, machine)| machine.missed);
        RunLine { at: now, said: Said::Left(missed.map(|(host, _)| host.clone()).collect()) }
    }

    /// The fewest lines that say all of it, for a file written anew at `now`, in the order they were said, the runs that go on among them: the next
    /// line after one that does not read is as late as that one, and nothing before it is taken for whole. What is known of the time before `since`
    /// stands before that mark.
    pub fn whole(&self, now: i64) -> Vec<Arc<RunLine>> {
        let there: BTreeSet<i64> = self.lines.iter().filter_map(|line| Some(line.run()?.1.id)).collect();
        let gone = self.last.values().filter(|line| line.run().is_some_and(|(_, run)| !there.contains(&run.id)));
        let open = self.machines.values().flat_map(|machine| &machine.open);
        let mut before: Vec<Arc<RunLine>> = gone.chain(&self.lines).chain(open).cloned().collect();
        before.sort_by_key(|line| line.at);
        let after = before.split_off(before.partition_point(|line| line.at < self.since));
        let since = Arc::new(RunLine { at: self.since, said: Said::Since });
        before.into_iter().chain([since]).chain(after).chain(self.mark(now).map(Arc::new)).collect()
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
