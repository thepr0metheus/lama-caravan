//! The engine of a trial while it runs: what the trial reads of it on its turns — its output, the memory it holds — and why it ended
//! where it did not serve: at the ceiling of its memory scope, or for want of its port.

use super::TrialParts;
use super::engine::{TrialEngine, TrialLog};
use super::gauge::TrialGauge;
use super::work::TrialWork;
use crate::machine::Machine;
use crate::process::HostProcesses;
use crate::runtimes::job::JobOutput;
use os::Signals;
use std::net::{SocketAddr, TcpStream};

/// The engine while it is tried: its process, the gauge of its memory, its output's reader, its address, its memory's ceiling, and what
/// is known of its port: whether it said that its bind was refused, and whether another process serves there.
pub(super) struct Running {
    pub(super) engine: TrialEngine,
    pub(super) gauge: TrialGauge,
    pub(super) tail: TrialLog,
    pub(super) address: SocketAddr,
    /// The hard ceiling of the memory scope the engine runs in, MiB; none where it runs in no scope of a figure.
    pub(super) ceiling_mib: Option<f64>,
    /// Whether a line of its output said that its bind was refused, in the words of `BIND_REFUSED`.
    pub(super) said_bind_refused: bool,
    /// Whether the server that answered on its port was another process's (`another_serves`).
    pub(super) served_by_another: bool,
}

impl Running {
    /// The words that say a bind was refused: the system's for EADDRINUSE, glibc's and macOS's alike, which Python's error says, and
    /// llama.cpp's own, which says none of the system's («couldn't bind HTTP server socket, hostname: …, port: …», b12774,
    /// `tools/server/server-http.cpp`). A server that words it otherwise is named by its end, its last lines saying why. The board,
    /// reading a cell's log, hears «failed to bind» too (`static/js/topology-nodes.js`) and names no engine that says it; the trial does
    /// not hear it.
    const BIND_REFUSED: [&'static str; 2] = ["address already in use", "couldn't bind"];

    /// Why the engine ended, where its scope's ceiling ended it: SIGKILL the trial did not send, inside a ceiling — the kernel killed it
    /// there, alone, and no neighbour (#223). None where it runs, ended otherwise, or ran under no ceiling.
    pub(super) fn killed_at_ceiling(&mut self) -> Option<String> {
        let ceiling = self.ceiling_mib?;
        (self.engine.ended()? == -i64::from(Signals::KILL))
            .then(|| format!("the engine was killed at its memory ceiling of {:.1} GiB", ceiling / 1024.0))
    }

    /// Whether the server that answers on its port is another process's, which took the port before the engine tried it: a slow engine
    /// tries it tens of seconds after its start (#654). It is known by its pid, which stands outside the engine's tree. Where the machine
    /// does not say who listens, the answer is taken for the engine's.
    pub(super) fn another_serves(&mut self, parts: &TrialParts) -> bool {
        let listener = parts.processes.listener(i64::from(self.address.port()));
        self.served_by_another = listener != 0
            && Machine::processes_of(parts.commands.as_ref())
                .is_some_and(|table| !HostProcesses::tree(self.engine.pid, &table).contains(&listener));
        self.served_by_another
    }

    /// Why the engine did not start, where it could not take its port (#475): it said that its bind was refused, and once its group is
    /// gone another process listens on the port. A listener alone is no reason (#582): an engine that ended by itself either never bound
    /// the port or let it go as it ended, so whoever listens there did not end it — in CI, a neighbouring test took such a port. The
    /// words alone are none either: a bind refused for a connection in TIME_WAIT says them, and nobody listens there. None where either
    /// is missing.
    pub(super) fn port_taken(&mut self) -> Option<String> {
        let taken = self.no_port() && TcpStream::connect_timeout(&self.address, TrialWork::HEALTH_ASK).is_ok();
        taken.then(|| format!("port {} is in use by another process", self.address.port()))
    }

    /// Whether it had no port to serve on: another process serves there, or it said that its bind was refused and its group is gone.
    pub(super) fn no_port(&mut self) -> bool {
        self.served_by_another || (self.said_bind_refused && self.engine.gone())
    }

    /// Its new lines into the job's, each heard for the words of a refused bind; with `last`, what is left after its last line too.
    pub(super) fn pour(&mut self, last: bool, out: &JobOutput<'_>) {
        for line in self.tail.lines(last) {
            let heard = line.to_lowercase();
            self.said_bind_refused |= Self::BIND_REFUSED.iter().any(|words| heard.contains(words));
            out.say(&line);
        }
    }

    /// One turn's look: its new lines into the job's, its memory read.
    pub(super) fn look(&mut self, parts: &TrialParts, out: &JobOutput<'_>) {
        self.pour(false, out);
        self.gauge.read(parts.commands.as_ref(), self.engine.pid);
    }
}

/// Why a start of the engine gave no answer.
pub(super) struct Unanswered {
    pub(super) why: String,
    /// Whether it had no port to serve on: another start, on another port, may go well.
    pub(super) no_port: bool,
}

impl From<String> for Unanswered {
    fn from(why: String) -> Self {
        Self { why, no_port: false }
    }
}
