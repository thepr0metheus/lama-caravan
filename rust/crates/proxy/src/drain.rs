//! The way out of a proxy that is replaced or left alone: it takes no new connection, finishes what it started and ends.
//!
//! The controller decides which proxy serves the entry. When it starts another one — a new file of the program, or a new release of the
//! controller started in its own place — it tells the one before to leave (SIGTERM, `leave_when_told`). The new one accepts from the same
//! socket meanwhile (rules::EntrySocket): no client is refused, and none of the old one's streams is cut, for it answers them to their last
//! byte.
//!
//! A controller that ends takes the same way out with it. The controller starts this process in a session of its own, and nothing else tells it the
//! controller is gone: outside a container it would stay, holding the entry's socket against the proxy of the next controller.

use crate::log::Log;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// This process's way out.
#[derive(Debug)]
pub struct Drain {
    keeper: Option<u32>,
    draining: AtomicBool,
    open: AtomicUsize,
}

impl Drain {
    /// How often the keeper is looked for. One system call each time, and the proxy of the next controller waits for this one's port: it stood in the way for up
    /// to two seconds (#772).
    pub const TURN: Duration = Duration::from_millis(250);
    /// The longest it stays for a request: past any client's patience, it is holding nobody's answer.
    pub const LONGEST_SECONDS: f64 = 7200.0;
    /// Why it leaves when the controller says so.
    pub const TOLD: &'static str = "the controller told it to leave";

    /// The way out of a process `keeper` started: it also leaves when that process is gone. `None`: started by hand, with nobody to lose.
    pub fn kept_by(keeper: Option<u32>) -> Self {
        Self { keeper, draining: AtomicBool::new(false), open: AtomicUsize::new(0) }
    }

    /// Why this process is to leave by what it sees itself; `None` while it is to stay.
    pub fn why_leave(&self) -> Option<&'static str> {
        self.keeper_gone().then_some("the controller that keeps it is gone")
    }

    /// Whether this process has another parent than the one that said it keeps it. A process that loses its parent gets a new one; the id is compared with
    /// the word, not with what was read at the start, so a keeper that was gone before the first look is seen too. A controller that starts
    /// its new release in its own place keeps its id, and so keeps this process.
    fn keeper_gone(&self) -> bool {
        self.keeper.is_some_and(|keeper| std::os::unix::process::parent_id() != keeper)
    }

    /// From now on it takes no new connection; `why` is said once, by the first who asks.
    pub fn leave(&self, why: &str) {
        if !self.draining.swap(true, Ordering::AcqRel) {
            Log::line(&format!("caravan-proxy: {why}: it takes no new connection, the running requests finish"));
        }
    }

    /// Leaves once the controller says so: a SIGTERM, which `main` holds back in every thread for this one to wait for. A process that
    /// cannot wait for it is ended by it the system's way, at once, and says so at its start.
    pub fn leave_when_told(self: &Arc<Self>) {
        let drain = Arc::clone(self);
        let waiting =
            std::thread::Builder::new().name("told-to-leave".into()).spawn(move || match os::Signals::wait_terminate() {
                Ok(()) => drain.leave(Self::TOLD),
                Err(error) => {
                    Log::line(&format!("caravan-proxy: cannot wait for the word to leave ({error}): a SIGTERM ends it at once"))
                }
            });
        if let Err(error) = waiting {
            Log::line(&format!("caravan-proxy: no thread to wait for the word to leave: {error}"));
        }
    }

    /// Whether it is on its way out.
    pub fn is_on(&self) -> bool {
        self.draining.load(Ordering::Acquire)
    }

    /// How many connections are being served, and new sign-ins asked for beside them.
    pub fn open(&self) -> usize {
        self.open.load(Ordering::Acquire)
    }

    /// A connection begins. Counted before its thread starts, so that the last one cannot slip past the count; it ends when this is
    /// dropped, on any way out of its thread. A new sign-in is asked for with one in hand too (`ProviderAccess`): this process is to be there for the answer.
    pub fn connection(self: &Arc<Self>) -> OpenConnection {
        self.open.fetch_add(1, Ordering::AcqRel);
        OpenConnection { drain: Arc::clone(self) }
    }
}

/// One connection being served.
#[derive(Debug)]
pub struct OpenConnection {
    drain: Arc<Drain>,
}

impl Drop for OpenConnection {
    fn drop(&mut self) {
        self.drain.open.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_leaves_for_a_keeper_that_is_gone_and_says_why() {
        let parent = std::os::unix::process::parent_id();
        assert_eq!(Drain::kept_by(None).why_leave(), None, "nobody said they keep it: nobody to lose");
        assert_eq!(Drain::kept_by(Some(parent)).why_leave(), None);
        assert_eq!(Drain::kept_by(Some(parent + 1)).why_leave(), Some("the controller that keeps it is gone"));
    }

    /// Issue #772 (Н070). A test cannot lose its parent: that the door closes then, `scripts/test_rust_alone.py` sees with the programs running.
    #[test]
    fn a_keeper_that_is_gone_is_missed_soon() {
        assert!(Drain::TURN <= Duration::from_millis(250), "{:?}", Drain::TURN);
    }

    #[test]
    fn it_starts_open_and_leaving_closes_it_once() {
        let drain = Drain::kept_by(None);
        assert!(!drain.is_on());
        drain.leave(Drain::TOLD);
        assert!(drain.is_on());
        drain.leave("again");
        assert!(drain.is_on());
    }

    #[test]
    fn connections_are_counted_to_their_end_a_panic_included() {
        let drain = Arc::new(Drain::kept_by(None));
        let one = drain.connection();
        let two = drain.connection();
        assert_eq!(drain.open(), 2);
        drop(one);
        assert_eq!(drain.open(), 1);
        let ended = std::thread::spawn(move || {
            let _two = two;
            panic!("a bug inside one request");
        })
        .join();
        assert!(ended.is_err());
        assert_eq!(drain.open(), 0);
    }
}
