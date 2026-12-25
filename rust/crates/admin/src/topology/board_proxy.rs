//! One proxy route as the board is handed it.

use super::server::TopologyServer;
use super::windows::{PoolWindows, RouteWindow};
use crate::app::App;
use crate::cloud::pools::PoolDesk;
use crate::common::entry::{BuiltinClient, ClientFields, EntryDoor};
use crate::proxies::client_ids::{ClientIds, FormerPorts};
use crate::proxies::entry_settings::ConsumerAddress;
use crate::proxies::stats::ProxyStats;
use crate::store::topology::Topology;
use rules::{ClientDeny, Coerce, EntryModels};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The proxy rows of this controller.
pub struct BoardProxies<'app> {
    app: &'app App,
}

impl<'app> BoardProxies<'app> {
    /// The rows of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// `{proxy id: [(host, agent, role)]}`.
    pub fn holders(&self) -> BTreeMap<String, Vec<(String, String, String)>> {
        let assignments = self.app.admin.change(|doc| Topology::of(doc).assignments().clone());
        let mut held: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
        for (host_id, entry) in &assignments {
            for row in entry.get("assignments").and_then(Value::as_array).into_iter().flatten() {
                let agent = Coerce::text(row.get("agentId"));
                for route in row.get("routes").and_then(Value::as_array).into_iter().flatten() {
                    let id = Coerce::text(route.get("proxyId"));
                    if id.is_empty() {
                        continue;
                    }
                    let role = {
                        let said = Coerce::text(route.get("role"));
                        if said.is_empty() { "primary".to_string() } else { said }
                    };
                    held.entry(id).or_default().push((host_id.clone(), agent.clone(), role));
                }
            }
        }
        held
    }

    /// One client as the board is handed it: its record's id, the entry as its address, never a number of its own.
    fn row(
        route: &Value,
        holders: &BTreeMap<String, Vec<(String, String, String)>>,
        last_seen: &BTreeMap<String, i64>,
        routers: &Map<String, Value>,
        address: &ConsumerAddress,
    ) -> Value {
        let id = ClientIds::of(route);
        let served = last_seen.get(&id).copied();
        let mut proxy = route.clone();
        Coerce::put(&mut proxy, "endpoint", json!(address.client()));
        Coerce::put(&mut proxy, "keyTail", json!(EntryDoor::tail(&Coerce::text(route.get("apiKey")))));
        // No `upstreamId` (`skynet:llama-server:<port>`) any more: a client has no server of its own, and the port it named was the
        // normalizer's made-up 8080 (issue #126). Nothing on the board read it.
        // absent-ok: a model that says no window shows none.
        Coerce::put(&mut proxy, "lastRequestAt", json!(served.unwrap_or(0)));
        if Coerce::text(route.get("kind")) == "consumer" {
            Coerce::take(&mut proxy, "apiKey");
        }
        let held: Vec<Value> = holders
            .get(&id)
            .into_iter()
            .flatten()
            .map(|(host, agent, role)| json!({"hostId": host, "agentId": agent, "role": role}))
            .collect();
        Coerce::put(&mut proxy, "holders", Value::Array(held));
        if let Some(router) = routers.get(&Coerce::text(route.get("routerId"))) {
            let outputs = Coerce::list(router.get("outputs"));
            let default_id = Coerce::text(router.get("rules").and_then(|rules| rules.get("default")));
            let out = outputs.iter().find(|out| Coerce::str_of(out.get("id")) == default_id).or_else(|| {
                outputs.iter().find(|out| {
                    let kind = Coerce::text(out.get("upstreamType"));
                    kind != "cloud"
                })
            });
            if let Some(out) = out.filter(|out| Coerce::int_or_zero(out.get("upstreamPort")).is_some_and(|port| port != 0)) {
                let host = Coerce::text(out.get("upstreamHost"));
                Coerce::put(
                    &mut proxy,
                    "resolvedUpstreamHost",
                    json!(if host.is_empty() { "127.0.0.1".to_string() } else { host }),
                );
                Coerce::put(&mut proxy, "resolvedUpstreamPort", json!(Coerce::int_or_zero(out.get("upstreamPort"))));
            }
        }
        proxy
    }

    /// Every route of `proxy_config` as the board is handed it.
    pub fn rows(&self, proxy_config: &Value, address: &ConsumerAddress) -> Vec<Value> {
        let holders = self.holders();
        let last_seen = ProxyStats::of(self.app).clients_last_seen(7, &FormerPorts::of(proxy_config));
        let routers: Map<String, Value> = proxy_config
            .get("routers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|router| (Coerce::str_of(router.get("id")), router.clone()))
            .collect();
        let routes = proxy_config.get("routes").and_then(Value::as_array).into_iter().flatten();
        routes.map(|route| Self::row(route, &holders, &last_seen, &routers, address)).collect()
    }

    /// Every client of the entry with what it is closed to and the models its key calls.
    pub fn annotate_consumers(&self, proxies: &mut [Value], models: Option<&EntryModels>) {
        for proxy in proxies.iter_mut().filter(|proxy| proxy.is_object() && Coerce::text(proxy.get("kind")) == "consumer") {
            for old in ["set", "setName", "pool"] {
                Coerce::take(proxy, old);
            }
            let deny = ClientDeny::clean(proxy.get(ClientDeny::FIELD));
            Coerce::put(proxy, ClientDeny::FIELD, json!(ClientFields::deny_list(proxy.get(ClientDeny::FIELD))));
            Coerce::put(proxy, "models", models.map_or(Value::Null, |models| json!(models.names(&deny))));
            if BuiltinClient::has_config(BuiltinClient::kind(proxy)) {
                Coerce::put(proxy, "offer", models.map_or(Value::Null, |models| Value::Array(models.offer(&deny))));
            }
        }
    }

    /// Every client with what it asked and was answered with an error, and what it called.
    pub fn annotate_tallies(&self, proxies: &mut [Value]) {
        let ids: Vec<String> =
            proxies.iter().filter(|proxy| Coerce::text(proxy.get("kind")) == "consumer").map(ClientIds::of).collect();
        let misses = self.app.tallies.misses(self.app, &ids);
        let calls = self.app.tallies.calls(self.app, &ids);
        for proxy in proxies.iter_mut().filter(|proxy| proxy.is_object() && Coerce::text(proxy.get("kind")) == "consumer") {
            let id = ClientIds::of(proxy);
            if let Some(found) = &misses {
                Coerce::put(proxy, "misses", found.get(&id).cloned().unwrap_or_else(|| json!({"items": [], "more": 0})));
            }
            if let Some(found) = &calls {
                Coerce::put(proxy, "calls", found.get(&id).cloned().unwrap_or_else(|| json!([])));
            }
        }
    }

    /// Three windows on every proxy row.
    pub fn annotate_route_windows(&self, proxies: &mut [Value], proxy_config: &Value, server_obj: &Value) {
        let served = TopologyServer::served_windows(server_obj);
        let windows = PoolWindows::of(self.app, proxy_config);
        let Ok(pools) = PoolDesk::of(self.app).state() else {
            return;
        };
        let by_id: BTreeMap<String, Value> =
            pools.as_array().into_iter().flatten().map(|pool| (Coerce::text(pool.get("id")), pool.clone())).collect();
        for proxy in proxies.iter_mut().filter(|proxy| proxy.is_object()) {
            RouteWindow::annotate(proxy, proxy_config, &served, &windows, &by_id);
        }
    }

    /// The routers as the board reads them: each local output with its queue group.
    pub fn slot_groups(routers: Option<&Value>) -> Value {
        let rows = routers.and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let copied: Vec<Value> = rows
            .iter()
            .map(|router| {
                if !router.is_object() {
                    return router.clone();
                }
                let outs: Vec<Value> = router
                    .get("outputs")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|out| {
                        let kind = {
                            let said = Coerce::text(out.get("upstreamType"));
                            if said.is_empty() { "llama".to_string() } else { said }
                        };
                        if !out.is_object() || matches!(kind.as_str(), "cloud" | "engine") {
                            return out.clone();
                        }
                        let mut row = out.clone();
                        if let Some(group) = Self::group_key(out, &kind) {
                            Coerce::put(&mut row, "slotGroup", json!(group));
                        }
                        row
                    })
                    .collect();
                let mut row = router.clone();
                Coerce::put(&mut row, "outputs", Value::Array(outs));
                row
            })
            .collect();
        Value::Array(copied)
    }

    /// One queue per upstream llama-server, and one per model of a machine's entry: the name the proxy gives it
    /// (`MachineOutput::group`). `None` for an output that names no host or no port: its queue cannot be named, and none is made up
    /// for it (it was 127.0.0.1:8080 until issue #126).
    fn group_key(route: &Value, kind: &str) -> Option<String> {
        let host = Coerce::stripped(route.get("upstreamHost"));
        let port = route.get("upstreamPort").filter(|said| Coerce::truthy(Some(*said))).and_then(Coerce::int)?;
        if host.is_empty() {
            return None;
        }
        if kind == "machine" {
            return Some(format!("{host}:{port}/{}", Coerce::text(route.get("upstreamModel"))));
        }
        Some(format!("{host}:{port}"))
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_output_gets_its_queue_group() {
        let routers = json!([{"outputs": [
            {"id": "a", "upstreamType": "llama", "upstreamHost": "h", "upstreamPort": 5},
            {"id": "b", "upstreamType": "cloud"},
            {"id": "c", "upstreamType": "machine", "upstreamHost": "h", "upstreamPort": 5, "upstreamModel": "m"},
            {"id": "d", "upstreamType": "llama", "upstreamHost": "h"},
            {"id": "e", "upstreamType": "machine", "upstreamPort": 5, "upstreamModel": "m"},
        ]}, 5]);
        let shown = BoardProxies::slot_groups(Some(&routers));
        assert_eq!(shown[0]["outputs"][0]["slotGroup"], "h:5");
        assert!(shown[0]["outputs"][1].get("slotGroup").is_none());
        assert_eq!(shown[0]["outputs"][2]["slotGroup"], "h:5/m");
        assert_eq!(
            (shown[0]["outputs"][3].get("slotGroup"), shown[0]["outputs"][4].get("slotGroup")),
            (None, None),
            "issue #126: an output that names no port, or no host, has no queue named for it — not h:8080, not 127.0.0.1:5/m"
        );
        assert_eq!(shown[1], 5);
    }

    #[test]
    fn a_client_row_hides_its_key_and_names_no_number() {
        let route = json!({"id": "client-a", "kind": "consumer", "apiKey": "secret-key"});
        let address = ConsumerAddress::new(&json!({"entry": {"port": 9, "publicUrl": "https://pub/v1"}}), "h", Some(true));
        let holders = [("client-a".to_string(), vec![("a".to_string(), "b".to_string(), "primary".to_string())])].into();
        let row = BoardProxies::row(&route, &holders, &[("client-a".to_string(), 9)].into(), &Map::new(), &address);
        assert!(row.get("apiKey").is_none());
        assert!(row.get("port").is_none());
        assert!(row.get("upstreamId").is_none(), "issue #126: no skynet:llama-server:8080 on a client's row");
        assert_eq!(row["holders"], json!([{"hostId": "a", "agentId": "b", "role": "primary"}]));
        assert_eq!(row["lastRequestAt"], 9);
        assert_eq!(row["id"], "client-a");
        assert_eq!(row["endpoint"], "https://pub/v1");
        assert_eq!(row["keyTail"], "-key");
    }
}
