//! The proxy's parts together: what every request shares.

use crate::admission::Admission;
use crate::board::Board;
use crate::captions::Captions;
use crate::clock::{Clock, SystemClock};
use crate::config::ProxyConfig;
use crate::drain::Drain;
use crate::draining::Draining;
use crate::log::Log;
use crate::next_rows::NextRows;
use crate::places::MachinePlaces;
use crate::pool_steps::{PoolQuestion, PoolSteps, RowChoice};
use crate::provider_access::{ProviderAccess, SharedAccess};
use crate::queue::ModelQueue;
use crate::recorder::Recorder;
use crate::subscription_usage::SubscriptionUsage;
use files::{AtomicFile, FollowedFile, Journal, Settings, SettingsFiles, SettingsSources};
use net::KeptConnections;
use rules::{EffortFit, MachineOutput, Pool};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// The objects of one running proxy. Everything a request changes is a field of one of these: nothing lives in a global.
pub struct Proxy {
    /// Where it listens, where its files are.
    pub config: ProxyConfig,
    /// The settings files.
    pub settings: SettingsFiles,
    /// The running and the recent requests.
    pub board: Arc<Board>,
    /// The journal.
    pub recorder: Recorder,
    /// The queue of each model.
    pub queue: ModelQueue,
    /// How many places each model says it has.
    pub places: MachinePlaces,
    /// The pools' rows: their state, each account's windows and each output's health.
    pub pools: PoolSteps,
    /// What it takes to reach a provider.
    pub access: Arc<ProviderAccess>,
    /// The connections to providers kept open between requests.
    pub kept: Arc<KeptConnections>,
    /// The efforts each provider's models take, as their refusals listed them.
    pub efforts: EffortFit,
    /// What the board's reader said of the pictures it read, kept in memory (`captions.rs`).
    pub captions: Captions,
    /// The way out when the controller starts another one, or is gone.
    pub drain: Arc<Drain>,
    /// The clocks.
    pub clock: Arc<dyn Clock>,
    started_at: f64,
    requests_seen: AtomicU64,
}

impl Proxy {
    /// How often the state file may be written; a request's changes wait this long for it at most.
    const STATE_TURN: Duration = Duration::from_millis(250);
    /// Turns between two writes when nothing changed: the file's `time` is its heartbeat, and the board tells a dead process
    /// by it.
    const BEAT_TURNS: u32 = 20;

    /// A proxy on the machine's clocks.
    pub fn new(config: ProxyConfig) -> Self {
        Self::with_clock(config, Arc::new(SystemClock::new()))
    }

    /// A proxy on the given clocks.
    pub fn with_clock(config: ProxyConfig, clock: Arc<dyn Clock>) -> Self {
        let board = Arc::new(Board::default());
        let followed = |path: &PathBuf| FollowedFile::new(path.clone(), Box::new(Log::line));
        let secrets = Arc::new(followed(&config.secrets_file));
        let drain = Arc::new(Drain::kept_by(config.keeper));
        let access = ProviderAccess::new(Arc::clone(&secrets), config.cert_file.clone(), Arc::clone(&clock), Arc::clone(&drain));
        let access = Arc::new(access);
        let pools = PoolSteps::new(Arc::clone(&clock), Box::new(SharedAccess(Arc::clone(&access))));
        // The file the process before this one left. None yet, or one that does not read, leaves nothing to recall.
        if let Some(left) = std::fs::read(&config.state_file).ok().and_then(|text| serde_json::from_slice(&text).ok()) {
            pools.usage.recall(&left, clock.epoch());
        }
        Self {
            settings: SettingsFiles::new(SettingsSources {
                proxies: followed(&config.proxies_file),
                cloud: followed(&config.cloud_file),
                secrets,
                catalogue: followed(&config.catalogue_file),
                resets: followed(&config.resets_file),
            }),
            recorder: Recorder::new(
                Journal::new(config.journal_folder.clone(), config.journal_keep_days),
                Arc::clone(&board),
                Arc::clone(&clock),
            ),
            queue: ModelQueue::default(),
            places: MachinePlaces::new(Arc::clone(&clock)),
            pools,
            access,
            kept: Arc::new(KeptConnections::default()),
            efforts: EffortFit::default(),
            captions: Captions::default(),
            drain,
            started_at: clock.epoch(),
            requests_seen: AtomicU64::new(0),
            board,
            clock,
            config,
        }
    }

    /// A new request's id: the time and a number of this process.
    pub fn new_request_id(&self) -> String {
        let number = self.requests_seen.fetch_add(1, Ordering::Relaxed);
        format!("{}-{number}", (self.clock.epoch() * 1e9) as u128)
    }

    /// The row of `pool` that serves now, the journal told when the pool's choice has moved. `excluded` is what the request has tried;
    /// `reads`, whether the board's reader reads its pictures for a row that cannot (`PoolQuestion::reads`).
    pub fn choose_row(
        &self,
        settings: &Settings,
        pool: &Pool,
        body: &[u8],
        path: &str,
        excluded: &BTreeSet<String>,
        reads: bool,
    ) -> RowChoice {
        let free = |output: &MachineOutput| Admission::has_room(self, output, &settings.policy);
        let (choice, event) = self.pools.resolve(&PoolQuestion { settings, pool, body, path, excluded, free: &free, reads });
        if let Some(event) = event {
            self.recorder.event("pool_switch", "", "", None, event);
        }
        choice
    }

    /// The serving process alone publishes the combined view. A drain reports only its own requests.
    fn write_state(&self, draining: &mut Draining, next: &NextRows) {
        let now = self.clock.epoch();
        let mut state = self.board.state_json(now, self.started_at, std::process::id(), &self.config.commit);
        if let Some(fields) = state.as_object_mut() {
            fields.insert(SubscriptionUsage::FIELD.to_string(), self.pools.usage.snapshot());
            fields.insert("outputHealth".to_string(), self.pools.health.snapshot(now));
            fields.insert("pools".to_string(), self.pools.snapshot());
            fields.insert(NextRows::FIELD.to_string(), next.snapshot());
            // The file the board reads the proxy's door from: where the ports listen.
            fields.insert("listenHost".to_string(), serde_json::json!(self.config.host));
            // The entry's port, for a controller that starts while the clients' file does not read: it has no other word of it.
            fields.insert("listenPort".to_string(), serde_json::json!(self.config.port));
            fields.insert("slotTotals".to_string(), self.places.totals());
        }
        draining.include(&mut state, || self.clock.epoch());
        if AtomicFile::write(&self.config.state_file, state.to_string().as_bytes()).is_err() {
            self.board.count_state_failure();
        }
    }

    /// Starts the thread that writes the state file. It is the file's one writer in this process.
    pub fn start_state_writer(self: &Arc<Self>) {
        let proxy = Arc::clone(self);
        let writer = std::thread::Builder::new().name("state-writer".into()).spawn(move || proxy.state_writer_loop());
        if let Err(error) = writer {
            Log::line(&format!("caravan-proxy: no thread for the state file: {error}"));
        }
    }

    /// Hand the main file over only once our private snapshot is visible. The connection threads
    /// and their deadlines belong to this process to the end, including after a second replacement.
    fn state_writer_loop(&self) {
        let lock = match Draining::lock(&self.config.state_file, &self.drain, Self::STATE_TURN) {
            Ok(file) => file,
            Err(error) => {
                Log::line(&format!("caravan-proxy: cannot lock the state writer: {error}"));
                return;
            }
        };
        let mut held = lock.map(|file| (file, Draining::before(&self.config, || self.clock.epoch())));
        let mut turns_quiet = Self::BEAT_TURNS;
        let mut next = NextRows::default();
        // Only the listener knows when the last connection is gone. It may still be
        // returning from accept when SIGTERM arrives, even with an open count of zero.
        loop {
            let leaving = self.drain.is_on();
            let handover = held.as_ref().is_some_and(|(_, draining)| leaving || !draining.empty());
            let moved = !leaving && next.count(self);
            if self.board.take_dirty() || moved || handover || turns_quiet >= Self::BEAT_TURNS {
                if leaving {
                    let snapshot =
                        self.board.state_json(self.clock.epoch(), self.started_at, std::process::id(), &self.config.commit);
                    if let Err(error) = Draining::publish(&self.config.state_file, snapshot) {
                        self.board.count_state_failure();
                        Log::line(&format!("caravan-proxy: cannot publish draining requests: {error}"));
                    }
                    drop(held.take());
                } else if let Some((_, draining)) = &mut held {
                    self.write_state(draining, &next);
                }
                turns_quiet = 0;
            }
            turns_quiet += 1;
            std::thread::sleep(Self::STATE_TURN);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::path::Path;

    /// The entry over the data folder `root`.
    fn over(root: &Path) -> Proxy {
        let config = ProxyConfig::from_lookup(|name| match name {
            "CARAVAN_RUST_ENTRY_PORT" => Some("23998".to_string()),
            "CARAVAN_DATA_DIR" => Some(root.display().to_string()),
            _ => None,
        });
        Proxy::new(config.unwrap())
    }

    /// Issue #769: the operator reads in the log of the entry which file does not read, and that it reads again; each once. The log is what a process
    /// prints: this test runs itself once more, in one of its own, and reads that.
    #[test]
    fn a_file_that_stops_reading_is_said_in_the_log_and_so_is_its_repair() {
        const ROOT: &str = "CARAVAN_TEST_LOG_OF_THE_ENTRY";
        if let Some(root) = std::env::var_os(ROOT) {
            let proxy = over(Path::new(&root));
            let files = [&proxy.config.proxies_file, &proxy.config.cloud_file, &proxy.config.secrets_file];
            for text in ["{}", "", "", "{ }"] {
                for file in files {
                    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                    std::fs::write(file, text).unwrap();
                }
                drop(proxy.settings.current());
            }
            return;
        }
        let root = std::env::temp_dir().join(format!("caravan-entry-log-{}", std::process::id()));
        let (_, tests) = module_path!().split_once("::").unwrap();
        let test = format!("{tests}::a_file_that_stops_reading_is_said_in_the_log_and_so_is_its_repair");
        let mut again = std::process::Command::new(std::env::current_exe().unwrap());
        let ran = again.args([&test, "--exact", "--nocapture"]).env(ROOT, &root).output().unwrap();
        drop(std::fs::remove_dir_all(&root));
        let log = String::from_utf8_lossy(&ran.stderr);
        let mut said: Vec<&str> = log.lines().filter(|line| line.starts_with("settings: ")).collect();
        said.sort_unstable();
        let names = ["agent-proxies.json", "cloud-providers.json", "provider-secrets.json"];
        let expected = names.map(|name| {
            [
                format!("settings: {name} does not read (the file is empty): what it said last stays in force"),
                format!("settings: {name} reads again"),
            ]
        });
        assert_eq!(said, expected.concat(), "{log}");
    }

    #[test]
    fn the_state_file_says_where_the_entry_listens() {
        let root = std::env::temp_dir().join(format!("caravan-state-door-{}", std::process::id()));
        let proxy = over(&root);
        let path = &proxy.config.state_file;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        proxy.write_state(&mut Draining::before(&proxy.config, || 100.0), &NextRows::default());
        let said: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!((&said["listenHost"], &said["listenPort"]), (&json!(proxy.config.host), &json!(23_998)));
        std::fs::remove_dir_all(root).unwrap();
    }
}
