//! The controller's parts, made once and handed to every route. A subsystem is a view over this object: `Pools::of(&app)`; what it remembers between calls stands here under its own name.
use crate::benchmarks::quality::BenchMemory;
use crate::cloud::catalog::{CatalogMemory, ChatModels};
use crate::cloud::{cabinet::PairingMemory, misses::ClientTallies, oauth::LoginMemory, presets::CloudPresets};
use crate::domain::build_fields::{BuildFields, Field};
use crate::domain::runner::{OwnTextRefusal, RunnerDefaults, RunnerRegistry};
use crate::fleet::{
    gpu_driver::DriverMemory, host_telemetry::TelemetryMemory, machine_scout::MachineScoutMemory, remote_cells::RemoteMemory,
    scout::ScoutWarnings, scout_follow::ScoutFollow, scout_poll::Rerun,
};
use crate::models::{
    checkpoints::CheckpointConfigs,
    downloads::DownloadMemory,
    hf::HubMemory,
    library_headers::LibraryPass,
    memory::{HeaderMemory, LibraryMeta},
    model_code::ModelCodeMemory,
    model_list::ModelListMemory,
    moves::runner::MoveMemory,
    stores::StoreMemory,
    verify::VerifyMemory,
    watch::{ModelWatch, WatchMemory},
};
use crate::monitoring::{incidents::IncidentMemory, sampler::MonitorMemory, token_counters::TokenCountersMemory};
use crate::paths::{AdminPaths, Environment};
use crate::proxies::{
    latency::LatencyMemory, queue_thresholds::ThresholdMemory, service::ServiceChildren, stats::StatsMemory,
    token_history::TokenHistoryMemory,
};
use crate::store::auth::{AuthStore, SessionInfo};
use crate::store::{
    admin::AdminStore, agent_access::AgentAccess, cloud::CloudStore, journal::JournalMemory, proxies::ProxyStore,
};
use crate::topology::{WrittenOutputs, server::SlotSizeMemory, version::BoardVersion, watch::BoardWatch};
use crate::{common::checkout::CheckoutCommit, config::text::ConfigText, hand_over::HandOver, web::Exchange};
use files::{FollowedFile, Unreadable};
use os::clock::Clock;
use plumbing::{Commands, HttpClient, Log};
use rules::AppError;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, Weak};

/// What a program needs from the world, as parameters: a test says each.
pub struct Outside {
    /// The clock.
    pub clock: Arc<dyn Clock>,
    /// The machine's tools.
    pub commands: Arc<dyn Commands>,
    /// The environment.
    pub env: Environment,
    /// What the program before this one handed it, when a new release started in its place (crate::hand_over): the entry's socket, the proxies that run, how long its way out took. Nothing, when the container started it.
    pub handed: HandOver,
}

/// The controller.
pub struct App {
    /// Its paths and ports.
    pub paths: AdminPaths,
    /// The environment it started in.
    pub env: Environment,
    /// The clock.
    pub clock: Arc<dyn Clock>,
    /// The machine's tools.
    pub commands: Arc<dyn Commands>,
    /// The asking side of HTTP.
    pub http: HttpClient,
    /// The runners: the page names' copy reads them too, at every change of the document.
    pub runners: Arc<RunnerRegistry>,
    /// Authenticates package image bytes read by a scout during this controller run.
    pub engine_icon_receipts: Option<net::digest::HmacSha256>,
    /// `admin.json`.
    pub admin: AdminStore,
    /// `agent-proxies.json`.
    pub proxies: ProxyStore,
    /// `cloud-providers.json`.
    pub cloud_file: CloudStore,
    /// `provider-secrets.json`: read here, and written by its vault alone (`CloudData::vault`).
    pub secrets_file: Arc<FollowedFile>,
    /// The accounts.
    pub auth: AuthStore,
    /// Agent accounts and their management journal.
    pub agent_access: AgentAccess,
    /// How each model store looked.
    pub store_memory: StoreMemory,
    /// What the headers of the models folder said.
    pub header_memory: HeaderMemory,
    /// What the headers of the libraries' files said.
    pub library_meta: LibraryMeta,
    /// Whether a pass over the libraries' headers is under way, and which store its share refused lately (`models/library_headers.rs`).
    pub library_pass: LibraryPass,
    /// What each checkpoint's config.json said.
    pub checkpoint_configs: CheckpointConfigs,
    /// What the files that can name a model's own code said, by the folder they lie in (`models/model_code.rs`).
    pub model_code: ModelCodeMemory,
    /// The last walk of the models.
    pub model_list: ModelListMemory,
    /// The watcher's report and pass.
    pub watch_memory: WatchMemory,
    /// What the hub said.
    pub hub_memory: HubMemory,
    /// The downloads.
    pub downloads: DownloadMemory,
    /// Browser import publication and chunk offsets.
    pub imports: crate::models::imports::ImportMemory,
    /// The verify jobs.
    pub verify_memory: VerifyMemory,
    /// The model moves.
    pub moves: MoveMemory,
    /// The providers the board can add an account of.
    pub presets: CloudPresets,
    /// The catalogue's file and its refreshes.
    pub catalog: CatalogMemory,
    /// Which of a provider's models chat.
    pub chat_models: ChatModels,
    /// The sign-ins in progress.
    pub logins: LoginMemory,
    /// The cabinet pairings waiting for the browser bridge.
    pub cabinet_pairings: PairingMemory,
    /// What the proxy's journal said, day by day.
    pub stats: StatsMemory,
    /// The timings the journal holds.
    pub latency: LatencyMemory,
    /// The token-rate history.
    pub token_history: TokenHistoryMemory,
    /// The token counters: what the caravan generated, kept past every log (`monitoring/token_counters.rs`).
    pub token_counters: TokenCountersMemory,
    /// The last queue thresholds.
    pub thresholds: ThresholdMemory,
    /// What each client asked.
    pub tallies: ClientTallies,
    /// The children this controller keeps.
    pub services: ServiceChildren,
    /// The pass that follows the fleet's cells onto the routers' outputs.
    pub cells_follow: Rerun,
    /// What the clients' file holds of the routers' outputs, and what it is owed (issue #769).
    pub outputs: WrittenOutputs,
    /// Whether a board is watched, for the tick that keeps its picture fresh while one is (issue #85).
    pub board_watch: BoardWatch,
    /// The machines' scouts as they follow this controller's release.
    pub scout_follow: ScoutFollow,
    /// A warning for each change of machine at an address.
    pub scout_warnings: ScoutWarnings,
    /// The answers of the scout of the controller's machine.
    pub machine_scout: MachineScoutMemory,
    /// What the cells said of themselves.
    pub remote: RemoteMemory,
    /// The on-demand groups' swaps and the proxy's word on their requests (issue #302).
    pub on_demand: crate::fleet::on_demand::OnDemandMemory,
    /// Engine removals and restart actions under way (#760, #767).
    pub engine_moves: crate::fleet::engine_moves::MovesMemory,
    /// The version of the board's picture: its ETag (issue #85).
    pub board_version: BoardVersion,
    /// The names of the cells' pages, told every change of the document, for the requests that ask before their turn (issue #735).
    pub cell_pages: Arc<crate::fleet::cell_page::PageIndex>,
    /// The machines' load, read from their scouts.
    pub telemetry: TelemetryMemory,
    /// The driver's last look and its watcher.
    pub driver: DriverMemory,
    /// The size of each slot's model as last read.
    pub slot_sizes: SlotSizeMemory,
    /// The monitor's samples.
    pub monitor: MonitorMemory,
    /// The incident log's lock and its trim.
    pub incidents: IncidentMemory,
    /// What the journals know of their files: of actions (issue #488), and of the assemblies' runs (#737).
    pub journal: JournalMemory,
    /// The quality tables.
    pub bench: BenchMemory,
    /// The benchmarks page's own readings.
    pub bench_page: crate::benchmarks::sources::PageMemory,
    /// Server-side `u-<uuid>` generator for new aliases (#648 step 2).
    pub alias_ids: crate::domain::aliases::AliasIdMint,
    commit: OnceLock<String>,
    version: OnceLock<String>,
    own: Weak<App>,
}

impl App {
    /// The controller over these paths.
    pub fn new(paths: AdminPaths, outside: Outside) -> Result<Arc<Self>, OwnTextRefusal> {
        let Outside { clock, commands, env, handed } = outside;
        let defaults = RunnerDefaults {
            models_dir: paths.default_models_dir.to_string_lossy().into_owned(),
            home: env.home().to_string_lossy().into_owned(),
        };
        let runners = Arc::new(RunnerRegistry::new(&defaults)?);
        let stamp = Unreadable::stamp(clock.epoch() as i64);
        let alias_ids = crate::domain::aliases::AliasIdMint::from_env(&env);
        let admin = AdminStore::open_with_aliases(
            paths.admin_state_file.clone(),
            paths.monitor_retention_default,
            &runners,
            (&stamp, clock.as_ref()),
            (env.aliases_lang(), &alias_ids),
        );
        // What the document tells the registry before the first request (#322, #722); a page that reads the fact says if it cannot.
        crate::domain::at_start::ToldAtStart::of(&admin, &runners).read();
        let hub_memory = HubMemory::new()?;
        let chat_models = ChatModels::new()?;
        let bench = BenchMemory::new()?;
        let stats = StatsMemory::new()?;
        let proxies = ProxyStore::new(paths.agent_proxy_config_file.clone());
        Ok(Arc::new_cyclic(|own| Self {
            engine_icon_receipts: net::digest::HmacSha256::random(),
            auth: AuthStore::open(&paths.auth_db, &stamp),
            agent_access: AgentAccess::open(paths.auth_db.with_file_name("agent-access.json")),
            cloud_file: CloudStore::new(paths.cloud_providers_file.clone(), proxies.turn()),
            proxies,
            secrets_file: Arc::new(FollowedFile::new(paths.provider_secrets_file.clone(), Box::new(Log::line))),
            http: HttpClient::new().outside_at(env.get(Self::OUTSIDE)),
            commit: OnceLock::new(),
            version: OnceLock::new(),
            store_memory: StoreMemory::default(),
            header_memory: HeaderMemory::new(paths.gguf_headers_file.clone()),
            library_meta: LibraryMeta::new(paths.library_meta_file.clone()),
            library_pass: LibraryPass::default(),
            checkpoint_configs: CheckpointConfigs::default(),
            model_code: ModelCodeMemory::default(),
            model_list: ModelListMemory::default(),
            watch_memory: WatchMemory::default(),
            hub_memory,
            downloads: DownloadMemory::default(),
            imports: crate::models::imports::ImportMemory::default(),
            verify_memory: VerifyMemory::default(),
            moves: MoveMemory::default(),
            presets: CloudPresets::new(),
            catalog: CatalogMemory::default(),
            chat_models,
            logins: LoginMemory::default(),
            cabinet_pairings: PairingMemory::default(),
            stats,
            latency: LatencyMemory::default(),
            token_history: TokenHistoryMemory::default(),
            token_counters: TokenCountersMemory::default(),
            thresholds: ThresholdMemory::default(),
            tallies: ClientTallies::default(),
            journal: JournalMemory::begun(clock.epoch() as i64, handed.way_out()),
            services: ServiceChildren::new(clock.epoch(), handed),
            cells_follow: Rerun::default(),
            outputs: WrittenOutputs::default(),
            board_watch: BoardWatch::default(),
            scout_follow: ScoutFollow::default(),
            scout_warnings: ScoutWarnings::default(),
            machine_scout: MachineScoutMemory::default(),
            remote: RemoteMemory::default(),
            on_demand: crate::fleet::on_demand::OnDemandMemory::default(),
            engine_moves: crate::fleet::engine_moves::MovesMemory::default(),
            board_version: BoardVersion::starting(clock.epoch()),
            cell_pages: crate::fleet::cell_page::PageIndex::following(admin.store(), Arc::clone(&runners)),
            telemetry: TelemetryMemory::default(),
            driver: DriverMemory::default(),
            slot_sizes: SlotSizeMemory::default(),
            monitor: MonitorMemory::default(),
            incidents: IncidentMemory::default(),
            bench,
            bench_page: crate::benchmarks::sources::PageMemory::new(),
            alias_ids,
            own: own.clone(),
            admin,
            runners,
            paths,
            env,
            clock,
            commands,
        }))
    }

    /// This controller for a thread of its own; none only while the program ends.
    pub fn shared(&self) -> Option<Arc<Self>> {
        self.own.upgrade()
    }

    /// The controller's own config block; empty when its file is not there: it may not be, on a controller that runs no server of its own.
    pub fn parse_config(&self) -> Result<BuildFields, AppError> {
        match std::fs::read_to_string(&self.paths.start_script) {
            Ok(text) => ConfigText::parse(&text, "text", &self.paths.default_models_dir.to_string_lossy()),
            Err(_) => Ok(BuildFields::new()),
        }
    }

    /// The models folder a config says.
    pub fn models_dir_of(&self, config: &BuildFields) -> PathBuf {
        let said = config.get(Field::LLAMA_MODELS_DIR).filter(|said| rules::Coerce::truthy(Some(*said)));
        said.map_or_else(|| self.paths.default_models_dir.clone(), |said| self.env.expand(&rules::Coerce::text(Some(said))))
    }

    /// The models folder of the controller's own config: what a config that does not read leaves is the default.
    pub fn models_dir(&self) -> PathBuf {
        self.parse_config().map_or_else(|_| self.paths.default_models_dir.clone(), |config| self.models_dir_of(&config))
    }

    /// Epoch seconds.
    pub fn now(&self) -> f64 {
        self.clock.epoch()
    }

    /// Epoch seconds, whole.
    pub fn now_whole(&self) -> i64 {
        self.clock.epoch().trunc() as i64
    }

    /// The same, as an HTTP date takes it.
    pub fn now_seconds(&self) -> u64 {
        self.clock.epoch().max(0.0) as u64
    }

    /// `%Y%m%d-%H%M%S` of now.
    pub fn stamp(&self) -> String {
        Unreadable::stamp(self.now_whole())
    }

    /// The real hub's address, where no environment names one that stands in for it.
    pub const HUB: &'static str = "https://huggingface.co";

    /// What a test names to stand in for the internet: the controller asks it in place of every `https://` address (`HttpClient::outside_at`).
    pub const OUTSIDE: &'static str = "CARAVAN_OUTSIDE_URL";

    /// The hub's address: the real one, unless the environment names one that stands in for it. A test's and a stand's way to it: there is no other reason to set it.
    pub fn hub(&self) -> &str {
        self.env.get("CARAVAN_HUB_URL").unwrap_or(Self::HUB).trim_end_matches('/')
    }

    /// Who the request's cookie says it is.
    pub fn session_of(&self, h: &Exchange<'_>) -> Result<Option<SessionInfo>, AppError> {
        self.auth.validate_session(&h.cookie(AuthStore::SESSION_COOKIE), self.now())
    }

    /// The commit this controller runs, in its short form; "" when nothing says it. Read once: it cannot change under a running program.
    pub fn running_commit(&self) -> String {
        self.commit
            .get_or_init(|| {
                CheckoutCommit::of(
                    &self.paths.project_root,
                    true,
                    self.env.get(CheckoutCommit::BAKED_ENV),
                    self.commands.as_ref(),
                )
                .commit
            })
            .clone()
    }

    /// The release's own version (issue #44): the SEMVER file the delivery writes beside the code, bumped each release. Read once; a checkout with no SEMVER (a dev build) keeps the compiled base version, never a guessed number.
    pub fn running_version(&self) -> String {
        self.version
            .get_or_init(|| {
                let said = std::fs::read_to_string(self.paths.project_root.join("SEMVER"))
                    .map(|text| text.trim().to_string())
                    .unwrap_or_default(); // absent-ok: no SEMVER file is a dev build; it keeps the compiled base version.
                if Self::is_semver(&said) { said } else { crate::VERSION.to_string() }
            })
            .clone()
    }

    /// A release version of the shape major.minor.patch (issue #44); anything else is not a version and is not shown.
    fn is_semver(text: &str) -> bool {
        let parts: Vec<&str> = text.split('.').collect();
        parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    }
    /// The board was opened: what wakes the day's first check of the models.
    pub fn board_opened(&self) {
        // Its answer is for the routes that ask; a page is not held up by it.
        drop(ModelWatch::of(self).board_opened());
    }

    /// Starts the cell a finished move was bringing a model home for: `{hostId, port}`.
    pub fn start_cell(&self, start: &serde_json::Value) -> Result<(), AppError> {
        let mut asked = start.clone();
        rules::Coerce::put(&mut asked, "action", serde_json::json!("start"));
        crate::fleet::cell_ops::CellOps::of(self).action(&asked).map(drop)
    }

    /// The admin document on disk now, unless its file holds it already: what a process does on its way out (crate::leaving). Every other change goes there with the
    /// writer's next pass (`AdminStore::WRITE_EVERY`). A save that fails is said: the change holds in memory, and the next pass takes it.
    pub fn save_admin(&self) {
        drop(self.admin.save().inspect_err(|error| Log::line(&format!("admin state not saved: {error}"))));
    }

    /// The ports the fleet's cells hold: only a running cell holds one, the one its scout leased (Papyrus `caravan-scout-port-lease`).
    pub fn used_cell_ports(&self) -> std::collections::BTreeSet<i64> {
        crate::fleet::server_cells::ServerCells::of(self).held_ports()
    }

    /// A client's name, refused when another has it.
    pub fn clean_client_name(&self, name: &str, routes: &[serde_json::Value], own_id: Option<&str>) -> Result<String, AppError> {
        crate::cloud::consumers::ConsumerDesk::clean_name(Some(&serde_json::json!(name)), routes, own_id)
    }

    /// This machine's name.
    pub fn hostname(&self) -> String {
        os::Host::name()
    }

    /// The Hugging Face token; "" when none is saved.
    pub fn hf_token(&self) -> String {
        self.admin.read(|doc| rules::Coerce::text(doc.get("hfToken")))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod version_tests {
    use super::App;

    #[test]
    fn a_version_is_three_numbers() {
        assert!(App::is_semver("2.1.0"));
        assert!(App::is_semver("2.1.10"));
        assert!(App::is_semver("10.20.30"));
        assert!(!App::is_semver(""));
        assert!(!App::is_semver("2.1"));
        assert!(!App::is_semver("2.1.x"));
        assert!(!App::is_semver("v2.1.0"));
        assert!(!App::is_semver("2.1.0.4"));
        assert!(!App::is_semver("$Format:%h$"));
    }
}
