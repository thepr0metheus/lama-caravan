//! `agent-proxies.json`, read and changed. A change is one step in the file's writers' turn (`ProxyStore::change`): the document read,
//! changed and written at once, so that no change made beside it is written over (issue #107). It goes through one door: a built-in
//! client kept, the cloud fallback worked out again, the routers re-derived from the routes; the store protects the graph.

use super::client_ids::{ClientIds, FormerPorts};
use super::dsl::RouterDsl;
use super::service::{ListeningPorts, Services};
use crate::app::App;
use crate::common::entry::{BuiltinClient, ClientNameWord, EntryDoor};
use crate::common::stale_copy::{Revision, StaleCopy};
use crate::store::proxies::ProxyDoor;
use net::Randomness;
use rules::{AppError, ClientDeny, Coerce};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod checks;
pub use checks::KeyAudit;
pub use checks::PortInputs;
pub use checks::ProxyRevisions;

mod outputs;

mod routes;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The document's view.
pub struct ProxiesConfig<'app> {
    app: &'app App,
}

impl<'app> ProxiesConfig<'app> {
    /// The refusal of a client's own port: the proxy listens on the entry alone (the owner, 2026-11-02), and a client has no number
    /// since 2026-11-07, so nothing is left to open or close.
    pub fn own_ports_gone() -> AppError {
        AppError::with_status("a client comes in through the entry with its key: it has no port of its own", 410)
    }

    const OWNED_FIELDS: [&'static str; 6] =
        ["cloudFallbackPct", "priorityPreemptPct", "queueAbortPct", "apiKey", ClientDeny::FIELD, BuiltinClient::FIELD];

    /// The view.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The document while there is no file.
    fn empty_document() -> Value {
        json!({"routes": [], "policy": RouterDsl::policy(None), "routers": [], "stopRequests": []})
    }

    /// The document in force, schema-upgraded: what the file said last while it does not read (`ProxyStore::payload`). Of a file that has not read once
    /// it is the empty one: who draws it as a list asks `load`, which refuses.
    pub fn read_payload(&self) -> Value {
        self.app.proxies.payload(Self::empty_document())
    }

    /// One change of the document, read and written in one turn of its writers: `edit` is given what the file holds now, and the file
    /// takes what it leaves past this door — unless it changed nothing, or the file holds that text already (`ProxyStore::change`). What
    /// `edit` needs of the fleet or of another document is read before the change.
    pub fn change<R>(&self, edit: impl FnOnce(&mut Value) -> Result<R, AppError>) -> Result<R, AppError> {
        self.app.proxies.change(self, &self.app.stamp(), edit)
    }

    /// The same, and `then` is told in the same turn once the file holds the document (`ProxyStore::change_then`).
    pub fn change_then<R>(
        &self,
        edit: impl FnOnce(&mut Value) -> Result<R, AppError>,
        then: impl FnOnce(&R),
    ) -> Result<R, AppError> {
        self.app.proxies.change_then(self, &self.app.stamp(), edit, then)
    }

    /// The same change, made on the document as it reads normalised (`load_from`), which is what the file then takes: where a writer of
    /// the board's lists starts from.
    pub fn change_loaded<R>(&self, edit: impl FnOnce(&mut Value) -> Result<R, AppError>) -> Result<R, AppError> {
        self.change(|payload| {
            let mut loaded = self.load_from(payload)?;
            let said = edit(&mut loaded)?;
            *payload = loaded;
            Ok(said)
        })
    }

    /// Refuses a save made from an older version of the list `name` than `payload` holds: `seen` is the version the page was shown.
    fn check_revision(payload: &Value, name: &str, seen: Option<&Value>) -> Result<(), AppError> {
        if StaleCopy::is_other(payload.get(name), seen) { Err(StaleCopy::refusal(name)) } else { Ok(()) }
    }

    /// The document in force, normalised. Of a file that has not read once nothing is known: that is the refusal, for "there is no such client" would be
    /// a guess.
    pub fn load(&self) -> Result<Value, AppError> {
        match self.app.proxies.look().unknown() {
            Some(unread) => Err(unread.refusal()),
            None => self.load_from(&self.read_payload()),
        }
    }

    /// A reading, normalised.
    pub fn load_from(&self, payload: &Value) -> Result<Value, AppError> {
        let (mut cleaned, mut seen) = (Vec::new(), BTreeSet::new());
        for route in payload.get("routes").and_then(Value::as_array).into_iter().flatten() {
            let Ok(row) = RouterDsl::route(route) else {
                continue;
            };
            if seen.insert(ClientIds::of(&row)) {
                cleaned.push(row);
            }
        }
        let routers = Self::normalize_routers(payload.get("routers"), Some(&mut cleaned))?;
        let stops: Vec<Value> = payload
            .get("stopRequests")
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |rows| rows.iter().skip(rows.len().saturating_sub(100)).cloned().collect());
        let mut loaded = json!({"routes": cleaned, "policy": RouterDsl::policy(payload.get("policy")), "routers": routers, "stopRequests": stops, "entry": EntryDoor::clean(payload.get("entry"))});
        Self::keep_former_ports(&mut loaded, payload);
        Ok(loaded)
    }

    /// Saves the whole list of routes. `revision`: the version the page was shown.
    pub fn save(&self, routes: Value, routers: Option<Value>, revision: Option<&Value>) -> Result<Value, AppError> {
        let payload = self.change(|payload| {
            Self::check_revision(payload, "routes", revision)?;
            self.put_routes(payload, &routes, routers)
        })?;
        Services::of(self.app).start_proxy();
        Ok(payload)
    }

    /// The numbers the clients had, as the document keeps them, carried into a payload made anew: history the journal is read by.
    fn keep_former_ports(payload: &mut Value, from: &Value) {
        let former = FormerPorts::of(from);
        if former != FormerPorts::default() {
            Coerce::put(payload, FormerPorts::FIELD, former.json());
        }
    }

    /// The posted route with the stored values of the fields only their own doors set.
    fn kept(route: &Value, by_id: &BTreeMap<String, &Value>) -> Value {
        if !route.is_object() {
            return route.clone();
        }
        let Some(stored) = by_id.get(&ClientIds::of(route)) else {
            return route.clone();
        };
        let mut out = Coerce::fields(route);
        for key in Self::OWNED_FIELDS {
            if let (Some(value), false) = (stored.get(key), out.contains_key(key)) {
                out.insert(key.to_string(), value.clone());
            }
        }
        Value::Object(out)
    }

    /// The list as the page sends it, put into `payload` inside a change (`change`): the stored clients, changed or left out; the routers
    /// as `routers` says them, or as stored. A client is made by its own door, which gives it its id and its key
    /// (`POST /api/consumers/create`): an id the list brings that no stored client has is refused. The document as it is put.
    pub fn put_routes(&self, payload: &mut Value, routes: &Value, routers: Option<Value>) -> Result<Value, AppError> {
        let current = self.load_from(payload)?;
        let stored = current.get("routes").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        let by_id: BTreeMap<String, &Value> = stored.iter().map(|route| (ClientIds::of(route), route)).collect();
        let (mut cleaned, mut seen) = (Vec::new(), BTreeSet::new());
        for route in routes.as_array().map_or(&[][..], Vec::as_slice) {
            let row = RouterDsl::route(&Self::kept(route, &by_id))?;
            let id = ClientIds::of(&row);
            if !by_id.contains_key(&id) {
                return Err(AppError::new(format!(
                    "no client has the id {id}: a client is made with ＋ in the Clients column (POST /api/consumers/create)"
                )));
            }
            if !seen.insert(id.clone()) {
                return Err(AppError::new(format!("the list names the client {id} twice")));
            }
            cleaned.push(row);
        }
        KeyAudit::enforce(&cleaned)?;
        let source = routers.or_else(|| current.get("routers").cloned());
        let routers = Self::normalize_routers(source.as_ref(), Some(&mut cleaned))?;
        let policy = current
            .get("policy")
            .filter(|policy| Coerce::truthy(Some(*policy)))
            .cloned()
            .unwrap_or_else(|| RouterDsl::policy(None));
        let mut written = json!({"routes": cleaned, "policy": policy, "routers": routers, "stopRequests": current.get("stopRequests"), "entry": current.get("entry")});
        Self::keep_former_ports(&mut written, &current);
        payload.clone_from(&written);
        Ok(written)
    }
}

impl ProxyDoor for ProxiesConfig<'_> {
    fn empty(&self) -> Value {
        Self::empty_document()
    }

    /// A built-in client kept, the cloud fallback worked out again, the routers re-derived from the routes.
    fn pass(&self, before: &Value, payload: &mut Value) -> Result<(), AppError> {
        if let Some(routes) = payload.get("routes").and_then(Value::as_array) {
            BuiltinClient::audit(before.get("routes").and_then(Value::as_array).map_or(&[][..], Vec::as_slice), routes)?;
        }
        if let Some(routes) = payload.get_mut("routes").and_then(Value::as_array_mut) {
            RouterDsl::recompute_cloud_fallback(routes);
        }
        if payload.get("routers").is_some() || Coerce::truthy(payload.get("routes")) {
            let mut routes = payload.get("routes").and_then(Value::as_array).cloned();
            // A router that does not read leaves the routers as they came: the write's safety net is the store's, and it may not refuse.
            if let Ok(routers) = Self::normalize_routers(payload.get("routers"), routes.as_mut())
                && let Value::Object(fields) = payload
            {
                fields.insert("routers".to_string(), Value::Array(routers));
                if let Some(routes) = routes {
                    fields.insert("routes".to_string(), Value::Array(routes));
                }
            }
        }
        Ok(())
    }
}
