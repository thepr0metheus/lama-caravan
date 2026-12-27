//! The machine a scout runs on, as its OS tells it: the cards and the processes on them, CPU and memory, how hot its parts are, who the
//! firewall lets in, what listens, and which address faces the controller.

mod connections;
mod drives;
mod gpus;
mod hardware;
mod listeners;
mod looks;
mod resources;
mod thermometers;
mod ufw;

pub use connections::Connections;
pub use gpus::GpuProbe;
pub use hardware::{Hardware, HardwareSystem, SysRoot};
pub use listeners::Listeners;
pub use looks::{CardsLook, RunsHere, RunsNow};
pub use resources::{Resources, Rounded};
pub use thermometers::Thermometers;
pub use ufw::UfwRules;

use crate::commands::Commands;
use crate::config::ScoutConfig;
use crate::paths::ScoutPaths;
use looks::{Kept, OfRuns};
use os::clock::Clock;
use rules::{BaseUrl, Coerce, Temperatures, TemperaturesUnread};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::net::{IpAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

/// What the probes last answered.
#[derive(Debug, Default)]
struct Answers {
    drives: drives::Drives,
    cards: OfRuns<CardsLook>,
    listening: Kept<Option<BTreeSet<i64>>>,
    firewall: BTreeMap<String, Kept<Value>>,
    hardware: Kept<Value>,
    temperatures: Kept<Value>,
}

/// This machine's probes, with the caches that keep a polling board from spawning `nvidia-smi` and `sudo` on every request. A probe that cannot ask
/// answers with nothing, and the caches keep an empty answer too, so a host without cards does not run `nvidia-smi` and `lspci` on every request either.
pub struct Machine {
    config: Arc<ScoutConfig>,
    commands: Arc<dyn Commands>,
    clock: Arc<dyn Clock>,
    answers: Mutex<Answers>,
    /// Whether this is Linux: `lspci` and `/proc` are asked only there.
    linux: bool,
    /// Where this machine's kernel says how much memory it has (`ScoutPaths::meminfo`): the RAM the board shows is read from it, the same
    /// file the ledger and the bound of a start weigh by, so a machine never refuses a start by a figure its own page does not show.
    meminfo: PathBuf,
    /// Where this machine's kernel keeps its thermometers (`ScoutPaths::hwmon`).
    hwmon: SysRoot,
    /// Where it says its connections (`ScoutPaths::proc_root`).
    proc_root: PathBuf,
    /// Who knows the cells' runs; nobody on a machine whose cells are not put together yet.
    runs: OnceLock<Arc<dyn RunsHere>>,
}

impl Machine {
    /// No longer than the watch over the peaks rests (`PeakWatch::EVERY`): each of its turns reads the cards anew.
    const CARDS_LAST: f64 = 5.0;
    /// A part warms by the second, a board reads by the five: a look of ten seconds is fresh enough, and an NVMe disk is not
    /// asked its temperature on every request of a polling board (each reading is a command to the disk).
    const TEMPERATURES_LAST: f64 = 10.0;
    const FIREWALL_LASTS: f64 = 30.0;
    const LISTENING_LASTS: f64 = 2.0;
    /// The parts change only when somebody opens the case: a page that opens reads them once, and a second look within the minute costs nothing.
    const HARDWARE_LASTS: f64 = 60.0;
    const SHORT: Duration = Duration::from_secs(4);
    const SMI_TIMEOUT: Duration = Duration::from_secs(5);
    const TOP_LINES: usize = 7;

    /// The machine of this config, asked through `commands`, its kernel's words read where `paths` says.
    pub fn new(config: Arc<ScoutConfig>, commands: Arc<dyn Commands>, clock: Arc<dyn Clock>, paths: &ScoutPaths) -> Self {
        Self::on_system(config, commands, clock, paths, cfg!(target_os = "linux"))
    }

    /// The same, saying which system it is: the tables hold what a Linux says, also where they are run on another.
    pub fn on_system(
        config: Arc<ScoutConfig>,
        commands: Arc<dyn Commands>,
        clock: Arc<dyn Clock>,
        paths: &ScoutPaths,
        linux: bool,
    ) -> Self {
        let (meminfo, hwmon) = (paths.meminfo.clone(), SysRoot::at(paths.hwmon.clone()));
        let (answers, runs, proc_root) = (Mutex::new(Answers::default()), OnceLock::new(), paths.proc_root.clone());
        Self { config, commands, clock, answers, linux, meminfo, hwmon, proc_root, runs }
    }

    /// From now on `runs` says the cells' runs here: the looks at the cards go by them. The first word stands.
    pub fn with_runs(&self, runs: Arc<dyn RunsHere>) {
        drop(self.runs.set(runs));
    }

    fn runs(&self) -> RunsNow {
        // absent-ok: a machine of no cells has no run that comes or goes.
        self.runs.get().map(|here| here.runs()).unwrap_or_default()
    }

    fn answers(&self) -> MutexGuard<'_, Answers> {
        self.answers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The last look at the cards and the processes on them, taken again after 5 s, so polling `/api/state` does not spawn `nvidia-smi` on every
    /// request, and at once when a cell's run came, got ready or went since (`OfRuns`). The runs are asked before the cards: a change during the look
    /// ends it. The processes are asked before the cards too: what one takes between the two answers is gone from the card and not yet said to be
    /// held, so the next model waits for the next look; the other way round it was promised that memory (issue #761). What one gives back between them
    /// is said as held (`CardsLook::of`).
    pub fn look(&self) -> CardsLook {
        let (runs, now) = (self.runs(), self.clock.epoch());
        if let Some(kept) = self.answers().cards.fresh(&runs, now, Self::CARDS_LAST) {
            return kept;
        }
        let apps = GpuProbe::apps_read(self.commands.as_ref());
        let (cards, error) = GpuProbe::reading(self.commands.as_ref(), self.linux);
        let look = CardsLook::of(apps, cards, error, now);
        // Kept from its end: an `nvidia-smi` that hangs takes its 5 s for each question, and a look kept from its beginning would be over by then.
        let over = self.clock.epoch();
        self.answers().cards.keep(look.clone(), runs, over);
        look
    }

    /// The cards of the last look.
    pub fn gpus(&self) -> Vec<Value> {
        self.look().cards
    }

    /// What the machine is made of and how its parts are wired (`hardware::Hardware`), read at most every minute.
    pub fn hardware(&self) -> Value {
        let now = self.clock.epoch();
        if let Some(kept) = self.answers().hardware.fresh(now, Self::HARDWARE_LASTS) {
            return kept;
        }
        // The machine's own flag says Linux; a Mac is the system this scout was built for, so a test of another system reads nothing real.
        let system = if self.linux {
            HardwareSystem::Linux
        } else if cfg!(target_os = "macos") {
            HardwareSystem::Mac
        } else {
            HardwareSystem::Other
        };
        let read = Hardware::new(&SysRoot::machine(), self.commands.as_ref()).reading(system, now);
        self.answers().hardware = Kept { answer: read.clone(), at: now };
        read
    }

    /// How hot each part of the machine is, `[{sensor, part, tempC}]` (`rules::Temperatures`, issue #340): the kernel's thermometers and
    /// the cards of the same `nvidia-smi` answer `gpus` says, read at most every 10 s. Empty where nothing reads, and then
    /// `temperatures_unread` says why.
    pub fn temperatures(&self) -> Value {
        let now = self.clock.epoch();
        if let Some(kept) = self.answers().temperatures.fresh(now, Self::TEMPERATURES_LAST) {
            return kept;
        }
        let read = Temperatures::of(&Thermometers::new(&self.hwmon).chips(), &self.gpus()).to_json();
        self.answers().temperatures = Kept { answer: read.clone(), at: now };
        read
    }

    /// Why the list `temperatures` says is empty (`rules::TemperaturesUnread`, issue #371); none where it reads. The scout says it, as the one
    /// that knows where it reads from: on Linux the kernel's folder, there or not; on a Mac the system gives its thermometers to root alone,
    /// and the scout runs without root. A page that guessed it from the system's name would say what nobody measured.
    pub fn temperatures_unread(&self) -> Option<&'static str> {
        let empty = self.temperatures().as_array().is_some_and(Vec::is_empty);
        let mac = !self.linux && cfg!(target_os = "macos");
        empty.then(|| TemperaturesUnread::of(self.linux, mac, Thermometers::new(&self.hwmon).folder()).word())
    }

    /// Per-process memory on the cards, of the last look.
    pub fn compute_apps(&self) -> Vec<Value> {
        // absent-ok: the board draws a machine whose nvidia-smi did not answer as one with no process on its cards, as it always has.
        self.compute_apps_read().unwrap_or_default()
    }

    /// The same, and none where `nvidia-smi` did not answer: a peak weighs cards it read, and a card it could not read is not one a run
    /// left empty (#712).
    pub fn compute_apps_read(&self) -> Option<Vec<Value>> {
        self.look().apps
    }

    /// What the processes of `tree` hold on each card out of `apps` (`nvidia-smi`'s compute apps), by the board's number of the card,
    /// MiB, the cards they hold nothing on left out; none where this machine names no card to number them by.
    pub fn cards_held(&self, apps: &[Value], tree: &BTreeSet<i64>) -> Option<Vec<(i64, i64)>> {
        let numbers: BTreeMap<String, i64> = self
            .gpus()
            .iter()
            .filter_map(|gpu| Some((Coerce::text(gpu.get("uuid")), gpu.get("index").and_then(Coerce::int)?)))
            .filter(|(uuid, _)| !uuid.is_empty())
            .collect();
        if numbers.is_empty() {
            return None;
        }
        let mut held: BTreeMap<i64, i64> = BTreeMap::new();
        for app in apps.iter().filter(|app| app.get("pid").and_then(Value::as_i64).is_some_and(|pid| tree.contains(&pid))) {
            let (Some(card), Some(mib)) =
                (numbers.get(&Coerce::text(app.get("gpuUuid"))), app.get("usedMiB").and_then(Value::as_i64))
            else {
                continue;
            };
            *held.entry(*card).or_default() += mib;
        }
        Some(held.into_iter().filter(|(_, mib)| *mib > 0).collect())
    }

    /// The TCP ports something listens on here, asked at most every 2 s for all the cells at once; `None` when the OS will not say.
    pub fn listening_ports(&self) -> Option<BTreeSet<i64>> {
        let now = self.clock.epoch();
        if let Some(kept) = self.answers().listening.fresh(now, Self::LISTENING_LASTS) {
            return kept;
        }
        self.listening_ports_now()
    }

    /// The same, asked of the OS now: what a port's lease goes by. A look kept from two seconds ago still names the port of a cell that
    /// has stopped since, and a start right after the stop was refused a port that was free (2026-11-08).
    pub fn listening_ports_now(&self) -> Option<BTreeSet<i64>> {
        let now = self.clock.epoch();
        let ports = Listeners::ports(self.commands.as_ref());
        self.answers().listening = Kept { answer: ports.clone(), at: now };
        ports
    }

    /// The ports the system keeps connections on, asked of it now (`Connections`); `None` when it will not say.
    pub fn connected_ports(&self) -> Option<BTreeSet<i64>> {
        Connections::ports(&self.proc_root)
    }

    /// Who `ufw` lets reach `port`, kept 30 s per port: a single slot for all of them cost a host of three cells 232 `sudo` forks a minute.
    pub fn firewall(&self, port: &Value) -> Value {
        let now = self.clock.epoch();
        let key = port.to_string();
        if let Some(kept) = self.answers().firewall.get(&key).and_then(|kept| kept.fresh(now, Self::FIREWALL_LASTS)) {
            return kept;
        }
        let access = UfwRules::access(&self.run_text(&["sudo", "-n", "ufw", "status"]), port);
        self.answers().firewall.insert(key, Kept { answer: access.clone(), at: now });
        access
    }

    /// Standard output of a tool that succeeded; "" on any failure.
    pub fn run_text(&self, argv: &[&str]) -> String {
        self.commands.run(argv, Self::SHORT).ok().filter(|ran| ran.ok()).map_or_else(String::new, |ran| ran.stdout)
    }

    /// The address others can reach this machine at: the interface the kernel picks towards the controller, no packet sent; towards the default route
    /// when the controller is on this very machine, for 127.0.0.1 reaches nobody else. A stand's config says it: a real machine's says nothing.
    pub fn address(&self) -> String {
        let stand = self.config.text("standAddress");
        if !stand.is_empty() {
            return stand;
        }
        let controller = BaseUrl::read(&self.config.text("controllerUrl")).filter(|place| !Self::is_loopback(&place.host));
        let target = controller.map_or_else(|| ("8.8.8.8".to_string(), 80), |place| (place.host, place.port));
        let asked = UdpSocket::bind(("0.0.0.0", 0)).and_then(|socket| {
            socket.connect((target.0.as_str(), target.1))?;
            socket.local_addr()
        });
        asked.map_or_else(|_| "127.0.0.1".to_string(), |address| address.ip().to_string())
    }

    /// localhost, 127.0.0.0/8 or `::1`: a controller on this very machine.
    pub fn is_loopback(host: &str) -> bool {
        host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok_and(|address| address.is_loopback())
    }

    /// What this machine is called where one word is wanted.
    pub fn name(&self) -> String {
        [self.config.text("hostId"), self.config.text("displayName")]
            .into_iter()
            .find(|name| !name.is_empty())
            .unwrap_or_else(|| "remote".to_string())
    }

    /// Each port listening here, for the controller's port picker.
    pub fn listeners(&self) -> Value {
        Listeners::listing(self.commands.as_ref())
    }

    /// `nvidia-smi` as its own table, for the controller's monitor panel.
    pub fn nvidia_smi(&self) -> Value {
        let (ok, output) = match self.commands.run(&["nvidia-smi"], Self::SMI_TIMEOUT) {
            Ok(ran) if ran.ok() => (true, ran.stdout.trim().to_string()),
            Ok(ran) => (false, if ran.stderr.is_empty() { ran.stdout.trim().to_string() } else { ran.stderr.trim().to_string() }),
            Err(crate::commands::NoAnswer::NotFound) => (false, "nvidia-smi not found".to_string()),
            Err(why) => (false, format!("{why:?}")),
        };
        json!({"kind": "nvidia-smi", "ok": ok, "output": output, "source": self.name(), "time": self.clock.epoch() as i64})
    }

    /// The busiest processes by CPU. `processes` is `None` when `ps` will not say: not "no processes".
    pub fn top_processes(&self) -> Value {
        let mut rows = None;
        // Linux first; macOS's `ps` has no `--sort`.
        for sort in ["--sort=-%cpu", "-r"] {
            let asked = self.commands.run(&["ps", "-eo", "pid,comm,user,%cpu,%mem,rss", sort], Duration::from_secs(3));
            if let Some(ran) = asked.ok().filter(|ran| ran.ok()) {
                rows = Some(ran.stdout.lines().skip(1).take(Self::TOP_LINES).filter_map(Self::top_row).collect::<Vec<_>>());
                break;
            }
        }
        json!({"ok": rows.is_some(), "processes": rows, "time": self.clock.epoch() as i64})
    }

    fn top_row(line: &str) -> Option<Value> {
        let mut parts = line.split_whitespace();
        let (pid, name, user, cpu, memory, rss) =
            (parts.next()?, parts.next()?, parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        Some(json!({
            "pid": pid.parse::<i64>().ok()?, "name": name, "user": user, "cpuPct": cpu.parse::<f64>().ok()?, "memPct": memory.parse::<f64>().ok()?,
            "rssMiB": Rounded::to(rss.parse::<i64>().ok()? as f64 / 1024.0, 1),
        }))
    }

    /// One `btop` frame as the terminal drew it, and `top`'s table beside it: asked on a hover, not on a schedule.
    pub fn btop_snapshot(&self) -> Value {
        const DRAW: &str = "stty cols 120 rows 40; TERM=xterm-256color btop -p 0 -u 1000 --utf-force";
        // `timeout` ends the two it runs, and is not cut before it has.
        let argv = ["timeout", "-k", "1s", "2s", "script", "-q", "-c", DRAW, "/dev/null"];
        let asked = self.commands.run_through(&argv, Duration::from_secs(6));
        let frame = asked.map_or_else(|_| String::new(), |ran| format!("{}{}", ran.stdout, ran.stderr));
        let asked = self.commands.run(&["bash", "-lc", "COLUMNS=150 top -b -n 1 -w 150 | head -45"], Self::SMI_TIMEOUT);
        let top = asked.map_or_else(
            |_| String::new(),
            |ran| if ran.ok() || ran.stderr.is_empty() { ran.stdout.trim().to_string() } else { ran.stderr.trim().to_string() },
        );
        json!({"kind": "btop", "ok": !frame.is_empty() || !top.is_empty(), "frame": frame, "top": top, "source": self.name(), "time": self.clock.epoch() as i64})
    }

    /// Every process on this machine: pid to `{ppid, rssKb, name}`, the name being the executable's own. `None` when `ps` will not say. On macOS the name is
    /// the whole path, spaces and all: so it is the last column.
    pub fn processes(&self) -> Option<BTreeMap<i64, Value>> {
        Self::processes_of(self.commands.as_ref())
    }

    /// The same table, asked through `commands`: what a cell's tree is weighed by.
    pub fn processes_of(commands: &dyn Commands) -> Option<BTreeMap<i64, Value>> {
        let ran = commands.run(&["ps", "-A", "-o", "pid=,ppid=,rss=,comm="], Self::SMI_TIMEOUT).ok().filter(|ran| ran.ok())?;
        Some(ran.stdout.lines().filter_map(Self::process_row).collect())
    }

    fn process_row(line: &str) -> Option<(i64, Value)> {
        let line = line.trim_start();
        let (pid, rest) = line.split_once(char::is_whitespace)?;
        let rest = rest.trim_start();
        let (parent, rest) = rest.split_once(char::is_whitespace)?;
        let rest = rest.trim_start();
        let (rss, name) = rest.split_once(char::is_whitespace)?;
        // absent-ok: `rsplit` always has a last part.
        let name = name.trim().rsplit('/').next().unwrap_or_default();
        let row = json!({"ppid": parent.parse::<i64>().ok()?, "rssKb": rss.parse::<i64>().ok()?, "name": name});
        Some((pid.parse().ok()?, row))
    }

    /// Load and memory, best effort. A stand's config says the memory of the machine it stands in for: a real machine's says nothing.
    pub fn cpu_ram(&self) -> Value {
        let mut reading = Resources::new(self.commands.as_ref(), self.linux, &self.meminfo).reading();
        if let Some(ram) = self.config.get("standRam") {
            Coerce::put(&mut reading, "ram", ram);
        }
        reading
    }

    /// This boot of the machine: changes on every boot and on nothing else. "" when the machine will not say.
    pub fn boot_id(&self) -> String {
        match std::fs::read_to_string("/proc/sys/kernel/random/boot_id") {
            Ok(text) => text.trim().to_string(),
            Err(_) => self.run_text(&["sysctl", "-n", "kern.boottime"]).trim().to_string(),
        }
    }
}
