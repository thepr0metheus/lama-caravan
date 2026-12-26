//! The routers' outputs: rebuilt from what stands on the board — the engines', the machines' models (`mm:`) and the pools'. A cell is no
//! output of its own since 2026-11-07 (Papyrus `caravan-scout-port-lease`, step 3): it has a port only while it runs, and a request
//! reaches it through its machine's model, whatever port it holds.

use super::*;

impl<'app> ProxiesConfig<'app> {
    /// The router output of one pool. It has no address: a pool goes by its provider (`RouterDsl::output`).
    pub fn pool_output(pool: &Value) -> Value {
        let id = Coerce::str_of(pool.get("id"));
        let name = if Coerce::truthy(pool.get("name")) { Coerce::text(pool.get("name")) } else { id.clone() };
        json!({"id": format!("cb:{id}"), "label": format!("☁ {name}"), "target": format!("pool:{id}"), "upstreamType": "cloud", "providerId": id})
    }

    /// The pools the routers hold: each has the same ones, and one made a moment ago none yet.
    fn pools_held(routers: &[Value]) -> Vec<Value> {
        let of_pool = |row: &Value| row.get("upstreamType").and_then(Value::as_str) == Some("cloud");
        let held =
            routers.iter().map(|router| Coerce::list(router.get("outputs")).into_iter().filter(of_pool).collect::<Vec<_>>());
        // absent-ok: with no router no pool is held.
        held.max_by_key(Vec::len).unwrap_or_default()
    }

    /// Outputs are AUTO-derived from the available providers; whether anything changed. While nobody has read the `pools` they are those the routers
    /// hold. An unread file must not remove the pools from the clients’ file (issue #769).
    pub fn sync_router_outputs(
        routers: &mut [Value],
        pools: Option<&[Value]>,
        engine_outputs: &[Value],
        machine_outputs: &[Value],
    ) -> Result<bool, AppError> {
        let cloud = pools.map_or_else(|| Self::pools_held(routers), |pools| pools.iter().map(Self::pool_output).collect());
        let raw = engine_outputs.iter().cloned().chain(machine_outputs.iter().cloned()).chain(cloud);
        let desired = raw.map(|row| RouterDsl::output(&row)).collect::<Result<Vec<_>, _>>()?;
        let mut changed = false;
        for router in routers.iter_mut().filter(|router| router.is_object()) {
            if router.get("outputs").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) != desired.as_slice() {
                router["outputs"] = Value::Array(desired.clone());
                changed = true;
            }
        }
        Ok(changed)
    }

    /// The router list, kept consistent with the proxy routes.
    pub fn normalize_routers(raw: Option<&Value>, routes: Option<&mut Vec<Value>>) -> Result<Vec<Value>, AppError> {
        let mut by_id: Vec<(String, Value)> = Vec::new();
        for router in raw.and_then(Value::as_array).into_iter().flatten() {
            let row = RouterDsl::router(router)?;
            let id = Coerce::text(row.get("id"));
            if !by_id.iter().any(|(said, _)| *said == id) {
                by_id.push((id, row));
            }
        }
        let default_id = RouterDsl::DEFAULT_ROUTER_ID;
        if !by_id.iter().any(|(id, _)| id == default_id) {
            by_id.push((default_id.to_string(), RouterDsl::router(&json!({"id": default_id, "name": "Default"}))?));
        }
        let known: BTreeSet<String> = by_id.iter().map(|(id, _)| id.clone()).collect();
        if let Some(routes) = routes {
            for route in routes.iter_mut().filter(|route| route.is_object()) {
                if route.get("kind").and_then(Value::as_str) == Some("consumer") {
                    route["routerId"] = json!("");
                }
                let router_id = route.get("routerId");
                if router_id.and_then(Value::as_str) != Some("")
                    && !router_id.and_then(Value::as_str).is_some_and(|id| known.contains(id))
                {
                    route["routerId"] = json!(default_id);
                }
            }
        }
        by_id.sort_by_key(|(id, _)| id != default_id);
        let ordered = by_id.into_iter().map(|(_, router)| router).collect();
        Ok(ordered)
    }
}
