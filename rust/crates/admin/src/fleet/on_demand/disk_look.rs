//! A look at the files of the libraries that the on-demand groups go by, on a thread of its own (#793). The disk of a library may hang, and a look at it then
//! ends when the disk comes back. Taken under the lock that every group waits for (`OnDemandMemory::membership`), such a look held up the groups of
//! every machine, their list and their settings. So whoever asks waits no longer than a disk that answers needs, and goes on without the word. What the
//! look comes to is there for whoever asks the same next. While one is under way no other begins: a disk that hangs keeps one thread, not one a second.

use super::pair_files::PairFiles;
#[cfg(test)]
use super::switch::OnDemandMemory;
use super::verdicts::MissingFiles;
use crate::app::App;
use plumbing::log::Log;
use rules::AppError;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// The looks of the groups, a kind each.
#[derive(Default)]
pub(super) struct DiskLooks {
    /// What a start reads before its machine is asked (`CardHands::can_start`).
    pub(super) starts: DiskLook<Result<(), AppError>>,
    /// The files no library has (`MissingFiles::of`).
    pub(super) missing: DiskLook<MissingFiles>,
    /// What the files of the pairs say, which the rule of the cards goes by.
    pub(super) pairs: PairFiles,
}

/// What a look came to for whoever asked for it.
#[derive(Debug, PartialEq)]
pub(super) enum Looked<T> {
    /// It is over, with this.
    Seen(T),
    /// The disk has yet to answer it, or one before it, since this moment.
    UnderWay(f64),
    /// Its thread broke off, or there was none for it.
    Broken,
}

/// A look whose end nobody has read.
struct Look<T> {
    /// What it is a look at.
    at: String,
    since: f64,
    /// What it came to, and when.
    end: Receiver<(T, f64)>,
}

/// Looks of one kind, one at a time.
pub(super) struct DiskLook<T> {
    last: Mutex<Option<Look<T>>>,
    /// How long whoever asks waits for one.
    patience: Duration,
}

impl<T> Default for DiskLook<T> {
    fn default() -> Self {
        // Many times what a look takes on a disk that answers. A test's disk always does, on a computer that may be busy with twenty others.
        Self { last: Mutex::default(), patience: Duration::from_secs(if cfg!(test) { 60 } else { 1 }) }
    }
}

impl<T: Send + 'static> DiskLook<T> {
    /// For so long what a look came to is the word on the files.
    const FRESH_SECONDS: f64 = 5.0;

    /// What `look`, a look at `at`, comes to, or came to a moment ago where nobody has read it yet.
    pub(super) fn take(&self, app: &App, at: &str, look: impl FnOnce(&App) -> T + Send + 'static) -> Looked<T> {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(before) = last.take() {
            match before.end.try_recv() {
                Ok((seen, when)) if before.at == at && app.now() - when <= Self::FRESH_SECONDS => return Looked::Seen(seen),
                // Of something else, of long ago, or broken off.
                Ok(_) | Err(TryRecvError::Disconnected) => {}
                Err(TryRecvError::Empty) => {
                    let since = before.since;
                    *last = Some(before);
                    return Looked::UnderWay(since);
                }
            }
        }
        let Some(own) = app.shared() else {
            return Looked::Broken;
        };
        let ((tell, end), since) = (mpsc::channel(), app.now());
        let began = std::thread::Builder::new().name("group-files".to_string()).spawn(move || {
            let seen = look(&own);
            // Nobody waits for it once the controller is on its way out.
            drop(tell.send((seen, own.now())));
        });
        if let Err(error) = began {
            Log::line(&format!("[on-demand] no thread for a look at the libraries: {error}"));
        }
        match end.recv_timeout(self.patience) {
            Ok((seen, _)) => Looked::Seen(seen),
            Err(RecvTimeoutError::Disconnected) => Looked::Broken,
            Err(RecvTimeoutError::Timeout) => {
                *last = Some(Look { at: at.to_string(), since, end });
                Looked::UnderWay(since)
            }
        }
    }

    /// A look at `at` that the disk does not answer until the test sends what it came to, and when.
    #[cfg(test)]
    pub(super) fn hangs(&self, at: &str, since: f64) -> mpsc::Sender<(T, f64)> {
        let (tell, end) = mpsc::channel();
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(Look { at: at.to_string(), since, end });
        tell
    }
}

#[cfg(test)]
impl OnDemandMemory {
    /// Nobody looks at a disk with the groups in its hand: whoever does finds them held here for as long as it waits. Another's hold is over long before.
    #[track_caller]
    pub(super) fn forbid_a_look(&self, look: &str) {
        let free = (0..10_000).any(|_| {
            let held = matches!(self.membership.try_lock(), Err(std::sync::TryLockError::WouldBlock));
            if held {
                std::thread::sleep(Duration::from_millis(1));
            }
            !held
        });
        assert!(free, "{look} under the lock of the groups: a disk that hangs holds every machine's");
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
