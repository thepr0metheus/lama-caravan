//! The room for the copies of an assembly that joins an on-demand group, sought for as long as somebody asks about it (issue #763). To find it a
//! shelf may have to compare old copies with the library byte by byte, for minutes, and whoever asked cannot wait: the entry of the home network
//! ends any answer after one. So the look goes on by itself, an ask is answered within the seconds it names, and the next one goes on from there.
//! Nothing is promised to the group and nothing comes before an ask hears that there is room: a controller that asks no more leaves nothing behind.

use super::held::{Arrival, Asked, Came, HeldCopies, Room};
use super::own_copy::OwnCopies;
use super::pace::RetryDelays;
use super::reservations::NoRoom;
use super::{CacheKeeper, Wanted};
use crate::errors::AppError;
use os::clock::Clock;
use rules::GroupCopies;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What comes to a shelf for the groups, by the assembly.
pub(super) type Arrivals = BTreeMap<String, Arrival>;

/// Up to which moment of the machine's clock a look goes on.
#[derive(Clone)]
struct Lease {
    clock: Arc<dyn Clock>,
    until: Arc<Mutex<f64>>,
}

impl Lease {
    /// How long it goes on with nobody asking: longer than a controller is away while it is restarted.
    const SECONDS: f64 = 60.0;

    fn new(clock: &Arc<dyn Clock>) -> Self {
        Self { clock: Arc::clone(clock), until: Arc::new(Mutex::new(clock.monotonic() + Self::SECONDS)) }
    }

    fn until(&self) -> MutexGuard<'_, f64> {
        self.until.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lasts(&self) -> bool {
        self.clock.monotonic() < *self.until()
    }

    /// Good for as long again, unless it is over: then what it was for is being undone.
    fn renewed(&self) -> bool {
        let lasts = self.lasts();
        if lasts {
            *self.until() = self.clock.monotonic() + Self::SECONDS;
        }
        lasts
    }
}

/// One look for room.
pub(super) struct Search {
    asked: Asked,
    lease: Lease,
    /// What it came to; `None` while it goes on.
    found: Option<Result<Room, AppError>>,
}

impl Search {
    /// Whether it is for these files and goes on: whoever asks about it keeps it going.
    fn is_for(&self, asked: &Asked) -> bool {
        self.asked == *asked && self.lease.renewed()
    }
}

/// One that nobody took ends, and its room goes back.
impl Drop for Search {
    fn drop(&mut self) {
        let mut until = self.lease.until();
        if until.is_finite() {
            *until = f64::NEG_INFINITY;
        }
    }
}

impl CacheKeeper {
    pub(super) fn arrivals(&self) -> MutexGuard<'_, Arrivals> {
        self.arrivals.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The room of what `cell` is asked for, for a controller that asks again: within these seconds, or how far the look for it came. Nothing here asks
    /// the library: it may be silent for longer than that.
    pub(super) fn room_within<'a>(
        self: &'a Arc<Self>,
        held: &HeldCopies,
        cell: &str,
        asked: &Asked,
        seconds: f64,
    ) -> Result<Came<'a>, AppError> {
        let unasked = OwnCopies::default();
        let is_here = self.models.written_here(&asked.files, asked.hints.as_ref(), true, &unasked)?.is_empty();
        let mut arrivals = self.arrivals();
        match arrivals.get(cell) {
            // A controller of before waits for it on a thread of its own.
            Some(Arrival::Checking) => return Ok(Came::Waits(self.models.comparisons.progress())),
            Some(Arrival::Admitted(..)) if is_here => return Ok(Came::Already(arrivals, 0)),
            Some(Arrival::Admitted(coming, bytes)) if coming == asked => {
                let bytes = *bytes;
                return Ok(Came::Already(arrivals, bytes));
            }
            // Nobody ends the copies that come for its settings of before: these are looked for once those came.
            Some(Arrival::Admitted(..)) => return Ok(Came::Waits(json!({GroupCopies::COMING: true}))),
            Some(Arrival::Sought(_)) | None => {}
        }
        if is_here {
            arrivals.remove(cell);
            return Ok(Came::Already(arrivals, 0));
        }
        self.seek(&mut arrivals, cell, asked, held.with(cell, &asked.files))?;
        self.found_within(arrivals, cell, asked, seconds)
    }

    /// Has the room of these files sought for `cell`: the look under way goes on, and one for others gives way. `protected`: what may not go for it.
    pub(super) fn seek(
        self: &Arc<Self>,
        arrivals: &mut Arrivals,
        cell: &str,
        asked: &Asked,
        protected: Vec<String>,
    ) -> Result<(), AppError> {
        if matches!(arrivals.get(cell), Some(Arrival::Sought(search)) if search.is_for(asked)) {
            return Ok(());
        }
        let lease = Lease::new(&self.models.clock);
        arrivals.insert(cell.to_string(), Arrival::Sought(Search { asked: asked.clone(), lease: lease.clone(), found: None }));
        let (keeper, id, asked) = (Arc::clone(self), cell.to_string(), asked.clone());
        let look = move || keeper.look(&id, &lease, &asked, &protected);
        std::thread::Builder::new().name(format!("room-{cell}")).spawn(look).map(drop).map_err(|error| {
            arrivals.remove(cell);
            AppError::with_status(format!("nobody could look for the room of {cell}: {error}"), 500)
        })
    }

    /// Looks for the room, and keeps what it came to until somebody hears of it or nobody asks any more.
    fn look(&self, cell: &str, lease: &Lease, asked: &Asked, protected: &[String]) {
        let still = lease.clone();
        let wanted = Wanted::while_it(move || still.lasts());
        let mut found = Some(self.sought(cell, &wanted, asked, protected));
        let mut arrivals = self.arrivals();
        while let Some(Arrival::Sought(search)) = arrivals.get_mut(cell)
            && Arc::ptr_eq(&search.lease.until, &lease.until)
        {
            if !lease.lasts() {
                arrivals.remove(cell);
                return;
            }
            if found.is_some() {
                search.found = found.take();
                self.found.notify_all();
            }
            arrivals = self.a_moment_later(arrivals);
        }
    }

    /// The room for these copies. It is looked for anew while the library has yet to say something of it, after the rests of a copy between its tries:
    /// the controller is restarted for each release of its own, and that is no word on the room. Every refusal is a 409, the shelf's own word: by
    /// another status the controller would take the machine for a silent one and ask for ever, or take the assembly in without its files.
    fn sought(&self, cell: &str, wanted: &Wanted, asked: &Asked, protected: &[String]) -> Result<Room, AppError> {
        let mut rests = RetryDelays::ALL.iter();
        loop {
            match self.room_of(cell, wanted, asked, protected) {
                Ok(room) => return Ok(room),
                Err(refused) if !refused.open => return Err(AppError { status: 409, ..refused.refusal }),
                Err(_) => {}
            }
            let Some(rest) = rests.next() else {
                let why = "the library did not answer, and nobody can tell whether there is room for";
                return Err(AppError::with_status(format!("{why} {}. Nothing was copied", Self::called(cell)), 409)
                    .said(GroupCopies::NO_ANSWER, [] as [(&str, &str); 0]));
            };
            self.models.clock.sleep(*rest);
        }
    }

    /// The same, once: what has yet to come, by what the library says of it now, and the room for that.
    fn room_of(&self, cell: &str, wanted: &Wanted, asked: &Asked, protected: &[String]) -> Result<Room, NoRoom> {
        let models = &self.models;
        wanted.check()?;
        // What is here of them stays while the library is asked about the rest.
        let _pins = models.reserve(protected, &BTreeMap::new(), "group", wanted)?;
        let left = models.left_to_bring(asked, wanted, |name, hint| models.look_size(name, hint, wanted))?;
        let bytes = Asked::bytes(&left)?;
        Ok(Room { plan: models.reserve_until(protected, &left, &Self::called(cell), wanted, f64::INFINITY)?, bytes })
    }

    /// The book again, a moment later, or as soon as a look came to something.
    fn a_moment_later<'a>(&'a self, arrivals: MutexGuard<'a, Arrivals>) -> MutexGuard<'a, Arrivals> {
        self.found.wait_timeout(arrivals, Wanted::LOOK).unwrap_or_else(PoisonError::into_inner).0
    }

    /// What the look for the room of these files came to, if it comes to that within `seconds`. Where it goes on, or another ask was told, it is waited for.
    fn found_within<'a>(
        &'a self,
        mut arrivals: MutexGuard<'a, Arrivals>,
        cell: &str,
        asked: &Asked,
        seconds: f64,
    ) -> Result<Came<'a>, AppError> {
        let until = self.models.clock.monotonic() + seconds;
        while let Some(Arrival::Sought(search)) = arrivals.get_mut(cell)
            && search.is_for(asked)
        {
            match search.found.take() {
                // All of them were here: there is nothing to keep room for.
                Some(Ok(room)) if room.bytes == 0 => {
                    arrivals.remove(cell);
                    return Ok(Came::Already(arrivals, 0));
                }
                Some(Ok(room)) => {
                    // From now on it is the group's, for as long as its copies come.
                    *search.lease.until() = f64::INFINITY;
                    return Ok(Came::Room(arrivals, room));
                }
                Some(Err(refusal)) => {
                    arrivals.remove(cell);
                    return Err(refusal);
                }
                None if self.models.clock.monotonic() >= until => break,
                None => arrivals = self.a_moment_later(arrivals),
            }
        }
        Ok(Came::Waits(self.models.comparisons.progress()))
    }
}
