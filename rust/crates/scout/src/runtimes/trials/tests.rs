//! The trial on a real process: a small engine in Python, started by `bash -lc` on a version's folder of the test's own, asked over the
//! loopback, weighed by the test's `ps`. `nvidia-smi` is the test's: one card of its own words, on which every process holds a MiB. The
//! machine's memory is the test's `/proc/meminfo`, and a user systemd that makes scopes is the test's `systemd-run`, where a test says so.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test stops where it found something wrong")]

use super::*;
use crate::cells::table::CellTable;
use crate::commands::{NoAnswer, Ran, SystemCommands};
use crate::models::files::SplitGguf;
use crate::process::{LogPatterns, MemoryScope, ProcessParts};
use crate::runtimes::installs::{EngineInstalls, RunningCell};
use crate::tests::{ScopesHere, StandIn, TestFolder};
use os::clock::SystemClock;
use rules::{CellDoor, TrialDevices, TrialHeldCard, TrialState, TrialVerdict};
use serde_json::json;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Duration;

/// The engine: serves its health and a chat on the port it is given, as `mode` says — `chat` (answers the trial's question), `mute`
/// (answers no words), `garbage` (answers words that answer nothing, as an embedding model run as a chat did, #315), `sick` (its
/// health says 503), `die` (exits 3), `download` (writes 2 MiB into the Hugging Face cache first), `compile` (writes 3 MiB of kernels
/// into vLLM's compile cache first), `oom` (ends on SIGKILL, as the kernel ends a process past its scope's ceiling), `hold` (answers
/// the chat only once a file `release` lies in its folder: a trial that runs as long as a test needs, #362), `contend` (waits for the
/// test process to take its port before trying to bind), `leave` (hands its port to the test process as `contend` does, then exits 3
/// and never tries it, #582), or `refuse` (hands its port as `contend` does, and says its refused bind as llama.cpp does, in its own
/// words and none of the system's, then exits 1, #582).
const ENGINE: &str = r#"
import http.server, json, os, signal, socket, sys, time
port, mode = int(sys.argv[1]), sys.argv[2]
home = os.environ["CARAVAN_ENGINE_HOME"]
print("visible=" + os.environ.get("CUDA_VISIBLE_DEVICES", "unset"), flush=True)
print("models=" + os.environ.get("LLAMA_MODELS_DIR", "unset"), flush=True)
scratch = os.environ.get("CARAVAN_CELL_SCRATCH") or os.path.join(os.environ["HOME"], ".cache", "caravan-made")
os.makedirs(scratch, exist_ok=True)
open(os.path.join(scratch, "pack"), "wb").write(b"x" * (3 << 20))
print("scratch=" + scratch, flush=True)
open(os.path.join(home, "pid"), "w").write(str(os.getpid()))
if mode == "die":
    sys.exit(3)
if mode == "oom":
    os.kill(os.getpid(), signal.SIGKILL)
if mode in ("contend", "leave", "refuse"):
    with socket.create_connection(("127.0.0.1", int(sys.argv[3])), timeout=5) as gate:
        gate.sendall(f"{port}\n".encode())
        assert gate.recv(1) == b"+"
if mode == "leave":
    sys.exit(3)
if mode == "refuse":
    try:
        socket.create_server(("127.0.0.1", port)).close()
    except OSError:
        print(f"couldn't bind HTTP server socket, hostname: 127.0.0.1, port: {port}", flush=True)
        sys.exit(1)
if mode == "download":
    cache = os.path.join(os.environ["HOME"], ".cache", "huggingface")
    os.makedirs(cache, exist_ok=True)
    open(os.path.join(cache, "blob"), "wb").write(b"x" * (2 << 20))
if mode == "compile":
    cache = os.path.join(os.environ["HOME"], ".cache", "vllm", "torch_compile_cache")
    os.makedirs(cache, exist_ok=True)
    open(os.path.join(cache, "graph.so"), "wb").write(b"x" * (3 << 20))
class Answer(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(503 if mode == "sick" else 200)
        self.end_headers()
        self.wfile.write(b"{}")
    def do_POST(self):
        self.rfile.read(int(self.headers.get("Content-Length", 0)))
        while mode == "hold" and not os.path.exists(os.path.join(home, "release")):
            time.sleep(0.05)
        words = {"mute": "", "garbage": "user\u53cb\u53cb user:user:user:"}.get(mode, "The capital of France is Paris.")
        body = json.dumps({"choices": [{"message": {"content": words}}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *said):
        pass
http.server.HTTPServer(("127.0.0.1", port), Answer).serve_forever()
"#;

/// The machine's tools as the test says them: one card, `free` MiB free; `ps` and `nvidia-smi`'s processes know one process, the engine
/// by the pid it wrote in its folder (`pid_file`) once it wrote it — 20 MiB of the machine's memory and a MiB of the card. No tool of
/// the machine is asked but `ps` for nothing: a test machine with no `ps` (the CI's image) weighs the same. While the file `gate` lies
/// there, the reading of the cards waits: a trial that has not chosen its card yet, for as long as a test needs (#362). While the file
/// `apps_mute` lies there, the question of what computes on the cards is not answered at all, though the cards themselves are (#663). Who
/// listens on the machine is what the file `listening` says, in the words of `ss`; without the file no tool says it.
struct OneCard {
    free: i64,
    pid_file: PathBuf,
    gate: PathBuf,
    apps_mute: PathBuf,
    listening: PathBuf,
}

impl OneCard {
    fn engine(&self) -> Option<i64> {
        std::fs::read_to_string(&self.pid_file).ok()?.trim().parse().ok()
    }
}

impl Commands for OneCard {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        let ran = |stdout: String| Ok(Ran { code: Some(0), stdout, stderr: String::new() });
        let engine = self.engine();
        match argv {
            ["ps", "-A", "-o", "pid=,ppid=,rss=,comm="] => {
                ran(engine.map_or_else(String::new, |pid| format!("{pid} 1 20480 python3\n")))
            }
            ["nvidia-smi", query, ..] if query.starts_with("--query-compute-apps") => {
                if self.apps_mute.exists() {
                    return Err(NoAnswer::TimedOut);
                }
                ran(engine.map_or_else(String::new, |pid| format!("GPU-test, {pid}, python3, 1\n")))
            }
            ["nvidia-smi", query, ..] if query.starts_with("--query-gpu=index,name") => {
                while self.gate.exists() {
                    std::thread::sleep(Duration::from_millis(20));
                }
                ran(format!("0, Test Card, 24576, 100, {}, 0, 30, 50, GPU-test\n", self.free))
            }
            ["ss", "-ltnpH"] => std::fs::read_to_string(&self.listening).map_or(Err(NoAnswer::NotFound), ran),
            _ => Err(NoAnswer::NotFound),
        }
    }
}

/// The machine a stand stands in for: the free memory of its card, MiB; its memory as `/proc/meminfo` says it, total and available,
/// MiB; whether a user systemd makes the cells' scopes there.
struct Machine {
    free: i64,
    memory: (u64, u64),
    scopes: bool,
}

/// Stops the trial in the scope probe, after it put its chosen port in the command and before it spawns the engine.
struct ScopeGate {
    entered: SyncSender<()>,
    resume: Mutex<Receiver<()>>,
}

impl Commands for ScopeGate {
    fn run(&self, argv: &[&str], timeout: Duration) -> Result<Ran, NoAnswer> {
        self.entered.send(()).unwrap();
        self.resume.lock().unwrap().recv_timeout(timeout).unwrap();
        ScopesHere.run(argv, timeout)
    }
}

/// The library of the test: a model file read where it lies.
struct Library;

impl TrialModels for Library {
    fn held(&self, raw: &str, hint: Option<&Value>) -> Option<PathBuf> {
        crate::models::ModelFetcher::in_place(raw, hint)
    }

    fn fields(&self) -> Vec<(&'static str, String)> {
        Vec::new()
    }

    fn skipped(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

/// A stand of the test's: its home, a version `sample@1.0` installed whole with the engine in its folder, a model in a library.
struct Stand {
    test: TestFolder,
    trials: EngineTrials,
}

impl Stand {
    /// A stand on a machine of 64 GiB, 60 of them available, where no scope is made.
    fn new(name: &str, free: i64) -> Self {
        Self::on(name, &Machine { free, memory: (65_536, 61_440), scopes: false })
    }

    fn on(name: &str, machine: &Machine) -> Self {
        Self::with_scope(name, machine, Arc::new(ScopesHere))
    }

    fn with_scope(name: &str, machine: &Machine, scope_commands: Arc<dyn Commands>) -> Self {
        let free = machine.free;
        let test = TestFolder::new(name);
        let folder = test.path.join("engines/sample/1.0");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("engine.py"), ENGINE).unwrap();
        std::fs::write(folder.join(EngineShelf::MARK), json!({"state": "installed"}).to_string()).unwrap();
        std::fs::create_dir_all(test.path.join("library/m/a")).unwrap();
        std::fs::write(test.path.join("library/m/a/q.gguf"), b"weights").unwrap();
        let mut path = std::env::var("PATH").unwrap_or_default();
        if machine.scopes {
            let bin = test.path.join("bin");
            ScopesHere::write_into(&bin);
            path = format!("{}:{path}", bin.display());
        }
        let mut environment = BTreeMap::new();
        environment.insert("PATH".to_string(), path);
        environment.insert("HOME".to_string(), test.path.display().to_string());
        let meminfo = test.path.join("meminfo");
        let (total, available) = machine.memory;
        std::fs::write(&meminfo, format!("MemTotal: {} kB\nMemAvailable: {} kB\n", total * 1024, available * 1024)).unwrap();
        let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
        let cells = ProcessParts {
            clock: Arc::clone(&clock),
            scope: Arc::new(MemoryScope::new(scope_commands, machine.scopes)),
            patterns: Arc::new(LogPatterns::new().unwrap()),
            meminfo,
            processes: HostProcesses::new(PathBuf::from("/no/such/proc"), Arc::new(SystemCommands)),
            home: String::new(),
        };
        let table = Arc::new(CellTable::new(cells, Arc::new(SplitGguf::new().unwrap()), Arc::clone(&clock)));
        let config_file = test.path.join("scout-config.json");
        std::fs::write(&config_file, json!({"controllerUrl": ""}).to_string()).unwrap();
        let tools = Arc::new(OneCard {
            free,
            pid_file: folder.join("pid"),
            gate: test.path.join("gate"),
            apps_mute: test.path.join("apps-mute"),
            listening: test.path.join("listening"),
        });
        let trials = EngineTrials::new(TrialParts {
            shelf: Arc::new(EngineShelf::new(test.path.join("engines"))),
            models: Arc::new(Library),
            commands: Arc::clone(&tools) as Arc<dyn Commands>,
            http: Arc::new(HttpClient::new()),
            clock,
            environment,
            config: Arc::new(ScoutConfig::load(&config_file).unwrap()),
            home: test.path.clone(),
            scout_home: test.path.join("state").display().to_string(),
            log: EngineTrials::log_in(&test.path.join("engines")),
            scratch: EngineTrials::scratch_in(&test.path.join("engines")),
            linux: cfg!(target_os = "linux"),
            processes: HostProcesses::new(PathBuf::from("/proc"), tools).of_scout(&test.path.join("state")),
            ram: EngineRam { table },
        });
        Self { test, trials }
    }

    /// The trial's plan, the engine in `mode`, asking `need` MiB of a card.
    fn plan(&self, mode: &str, need: Option<i64>, gpu_only: bool) -> Value {
        let model = self.test.path.join("library/m/a/q.gguf");
        json!({
            "engine": "sample", "version": "1.0", "job": "llm", "model": "m/a/q.gguf", "talkModel": null,
            "start": {
                "shellLine": format!("set -euo pipefail; export PORT={{{{PORT}}}}; export CARAVAN_ENGINE_HOME=\"{{{{ENGINE_HOME}}}}\"; exec python3 \"$CARAVAN_ENGINE_HOME/engine.py\" \"$PORT\" {mode}"),
                "command": format!("python3 engine.py $PORT {mode}"), "env": {}, "healthPath": "/health",
                "files": ["m/a/q.gguf"], "inPlace": {"m/a/q.gguf": {"path": model.display().to_string(), "size": 7}},
            },
            "needMiB": need, "gpuOnly": gpu_only, "healthSeconds": 20, "askSeconds": 20,
        })
    }

    fn tried(&self, plan: Value) -> (TrialVerdict, Value) {
        self.begin(plan);
        self.ended()
    }

    fn begin(&self, plan: Value) {
        let mut body = Map::new();
        body.insert("trial".to_string(), plan);
        self.trials.start(&body).unwrap();
    }

    fn ended(&self) -> (TrialVerdict, Value) {
        for _ in 0..600 {
            let status = self.trials.status();
            if status["done"] == json!(true) {
                return (TrialVerdict::read(&status["verdict"]).unwrap(), status);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("the trial did not end: {}", self.trials.status());
    }

    /// The first status a report carries (`status_slim`) that `wanted` takes, read every 20 ms for 30 s at most.
    fn slim_until(&self, wanted: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..1500 {
            let status = self.trials.status_slim();
            if wanted(&status) {
                return status;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("no status a report carries came as the test waited for: {}", self.trials.status_slim());
    }

    /// The pid the engine wrote, and whether it still runs.
    fn engine_alive(&self) -> Option<bool> {
        let said = std::fs::read_to_string(self.test.path.join("engines/sample/1.0/pid")).ok()?;
        Some(Signals::alive(said.trim().parse().unwrap()))
    }

    /// Runs a trial whose engine hands its port to the test at each of its starts before it goes on (`contend`, `leave`, `refuse`). `take`
    /// is called with the number of the start and the port, which nobody holds then; what it returns is held to the trial's end. The ports
    /// in the order of the starts, the verdict, the status.
    fn handing<T>(&self, mode: &str, take: impl Fn(usize, u16) -> T) -> (Vec<u16>, TrialVerdict, Value) {
        let handover = TcpListener::bind((CellDoor::LISTEN, 0)).unwrap();
        handover.set_nonblocking(true).unwrap();
        self.begin(self.plan(&format!("{mode} {}", handover.local_addr().unwrap().port()), Some(2048), true));
        let (mut ports, mut held) = (Vec::new(), Vec::new());
        while self.trials.status()["done"] != json!(true) {
            let Ok((gate, _)) = handover.accept() else {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            };
            gate.set_nonblocking(false).unwrap();
            gate.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut gate = BufReader::new(gate);
            let mut word = String::new();
            gate.read_line(&mut word).unwrap();
            ports.push(word.trim().parse().unwrap());
            held.push(take(ports.len(), ports[ports.len() - 1]));
            gate.get_mut().write_all(b"+").unwrap();
        }
        let (verdict, status) = self.ended();
        (ports, verdict, status)
    }
}

/// The other process that takes a trial's port before its engine binds it, and listens there. The port is free then for everybody, so the
/// tests beside this one may hold it for a moment: it is waited for, less than the engine waits at its gate.
fn neighbour(port: u16) -> TcpListener {
    for _ in 0..80 {
        if let Ok(taken) = TcpListener::bind((CellDoor::LISTEN, port)) {
            return taken;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the port {port} stayed in use, and the test could not take it");
}

#[test]
fn a_trial_keeps_its_port_while_preparing_the_launch() {
    let (entered, paused) = sync_channel(1);
    let (release, resume) = sync_channel(1);
    let machine = Machine { free: 24_000, memory: (65_536, 61_440), scopes: true };
    let stand = Stand::with_scope("trial-port-held", &machine, Arc::new(ScopeGate { entered, resume: Mutex::new(resume) }));
    let mut plan = stand.plan("chat", Some(2048), true);
    plan["start"]["command"] = json!("engine port {{PORT}}");
    stand.begin(plan);
    paused.recv_timeout(Duration::from_secs(10)).unwrap();
    let status = stand.trials.status();
    let port: u16 = status["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|line| line.as_str()?.strip_prefix("$ engine port "))
        .unwrap()
        .parse()
        .unwrap();
    let collision = TcpListener::bind((CellDoor::LISTEN, port)).err().map(|error| error.kind());
    release.send(()).unwrap();
    let (verdict, status) = stand.ended();
    assert_eq!(collision, Some(ErrorKind::AddrInUse), "the port was free before spawn: {status}");
    assert_eq!(verdict.state, TrialState::Passed, "{status}");
}

/// Issue #654: from the moment before its engine starts until the engine binds it, a trial's port is free, and a neighbour may take it: a
/// test of the same run did in CI, a program of the machine can. That says nothing of the version: its engine starts again on another port
/// and is tried there. An engine says its refused bind in the system's words (`contend`) or in llama.cpp's own (`refuse`).
#[test]
fn a_trial_whose_port_a_neighbour_took_starts_its_engine_again_on_another_port_and_passes() {
    for mode in ["contend", "refuse"] {
        let stand = Stand::new(&format!("trial-port-again-{mode}"), 24_000);
        let (ports, verdict, status) = stand.handing(mode, |start, port| (start == 1).then(|| neighbour(port)));
        assert_eq!((verdict.state, verdict.why.as_str()), (TrialState::Passed, ""), "{mode}: {status}");
        assert_eq!(verdict.answer, "The capital of France is Paris.", "{mode}");
        assert!(ports.len() > 1 && !ports[1..].contains(&ports[0]), "{mode}: another port than the one taken: {ports:?}");
        let said = format!("# port {} is in use by another process: the engine starts again on another port", ports[0]);
        assert!(status["lines"].as_array().unwrap().contains(&json!(said)), "{mode}: said in the trial's lines: {status}");
    }
}

/// A neighbour's server that took the port answers the health before a slow engine tries it. What it says is not the engine's (#654): the
/// trial asked it in the engine's place, failed a good version by its answer and could have passed a bad one. Who listens is known by its
/// pid, and the engine's own is no neighbour's.
#[test]
fn a_neighbour_s_server_on_the_engine_s_port_is_not_asked_in_its_place() {
    let stand = Stand::new("trial-port-served", 24_000);
    let folder = &stand.test.path;
    let (ports, verdict, status) = stand.handing("contend", |start, port| {
        let engine = std::fs::read_to_string(folder.join("engines/sample/1.0/pid")).unwrap();
        let pid = if start == 1 { std::process::id().to_string() } else { engine };
        let line = format!("LISTEN 0 5 {}:{port} 0.0.0.0:* users:((\"python3\",pid={pid},fd=3))\n", CellDoor::LISTEN);
        std::fs::write(folder.join("listening"), line).unwrap();
        if start == 1 {
            let other = StandIn::on(neighbour(port), |head| {
                StandIn::answer(if head.starts_with("GET ") { "200 OK" } else { "404 Not Found" }, b"no")
            });
            // The engine is slow: it waits at its gate until the neighbour was asked its health.
            for _ in 0..80 {
                if !other.asked().is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    });
    assert_eq!((verdict.state, verdict.why.as_str()), (TrialState::Passed, ""), "{status}");
    assert_eq!(verdict.answer, "The capital of France is Paris.");
    let said = format!("# port {} is in use by another process: the engine starts again on another port", ports[0]);
    assert!(status["lines"].as_array().unwrap().contains(&json!(said)), "said in the trial's lines: {status}");
}

#[test]
fn a_trial_names_the_port_another_process_took_before_the_engine_bound_it() {
    let stand = Stand::new("trial-port-taken", 24_000);
    let (ports, verdict, status) = stand.handing("contend", |_, port| neighbour(port));
    assert_eq!(ports.len(), TrialWork::STARTS, "every start lost its port, and the trial ends: {status}");
    assert_eq!(verdict.state, TrialState::Failed, "{status}");
    assert!(status["lines"].to_string().contains("Address already in use"), "{status}");
    assert_eq!(verdict.why, format!("port {} is in use by another process", ports[ports.len() - 1]), "{status}");
}

/// Issue #582: an engine that ended by itself is named by its end, though another process listens on its port once it is gone. It never
/// tried the port: whoever listens there is no reason of its end, and it is not started again. In CI a neighbouring test took such a port,
/// and the trial named the port in place of the engine's exit code.
#[test]
fn an_engine_that_ends_by_itself_is_named_by_its_end_though_another_process_listens_on_its_port() {
    let stand = Stand::new("trial-port-left", 24_000);
    let (ports, verdict, status) = stand.handing("leave", |_, port| neighbour(port));
    assert_eq!(ports.len(), 1, "started once: {status}");
    assert_eq!(
        (verdict.state, verdict.why.as_str()),
        (TrialState::Failed, "the engine ended before it answered its health: exit code 3"),
        "{status}"
    );
}

/// The process that holds a port and listens nowhere, as a connection in TIME_WAIT holds one; it ends with the test. It waits for the port
/// as `neighbour` does.
struct Silent(std::process::Child);

impl Silent {
    fn on(port: u16) -> Self {
        let holds = r#"
import socket, sys, time
held = socket.socket()
for _ in range(60):
    try:
        held.bind((sys.argv[1], int(sys.argv[2])))
        break
    except OSError:
        time.sleep(0.05)
else:
    sys.exit("the port stayed in use")
print("bound", flush=True)
time.sleep(30)
"#;
        let mut holder = std::process::Command::new("python3")
            .args(["-c", holds, CellDoor::LISTEN, &port.to_string()])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut bound = String::new();
        BufReader::new(holder.stdout.take().unwrap()).read_line(&mut bound).unwrap();
        assert_eq!(bound.trim(), "bound", "the port was held before the engine tried it");
        Self(holder)
    }
}

impl Drop for Silent {
    fn drop(&mut self) {
        drop(self.0.kill());
        drop(self.0.wait());
    }
}

/// The engine's words alone are no other process (#475): an engine whose bind was refused says «Address already in use», but where
/// nobody listens on its port once it is gone — a socket holds it and listens nowhere, as a connection in TIME_WAIT holds a port — the
/// trial names its end, not the port. Another port is worth a start there too (#654): the engine never had this one.
#[test]
fn an_engine_that_could_not_bind_where_nobody_listens_is_named_by_its_end() {
    let stand = Stand::new("trial-port-unheard", 24_000);
    let (ports, verdict, status) = stand.handing("contend", |_, port| Silent::on(port));
    assert_eq!(ports.len(), TrialWork::STARTS, "{status}");
    assert!(status["lines"].to_string().contains("Address already in use"), "{status}");
    assert_eq!(
        (verdict.state, verdict.why.as_str()),
        (TrialState::Failed, "the engine ended before it answered its health: exit code 1"),
        "negative: a port nobody listens on is no other process's, whatever the engine said: {status}"
    );
}

/// An engine that says its refused bind in its own words is heard too (#582): llama.cpp says «couldn't bind HTTP server socket» and
/// none of the system's words (b12774, `tools/server/server-http.cpp`). Another process listens on its port once it is gone, and the
/// trial names the port, as it does where the engine said «Address already in use».
#[test]
fn a_trial_names_the_port_an_engine_said_in_llama_cpp_s_words_it_could_not_bind() {
    let stand = Stand::new("trial-port-refused", 24_000);
    let (ports, verdict, status) = stand.handing("refuse", |_, port| neighbour(port));
    let lines = status["lines"].to_string();
    assert!(lines.contains("couldn't bind HTTP server socket"), "{status}");
    assert!(!lines.contains("Address already in use"), "the engine said none of the system's words: {status}");
    assert_eq!(
        (verdict.state, verdict.why),
        (TrialState::Failed, format!("port {} is in use by another process", ports[ports.len() - 1])),
        "{status}"
    );
}

#[test]
fn a_version_that_answers_its_job_passes_weighed_and_is_stopped() {
    let stand = Stand::new("trial-passes", 24_000);
    let (verdict, status) = stand.tried(stand.plan("chat", Some(2048), true));
    assert_eq!((verdict.state, verdict.why.as_str()), (TrialState::Passed, ""), "{status}");
    assert_eq!(verdict.answer, "The capital of France is Paris.");
    assert_eq!(verdict.on, Some(rules::TrialOn::Card { index: 0, name: "Test Card".into() }));
    assert!(verdict.figures.health_seconds.is_some() && verdict.figures.ask_seconds.is_some(), "{:?}", verdict.figures);
    assert_eq!(verdict.figures.vram_mib, Some(vec![(0, 1)]), "the engine's one process, a MiB on its card");
    assert_eq!(verdict.figures.ram_mib, Some(20), "and 20 MiB of the machine's, at the peak");
    assert!(verdict.caches.is_empty(), "{:?}", verdict.caches);
    let lines = status["lines"].as_array().unwrap();
    assert!(lines.contains(&json!("visible=0")), "shown its card alone: {lines:?}");
    let models = format!("models={}", stand.test.path.join("library").display());
    assert!(lines.contains(&json!(models)), "its line finds the model under the folder it lies in: {lines:?}");
    assert_eq!(stand.engine_alive(), Some(false), "the engine is stopped when the trial ends");
    assert_eq!(status["rc"], json!(0));
    let scratch = EngineTrials::scratch_in(&stand.test.path.join("engines"));
    assert!(
        lines.contains(&json!(format!("scratch={}", scratch.display()))),
        "a scratch folder of its own, as a cell's: {lines:?}"
    );
    assert!(!scratch.exists(), "what the engine made there goes with the trial, and no cache counts it as a download");
}

#[test]
fn an_engine_that_downloads_by_itself_fails_and_the_folder_that_grew_is_named() {
    let stand = Stand::new("trial-downloads", 24_000);
    let (verdict, status) = stand.tried(stand.plan("download", Some(2048), true));
    assert_eq!(verdict.state, TrialState::Failed, "{status}");
    assert_eq!(
        verdict.why, "the engine downloaded a model by itself: ~/.cache/huggingface grew by 2.0 MiB: a cache of models",
        "{status}"
    );
    assert_eq!(verdict.caches.iter().map(|cache| cache.download).collect::<Vec<_>>(), [true], "{:?}", verdict.caches);
    assert_eq!(verdict.answer, "The capital of France is Paris.", "it answered: the download alone fails it");
}

/// vLLM, FlashInfer and Triton build their kernels at an engine's first start: that is no download, and the trial says it and passes.
#[test]
fn an_engine_that_builds_its_kernels_passes_and_the_cache_that_grew_is_said() {
    let stand = Stand::new("trial-compiles", 24_000);
    let (verdict, status) = stand.tried(stand.plan("compile", Some(2048), true));
    assert_eq!((verdict.state, verdict.why.as_str()), (TrialState::Passed, ""), "{status}");
    let said: Vec<(String, bool)> = verdict.caches.iter().map(|cache| (cache.words(), cache.download)).collect();
    assert_eq!(said, [("~/.cache/vllm grew by 3.0 MiB: compile cache, allowed".to_string(), false)]);
    let lines = status["lines"].as_array().unwrap();
    assert!(lines.contains(&json!("# ~/.cache/vllm grew by 3.0 MiB: compile cache, allowed")), "said in its lines: {lines:?}");
}

#[test]
fn a_trial_with_no_room_on_any_card_is_refused_in_words_and_runs_nothing() {
    let stand = Stand::new("trial-no-room", 1000);
    let (verdict, _) = stand.tried(stand.plan("chat", Some(2048), true));
    assert_eq!(verdict.state, TrialState::Refused);
    assert_eq!(verdict.why, "no room on any card: card 0 (Test Card) has 1000 MiB free; the trial needs 2048 MiB");
    assert_eq!((verdict.on, stand.engine_alive()), (None, None), "nothing ran: the engine never wrote its pid");
    assert_eq!(verdict.figures, rules::TrialFigures::default(), "nothing weighed is nothing, not 0");
}

#[test]
fn a_trial_whose_plan_holds_back_the_card_of_a_group_switched_on_runs_nothing_there() {
    let stand = Stand::new("trial-held-card", 24_000);
    let mut plan = stand.plan("chat", Some(2048), true);
    plan["heldCards"] = json!([{"card": 0, "group": "g1a2b3c4d"}]);
    let (verdict, _) = stand.tried(plan);
    assert_eq!(verdict.state, TrialState::Refused, "#345: the plan's held card is no room, however free it is");
    assert_eq!(
        verdict.why,
        "the room is only on card 0 (Test Card), which the on-demand group g1a2b3c4d holds while it is on: a trial never takes a card of a group switched on — free another card, or switch the group off; the trial needs 2048 MiB"
    );
    assert_eq!((verdict.on, stand.engine_alive()), (None, None), "nothing ran: the engine never wrote its pid");
}

/// What a cell of the trial's start promises: its weights stay in memory, 4 GiB of them.
fn promised(plan: &mut Value) {
    plan["start"]["ram"] =
        json!({"reserveMiB": 4096, "who": "Sample", "why": "its weights stay in memory", "need": {"weightsMiB": 4096}});
}

/// A trial starts by itself after every install, on machines whose assemblies hold most of their memory: it is weighed as a cell's start
/// is, by what the kernel says is available and by the bound the machine draws beside its residents and promises (issue #203), and
/// refused in the cell's words where either is short — refused, not failed, and with nothing started. With enough, it runs.
#[test]
fn a_machine_with_too_little_memory_refuses_the_trial_in_a_cell_s_words_and_one_with_enough_runs_it() {
    let short = Stand::on("trial-ram-short", &Machine { free: 24_000, memory: (16_384, 3_072), scopes: false });
    let mut plan = short.plan("chat", Some(2048), true);
    promised(&mut plan);
    let (verdict, _) = short.tried(plan.clone());
    assert_eq!(verdict.state, TrialState::Refused);
    assert_eq!(
        verdict.why,
        "the machine's memory has no room for this trial: Sample wants 4.0 GiB of memory (its weights stay in memory) but only 3.0 GiB is available (and 2 GiB stays for the system)"
    );
    assert_eq!((verdict.on, short.engine_alive()), (None, None), "nothing ran: the engine never wrote its pid");
    let bound = Stand::on("trial-ram-bound", &Machine { free: 24_000, memory: (16_384, 7_168), scopes: false });
    let (verdict, _) = bound.tried(plan.clone());
    assert_eq!(verdict.state, TrialState::Refused, "the kernel has 7 GiB, but the need and its room pass the bound");
    assert_eq!(
        verdict.why,
        "the machine's memory has no room for this trial: no room on this machine for a cell that needs 6.0 GiB: what is left of its memory beside residents and promises is 5.0 GiB — this start is refused (issue #203)"
    );
    assert_eq!(bound.engine_alive(), None, "nothing ran");
    let roomy = Stand::new("trial-ram-roomy", 24_000);
    let (verdict, status) = roomy.tried(plan);
    assert_eq!(verdict.state, TrialState::Passed, "{status}");
    let lines = status["lines"].as_array().unwrap();
    let weighed =
        "# memory: the trial needs 6.0 GiB with its room, and the machine has 58.0 GiB beside its residents and promises";
    assert!(lines.contains(&json!(weighed)), "{lines:?}");
}

/// A trial of an engine whose runner promises nothing has no need to weigh. It is held as a cell of no promise is (issue #316): to what the
/// machine has free beside what runs there, less the reserve, where that is less than a cell's plain share; refused where that leaves less
/// than a GiB; and where its engine grows past the ceiling the kernel ends it alone, and the trial says so. A roomy machine gives it the
/// plain share, the smaller of the two there.
#[test]
fn a_trial_of_no_promise_is_held_to_what_the_machine_has_free_and_dies_alone_at_its_ceiling() {
    let short = Stand::on("trial-free-short", &Machine { free: 24_000, memory: (16_384, 2_560), scopes: true });
    let (verdict, _) = short.tried(short.plan("chat", Some(2048), true));
    assert_eq!(
        (verdict.state, verdict.why.as_str()),
        (
            TrialState::Refused,
            "the machine's memory has no room for this trial: an engine that promises no memory has 0.5 GiB free on this machine beside what runs there and the cells still loading, 2.0 GiB kept free, less than the 1.0 GiB such an engine is given at least — this start is refused (issue #316)"
        )
    );
    assert_eq!((verdict.on, short.engine_alive()), (None, None), "nothing ran");
    let tight = Stand::on("trial-free-tight", &Machine { free: 24_000, memory: (65_536, 30_720), scopes: true });
    let (verdict, status) = tight.tried(tight.plan("chat", Some(2048), true));
    assert_eq!(verdict.state, TrialState::Passed, "{status}");
    let asked = std::fs::read_to_string(tight.test.path.join("systemd-run.args")).unwrap();
    let asked: Vec<&str> = asked.lines().collect();
    assert!(
        asked.contains(&"MemoryMax=28672M") && asked.contains(&"MemoryHigh=25804M"),
        "a ceiling of what the machine has free, 30 GiB, less the 2 GiB it keeps free; the soft one a tenth below: {asked:?}"
    );
    assert!(!asked.contains(&"MemoryMax=80%"), "negative: not a share of the whole machine: {asked:?}");
    let said = "# memory: an engine that promises no memory has 28.0 GiB free on this machine beside what runs there and the cells still loading, 2.0 GiB kept free: its scope is held to it, not to a share of the whole machine (issue #316)";
    assert!(status["lines"].as_array().unwrap().contains(&json!(said)), "{status}");
    let (killed, status) = tight.tried(tight.plan("oom", Some(2048), true));
    assert_eq!(
        (killed.state, killed.why.as_str()),
        (TrialState::Failed, "the engine was killed at its memory ceiling of 28.0 GiB"),
        "{status}"
    );
    let roomy = Stand::on("trial-free-roomy", &Machine { free: 24_000, memory: (65_536, 61_440), scopes: true });
    let (verdict, status) = roomy.tried(roomy.plan("chat", Some(2048), true));
    assert_eq!(verdict.state, TrialState::Passed, "{status}");
    let asked = std::fs::read_to_string(roomy.test.path.join("systemd-run.args")).unwrap();
    assert!(asked.lines().any(|word| word == "MemoryMax=80%"), "a cell's plain share, the smaller there: {asked}");
    let said = "# memory: the engine's runner promises nothing, and a cell's plain scope of 51.2 GiB stands under what the machine has free";
    assert!(status["lines"].as_array().unwrap().contains(&json!(said)), "{status}");
    let plain = Stand::new("trial-free-no-scope", 24_000);
    let (killed, _) = plain.tried(plain.plan("oom", Some(2048), true));
    assert_eq!(
        killed.why, "the engine ended before it answered its health: signal SIGKILL",
        "negative: an engine in no scope was not killed at a ceiling it did not have"
    );
}

/// The engine of a trial runs inside the memory scope a cell of its need runs in, where the machine's user systemd makes one: what it
/// takes past its scope ends it, and no neighbour. A machine with no scopes runs it as it runs its cells, and says nothing of a scope.
#[test]
fn a_trial_runs_inside_a_cell_s_memory_scope_where_the_machine_makes_one() {
    let stand = Stand::on("trial-scope", &Machine { free: 24_000, memory: (65_536, 61_440), scopes: true });
    let mut plan = stand.plan("chat", Some(2048), true);
    promised(&mut plan);
    let (verdict, status) = stand.tried(plan);
    assert_eq!(verdict.state, TrialState::Passed, "{status}");
    let asked = std::fs::read_to_string(stand.test.path.join("systemd-run.args")).unwrap();
    let asked: Vec<&str> = asked.lines().collect();
    assert_eq!(asked[..4], ["--user", "--scope", "--quiet", "--collect"], "{asked:?}");
    assert!(asked.contains(&"MemoryMax=80%") && asked.contains(&"MemoryHigh=70%"), "a cell's limits: {asked:?}");
    let end = asked.iter().position(|word| *word == "--").unwrap();
    assert_eq!(asked[end + 1..end + 3], ["bash", "-lc"], "and the trial's line inside the scope: {asked:?}");
    let lines = status["lines"].as_array().unwrap();
    assert!(
        lines.iter().any(|line| line.as_str().unwrap_or("").starts_with("# in a memory scope: systemd-run --user --scope")),
        "{lines:?}"
    );
    let plain = Stand::new("trial-no-scope", 24_000);
    let (_, status) = plain.tried(plain.plan("chat", Some(2048), true));
    let lines = status["lines"].as_array().unwrap();
    assert!(
        !lines.iter().any(|line| line.as_str().unwrap_or("").contains("memory scope")),
        "negative: a machine that makes no scope runs it as its cells: {lines:?}"
    );
}

#[test]
fn an_engine_that_runs_on_the_processor_is_tried_there_when_no_card_has_room() {
    let stand = Stand::new("trial-cpu", 1000);
    let (verdict, status) = stand.tried(stand.plan("chat", Some(2048), false));
    assert_eq!((verdict.state, verdict.on.clone()), (TrialState::Passed, Some(rules::TrialOn::Cpu)), "{status}");
    assert!(status["lines"].as_array().unwrap().contains(&json!("visible=")), "shown no card");
    assert_eq!(verdict.figures.vram_mib, None, "no card was read: not weighed, not 0");
}

/// Issue #414: an engine its package says computes on the processor alone (moonshine, `cpuOnly`) is tried there, shown no card, though
/// the card has all the room: before, the trial took the card with room, and its verdict named a card the engine never computed on.
#[test]
fn an_engine_on_the_processor_alone_is_tried_there_though_a_card_has_room() {
    let stand = Stand::new("trial-cpu-only", 24_000);
    let mut plan = stand.plan("chat", None, false);
    plan["cpuOnly"] = json!(true);
    let (verdict, status) = stand.tried(plan);
    assert_eq!((verdict.state, verdict.on.clone()), (TrialState::Passed, Some(rules::TrialOn::Cpu)), "{status}");
    assert!(status["lines"].as_array().unwrap().contains(&json!("visible=")), "shown no card: {status}");
    assert_eq!(verdict.figures.vram_mib, None, "no card was read: not weighed, not 0");
}

/// A trial in the engine's mode `hold` on `stand`, run to its end as a report sees it: no place while it has not chosen one (the reading
/// of the cards waits on the stand's gate), `on` from its choice to its end — said alike by the status a page follows —, and no place
/// again once it ended, where its verdict says `on`. What the report said at each of the three moments.
fn held_trial(stand: &Stand, gpu_only: bool) -> [Value; 3] {
    let (gate, release) = (stand.test.path.join("gate"), stand.test.path.join("engines/sample/1.0/release"));
    std::fs::write(&gate, b"").unwrap();
    let mut body = Map::new();
    body.insert("trial".to_string(), stand.plan("hold", Some(2048), gpu_only));
    stand.trials.start(&body).unwrap();
    let choosing = stand.slim_until(|status| status["running"] == json!(true));
    std::fs::remove_file(&gate).unwrap();
    let runs = stand.slim_until(|status| !status["on"].is_null());
    assert_eq!(stand.trials.status_since(0)["on"], runs["on"], "one set of names: the status a page follows says it too");
    std::fs::write(&release, b"").unwrap();
    let ended = stand.slim_until(|status| status["done"] == json!(true));
    std::fs::remove_file(&release).unwrap();
    [choosing, runs, ended]
}

/// #715, В of the review of its plan (note 21439): a controller of before and this scout, 2.80.0, which installs nothing. `--back` returns
/// the release that runs before the delivery, 2.2.30, which asks a scout's list, trial and removal as 2.2.25 does: `fleet/engine_trials.rs`,
/// `fleet/engine_installs.rs`, `fleet/reports/` and `rules::TrialPlan` did not change between them. Each request goes to the part its
/// handler hands it to, in the words that controller sends: the list is the report's `installedEngines`; a trial by hand is `{trial}`, the
/// plan as `TrialPlan::json` writes it; a removal is `{engine, version}`, weighed against the trial that runs and the cells. A version a trial
/// or a cell runs on is refused 409 in the scout's words, which the controller says on; a free version is removed.
#[test]
fn a_controller_of_before_lists_tries_and_removes_a_version_here_as_it_did() {
    let stand = Stand::new("trial-controller-of-before", 24_000);
    let installs = EngineInstalls::new(&stand.test.path.join("engines"));
    installs.look();
    let folder = stand.test.path.join("engines/sample/1.0");
    let row = installs.installed()[0].clone();
    assert_eq!(
        (row["engine"].clone(), row["version"].clone(), row["state"].clone(), row["path"].clone()),
        (json!("sample"), json!("1.0"), json!("installed"), json!(folder.display().to_string())),
        "{row}"
    );
    let plan = TrialPlan::read(&stand.plan("hold", Some(2048), true)).unwrap();
    let asked = Coerce::fields(&json!({"trial": plan.json()}));
    assert_eq!(stand.trials.start(&asked).unwrap()["running"], json!(true));
    let trying = stand.trials.running_tag();
    let refused = installs.uninstall("sample", "1.0", &[], trying.as_deref()).unwrap_err();
    assert_eq!((refused.status, refused.message.as_str()), (409, "the trial of sample@1.0 is running: it ends first"));
    std::fs::write(folder.join("release"), b"").unwrap();
    let ended = stand.slim_until(|status| status["done"] == json!(true));
    assert_eq!(ended["verdict"]["state"], json!("passed"), "{ended}");
    let cell = RunningCell {
        id: "c22007".to_string(),
        model: "held.gguf".to_string(),
        command_lines: vec![format!("python3 {}/engine.py 22007 chat", folder.display())],
    };
    let refused = installs.uninstall("sample", "1.0", &[cell], stand.trials.running_tag().as_deref()).unwrap_err();
    assert_eq!(
        (refused.status, refused.message.as_str()),
        (409, "the cell c22007 (held.gguf) runs on sample@1.0: stop it first")
    );
    let removed = installs.uninstall("sample", "1.0", &[], stand.trials.running_tag().as_deref()).unwrap();
    assert_eq!((removed["removed"].clone(), removed["installed"].clone()), (json!(folder.display().to_string()), json!([])));
    assert!(!folder.exists() && stand.test.path.join("engines/sample").is_dir(), "the version's folder goes, and nothing else");
}

/// Issue #362: a report names where the trial that runs is — the card the controller holds an on-demand group off, the group's own
/// cards alone —, not only its verdict once it ended. None before the trial chose, the card or the processor from its choice to its
/// end, none again once it ended; and a trial of before leaves no place behind for the next one, which has not chosen yet.
#[test]
fn a_report_says_where_the_trial_that_runs_is_from_its_choice_to_its_end() {
    let stand = Stand::new("trial-place-said", 24_000);
    let idle = stand.trials.status_slim();
    assert_eq!((idle["running"].clone(), idle["on"].clone()), (json!(false), Value::Null), "no trial runs, no place: {idle}");
    let card = json!({"card": 0, "name": "Test Card"});
    for round in ["the first trial", "the next one"] {
        let [choosing, runs, ended] = held_trial(&stand, true);
        assert_eq!(choosing["on"], Value::Null, "{round}: it runs and has not chosen — no card, none of before: {choosing}");
        assert_eq!((runs["running"].clone(), runs["on"].clone()), (json!(true), card.clone()), "{round}: {runs}");
        assert_eq!(runs["verdict"], Value::Null, "{round}: no verdict while it runs");
        assert_eq!((ended["on"].clone(), ended["verdict"]["on"].clone()), (Value::Null, card.clone()), "{round}: {ended}");
        assert_eq!(ended["verdict"]["state"], json!("passed"), "{round}: {ended}");
    }
    let processor = Stand::new("trial-place-said-cpu", 1000);
    let [_, runs, ended] = held_trial(&processor, false);
    let cpu = json!({"cpu": true});
    assert_eq!((runs["running"].clone(), runs["on"].clone()), (json!(true), cpu.clone()), "no card has room: {runs}");
    assert_eq!((ended["on"].clone(), ended["verdict"]["on"].clone()), (Value::Null, cpu), "{ended}");
}

#[test]
fn an_engine_that_ends_before_its_health_or_never_answers_it_or_answers_no_words_fails() {
    let stand = Stand::new("trial-fails", 24_000);
    let (died, _) = stand.tried(stand.plan("die", Some(10), true));
    assert_eq!(
        (died.state, died.why.as_str()),
        (TrialState::Failed, "the engine ended before it answered its health: exit code 3")
    );
    assert!(died.log.iter().any(|line| line == "visible=0"), "its output is the verdict's log: {:?}", died.log);
    let mut sick = stand.plan("sick", Some(10), true);
    sick["healthSeconds"] = json!(2);
    let (sick, _) = stand.tried(sick);
    assert_eq!(sick.why, "the engine did not answer its health on /health in 2 s");
    assert_eq!(stand.engine_alive(), Some(false), "an engine that never got healthy is stopped too");
    let (mute, _) = stand.tried(stand.plan("mute", Some(10), true));
    assert!(mute.why.starts_with("the chat answered no words"), "{}", mute.why);
    // Issue #315: words are no answer to the trial's question.
    let mut garbage = stand.plan("garbage", Some(10), true);
    garbage["choice"] = json!("c0a1b2c3e runs it to chat; passed over: proton-GGUF");
    let (garbage, _) = stand.tried(garbage);
    assert_eq!(
        (garbage.state, garbage.why.as_str()),
        (
            TrialState::Failed,
            "the chat did not answer the trial's question «What is the capital of France? Answer with one word.»: no «Paris» in its answer «user友友 user:user:user:»"
        )
    );
    let said = "# the model: c0a1b2c3e runs it to chat; passed over: proton-GGUF";
    assert!(garbage.log.iter().any(|line| line == said), "the verdict's log keeps how its model was chosen: {:?}", garbage.log);
}

#[test]
fn a_model_the_machine_would_have_to_copy_and_a_version_not_installed_whole_are_refused() {
    let stand = Stand::new("trial-refused", 24_000);
    let mut away = stand.plan("chat", Some(10), true);
    away["start"]["inPlace"]["m/a/q.gguf"]["path"] = json!("/no/such/library/m/a/q.gguf");
    let (away, _) = stand.tried(away);
    assert_eq!(away.state, TrialState::Refused);
    assert!(away.why.starts_with("m/a/q.gguf is not on this machine where the library has it"), "{}", away.why);
    std::fs::write(stand.test.path.join("engines/sample/1.0").join(EngineShelf::MARK), json!({"state": "failed"}).to_string())
        .unwrap();
    let (broken, _) = stand.tried(stand.plan("chat", Some(10), true));
    assert_eq!(broken.why, "sample@1.0 is not installed whole on this machine: install it first");
}

#[test]
fn a_trial_is_refused_while_another_trial_runs_and_when_its_plan_does_not_read() {
    let stand = Stand::new("trial-busy", 24_000);
    let mut body = Map::new();
    body.insert("trial".to_string(), stand.plan("chat", Some(10), true));
    let mut bad = Map::new();
    bad.insert("trial".to_string(), json!({"engine": "sample"}));
    assert_eq!(stand.trials.start(&bad).unwrap_err().status, 400);
    assert_eq!(stand.trials.start(&Map::new()).unwrap_err().status, 400, "no trial at all");
    stand.trials.start(&body).unwrap();
    let again = stand.trials.start(&body).unwrap_err();
    assert_eq!((again.status, again.message.as_str()), (409, "a trial is already running: sample@1.0"));
    while stand.trials.running_tag().is_some() {
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn the_room_is_a_card_with_the_most_free_that_has_enough_or_nobody_computes_on() {
    let cards = [
        json!({"index": "0", "name": "A", "vendor": "nvidia", "memoryFreeMiB": "3000", "uuid": "GPU-a"}),
        json!({"index": "1", "name": "B", "vendor": "nvidia", "memoryFreeMiB": "9000", "uuid": "GPU-b"}),
        json!({"index": "2", "name": "C", "vendor": "nvidia", "driverStatus": "missing"}),
    ];
    let busy = [json!({"gpuUuid": "GPU-b", "pid": 7, "usedMiB": 100})];
    let card = |place: Result<TrialPlace, String>| match place {
        Ok(TrialPlace::Card(card)) => card.index,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        card(TrialRoom::choose(&cards, &[], Some(2000), TrialDevices::CardOnly, &[])),
        1,
        "the most free of those with room"
    );
    assert_eq!(
        card(TrialRoom::choose(&cards, &busy, Some(2000), TrialDevices::CardOnly, &[])),
        1,
        "a card with room may hold another's process"
    );
    assert_eq!(
        card(TrialRoom::choose(&cards, &busy, None, TrialDevices::CardOnly, &[])),
        0,
        "no need weighed: a card nobody computes on"
    );
    assert_eq!(
        TrialRoom::choose(&cards, &[], Some(9001), TrialDevices::CardOrCpu, &[]),
        Ok(TrialPlace::Cpu),
        "the processor for an engine that takes it"
    );
    assert_eq!(
        TrialRoom::choose(&cards, &[], Some(9001), TrialDevices::CardOnly, &[]),
        Err("no room on any card: card 0 (A) has 3000 MiB free, card 1 (B) has 9000 MiB free; the trial needs 9001 MiB"
            .to_string())
    );
    assert!(
        TrialRoom::choose(&cards[2..], &[], Some(1), TrialDevices::CardOnly, &[])
            .unwrap_err()
            .starts_with("no card this trial can read"),
        "lspci's card"
    );
    // Issue #414: an engine on the processor alone runs there, though card 1 has all the room, and with no card at all.
    assert_eq!(
        TrialRoom::choose(&cards, &[], Some(2000), TrialDevices::CpuOnly, &[]),
        Ok(TrialPlace::Cpu),
        "the processor alone"
    );
    assert_eq!(
        TrialRoom::choose(&cards, &busy, None, TrialDevices::CpuOnly, &[]),
        Ok(TrialPlace::Cpu),
        "no need weighed: the same"
    );
    assert_eq!(TrialRoom::choose(&[], &[], None, TrialDevices::CpuOnly, &[]), Ok(TrialPlace::Cpu), "a machine with no card");
}

/// Issue #663: with nothing weighing its need a trial calls a card free because nobody computes on it, so a `nvidia-smi` that does not
/// answer that question gets no card: the trial is refused in words, its engine never starts, and its verdict names no place — the version
/// is not marked a failed one, and the caravan keeps no card of an on group off for a probe that said nothing. The two silences a trial
/// does not weigh itself by go through as they did: where a figure weighs the need the card is weighed by the memory it read, and an engine
/// on the processor alone (#414) looks at no card at all.
#[test]
fn a_trial_that_weighs_cards_by_processes_is_refused_when_that_question_is_not_answered() {
    let stand = Stand::new("trial-apps-unsaid", 24_000);
    std::fs::write(stand.test.path.join("apps-mute"), b"").unwrap();
    let (unsaid, status) = stand.tried(stand.plan("chat", None, true));
    assert_eq!((unsaid.state, unsaid.on), (TrialState::Refused, None), "the trial chose no card: {status}");
    assert_eq!(
        unsaid.why, "nvidia-smi did not answer what computes on the cards, and the trial weighs its card by that",
        "{status}"
    );
    assert_eq!(stand.engine_alive(), None, "nothing ran on a card nobody was known to compute on");
    // A figure weighing the need reads the card's memory, not its processes: the same silence costs the trial nothing.
    let (weighed, _) = stand.tried(stand.plan("chat", Some(2048), true));
    assert_eq!(
        (weighed.state, weighed.on),
        (TrialState::Passed, Some(rules::TrialOn::Card { index: 0, name: "Test Card".into() })),
        "the card is the one it read"
    );
    // An engine on the processor alone weighs no card, so the silence is not its either: refused here, the trial would lose the processor.
    let mut processor = stand.plan("chat", None, false);
    processor["cpuOnly"] = json!(true);
    let (alone, cpu) = stand.tried(processor);
    assert_eq!((alone.state, alone.on), (TrialState::Passed, Some(rules::TrialOn::Cpu)), "no card looked at: {cpu}");
}

#[test]
fn a_trial_never_takes_a_card_of_an_on_demand_group_switched_on_however_much_room_it_has() {
    let cards = [
        json!({"index": "0", "name": "A", "vendor": "nvidia", "memoryFreeMiB": "3000", "uuid": "GPU-a"}),
        json!({"index": "1", "name": "B", "vendor": "nvidia", "memoryFreeMiB": "9000", "uuid": "GPU-b"}),
    ];
    let held = [TrialHeldCard { card: 1, group: "g1a2b3c4d".to_string() }];
    let card = |place: Result<TrialPlace, String>| match place {
        Ok(TrialPlace::Card(card)) => card.index,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        card(TrialRoom::choose(&cards, &[], Some(2000), TrialDevices::CardOnly, &[])),
        1,
        "no group switched on: the most free, as before"
    );
    assert_eq!(
        card(TrialRoom::choose(&cards, &[], Some(2000), TrialDevices::CardOnly, &held)),
        0,
        "#345: the free card outside the group, though the group's has more free"
    );
    assert_eq!(card(TrialRoom::choose(&cards, &[], None, TrialDevices::CardOnly, &held)), 0, "no need weighed: the same");
    assert_eq!(
        TrialRoom::choose(&cards, &[], Some(5000), TrialDevices::CardOnly, &held),
        Err("the room is only on card 1 (B), which the on-demand group g1a2b3c4d holds while it is on: a trial never takes a card of a group switched on — free another card, or switch the group off; the trial needs 5000 MiB"
            .to_string()),
        "room on the group's card alone: refused, the card and the group named"
    );
    assert_eq!(
        TrialRoom::choose(&cards, &[], Some(9001), TrialDevices::CardOnly, &held),
        Err("no room on any card: card 0 (A) has 3000 MiB free, card 1 (B) is held by the on-demand group g1a2b3c4d; the trial needs 9001 MiB"
            .to_string()),
        "no room anywhere: the held card said as held, not as room"
    );
    assert_eq!(
        TrialRoom::choose(&cards, &[], Some(5000), TrialDevices::CardOrCpu, &held),
        Ok(TrialPlace::Cpu),
        "an engine that takes the processor runs there, not on the group's card"
    );
    assert_eq!(
        TrialRoom::choose(&cards, &[], Some(2000), TrialDevices::CpuOnly, &held),
        Ok(TrialPlace::Cpu),
        "#414: an engine on the processor alone takes no card, the group's or another"
    );
    let other = [TrialHeldCard { card: 7, group: "g1a2b3c4d".to_string() }];
    assert_eq!(
        card(TrialRoom::choose(&cards, &[], Some(2000), TrialDevices::CardOnly, &other)),
        1,
        "a held card this machine does not have holds nothing back"
    );
}

#[test]
fn a_cache_that_grew_by_a_mib_is_named_a_smaller_one_is_not_and_one_not_weighed_is_said() {
    let test = TestFolder::new("trial-caches");
    let cache = test.path.join(".cache");
    std::fs::create_dir_all(cache.join("pip")).unwrap();
    std::fs::create_dir_all(cache.join("fontconfig")).unwrap();
    let own = test.path.join("hub");
    let mut environment = BTreeMap::new();
    environment.insert("HF_HOME".to_string(), own.display().to_string());
    let caches = TrialCaches::new(&test.path, &environment, vec![cache.join("llama-model-cache")]);
    let before = caches.weigh();
    std::fs::write(cache.join("pip/wheel"), vec![0u8; 3 << 20]).unwrap();
    std::fs::write(cache.join("fontconfig/x"), vec![0u8; 4096]).unwrap();
    std::fs::create_dir_all(cache.join("llama-model-cache")).unwrap();
    std::fs::write(cache.join("llama-model-cache/model.gguf"), vec![0u8; 8 << 20]).unwrap();
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("blob"), vec![0u8; 1 << 20]).unwrap();
    let mut after = caches.weigh();
    let grown: Vec<(String, Option<i64>, bool)> =
        caches.grown(&before, &after).into_iter().map(|cache| (cache.folder, cache.grew_bytes, cache.download)).collect();
    assert_eq!(
        grown,
        [("~/.cache/pip".to_string(), Some(3 << 20), false), ("~/hub".to_string(), Some(1 << 20), true)],
        "the caravan's own is skipped; pip's wheels are allowed; the cache of models $HF_HOME names is a download where it lies"
    );
    after.unweighed(&cache.join("pip"));
    let unweighed = caches.grown(&before, &after);
    assert_eq!(
        (unweighed[0].grew_bytes, unweighed[0].download, unweighed[0].words()),
        (None, false, "~/.cache/pip: not weighed: more than 500000 entries".to_string()),
        "a cache not weighed is said so, never as one that did not grow, and fails nothing it cannot tell"
    );
}

/// Only a model the engine downloaded by itself fails a trial: a cache of models that grew, wherever it is — torch's hub inside torch's
/// cache too — or model weights that came to any other cache. A compiler's kernels, small files of a weights' name, another tool's cache:
/// said and allowed.
#[test]
fn only_a_model_that_came_fails_a_trial_and_a_compiler_s_cache_is_allowed() {
    let test = TestFolder::new("trial-caches-kinds");
    let cache = test.path.join(".cache");
    for folder in ["vllm", "torch/kernels", "torch/hub", "huggingface", "flashinfer", "other"] {
        std::fs::create_dir_all(cache.join(folder)).unwrap();
    }
    let caches = TrialCaches::new(&test.path, &BTreeMap::new(), Vec::new());
    let before = caches.weigh();
    let write = |place: &str, mib: usize| std::fs::write(cache.join(place), vec![0u8; mib << 20]).unwrap();
    write("vllm/graph.so", 3);
    write("vllm/small.bin", 2);
    write("torch/kernels/k.cubin", 2);
    write("torch/hub/x.pth", 2);
    write("huggingface/blob", 2);
    write("flashinfer/sampling.so", 30);
    write("other/model.safetensors", 5);
    let said: Vec<(String, bool)> =
        caches.grown(&before, &caches.weigh()).iter().map(|cache| (cache.words(), cache.download)).collect();
    assert_eq!(
        said,
        [
            ("~/.cache/flashinfer grew by 30.0 MiB: compile cache, allowed".to_string(), false),
            ("~/.cache/huggingface grew by 2.0 MiB: a cache of models".to_string(), true),
            ("~/.cache/other grew by 5.0 MiB: model weights: model.safetensors (5.0 MiB)".to_string(), true),
            ("~/.cache/torch grew by 2.0 MiB: compile cache, allowed".to_string(), false),
            ("~/.cache/torch/hub grew by 2.0 MiB: a cache of models".to_string(), true),
            ("~/.cache/vllm grew by 5.0 MiB: compile cache, allowed".to_string(), false),
        ],
        "a file of a weights' name under 4 MiB is no model"
    );
    write("vllm/model.safetensors", 6);
    let after = caches.weigh();
    let vllm = caches.grown(&before, &after).into_iter().find(|cache| cache.folder == "~/.cache/vllm").unwrap();
    assert_eq!(
        (vllm.download, vllm.said.as_str()),
        (true, "model weights: model.safetensors (6.0 MiB)"),
        "negative: weights that come to a compiler's cache are a download all the same"
    );
}

/// What a trial of a scout before this one left running — its engine carries the trial's mark and this scout's — is ended when this one
/// starts; a process of another scout's, or of no mark, is left alone. `/proc` tells the marks: a Linux machine's.
#[cfg(target_os = "linux")]
#[test]
fn a_trial_a_scout_before_left_running_is_ended_and_nothing_else_is() {
    let stand = Stand::new("trial-sweep", 24_000);
    let spawn = |home: &Path| {
        std::process::Command::new("sleep")
            .arg("60")
            .env(TrialEngine::MARK, "sample@1.0")
            .env(HostProcesses::HOME_ENV, home)
            .spawn()
            .unwrap()
    };
    let mut left = spawn(&stand.test.path.join("state"));
    let mut other = spawn(&stand.test.path.join("another-scout"));
    stand.trials.sweep();
    let ended = (0..50).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        left.try_wait().unwrap().is_some()
    });
    assert!(ended, "the engine a trial left is ended");
    assert!(other.try_wait().unwrap().is_none(), "negative: another scout's is not this one's to end");
    drop(other.kill());
    drop(other.wait());
}
