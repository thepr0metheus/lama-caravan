//! A new release of the controller, started in this process's own place (the owner's choice, 2026-11-08).
//!
//! The container's restart started each release before. On the NAS Docker took 6.5 s of a delivery's 7 s to do it, and the entry and the
//! board refused every connection meanwhile: the clients behind DSM got 502 at every delivery, several a day. Now the controller starts the
//! program the container starts by `exec`, in its own process, so the container goes on, and so does the proxy that answers. The entry's
//! socket and the board's are handed to the new program open: what comes while it starts waits in their queues, and nothing is refused.
//!
//! What the program before hands over is one variable, `HandOver::VARIABLE`: the two sockets by number, and the proxies that run. The new
//! program starts its own proxy on the entry's socket and tells those to leave; they finish what they answer.
//!
//! And how long its way out took, where its journal of the assemblies' runs took its last word (issue #737). Nobody listens to the machines from the
//! one program to the other, and the new one believes that word only where it knows that the time was short (`store/run_journal/memory.rs`
//! `Known::BELIEVED`). A length, and not two moments: the time of day may be put back meanwhile. What the system takes to load the program is in it for
//! neither of the two: some thousandths of a second, of a file just read.

use crate::app::App;
use crate::leaving::Leaving;
use crate::paths::Environment;
use crate::proxies::service::Services;
use os::{Detached, Handed, Signals};
use plumbing::Log;
use serde_json::{Value, json};
use std::net::{SocketAddr, TcpListener};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What a program of the controller hands the next across `exec`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HandOver {
    /// The entry's socket: its number, and the port it listens on.
    entry: Option<(RawFd, u16)>,
    /// The board's socket, by number.
    board: Option<RawFd>,
    /// The proxies the program before ran: they answer until this program's proxy runs, and are told to leave then.
    proxies: Vec<u32>,
    /// How long the way out of the program before took; none where it does not vouch for what its journal of runs says, or says no such thing: the
    /// releases of before do not.
    way_out: Option<Duration>,
}

impl HandOver {
    /// The word a program is handed over by. A program that does not carry it cannot read it (`ProgramReads`).
    pub const VARIABLE: &'static str = "CARAVAN_HAND_OVER";
    /// The length of the way out in it, in milliseconds.
    const WAY_OUT: &'static str = "wayOutMs";

    /// What the program before handed this one; nothing when the container started it. A value that cannot be read is said, and nothing is
    /// taken from it.
    pub fn of(env: &Environment) -> Self {
        let Some(said) = env.get(Self::VARIABLE).filter(|said| !said.is_empty()) else {
            return Self::default();
        };
        let read = serde_json::from_str::<Value>(said).ok().filter(Value::is_object);
        let Some(value) = read else {
            Log::line(&format!("{} cannot be read, nothing of it is taken: {said}", Self::VARIABLE));
            return Self::default();
        };
        let number = |value: Option<&Value>| value.and_then(Value::as_i64).and_then(|number| RawFd::try_from(number).ok());
        let entry = value
            .get("entry")
            .and_then(|entry| Some((number(entry.get("fd"))?, u16::try_from(entry.get("port").and_then(Value::as_u64)?).ok()?)));
        let proxies = value.get("proxies").and_then(Value::as_array).into_iter().flatten();
        Self {
            entry,
            board: number(value.get("board")),
            proxies: proxies.filter_map(|pid| pid.as_u64().and_then(|pid| u32::try_from(pid).ok())).collect(),
            way_out: value.get(Self::WAY_OUT).and_then(Value::as_u64).map(Duration::from_millis),
        }
    }

    /// What is handed: the entry's socket and its port, the board's socket, the proxies that run, how long the way out took (`Leaving::took`).
    pub fn of_parts(
        entry: Option<(&TcpListener, u16)>,
        board: Option<&TcpListener>,
        proxies: Vec<u32>,
        way_out: Option<Duration>,
    ) -> Self {
        let entry = entry.map(|(socket, port)| (socket.as_raw_fd(), port));
        Self { entry, board: board.map(AsRawFd::as_raw_fd), proxies, way_out }
    }

    /// The variable's value.
    pub fn said(&self) -> String {
        let entry = self.entry.map(|(fd, port)| json!({"fd": fd, "port": port}));
        let way_out = self.way_out.and_then(|took| u64::try_from(took.as_millis()).ok());
        json!({"entry": entry, "board": self.board, "proxies": self.proxies, Self::WAY_OUT: way_out}).to_string()
    }

    /// How long the way out of the program before took, where it says so.
    pub fn way_out(&self) -> Option<Duration> {
        self.way_out
    }

    /// The board's socket, when one was handed and listens on `address`. One that listens elsewhere is closed: the board's address is
    /// the container's, and another one is a mistake nobody should answer on.
    pub fn take_board(&mut self, address: &str) -> Option<TcpListener> {
        let socket = Self::taken(self.board.take()?)?;
        let wanted = address.parse::<SocketAddr>().ok();
        if socket.local_addr().ok() == wanted {
            return Some(socket);
        }
        Log::line(&format!(
            "the board's socket handed over listens on {:?}, not on {address}: it is closed",
            socket.local_addr().ok()
        ));
        None
    }

    /// The entry's socket, when one was handed, and the port it listens on. Taken at once, so that no child gets it by mistake; whether
    /// the entry is still on that port is the watchdog's to see (proxies/service.rs).
    pub fn take_entry(&mut self) -> Option<(TcpListener, u16)> {
        let (number, port) = self.entry.take()?;
        Some((Self::taken(number)?, port))
    }

    /// The proxies the program before ran.
    pub fn take_proxies(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.proxies)
    }

    fn taken(number: RawFd) -> Option<TcpListener> {
        Handed::listener(number)
            .map_err(|error| Log::line(&format!("the socket handed under {number} is not taken: {error}")))
            .ok()
    }
}

/// What a program can read, told from its file: the name of a variable it reads is in it, as every text of a program is. A program built
/// before the name was given does not carry it.
pub struct ProgramReads;

impl ProgramReads {
    /// Whether `program`'s file carries `word`. A file that cannot be read carries nothing.
    pub fn word(program: &Path, word: &str) -> bool {
        std::fs::read(program).is_ok_and(|bytes| bytes.windows(word.len()).any(|window| window == word.as_bytes()))
    }
}

/// The restart in place: the program the container starts, started in this process's place, and handed what is open.
pub struct InPlace;

impl InPlace {
    /// How the children the container's restart used to end are waited for once ended: a turn, and how many, two seconds in all.
    const REAP_TURN: Duration = Duration::from_millis(20);
    const REAP_TURNS: u32 = 100;

    /// The program the container starts, by the path this one was started by: through the release's link, which names the new release
    /// once it moved. `None` for a name with no folder in it, which the system looked up and which names no link.
    pub fn program() -> Option<PathBuf> {
        std::env::args_os()
            .next()
            .map(PathBuf::from)
            .filter(|path| path.parent().is_some_and(|folder| !folder.as_os_str().is_empty()))
    }

    /// Whether `program` takes what this one hands over. A controller of before this way of restarting cannot read it: the sockets would
    /// stay open in it for nobody, and the entry with them.
    pub fn takes(program: &Path) -> bool {
        ProgramReads::word(program, HandOver::VARIABLE)
    }

    /// Starts `program` in this process's place, handed the entry's socket, the board's, the proxies that run and how long `way_out` took. Returns
    /// only when it could not, with why: then nothing was handed, and the container's restart is the way left.
    pub fn restart(app: &App, program: &Path, board: Option<&TcpListener>, way_out: &Leaving<'_>) -> std::io::Error {
        Services::of(app).held_for_hand_over(|entry, proxies| {
            LeftChildren::end_all_but(&proxies);
            let handed = HandOver::of_parts(entry, board, proxies, way_out.took());
            for socket in entry.map(|(socket, _)| socket).into_iter().chain(board) {
                if let Err(error) = Handed::across_exec(socket) {
                    return error;
                }
            }
            Log::line(&format!("handed to {}: {}", program.display(), handed.said()));
            std::process::Command::new(program).args(std::env::args_os().skip(1)).env(HandOver::VARIABLE, handed.said()).exec()
        })
    }
}

/// The children of this process that the container's restart used to end with it: every one but the proxies, which outlive the restart
/// now. Ended and reaped before the new program starts: one left would run on unknown to it, and end as its zombie.
struct LeftChildren;

impl LeftChildren {
    /// Ends every child of this process but `kept`, and waits for them a while; says what it ended.
    fn end_all_but(kept: &[u32]) {
        let Some(children) = Self::of(std::process::id()) else {
            Log::line("this system does not list a process's children: those that run go on beside the new program");
            return;
        };
        let ended: Vec<u32> = children.into_iter().filter(|pid| !kept.contains(pid)).collect();
        for pid in &ended {
            drop(Signals::kill(i64::from(*pid)));
        }
        let mut left = ended.clone();
        for _ in 0..InPlace::REAP_TURNS {
            left.retain(|pid| !Detached::exited(i64::from(*pid)));
            if left.is_empty() {
                break;
            }
            std::thread::sleep(InPlace::REAP_TURN);
        }
        if !ended.is_empty() {
            Log::line(&format!(
                "ended with the release, as the container's restart ended them: {ended:?}; not gone yet: {left:?}"
            ));
        }
    }

    /// The children of `parent`, as the system's process table says them; `None` where there is no such table to read.
    fn of(parent: u32) -> Option<Vec<u32>> {
        let folders = std::fs::read_dir("/proc").ok()?;
        let children = folders.flatten().filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse::<u32>().ok()?;
            let stat = std::fs::read_to_string(entry.path().join("stat")).ok()?;
            (Self::parent_in(&stat)? == parent).then_some(pid)
        });
        Some(children.collect())
    }

    /// The parent in a line of `/proc/<pid>/stat`: the second field after the name, which is in brackets and may hold spaces and brackets.
    fn parent_in(stat: &str) -> Option<u32> {
        let after = stat.get(stat.rfind(')')? + 1..)?;
        after.split_whitespace().nth(1)?.parse().ok()
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::os::fd::IntoRawFd;

    fn env(said: &str) -> Environment {
        Environment::of(BTreeMap::from([(HandOver::VARIABLE.to_string(), said.to_string())]), PathBuf::from("/"))
    }

    #[test]
    fn what_is_handed_reads_back_as_it_was_said() {
        let took = Duration::from_micros(1_940_700);
        let handed = HandOver { entry: Some((7, 23999)), board: Some(6), proxies: vec![101, 102], way_out: Some(took) };
        let read = HandOver::of(&env(&handed.said()));
        assert_eq!(read, HandOver { way_out: Some(Duration::from_millis(1_940)), ..handed }, "the way out to the millisecond");
        let none = HandOver::default();
        assert_eq!(HandOver::of(&env(&none.said())), none);
        assert_eq!(HandOver::of(&Environment::of(BTreeMap::new(), PathBuf::from("/"))), none, "the container started it");
        assert_eq!(HandOver::of(&env("{nonsense")), none, "a value that cannot be read hands nothing");
    }

    /// Issue #737: the last word of the journal of runs is believed by this number alone.
    #[test]
    fn a_way_out_nobody_can_read_as_a_length_is_none() {
        let of = |said: &str| HandOver::of(&env(said)).way_out();
        assert_eq!(of(r#"{"proxies": [], "wayOutMs": 0}"#), Some(Duration::ZERO));
        assert_eq!(of(r#"{"proxies": []}"#), None, "a release that says no such thing");
        for said in ["null", "-1", "1e300", "2.5", "true", "\"900\"", "[900]"] {
            assert_eq!(of(&format!(r#"{{"wayOutMs": {said}}}"#)), None, "{said}");
        }
        let handed = HandOver { way_out: Some(Duration::MAX), ..HandOver::default() };
        assert_eq!(of(&handed.said()), None, "one that does not fit is not said");
    }

    #[test]
    fn a_handed_socket_is_taken_where_it_listens_and_closed_elsewhere() {
        let entry = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = entry.local_addr().unwrap().port();
        let board = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = board.local_addr().unwrap().to_string();
        let mut handed = HandOver {
            entry: Some((entry.try_clone().unwrap().into_raw_fd(), port)),
            board: Some(board.try_clone().unwrap().into_raw_fd()),
            proxies: vec![5],
            way_out: None,
        };
        assert_eq!(handed.take_board(&address).unwrap().local_addr().unwrap().to_string(), address);
        let (taken, taken_port) = handed.take_entry().unwrap();
        assert_eq!((taken.local_addr().unwrap().port(), taken_port), (port, port));
        assert_eq!((handed.take_board(&address).is_none(), handed.take_entry().is_none()), (true, true), "each is taken once");
        assert_eq!(handed.take_proxies(), vec![5]);
        let mut nothing = HandOver { entry: Some((9_999, port)), ..HandOver::default() };
        assert!(nothing.take_entry().is_none(), "a number that holds no socket hands nothing");
        let mut elsewhere = HandOver { board: Some(board.try_clone().unwrap().into_raw_fd()), ..HandOver::default() };
        assert!(elsewhere.take_board("127.0.0.1:1").is_none(), "the board's address is another");
    }

    #[test]
    fn a_program_reads_the_words_its_file_carries() {
        let folder = crate::tests::TestFolder::new("program-reads");
        let new = folder.path.join("caravan-admin");
        std::fs::write(&new, format!("\x7fELF...{}...", HandOver::VARIABLE)).unwrap();
        let old = folder.path.join("caravan-admin-before");
        std::fs::write(&old, "\x7fELF... CARAVAN_ROOT ...").unwrap();
        assert!(InPlace::takes(&new));
        assert!(!InPlace::takes(&old), "a controller of before cannot read what is handed");
        assert!(!InPlace::takes(&folder.path.join("nowhere")), "a file that is not there carries nothing");
        assert!(ProgramReads::word(&std::env::current_exe().unwrap(), HandOver::VARIABLE), "this program carries its own word");
    }

    #[test]
    fn a_child_is_known_by_its_parent_in_the_process_table() {
        assert_eq!(LeftChildren::parent_in("42 (caravan-admin) S 1 42 42 0 -1"), Some(1));
        assert_eq!(LeftChildren::parent_in("43 (a (strange) name) R 42 43 43 0"), Some(42));
        assert_eq!(LeftChildren::parent_in("44 (dd) Z"), None);
        assert_eq!(LeftChildren::parent_in(""), None);
    }

    #[test]
    fn the_children_listed_are_this_process_s_own() {
        let mut child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let listed = LeftChildren::of(std::process::id());
        if let Some(children) = listed {
            assert!(children.contains(&child.id()), "{children:?} without {}", child.id());
        }
        child.kill().unwrap();
        child.wait().unwrap();
    }
}
