//! The bytes of one connection handed on to a cell and back (door.rs), in one loop on one thread, read by nobody here.
//!
//! A cell that hangs takes a connection and says nothing, and nobody knows how long it will. Whoever asked it leaves after a second or so,
//! asks again, and leaves again. Until 2.83.0 each such question stayed open here for as long as the cell hung, five files and two threads
//! of it: with the board open the scout had no file left after some ten minutes, and not one model of its machine answered (issue #781). So
//! the asker's end is seen whatever the cell does, and it ends the passage:
//!
//! - an asker that said its end has `Patience::grace` to be answered in, counted anew from every byte of the answer it takes. An end says
//!   only that nothing more will be sent, not that nobody listens. Nobody in the caravan ends its half and waits, so the grace is for a person,
//!   and is short: a release in place waits for a moment with no connection (own_release.rs), and an open page asks a cell that hangs every
//!   three seconds, for more than a second each time;
//! - an asker whose connection broke is not waited for at all;
//! - the request is read as it comes, whether the cell takes it or not, and what it has not taken is held here: an end stands behind the
//!   bytes sent before it, and would not be seen while they waited in the socket;
//! - neither side is ever waited for alone: the loop waits for whatever comes first of all it can do.
//!
//! While the asker is there, nothing ends its passage but the cell: a model may read a long request for longer than any limit would allow, and
//! in a live talk both sides may be silent for minutes.

use crate::entry::body::EntryBody;
use os::clock::Clock;
use os::{Readiness, Ways};
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::time::Duration;

/// How much a passage bears before it ends without the cell's word: `USUAL`, and a test's own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patience {
    /// How long an asker that said its end is waited for, in seconds.
    pub grace: f64,
    /// How much of a request is held for a cell that does not take it. Past it the asker is read on only as the cell takes, for the memory
    /// here is the machine's.
    pub held: usize,
    /// How long such an asker is believed to be there, in seconds, with not a byte moved: its end would not be seen.
    pub unheard: f64,
}

impl Patience {
    /// The longest request the machine's entry takes is held here too; an asker of a longer one is believed for as long as a connection whose
    /// other end says nothing (`Reception::ASKING`).
    pub const USUAL: Self = Self { grace: 0.5, held: EntryBody::MOST, unheard: 300.0 };
}

/// The asker, as the passage knows it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Asker {
    /// It may send more.
    Here,
    /// It said its end; since this moment, on the monotonic clock, it has taken nothing.
    SaidItsEnd(f64),
    /// Its connection broke: nobody is there.
    Gone,
}

/// The cell, as the passage knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Taking {
    /// It takes the request.
    Yes,
    /// It was told that the request has ended.
    Told,
    /// It takes no more: its way in broke. What it answered before that may still be on its way.
    Broke,
}

/// One passage, from an asker to a cell and back.
pub struct Passage<'way> {
    asker: &'way TcpStream,
    cell: &'way TcpStream,
    clock: &'way dyn Clock,
    patience: Patience,
    asked_by: Asker,
    taking: Taking,
    /// Whether the cell may answer more.
    answers: bool,
    /// The request's bytes the cell has not taken yet.
    to_cell: VecDeque<u8>,
    /// The answer's bytes the asker has not taken yet: one chunk at the most.
    to_asker: VecDeque<u8>,
    /// When a byte moved last, either way.
    moved: f64,
}

impl<'way> Passage<'way> {
    const CHUNK: usize = 64 << 10;

    /// The passage between `asker` and `cell`, `held` the bytes read off the asker already that the cell has not taken.
    pub fn between(
        asker: &'way TcpStream,
        cell: &'way TcpStream,
        held: Vec<u8>,
        clock: &'way dyn Clock,
        patience: Patience,
    ) -> Self {
        Self {
            asker,
            cell,
            clock,
            patience,
            asked_by: Asker::Here,
            taking: Taking::Yes,
            answers: true,
            to_cell: VecDeque::from(held),
            to_asker: VecDeque::new(),
            moved: clock.monotonic(),
        }
    }

    /// Hands the bytes on until the cell has said all it had, or nobody is there to hear it. The cell's connection ends with that; the
    /// asker's is left to whoever answers it to close (`net::Closing`).
    pub fn run(mut self) {
        if self.asker.set_nonblocking(true).is_ok() && self.cell.set_nonblocking(true).is_ok() {
            let mut chunk = vec![0u8; Self::CHUNK];
            while self.goes_on() && self.turn(&mut chunk).is_ok() {}
        }
        // Either side may have gone already: there is nothing to say about a socket that will not shut, or will not wait.
        drop(self.cell.shutdown(Shutdown::Both));
        drop(self.asker.set_nonblocking(false));
    }

    fn goes_on(&self) -> bool {
        let is_answered = !self.answers && self.to_asker.is_empty();
        let is_waited_for = self.asked_by != Asker::Gone && self.left().is_none_or(|left| !left.is_zero());
        is_waited_for && !is_answered
    }

    /// Whether the asker is read now.
    fn is_heard(&self) -> bool {
        self.asked_by == Asker::Here && self.to_cell.len() < self.patience.held
    }

    /// How long the asker is waited for yet; `None`: as long as it takes.
    fn left(&self) -> Option<Duration> {
        let until = match self.asked_by {
            Asker::SaidItsEnd(since) => since + self.patience.grace,
            Asker::Here if !self.is_heard() => self.moved + self.patience.unheard,
            Asker::Here | Asker::Gone => return None,
        };
        Some(Duration::from_secs_f64((until - self.clock.monotonic()).max(0.0)))
    }

    /// Waits until something can be done, and does it.
    fn turn(&mut self, chunk: &mut [u8]) -> io::Result<()> {
        let of_asker = Ways { read: self.is_heard(), write: !self.to_asker.is_empty() };
        // The answer is read on once the asker has taken what was read of it: a slow asker holds the cell back, and fills no memory here.
        let of_cell = Ways { read: self.answers && self.to_asker.is_empty(), write: !self.to_cell.is_empty() };
        // A millisecond more than is left: the wait counts whole ones, and must not come back just before the end.
        let limit = self.left().map(|left| left + Duration::from_millis(1));
        let (asker, cell) = Readiness::of_pair((self.asker, of_asker), (self.cell, of_cell), limit)?;
        if asker.read {
            self.hears_asker(chunk);
        }
        if cell.read {
            self.hears_cell(chunk);
        }
        self.tells_cell();
        self.tells_asker();
        Ok(())
    }

    /// `None`: nothing could be done now after all.
    fn done(result: io::Result<usize>) -> Option<io::Result<usize>> {
        match result {
            Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => None,
            said => Some(said),
        }
    }

    fn hears_asker(&mut self, chunk: &mut [u8]) {
        match Self::done(self.asker.read(chunk)) {
            None => {}
            Some(Ok(0)) => self.asked_by = Asker::SaidItsEnd(self.clock.monotonic()),
            Some(Ok(count)) => {
                self.moved = self.clock.monotonic();
                // A cell that takes no more is told no more; the asker is heard on, for its end.
                if self.taking == Taking::Yes {
                    self.to_cell.extend(chunk.get(..count).unwrap_or_default());
                }
            }
            Some(Err(_)) => self.asked_by = Asker::Gone,
        }
    }

    fn hears_cell(&mut self, chunk: &mut [u8]) {
        match Self::done(self.cell.read(chunk)) {
            None => {}
            Some(Ok(count)) if count > 0 => self.to_asker.extend(chunk.get(..count).unwrap_or_default()),
            Some(_) => self.answers = false,
        }
    }

    /// What the cell takes of the request now; and, once it has taken all of it, that the asker's end was its end.
    fn tells_cell(&mut self) {
        while !self.to_cell.is_empty() {
            match Self::done(self.cell.write(self.to_cell.as_slices().0)) {
                None => return,
                Some(Ok(count)) if count > 0 => {
                    self.moved = self.clock.monotonic();
                    drop(self.to_cell.drain(..count));
                }
                Some(_) => (self.taking, self.to_cell) = (Taking::Broke, VecDeque::new()),
            }
        }
        // The room of a request that is taken is given back: it may be as much as the hold, and the answer take an hour.
        self.to_cell = VecDeque::new();
        if self.taking == Taking::Yes && self.asked_by != Asker::Here {
            drop(self.cell.shutdown(Shutdown::Write));
            self.taking = Taking::Told;
        }
    }

    /// What the asker takes of the answer now. One that takes it is there, whatever it said before.
    fn tells_asker(&mut self) {
        while !self.to_asker.is_empty() {
            match Self::done(self.asker.write(self.to_asker.as_slices().0)) {
                None => return,
                Some(Ok(count)) if count > 0 => {
                    self.moved = self.clock.monotonic();
                    drop(self.to_asker.drain(..count));
                    if let Asker::SaidItsEnd(since) = &mut self.asked_by {
                        *since = self.moved;
                    }
                }
                Some(_) => (self.asked_by, self.to_asker) = (Asker::Gone, VecDeque::new()),
            }
        }
    }
}

#[cfg(test)]
mod tests;
