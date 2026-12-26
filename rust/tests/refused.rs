//! Keep a port out of the ephemeral pool while a test expects it to refuse connections.
//! On macOS this does not exclude an explicit bind to that number with SO_REUSEADDR.

#![allow(clippy::unwrap_used, reason = "the test needs a local socket")]

use std::io::Read;
use std::net::{SocketAddr, TcpListener, TcpStream};

/// The outgoing end of a connection owns its port without listening. The other end closes first so the
/// port is available for a listener as soon as the test drops this end.
pub(crate) struct Refused(TcpStream);

impl Refused {
    pub(crate) fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        drop(listener.accept().unwrap());
        assert_eq!(client.read(&mut [0]).unwrap(), 0);
        Self(client)
    }

    pub(crate) fn address(&self) -> SocketAddr {
        self.0.local_addr().unwrap()
    }
}
