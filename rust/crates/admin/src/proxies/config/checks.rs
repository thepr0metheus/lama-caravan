//! The client revision and the checks at the entry.

use super::*;

/// Which version of the proxy document a page was shown, list by list.
pub struct ProxyRevisions;

impl ProxyRevisions {
    /// The client list as stored when the page read it.
    pub fn of(payload: &Value) -> Value {
        json!({"routes": Revision::of(payload.get("routes"))})
    }
}

/// The keys of the routes, as the entry needs them.
pub struct KeyAudit;

impl KeyAudit {
    /// Refuses clients the entry could not tell apart, and a client with no key: the entry is its only way in.
    pub fn enforce(routes: &[Value]) -> Result<(), AppError> {
        let routes: Vec<Value> = routes.iter().filter(|route| route.is_object()).cloned().collect();
        let mut found: Vec<String> = Vec::new();
        for (key, names) in EntryDoor::shared_keys(&routes) {
            found.push(format!(
                "clients {} share one key (…{}) — the entry could not tell them apart; give each its own",
                names.join(", "),
                EntryDoor::tail(&key)
            ));
        }
        for route in &routes {
            if Coerce::stripped(route.get("apiKey")).is_empty() {
                found.push(format!(
                    "client {} has no key — it would have no way in; give it a key first",
                    Coerce::text(route.get("label"))
                ));
            }
        }
        if found.is_empty() { Ok(()) } else { Err(AppError::new(found.join("; "))) }
    }
}
