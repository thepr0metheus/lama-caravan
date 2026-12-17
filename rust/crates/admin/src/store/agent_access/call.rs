//! A current agent credential, with its grants held through the recorded effect.

use super::{AgentAccess, AgentDocument, AgentIdentity, AgentRequest, RequestEvent};
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// The current credential and its grants while a delegated operation runs.
pub struct AgentCall<'a> {
    doc: &'a mut AgentDocument,
    identity: &'a AgentIdentity,
    account: usize,
    now: i64,
}

impl<'a> AgentCall<'a> {
    pub(super) fn new(doc: &'a mut AgentDocument, identity: &'a AgentIdentity, account: usize, now: i64) -> Self {
        Self { doc, identity, account, now }
    }

    /// The account the credential identifies: the author of what the operation keeps.
    pub fn identity(&self) -> &AgentIdentity {
        self.identity
    }

    /// The grants held now, not the ones the token was checked against: a catalog lists what the account may reach at this moment.
    pub fn grants(&self) -> &[Value] {
        self.doc.accounts.get(self.account).map_or(&[], AgentAccess::row_grants)
    }

    pub(super) fn permits(&self, request: &AgentRequest) -> bool {
        self.doc.accounts.get(self.account).is_some_and(|row| request.allowed(AgentAccess::row_grants(row)))
    }

    /// Match a complete target against one current grant.
    pub fn allows(&self, action: &'static str, target: &Value) -> Result<bool, AppError> {
        Ok(self.permits(&AgentRequest::read(&json!({"action": action, "target": target}))?))
    }

    /// Whether one current grant of `action` names the machine `host`, whatever else its target names. A look at a repository through a
    /// machine's scout comes before the engine is known, and serves an install there (#296): one grant on that machine opens it, and no
    /// grant is combined with another to make one.
    pub fn holds_on_host(&self, action: &'static str, host: &str) -> bool {
        self.grants().iter().any(|grant| grant["action"] == action && grant.pointer("/target/hostId") == Some(&json!(host)))
    }

    /// Whether one current grant names `action` at all: a check of a package's text reaches no resource, and serves an install (#296).
    pub fn holds_any(&self, action: &'static str) -> bool {
        self.grants().iter().any(|grant| grant["action"] == action)
    }

    /// Authorize one resolved action and target.
    pub fn require(&self, action: &'static str, target: &Value) -> Result<(), AppError> {
        if self.allows(action, target)? { Ok(()) } else { Err(Self::denied()) }
    }

    /// The same refusal for a missing target and a target outside the agent's rights.
    pub fn denied() -> AppError {
        AppError::with_status("agent access is not granted for this target", 403)
    }

    /// Record the operation's actual outcome under the same permission lock, without request values.
    pub fn perform(
        &mut self,
        action: &'static str,
        target: Value,
        run: impl FnOnce(&Self) -> Result<Value, AppError>,
    ) -> Result<(u16, Value), AppError> {
        let id = AgentAccess::random(16)?;
        let (status, result, code, mut answer) = match run(self) {
            Ok(answer) => (200, "ok", None, answer),
            Err(error) => {
                let (result, code) = match error.status {
                    403 => ("denied", "insufficient_scope"),
                    409 => ("conflict", "revision_conflict"),
                    404 => ("refused", "not_found"),
                    422 => ("refused", "unverified"),
                    400 => ("refused", "invalid_parameter"),
                    _ => ("failed", "operation_failed"),
                };
                (error.status, result, Some(code), error.answer())
            }
        };
        Coerce::put(&mut answer, "operationId", json!(id));
        if let Some(code) = code {
            Coerce::put(&mut answer, "code", json!(code));
        }
        self.record(RequestEvent::Operation, id, action, target, result, code);
        Ok((status, answer))
    }

    /// Journals an operation the caller keeps under its own ID, so the journal and the operation's record name one operation.
    pub fn journal(&mut self, id: &str, action: &str, target: Value, result: &str, code: Option<&str>) {
        self.record(RequestEvent::Operation, id.to_string(), action, target, result, code);
    }

    /// Journals an engine look that answered without an operation. Looks keep their own place so they cannot evict installs (#462).
    pub fn journal_look(&mut self, action: &str, target: Value) {
        let kind = RequestEvent::Look;
        let entry = self.entry(kind, Value::Null, action, target, "looked", None);
        self.doc.batched(kind, entry, self.now);
    }

    /// Journals a request refused before any operation was opened: no operation, so no operation ID, and the reason's code
    /// (issue #350). Repeats of the same refusal within a minute count in one event.
    pub fn refuse(&mut self, action: &str, target: Value, code: &str) {
        let entry = self.entry(RequestEvent::Refusal, Value::Null, action, target, "refused", Some(code));
        self.doc.refused(entry, self.now);
    }

    pub(super) fn record(
        &mut self,
        kind: RequestEvent,
        id: String,
        action: &str,
        target: Value,
        result: &str,
        code: Option<&str>,
    ) {
        let entry = self.entry(kind, json!(id), action, target, result, code);
        self.doc.batched(kind, entry, self.now);
    }

    /// One shape for every event of an agent's request: checks, operations, refusals and looks name the same fields.
    fn entry(
        &self,
        kind: RequestEvent,
        operation: Value,
        action: &str,
        target: Value,
        result: &str,
        code: Option<&str>,
    ) -> Value {
        json!({
            "kind": kind.name(), "actorKind": "agent", "actor": self.identity.name, "agentId": self.identity.id, "action": action,
            "at": self.now, "result": result, "code": code, "target": target, "operationId": operation,
        })
    }
}
