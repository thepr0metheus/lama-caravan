//! What a reader of the agent journal looks for (#390): an account, an operation, an engine, a machine.

use serde_json::Value;

/// What a reader of the journal looks for: an account, an operation, an engine and a machine (#390) — each one said narrows the events to
/// those that name it; none said finds every event.
#[derive(Debug, Default, Clone, Copy)]
pub struct AuditQuery<'a> {
    /// The account's ID.
    pub agent: Option<&'a str>,
    /// The operation's ID.
    pub operation: Option<&'a str>,
    /// The engine an event's target names (`engineId`).
    pub engine: Option<&'a str>,
    /// The machine an event's target names (`hostId`).
    pub host: Option<&'a str>,
}

impl AuditQuery<'_> {
    /// Whether `event` is one this looks for.
    pub(super) fn finds(&self, event: &Value) -> bool {
        let names =
            |said: Option<&str>, value: Option<&Value>| said.is_none_or(|said| value.and_then(Value::as_str) == Some(said));
        names(self.agent, event.get("agentId"))
            && names(self.operation, event.get("operationId"))
            && names(self.engine, event.pointer("/target/engineId"))
            && names(self.host, event.pointer("/target/hostId"))
    }
}
