//! Client routes and fallbacks that name a pool.

use rules::Coerce;
use serde_json::{Value, json};

/// What points at a pool, read from one snapshot of the proxy's settings.
pub struct CloudModelRefs {
    routes: Vec<Value>,
}

impl CloudModelRefs {
    /// The reading of `cfg`.
    pub fn new(cfg: &Value) -> Self {
        Self { routes: Coerce::list(cfg.get("routes")) }
    }

    /// A client as a reference names it: its id and its name.
    fn client(route: &Value) -> Value {
        json!({"routeId": route.get("id"), "label": Coerce::text(route.get("label"))})
    }

    /// Every reference to a pool.
    pub fn of(&self, block_id: &str) -> Value {
        let block_id = Coerce::strip(block_id);
        let (mut routes, mut fallbacks) = (Vec::new(), Vec::new());
        for route in &self.routes {
            if Coerce::text(route.get("providerId")) == block_id {
                routes.push(Self::client(route));
            }
            if Coerce::text(route.get("cloudFallbackProviderId")) == block_id {
                fallbacks.push(Self::client(route));
            }
        }
        json!({"routes": routes, "fallbacks": fallbacks})
    }

    /// Whether anything points at it.
    pub fn in_use(&self, block_id: &str) -> bool {
        let found = self.of(block_id);
        found.as_object().is_some_and(|fields| fields.values().any(|rows| Coerce::truthy(Some(rows))))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Value {
        json!({
            "routes": [{"id": "c1", "label": "a", "providerId": "p"}, {"id": "c2", "cloudFallbackProviderId": "p"}],
            "routers": [{
                "id": "r",
                "outputs": [{"id": "cb:p"}],
                "rules": {"default": "cb:p", "dormantDefault": "cb:p"},
                "graph": {"nodes": [{"id": "q", "type": "queue", "config": {"admitEdge": "e1"}}], "edges": [{"id": "e1", "from": "n", "to": "out:cb:p"}]},
            }],
        })
    }

    #[test]
    fn every_kind_of_reference_is_found() {
        let refs = CloudModelRefs::new(&cfg());
        let found = refs.of("p");
        assert_eq!(found["routes"], json!([{"routeId": "c1", "label": "a"}]));
        assert_eq!(found["fallbacks"], json!([{"routeId": "c2", "label": ""}]));
        assert_eq!(found.as_object().unwrap().len(), 2, "only clients and their fallbacks");
        assert!(refs.in_use("p"));
        assert!(!refs.in_use("other"));
        let mut old = cfg();
        old["routes"] = json!([]);
        assert!(!CloudModelRefs::new(&old).in_use("p"), "old rules and cables hold no pool");
    }
}
