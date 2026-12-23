//! What this crate's tests stand on: a folder of a test's own, a clock in the test's hand, disks that have what the test says, a machine with no tools, and an
//! HTTP server that answers what the test says. Nothing here reaches the network or the machine's real state.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use crate::commands::{Commands, NoAnswer, Ran};
use crate::models::{Space, SpaceUnder};
use os::clock::Clock;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A folder of a test's own, gone when the test ends, whichever way it ends.
pub struct TestFolder {
    /// Where it is.
    pub path: PathBuf,
}

impl TestFolder {
    /// The folder of the test named `name`: two tests of one name are one folder.
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("caravan-scout-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&path));
        std::fs::create_dir_all(&path).unwrap();
        Self { path: std::fs::canonicalize(&path).unwrap() }
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.path));
    }
}

/// A clock in the test's hand: it stands where it was put.
#[derive(Debug, Default)]
pub struct HandClock {
    millis: AtomicU64,
}

impl HandClock {
    /// Standing at `seconds`.
    pub fn at(seconds: u64) -> Arc<Self> {
        let clock = Self::default();
        clock.millis.store(seconds * 1000, Ordering::SeqCst);
        Arc::new(clock)
    }

    /// Goes on by `seconds`.
    pub fn pass(&self, seconds: u64) {
        self.millis.fetch_add(seconds * 1000, Ordering::SeqCst);
    }
}

impl Clock for HandClock {
    fn epoch(&self) -> f64 {
        self.millis.load(Ordering::SeqCst) as f64 / 1000.0
    }

    fn monotonic(&self) -> f64 {
        self.epoch()
    }

    fn thread_cpu(&self) -> Option<f64> {
        None
    }
}

/// A clock at whose next look something happens on the machine: between two questions, the second of which looks at the clock first.
#[derive(Default)]
pub struct AtNextLook(Mutex<Option<Box<dyn FnOnce() + Send>>>);

impl AtNextLook {
    /// What happens at its next look, once.
    pub fn set(&self, happens: impl FnOnce() + Send + 'static) {
        *self.0.lock().unwrap() = Some(Box::new(happens));
    }
}

impl Clock for AtNextLook {
    fn epoch(&self) -> f64 {
        let happens = self.0.lock().unwrap().take();
        if let Some(happens) = happens {
            happens();
        }
        1_000.0
    }

    fn monotonic(&self) -> f64 {
        self.epoch()
    }

    fn thread_cpu(&self) -> Option<f64> {
        None
    }
}

/// The disks in the test's hand: the disk under a folder the test spoke of is what the test said, and any other is roomy in
/// both its size and its free space — enough for any copy or move a test asks for and for any budget it can name — so that no
/// test is refused for the disk it runs on; 28 of them went red with under 2 GB free in their temporary folder (2026-11-07).
/// The bound over a budget (#164) is read from these figures too, which is why a test says a disk's size and not only its
/// free space: a rule about a limit cannot live in the number of the disk the test happens to run on.
#[derive(Default)]
pub struct HandDisks {
    blocks: Mutex<BTreeMap<PathBuf, u64>>,
    said: Mutex<BTreeMap<PathBuf, Option<Space>>>,
}

impl HandDisks {
    /// What a disk nobody spoke of is: big enough for any figure a test names.
    const ROOMY: u64 = 1 << 50;

    /// From now on the disk under `folder` is `space`; `None`: it does not say.
    pub fn has(&self, folder: &Path, space: Option<Space>) {
        self.said.lock().unwrap().insert(folder.to_path_buf(), space);
    }

    /// The same disk, roomy, with `free` bytes free for its user — for a test that asks what happens when a disk fills up.
    pub fn has_free(&self, folder: &Path, free: u64) {
        self.has(folder, Some(Space::of(Self::ROOMY, free)));
    }
}

impl HandDisks {
    pub fn allocation(&self, path: &Path, bytes: u64) {
        self.blocks.lock().unwrap().insert(path.to_path_buf(), bytes);
    }
}

impl SpaceUnder for HandDisks {
    fn allocation_bytes(&self, path: &Path, meta: &std::fs::Metadata) -> u64 {
        self.blocks.lock().unwrap().get(path).copied().unwrap_or(meta.len())
    }

    fn under(&self, folder: &Path) -> Option<Space> {
        let said = self.said.lock().unwrap();
        // The word on the deepest folder that holds this one.
        let word = said.iter().filter(|(root, _)| folder.starts_with(root)).max_by_key(|(root, _)| root.components().count());
        word.map_or_else(|| Some(Space::of(Self::ROOMY, Self::ROOMY)), |(_, space)| space.clone())
    }
}

/// A machine with no tools: whatever a program under test would run is not there, so nothing of the machine is asked — no `ss`, no `lsof`, no `nvidia-smi`.
pub struct NoTools;

impl Commands for NoTools {
    fn run(&self, _argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        Err(NoAnswer::NotFound)
    }
}

/// A user systemd that makes scopes, as the cells' probe asks it: it reads a limit inside one.
pub struct ScopesHere;

impl Commands for ScopesHere {
    fn run(&self, argv: &[&str], _timeout: std::time::Duration) -> Result<crate::commands::Ran, crate::commands::NoAnswer> {
        match argv.first() {
            Some(&"systemd-run") => {
                Ok(crate::commands::Ran { code: Some(0), stdout: "4294967296\n".to_string(), stderr: String::new() })
            }
            _ => Err(crate::commands::NoAnswer::NotFound),
        }
    }
}

impl ScopesHere {
    /// The `systemd-run` of a test whose machine makes scopes: it keeps what it was asked in `$HOME/systemd-run.args`, then runs the
    /// command after `--`, as the real one does once its scope is made. Written into `bin`, which the test puts first on its `PATH`.
    pub const SYSTEMD_RUN: &'static str = "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$HOME/systemd-run.args\"\nwhile [ \"$#\" -gt 0 ] && [ \"$1\" != \"--\" ]; do shift; done\nshift\nexec \"$@\"\n";

    /// Writes that `systemd-run` into `bin`, ready to run.
    pub fn write_into(bin: &std::path::Path) {
        std::fs::create_dir_all(bin).unwrap();
        std::fs::write(bin.join("systemd-run"), Self::SYSTEMD_RUN).unwrap();
        let mut permissions = std::fs::metadata(bin.join("systemd-run")).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
        std::fs::set_permissions(bin.join("systemd-run"), permissions).unwrap();
    }
}

/// An HTTP server that answers what the test says: one request on a connection, the answer's bytes as they are, and then it closes. So an answer can be cut
/// anywhere. It stands in for the controller.
pub struct StandIn {
    address: String,
    heads: Arc<Mutex<Vec<String>>>,
}

impl StandIn {
    /// Serving: `answer` takes the head of a request, as it came, and gives the bytes that go back.
    pub fn serving(answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        Self::on(TcpListener::bind("127.0.0.1:0").unwrap(), answer)
    }

    /// The same on a port the test took itself.
    pub fn on(listener: TcpListener, answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> Self {
        let address = format!("http://{}", listener.local_addr().unwrap());
        let heads = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&heads);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut head = vec![0u8; 16 * 1024];
                let read = stream.read(&mut head).unwrap_or(0);
                let head = String::from_utf8_lossy(&head[..read]).into_owned();
                kept.lock().unwrap().push(head.clone());
                let bytes = answer(&head);
                drop(stream.write_all(&bytes));
            }
        });
        Self { address, heads }
    }

    /// A whole answer's bytes.
    pub fn answer(status: &str, body: &[u8]) -> Vec<u8> {
        let mut out = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
        out.extend_from_slice(body);
        out
    }

    /// The address it listens at, with no slash at its end.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The head of each request so far, in their order.
    pub fn asked(&self) -> Vec<String> {
        self.heads.lock().unwrap().clone()
    }

    /// The target of each request so far.
    pub fn targets(&self) -> Vec<String> {
        self.asked().iter().map(|head| head.split_whitespace().nth(1).unwrap_or_default().to_string()).collect()
    }
}

/// The words the controller refuses a start of a cell in while the record of it this scout keeps waits there (the review's finding 2 on
/// !1149): the record was not taken, and why (the controller's `KeptCells::refusal`).
pub const RECORD_WAITS: &str =
    "the record its scout keeps was not taken: no engine id E999 — the cell waits until its settings are saved again";

/// A controller's list of the cells of a machine of more cells than a scout keeps (`KnownCells::MAX`, the review's I2 on !1149), in the
/// controller's order, by id: 500 cells `c00000001` … `c000001f4`, then `last`; each with the start refusal `refused` gives its place
/// (from 1), none elsewhere.
pub fn cells_past_the_cut(last: &str, refused: &[(usize, &str)]) -> serde_json::Value {
    let ids = (1..=500_u32).map(|number| format!("c{number:08x}")).chain([last.to_string()]);
    let cells = ids.enumerate().map(|(at, id)| {
        let words = refused.iter().find(|(place, _)| *place == at + 1).map(|(_, words)| *words);
        serde_json::json!({"id": id, "modelPath": "m.gguf", "config": {"MODEL_FILE": "m.gguf"}, "startRefused": words})
    });
    serde_json::Value::Array(cells.collect())
}

/// The cells of a machine of the test's own, whose controller is a stand-in of the test's: no tool, the test's clock, its disks.
pub struct TestCells {
    /// The scout's state.
    pub state: Arc<crate::state::ScoutState>,
    /// The cells.
    pub cells: Arc<crate::cells::Cells>,
}

impl TestCells {
    /// The cells kept in `folder`, their controller at `controller`.
    pub fn of(folder: &TestFolder, controller: &str) -> Self {
        Self::with(folder, controller, Arc::new(NoTools), HandClock::at(1000))
    }

    /// The same, of a machine of these tools and this clock. Its `llama-server`, where a test lays one, is `bin/llama-server`.
    pub fn with(folder: &TestFolder, controller: &str, commands: Arc<dyn Commands>, clock: Arc<dyn Clock>) -> Self {
        let said = serde_json::json!({"modelsBasePath": folder.path.join("cache"), "controllerUrl": controller, "hostId": "the box",
            "llamaServerBin": folder.path.join("bin").join("llama-server")});
        std::fs::write(folder.path.join("config.json"), said.to_string()).unwrap();
        let config = Arc::new(crate::config::ScoutConfig::load(&folder.path.join("config.json")).unwrap());
        let paths = crate::paths::ScoutPaths {
            root: folder.path.clone(),
            server_cells: folder.path.join("server-cells"),
            proc_root: folder.path.join("proc"),
            meminfo: folder.path.join("meminfo"),
            hwmon: PathBuf::from("/no/such/hwmon"),
            home: folder.path.clone(),
        };
        let state = Arc::new(crate::state::ScoutState::load(&folder.path.join("state.json"), 0));
        let cells = crate::cells::Cells::new(crate::cells::CellsParts {
            machine: Arc::new(crate::machine::Machine::new(
                Arc::clone(&config),
                Arc::clone(&commands),
                Arc::clone(&clock),
                &paths,
            )),
            config,
            state: Arc::clone(&state),
            commands,
            http: Arc::new(crate::http_client::HttpClient::new()),
            clock,
            paths: Arc::new(paths),
            patterns: Arc::new(crate::process::LogPatterns::new().unwrap()),
            splits: Arc::new(crate::models::files::SplitGguf::new().unwrap()),
            disks: Arc::new(HandDisks::default()),
        });
        Self { state, cells: Arc::new(cells) }
    }
}
