//! The services around the controller: systemd's units natively, and the proxy, its child: delivered as a program file, with no rebuild of the image.

use super::entry_settings::PortDoor;
use super::stats::ProxyStats;
use crate::app::App;
use crate::common::entry::EntryDoor;
use crate::hand_over::{HandOver, ProgramReads};
use os::{Detached, Handed, LocalTime};
use plumbing::{Log, NoAnswer, Ran};
use rules::{AppError, Coerce, EntrySocket};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::OpenOptions;
use std::net::TcpListener;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

mod door;
use door::{Leaving, ProxyDoor};

mod ports;
pub use ports::ListeningPorts;

mod units;

/// What `subprocess.run` left, as `procs.run` says it.
pub struct ToolAnswer;

impl ToolAnswer {
    /// `{ok, code, stdout, stderr}`; a tool that did not run is code -1.
    pub fn of(tool: &str, ran: Result<Ran, NoAnswer>) -> Value {
        match ran {
            Ok(ran) => json!({"ok": ran.ok(), "code": ran.code, "stdout": ran.stdout, "stderr": ran.stderr}),
            Err(no) => json!({"ok": false, "code": -1, "stdout": "", "stderr": no.words(tool)}),
        }
    }
}

/// One child the controller keeps alive.
struct KeptChild {
    child: Option<Child>,
    stamp: Option<(i64, u64)>,
    /// Cache the feature check while a rollback waits for existing requests.
    rollback: Option<(i64, u64)>,
    port: Option<String>,
    /// The entry's socket, while the proxy that serves takes one from its controller: at first the one the program before handed over.
    door: Option<ProxyDoor>,
    leaving: Vec<Leaving>,
    /// The proxies the program before ran: told to leave once this program's own proxy runs.
    handed: Vec<u32>,
    started_at: f64,
    respawns: i64,
    watching: bool,
    missing: bool,
}

impl KeptChild {
    fn new(mut handed: HandOver) -> Self {
        Self {
            child: None,
            stamp: None,
            rollback: None,
            port: None,
            door: handed.take_entry().map(|(socket, port)| ProxyDoor::handed(socket, port)),
            leaving: Vec::new(),
            handed: handed.take_proxies(),
            started_at: 0.0,
            respawns: -1,
            watching: false,
            missing: false,
        }
    }

    fn alive(&mut self) -> bool {
        self.child.as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    /// The same children go to a replacement proxy and across a controller exec.
    fn predecessors(&self, serving: bool) -> Vec<u32> {
        self.child
            .iter()
            .filter(|_| serving)
            .map(Child::id)
            .chain(self.leaving.iter().map(Leaving::pid))
            .chain(self.handed.iter().copied())
            .collect()
    }

    fn status(&mut self) -> Value {
        let alive = self.alive();
        // absent-ok: a process that is not alive has no id to show.
        let pid = self.child.as_ref().filter(|_| alive).map_or(0, Child::id);
        json!({"active": alive, "activeState": if alive { "active" } else { "failed" }, "subState": if alive { "running" } else { "dead" }, "pid": pid, "sinceEpoch": if alive { self.started_at.trunc() as i64 } else { 0 }, "respawns": self.respawns.max(0)})
    }
}

/// The children.
pub struct ServiceChildren {
    proxy: Mutex<KeptChild>,
    started_at: f64,
}

impl ServiceChildren {
    /// None yet; `now` is when this controller started, `handed` what the program before it handed over.
    pub fn new(now: f64, handed: HandOver) -> Self {
        Self { proxy: Mutex::new(KeptChild::new(handed)), started_at: now }
    }

    /// When this controller started, by its own clock.
    pub fn since(&self) -> f64 {
        self.started_at
    }
}

/// The view.
pub struct Services<'app> {
    app: &'app App,
}

impl<'app> Services<'app> {
    const PROXY_WATCH: Duration = Duration::from_millis(500);
    const PROXY_PORT_VARIABLE: &'static str = "CARAVAN_RUST_ENTRY_PORT";
    /// Who keeps the proxy: it runs in a session of its own, and only this word makes it end with this process.
    const PROXY_KEEPER_VARIABLE: &'static str = "CARAVAN_PROXY_KEEPER";

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn log_file(&self, name: &str) -> PathBuf {
        let dir = &self.app.paths.agent_proxy_log_dir;
        dir.parent().unwrap_or(dir).join(name)
    }

    /// `systemctl --user …`.
    pub fn systemctl(&self, args: &[&str], timeout: Duration) -> Value {
        let mut argv = vec!["systemctl", "--user"];
        argv.extend_from_slice(args);
        ToolAnswer::of("systemctl", self.app.commands.run(&argv, timeout))
    }

    fn spawn_with(
        &self,
        program: &str,
        env: &[(&str, &str)],
        door: Option<&TcpListener>,
        log_name: &str,
    ) -> std::io::Result<Child> {
        let mut command = Command::new(program);
        for (name, value) in env {
            command.env(name, value);
        }
        if let Some(socket) = door {
            Handed::to_child(&mut command, socket, EntrySocket::NUMBER);
            command.env(EntrySocket::VARIABLE, EntrySocket::NUMBER.to_string());
        }
        self.spawned(&mut command, log_name)
    }

    fn spawned(&self, command: &mut Command, log_name: &str) -> std::io::Result<Child> {
        let log = self.log_file(log_name);
        if let Some(parent) = log.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let out = OpenOptions::new().create(true).append(true).open(&log)?;
        let err = out.try_clone()?;
        // What the program before handed this one is this one's: a child of it has nothing to take.
        command.env_remove(HandOver::VARIABLE);
        command.stdin(Stdio::null()).stdout(out).stderr(err).current_dir(&self.app.paths.project_root);
        Detached::in_own_session(command);
        command.spawn()
    }

    /// The port the proxy is to listen on: the entry's, for as long as it is open. Of a clients' file that has not read once nothing is known. The entry
    /// is not closed for that: a client refused a connection hears nothing, and the proxy says which file does not read. It opens where it was — on the
    /// port of the proxy that runs, of the socket handed over, of the state written last — and where a new one opens when none of them says (issue #769).
    fn proxy_port(&self, held: &KeptChild) -> Option<String> {
        if self.app.proxies.look().unknown().is_some() {
            let handed = held.door.as_ref().map(|door| door.port().to_string());
            let before = || PortDoor::last_port(self.app).unwrap_or(EntryDoor::DEFAULT_PORT).to_string();
            return held.port.clone().or(handed).or_else(|| Some(before()));
        }
        let payload = super::config::ProxiesConfig::of(self.app).read_payload();
        let port = Coerce::whole(payload.get("entry").and_then(|entry| entry.get("port")));
        (port != 0).then(|| port.to_string())
    }

    fn proxy_program(&self) -> PathBuf {
        self.app.paths.project_root.join("bin/caravan-proxy")
    }

    fn proxy_stamp(&self) -> Option<(i64, u64)> {
        let meta = std::fs::metadata(self.proxy_program()).ok()?;
        Some((meta.mtime() * 1_000_000_000 + meta.mtime_nsec(), meta.size()))
    }

    /// One look of the proxy's watchdog: it is respawned when it died, and replaced when its file changed; the old one is told to leave
    /// and finishes what it is doing. Both take from the entry's socket the controller holds: the entry is never closed between them.
    fn proxy_tick(&self) {
        let mut held = self.app.services.proxy.lock().unwrap_or_else(PoisonError::into_inner);
        held.leaving.retain_mut(Leaving::runs);
        let Some(stamp) = self.startable(&mut held) else {
            return;
        };
        let port = self.proxy_port(&held);
        if held.port != port
            && let Some(mut old) = held.child.take()
        {
            // The entry moved or closed: the port the old one holds is to be free now, not when its last request ends.
            drop(old.kill());
            drop(old.wait());
        }
        let Some(listen_on) = port.clone() else {
            held.port = None;
            held.door = None;
            Self::let_go_of_handed(&mut held);
            return;
        };
        let dead = !held.alive();
        if !dead && Some(stamp) == held.stamp {
            return;
        }
        if !dead && self.wait_for_rollback(&mut held, stamp) {
            return;
        }
        let drains = json!(held.predecessors(!dead)).to_string();
        self.open_door(&mut held, &listen_on);
        let keeper = std::process::id().to_string();
        match self.spawn_with(
            &self.proxy_program().to_string_lossy(),
            &[
                (Self::PROXY_PORT_VARIABLE, listen_on.as_str()),
                (Self::PROXY_KEEPER_VARIABLE, keeper.as_str()),
                (EntrySocket::DRAINS, &drains),
            ],
            held.door.as_ref().map(ProxyDoor::socket),
            "rust-proxy.log",
        ) {
            Ok(child) => {
                if let Some(old) = held.child.replace(child).filter(|_| !dead) {
                    Leaving::told(old.id());
                    held.leaving.push(Leaving::Started(old));
                }
                for pid in std::mem::take(&mut held.handed) {
                    Leaving::told(pid);
                    held.leaving.push(Leaving::HandedOver(pid));
                }
                held.stamp = Some(stamp);
                held.port = port;
                held.started_at = self.app.now();
                held.respawns += 1;
            }
            Err(error) => Log::line(&format!("caravan-proxy: did not start: {error}")),
        }
    }

    /// An old binary would discard the live requests of all its predecessors. Both the watchdog
    /// and the controller restart can replace the proxy first, so they must use the same gate.
    pub fn rollback_waits(&self) -> bool {
        let mut held = self.app.services.proxy.lock().unwrap_or_else(PoisonError::into_inner);
        held.alive() && self.proxy_stamp().is_some_and(|stamp| self.wait_for_rollback(&mut held, stamp))
    }

    fn wait_for_rollback(&self, held: &mut KeptChild, stamp: (i64, u64)) -> bool {
        if held.stamp == Some(stamp) && held.rollback != Some(stamp) {
            return false;
        }
        if held.rollback != Some(stamp) {
            if ProgramReads::word(&self.proxy_program(), EntrySocket::DRAINS) {
                return false;
            }
            held.rollback = Some(stamp);
            Log::line("caravan-proxy: rollback to a proxy without drain reports waits for active requests");
        }
        let state = ProxyStats::of(self.app).sample();
        !held.leaving.is_empty() || ProxyStats::has_active(&state)
    }

    /// The stamp of the proxy's file, when it can start. The proxy refuses to start with no data folder, and a file that is not there
    /// starts nothing: said once, and not tried twice a second.
    fn startable(&self, held: &mut KeptChild) -> Option<(i64, u64)> {
        let stamp = self.proxy_stamp().filter(|_| self.app.paths.data_dir.is_some());
        if stamp.is_none() && !held.missing {
            let why = if self.app.paths.data_dir.is_some() {
                format!("{} is not there", self.proxy_program().display())
            } else {
                "it takes CARAVAN_DATA_DIR, and none is set".to_string()
            };
            Log::line(&format!("caravan-proxy: {why}"));
        }
        held.missing = stamp.is_none();
        stamp
    }

    /// The entry's socket for the proxy about to start: the one held, when it listens on the entry's port, or one opened now. One on
    /// another port is let go first: the entry moved. A proxy of before binds the port itself, so the controller holds none for it.
    fn open_door(&self, held: &mut KeptChild, listen_on: &str) {
        let port = listen_on.parse::<u16>().ok().filter(|_| ProxyDoor::taken_by(&self.proxy_program()));
        let Some(port) = port else {
            held.door = None;
            return;
        };
        if held.door.as_ref().is_some_and(|door| door.port() == port) {
            return;
        }
        held.door = None;
        held.door = ProxyDoor::open(&EntrySocket::host(self.app.env.get(EntrySocket::HOST_VARIABLE)), port);
    }

    /// The proxies the program before handed over, when this one starts none: the entry closed meanwhile, and they hold its old port.
    fn let_go_of_handed(held: &mut KeptChild) {
        for pid in std::mem::take(&mut held.handed) {
            drop(os::Signals::kill(i64::from(pid)));
            held.leaving.push(Leaving::HandedOver(pid));
        }
    }

    /// Calls `then` with the entry's socket and its port and with the proxies that run, while no proxy starts or ends: `then` starts the
    /// next program in this process's place (crate::hand_over), and a proxy started meanwhile would run on unknown to it. On success
    /// `then` does not return, and nothing is let go.
    pub fn held_for_hand_over<T>(&self, then: impl FnOnce(Option<(&TcpListener, u16)>, Vec<u32>) -> T) -> T {
        let mut held = self.app.services.proxy.lock().unwrap_or_else(PoisonError::into_inner);
        held.leaving.retain_mut(Leaving::runs);
        let serving = held.alive();
        let proxies = held.predecessors(serving);
        then(held.door.as_ref().map(|door| (door.socket(), door.port())), proxies)
    }

    /// Starts the proxy and its watchdog.
    pub fn start_proxy(&self) {
        self.proxy_tick();
        let mut held = self.app.services.proxy.lock().unwrap_or_else(PoisonError::into_inner);
        if !held.watching {
            held.watching = true;
            if let Some(app) = self.app.shared() {
                plumbing::Ticking::in_background("proxy-watchdog", Self::PROXY_WATCH, move || Services::of(&app).proxy_tick());
            }
        }
    }

    /// Whether a proxy that was replaced is still answering what it holds.
    pub fn proxy_finishing(&self) -> bool {
        let mut held = self.app.services.proxy.lock().unwrap_or_else(PoisonError::into_inner);
        held.leaving.retain_mut(Leaving::runs);
        !held.leaving.is_empty()
    }

    /// The System modal's word on the proxy child.
    pub fn proxy_status(&self) -> Value {
        let mut held = self.app.services.proxy.lock().unwrap_or_else(PoisonError::into_inner);
        let mut status = held.status();
        if let Value::Object(fields) = &mut status {
            fields.insert("programMissing".to_string(), json!(held.missing));
            fields.insert("leaving".to_string(), json!(held.leaving.len()));
        }
        status
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{TestApp, TestFolder, put_down};

    #[test]
    fn the_kernels_table_says_who_listens() {
        let root = std::env::temp_dir().join(format!("listening-{}", std::process::id()));
        std::fs::create_dir_all(root.join("net")).unwrap();
        std::fs::write(root.join("net/tcp"), "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 00000000:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 111 1 0\n   1: 0100007F:0050 0100007F:0051 01 00000000:00000000 00:00000000 00000000  1000        0 222 1 0\n").unwrap();
        let ports = ListeningPorts::of(&root);
        assert!(ports.known);
        assert!(ports.busy(8080));
        assert!(!ports.busy(80));
        assert_eq!(ports.ports(), [8080]);
        assert_eq!(ports.owner(80), (0, String::new()));
        assert_eq!(ports.owner(8080), (0, "?".to_string()));
        std::fs::remove_dir_all(&root).unwrap();
        assert!(!ListeningPorts::of(&root).known);
    }

    #[test]
    fn a_tool_that_did_not_run_says_why() {
        let said = ToolAnswer::of("systemctl", Err(NoAnswer::NotFound));
        assert_eq!(
            said,
            json!({"ok": false, "code": -1, "stdout": "", "stderr": "[Errno 2] No such file or directory: 'systemctl'"})
        );
    }

    /// The entry's port as the clients' file, the state the proxy wrote and the proxy itself say it.
    #[test]
    fn the_entry_opens_where_it_was_while_the_clients_file_does_not_read() {
        let folder = TestFolder::new("entry-port");
        let app = TestApp::over(&folder.path, &[]);
        let clients = &app.paths.agent_proxy_config_file;
        let none = KeptChild::new(HandOver::default());
        let port = |app: &App, held: &KeptChild| Services::of(app).proxy_port(held);
        let said = |port: &str| Some(port.to_string());
        put_down(clients, &json!({"routes": [], "entry": {"port": 23_456}}));
        assert_eq!(port(&app, &none), said("23456"));
        std::fs::write(clients, "{").unwrap();
        assert_eq!(port(&app, &none), said("23456"), "broken on the run: what the file said last");
        let again = TestApp::over(&folder.path, &[]);
        assert_eq!(port(&again, &none), said("23999"), "a start, and nothing says where it was: where a new entry opens");
        for (state, opens) in [(json!({"listenPort": 23_456, "time": 1}), "23456"), (json!({"listenPort": 0}), "23999")] {
            put_down(&again.paths.agent_proxy_state_file, &state);
            assert_eq!(port(&again, &none), said(opens), "{state}: what the proxy wrote last, however long ago");
        }
        put_down(&again.paths.agent_proxy_state_file, &json!({"listenPort": 23_456}));
        let mut held = KeptChild::new(HandOver::default());
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let handed = socket.local_addr().unwrap().port();
        held.door = Some(ProxyDoor::handed(socket, handed));
        assert_eq!(
            port(&again, &held),
            said(&handed.to_string()),
            "the socket the program before handed over comes before the state"
        );
        held.port = said("23111");
        assert_eq!(port(&again, &held), said("23111"), "and the proxy that runs before both: it is not moved");
        put_down(clients, &json!({"routes": [], "entry": {}}));
        assert_eq!(port(&again, &held), None, "negative: the file reads again, and the operator closed the entry");
    }
}
