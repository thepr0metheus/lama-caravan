//! An agent's engine request refused (#296): its status, a code an adapter acts on (`/openapi.json`, `AgentEngineRefusal`), and words a
//! person reads.

use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// One refusal.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineRefusal {
    /// The HTTP status.
    pub status: u16,
    /// The code an adapter acts on.
    pub code: &'static str,
    error: String,
    extra: Map<String, Value>,
}

impl EngineRefusal {
    /// The action of every engine request of an agent: one grant, apart from the dictionary's (`aliases.write`) — installing gives no
    /// right to write /params.
    pub const ACTION: &'static str = "engines.install";

    /// A refusal.
    pub fn new(status: u16, code: &'static str, error: impl Into<String>) -> Self {
        Self { status, code, error: error.into(), extra: Map::new() }
    }

    /// The refusal with one more field.
    #[must_use]
    pub fn with(mut self, key: &str, value: Value) -> Self {
        self.extra.insert(key.to_string(), value);
        self
    }

    /// A machine, or an engine on it, outside the account's grants: the words name the grant it lacks and who gives it, and nothing of the
    /// machine or the engine beyond the IDs the agent itself sent.
    pub fn denied(host: Option<&str>, engine: Option<&str>) -> Self {
        let on = match (host, engine) {
            (Some(host), Some(engine)) => format!(" for engine «{engine}» on machine «{host}»"),
            (Some(host), None) => format!(" on machine «{host}»"),
            (None, _) => String::new(),
        };
        Self::new(
            403,
            "insufficient_scope",
            format!(
                "this agent account holds no {} grant{on}: an administrator gives it in System → Security → Agent accounts",
                Self::ACTION
            ),
        )
    }

    /// A refusal of the controller's own, by its status: a package an add would refuse keeps its place (`at`, `why`, `detail`).
    pub fn of(error: &AppError) -> Self {
        if let Some(said) = error.said.as_ref().filter(|said| said.key == "enginePackageRefused") {
            let place = |key: &str| json!(said.params.get(key).cloned().unwrap_or_default()); // absent-ok: a refusal of no place says its words alone
            return Self::new(400, "package_refused", error.message.clone())
                .with("at", place("at"))
                .with("why", place("why"))
                .with("detail", place("detail"));
        }
        let code = match error.status {
            400 => "invalid_parameter",
            403 => "insufficient_scope",
            404 => "not_found",
            409 => "conflict",
            502..=504 => "scout_unavailable",
            _ => "operation_failed",
        };
        Self::new(error.status, code, error.message.clone())
    }

    /// The refusal of an install the controller handed on: what the machine or its scout said, in its words — a 409 is the machine's
    /// (what it lacks, an install running, a scout too old for it).
    pub fn of_machine(error: &AppError) -> Self {
        let refusal = Self::of(error);
        if refusal.status == 409 { Self { code: "machine_refused", ..refusal } } else { refusal }
    }

    /// The body of the answer.
    pub fn answer(&self) -> Value {
        let mut out = json!({"ok": false, "error": self.error, "code": self.code});
        for (key, value) in &self.extra {
            Coerce::put(&mut out, key, value.clone());
        }
        out
    }

    /// The answer whole: its status and its body.
    pub fn said(&self) -> (u16, Value) {
        (self.status, self.answer())
    }
}
