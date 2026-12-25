//! The controller's intake (issue #735): how many requests it works on at once, and how many connections it keeps open.
//!
//! On 2026-12-21 the controller on the NAS took a thread for every connection and worked every request to its end, whether its client
//! still waited or not. The board gives a reading up after 4 s and asks again a second later; once an answer took longer than that, the
//! readings given up came faster than they were done, every one of them waited for the admin document's one lock, and 1939 threads of
//! 1949 stood in that queue while the NAS ran out of memory and then of processor.
//!
//! So the reads of the pages and of agents, and a scout's report, take one of `PLACES` places of work. One that finds none waits; every
//! `LOOK` it sees whether its client is still there, and one whose client left ends with no work done. One that waited `PATIENCE` is
//! answered 503: the NAS's proxy waits 60 s, and a page gets words instead of a cut. Past `CONNECTIONS` open connections a new one is
//! answered 503 at the door and takes no thread at all.

use super::access::{Access, RouteAccess};
use os::clock::Clock;
use plumbing::Log;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// The intake of one controller.
pub struct Admission {
    places: usize,
    patience: f64,
    most_connections: usize,
    /// The places taken.
    taken: Mutex<usize>,
    /// Told when a place is freed.
    freed: Condvar,
    /// The connections open.
    open: AtomicUsize,
    /// Whether a refusal was said in the log since the intake last let a request or a connection in: one line for a busy spell.
    said_busy: AtomicBool,
    said_full: AtomicBool,
}

/// What became of one request at the intake.
pub enum Turn<'intake> {
    /// Not a request the intake holds: it goes to its work at once.
    Free,
    /// A place of work, held until this is dropped.
    Placed(Place<'intake>),
    /// Its client left while it waited: no work, and nobody to answer.
    Left,
    /// No place came within the patience.
    Busy,
}

impl Turn<'_> {
    /// Whether the request goes on to its work.
    pub fn goes_on(&self) -> bool {
        matches!(self, Self::Free | Self::Placed(_))
    }
}

/// One place of work, freed when dropped.
pub struct Place<'intake> {
    intake: &'intake Admission,
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        *self.intake.taken() -= 1;
        self.intake.freed.notify_one();
    }
}

/// One open connection, counted until it is dropped.
pub struct Opened {
    intake: Arc<Admission>,
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.intake.open.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Admission {
    /// The places of work: two to a core of the NAS's four.
    pub const PLACES: usize = 8;
    /// How long a request waits for a place, in seconds: less than the 60 s the NAS's proxy waits.
    pub const PATIENCE: f64 = 20.0;
    /// The connections kept open at most.
    pub const CONNECTIONS: usize = 256;
    /// How often a waiting request looks at its client.
    const LOOK: Duration = Duration::from_millis(100);
    /// What a request that found no place is told.
    pub const BUSY: &'static str = "the controller is busy: no place for this request came in 20 s, ask again later";
    /// What a connection past the most is told.
    pub const FULL: &'static str = "the controller is busy: too many connections are open, ask again later";
    /// What the intake lets through at once, whatever it is: the controller's health, which a delivery and Docker ask, and a live talk
    /// with a cell, which holds its connection as long as the talk goes on. A machine's reads with the fleet token are let through too
    /// (`holds`): files and gauges a scout pulls for minutes.
    const FREE_GET: [&'static str; 4] = ["/health", "/api/health", "/healthz", "/api/cell-live"];
    /// The writes the intake holds: a scout's report, every 60 s and every 5 s during a start, given up by the scout after 5 s. Every
    /// other write is a person's or an agent's action, rare, and waits for nothing.
    const HELD_POST: [&'static str; 1] = ["/api/topology/client-heartbeat"];

    /// An intake of `places` places, `patience` seconds of waiting and `most_connections` connections open.
    pub fn new(places: usize, patience: f64, most_connections: usize) -> Self {
        Self {
            places,
            patience,
            most_connections,
            taken: Mutex::new(0),
            freed: Condvar::new(),
            open: AtomicUsize::new(0),
            said_busy: AtomicBool::new(false),
            said_full: AtomicBool::new(false),
        }
    }

    /// The controller's own: `PLACES`, `PATIENCE`, `CONNECTIONS`.
    pub fn usual() -> Self {
        Self::new(Self::PLACES, Self::PATIENCE, Self::CONNECTIONS)
    }

    /// Whether the intake holds a request of `method` on `path` (one that is not a file of the pages, `RouteTable::is_file`).
    pub fn holds(method: &str, path: &str) -> bool {
        match method {
            "GET" => !Self::FREE_GET.contains(&path) && RouteAccess::kind(method, path) != Access::Machine,
            "POST" => Self::HELD_POST.contains(&path),
            _ => false,
        }
    }

    /// A place for one request, waited for as long as the patience lasts and its client is there; `left` says whether the client is gone.
    pub fn wait(&self, clock: &dyn Clock, left: impl Fn() -> bool) -> Turn<'_> {
        let since = clock.monotonic();
        loop {
            // The client is looked at before every place, a free one too: a request may have come here late, after its client left
            // (the review of !1208). Looked at with the intake's lock let go: a look is a call to the system, and 256 of them wait.
            if left() {
                self.pass_on();
                return Turn::Left;
            }
            let mut taken = self.taken();
            if *taken < self.places {
                *taken += 1;
                self.said_busy.store(false, Ordering::SeqCst);
                return Turn::Placed(Place { intake: self });
            }
            if clock.monotonic() - since >= self.patience {
                drop(taken);
                self.pass_on();
                if !self.said_busy.swap(true, Ordering::SeqCst) {
                    Log::line(&format!(
                        "[intake] a request waited {} s for one of {} places: answered 503",
                        self.patience, self.places
                    ));
                }
                return Turn::Busy;
            }
            drop(self.freed.wait_timeout(taken, Self::LOOK).unwrap_or_else(PoisonError::into_inner));
        }
    }

    /// A connection let in and counted; none past the most.
    pub fn open(self: &Arc<Self>) -> Option<Opened> {
        if self.open.fetch_add(1, Ordering::SeqCst) >= self.most_connections {
            self.open.fetch_sub(1, Ordering::SeqCst);
            if !self.said_full.swap(true, Ordering::SeqCst) {
                Log::line(&format!("[intake] {} connections are open: a new one is answered 503", self.most_connections));
            }
            return None;
        }
        self.said_full.store(false, Ordering::SeqCst);
        Some(Opened { intake: Arc::clone(self) })
    }

    /// The connections open now, a thread to each.
    pub fn connections(&self) -> usize {
        self.open.load(Ordering::SeqCst)
    }

    /// A request that leaves the wait may have been told of a freed place meant for another: it tells the next one.
    fn pass_on(&self) {
        self.freed.notify_one();
    }

    fn taken(&self) -> MutexGuard<'_, usize> {
        self.taken.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use os::clock::SystemClock;
    use std::time::Instant;

    fn full(places: usize, patience: f64) -> (Admission, SystemClock) {
        (Admission::new(places, patience, 4), SystemClock::new())
    }

    #[test]
    fn a_request_takes_a_free_place_at_once_and_frees_it_when_done() {
        let (intake, clock) = full(2, 5.0);
        let first = intake.wait(&clock, || false);
        let second = intake.wait(&clock, || false);
        assert!(first.goes_on() && second.goes_on(), "two places, two requests at work");
        drop(first);
        let started = Instant::now();
        assert!(matches!(intake.wait(&clock, || false), Turn::Placed(_)), "the place freed is taken");
        assert!(started.elapsed() < Duration::from_millis(50), "and at once: {:?}", started.elapsed());
    }

    #[test]
    fn a_request_with_no_place_is_refused_once_the_patience_is_over() {
        let (intake, clock) = full(1, 0.3);
        let held = intake.wait(&clock, || false);
        let started = Instant::now();
        let turn = intake.wait(&clock, || false);
        let waited = started.elapsed();
        assert!(matches!(turn, Turn::Busy), "no place came");
        assert!(!turn.goes_on(), "negative: a busy request does no work");
        assert!(
            waited >= Duration::from_millis(300) && waited < Duration::from_millis(700),
            "it waited the patience: {waited:?}"
        );
        drop(held);
    }

    #[test]
    fn a_request_whose_client_left_ends_without_a_place() {
        let (intake, clock) = full(1, 20.0);
        let held = intake.wait(&clock, || false);
        let gone = AtomicBool::new(false);
        let started = Instant::now();
        let turn = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(150));
                gone.store(true, Ordering::SeqCst);
            });
            intake.wait(&clock, || gone.load(Ordering::SeqCst))
        });
        assert!(matches!(turn, Turn::Left), "its client left");
        assert!(started.elapsed() < Duration::from_millis(400), "seen within a look or two: {:?}", started.elapsed());
        assert_eq!(*intake.taken(), 1, "negative: it took no place");
        drop(held);
    }

    #[test]
    fn a_request_whose_client_left_takes_no_free_place_either() {
        let (intake, clock) = full(2, 5.0);
        let turn = intake.wait(&clock, || true);
        assert!(matches!(turn, Turn::Left), "its client is gone before its turn: no work, though a place is free");
        assert_eq!(*intake.taken(), 0, "negative: the place stays free");
    }

    #[test]
    fn a_place_freed_goes_to_a_request_that_waits() {
        let (intake, clock) = full(1, 5.0);
        let held = intake.wait(&clock, || false);
        let started = Instant::now();
        let turn = std::thread::scope(|scope| {
            let waiting = scope.spawn(|| matches!(intake.wait(&clock, || false), Turn::Placed(_)));
            std::thread::sleep(Duration::from_millis(50));
            drop(held);
            waiting.join().unwrap()
        });
        assert!(turn, "the waiting request got the place");
        assert!(started.elapsed() < Duration::from_millis(300), "soon after it was freed: {:?}", started.elapsed());
    }

    #[test]
    fn connections_past_the_most_are_not_let_in_until_one_ends() {
        let intake = Arc::new(Admission::new(1, 1.0, 2));
        let first = intake.open();
        let second = intake.open();
        assert!(first.is_some() && second.is_some(), "two of two");
        assert!(intake.open().is_none(), "the third is refused");
        assert!(intake.open().is_none(), "and so is the next");
        assert_eq!(intake.connections(), 2, "with nothing counted for the refused");
        drop(first);
        assert!(intake.open().is_some(), "one ended, one more comes in");
    }

    #[test]
    fn the_intake_holds_the_reads_and_a_scout_s_report_and_nothing_else() {
        for (method, path) in [
            ("GET", "/api/system-monitor"),
            ("GET", "/api/topology"),
            ("GET", "/board"),
            ("POST", "/api/topology/client-heartbeat"),
        ] {
            assert!(Admission::holds(method, path), "{method} {path} waits for a place");
        }
        let free = [
            ("GET", "/health"),
            ("GET", "/api/health"),
            ("GET", "/healthz"),
            ("GET", "/api/cell-live"),
            ("GET", "/api/models/download"),
            ("GET", "/api/fleet/speed"),
            ("POST", "/api/cells/start"),
            ("POST", "/api/auth/login"),
            ("DELETE", "/api/aliases"),
        ];
        for (method, path) in free {
            assert!(!Admission::holds(method, path), "negative: {method} {path} goes at once");
        }
    }
}
