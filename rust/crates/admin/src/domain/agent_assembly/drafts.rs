//! The drafts agents keep (issue #288), in the controller's document under `agentDrafts`: each with its author and its revision. A
//! draft changes no start and no autostart; it is what a start of the agent's own draft will run (#289), at the revision it names. A
//! draft belongs to the account that saved it, and another account's draft is refused as a target outside its grants is: the same
//! words, nothing of it said.

use super::draft::{DraftAsk, DraftPlan};
use crate::domain::param_entries::ParamEntries;
use crate::store::agent_access::AgentCall;
use crate::store::base::Document;
use net::Randomness;
use rules::AppError;
use serde_json::{Value, json};

/// The drafts of every agent.
pub struct AgentDrafts;

impl AgentDrafts {
    const SECTION: &'static str = "agentDrafts";
    /// How many drafts one account keeps: a bound on what an agent can write into the controller's document.
    const PER_AGENT: usize = 64;
    /// What a draft keeps of its plan; the rest of its record is its identity, its author and its times.
    const CONTENT: [&'static str; 8] = ["hostId", "engineId", "modelId", "gpuUuids", "setId", "values", "fields", "name"];

    fn rows(doc: &Document) -> impl Iterator<Item = &Value> {
        doc.get(Self::SECTION).and_then(Value::as_object).into_iter().flat_map(|rows| rows.values())
    }

    fn author(row: &Value) -> &str {
        row.get("author").and_then(|author| author.get("agentId")?.as_str()).unwrap_or("") // absent-ok: a draft with no author is nobody's
    }

    /// The kept draft `id` when it is this account's; none when there is no such draft; refused when it is another account's.
    pub fn owned<'doc>(doc: &'doc Document, id: &str, call: &AgentCall<'_>) -> Result<Option<&'doc Value>, AppError> {
        match doc.get(Self::SECTION).and_then(|rows| rows.get(id)) {
            None => Ok(None),
            Some(row) if Self::author(row) == call.identity().id => Ok(Some(row)),
            Some(_) => Err(AgentCall::denied()),
        }
    }

    /// This account's drafts on machine `host`, newest first, as a catalog lists them.
    pub fn mine(doc: &Document, call: &AgentCall<'_>, host: &str) -> Vec<Value> {
        let mut rows: Vec<&Value> =
            Self::rows(doc).filter(|row| Self::author(row) == call.identity().id && row["hostId"] == host).collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row["updatedAt"].as_i64()));
        rows.into_iter()
            .map(|row| {
                json!({"id": row["id"], "revision": row["revision"], "name": row["name"], "engineId": row["engineId"],
                    "modelId": row["modelId"], "gpuUuids": row["gpuUuids"], "setId": row["setId"], "updatedAt": row["updatedAt"]})
            })
            .collect()
    }

    fn same(row: &Value, content: &Value) -> bool {
        Self::CONTENT.iter().all(|key| row.get(*key) == content.get(*key))
    }

    /// Saves the plan under the revision the agent read. A retry of the very same content changes nothing and answers the revision it
    /// has; a kept draft that changed since the agent read it is a conflict; a new draft starts at revision 1, under the agent's ID for
    /// it or one the controller makes.
    pub fn save(doc: &mut Document, ask: &DraftAsk, plan: &DraftPlan, call: &AgentCall<'_>, now: i64) -> Result<Value, AppError> {
        let kept = match ask.id() {
            Some(id) => Self::owned(doc, id, call)?.cloned(),
            None => None,
        };
        if let Some(row) = &kept {
            if Self::same(row, &plan.content) {
                return Ok(Self::answer(row.clone(), true, plan));
            }
            if ask.revision() != row["revision"].as_u64() {
                return Err(AppError::with_status("the draft changed: read its current revision", 409));
            }
        } else if ask.revision().is_some() {
            // A revision of a draft that is not kept is a draft that went: the same refusal as one that is not the agent's.
            return Err(AgentCall::denied());
        }
        let agent = call.identity();
        if kept.is_none() && Self::rows(doc).filter(|row| Self::author(row) == agent.id).count() >= Self::PER_AGENT {
            return Err(AppError::with_status(format!("an agent keeps at most {} drafts", Self::PER_AGENT), 409));
        }
        let id = match ask.id() {
            Some(id) => id.to_string(),
            None => Self::fresh_id()?,
        };
        let revision = kept.as_ref().and_then(|row| row["revision"].as_u64()).map_or(1, |revision| revision + 1);
        let created = kept.as_ref().and_then(|row| row["createdAt"].as_i64()).unwrap_or(now); // absent-ok: a new draft is created now
        let mut row = json!({"id": id, "revision": revision, "author": {"agentId": agent.id, "name": agent.name},
            "createdAt": created, "updatedAt": now});
        // The assembly a start of the draft made is the draft's, whatever revision it moves to (issue #289).
        if let Some(cell) = kept.as_ref().and_then(|row| row.get("cellId")).filter(|cell| cell.is_string()) {
            rules::Coerce::put(&mut row, "cellId", cell.clone());
        }
        for key in Self::CONTENT {
            if let Some(value) = plan.content.get(key) {
                rules::Coerce::put(&mut row, key, value.clone());
            }
        }
        ParamEntries::section(doc, Self::SECTION)?.insert(id, row.clone());
        Ok(Self::answer(row, false, plan))
    }

    /// Whether cell `cell` is the assembly a start of one of `agent`'s drafts made.
    pub fn owns_cell(doc: &Document, agent: &str, cell: &str) -> bool {
        Self::rows(doc).any(|row| Self::author(row) == agent && row.get("cellId").and_then(Value::as_str) == Some(cell))
    }

    /// The assembly the first start of draft `id` made: the draft's from then on, started again by its next starts.
    pub fn assign_cell(doc: &mut Document, id: &str, cell: &str) {
        if let Some(row) = doc.get_mut(Self::SECTION).and_then(|rows| rows.get_mut(id)) {
            rules::Coerce::put(row, "cellId", json!(cell));
        }
    }

    fn answer(row: Value, unchanged: bool, plan: &DraftPlan) -> Value {
        json!({"ok": true, "status": "saved", "draft": row, "unchanged": unchanged, "ready": plan.reasons.is_empty(),
            "reasons": plan.reasons})
    }

    /// `d` and 16 hex digits: a data key, never a path.
    fn fresh_id() -> Result<String, AppError> {
        let bytes = Randomness::bytes(8).ok_or_else(|| AppError::with_status("the system gives no random bytes", 500))?;
        Ok(format!("d{}", bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>()))
    }
}
