//! A connection opened to a name: its addresses in turn, the first that answers.
//!
//! A name often has more than one: `localhost` is `::1` before `127.0.0.1` on Linux, and a provider's name has IPv6 addresses a home with
//! no IPv6 route cannot reach. Taking the first alone refuses a provider that answers on the second.

use crate::stream::Stream;
use crate::tls::TrustedRoots;
use std::io;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

/// One wait for an address: the socket's own call, and a test's stand-in for it.
type Knock<'a> = dyn FnMut(&SocketAddr, Duration) -> io::Result<TcpStream> + 'a;

/// How long a connection may take.
#[derive(Debug, Clone, Copy)]
pub struct Dial {
    /// How long one wait takes before the caller looks around.
    pub turn: Duration,
    /// How long it may take in all: every address of the name, and the handshake where it is spoken to over TLS.
    pub limit: Duration,
}

impl Dial {
    /// How long an address gets at the most while another stands behind it, however long the limit is.
    const ONE_OF_MANY: Duration = Duration::from_secs(10);

    /// A connection to `host`'s addresses. `look_around` runs each time a wait has taken its turn: it says whether to go on.
    pub fn open<E: From<io::Error>>(
        self,
        host: &str,
        port: u16,
        look_around: &mut dyn FnMut() -> Result<(), E>,
    ) -> Result<TcpStream, E> {
        self.reach(host, port, look_around).map(|(socket, _)| socket)
    }

    /// The same, spoken to over TLS. One that takes the connection and says nothing of the handshake is left at the same limit.
    pub fn secured<E: From<io::Error>>(
        self,
        roots: &TrustedRoots,
        host: &str,
        port: u16,
        look_around: &mut dyn FnMut() -> Result<(), E>,
    ) -> Result<Stream, E> {
        let (socket, mut left) = self.reach(host, port, look_around)?;
        socket.set_read_timeout(Some(self.turn))?;
        roots.wrap(socket, host, &mut || {
            left = left.saturating_sub(self.turn);
            if left.is_zero() {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "the handshake timed out").into());
            }
            look_around()
        })
    }

    /// The connection, and what is left of the limit.
    fn reach<E: From<io::Error>>(
        self,
        host: &str,
        port: u16,
        look_around: &mut dyn FnMut() -> Result<(), E>,
    ) -> Result<(TcpStream, Duration), E> {
        let addresses: Vec<SocketAddr> = (host, port).to_socket_addrs()?.collect();
        self.first_that_answers(&addresses, &mut TcpStream::connect_timeout, look_around)
    }

    /// The first of `addresses` that answers, and what is left of the limit; every one refused is the last one's error. Each gets an equal share
    /// of what those before it left: one that says nothing must not spend the others' time. No clock here: a wait that comes back empty has taken
    /// all of it, so the waits count the time.
    fn first_that_answers<E: From<io::Error>>(
        self,
        addresses: &[SocketAddr],
        knock: &mut Knock<'_>,
        look_around: &mut dyn FnMut() -> Result<(), E>,
    ) -> Result<(TcpStream, Duration), E> {
        let mut failed = io::Error::new(io::ErrorKind::NotFound, "the name has no address");
        let mut left = self.limit;
        for (address, to_go) in addresses.iter().zip((1..=addresses.len() as u32).rev()) {
            let mut share = if to_go == 1 { left } else { (left / to_go).min(Self::ONE_OF_MANY) };
            loop {
                let wait = self.turn.min(share);
                match knock(address, wait) {
                    Ok(socket) => return Ok((socket, left)),
                    Err(error) => failed = error,
                }
                if failed.kind() != io::ErrorKind::TimedOut {
                    break;
                }
                (share, left) = (share.saturating_sub(wait), left.saturating_sub(wait));
                if share.is_zero() {
                    break;
                }
                look_around()?;
            }
        }
        Err(failed.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    const DIAL: Dial = Dial { turn: Duration::from_secs(1), limit: Duration::from_secs(2) };

    use crate::refused::Refused;

    fn walk(addresses: &[SocketAddr]) -> io::Result<TcpStream> {
        let found = DIAL.first_that_answers::<io::Error>(addresses, &mut TcpStream::connect_timeout, &mut || Ok(()));
        found.map(|(socket, _)| socket)
    }

    const SECOND: Duration = Duration::from_secs(1);

    /// The waits `dial` spends on so many addresses, by the address, where each does as `says` of its number: `None` for one that answers nothing.
    fn waits(dial: Dial, count: u16, says: &dyn Fn(usize) -> Option<io::ErrorKind>) -> Vec<Vec<Duration>> {
        let addresses: Vec<SocketAddr> = (1..=count).map(|port| SocketAddr::from(([127, 0, 0, 1], port))).collect();
        let mut spent = vec![Vec::new(); addresses.len()];
        let mut knock = |address: &SocketAddr, wait: Duration| {
            let at = usize::from(address.port()) - 1;
            spent[at].push(wait);
            Err(io::Error::from(says(at).unwrap_or(io::ErrorKind::TimedOut)))
        };
        dial.first_that_answers::<io::Error>(&addresses, &mut knock, &mut || Ok(())).unwrap_err();
        spent
    }

    /// Issue #761: a request waited ten minutes for a machine switched off, and so long for each address of a name after the first.
    #[test]
    fn the_limit_is_for_every_address_together_and_each_has_its_share() {
        let dial = Dial { turn: 2 * SECOND, limit: 10 * SECOND };
        let one = [2, 2, 2, 2, 2].map(|seconds| seconds * SECOND).to_vec();
        assert_eq!(waits(dial, 1, &|_| None).concat(), one);
        let half = [2, 2, 1].map(|seconds| seconds * SECOND).to_vec();
        assert_eq!(waits(dial, 2, &|_| None), [half.clone(), half]);
        for count in [3, 8] {
            let spent = waits(dial, count, &|_| None);
            assert!(
                spent.iter().all(|waits| waits.iter().sum::<Duration>() >= 10 * SECOND / u32::from(count) - SECOND / 100),
                "{spent:?}"
            );
            assert!(spent.iter().flatten().sum::<Duration>() <= 10 * SECOND, "{spent:?}");
        }
        let refused = waits(dial, 2, &|at| (at == 0).then_some(io::ErrorKind::ConnectionRefused));
        assert_eq!(refused, [vec![2 * SECOND], one], "one that refuses costs the others nothing");
    }

    /// On a successful connection the handshake gets only what the previous address left.
    #[test]
    fn the_first_address_spends_part_of_the_handshake_limit() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let open = listener.local_addr().unwrap();
        let first = Refused::new();
        let mut knock = |address: &SocketAddr, wait: Duration| {
            if *address == first.address() {
                Err(io::Error::from(io::ErrorKind::TimedOut))
            } else {
                TcpStream::connect_timeout(address, wait)
            }
        };
        let (socket, left) = DIAL.first_that_answers::<io::Error>(&[first.address(), open], &mut knock, &mut || Ok(())).unwrap();
        assert_eq!(socket.peer_addr().unwrap(), open);
        assert_eq!(left, SECOND);
    }

    /// A limit of minutes is for the last: a download is not to spend them on an address that says nothing.
    #[test]
    fn one_of_many_gets_ten_seconds_at_the_most() {
        let hour = Dial { turn: 3_600 * SECOND, limit: 3_600 * SECOND };
        assert_eq!(waits(hour, 2, &|_| None), [vec![10 * SECOND], vec![3_590 * SECOND]]);
    }

    #[test]
    fn a_caller_that_stops_waiting_is_heard_at_its_next_turn() {
        let address = [SocketAddr::from(([127, 0, 0, 1], 1))];
        let mut knocks = 0;
        let mut knock = |_: &SocketAddr, _: Duration| {
            knocks += 1;
            Err(io::Error::from(io::ErrorKind::TimedOut))
        };
        let said = DIAL.first_that_answers::<io::Error>(&address, &mut knock, &mut || Err(io::Error::other("the client left")));
        assert_eq!((said.unwrap_err().to_string().as_str(), knocks), ("the client left", 1));
    }

    #[test]
    fn the_first_address_that_answers_serves_whatever_stands_before_it() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let open = listener.local_addr().unwrap();
        let (first, second) = (Refused::new(), Refused::new());
        assert_eq!(walk(&[open]).unwrap().peer_addr().unwrap(), open);
        assert_eq!(walk(&[first.address(), open]).unwrap().peer_addr().unwrap(), open);
        assert_eq!(walk(&[first.address(), second.address(), open]).unwrap().peer_addr().unwrap(), open);
        assert_eq!(walk(&[open, first.address()]).unwrap().peer_addr().unwrap(), open);
    }

    #[test]
    fn with_no_address_answering_the_last_one_s_error_is_said() {
        let (first, second) = (Refused::new(), Refused::new());
        let error = walk(&[first.address(), second.address()]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::ConnectionRefused);
    }

    #[test]
    fn a_name_with_no_address_says_so() {
        let error = walk(&[]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(error.to_string(), "the name has no address");
    }

    #[test]
    fn a_name_is_looked_up() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let socket = DIAL.open::<io::Error>("127.0.0.1", port, &mut || Ok(())).unwrap();
        assert_eq!(socket.peer_addr().unwrap().port(), port);
        assert!(DIAL.open::<io::Error>("no-such-name.invalid", port, &mut || Ok(())).is_err());
    }
}
