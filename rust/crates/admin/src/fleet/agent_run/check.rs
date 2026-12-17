//! The second turn of an agent's operation, and its reading: the token, every grant and the draft's revision held again just before the
//! scout is asked, and an operation read back only while the agent holds the rights it was accepted under.

use super::{AgentRun, Said};
use crate::domain::agent_assembly::{AgentDrafts, AgentOperations, OperationState};
use crate::store::agent_access::{AgentCall, AgentIdentity};
use crate::store::base::Document;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

impl AgentRun<'_> {
    /// The rights an operation was accepted under, held again: its own, and for a restart the right to start.
    pub(super) fn rights(op: &Value) -> Vec<(&'static str, Value)> {
        [("action", "target"), ("startAction", "startTarget")]
            .iter()
            .filter_map(|(action, target)| {
                let said = op.get(*action).and_then(Value::as_str)?;
                let action = Self::ACTIONS.iter().copied().find(|known| *known == said)?;
                Some((action, op.get(*target).cloned().unwrap_or(Value::Null))) // absent-ok: an operation keeps the target of each action it names
            })
            .collect()
    }

    /// Why the operation may no longer go, under the current grants and the draft as it stands; none where it may.
    fn withdrawn(doc: &Document, call: &AgentCall<'_>, op: &Value) -> Option<Value> {
        for (action, target) in Self::rights(op) {
            if !call.allows(action, &target).unwrap_or(false) {
                return Some(
                    json!({"code": "insufficient_scope", "message": format!("the grant of {action} was withdrawn before the request went")}),
                );
            }
        }
        let draft = op.get("draftId").and_then(Value::as_str)?;
        let now = AgentDrafts::owned(doc, draft, call).ok().flatten().and_then(|row| row.get("revision")?.as_u64());
        (now != op.get("revision").and_then(Value::as_u64)).then(
            || json!({"code": "revision_changed", "message": "the draft changed before the start went: read it and plan again"}),
        )
    }

    /// The second check, just before the scout is asked: the token current, every grant still held, the draft at its revision. The
    /// operation goes on as `handing`, or ends `refused` with the reason.
    pub(super) fn recheck(&self, agent: &AgentIdentity, op: Value) -> Value {
        let now = self.app.now_whole();
        let id = Coerce::text(op.get("id"));
        self.app.admin.saving(|doc| {
            let verdict = self.app.agent_access.with_current(agent, now, |call| {
                let reason = Self::withdrawn(doc, call, &op);
                if let Some(reason) = &reason {
                    let code = reason.get("code").and_then(Value::as_str);
                    call.journal(&id, &Coerce::text(op.get("action")), op.get("target").cloned().unwrap_or(Value::Null), "refused", code); // absent-ok: an operation keeps its target
                }
                Ok(reason)
            });
            let reason = match verdict {
                Ok(Some(reason)) => reason,
                Ok(None) => Some(json!({"code": "token_not_current", "message": "the token was revoked, replaced or expired before the request went"})),
                Err(error) => Some(json!({"code": "access_unavailable", "message": error.message})),
            };
            let fields = match reason {
                None => json!({"state": OperationState::HANDING}),
                Some(reason) => json!({"state": OperationState::REFUSED, "reason": reason}),
            };
            AgentOperations::change(doc, &id, &fields, now).unwrap_or(op.clone())
        })
    }

    /// The agent's operation `id` as it stands, reconciled with its scout while its answer is lost. Refused as outside the grants where it
    /// is another agent's, or where the agent no longer holds a right it was accepted under. `None`: the token is not current.
    pub fn status(&self, agent: &AgentIdentity, id: &str) -> Result<Option<Said>, AppError> {
        let now = self.app.now_whole();
        let found = self.app.admin.read(|doc| {
            self.app.agent_access.with_current(agent, now, |call| {
                let op = AgentOperations::get(doc, id)
                    .filter(|op| op.get("agentId").and_then(Value::as_str) == Some(call.identity().id.as_str()));
                let op = op.cloned().ok_or_else(AgentCall::denied)?;
                for (action, target) in Self::rights(&op) {
                    call.require(action, &target)?;
                }
                Ok(op)
            })
        });
        match found {
            Ok(None) => Ok(None),
            Ok(Some(op)) => Ok(Some(self.answer(self.settle(op)))),
            Err(error) if matches!(error.status, 403 | 404) => Ok(Some(Self::refused(error))),
            Err(error) => Err(error),
        }
    }
}
