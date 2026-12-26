//! What the controller does before it listens. A step that fails says so and the rest go on: the board that opens says what it found, and a controller that does not start says nothing.

use crate::app::App;
use crate::cloud::board_providers::ProviderDesk;
use crate::cloud::consumers::ConsumerDesk;
use crate::cloud::data::CloudData;
use crate::cloud::entry_move::EntryMove;
use crate::cloud::pool_ports::PoolPortsRetired;
use crate::cloud::pools::PoolDesk;
use crate::common::entry::{BuiltinClient, EntryDoor};
use crate::data_tree::DataTree;
use crate::domain::aliases::AliasIdsMove;
use crate::domain::launch_sets_migration::LaunchSetsMigration;
use crate::fleet::{
    default_cells_retired::DefaultCellsRetired, gpu_driver::DriverWatch, host_power::HostPower, launch_lines::LaunchLines,
    listen_address_retired::ListenAddressRetired, listening::Listening, machine_rows::MachineRows, on_demand::OnDemandGroups,
    on_demand::OnDemandSwitch, remote_cells::RemoteCells, reports::FleetReads,
};
use crate::models::model_list::ModelList;
use crate::models::moves::runner::MoveRunner;
use crate::monitoring::MonitorSampler;
use crate::proxies::client_ids::ClientIdsGiven;
use crate::proxies::config::ProxiesConfig;
use crate::proxies::dsl::RouterDsl;
use crate::proxies::entry_settings::EntrySettings;
use crate::proxies::made_up_addresses_retired::MadeUpAddressesRetired;
use crate::proxies::output_placeholder_retired::OutputPlaceholderRetired;
use crate::proxies::queue_thresholds::QueueThresholds;
use crate::proxies::routing_retired::RoutingRetired;
use crate::proxies::service::Services;
use crate::release_watch::ReleaseWatch;
use crate::store::admin::AdminStore;
use crate::topology::watch::BoardWatch;
use crate::topology::{RouterOutputs, TopologyState};
use plumbing::{Log, Ticking};
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

/// The start.
pub struct Startup {
    app: Arc<App>,
}

impl Startup {
    /// A start of this controller.
    pub fn of(app: &Arc<App>) -> Self {
        Self { app: Arc::clone(app) }
    }

    /// Everything before the board is served. `board` is its socket, handed to a new release started in this process's place. `Err` is a
    /// controller that must not start.
    pub fn run(&self, board: Option<TcpListener>) -> Result<(), String> {
        let app = &self.app;
        if let Some(data_dir) = &app.paths.data_dir {
            let found = DataTree::new(data_dir).problem();
            if !found.is_empty() {
                return Err(format!("lama-caravan: will not start: {found}"));
            }
        }
        // Before the proxy starts: a proxy that read the records with their numbers and no ids would know no client, and one that read
        // the made-up output of a router with none would ask 127.0.0.1:8080 for its places before the step took it out (issue #114).
        self.client_ids();
        self.proxy_migrations();
        Services::of(app).start_proxy();
        self.migrations();
        self.builtin_clients();
        self.machine_rows();
        self.background();
        MoveRunner::of(app).resume();
        // Only then the release watch: a controller that never listened to its machines would vouch for what it did not hear.
        Listening::begin(app);
        ReleaseWatch::start(app, board);
        Ok(())
    }

    /// One migration: what it did goes to the log, and so does why it was skipped.
    fn step(what: &str, work: impl FnOnce() -> Result<Option<Value>, AppError>, said: impl FnOnce(&Value) -> String) {
        match work() {
            Ok(Some(done)) => Log::line(&said(&done)),
            Ok(None) => {}
            Err(error) => Log::line(&format!("{what} skipped ({})", error.message)),
        }
    }

    /// `", ".join(names)`, "none" for no name.
    fn joined(names: Option<&Value>) -> String {
        let listed: Vec<String> =
            names.and_then(Value::as_array).into_iter().flatten().map(|name| Coerce::str_of(Some(name))).collect();
        if listed.is_empty() { "none".to_string() } else { listed.join(", ") }
    }

    fn count(value: Option<&Value>) -> usize {
        // absent-ok: no list is no rows.
        value.and_then(Value::as_array).map_or(0, Vec::len)
    }

    /// Every client known by its record's id, its number gone (the owner, 2026-11-07): once, and said in the log with what each
    /// number became, so that a row of the old journal can be read by it.
    fn client_ids(&self) {
        let app = &*self.app;
        Self::step(
            "entry: giving the clients their ids",
            || ClientIdsGiven::migrate(app),
            |done| {
                let rows = |key: &str, shown: &dyn Fn(&Value) -> String| -> String {
                    let listed: Vec<String> = done.get(key).and_then(Value::as_array).into_iter().flatten().map(shown).collect();
                    if listed.is_empty() { "none".to_string() } else { listed.join(", ") }
                };
                let given = rows("given", &|row| {
                    format!(
                        "{} :{} → {}",
                        Coerce::text(row.get("label")),
                        Coerce::str_of(row.get("port")),
                        Coerce::text(row.get("id"))
                    )
                });
                let retired =
                    rows("retired", &|row| format!("{} :{}", Coerce::text(row.get("label")), Coerce::str_of(row.get("port"))));
                format!(
                    "entry: every client is known by its id, its number gone: {given}; routes of the old kind retired: {retired}"
                )
            },
        );
    }

    fn closed_ports(done: &Value) -> String {
        let rows = done.as_array().into_iter().flatten().map(|row| {
            let pool = Coerce::text(row.get("pool"));
            format!(":{} ({})", Coerce::str_of(row.get("port")), if pool.is_empty() { "no pool" } else { &pool })
        });
        rows.collect::<Vec<String>>().join(", ")
    }

    fn moved_clients(done: &Value) -> String {
        let clients: Vec<String> = done
            .get("clients")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|client| {
                let had = Coerce::text(client.get("had"));
                format!("{} had {}", Coerce::str_of(client.get("name")), if had.is_empty() { "nothing" } else { &had })
            })
            .collect();
        let sets: Vec<String> = done
            .get("sets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|set| {
                let pools: Vec<String> = set
                    .get("pools")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|pool| Coerce::str_of(Some(pool)))
                    .collect();
                format!("{} [{}]", Coerce::str_of(set.get("name")), pools.join(", "))
            })
            .collect();
        format!(
            "entry: every client sees every model now, the sets are gone — {}; sets: {}",
            if clients.is_empty() { "no clients".to_string() } else { clients.join(", ") },
            if sets.is_empty() { "none".to_string() } else { sets.join("; ") },
        )
    }

    fn migrations(&self) {
        let app = &*self.app;
        match CloudData::of(app).migrate_context_auto() {
            Ok(0) => {}
            Ok(stamped) => {
                Log::line(&format!("cloud: contextAuto stamped on {stamped} blocks that relied on the provider's figure"))
            }
            Err(error) => Log::line(&format!("cloud: contextAuto migration skipped ({})", error.message)),
        }
        self.pool_migrations();
        LaunchSetsMigration::at_start(app);
        crate::domain::engine_adds::EngineAdds::at_start(&app.admin, &app.runners, app.now_whole());
        Self::step(
            "cells: the models' default cells becoming presets",
            || DefaultCellsRetired::migrate(app),
            |done| {
                format!(
                    "cells: the models' default cells are presets of the launch builder now — gone, kept in defaultCellsRetired: {}; \
                     kept as the operator's cells: {}; pools that lost a cable: {}",
                    Self::joined(done.get("gone")),
                    Self::joined(done.get("kept")),
                    Self::joined(done.get("pools"))
                )
            },
        );
        Self::step(
            "cells: the cells' own listen address retired",
            || ListenAddressRetired::migrate(app),
            |done| {
                format!(
                    "cells: every cell listens on its machine's loopback now, behind its scout — HOST gone from: {}",
                    Self::joined(done.get("cells"))
                )
            },
        );
        crate::fleet::server_cells::KeptCells::of(app).version_waits(); // LaunchLines reads each build after all moves.
        Self::step("builds: moving onto their values", || LaunchLines::move_saved(app), LaunchLines::said);
        // Last: the moves above read an alias by the key the dictionary gave it (#651 step 7).
        Self::step("aliases: new IDs", || AliasIdsMove::at_start(app), AliasIdsMove::said);
    }

    /// What an older release left in the proxy's document and nothing writes any more: taken out before the proxy starts, so that its
    /// first reading of the file holds none of it.
    fn proxy_migrations(&self) {
        let app = &*self.app;
        Self::step("proxies: retiring routing rules", || RoutingRetired::migrate(app), RoutingRetired::line);
        Self::step(
            "entry: closing the pools' own ports",
            || PoolPortsRetired::migrate(app),
            |done| {
                format!(
                    "entry: pools' own ports closed, a client comes in through the entry with its key: {}",
                    Self::closed_ports(done)
                )
            },
        );
        Self::step(
            "proxies: retiring the made-up output of a router with none",
            || OutputPlaceholderRetired::migrate(app),
            |done| {
                format!(
                    "proxies: a router with no outputs is kept with none, not with a made-up «llama :8080» (issue #114) — gone from: {}",
                    Self::joined(done.get("routers"))
                )
            },
        );
        Self::step(
            "proxies: retiring the addresses nobody gave",
            || MadeUpAddressesRetired::migrate(app),
            MadeUpAddressesRetired::line,
        );
    }

    fn pool_migrations(&self) {
        let app = &*self.app;
        let pools = PoolDesk::of(app);
        Self::step(
            "cloud: rewriting the model blocks as pools",
            || pools.migrate(),
            |done| {
                format!(
                    "cloud: model blocks became pools: {}; dropped, unused: {}",
                    Self::joined(done.get("pools")),
                    Self::count(done.get("dropped"))
                )
            },
        );
        Self::step(
            "cloud: moving the steps' levels onto their models",
            || pools.migrate_rows(),
            |done| {
                format!(
                    "cloud: levels of {} step(s) moved onto {} model(s)",
                    Coerce::str_of(done.get("steps")),
                    Coerce::str_of(done.get("models"))
                )
            },
        );
        Self::step(
            "cloud: adding the rows' models to Routing",
            || pools.migrate_added(),
            |done| format!("cloud: {} model(s) the pools' rows name added to Routing", Coerce::str_of(done.get("models"))),
        );
        Self::step(
            "cloud: putting the providers on the main board",
            || ProviderDesk::of(app).migrate(),
            |done| format!("cloud: providers put on the main board: {}", Self::joined(done.get("providers"))),
        );
        Self::step(
            "entry: the move to clients without sets",
            || {
                let moved = ConsumerDesk::of(app).migrate()?;
                if moved.is_some() {
                    EntryMove::of(app).record(moved.as_ref());
                }
                Ok(moved)
            },
            Self::moved_clients,
        );
    }

    fn builtin_clients(&self) {
        let app = &*self.app;
        for (kind, ..) in BuiltinClient::KINDS {
            let open_entry = || EntrySettings::of(app).write(&json!({"port": EntryDoor::DEFAULT_PORT}));
            let what = format!("entry: making the built-in client {}", BuiltinClient::name(kind));
            Self::step(
                &what,
                || ConsumerDesk::of(app).ensure_builtin(Some(&open_entry), kind),
                |made| {
                    let entry = Coerce::str_of(made.get("entry"));
                    let refused = Coerce::text(made.get("entryRefused"));
                    let door = if Coerce::truthy(made.get("entry")) {
                        format!("; the entry opened on :{entry}")
                    } else if refused.is_empty() {
                        String::new()
                    } else {
                        format!("; the entry could not be opened ({refused})")
                    };
                    format!(
                        "entry: the built-in client {} made, id {}{door}",
                        Coerce::str_of(made.get("name")),
                        Coerce::str_of(made.get("routeId"))
                    )
                },
            );
        }
    }

    fn machine_rows(&self) {
        let app = &*self.app;
        let hosts = FleetReads::of(app).hosts();
        if let Err(error) = MachineRows::of(app).run(&hosts, &BTreeMap::new(), "at start") {
            Log::line(&format!("cloud: moving the pools' rows to the machines' models skipped ({})", error.message));
        }
    }

    /// The routes' fallback marks as the routes say them: written only when they moved — a change that changed nothing writes nothing.
    fn cloud_fallback(app: &App) {
        let marked = ProxiesConfig::of(app).change(|payload| {
            if let Some(routes) = payload.get_mut("routes").and_then(Value::as_array_mut) {
                RouterDsl::recompute_cloud_fallback(routes);
            }
            Ok(())
        });
        if let Err(error) = marked {
            Log::line(&format!("cloud: the fallback marks not saved ({})", error.message));
        }
    }

    fn thread(name: &str, work: impl FnOnce() + Send + 'static) {
        if let Err(error) = std::thread::Builder::new().name(name.to_string()).spawn(work) {
            Log::line(&format!("[{name}] not started: {error}"));
        }
    }

    fn background(&self) {
        let shared = |work: fn(&App)| {
            let app = Arc::clone(&self.app);
            move || work(&app)
        };
        Self::thread("models-folder", shared(|app| drop(ModelList::of(app).rows())));
        // The routers' outputs saved in line with the stores at the start, as the first read of the board did until issue #85: a read
        // writes nothing now, it only shows them so (`RouterOutputs::shown`).
        RouterOutputs::follow_soon(&self.app);
        RouterOutputs::watch(&self.app);
        // The board's first read counts the clients' calls over the whole journal: seconds over a month of it. Here, not under the operator's first look after a new version.
        Self::thread("board-warm", shared(|app| drop(TopologyState::of(app).state(false))));
        Self::said_if_refused("monitor-sampler", MonitorSampler::start_thread(&self.app));
        // The machines' histories take their samples on a tick of their own (`history_tick`, 2 s), never on a read of the board: until
        // issue #85 (2026-11-14) every read of /api/topology took one, each open tab made them run faster, and a read changed what the
        // next read said.
        let app = Arc::clone(&self.app);
        let tick = Duration::from_secs_f64(self.app.paths.history_tick);
        Ticking::in_background("histories", tick, move || RemoteCells::of(&app).sample_reports());
        // While a board is watched its tick (`board_tick`, 5 s) pulls the scouts' state; watched or not, it brings the routers' outputs in line with
        // what changed: a read writes nothing (issue #85).
        let app = Arc::clone(&self.app);
        let tick = Duration::from_secs_f64(self.app.paths.board_tick);
        Ticking::in_background("board-watch", tick, move || BoardWatch::pass(&app));
        Self::thread("cloud-fallback", shared(Self::cloud_fallback));
        let app = Arc::clone(&self.app);
        Ticking::in_background("queue-thresholds", Duration::from_secs(QueueThresholds::REFRESH_SECONDS), move || {
            QueueThresholds::of(&app).compute();
        });
        Ticking::in_background("memory-back", Duration::from_secs(60), os::Allocator::give_back);
        // The admin document's writer: what changed in these seconds goes to the file in one write, and a pass that finds only the
        // machines' figures changed writes nothing (issue #105).
        let app = Arc::clone(&self.app);
        Ticking::in_background("admin-save", AdminStore::WRITE_EVERY, move || {
            app.admin.save_if_touched();
        });
        Self::said_if_refused("gpu-driver-watch", DriverWatch::start_thread(&self.app));
        Self::said_if_refused("host-power-schedule", HostPower::start_thread(&self.app));
        OnDemandSwitch::watch(&self.app);
        crate::fleet::engine_moves::EngineMoves::watch(&self.app);
        OnDemandGroups::watch_joins(&self.app);
    }

    fn said_if_refused(name: &str, started: std::io::Result<()>) {
        if let Err(error) = started {
            Log::line(&format!("[{name}] not started: {error}"));
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{TestApp, TestFolder};

    #[test]
    fn the_start_takes_the_made_up_output_out_of_the_proxy_s_document() {
        let folder = TestFolder::new("startup-proxy-migrations");
        let app = TestApp::over(&folder.path, &[]);
        std::fs::create_dir_all(app.proxies.path().parent().unwrap()).unwrap();
        let somebody_s = json!({"id": "eng:a", "upstreamType": "engine", "upstreamModel": "m", "upstreamHost": "10.0.0.5", "upstreamPort": 11434});
        let routers = json!([
            {"id": "router:default", "outputs": [OutputPlaceholderRetired::stored()]},
            {"id": "r-other", "outputs": [somebody_s]},
        ]);
        let hotel = json!({"id": "client-hotel", "label": "hotel", "kind": "consumer", "apiKey": "lcv1_hotel", "upstreamHost": "127.0.0.1", "upstreamPort": 8080});
        std::fs::write(app.proxies.path(), json!({"routes": [hotel], "routers": routers}).to_string()).unwrap();
        Startup::of(&app).proxy_migrations();
        let stored = ProxiesConfig::of(&app).read_payload();
        let outputs: Vec<Value> = stored["routers"].as_array().unwrap().iter().map(|router| router["outputs"].clone()).collect();
        assert_eq!(outputs[0], json!([]), "the start's steps on the proxy's document take the made-up output out (issue #114)");
        assert_eq!(outputs[1][0]["id"], json!("eng:a"), "negative: an output something stands behind stays");
        let client = &stored["routes"][0];
        assert_eq!(
            (client.get("upstreamHost"), client.get("upstreamPort"), client["apiKey"].clone()),
            (None, None, json!("lcv1_hotel")),
            "and the client's record loses the 127.0.0.1:8080 it was given, its key kept (issue #126)"
        );
    }

    #[test]
    fn old_router_fields_leave_once_before_the_proxy_starts() {
        use std::os::unix::fs::MetadataExt;
        let folder = TestFolder::new("old-router-start");
        let app = TestApp::over(&folder.path, &[]);
        let path = app.proxies.path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let output = RouterDsl::output(&json!({"id":"cb:p","upstreamType":"cloud","providerId":"p"})).unwrap();
        let clean = json!({"id":"router:default","name":"Garden","outputs":[output]});
        let mut old = clean.clone();
        old["inputs"] = json!([]);
        old["rules"] = json!({"default":"cb:p","dormantDefault":"mm:gone"});
        old["graph"] = json!({"nodes":[{"type":"onError","id":"n"}],"edges":[{"from":"rule:n","to":"out:cb:p"}]});
        std::fs::write(path, json!({"routers":[old],"routes":[]}).to_string()).unwrap();
        let start = || Startup::of(&app).proxy_migrations();
        start();
        let held = || (std::fs::metadata(path).unwrap().ino(), std::fs::read(path).unwrap());
        let first = held();
        assert_eq!(app.proxies.payload(Value::Null)["routers"], json!([clean]));
        start();
        start();
        assert_eq!(first, held());
        std::fs::write(path, "{,").unwrap();
        let broken = held();
        start();
        assert_eq!(held(), broken);
    }
}
