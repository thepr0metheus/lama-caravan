//! The journal of the assemblies' runs (issue #737): what this controller knows of them, in its memory (`domain/run_record.rs`), and the copy of it
//! the next controller begins with — a file of its own, `state/assembly-runs.jsonl` (`CARAVAN_RUN_JOURNAL`).
//!
//! The memory is the owner. A report is followed in it and goes: a stop and a change of models wait for that report, so nothing of a disk stands in
//! its way. The board and `GET /api/machine-runs` read the memory too. The file is in the hands of one thread (`fleet/listening.rs`), which reads it once,
//! as the controller starts, and writes what was said since, a second apart.
//!
//! A report may come before the file is read: the first one after a start, or every one while the file does not read. It is followed at once, by
//! what is known, and is followed again over what the file says once it does: a run that goes on is one run then, under the number it had.
//! Till then the answer says that the past is not read (`RunsRead::failed`), and the row of an assembly that ran nothing since says what its slot
//! keeps (`fleet/machine_runs.rs` `LastStops`).
//!
//! A run that ended while no controller ran has no report at its end: it ended by the last report before, and only the file can say when that was. So
//! the file is told when each machine was last heard: on the way out, and every ten minutes for the way out nobody chose.
//!
//! Whatever this controller took it wrote down, or the next one says that it does not know. On the way out what waits goes to the disk with the last word
//! after it: all of it is above. A report that came while the disk wrote goes there the same way, with another last word, until a write in which none
//! came; no report is taken from then on (`follow`). A file that does not end with it — the disk took longer than the way out waits, the power went — may
//! lack the end of what its controller heard.
//!
//! That word says nothing of what the machines did after it, while no controller listened to them. It holds where that was short, and only the release
//! before can say so, as this one takes its place (`hand_over.rs`): how long its way out took, and only where the file ends with its own last word.
//! Nobody says it where the container started this controller, by hand or by itself, nor after a release of before; and a slow disk makes it long
//! (`Known::BELIEVED`). Wherever the word does not hold, the first report of every machine to this controller later than all the file knows of it has a
//! silence before it, however short (`RunRecord::misses`).
//!
//! Neither grows without end. The memory holds what `RunRecord` holds. A file takes lines at its end up to a ceiling some hundreds past the runs the
//! memory keeps, and is then written anew from the memory; so it is when more lines wait for a disk that refused than are worth keeping (`QUEUE`):
//! nothing is lost by it, for the memory has them all. Written anew it is as long as the memory is, which may be past that ceiling: the last runs
//! of assemblies that ran long ago are in it too. A file that cannot be written anew takes no line past its ceiling.

use super::json_lines::JsonLines;
use crate::app::App;
use crate::domain::machine_runs::{RunReport, Settled};
use crate::domain::run_lines::{End, Gap, Run, RunLine, Silent};
use crate::domain::run_record::RunRecord;
use plumbing::Log;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::Duration;

mod memory;
pub use memory::{Beside, Named, RunsMemory};
use memory::{Heard, Known};

/// What a report made of the runs of its machine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Followed {
    /// How the run of a cell ended, by the cells it ended in.
    pub ended: BTreeMap<String, End>,
    /// When the run of each cell that goes on began, by the cells whose run says it.
    pub began: BTreeMap<String, i64>,
}

/// What is known of one machine's runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunsRead {
    /// The runs that ended after the moment asked, the oldest first, then the ones that go on.
    pub runs: Vec<Run>,
    /// The times the machine was not heard.
    pub gaps: Vec<Gap>,
    /// From when on every run is known: before it nobody can say that none ran.
    pub since: i64,
    /// When the machine was last heard.
    pub heard: i64,
    /// What changes with everything here but the clock (`RunJournal::changes`).
    pub changes: String,
    /// Whether the file is not read: what was before this controller started is not known yet.
    pub failed: bool,
}

/// What the document says of a stop: the cell's machine, the cell, when.
pub type Stop = (String, String, i64);

/// The journal of one controller.
pub struct RunJournal<'app> {
    app: &'app App,
}

impl<'app> RunJournal<'app> {
    /// How much of the file is read, from its end: several times what a full one holds. One that is longer is not this program's doing.
    const MOST_BYTES: u64 = 8 << 20;

    /// The journal of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// Follows a report of machine `host` heard at `now`, which names `cells`; `beside` is what the document says of them. In memory, and nothing
    /// here waits: not for the disk, and not for the document. None once this controller has said its last word: the report is not taken, for no file
    /// would have it.
    pub fn follow(&self, host: &str, now: i64, cells: Vec<Named>, beside: Beside) -> Option<Followed> {
        let mut guard = self.known();
        let known = &mut *guard;
        if known.left {
            return None;
        }
        known.followed += 1;
        let (held, first) = (beside.told.is_some(), known.record.heard(host).is_none());
        let (at, before, silent) = self.beside(&known.record, host, held, now);
        let falls = known.count(host, &cells, beside.told);
        let processes = cells.into_iter().filter_map(|named| named.process).collect();
        let report = RunReport { at, before, silent, processes, falls };
        let settled = beside.settled;
        let lines = known.record.follow(host, &report, |cell| Self::settled(&settled, cell));
        let ended =
            lines.iter().filter_map(|line| line.run()).filter_map(|(_, run)| Some((run.cell.clone(), run.end?))).collect();
        let began = known.record.open(host).filter_map(|run| Some((run.cell.clone(), run.from?))).collect();
        if known.unread.is_none() {
            known.wait(&lines);
        } else if first || !lines.is_empty() {
            known.note(Heard { host: host.to_string(), held, first, report, settled });
        }
        Some(Followed { ended, began })
    }

    /// What the controller knew of `cell`; of one it was not asked of, its number alone.
    fn settled(known: &BTreeMap<String, Settled>, cell: &str) -> Settled {
        let nobody = || Settled { name: cell.to_string(), cards: None, kept: false };
        known.get(cell).cloned().unwrap_or_else(nobody)
    }

    /// When a report of machine `host` that came at `now` was heard, when the machine was heard before it by `record`, and whose silence stood between
    /// the two: where it was longer than a report speaks, or where the record misses what the machine said then. A machine the document knew and
    /// nobody heard since the record began is silent from its beginning.
    fn beside(&self, record: &RunRecord, host: &str, held: bool, now: i64) -> (i64, i64, Option<Silent>) {
        let before = record.heard(host).or_else(|| held.then(|| record.since()));
        // Two reports of one machine may be followed in the other order than they were heard.
        let at = before.map_or(now, |before| now.max(before));
        let before = before.unwrap_or(at);
        let missed = || (at > before && record.misses(host)).then_some(Silent::Caravan);
        (at, before, self.silent(before, at).or_else(missed))
    }

    /// Whose silence stood between two reports, where it was longer than one speaks: the machine's, once this controller has listened for as
    /// long; the controller's own before that.
    fn silent(&self, before: i64, now: i64) -> Option<Silent> {
        let speaks = self.app.paths.host_report_ttl;
        let listened = now as f64 - self.app.services.since();
        (now - before > speaks).then_some(if listened > speaks as f64 { Silent::Machine } else { Silent::Caravan })
    }

    /// Whether the file is still to be read.
    pub fn unread(&self) -> bool {
        self.known().unread.is_some()
    }

    /// One pass of whoever has the file at `now`: reads it where it is not read yet, and tells it what it does not know. `stops`: the stops the
    /// document knows of, asked where the file is not read. `last`: this controller ends, and passes for as long as the answer is that the disk took
    /// what it was told and a report came meanwhile.
    pub fn pass(&self, now: i64, stops: &[Stop], last: bool) -> bool {
        let mut held = self.app.journal.runs.file.lock().unwrap_or_else(PoisonError::into_inner);
        let asked = self.known().may_ask(now, last);
        let read = asked && (!self.unread() || self.read_file(&mut held, now, stops));
        read && self.tell(&mut held, now, last) && !self.known().left
    }

    /// Whether this controller vouches for the file: its own last word is in it, and it hears nothing any more.
    pub fn vouches(&self) -> bool {
        self.known().left
    }

    /// This controller listens to the machines from now on, `took` after its program began: said before the file is read.
    pub fn listens(&self, took: Duration) {
        self.known().listens(took);
    }

    fn read_file(&self, held: &mut usize, now: i64, stops: &[Stop]) -> bool {
        let reading = match self.disk().read_end(Self::MOST_BYTES) {
            Ok(reading) if !reading.failed => reading,
            Ok(_) => return self.refused(now, "it cannot be read to its end"),
            Err(error) => return self.refused(now, &error.to_string()),
        };
        let started = self.app.services.since() as i64;
        let unheard = self.known().unheard;
        let (mut past, unreadable) = RunRecord::read(reading.lines(), started, Known::believes(unheard));
        // A stop of before this controller: its own are in its memory.
        let before = stops.iter().filter(|(.., at)| *at < started);
        let stopped: Vec<Arc<RunLine>> = before.filter_map(|(host, cell, at)| past.stopped_since(host, cell, *at)).collect();
        if unreadable > 0 || reading.cut {
            let path = self.path().display();
            Log::line(&format!(
                "run journal: {path}: lines that do not read: {unreadable}; what it says is whole from {} on",
                past.since()
            ));
        }
        *held = reading.records.len() + reading.unreadable;
        if *held > 0 {
            Log::line(&format!("run journal: {}", Known::trust(unheard)));
        }
        let mut known = self.known();
        known.refused = None;
        known.anew = unreadable > 0 || reading.cut || *held == 0;
        known.wait(&stopped);
        self.over(&mut known, past);
        true
    }

    fn refused(&self, now: i64, why: &str) -> bool {
        Log::line(&format!("run journal: {} is not read: {why}", self.path().display()));
        self.known().refused = Some(now);
        false
    }

    /// The record goes on from what the file says: what was heard meanwhile is followed again over it.
    fn over(&self, known: &mut Known, past: RunRecord) {
        let meanwhile = std::mem::replace(&mut known.record, past);
        let unread = known.unread.take().unwrap_or_default(); // absent-ok: a file read twice has nothing to go on over
        if let Some(oldest) = unread.front().filter(|_| unread.len() == Known::REPORTS) {
            known.record.begins_anew(oldest.report.at);
            known.anew = true;
        }
        for Heard { host, held, first, mut report, settled } in unread {
            // Nor has one that is still missed been heard later than the file knows: the clock was put back.
            if first || known.record.misses(&host) {
                (report.at, report.before, report.silent) = self.beside(&known.record, &host, held, report.at);
            }
            let lines = known.record.follow(&host, &report, |cell| Self::settled(&settled, cell));
            known.wait(&lines);
        }
        known.record.catch_up(&meanwhile);
    }

    /// Tells the file what it is to be told now, and says whether the disk took it.
    fn tell(&self, held: &mut usize, now: i64, last: bool) -> bool {
        let Some(task) = self.known().task(*held, now, last) else {
            return false;
        };
        let json = |lines: &[Arc<RunLine>]| lines.iter().map(|line| line.json()).collect::<Vec<Value>>();
        let said =
            |what: &str, error: &std::io::Error| Log::line(&format!("run journal: {} {what}: {error}", self.path().display()));
        let anew = task.anew.as_ref().map(|lines| self.disk().replace(json(lines).iter()).map(|()| lines.len()));
        let refused = match anew {
            Some(Ok(lines)) => {
                *held = lines;
                self.known().done(&task, (true, false), now);
                return true;
            }
            Some(Err(error)) => {
                said("is not written anew", &error);
                true
            }
            None => false,
        };
        // What a file that cannot be written anew has room for goes at its end.
        let written = task.more.as_ref().map(|more| self.disk().append(json(more).iter()).map(|()| more.len()));
        let written = match written {
            Some(Ok(lines)) => {
                *held += lines;
                true
            }
            Some(Err(error)) => {
                said("takes no line", &error);
                false
            }
            None => false,
        };
        self.known().done(&task, (written, refused || !written), now);
        written
    }

    /// What is known of machine `host` that ended after `after`.
    pub fn read(&self, host: &str, after: i64) -> RunsRead {
        let known = self.known();
        let record = &known.record;
        RunsRead {
            runs: record.runs(host, after),
            gaps: record.gaps(host, after),
            since: record.since(),
            heard: record.heard(host).unwrap_or(record.since()),
            changes: known.changes(host),
            failed: known.unread.is_some(),
        }
    }

    /// What changes with everything `read` says of machine `host` but the clock.
    pub fn changes(&self, host: &str) -> String {
        self.known().changes(host)
    }

    /// All that is known now, to be read beside the document: a copy, which shares its lines.
    pub fn record(&self) -> RunRecord {
        self.known().record.clone()
    }

    /// The file, for the one thread that has it: it asks the disk now, and may wait for it.
    fn disk(&self) -> JsonLines<'_> {
        #[cfg(test)]
        self.app.journal.runs.disk.is_asked();
        JsonLines { path: self.path() }
    }

    fn path(&self) -> &Path {
        &self.app.paths.run_journal_file
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("RunsMemory.known");
        self.app.journal.runs.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
