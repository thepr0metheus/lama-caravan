//! The models of a machine as its scout's entry lists them, and the router outputs they become.

use super::server_cells::ServerCells;
use crate::common::model_jobs::ModelJobs;
use crate::common::model_kinds::ModelFacts;
use crate::domain::runner::RunnerRegistry;
use net::Sha1;
use rules::{BaseUrl, Coerce};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// A machine's models as its report says them, cleaned for its record.
pub struct MachineModels;

impl MachineModels {
    const STATES: [&'static str; 4] = ["running", "starting", "failed", "stopped"];
    const MODELS: usize = 200;
    const COPIES: usize = 32;
    /// The word of a run that has not answered its health yet, on a machine's model, on its copy and on its cell alike.
    pub const LOADING: &'static str = "loading";

    /// A count the scout said; `None` for what is no whole number at or above zero.
    pub fn count(raw: Option<&Value>) -> Option<i64> {
        raw.and_then(Value::as_i64).filter(|count| *count >= 0)
    }

    fn state(raw: Option<&Value>) -> &str {
        raw.and_then(Value::as_str).filter(|said| Self::STATES.contains(said)).unwrap_or("unknown")
    }

    /// The list as the record keeps it; `None` for a report that lists nothing, which is not the same as an empty list.
    pub fn clean(raw: Option<&Value>) -> Option<Value> {
        let rows = raw?.as_array()?;
        let mut models = Vec::new();
        for item in rows.iter().take(Self::MODELS).filter(|item| item.is_object()) {
            let name: String = Coerce::stripped(item.get("id")).chars().take(200).collect();
            let name = Coerce::strip(&name).to_string();
            if name.is_empty() {
                continue;
            }
            let said = item.get("caravan").filter(|said| said.is_object());
            let at = |key: &str| said.and_then(|said| said.get(key));
            let copies: Vec<Value> = at("copies")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .take(Self::COPIES)
                .filter_map(|copy| {
                    // A copy is its cell: by its id, or by the port a scout of before named it with. Its port is the one it is leased
                    // while it runs, and none while it stands — said as none, never as 0.
                    let id = ServerCells::node_cell(copy)?;
                    let port = Self::count(copy.get("port")).filter(|port| *port != 0);
                    let row = json!({"id": id, "port": port, "state": Self::state(copy.get("state")), "slots": Self::count(copy.get("slots")), "busy": Self::count(copy.get("busy"))});
                    Some(Self::with_loading(row, copy.get(Self::LOADING)))
                })
                .collect();
            let row = json!({"id": name, "state": Self::state(at("state")), "slots": Self::count(at("slots")), "busy": Self::count(at("busy")), "copies": copies});
            models.push(Self::with_loading(row, at(Self::LOADING)));
        }
        Some(Value::Array(models))
    }

    /// `row` of what a scout says runs, with its word that it has not answered its health yet, `said` (issue #751): kept beside its state,
    /// by which a request finds it. No word of a row that loads nothing, nor from a scout of before, which says none.
    pub fn with_loading(mut row: Value, said: Option<&Value>) -> Value {
        if said == Some(&Value::Bool(true)) {
            Coerce::put(&mut row, Self::LOADING, json!(true));
        }
        row
    }
}

/// Each model of a machine's entry as a router output, `mm:<hash>`.
pub struct MachineOutputs;

impl MachineOutputs {
    /// A saved name can already be for the next launch. The scout knows which output is serving this copy now.
    pub(super) fn reported_name<'a>(record: &'a Value, cell: &str) -> Option<&'a str> {
        let models = record.get("entryModels")?.as_array()?;
        models.iter().find_map(|model| {
            let mut copies = model.get("copies")?.as_array()?.iter();
            if !copies.any(|copy| copy.get("id").and_then(Value::as_str) == Some(cell)) {
                return None;
            }
            model.get("id")?.as_str().filter(|name| !name.is_empty())
        })
    }

    /// The output's id.
    pub fn output_id(host_id: &str, model: &str) -> String {
        let hex = Sha1::of(format!("{host_id}\n{model}").as_bytes());
        format!("mm:{}", hex.get(..12).unwrap_or(&hex))
    }

    /// `(address, port)` of the machine's entry, its scout's as its report gives it; `None` for a report with no address.
    pub fn entry_address(host: &Value) -> Option<(String, u16)> {
        let url = Coerce::stripped(host.get("agentUrl"));
        let place = BaseUrl::read(&url)?;
        let has_port =
            url.split("://").nth(1).and_then(|rest| rest.split('/').next()).is_some_and(|authority| authority.contains(':'));
        // Port 0 is no port: its models get no output, as an engine with none gets none, rather than one a router would refuse whole
        // (`RouterDsl::output`) — until issue #126 it became 127.0.0.1:8080's 8080.
        (!place.host.is_empty() && has_port && place.port > 0).then(|| (place.host.clone(), place.port))
    }

    /// What each cell of the board says of its model, by the cell's id; a cell of a runner added by link says what its package says it
    /// does (#322, `registry`).
    fn cell_facts(server_obj: &Value, registry: &RunnerRegistry) -> BTreeMap<String, Map<String, Value>> {
        let rows = server_obj.get("llamaServers").and_then(Value::as_array).into_iter().flatten();
        let mut found = BTreeMap::new();
        for row in rows.filter(|row| row.is_object()) {
            if let Some(id) = row.get("cellId").and_then(rules::CellId::read) {
                let runner = ModelJobs::cell_runner_id(row.get("slotConfig").filter(|config| config.is_object()));
                found.insert(id, ModelFacts::cell_facts(row, &registry.package_jobs(&runner)));
            }
        }
        found
    }

    fn facts(model: &Value, cells: &BTreeMap<String, Map<String, Value>>) -> Map<String, Value> {
        let copies = model.get("copies").and_then(Value::as_array).into_iter().flatten();
        let said: Vec<&Map<String, Value>> =
            copies.filter_map(|copy| ServerCells::node_cell(copy).and_then(|id| cells.get(&id))).collect();
        let first = said.iter().find(|facts| Coerce::truthy(facts.get("jobs")));
        let mut out: Map<String, Value> = first.map_or_else(Map::new, |facts| {
            facts.iter().filter(|(key, _)| *key != "contextLength").map(|(key, value)| (key.clone(), value.clone())).collect()
        });
        let windows = said
            .iter()
            .filter_map(|facts| facts.get("contextLength").filter(|said| Coerce::truthy(Some(*said))))
            .filter_map(Value::as_i64);
        if let Some(window) = windows.min() {
            out.insert("contextLength".to_string(), json!(window));
        }
        out
    }

    /// One output per model of each machine whose scout lists them, in the order it lists them.
    pub fn outputs(hosts: &[Value], server_obj: &Value, registry: &RunnerRegistry) -> Vec<Value> {
        let cells = Self::cell_facts(server_obj, registry);
        let mut outs = Vec::new();
        for host in hosts.iter().filter(|host| host.is_object()) {
            let host_id = Coerce::text(host.get("id"));
            let address = if host_id.is_empty() { None } else { Self::entry_address(host) };
            let Some((address, port)) = address else {
                continue;
            };
            for model in host.get("entryModels").and_then(Value::as_array).into_iter().flatten() {
                let name = Coerce::text(model.get("id"));
                if name.is_empty() {
                    continue;
                }
                let copies = model.get("copies").and_then(Value::as_array).into_iter().flatten();
                let running: Vec<&Value> = copies
                    .filter(|copy| copy.get("state").and_then(Value::as_str) == Some("running"))
                    .filter_map(|copy| copy.get("port"))
                    .collect();
                let mut row = json!({
                    "id": Self::output_id(&host_id, &name), "label": name, "target": format!("{host_id}:machine:{name}"),
                    "upstreamHost": address, "upstreamPort": port, "upstreamType": "machine", "providerId": "",
                    "upstreamModel": name, "hostId": host_id, "copyPorts": running,
                });
                if model.get("state").and_then(Value::as_str) == Some("stopped") {
                    Coerce::put(&mut row, "stopped", json!(true));
                }
                for (key, value) in Self::facts(model, &cells) {
                    Coerce::put(&mut row, &key, value);
                }
                outs.push(row);
            }
        }
        outs
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_says_each_model_and_its_copies() {
        let cleaned = MachineModels::clean(Some(&json!([
            {"id": " m ", "caravan": {"state": "running", "slots": 2, "busy": 1, "copies": [{"port": 5, "state": "odd"}, {"port": 0}, {"state": "running"}, {"id": "c7b", "port": null, "state": "stopped"}]}},
            {"id": ""},
            5,
        ])))
        .unwrap();
        assert_eq!(
            cleaned,
            json!([{"id": "m", "state": "running", "slots": 2, "busy": 1, "copies": [
                {"id": "c5", "port": 5, "state": "unknown", "slots": null, "busy": null},
                {"id": "c7b", "port": null, "state": "stopped", "slots": null, "busy": null},
            ]}]),
            "a copy of a scout of before is the cell of its port; a stopped one of now holds no port and is kept; negative: one naming no cell is not"
        );
        assert_eq!(
            MachineModels::clean(Some(&json!([{"id": "m", "caravan": {"copies": [{"port": 0}]}}]))).unwrap()[0]["copies"],
            json!([])
        );
        assert_eq!(MachineModels::clean(None), None);
    }

    /// Issue #751: a model that loads runs and answers nobody yet, and its lamp was as green as a ready one's. The scout says it beside
    /// `running`: the ports a request is handed to stay the ones of today.
    #[test]
    fn a_model_that_loads_is_kept_with_that_word_and_with_its_ports() {
        let cleaned = MachineModels::clean(Some(&json!([
            {"id": "m", "caravan": {"state": "running", "loading": true, "slots": null, "busy": null, "copies": [{"id": "c7a", "port": 5, "state": "running", "loading": true, "slots": null, "busy": null}]}},
            {"id": "n", "caravan": {"state": "running", "loading": "yes", "slots": null, "busy": null, "copies": [{"id": "c7b", "port": 6, "state": "running", "loading": false, "slots": null, "busy": null}]}},
        ])))
        .unwrap();
        assert_eq!(
            cleaned,
            json!([
                {"id": "m", "state": "running", "slots": null, "busy": null, "loading": true, "copies": [
                    {"id": "c7a", "port": 5, "state": "running", "slots": null, "busy": null, "loading": true},
                ]},
                {"id": "n", "state": "running", "slots": null, "busy": null, "copies": [
                    {"id": "c7b", "port": 6, "state": "running", "slots": null, "busy": null},
                ]},
            ]),
            "negative: a word that is no `true` is no load, and a model that does not load says nothing of one, as a scout of before"
        );
        let registry =
            RunnerRegistry::new(&crate::domain::runner::RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap();
        let hosts = [json!({"id": "h", "agentUrl": "http://a:1", "entryModels": cleaned})];
        let outs = MachineOutputs::outputs(&hosts, &json!({}), &registry);
        assert_eq!(outs.iter().map(|out| out["copyPorts"].clone()).collect::<Vec<_>>(), [json!([5]), json!([6])]);
    }

    #[test]
    fn an_output_id_is_python_s_hash() {
        assert_eq!(MachineOutputs::output_id("h", "m").len(), 15);
        assert_ne!(MachineOutputs::output_id("h", "m"), MachineOutputs::output_id("h", "n"));
    }

    #[test]
    fn an_entry_needs_its_address_and_port() {
        assert_eq!(MachineOutputs::entry_address(&json!({"agentUrl": "http://a:8092"})), Some(("a".to_string(), 8092)));
        assert_eq!(MachineOutputs::entry_address(&json!({"agentUrl": "http://a"})), None);
        assert_eq!(
            MachineOutputs::entry_address(&json!({"agentUrl": "http://a:0"})),
            None,
            "issue #126: port 0 is no port — no output a router would refuse"
        );
        assert_eq!(MachineOutputs::entry_address(&json!({})), None);
    }

    #[test]
    fn a_model_becomes_an_output_with_what_its_copies_say() {
        let hosts = [json!({"id": "h", "agentUrl": "http://a:1", "entryModels": [
            {"id": "m", "state": "stopped", "copies": [{"id": "c1", "port": 7, "state": "running"}, {"id": "c2", "port": null, "state": "stopped"}]},
        ]})];
        let registry =
            RunnerRegistry::new(&crate::domain::runner::RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap();
        let outs = MachineOutputs::outputs(&hosts, &json!({}), &registry);
        assert_eq!(outs[0]["copyPorts"], json!([7]));
        assert_eq!(outs[0]["stopped"], true);
        assert_eq!(outs[0]["upstreamPort"], 1);
    }

    /// Issue #322: a model a cell of a fork of llama.cpp added by link serves says what the fork's package says it does — a chat, so the
    /// entry offers it as one; read before the package was added, the cell said no job, which the entry reads as unknown, never a chat.
    #[test]
    fn a_cell_of_a_fork_added_by_link_says_its_package_s_jobs() {
        let hosts = [json!({"id": "h", "agentUrl": "http://a:1", "entryModels": [
            {"id": "m", "state": "running", "copies": [{"id": "c22100", "port": 7, "state": "running"}]},
        ]})];
        let server =
            json!({"llamaServers": [{"cellId": "c22100", "slotConfig": {"RUNNER": "sierra-fork", "MODEL_FILE": "m/q.gguf"}}]});
        let registry =
            RunnerRegistry::new(&crate::domain::runner::RunnerDefaults { models_dir: "/m".into(), home: "/h".into() }).unwrap();
        assert_eq!(
            MachineOutputs::outputs(&hosts, &server, &registry)[0].get("jobs"),
            None,
            "negative: no package read, no job said"
        );
        registry.linked(vec![("sierra-fork".to_string(), crate::domain::runner::LINKED_FORK.to_string())]);
        assert_eq!(MachineOutputs::outputs(&hosts, &server, &registry)[0]["jobs"], json!(["llm"]), "the fork's package: a chat");
    }
}
