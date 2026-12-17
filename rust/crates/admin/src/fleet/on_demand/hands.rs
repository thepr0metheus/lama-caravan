//! What the switch of an on-demand group does to a machine (issue #302), apart from the rule and the steps of a swap: stop an assembly,
//! start one, ask whether it is ready, and write the marks to the proxy. A parameter of the switch, so that its steps are tested with
//! hands of the test's own and no machine (`switch_tests.rs`); the switch on a running controller has the scout's (`ScoutHands`).

use crate::app::App;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::scout::ScoutCall;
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
    /// Not yet, or the machine did not answer: asked again at the next pass.
    NotYet,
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
            return Readiness::NotYet;
        };
        let said = scout.read("/api/llama-node/status", 5);
        let nodes = said.get("nodes").and_then(Value::as_array).into_iter().flatten();
        let Some(node) = nodes.into_iter().find(|node| node.get("id").and_then(Value::as_str) == Some(cell)) else {
            return Readiness::NotYet;
        };
        let running = Coerce::truthy(node.get("running"));
        if running && node.get("ready").is_some_and(Value::is_object) {
            return Readiness::Ready;
        }
        let words = Coerce::stripped(node.get("lastError"));
        if Coerce::text(node.get("phase")) == "error" || (!running && !words.is_empty()) {
            return Readiness::Failed(if words.is_empty() { format!("{cell} failed to start") } else { words });
        }
        Readiness::NotYet
    }

    fn publish(&self) {
        RouterOutputs::follow(self.app);
    }
}
