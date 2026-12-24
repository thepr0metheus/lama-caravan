//! The port a cell's run is given while the system still keeps the connections of the server before it (issue #757): at a start, and at the watchdog's
//! attempt after a fall. On the machine of the starts' tests (`TurnRig`), first with the kernel's table made up, then with real servers and the
//! table of the system the tests run on. Linux is the one that refuses such a port; a Mac gives it to a server of either kind.

#![allow(clippy::panic, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::starts::turn::tests::{CELL, TurnRig};
use crate::tests::StandIn;
use std::io::Read;
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::Duration;

/// A server of the test's own. It takes its port the way its second word says, greets whoever comes and keeps the line open: its end cuts a
/// connection amid an answer.
const SERVER: &str = r#"
import socket, sys
server = socket.socket()
if sys.argv[2] != "plain":
    server.setsockopt(socket.SOL_SOCKET, getattr(socket, sys.argv[2]), 1)
server.bind(("127.0.0.1", int(sys.argv[1])))
server.listen(8)
kept = []
while True:
    line, _ = server.accept()
    line.sendall(b"here")
    kept.append(line)
"#;

/// The machine, whose controller says the request it said last for every cell that fell.
struct Ports {
    rig: TurnRig,
    said: Arc<Mutex<Value>>,
}

impl Ports {
    fn new(name: &str) -> Self {
        let said = Arc::new(Mutex::new(Value::Null));
        let saved = Arc::clone(&said);
        let rig = TurnRig::with_controller(&format!("port-{name}"), move |head| {
            if head.contains("/api/fleet/cell-start?") {
                let request = saved.lock().unwrap().clone();
                return StandIn::answer("200 OK", json!({"ok": true, "request": request}).to_string().as_bytes());
            }
            TurnRig::model(head)
        });
        std::fs::create_dir_all(rig.path("proc")).unwrap();
        Self { rig, said }
    }

    /// The kernel's table is made up: 22107 is `565B`, and the ports after it follow.
    fn keeps(&self, rows: &[&str]) {
        let net = self.rig.path("proc").join("net");
        std::fs::create_dir_all(&net).unwrap();
        let said: Vec<String> = rows.iter().map(|row| format!("   0: {row} 00000000:00000000 00:00000000\n")).collect();
        std::fs::write(net.join("tcp"), said.concat()).unwrap();
    }

    /// The servers are real, and so is the kernel's table; a system that keeps none has none here. Nothing in this rig lists who listens, so each test
    /// has a range of its own (`server`).
    fn real(name: &str) -> Self {
        let made = Self::new(name);
        std::os::unix::fs::symlink("/proc/net", made.rig.path("proc").join("net")).unwrap();
        std::fs::write(made.rig.path("server.py"), SERVER).unwrap();
        made
    }

    /// The request of the real server `id`, which takes its port this `way`, one of a hundred from `base`: every run of the test leaves a few of them
    /// to the system for a minute.
    fn server(&self, id: &str, way: &str, base: i64) -> Value {
        let mut asked = Self::ranged(self.rig.command(), base, base + 99);
        Coerce::put(&mut asked, "cellId", json!(id));
        Coerce::put(&mut asked, "shellLine", json!(format!("exec python3 '{}' {{{{PORT}}}} {way}", self.rig.file("server.py"))));
        asked
    }

    fn ranged(mut asked: Value, base: i64, upper: i64) -> Value {
        Coerce::put(&mut asked, "ports", json!({"base": base, "upper": upper}));
        asked
    }

    /// Starts what is asked; the controller has it saved.
    fn start(&self, asked: Value) -> Value {
        let said = self.rig.start(&asked).unwrap();
        assert_eq!(said["ok"], true, "{said}");
        *self.said.lock().unwrap() = asked;
        said
    }

    /// The line of a client the server `id` greeted, within ten seconds of its start.
    fn greeted(&self, id: &str) -> TcpStream {
        let cell = self.rig.cells().table.at(id);
        for _ in 0..1000 {
            let port = cell.port().and_then(|port| u16::try_from(port).ok());
            if let Some(mut line) = port.and_then(|port| TcpStream::connect(("127.0.0.1", port)).ok())
                && line.read_exact(&mut [0; 4]).is_ok()
            {
                return line;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{id} greets nobody on {:?}: {}", cell.port(), self.rig.cells().log(Some(id), Some("20"), ""));
    }

    /// The run of the cell is killed, `heard` on its port or not, and its watchdog counts the fall.
    fn killed(&self, watchdog: &Watchdog, heard: bool) {
        let cell = self.rig.cells().table.at(CELL);
        if heard {
            Watchdog::watch(&cell, Some(&BTreeSet::from([cell.port().unwrap()])));
        }
        Signals::kill(cell.process.running_pid().unwrap()).unwrap();
        Self::falls(watchdog, &cell, 1);
    }

    /// The watchdog looks until it has counted so many falls.
    fn falls(watchdog: &Watchdog, cell: &Cell, count: i64) {
        let note = || cell.facts().crash.as_ref().and_then(CrashNote::public);
        for _ in 0..500 {
            watchdog.tick();
            if note().is_some_and(|note| note["count"] == count) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no fall {count}: {:?}", note());
    }

    /// Ten seconds later the watchdog makes the start it owes.
    fn attempt(&self, watchdog: &Watchdog) {
        self.rig.clock.pass(10);
        watchdog.tick();
        assert_eq!(self.rig.settled()["phase"], "running");
    }
}

/// A start goes past the port, and says the one it was given wherever its request left a place for it. The far end of somebody's connection is
/// no port of this machine's: the clients of a model carry its number there.
#[test]
fn a_start_is_leased_no_port_the_system_keeps_connections_on() {
    for own in [true, false] {
        let ports = Ports::new(&format!("kept-{own}"));
        ports.keeps(&["0100007F:565B 0100007F:C350 06", "0100007F:C351 0100007F:565C 01"]);
        let given = ports.rig.file("given");
        let mut asked = Ports::ranged(if own { ports.rig.command() } else { ports.rig.llama() }, 22107, 22109);
        if own {
            Coerce::put(&mut asked, "shellLine", json!(format!("echo {{{{PORT}}}} > '{given}'; exec sleep 30")));
        }
        assert_eq!(ports.start(asked)["port"], 22108, "own {own}");
        assert_eq!(ports.rig.settled()["phase"], "running", "own {own}");
        assert_eq!(ports.rig.cells().table.at(CELL).port(), Some(22108), "own {own}");
        if own {
            ports.rig.comes("given");
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!(std::fs::read_to_string(given).unwrap().trim(), "22108", "its line says it");
        }
    }
}

/// A range that has no other port free starts all the same: many a server may take the port, and refused, a machine of few ports would start
/// nothing for a minute after each stop.
#[test]
fn a_range_of_that_port_alone_starts_on_it() {
    let ports = Ports::new("alone");
    ports.keeps(&["0100007F:565B 0100007F:C350 06"]);
    assert_eq!(ports.start(Ports::ranged(ports.rig.command(), 22107, 22107))["port"], 22107);
    assert_eq!(ports.rig.settled()["phase"], "running");
}

/// A run nobody heard on its port fell, and the system keeps connections there: they are another program's that went, and on that port the run
/// falls again. The attempt is made on the next one. A run that was heard has its own there, and its engine takes the port back: it is
/// repeated as it ran.
#[test]
fn an_attempt_after_a_fall_on_another_programs_port_is_made_on_the_next() {
    for (heard, port) in [(false, 22108), (true, 22107)] {
        let ports = Ports::new(&format!("attempt-{heard}"));
        let watchdog = watchdog_of(&ports.rig.rig);
        assert_eq!(ports.start(Ports::ranged(ports.rig.command(), 22107, 22109))["port"], 22107);
        ports.rig.settled();
        assert_eq!(ports.rig.runs(1), 1);
        ports.killed(&watchdog, heard);
        ports.keeps(&["0100007F:565B 0100007F:C350 06"]);
        ports.attempt(&watchdog);
        assert_eq!(ports.rig.cells().table.at(CELL).port(), Some(port), "heard {heard}");
        assert_eq!(ports.rig.runs(2), 2, "heard {heard}: one attempt");
    }
}

/// Servers that take a port each its own way follow one another with no pause, and the same one follows itself: every one comes up at its first
/// start, whether the clients of the one before it have gone or still hold their lines.
#[test]
fn servers_of_two_ways_follow_one_another_and_each_comes_up_at_once() {
    let ports = Ports::real("two-ways");
    let (addr, port) = ("SO_REUSEADDR", "SO_REUSEPORT");
    let mut lines = Vec::new();
    for (at, way) in [addr, port, port, addr, addr, port, addr, port].into_iter().enumerate() {
        let id = if way == addr { "c22120" } else { "c22121" };
        ports.start(ports.server(id, way, 22120));
        let line = ports.greeted(id);
        assert_eq!(ports.rig.cells().stop(Some(id))["ok"], true, "the server {at}");
        if at % 2 == 0 {
            lines.push(line);
        }
    }
}

/// A server that fell amid an answer comes back by itself. One that takes a port the way it did has it again; one that asks for no such port, on
/// a system that says its connections, falls on it once more and comes up on the next.
#[test]
fn a_server_that_fell_amid_an_answer_comes_back() {
    let says = std::path::Path::new("/proc/net/tcp").exists();
    for (way, again) in [("SO_REUSEADDR", true), ("SO_REUSEPORT", true), ("plain", false)] {
        if !(again || says) {
            continue;
        }
        let ports = Ports::real(way);
        let watchdog = watchdog_of(&ports.rig.rig);
        ports.start(ports.server(CELL, way, 22220));
        let cell = ports.rig.cells().table.at(CELL);
        let line = ports.greeted(CELL);
        let first = cell.port();
        ports.killed(&watchdog, true);
        ports.attempt(&watchdog);
        if !again {
            Ports::falls(&watchdog, &cell, 2);
            ports.attempt(&watchdog);
        }
        ports.greeted(CELL);
        assert_eq!(cell.port() == first, again, "{way}: {first:?}, then {:?}", cell.port());
        drop(line);
    }
}
