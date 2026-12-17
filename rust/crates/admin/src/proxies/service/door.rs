//! The entry's socket in the controller's hands, and the proxies on their way out.
//!
//! The controller holds the entry's socket open for as long as the entry is open, and starts each proxy with it (rules::EntrySocket). A
//! proxy that replaces another accepts from the same socket, so the entry is never closed between the two; a proxy that dies is started
//! again on it, and what came meanwhile waited in its queue. The controller's own restart onto a new release hands it to the next program
//! (crate::hand_over).

use crate::hand_over::ProgramReads;
use os::{Detached, Signals};
use plumbing::Log;
use rules::EntrySocket;
use std::net::TcpListener;
use std::path::Path;
use std::process::Child;

/// The entry's socket, open on the entry's port.
pub(super) struct ProxyDoor {
    socket: TcpListener,
    port: u16,
}

impl ProxyDoor {
    /// The socket the program before handed over (crate::hand_over), on the port it listens on.
    pub(super) const fn handed(socket: TcpListener, port: u16) -> Self {
        Self { socket, port }
    }

    /// The entry's socket on `port`, opened now on `host`. Says why when it cannot: the port is someone else's.
    pub(super) fn open(host: &str, port: u16) -> Option<Self> {
        match TcpListener::bind((host, port)) {
            Ok(socket) => Some(Self { socket, port }),
            Err(error) => {
                Log::line(&format!(
                    "caravan-proxy: the controller cannot hold the entry's socket {host}:{port} ({error}): the proxy binds it itself"
                ));
                None
            }
        }
    }

    /// Whether the program at `program` takes the entry's socket from its controller. One built before cannot: it binds the port itself,
    /// so nobody else may hold it then.
    pub(super) fn taken_by(program: &Path) -> bool {
        ProgramReads::word(program, EntrySocket::VARIABLE)
    }

    pub(super) fn socket(&self) -> &TcpListener {
        &self.socket
    }

    pub(super) const fn port(&self) -> u16 {
        self.port
    }
}

/// A proxy on its way out: it finishes what it answers. Started by this program, or by the one before it, which handed it over.
pub(super) enum Leaving {
    /// One this program started.
    Started(Child),
    /// One the program before started: still this process's child, by id alone.
    HandedOver(u32),
}

impl Leaving {
    /// Tells a proxy to leave: it takes no new connection and finishes what it answers.
    pub(super) fn told(pid: u32) {
        if let Err(error) = Signals::terminate(i64::from(pid)) {
            Log::line(&format!("caravan-proxy: the proxy {pid} could not be told to leave: {error}"));
        }
    }

    /// Whether it still runs; one that ended is reaped here.
    pub(super) fn runs(&mut self) -> bool {
        match self {
            Self::Started(child) => matches!(child.try_wait(), Ok(None)),
            Self::HandedOver(pid) => {
                let pid = i64::from(*pid);
                !Detached::exited(pid) && Signals::alive(pid)
            }
        }
    }

    /// Its process's id.
    pub(super) fn pid(&self) -> u32 {
        match self {
            Self::Started(child) => child.id(),
            Self::HandedOver(pid) => *pid,
        }
    }
}
