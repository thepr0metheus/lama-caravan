//! A machine with a scout, as the controller keeps it. A scout's report is the whole of its host record: the scout owns it and may replace it. A client is the operator's record in its own section, which no report touches. A machine that is both is two records under one id.

use super::client::FleetClient;
use crate::store::base::Document;
use crate::store::topology::Topology;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::net::IpAddr;

/// The record's rules.
pub struct HostRecord;

impl HostRecord {
    /// The fields a report writes, plus when the machine was first and last heard. `ip` is the one a client may carry too.
    pub const FIELDS: [&'static str; 17] = [
        "hostname",
        "ip",
        "agentUrl",
        "gpus",
        "computeApps",
        "engines",
        "cpu",
        "platform",
        "llamaNode",
        "llamaNodes",
        "llamaBinaryVersion",
        "llamaBinaryMtime",
        "llamaUpdate",
        "scoutVersion",
        "scoutCommit",
        "firstSeen",
        "lastSeen",
    ];
    /// Computed on every read and never stored: a stored "online" is a claim that goes stale the moment it is written.
    const COMPUTED: [&'static str; 2] = ["state", "ageSeconds"];

    /// ("online" | "stale" | "waiting", age in seconds or `None`). A record with no report's moment waits for the machine's first report since
    /// this controller started: when it was heard before is no figure the file keeps (`HostFigures`), and its age is unknown — not zero,
    /// which would read as "just now", and not silence, which it has not been seen to keep.
    pub fn liveness(record: &Value, now: i64, ttl: i64) -> (&'static str, Option<i64>) {
        // absent-ok: `int(... or 0)`: 0 says not heard since the start, as the next lines read it.
        let last_seen = Coerce::whole(record.get("lastSeen"));
        if last_seen == 0 {
            return ("waiting", None);
        }
        (if now - last_seen <= ttl { "online" } else { "stale" }, Some(now - last_seen))
    }

    /// A machine in four words: who it is, what it is called, whether it answers, whether its first report since the controller's start is
    /// awaited: what a node of the board and the bar's list of machines both say of it.
    pub fn brief(record: &Value) -> Value {
        let id = Coerce::text(record.get("id"));
        let name =
            if Coerce::truthy(record.get("name")) { record.get("name").cloned().unwrap_or(Value::Null) } else { json!(id) };
        let state = record.get("state").and_then(Value::as_str);
        json!({"id": id, "name": name, "online": state == Some("online"), "waiting": state == Some("waiting")})
    }

    /// The record as the pages show it: the name a person gave the machine on the board (`topology.clientAliases`, by its `id`) stands in
    /// `name`, the name its scout reports in `reportedName`. The lists of machines and the words for an agent (#714) name a machine by it.
    pub fn aliased(mut row: Value, aliases: &Map<String, Value>) -> Value {
        if let Some(fields) = row.as_object_mut() {
            fields.remove(super::host_figures::HostFigures::GAPS);
        }
        let reported = {
            let name = row.get("name").filter(|said| Coerce::truthy(Some(*said)));
            name.or_else(|| row.get("id").filter(|said| Coerce::truthy(Some(*said)))).cloned().unwrap_or_else(|| json!(""))
        };
        let given = row.get("id").and_then(|id| Self::given_name(aliases, &Coerce::str_of(Some(id))));
        Coerce::put(&mut row, "reportedName", reported);
        Coerce::put(&mut row, "alias", json!(given.as_deref().unwrap_or_default())); // absent-ok: "" is the page's word for no name given.
        if let Some(given) = given {
            Coerce::put(&mut row, "name", json!(given));
        }
        row
    }

    /// What machine `host_id` is called in words and in the lists of a page: the name a person gave it on the board, else the one its
    /// scout reports, else its id. The same names as in the rows of the pages (`aliased`): a person looks for a machine by the name the
    /// board shows, so a refusal and a list name it by that one too (#736).
    pub fn shown_name(doc: &Document, host_id: &str) -> String {
        if let Some(given) = Topology::aliases_in(doc).and_then(|aliases| Self::given_name(aliases, host_id)) {
            return given;
        }
        let record = Topology::hosts_in(doc).and_then(|hosts| hosts.get(host_id));
        let reported = Coerce::text(record.and_then(|record| record.get("name")));
        if reported.is_empty() { host_id.to_string() } else { reported }
    }

    /// The id of the machine `report` is of, or a refusal: the one its scout names itself by, else its name. Its record is kept under it.
    pub fn reported_id(report: &Value) -> Result<String, AppError> {
        let at = |key: &str| report.get("host").and_then(|host| host.get(key));
        FleetClient::validate_id(at("id").filter(|said| Coerce::truthy(Some(*said))).or_else(|| at("name")))
    }

    /// The name a person gave machine `id` on the board, of `topology.clientAliases`; none where nobody named it, spaces alone included.
    fn given_name(aliases: &Map<String, Value>, id: &str) -> Option<String> {
        Some(Coerce::stripped(aliases.get(id))).filter(|name| !name.is_empty())
    }

    /// Where a machine stands in the board's "Machines" section: by its address as a number, then by name. Not by liveness: a machine that goes silent keeps its place. One with no address, or with one that is no IP, stands after the addressed ones, by name.
    pub fn board_order(record: &Value) -> (u8, u8, u128, String) {
        let said = if Coerce::truthy(record.get("name")) { record.get("name") } else { record.get("id") };
        let name = Coerce::text(said);
        let address = Coerce::stripped(record.get("ip")).parse::<IpAddr>();
        match address {
            Ok(IpAddr::V4(ip)) => (0, 4, u128::from(u32::from(ip)), name),
            Ok(IpAddr::V6(ip)) => (0, 6, u128::from(ip), name),
            Err(_) => (1, 0, 0, name),
        }
    }

    /// One old combined record: (host record or none, client record or none). The client keeps its id, name, agents and anything else the operator set, and also `ip`; it is dropped when it came from a report and has no agents.
    pub fn split(row: &Value) -> (Option<Value>, Option<Value>) {
        let Some(fields) = row.as_object() else {
            return (None, None);
        };
        if !Self::FIELDS.iter().any(|key| *key != "ip" && fields.contains_key(*key)) {
            return (None, Some(row.clone()));
        }
        let mut host = Map::new();
        host.insert("id".to_string(), fields.get("id").cloned().unwrap_or(Value::Null));
        let name = if Coerce::truthy(fields.get("name")) { fields.get("name") } else { fields.get("id") };
        host.insert("name".to_string(), name.cloned().unwrap_or(Value::Null));
        for key in Self::FIELDS {
            if let Some(value) = fields.get(key) {
                host.insert(key.to_string(), value.clone());
            }
        }
        let client: Map<String, Value> = fields
            .iter()
            .filter(|(key, _)| (!Self::FIELDS.contains(&key.as_str()) || *key == "ip") && !Self::COMPUTED.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let has_agents = Coerce::truthy(client.get("agents"));
        (Some(Value::Object(host)), has_agents.then_some(Value::Object(client)))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_not_heard_since_the_start_waits_with_no_age() {
        assert_eq!(HostRecord::liveness(&json!({}), 100, 180), ("waiting", None));
        assert_eq!(HostRecord::liveness(&json!({"id": "box", "agentUrl": "http://a"}), 100, 180), ("waiting", None));
        assert_eq!(HostRecord::liveness(&json!({"lastSeen": 50}), 100, 180), ("online", Some(50)));
        assert_eq!(
            HostRecord::liveness(&json!({"lastSeen": 50}), 300, 180),
            ("stale", Some(250)),
            "negative: heard, then silent"
        );
        let brief = |state: &str| HostRecord::brief(&json!({"id": "box", "state": state}));
        assert_eq!((brief("waiting")["online"].clone(), brief("waiting")["waiting"].clone()), (json!(false), json!(true)));
        assert_eq!((brief("stale")["online"].clone(), brief("stale")["waiting"].clone()), (json!(false), json!(false)));
        assert_eq!((brief("online")["online"].clone(), brief("online")["waiting"].clone()), (json!(true), json!(false)));
    }

    #[test]
    fn machines_stand_by_their_address_as_a_number() {
        let at = |ip: &str, name: &str| HostRecord::board_order(&json!({"ip": ip, "name": name}));
        assert!(at("10.0.30.9", "b") < at("10.0.30.20", "a"));
        assert!(at("10.0.30.20", "z") < at("nonsense", "a"));
        assert!(at("", "a") < at("", "b"));
    }

    /// #736: one rule names a machine, for the words and the lists (`shown_name`) and for the rows of the pages (`aliased`).
    #[test]
    fn a_machine_is_called_by_the_board_then_by_its_scout_then_by_its_id() {
        let hosts = json!({"one": {"name": "box-1"}, "two": {"name": "box-2"}, "three": {"name": ""}, "four": {}});
        let aliases = json!({"one": " Студия ", "two": "  ", "four": "Чердак", "client": "Ноутбук"});
        let doc = Document::from_iter([("topology".to_string(), json!({"hosts": hosts, "clientAliases": aliases}))]);
        let called = ["one", "two", "three", "four", "nowhere"].map(|id| HostRecord::shown_name(&doc, id));
        assert_eq!(called, ["Студия", "box-2", "three", "Чердак", "nowhere"]);
        assert_eq!(HostRecord::shown_name(&Document::new(), "one"), "one", "a document that holds no machine");
        let names = Topology::hosts_and_aliases(&doc).1;
        for id in ["one", "two", "four"] {
            let mut row = hosts[id].clone();
            Coerce::put(&mut row, "id", json!(id));
            assert_eq!(HostRecord::aliased(row, &names)["name"], json!(HostRecord::shown_name(&doc, id)), "{id}: a page's row");
        }
    }

    #[test]
    fn a_combined_record_comes_apart() {
        let (host, client) = HostRecord::split(
            &json!({"id": "h", "name": "n", "ip": "10.0.0.1", "gpus": [], "agents": [{"id": "a"}], "state": "stale"}),
        );
        assert_eq!(host, Some(json!({"id": "h", "name": "n", "ip": "10.0.0.1", "gpus": []})));
        assert_eq!(client, Some(json!({"id": "h", "name": "n", "ip": "10.0.0.1", "agents": [{"id": "a"}]})));
        let (host, client) = HostRecord::split(&json!({"id": "h", "gpus": []}));
        assert_eq!(host, Some(json!({"id": "h", "name": "h", "gpus": []})));
        assert_eq!(client, None);
        assert_eq!(HostRecord::split(&json!({"id": "c", "ip": "1"})), (None, Some(json!({"id": "c", "ip": "1"}))));
        assert_eq!(HostRecord::split(&json!(5)), (None, None));
    }
}
