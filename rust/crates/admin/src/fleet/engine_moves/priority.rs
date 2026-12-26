//! A person's word and a restart (#767). A confirmed stop from the machine page overrides a restart, including one that has already sent a start.
//! Only the two operations on that build wait for each other. Neither the document nor group membership is locked across a scout call.
//! What a person says of the group waits for the end of a restart that keeps its place there, unless the machine went silent: that end may never come (#772).
//! The caravan owes a start to a build it stopped itself, for as long as no person says a word of that build: which word ends what is `PersonsWord` (#772).

use super::restart::Restart;
use super::{AppError, Coerce, Document, EngineMoves, Kept, Value};
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// What a person did with a build, as its restart hears it (#772).
#[derive(Debug, Clone, Copy)]
pub(crate) enum PersonsWord {
    /// Stopped it, and the machine confirmed the stop.
    Stop,
    /// Switched its group off, or took it out of the group.
    PutOff,
    /// Deleted its group.
    DeleteGroup,
}

impl PersonsWord {
    /// Whether restart `job` of that build is kept no more.
    fn ends(self, job: &Restart) -> bool {
        match self {
            // Whatever is kept: a restart on its way, the start owed to a build that did not get ready, the warning of one that stayed on the version of before.
            Self::Stop => true,
            // A restart on a silent machine goes too: it would start by itself what the person put off, once the machine answers.
            Self::PutOff => job.is_due() || (job.silent && job.reserves()),
            // The builds stay as they are: one in the middle of its restart is brought up, and one that is down stays down.
            Self::DeleteGroup => job.is_due(),
        }
    }
}

impl super::MovesMemory {
    /// One lock per build with an operation in flight. No entry keeps the build's lock alive.
    pub(in crate::fleet) fn for_cell(&self, cell: &str) -> Arc<Mutex<()>> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("engine move for the build");
        let mut cells = self.cells.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(active) = cells.get(cell).and_then(Weak::upgrade) {
            return active;
        }
        cells.retain(|_, lock| lock.strong_count() != 0);
        let lock = Arc::new(Mutex::new(()));
        cells.insert(cell.to_string(), Arc::downgrade(&lock));
        lock
    }
}

impl EngineMoves<'_> {
    /// Refuses while a restart that keeps its place is of those `stands` names.
    fn none_stands(&self, stands: impl Fn(&Restart) -> bool) -> Result<(), AppError> {
        let job = self.jobs().into_iter().map(|(_, job)| job).find(|job| job.reserves() && stands(job));
        job.map_or(Ok(()), |job| Err(job.busy()))
    }

    pub(crate) fn accept_cell(&self, cell: &str) -> Result<(), AppError> {
        self.none_stands(|job| job.cell == cell)
    }

    pub(crate) fn reserved(&self, group: &str) -> Result<(), AppError> {
        self.none_stands(|job| job.group() == Some(group))
    }

    /// The same before a person's word that takes from `group`: it is switched off or deleted, or `cell` leaves it. A machine that went silent may never end
    /// its restart, and does not hold that word (#772).
    pub(crate) fn lets_go(&self, group: &str, cell: Option<&str>) -> Result<(), AppError> {
        self.none_stands(|job| !job.silent && (job.group() == Some(group) || cell == Some(job.cell.as_str())))
    }

    /// A person said `word` of the builds `cells`: the restarts it ends are kept no more. What is kept of an engine and does not read stays as it is: its restarts
    /// are not known.
    pub(crate) fn heard(doc: &mut Document, cells: &[String], word: PersonsWord) {
        for engine in Kept::engines(doc).cloned().collect::<Vec<_>>() {
            let Ok(mut kept) = Kept::of(doc, &engine) else { continue };
            let all = kept.restarts.len();
            kept.restarts.retain(|job| !cells.contains(&job.cell) || !word.ends(job));
            if kept.restarts.len() != all {
                kept.put(doc, &engine);
            }
        }
    }

    /// A refused stop leaves the restart responsible for the next start.
    pub(crate) fn stop_by_hand(&self, cell: &str, stop: impl FnOnce() -> Result<Value, AppError>) -> Result<Value, AppError> {
        let lock = self.app.engine_moves.for_cell(cell);
        let _action = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let reply = stop()?;
        if Coerce::truthy(reply.get("ok")) && self.records().iter().any(|(_, job)| job.cell == cell) {
            self.commit(|doc| {
                Self::heard(doc, &[cell.to_string()], PersonsWord::Stop);
                Ok(())
            })?;
        }
        Ok(reply)
    }
}
