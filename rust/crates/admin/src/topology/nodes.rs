//! The machines as the board's cards draw them.

use super::card_names::CardNames;
use crate::app::App;
use crate::domain::before_inventory::VersionlessCells;
use crate::domain::driver_outlook::DriverOutlook;
use crate::domain::engine::GpuOwners;
use crate::domain::engine_choices::EngineChoices;
use crate::domain::host::HostRecord;
use crate::fleet::controller_machine::ControllerMachine;
use crate::fleet::engine_outputs::EngineOutputs;
use crate::fleet::host_power::HostPower;
use crate::fleet::load_failures::LoadFailures;
use crate::fleet::machine_cells::SlotModel;
use crate::fleet::machine_runs::MachineRuns;
use crate::fleet::remote_cells::RemoteCells;
use crate::models::model_list::ModelList;
use crate::store::topology::Topology;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Which process holds what on which card, as a machine's report says.
#[derive(Default)]
struct GpuHolders {
    indexes: BTreeMap<i64, BTreeSet<i64>>,
    memory: BTreeMap<(i64, i64), f64>,
    names: BTreeMap<i64, String>,
}

impl GpuHolders {
    fn read(gpus: &[Value], compute_apps: Option<&Value>) -> Self {
        let uuid_to_index: BTreeMap<String, Option<i64>> = gpus
            .iter()
            .filter(|gpu| Coerce::truthy(gpu.get("uuid")))
            .map(|gpu| (Coerce::str_of(gpu.get("uuid")), gpu.get("index").and_then(Value::as_i64)))
            .collect();
        let mut out = Self::default();
        for app in compute_apps.and_then(Value::as_array).into_iter().flatten() {
            let Some(index) = uuid_to_index.get(&Coerce::str_of(app.get("gpuUuid"))).copied().flatten() else {
                continue;
            };
            let Some(pid) = app.get("pid").and_then(Value::as_i64) else {
                continue;
            };
            out.indexes.entry(pid).or_default().insert(index);
            // absent-ok: `app.get("usedMiB", 0)`: what a process is not said to hold is nothing.
            out.memory.insert((pid, index), app.get("usedMiB").and_then(Value::as_f64).unwrap_or(0.0));
            out.names.insert(pid, Coerce::text(app.get("name")));
        }
        out
    }

    /// What these processes hold on each of these cards.
    fn memory_of(&self, pids: &BTreeSet<i64>, indexes: &BTreeSet<i64>) -> Map<String, Value> {
        indexes
            .iter()
            .map(|index| {
                // absent-ok: a process the card does not list holds none of it.
                let sum: f64 = pids.iter().map(|pid| self.memory.get(&(*pid, *index)).copied().unwrap_or(0.0)).sum();
                (index.to_string(), if sum.fract() == 0.0 { json!(sum as i64) } else { json!(sum) })
            })
            .collect()
    }

    /// `(the fleet's MiB on this card, the others', the others by process)`.
    fn split_on(&self, index: Option<i64>, fleet_pids: &BTreeSet<i64>) -> (f64, f64, Vec<(i64, f64, String)>) {
        let (mut fleet, mut others, mut foreign) = (0.0, 0.0, Vec::new());
        for ((pid, at), mib) in &self.memory {
            if Some(*at) != index {
                continue;
            }
            if fleet_pids.contains(pid) {
                fleet += mib;
            } else {
                others += mib;
                // absent-ok: a process that names itself nothing is listed by its number.
                foreign.push((*pid, *mib, self.names.get(pid).cloned().unwrap_or_default()));
            }
        }
        (fleet, others, foreign)
    }
}

/// The machines' cards.
pub struct TopologyNodes<'app> {
    app: &'app App,
}

impl<'app> TopologyNodes<'app> {
    /// The cards of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    pub(crate) fn pids_of(server: &Value) -> BTreeSet<i64> {
        let own = server.get("pid").and_then(Value::as_i64).filter(|pid| *pid != 0);
        let more =
            server.get("pids").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).filter(|pid| *pid != 0);
        own.into_iter().chain(more).collect()
    }

    /// Which server stands on which card, many to many, and what the card is called; and, when the machine's figures are `measured`, what
    /// the fleet's cells and everyone else hold on each card. A machine waiting for its first report since the controller started has no
    /// figure yet (issue #105: the file keeps none): its cards say nothing of what they hold — absence named, not a 0 a page would draw
    /// as an empty card.
    fn bind_servers(
        gpus: &mut [Value],
        compute_apps: Option<&Value>,
        servers: &mut [Value],
        engines: Option<&Value>,
        measured: bool,
    ) {
        let holders = GpuHolders::read(gpus, compute_apps);
        let mut gpu_ports: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        let mut fleet_pids = BTreeSet::new();
        let names = CardNames::of(gpus);
        for server in servers.iter_mut() {
            let pids = Self::pids_of(server);
            fleet_pids.extend(pids.iter().copied());
            let mut indexes: BTreeSet<i64> =
                pids.iter().flat_map(|pid| holders.indexes.get(pid).into_iter().flatten().copied()).collect();
            if indexes.is_empty() {
                indexes =
                    server.get("gpuIndexes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect();
            }
            let mem = if pids.is_empty() { Map::new() } else { holders.memory_of(&pids, &indexes) };
            // A build at work is on the cards of its processes, and on none of them it works in the machine's memory (#653). Any other row
            // keeps the card its start goes to: one on its way holds nothing yet, and a machine not heard says nothing of its cards.
            let works = measured && server.get("phase").and_then(Value::as_str) == Some("running");
            if works || !indexes.is_empty() {
                let cards: Vec<u32> = indexes.iter().filter_map(|index| u32::try_from(*index).ok()).collect();
                Coerce::put(server, "gpuName", json!(names.of_cards(&cards)));
            }
            Coerce::put(server, "gpuIndexes", json!(indexes));
            Coerce::put(server, "gpuMem", Value::Object(mem));
            if let Some(port) = server.get("port").and_then(Value::as_i64) {
                for index in &indexes {
                    gpu_ports.entry(*index).or_default().insert(port);
                }
            }
        }
        let engine_rows = engines.and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let owners = GpuOwners::new(engine_rows);
        for gpu in gpus.iter_mut() {
            let index = gpu.get("index").and_then(Value::as_i64);
            let ports: Vec<i64> = index.and_then(|index| gpu_ports.get(&index)).into_iter().flatten().copied().collect();
            Coerce::put(gpu, "serverPorts", json!(ports));
            if !measured {
                continue;
            }
            let (fleet, others, foreign) = holders.split_on(index, &fleet_pids);
            Coerce::put(gpu, "fleetUsedMiB", json!(fleet.round() as i64));
            Coerce::put(gpu, "nonFleetUsedMiB", json!(others.round() as i64));
            Coerce::put(gpu, "outside", json!(owners.split(&foreign)));
        }
    }

    /// The host-centric view.
    pub fn rows(&self, server_obj: &Value, hosts: &[Value]) -> Vec<Value> {
        let mut remote_by_host: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for server in server_obj.get("llamaServers").and_then(Value::as_array).into_iter().flatten() {
            if Coerce::truthy(server.get("isRemote")) && Coerce::truthy(server.get("clientId")) {
                remote_by_host.entry(Coerce::str_of(server.get("clientId"))).or_default().push(server.clone());
            }
        }
        let schedules = HostPower::of(self.app).schedules();
        let library = ModelList::of(self.app).rows();
        let loads = LoadFailures::new(&self.app.runners, Some(library.as_slice()), self.app.now_whole());
        hosts
            .iter()
            .map(|host| {
                // absent-ok: a machine with no cells has none.
                let servers = remote_by_host.remove(&Coerce::text(host.get("id"))).unwrap_or_default();
                self.row_of(host, servers, &schedules, &loads)
            })
            .collect()
    }

    /// The histories as their tick took them (RemoteCells::sample_reports): a read takes no sample of its own (issue #85). A cell whose
    /// history measured no speed has none to draw; the processor's history went too: nothing on the page drew it.
    fn with_histories(&self, id: &str, gpus: &mut [Value], servers: &mut [Value]) {
        let remote = RemoteCells::of(self.app);
        for gpu in gpus.iter_mut() {
            if let Some(index) = gpu.get("index").and_then(Coerce::int) {
                Coerce::put(gpu, "history", Value::Array(remote.gpu_history(id, index)));
            }
        }
        for server in servers.iter_mut() {
            match remote.tps_history(id, &Coerce::text(server.get("cellId"))) {
                Some(history) => Coerce::put(server, "tpsHistory", Value::Array(history)),
                None => drop(server.as_object_mut().and_then(|row| row.remove("tpsHistory"))),
            }
        }
    }

    fn row_of(&self, host: &Value, mut servers: Vec<Value>, schedules: &Map<String, Value>, loads: &LoadFailures<'_>) -> Value {
        let id = Coerce::text(host.get("id"));
        let rows = host.get("gpus").and_then(Value::as_array).into_iter().flatten();
        let mut gpus: Vec<Value> = rows.filter(|gpu| Coerce::truthy(gpu.get("name"))).cloned().collect();
        for gpu in &mut gpus {
            let index = gpu.get("index").filter(|index| !index.is_null()).and_then(Coerce::int);
            Coerce::put(gpu, "index", json!(index));
        }
        // A machine's cells stand in the order they were made, which a run's port does not change; a cell the board keeps no record of
        // comes after them, by its name.
        let made: Vec<String> = self.app.admin.change(|doc| Topology::of(doc).slots().keys().cloned().collect());
        servers.sort_by_key(|server| {
            let cell = Coerce::text(server.get("cellId"));
            (made.iter().position(|id| *id == cell).unwrap_or(made.len()), cell) // absent-ok: a cell of no record sorts after the kept ones
        });
        let brief = HostRecord::brief(host);
        let measured = !Coerce::truthy(brief.get("waiting"));
        Self::bind_servers(&mut gpus, host.get("computeApps"), &mut servers, host.get("engines"), measured);
        self.with_histories(&id, &mut gpus, &mut servers);
        let cpu = host.get("cpu").filter(|said| Coerce::truthy(Some(*said))).cloned().unwrap_or_else(|| json!({}));
        let word =
            |key: &str, otherwise: Value| host.get(key).filter(|said| Coerce::truthy(Some(*said))).cloned().unwrap_or(otherwise);
        let mut node = Coerce::fields(&brief);
        // How the machine stands with each engine's package it holds a version of (#229): the board draws llama.cpp's build chip by it, and
        // /engines its block of llama.cpp's build of before and PrismML's runtime of before only where the machine holds no version.
        let packages = self.app.admin.read(|doc| EngineChoices::standings(doc, &self.app.runners, &id, host));
        for (key, said) in Coerce::fields(&json!({
            "ip": host.get("ip"),
            "role": "host",
            "lastSeen": host.get("lastSeen"),
            // Another one with every start and end of a run on the machine: the page asks /api/machine-runs again (issue #737).
            "runsRevision": MachineRuns::revision(self.app, &id),
            "platform": word("platform", json!("")),
            "cpu": cpu,
            "gpus": gpus,
            "servers": servers,
            "llamaBinaryVersion": word("llamaBinaryVersion", json!("")),
            "prismRuntime": word("prismRuntime", json!({})),
            "llamaBinaryMtime": word("llamaBinaryMtime", json!("")),
            "llamaUpdate": word("llamaUpdate", json!({})),
            "enginePackages": packages,
            "scoutVersion": word("scoutVersion", json!("")),
            "scoutCommit": word("scoutCommit", json!("")),
            "powerSchedule": schedules.get(&id).filter(|said| Coerce::truthy(Some(*said))).cloned().unwrap_or_else(|| json!({})),
            "engines": EngineOutputs::of(self.app).annotate(host),
            "entryModels": host.get("entryModels").filter(|said| said.is_array()),
            "modelCache": host.get("modelCache").filter(|said| said.is_object()),
            "controllerMachine": ControllerMachine::of(self.app).is_host(host),
            "gpuError": Coerce::text(host.get("gpuError")),
            "driverWarnings": DriverOutlook::new(host.get("driver").unwrap_or(&Value::Null)).warnings(),
        })) {
            node.insert(key, said);
        }
        self.add_said_only_where_there_is(&mut node, host, loads);
        Value::Object(node)
    }

    /// The fields a machine's node carries only where there is something to say: a machine with nothing there, and the answers frozen
    /// before the field, carry no such field.
    fn add_said_only_where_there_is(&self, node: &mut Map<String, Value>, host: &Value, loads: &LoadFailures<'_>) {
        // How hot each part of the machine is (#340), as its record keeps it: said only by a scout that says it, so a machine whose scout
        // knows no sensors has no such field, and the screen tells that from a machine none of whose sensors read (`[]`).
        if let Some(said) = host.get("temperatures").filter(|said| said.is_array()) {
            node.insert("temperatures".to_string(), said.clone());
            // Beside an empty list, why (#371): the scout's word as the record keeps it; none from a scout before the word.
            if let Some(why) = host.get("temperaturesUnread").filter(|why| why.is_string()) {
                node.insert("temperaturesUnread".to_string(), why.clone());
            }
        }
        // The starts of a file of the library that did not load on this machine and stand (issue #155), as a cell's `tpsHistory` is said.
        let failed = self.app.admin.read(|doc| loads.standing(doc, host));
        if !failed.is_empty() {
            node.insert("loadFailures".to_string(), Value::Array(failed));
        }
        self.add_inventory_of_before(node, host);
    }

    /// The inventory of before (#422): the homes of before its scout says stand on the machine, as its record keeps them — said only by a
    /// scout that says them (2.71.0), `[]` when it looked and none stands —, and the assemblies saved for it that start on no version of
    /// their package, only where there is one. Stored choices that do not read say no list here: the machine's record says why
    /// (`engineGateError`), and a start of them is refused alike.
    fn add_inventory_of_before(&self, node: &mut Map<String, Value>, host: &Value) {
        if let Some(said) = host.get("homesBefore").filter(|said| said.is_array()) {
            node.insert("homesBefore".to_string(), said.clone());
        }
        let id = Coerce::text(host.get("id"));
        let configured = |slot: &Value| SlotModel::configured(self.app, slot);
        let cells = self.app.admin.read(|doc| VersionlessCells::of(doc, &self.app.runners, &id, host, configured));
        if let Ok(cells) = cells
            && !cells.is_empty()
        {
            node.insert("cellsWithoutVersion".to_string(), Value::Array(cells));
        }
    }

    /// Machines whose scout says a fresh llama.cpp build crashes their cells.
    pub fn host_suspects(hosts: &[Value]) -> Vec<Value> {
        hosts
            .iter()
            .filter_map(|host| {
                let verdict = host.get("llamaSuspect").filter(|said| said.get("suspect") == Some(&json!(true)))?;
                let mut row = Coerce::fields(verdict);
                let id = Coerce::text(host.get("id"));
                let name = Coerce::text(host.get("name"));
                row.insert("hostId".to_string(), json!(id));
                row.insert("name".to_string(), json!(if name.is_empty() { id } else { name }));
                row.insert("llamaBinaryVersion".to_string(), json!(Coerce::text(host.get("llamaBinaryVersion"))));
                Some(Value::Object(row))
            })
            .collect()
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_stands_on_the_cards_its_processes_use() {
        let mut gpus = [json!({"index": 0, "uuid": "a"}), json!({"index": 1, "uuid": "b"})];
        let apps = json!([{"gpuUuid": "a", "pid": 5, "usedMiB": 100, "name": "s"}, {"gpuUuid": "b", "pid": 6, "usedMiB": 50, "name": "other"}]);
        let mut servers = [json!({"port": 9, "pid": 5, "pids": []})];
        TopologyNodes::bind_servers(&mut gpus, Some(&apps), &mut servers, None, true);
        assert_eq!(servers[0]["gpuIndexes"], json!([0]));
        assert_eq!(servers[0]["gpuMem"], json!({"0": 100}));
        assert_eq!(gpus[0]["serverPorts"], json!([9]));
        assert_eq!(gpus[0]["fleetUsedMiB"], 100);
        assert_eq!(gpus[1]["nonFleetUsedMiB"], 50);
    }

    #[test]
    fn a_machine_that_waits_for_its_first_report_says_nothing_its_cards_hold() {
        let folder = crate::tests::TestFolder::new("nodes-waiting-cards");
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(1000));
        let host = |state: &str| {
            json!({"id": "box", "state": state, "gpus": [{"index": 0, "name": "RTX", "memoryTotalMiB": 32768}],
                   "llamaNodes": [{"id": "c1", "running": true, "phase": "running"}]})
        };
        let row = |state: &str| TopologyNodes::of(&app).rows(&json!({}), &[host(state)]).remove(0);
        let waiting = row("waiting");
        let card = &waiting["gpus"][0];
        assert_eq!(
            (waiting["waiting"].clone(), card.get("fleetUsedMiB"), card.get("nonFleetUsedMiB"), card.get("outside")),
            (json!(true), None, None, None),
            "issue #105: a machine read from the file waits for its first report — what its cards hold is not said, not 0"
        );
        assert_eq!(
            (card["memoryTotalMiB"].clone(), card["serverPorts"].clone()),
            (json!(32768), json!([])),
            "what the card is stays, and which cells stand on it"
        );
        let online = row("online");
        let card = &online["gpus"][0];
        assert_eq!(
            (card["fleetUsedMiB"].clone(), card["nonFleetUsedMiB"].clone(), card["outside"].clone()),
            (json!(0), json!(0), json!([])),
            "negative: a machine that reported says what its cards hold — an empty card is an empty card"
        );
    }

    #[test]
    fn a_machine_s_card_says_its_temperatures_only_when_its_scout_does() {
        let folder = crate::tests::TestFolder::new("nodes-temperatures");
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(1000));
        let said = json!([{"sensor": "k10temp@0000:00:18.3", "part": "processor", "tempC": 70.6}]);
        let rows = TopologyNodes::of(&app).rows(
            &json!({}),
            &[
                json!({"id": "box", "state": "online", "temperatures": said}),
                json!({"id": "old", "state": "online"}),
                json!({"id": "mac", "state": "online", "temperatures": [], "temperaturesUnread": "root-only"}),
            ],
        );
        let node = |id: &str| rows.iter().find(|row| row["id"] == id).unwrap().clone();
        assert_eq!(node("box")["temperatures"], said, "the machine's summary carries the list as its record keeps it");
        assert_eq!(node("box").get("temperaturesUnread"), None, "negative: a list that reads carries no reason");
        assert_eq!(
            (node("mac")["temperatures"].clone(), node("mac")["temperaturesUnread"].clone()),
            (json!([]), json!("root-only")),
            "an empty list goes to the page with the scout's reason (#371)"
        );
        assert_eq!(
            node("old").get("temperatures"),
            None,
            "negative: a scout that says no sensors gives its machine no list at all"
        );
    }

    /// The inventory of before (#422): a machine's card says the homes its scout found and the assemblies that start on no version of
    /// their package, each only where there is something to say.
    #[test]
    fn a_machine_s_card_says_its_inventory_of_before_only_where_there_is_one() {
        let folder = crate::tests::TestFolder::new("nodes-before");
        let app = crate::tests::TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(1000));
        app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            topology.put_slot("c1", json!({"hostId": "box", "config": {"MODEL_FILE": "a.gguf"}}));
            topology.put_slot("c2", json!({"hostId": "new", "config": {"RUNNER": "custom", "COMMAND": "python3 serve.py"}}));
        });
        let homes = json!([{"engine": "llama-server", "path": "/home/u/llama.cpp"}]);
        let rows = TopologyNodes::of(&app).rows(
            &json!({}),
            &[
                json!({"id": "box", "state": "online", "homesBefore": homes, "installedEngines": []}),
                json!({"id": "new", "state": "online", "homesBefore": [], "installedEngines": []}),
                json!({"id": "old", "state": "online"}),
            ],
        );
        let node = |id: &str| rows.iter().find(|row| row["id"] == id).unwrap().clone();
        assert_eq!(node("box")["homesBefore"], homes, "the homes as the machine's record keeps them");
        assert_eq!(
            node("box")["cellsWithoutVersion"],
            json!([{"cellId": "c1", "engine": "llama-server"}]),
            "no version installed"
        );
        assert_eq!(node("new")["homesBefore"], json!([]), "looked, and none stands");
        assert_eq!(node("new").get("cellsWithoutVersion"), None, "negative: a typed command has no version to name");
        assert_eq!(node("old").get("homesBefore"), None, "negative: a scout before 2.71.0 looks at none, and says no list");
    }

    #[test]
    fn a_suspect_is_only_one_that_says_so() {
        let hosts = [
            json!({"id": "a", "llamaSuspect": {"suspect": true, "crashes15m": 2}}),
            json!({"id": "b", "llamaSuspect": {"suspect": false}}),
        ];
        let rows = TopologyNodes::host_suspects(&hosts);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["hostId"], "a");
        assert_eq!(rows[0]["name"], "a");
    }
}
