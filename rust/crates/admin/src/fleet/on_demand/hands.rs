//! What the switch of an on-demand group does to a machine (issue #302), apart from the rule and the steps of a swap: stop an assembly,
//! start one, ask whether it is ready, and write the marks to the proxy. A parameter of the switch, so that its steps are tested with
//! hands of the test's own and no machine (`switch_tests.rs`); the switch on a running controller has the scout's (`ScoutHands`).

use crate::app::App;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::reports::FleetReads;
use crate::fleet::scout::ScoutCall;
use crate::fleet::server_cells::AssemblyRuns;
use crate::topology::RouterOutputs;
use rules::Coerce;
use serde_json::{Value, json};

/// What a machine says of a start it took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readiness {
    /// It answered its health: the scout measured it ready (`ready`, issue #301).
    Ready,
    /// It failed, in the machine's words.
    Failed(String),
    /// Its run is there or on its way, and did not answer its health yet: asked again at the next pass.
    NotYet,
    /// The machine names no run of it, nor a start on its way.
    Absent,
    /// The machine did not answer: asked again at the next pass.
    Silent,
}

/// The switch's hands.
pub trait CardHands: Send + Sync {
    /// Stops the assembly `cell`; the machine's words where it did not.
    fn stop(&self, cell: &str) -> Result<(), String>;
    /// Starts the assembly `cell`; the machine's words where it refused.
    fn start(&self, cell: &str) -> Result<(), String>;
    /// What machine `host` says now of the start of `cell`.
    fn readiness(&self, host: &str, cell: &str) -> Readiness;
    /// The marks written to the proxy: the routers' outputs rewritten.
    fn publish(&self);
    /// Hears machine `host` now, not at its next beat.
    fn report(&self, host: &str);
}

/// The hands of a running controller: the board's own buttons on a cell, and its scout's word.
pub struct ScoutHands<'app> {
    /// The controller.
    pub app: &'app App,
}

impl ScoutHands<'_> {
    /// The words of an action the machine refused: its own, else the answer whole.
    pub(super) fn refusal(said: &Value) -> String {
        let error = said.get("result").and_then(|result| result.get("error")).filter(|error| Coerce::truthy(Some(*error)));
        let short = said.get("short").filter(|short| Coerce::truthy(Some(*short)));
        error.or(short).map_or_else(|| said.to_string(), |words| Coerce::str_of(Some(words)))
    }

    fn act(&self, cell: &str, action: &str) -> Result<(), String> {
        match CellOps::of(self.app).action(&json!({"cellId": cell, "action": action})) {
            Ok(said) if Coerce::truthy(said.get("ok")) => Ok(()),
            Ok(said) => Err(Self::refusal(&said)),
            Err(error) => Err(error.message),
        }
    }
}

impl CardHands for ScoutHands<'_> {
    fn stop(&self, cell: &str) -> Result<(), String> {
        self.act(cell, "stop")
    }

    fn start(&self, cell: &str) -> Result<(), String> {
        self.act(cell, "start")
    }

    fn readiness(&self, host: &str, cell: &str) -> Readiness {
        let Ok(scout) = ScoutCall::of_host(self.app, host) else {
            return Readiness::Silent;
        };
        let said = scout.read("/api/llama-node/status", 5);
        let Some(nodes) = said.get("nodes").and_then(Value::as_array) else {
            return Readiness::Silent;
        };
        let Some(node) = nodes.iter().find(|node| node.get("id").and_then(Value::as_str) == Some(cell)) else {
            return Readiness::Absent;
        };
        let running = Coerce::truthy(node.get("running"));
        if running && node.get("ready").is_some_and(Value::is_object) {
            return Readiness::Ready;
        }
        let words = Coerce::stripped(node.get("lastError"));
        if Coerce::text(node.get("phase")) == "error" || (!running && !words.is_empty()) {
            return Readiness::Failed(if words.is_empty() { format!("{cell} failed to start") } else { words });
        }
        if AssemblyRuns::up(node) { Readiness::NotYet } else { Readiness::Absent }
    }

    fn publish(&self) {
        RouterOutputs::follow(self.app);
    }

    fn report(&self, host: &str) {
        // One that does not answer is heard at its next beat; the group waits as before.
        drop(FleetReads::of(self.app).pull(host));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{HandClock, StandIn, TestApp, TestFolder};

    /// Each word of a scout on a start, as its `/api/llama-node/status` says it. A machine that is silent, and one that names no run, are two
    /// words: only the second says a refused start befell the assembly itself (#751).
    #[test]
    fn a_start_is_what_its_machine_says_of_it() {
        let folder = TestFolder::new("hands-readiness");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let asked = |status: &str, answer: &Value| {
            let row = ("/api/llama-node/status".to_string(), status.to_string(), String::new(), answer.to_string().into_bytes());
            let scout = StandIn::table(vec![row]);
            app.admin.change(|doc| doc["topology"]["hosts"]["hotel"] = json!({"agentUrl": scout.address()}));
            ScoutHands { app: &app }.readiness("hotel", "c1")
        };
        let other = json!({"id": "c0", "running": true, "phase": "running", "ready": {"at": 1}});
        let failed = |words: &str| Readiness::Failed(words.to_string());
        for (fields, word) in [
            (json!({"running": true, "phase": "running", "lastError": "", "ready": {"at": 990}}), Readiness::Ready),
            (json!({"running": true, "phase": "running", "lastError": "", "loading": true}), Readiness::NotYet),
            (json!({"running": false, "phase": "downloading", "lastError": ""}), Readiness::NotYet),
            (
                json!({"running": false, "phase": "error", "lastError": "CUDA error: out of memory"}),
                failed("CUDA error: out of memory"),
            ),
            (json!({"running": false, "phase": "error", "lastError": ""}), failed("c1 failed to start")),
            (json!({"running": false, "phase": "", "lastError": "ended with 1"}), failed("ended with 1")),
            (json!({"running": false, "phase": "", "lastError": ""}), Readiness::Absent),
        ] {
            let mut node = json!({"id": "c1"});
            Coerce::extend(&mut node, &fields);
            assert_eq!(asked("200 OK", &json!({"ok": true, "nodes": [other, node]})), word, "{fields}");
        }
        assert_eq!(asked("200 OK", &json!({"ok": true, "nodes": [other]})), Readiness::Absent);
        assert_eq!(asked("500 Internal Server Error", &json!({"error": "no"})), Readiness::Silent);
        app.admin.change(|doc| doc["topology"]["hosts"]["hotel"] = json!({"agentUrl": "http://127.0.0.1:1"}));
        assert_eq!(ScoutHands { app: &app }.readiness("hotel", "c1"), Readiness::Silent, "nobody listens there");
        assert_eq!(ScoutHands { app: &app }.readiness("india", "c1"), Readiness::Silent, "never heard");
    }
}
