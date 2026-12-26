//! The other end of a connection.

use std::io;
use std::net::{IpAddr, TcpStream};

/// What a look at a connection says of its other end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// Its half of the connection is open.
    Here,
    /// It says nothing more. It has left, or it has closed only its own half and waits for what it is told: a socket says the same of both, until something
    /// is sent to it.
    Ended,
    /// Nobody is there.
    Gone,
}

/// A connected socket, asked what only a socket can say.
#[derive(Debug)]
pub struct Peer {
    stream: TcpStream,
}

impl Peer {
    /// The other end of `stream`.
    pub fn new(stream: TcpStream) -> Self {
        Self { stream }
    }

    /// Whether the other end is there.
    pub fn presence(&self) -> Presence {
        Self::presence_at(&self.stream)
    }

    /// Whether the other end of `stream` is there, asked without taking a byte of what it sent. After a request's
    /// body the socket reads again only on its closing, because no client of the caravan pipelines.
    /// A socket that cannot be asked counts as gone: nothing can be told to it either.
    pub fn presence_at(stream: &TcpStream) -> Presence {
        if stream.set_nonblocking(true).is_err() {
            return Presence::Gone;
        }
        let mut probe = [0u8; 1];
        let answer = stream.peek(&mut probe);
        let restored = stream.set_nonblocking(false).is_ok();
        match answer {
            _ if !restored => Presence::Gone,
            // On Linux an end that was read stays an end: that what was sent since was refused is the socket's own error there, and it is said once.
            Ok(0) if matches!(stream.take_error(), Ok(None)) => Presence::Ended,
            Ok(0) => Presence::Gone,
            Ok(_) => Presence::Here,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Presence::Here,
            Err(_) => Presence::Gone,
        }
    }

    /// The other end's address, as text; `None` when the socket cannot say.
    pub fn address(&self) -> Option<IpAddr> {
        self.stream.peer_addr().ok().map(|address| address.ip())
    }

    /// The socket.
    pub fn stream(&self) -> &TcpStream {
        &self.stream
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::{Shutdown, TcpListener};

    fn pair() -> (TcpStream, Peer) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (far, _) = listener.accept().unwrap();
        (near, Peer::new(far))
    }

    #[test]
    fn a_silent_client_is_still_there() {
        let (_near, peer) = pair();
        assert_eq!(peer.presence(), Presence::Here);
        assert_eq!(peer.address().unwrap().to_string(), "127.0.0.1");
    }

    #[test]
    fn a_client_with_something_unread_is_still_there_and_keeps_it() {
        let (mut near, peer) = pair();
        near.write_all(b"x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(peer.presence(), Presence::Here);
        let mut kept = [0u8; 1];
        assert_eq!(peer.stream().peek(&mut kept).unwrap(), 1);
    }

    /// A client that closed only its own half and one that left look the same, and what is sent to them tells them apart (issue #772).
    #[test]
    fn an_end_is_told_from_a_leave_by_what_is_sent() {
        for (leaves, said) in [(false, Presence::Ended), (true, Presence::Gone)] {
            let (near, peer) = pair();
            near.shutdown(Shutdown::Write).unwrap();
            let near = (!leaves).then_some(near);
            std::thread::sleep(std::time::Duration::from_millis(50));
            assert_eq!([peer.presence(), peer.presence()], [Presence::Ended; 2], "leaves: {leaves}");
            peer.stream().write_all(b"x").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
            assert_eq!(peer.presence(), said, "leaves: {leaves}");
            drop(near);
        }
    }
}
