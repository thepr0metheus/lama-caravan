//! The board's picture of the fleet.

pub mod assignments;
pub mod board_proxy;
mod card_names;
pub mod changes;
pub mod nodes;
pub mod server;
mod unread;
pub mod version;
pub mod watch;
pub mod windows;
mod written;

use crate::app::App;
use crate::board_layout::{ClientOrder, ServerOrder};
use crate::cloud::api::CloudApi;
use crate::cloud::board_providers::ProviderDesk;
use crate::cloud::data::CloudData;
use crate::cloud::entry_move::EntryMove;
use crate::cloud::next_row::NextRow;
use crate::cloud::pools::PoolDesk;
use crate::common::cloud_file::AccountModelJobs;
use crate::domain::build_fields::BuildFields;
use crate::domain::engine_gate::EngineGate;
use crate::fleet::engine_outputs::EngineOutputs;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::on_demand::OnDemandSwitch;
use crate::fleet::ram_plan::peak::PeakWarning;
use crate::fleet::reports::FleetReads;
use crate::fleet::server_cells::ServerCells;
use crate::models::model_list::ModelList;
use crate::models::notes::{ModelNotes, ModelRatings};
use crate::proxies::as_consumer::AsConsumer;
use crate::proxies::config::{ProxiesConfig, ProxyRevisions};
use crate::proxies::dsl::RouterDsl;
use crate::proxies::entry_settings::{ConsumerAddress, PortDoor};
use crate::proxies::stats::ProxyStats;
use crate::store::topology::Topology;
use assignments::Assignments;
use board_proxy::BoardProxies;
use nodes::TopologyNodes;
use rules::{AppError, Coerce, EntryModels, ModelKind, Pool};
use serde_json::{Map, Value, json};
use server::{FleetCells, TopologyServer};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use unread::UnreadLists;
use windows::PoolWindows;
pub use written::WrittenOutputs;

/// What the routers' outputs follow: the engines', the machines' models and the pools', as the board knows them now.
struct OutputSources {
    engines: Vec<Value>,
    machines: Vec<Value>,
    /// None while nobody has read their file: each router keeps the pools it holds.
    pools: Option<Vec<Value>>,
    /// The marks of the on-demand groups the machines' outputs carry.
    marks: BTreeMap<String, Value>,
}

impl OutputSources {
    fn of(app: &App, server_obj: &Value, hosts: &[Value], pools: Option<&Value>) -> Self {
        let engines = EngineOutputs::of(app).outputs(hosts);
        // An assembly of an on-demand group carries its group's mark (issue #302): what the proxy holds its requests by.
        let marks = OnDemandSwitch::of(app).marks();
        let machines = OnDemandSwitch::marked(&marks, MachineOutputs::outputs(hosts, server_obj, &app.runners));
        Self { engines, machines, pools: pools.map(|pools| Coerce::list(Some(pools))), marks }
    }

    /// The routers of `proxy_config` with their outputs rewritten from these, when that changes them; `None` when they say so already.
    fn rewrite(&self, proxy_config: &Value) -> Result<Option<Value>, AppError> {
        let mut routers = Coerce::list(proxy_config.get("routers"));
        let changed = ProxiesConfig::sync_router_outputs(&mut routers, self.pools.as_deref(), &self.engines, &self.machines)?;
        Ok(changed.then_some(Value::Array(routers)))
    }
}

/// The routers' outputs, rewritten from what the board knows now.
pub struct RouterOutputs;

impl RouterOutputs {
    /// The pools the outputs follow; none while nobody has read their file, which is no list without pools (`ProxiesConfig::sync_router_outputs`).
    fn pools(app: &App) -> Result<Option<Value>, AppError> {
        CloudData::of(app).known().ok().map(|_| PoolDesk::of(app).state()).transpose()
    }

    /// `proxy_config`'s routers with their outputs as they follow the board now, for a read: nothing is written (issue #85). A write,
    /// a report and the tick of a watched board save them so (`follow`).
    ///
    /// Pools nobody has read are shown as the routers hold them, and there are none with the clients' file not read either: what the machines run is
    /// known from their scouts, and is shown all the same (issue #769).
    pub fn shown(app: &App, proxy_config: &mut Value, server_obj: &Value, hosts: &[Value]) -> Result<(), AppError> {
        let pools = Self::pools(app)?;
        if let Some(routers) = OutputSources::of(app, server_obj, hosts, pools.as_ref()).rewrite(proxy_config)? {
            Coerce::put(proxy_config, "routers", routers);
        }
        Ok(())
    }

    /// The routers' outputs rewritten from what the board knows now, and written when they changed. In one change of the document: the
    /// routers rewritten are the file's own in the writers' turn, not a copy read before it — a router saved in the meantime was written
    /// over and lost (issue #107). What they follow is read before the change.
    pub fn sync(app: &App, cells: &FleetCells, hosts: &[Value], pools: Option<&Value>) -> Result<(), AppError> {
        let sources = OutputSources::of(app, &cells.state, hosts, pools);
        let config = ProxiesConfig::of(app);
        let edit = |payload: &mut Value| {
            if let Some(routers) = sources.rewrite(&config.load_from(payload)?)? {
                Coerce::put(payload, "routers", routers);
            }
            Ok(())
        };
        // Said in the writers' turn: of two writes at once, the marks kept are those of the later one (#755), and so are the models that had not said what
        // they are. And said once the file holds them: a write that was refused counted as made (#769).
        config.change_then(edit, |()| app.outputs.wrote(sources.marks.clone(), &cells.unsaid, app.now()))
    }

    /// Whether the clients' file holds the outputs last written, the marks in them too, and would take others: who stops or starts a model by its mark
    /// waits until it does.
    pub fn stand(app: &App) -> bool {
        if app.proxies.look().unread.is_some() {
            app.outputs.owe(app.now());
        }
        app.outputs.stand()
    }

    /// The rewrite from the stores alone, written when the outputs changed. A read of the board never writes it (issue #85): it shows
    /// the outputs rewritten (`shown`), and a write that shows the board saves them first (`Asked::send_with_board`), a report that
    /// changed what its cells do and the controller's start save them on a thread of their own (`follow_soon`), and whatever else they are
    /// made of is followed by a tick once it changed (`BoardWatch::pass`).
    ///
    /// One that did not come about is owed, and made good by nobody's help (`watch`): a model started while a file did not read was refused after it was
    /// repaired, until somebody opened the board (issue #769).
    ///
    /// What a model takes it says itself, and one that is silent or loads says nothing: the outputs are written without it, and made again by the tick
    /// until it has said, after a pause that grows with its silence (`WrittenOutputs::unsaid`).
    pub fn follow(app: &App) {
        // A slow model can hold up the first reading past the next write. Take turns from the
        // first read through publication, separately from the document and the published marks.
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("RouterOutputs::follow");
        let _turn = app.outputs.following.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let cells = TopologyServer::of(app).cells();
        let hosts = FleetReads::of(app).hosts();
        let pools_read = app.cloud_file.look().unread.is_none();
        let written = Self::pools(app).and_then(|pools| Self::sync(app, &cells, &hosts, pools.as_ref()));
        match written {
            // Of a file that does not read its own follower tells the journal, once.
            Err(_) if app.proxies.look().unread.is_some() => app.outputs.owe(app.now()),
            Err(why) => app.outputs.failed(app.now(), &why.message),
            Ok(()) if !pools_read => app.outputs.owe_pools(),
            Ok(()) => {}
        }
    }

    /// The rewrite that is owed, made as soon as the files it goes by read: a look at them a second, on a thread of its own.
    pub fn watch(app: &Arc<App>) {
        let app = Arc::clone(app);
        plumbing::Ticking::in_background("outputs", Duration::from_secs(1), move || Self::make_good(&app));
    }

    /// One look of `watch`.
    pub(crate) fn make_good(app: &App) {
        let pools_read = app.cloud_file.look().unread.is_none();
        if !pools_read {
            app.outputs.owe_pools();
        }
        // Whether the clients' file reads is asked here too: repaired with nothing to write meanwhile, it may hold the outputs of an hour ago.
        Self::stand(app);
        if app.proxies.look().unread.is_none() && app.outputs.due(app.now(), pools_read) {
            Self::follow(app);
        }
    }

    /// The rewrite started on a thread of its own, or once more after the one in flight (`App::cells_follow`); whether a thread
    /// started.
    pub fn follow_soon(app: &Arc<App>) -> bool {
        app.cells_follow.kick(app, |app| &app.cells_follow, Self::follow)
    }
}

/// What the operator wrote on the board.
struct BoardWords {
    assignments: Map<String, Value>,
    aliases: Map<String, Value>,
    layout: Map<String, Value>,
    ratings: Map<String, Value>,
    cell_notes: Map<String, Value>,
    cell_model_notes: Map<String, Value>,
}

/// What the board reads in one call.
pub struct TopologyState<'app> {
    app: &'app App,
}

impl<'app> TopologyState<'app> {
    /// The reading of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The window a pool states to its clients, and what its rows do together, on every pool.
    fn annotate_pools(&self, pools: &mut Value, proxy_config: &Value, data: &Value) {
        let windows = PoolWindows::of(self.app, proxy_config);
        for pool in pools.as_array_mut().into_iter().flatten().filter(|pool| pool.is_object()) {
            let window = windows.window(pool);
            Coerce::put(pool, "window", json!(window));
        }
        let jobs = AccountModelJobs::new(data);
        let reading = rules::CloudAccounts::read(data.get("accounts"));
        let outputs = rules::RouterOutputs::read(proxy_config.get("routers"));
        let said = rules::AccountModelJobs::read(Some(&jobs.stored()));
        for pool in pools.as_array_mut().into_iter().flatten().filter(|pool| pool.is_object()) {
            let kind = Pool::read_one(pool).and_then(|read| ModelKind::of_pool(&read, &reading, &outputs, &said));
            Coerce::put(pool, "kind", kind.map_or(Value::Null, |kind| kind.state()));
        }
    }

    fn entry_reading(models: Option<&EntryModels>) -> (Value, Value, Value) {
        match models {
            Some(models) => {
                (json!(models.names(&rules::ClientDeny::default())), models.choices(), Value::Array(models.catalog()))
            }
            None => (Value::Null, Value::Null, Value::Null),
        }
    }

    /// The cells of the fleet as the board reads them (`TopologyServer::state`), each row naming the cell of its machine it repeats
    /// (`TopologyServer::mark_repeats`, issue #110, #122).
    fn fleet_rows(&self) -> Result<Value, AppError> {
        let mut server_obj = TopologyServer::of(self.app).state();
        TopologyServer::mark_repeats(&mut server_obj, &ServerCells::of(self.app).repeated_assemblies()?);
        PeakWarning::mark_rows(self.app, &mut server_obj);
        Ok(server_obj)
    }

    /// The controller's machine as the board shows it: its cells are on their machines, in `nodes[].servers` — `llamaServers` carried
    /// every one of them a second time (issue #85: 209 KB a read on the live board). The rows stay the readings' own.
    fn shown_server(server_obj: &Value) -> Map<String, Value> {
        let fields = server_obj.as_object().into_iter().flatten();
        fields.filter(|(key, _)| *key != "llamaServers").map(|(key, said)| (key.clone(), said.clone())).collect()
    }

    /// The picture with its moment and its version (`BoardVersion`, issue #85): the moment is not counted, so the same picture keeps its
    /// version while time passes.
    fn stamped(&self, mut out: Value) -> Value {
        Coerce::put(&mut out, "time", json!(self.app.now_whole()));
        let version = self.app.board_version.of(&out);
        Coerce::put(&mut out, "stateVersion", json!(version));
        out
    }

    /// The machines of the picture, each with the engines it does not offer a new assembly (`EngineGate`, #760): the form's runner tabs and
    /// the machine's launch builder read it.
    fn gated(&self, mut hosts: Vec<Value>) -> Vec<Value> {
        self.app.admin.read(|doc| EngineGate::annotate(doc, &self.app.runners, &mut hosts));
        hosts
    }

    /// The whole picture.
    pub fn state(&self, refresh_hosts: bool) -> Result<Value, AppError> {
        // A board is watched: its tick keeps the scouts' reports fresh while one is, and the routers' outputs always (`BoardWatch`). A read writes
        // nothing itself (issue #85): it pulled every scout and saved the routers' outputs, so each open tab made the fleet report faster.
        if refresh_hosts {
            self.app.board_watch.seen(self.app.now());
        }
        // Asked before the first of the files is read: one repaired in between is known to the next picture.
        let known = UnreadLists::all_known(self.app);
        let config = self.app.parse_config()?;
        let proxies_config = ProxiesConfig::of(self.app);
        let reading = proxies_config.read_payload();
        let revisions = ProxyRevisions::of(&reading);
        let mut proxy_config = proxies_config.load_from(&reading)?;
        let policy = proxy_config
            .get("policy")
            .filter(|said| Coerce::truthy(Some(*said)))
            .cloned()
            .unwrap_or_else(|| RouterDsl::policy(None));
        let door = PortDoor::open(self.app);
        let address = ConsumerAddress::new(&proxy_config, &self.app.paths.topology_server_ip, door);
        let board = BoardProxies::of(self.app);
        let mut proxies = board.rows(&proxy_config, &address);
        let server_obj = self.fleet_rows()?;
        let reads = FleetReads::of(self.app);
        let hosts = self.gated(reads.hosts());
        // The outputs as they follow the board now, what the next write, report or tick saves; a rewrite that fails shows them as stored.
        drop(RouterOutputs::shown(self.app, &mut proxy_config, &server_obj, &hosts));
        let live = known.then(|| CloudData::of(self.app).live_models(proxy_config.get("routers")));
        board.annotate_consumers(&mut proxies, live.as_ref());
        let cloud_part = self.cloud_part(&proxy_config, live.as_ref(), &hosts)?;
        board.annotate_tallies(&mut proxies);
        board.annotate_route_windows(&mut proxies, &proxy_config, &server_obj);
        let words = self.board_words(&config);
        let mut out = json!({
            "server": Self::shown_server(&server_obj),
            "hostSuspects": TopologyNodes::host_suspects(&hosts),
            "nodes": TopologyNodes::of(self.app).rows(&server_obj, &hosts),
            "proxies": proxies,
            "cellPortRange": {"from": self.app.paths.cell_ports.base, "to": self.app.paths.cell_ports.upper, "proxyBase": self.app.paths.proxy_ports.base},
            "modelsStamp": ModelList::of(self.app).current().1,
            "routers": BoardProxies::slot_groups(proxy_config.get("routers")),
            "proxyRevisions": revisions,
            "proxyPolicy": policy,
            "effectiveSlots": policy.get("maxSlots").filter(|said| Coerce::truthy(Some(*said))).and_then(Coerce::int).unwrap_or(1),
            "hosts": hosts,
            "clients": reads.clients(),
            "assignments": Assignments::at_current_address(&words.assignments, &address, &self.app.paths.topology_server_ip),
            "entry": address.entry(),
            "clientProbes": AsConsumer::probes(),
            "portsReachable": door,
            "embeddingsCalledAt": ProxyStats::of(self.app).embeddings_last_called(7),
            "cellNotes": words.cell_notes,
            "modelRatings": words.ratings,
            "cellModelNotes": words.cell_model_notes,
            "clientAliases": words.aliases,
            "layout": words.layout,
        });
        Coerce::extend(&mut out, &cloud_part);
        Ok(self.stamped(out))
    }

    /// The accounts, the pools and what a client may be offered of them, for the board's answer, and which of the board's lists did not read. `live` is None
    /// while nobody knows what is offered (`UnreadLists::all_known`): the answer then says so, for a list worked out without a file is another list.
    fn cloud_part(&self, proxy_config: &Value, live: Option<&EntryModels>, hosts: &[Value]) -> Result<Value, AppError> {
        let cloud = CloudData::of(self.app);
        let desk = PoolDesk::of(self.app);
        let mut cloud_accounts = cloud.accounts_state();
        let mut pools = desk.state()?;
        let entry_move = live.and_then(|live| EntryMove::of(self.app).state(live));
        let data = cloud.load();
        self.annotate_pools(&mut pools, proxy_config, &data);
        let health = CloudApi::of(self.app).annotate_topology(
            cloud_accounts.as_array_mut().map_or(&mut [], Vec::as_mut_slice),
            pools.as_array_mut().map_or(&mut [], Vec::as_mut_slice),
        );
        let runtime = desk.runtime(&pools, &NextRow::of(self.app, proxy_config.get("routers"), hosts));
        let (entry_names, deny_choices, live_catalog) = Self::entry_reading(live);
        let mut part = json!({
            "cloudAccounts": cloud_accounts,
            "pools": pools,
            "entryModels": entry_names,
            "denyChoices": deny_choices,
            "liveCatalog": live_catalog,
            "entryMove": entry_move,
            "poolsRuntime": runtime,
            // The reader block's row (`top.reader`, static/js/reader-block.js), from the reading the rest of this answer reads.
            "reader": live.map(PoolDesk::reader),
            "modelLevels": desk.model_levels(),
            "addedModels": desk.added_models(),
            "modelJobs": desk.model_jobs(),
            "boardProviders": ProviderDesk::of(self.app).state(),
            "cloudApiHealth": health,
            "cloudProviderPresets": self.app.presets.public(),
        });
        if let Some(unread) = UnreadLists::of(self.app) {
            Coerce::put(&mut part, UnreadLists::PART, unread);
        }
        Ok(part)
    }

    /// What the operator wrote on the board: who is bound to what, the names, the notes, the order of the cards.
    fn board_words(&self, config: &BuildFields) -> BoardWords {
        let (slots, assignments, aliases, layout_doc, ratings, mut notes) = self.app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            let slots = topology.slots().clone();
            let assignments = topology.assignments().clone();
            let aliases = topology.aliases().clone();
            let layout = topology.raw().get("layout").cloned();
            let ratings = ModelRatings::new(topology.model_ratings()).all();
            let notes = topology.model_notes().clone();
            (slots, assignments, aliases, layout, ratings, notes)
        });
        let cell_notes: Map<String, Value> = slots
            .iter()
            .filter(|(_, slot)| slot.is_object() && !Coerce::stripped(slot.get("note")).is_empty())
            .map(|(key, slot)| (key.clone(), json!(Coerce::text(slot.get("note")))))
            .collect();
        let cell_models: Vec<(String, String)> = slots
            .iter()
            .filter(|(_, slot)| slot.is_object())
            .map(|(key, slot)| (key.clone(), crate::fleet::machine_cells::SlotModel::path(self.app, slot)))
            .collect();
        let models_dir = self.app.models_dir_of(config);
        let cell_model_notes = ModelNotes::new(&mut notes, 0).for_cells(&cell_models, &models_dir.to_string_lossy());
        let mut layout = ServerOrder::layout_of(layout_doc.as_ref());
        for (key, said) in ClientOrder::layout_of(layout_doc.as_ref()) {
            layout.insert(key, said);
        }
        BoardWords { assignments, aliases, layout, ratings, cell_notes, cell_model_notes }
    }
}
