//! What an assembly is doing, as a scout says it of its cell (issue #289): the node of the cell in a machine's report or in the scout's own
//! state. The scout can report a running process while its server still loads. Keep its phase and report the wait separately.

use crate::fleet::machine_models::MachineModels;
use crate::fleet::server_cells::AssemblyRuns;
use rules::Coerce;
use serde_json::{Value, json};

/// The state of one assembly by its scout's word.
pub struct LiveAssembly;

impl LiveAssembly {
    /// The phases of a cell on its way up, before its health check answered.
    const ON_THE_WAY: [&'static str; 3] = ["resolving", "downloading", "loading"];

    /// The node of cell `id` among `nodes` (a report's `llamaNodes`, or a scout's state's); none where no node is that cell.
    pub fn node<'nodes>(nodes: Option<&'nodes Value>, id: &str) -> Option<&'nodes Value> {
        nodes.and_then(Value::as_array).into_iter().flatten().find(|node| node.get("id").and_then(Value::as_str) == Some(id))
    }

    fn phase(node: &Value) -> &str {
        node.get("phase").and_then(Value::as_str).unwrap_or("") // absent-ok: a scout that says no phase is read by its `running` alone
    }

    /// Whether the cell is up or on its way up: a start of it now would be a second one.
    pub fn up(node: Option<&Value>) -> bool {
        node.is_some_and(|node| {
            Coerce::truthy(node.get("running")) || Self::phase(node) == "running" || Self::ON_THE_WAY.contains(&Self::phase(node))
        })
    }

    /// `{state, phase, error}`: `ready` for a running phase without a load in progress, `starting` on the way, `failed` on error, `running`
    /// for a process up whose scout says no phase, whose health nobody reported; `stopped` for no node, or a node that runs nothing. One that fell and that
    /// its machine starts again by itself (`AssemblyRuns::owed`) is `starting`: the machine says when it leaves it down (#793).
    pub fn of(node: Option<&Value>) -> Value {
        let Some(node) = node else {
            return json!({"state": "stopped", "phase": null, "error": null});
        };
        let phase = Self::phase(node);
        let error =
            ["lastError", "error"].iter().find_map(|key| node.get(*key).and_then(Value::as_str).filter(|said| !said.is_empty()));
        let state = match phase {
            "running" if node.get(MachineModels::LOADING) == Some(&Value::Bool(true)) => "starting",
            "running" => "ready",
            "error" if AssemblyRuns::owed(node) => "starting",
            "error" => "failed",
            said if Self::ON_THE_WAY.contains(&said) => "starting",
            _ if Coerce::truthy(node.get("running")) => "running",
            _ => "stopped",
        };
        json!({"state": state, "phase": if phase.is_empty() { Value::Null } else { json!(phase) }, "error": error})
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::LiveAssembly;
    use serde_json::json;

    #[test]
    fn readiness_is_the_scout_s_running_phase_without_a_pending_load() {
        let state = |node: serde_json::Value| LiveAssembly::of(Some(&node))["state"].clone();
        assert_eq!(state(json!({"phase": "running", "running": true})), "ready");
        assert_eq!(state(json!({"phase": "running", "running": true, "loading": true})), "starting");
        assert_eq!(state(json!({"phase": "running", "running": true, "loading": false})), "ready");
        assert_eq!(state(json!({"phase": "loading", "running": true})), "starting", "negative: up is not ready");
        assert_eq!(state(json!({"phase": "error", "lastError": "out of memory"})), "failed");
        for (note, word) in [
            (json!({"crash": {"count": 1, "retryTry": 2}}), "starting"),
            (json!({"crashed": true}), "starting"),
            (json!({"crashed": true, "crash": {"count": 3, "gaveUp": true}}), "failed"),
        ] {
            let mut node = json!({"phase": "error", "lastError": "out of memory"});
            node.as_object_mut().unwrap().extend(note.as_object().unwrap().clone());
            assert_eq!(
                state(node.clone()),
                word,
                "its machine starts one that fell again, until it leaves it down (#793): {node}"
            );
        }
        assert_eq!(state(json!({"running": true})), "running", "negative: a process whose health nobody said is not ready");
        assert_eq!(LiveAssembly::of(None)["state"], "stopped");
        assert!(LiveAssembly::up(Some(&json!({"phase": "resolving"}))));
        assert!(!LiveAssembly::up(Some(&json!({"phase": "error"}))), "negative: a failed run holds nothing");
        let nodes = json!([{"id": "c1", "phase": "running"}]);
        assert!(LiveAssembly::node(Some(&nodes), "c1").is_some());
        assert!(LiveAssembly::node(Some(&nodes), "c2").is_none());
    }
}
