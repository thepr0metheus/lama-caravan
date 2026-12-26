//! The entry's socket: a thread for each connection.
//!
//! The controller holds the socket open and hands it to each proxy it starts (rules::EntrySocket): the proxy before and the one after accept
//! from the same socket, so it never closes between them, and a connection that comes while neither accepts waits in its queue. Started
//! without one — by hand, or by a controller of before — the proxy binds the entry's address itself.

use crate::connection::Connection;
use crate::drain::Drain;
use crate::log::Log;
use crate::proxy::Proxy;
use net::Closing;
use os::{Handed, Readiness};
use rules::EntrySocket;
use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

/// The socket it accepts from.
pub struct Listener {
    proxy: Arc<Proxy>,
    socket: TcpListener,
}

impl Listener {
    /// Room for one connection's thread. The deepest it goes is through a provider's refusal, where one answer is told within another: five are read
    /// (`OwnWords::WITHIN` of the rules), and `serde_json` stops at 128 levels in each. That takes less than a third of the room, and less than two thirds of it
    /// in a build for tests.
    pub(crate) const STACK: usize = 1024 * 1024;
    /// How long it rests after `accept` fails, usually for want of file descriptors, before it tries again.
    const REST: Duration = Duration::from_millis(100);
    /// How long a proxy that binds by itself waits for another to let the port go, and how often it asks.
    const BIND_PATIENCE: f64 = 15.0;
    const BIND_TURN: Duration = Duration::from_millis(50);
    /// How long it waits for a connection before it looks whether it is to leave: no connection of its own wakes it, for on a socket
    /// shared with the next proxy that one would take it.
    const LOOK_TURN: Duration = Duration::from_millis(200);
    /// How often a version on its way out counts what is left.
    const DRAIN_TURN: Duration = Duration::from_millis(200);

    /// The entry's socket: the one the controller handed it, or the entry's address bound here. Says why when it has none.
    pub fn open(proxy: Arc<Proxy>) -> Result<Self, String> {
        let socket = match proxy.config.handed {
            Some(number) => Self::handed(number, proxy.config.port)?,
            None => Self::bind(&proxy)?,
        };
        // Many proxies take from one socket: a connection another took first leaves `accept` with nothing, and it does not wait for the next.
        socket.set_nonblocking(true).map_err(|error| format!("the entry's socket cannot be read without waiting: {error}"))?;
        Ok(Self { proxy, socket })
    }

    /// The socket the controller handed under `number`, checked to listen on the entry's port.
    fn handed(number: i32, port: u16) -> Result<TcpListener, String> {
        let socket = Handed::listener(number)
            .map_err(|error| format!("{} says {number}, and it is no socket it can take: {error}", EntrySocket::VARIABLE))?;
        let listens = socket.local_addr().map_err(|error| error.to_string())?;
        if listens.port() != port {
            return Err(format!("the socket handed under {number} listens on {listens}, not on the entry's port {port}"));
        }
        Log::line(&format!("caravan-proxy: entry listening on {listens}, the socket the controller holds"));
        Ok(socket)
    }

    /// Binds the entry's address. A port in use is waited for: another proxy holds it until it sees this one.
    fn bind(proxy: &Proxy) -> Result<TcpListener, String> {
        let address = format!("{}:{}", proxy.config.host, proxy.config.port);
        let began = proxy.clock.monotonic();
        loop {
            match TcpListener::bind(&address) {
                Ok(socket) => {
                    Log::line(&format!("caravan-proxy: entry listening on {address}"));
                    return Ok(socket);
                }
                Err(error)
                    if error.kind() == io::ErrorKind::AddrInUse && proxy.clock.monotonic() - began < Self::BIND_PATIENCE =>
                {
                    std::thread::sleep(Self::BIND_TURN);
                }
                Err(error) => return Err(format!("cannot bind {address}: {error}")),
            }
        }
    }

    /// Serves until this process is to leave and the last request here has its answer.
    pub fn serve(self) -> ExitCode {
        self.start_watching();
        let drain = Arc::clone(&self.proxy.drain);
        while !drain.is_on() {
            match Readiness::of_one(&self.socket, Self::LOOK_TURN) {
                Ok(false) => {}
                Ok(true) => self.take_one(),
                Err(error) => {
                    Log::line(&format!("caravan-proxy: cannot wait for a connection: {error}"));
                    std::thread::sleep(Self::REST);
                }
            }
        }
        self.wait_for_the_last();
        ExitCode::SUCCESS
    }

    /// The connection waiting, unless another proxy took it first.
    fn take_one(&self) {
        match self.socket.accept() {
            Ok((stream, peer)) => self.start_connection(stream, peer),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) => {
                Log::line(&format!("caravan-proxy: accept failed: {error}"));
                std::thread::sleep(Self::REST);
            }
        }
    }

    fn start_connection(&self, stream: TcpStream, peer: SocketAddr) {
        // A connection waits for its client as every socket of this program does: some systems hand it on without waiting, as the socket was.
        if let Err(error) = stream.set_nonblocking(false) {
            Log::line(&format!("caravan-proxy: a connection from {peer} cannot wait for its client: {error}"));
            return;
        }
        let proxy = Arc::clone(&self.proxy);
        let open = proxy.drain.connection();
        let thread = std::thread::Builder::new().name("connection".into()).stack_size(Self::STACK).spawn(move || {
            let _open = open;
            let closing = stream.try_clone();
            Connection::new(&proxy, stream, peer).serve();
            // Whichever way it went: a refusal does not wait for the body it refuses.
            if let Ok(closing) = closing {
                Closing::of(&closing);
            }
        });
        if let Err(error) = thread {
            Log::line(&format!("caravan-proxy: no thread for a connection: {error}"));
        }
    }

    /// The look-out for a keeper that is gone. The controller's word to leave comes by itself (`Drain::leave_when_told`).
    fn start_watching(&self) {
        let drain = Arc::clone(&self.proxy.drain);
        let watcher = std::thread::Builder::new().name("drain-watch".into()).spawn(move || {
            while !drain.is_on() {
                if let Some(why) = drain.why_leave() {
                    drain.leave(why);
                    break;
                }
                std::thread::sleep(Drain::TURN);
            }
        });
        if let Err(error) = watcher {
            Log::line(&format!("caravan-proxy: no thread to watch for its way out: {error}"));
        }
    }

    /// Lets its hold of the socket go and waits for the requests still here. A socket the controller holds stays open for the next proxy.
    fn wait_for_the_last(self) {
        let Self { proxy, socket } = self;
        drop(socket);
        let began = proxy.clock.monotonic();
        while proxy.drain.open() > 0 && proxy.clock.monotonic() - began < Drain::LONGEST_SECONDS {
            std::thread::sleep(Self::DRAIN_TURN);
        }
        Log::line(&format!("caravan-proxy: this version ends, {} connections open", proxy.drain.open()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ProxyConfig;
    use std::os::fd::IntoRawFd;

    fn config(port: u16, handed: Option<i32>) -> ProxyConfig {
        let folder = std::env::temp_dir().join(format!("caravan-listener-{}-{port}", std::process::id()));
        let mut config = ProxyConfig::from_lookup(|name| match name {
            "CARAVAN_RUST_ENTRY_PORT" => Some(port.to_string()),
            "CARAVAN_DATA_DIR" => Some(folder.to_string_lossy().into_owned()),
            "AGENT_PROXY_HOST" => Some("127.0.0.1".to_string()),
            _ => None,
        })
        .unwrap();
        config.handed = handed;
        config
    }

    #[test]
    fn it_accepts_from_the_socket_it_is_handed_and_leaves_it_open_for_the_next() {
        let held = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = held.local_addr().unwrap();
        let number = held.try_clone().unwrap().into_raw_fd();
        let proxy = Arc::new(Proxy::new(config(address.port(), Some(number))));
        let listener = Listener::open(Arc::clone(&proxy)).unwrap();
        let serving = std::thread::spawn(move || listener.serve());
        let client = TcpStream::connect(address).unwrap();
        let counted = || proxy.drain.open() == 1;
        let began = std::time::Instant::now();
        while !counted() && began.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(counted(), "the connection was taken from the handed socket");
        proxy.drain.leave(Drain::TOLD);
        drop(client);
        assert_eq!(serving.join().unwrap(), ExitCode::SUCCESS, "it left once told, its connection answered");
        assert!(
            TcpStream::connect(address).is_ok(),
            "the socket the controller holds is still open: the next proxy takes from it"
        );
    }

    #[test]
    fn a_handed_socket_on_another_port_than_the_entry_s_is_refused() {
        let held = TcpListener::bind("127.0.0.1:0").unwrap();
        let other = held.local_addr().unwrap().port().wrapping_add(1).max(1024);
        let number = held.try_clone().unwrap().into_raw_fd();
        let refused = Listener::open(Arc::new(Proxy::new(config(other, Some(number))))).err().unwrap();
        assert!(refused.contains("not on the entry's port"), "{refused}");
        assert!(Listener::open(Arc::new(Proxy::new(config(other, Some(9_999))))).err().unwrap().contains("no socket"));
    }
}
