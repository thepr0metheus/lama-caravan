//! A cell's connection as the machine's entry waits on it: with an eye on the client the answer is for.
//!
//! A cell may be silent for as long as its model reads the request, and that may take longer than any limit would allow: while the client
//! waits, so does the entry. A cell that hangs is silent for good, and its client leaves: then nobody waits, and the cell's connection ends with
//! the client's. Until 2.83.0 the client was not looked at, and a request it had left stayed open for the ten minutes a cell might be silent
//! (issue #781).

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// The connection to a cell, read and written for a client.
#[derive(Debug)]
pub struct Watched<'client> {
    cell: TcpStream,
    client: &'client TcpStream,
}

impl<'client> Watched<'client> {
    /// How long a wait for the cell goes before the client is looked at.
    pub const TURN: Duration = Duration::from_secs(1);
    /// How much of what came past a request one look takes, in bytes.
    const PAST: usize = 16 << 10;

    /// `cell`'s connection, for the client behind `client`.
    pub fn over(cell: TcpStream, client: &'client TcpStream) -> io::Result<Self> {
        cell.set_read_timeout(Some(Self::TURN))?;
        cell.set_write_timeout(Some(Self::TURN))?;
        Ok(Self { cell, client })
    }

    /// Whether anybody waits for the cell yet: the error the wait ends with, when its client has left. A connection is answered here once, so
    /// what a client sends past its request is nobody's: it is taken off the socket, or the client's end would stay unseen behind it.
    pub fn look(client: &TcpStream) -> io::Result<()> {
        client.set_nonblocking(true)?;
        let said = (&*client).read(&mut [0u8; Self::PAST]);
        client.set_nonblocking(false)?;
        match said {
            Ok(count) if count > 0 => Ok(()),
            Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => Ok(()),
            // Its end, or its connection broke.
            Ok(_) | Err(_) => Err(io::Error::new(io::ErrorKind::ConnectionAborted, "the client left")),
        }
    }

    /// `once` again and again until it is done, the client looked at between.
    fn while_waited_for(&mut self, mut once: impl FnMut(&mut TcpStream) -> io::Result<usize>) -> io::Result<usize> {
        loop {
            match once(&mut self.cell) {
                // A wait that has taken its turn is told by the one word or the other, as the system has it.
                Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {
                    Self::look(self.client)?
                }
                done => return done,
            }
        }
    }
}

impl Read for Watched<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.while_waited_for(|cell| cell.read(out))
    }
}

impl Write for Watched<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.while_waited_for(|cell| cell.write(bytes))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.cell.flush()
    }
}
