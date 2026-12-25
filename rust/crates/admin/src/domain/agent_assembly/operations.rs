//! The operations an agent asks of assemblies (issue #289): a start, a stop or a restart, each recorded under its ID before anything is
//! handed to a scout, in the controller's document under `agentOperations`. The agent names each request by a key of its own: the same
//! key with the same request is the same operation, whatever came of the first (a retry never starts twice), and the same key with
//! another request is refused. While an operation on an assembly is under way, another one on it is refused as a conflict.

use crate::domain::param_entries::ParamEntries;
use crate::store::base::Document;
use net::{Randomness, Sha256};
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// Where an operation stands. `accepted`, `handing` and `reconciling` are under way: the first two before the scout answered, the
/// last one after an answer that was lost, until the scout's own state says what came of it. `handed`, `failed` and `refused` are
/// done: the scout took it, it did not, or the controller would not hand it.
pub struct OperationState;

impl OperationState {
    /// Recorded, the grants checked once.
    pub const ACCEPTED: &'static str = "accepted";
    /// Checked again and on its way to the scout.
    pub const HANDING: &'static str = "handing";
    /// The scout's answer was lost; what it did is read from its own state.
    pub const RECONCILING: &'static str = "reconciling";
    /// The scout took it.
    pub const HANDED: &'static str = "handed";
    /// The scout or the start refused it, or the scout's state says it did not happen.
    pub const FAILED: &'static str = "failed";
    /// The controller would not hand it: a grant, a token or the draft changed before it went.
    pub const REFUSED: &'static str = "refused";
    const UNDER_WAY: [&'static str; 3] = [Self::ACCEPTED, Self::HANDING, Self::RECONCILING];

    /// Whether an operation in `state` is still under way.
    pub fn under_way(state: &str) -> bool {
        Self::UNDER_WAY.contains(&state)
    }
}

/// The operations of every agent.
pub struct AgentOperations;

impl AgentOperations {
    const SECTION: &'static str = "agentOperations";
    /// How many operations the document keeps: the oldest that are done go first, and one under way is never dropped.
    const KEPT: usize = 256;
    const KEY_MOST: usize = 128;

    /// The agent's key of a request: 1–128 letters, digits, `-`, `_`, `.` or `:`.
    pub fn key(body: &Value) -> Result<String, AppError> {
        let key = body.get("key").and_then(Value::as_str).unwrap_or(""); // absent-ok: a missing key is refused by name below
        let fine = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_' | '.' | ':');
        if key.is_empty() || key.len() > Self::KEY_MOST || !key.chars().all(fine) {
            return Err(AppError::new("key must be 1-128 letters, digits, '-', '_', '.' or ':'"));
        }
        Ok(key.to_string())
    }

    /// What makes two requests one: the action and the body without its key, its objects in one order.
    pub fn fingerprint(action: &str, body: &Value) -> String {
        let mut said = body.clone();
        if let Some(fields) = said.as_object_mut() {
            fields.shift_remove("key");
        }
        let mut compared = json!([action, said]);
        compared.sort_all_objects();
        Sha256::of(compared.to_string().as_bytes())
    }

    fn rows(doc: &Document) -> impl Iterator<Item = &Value> {
        doc.get(Self::SECTION).and_then(Value::as_object).into_iter().flat_map(|rows| rows.values())
    }

    fn word<'row>(row: &'row Value, key: &str) -> &'row str {
        row.get(key).and_then(Value::as_str).unwrap_or("") // absent-ok: a field an operation does not say matches nothing
    }

    /// The operation `id`; none where no operation has it.
    pub fn get<'doc>(doc: &'doc Document, id: &str) -> Option<&'doc Value> {
        doc.get(Self::SECTION).and_then(|rows| rows.get(id))
    }

    /// The agent's operation of this kind (`start`, `stop`, `restart`) and key; none for a key it has not used.
    pub fn by_key<'doc>(doc: &'doc Document, agent: &str, kind: &str, key: &str) -> Option<&'doc Value> {
        Self::rows(doc)
            .find(|row| Self::word(row, "agentId") == agent && Self::word(row, "kind") == kind && Self::word(row, "key") == key)
    }

    /// An operation under way on this assembly, or on this draft before it has an assembly; none where nothing is under way.
    pub fn busy<'doc>(doc: &'doc Document, cell: Option<&str>, draft: Option<&str>) -> Option<&'doc Value> {
        Self::rows(doc).filter(|row| OperationState::under_way(Self::word(row, "state"))).find(|row| {
            cell.is_some_and(|cell| Self::word(row, "cellId") == cell)
                || draft.is_some_and(|draft| Self::word(row, "draftId") == draft)
        })
    }

    /// The newest operation on assembly `cell`; none where no operation named it.
    pub fn latest_on<'doc>(doc: &'doc Document, cell: &str) -> Option<&'doc Value> {
        Self::rows(doc).filter(|row| Self::word(row, "cellId") == cell).last()
    }

    /// A new operation, recorded as accepted: `op` and 16 hex digits for its ID.
    pub fn open(doc: &mut Document, mut row: Value, now: i64) -> Result<Value, AppError> {
        let bytes = Randomness::bytes(8).ok_or_else(|| AppError::with_status("the system gives no random bytes", 500))?;
        let id = format!("op{}", bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>());
        Coerce::put(&mut row, "id", json!(id));
        Coerce::put(&mut row, "state", json!(OperationState::ACCEPTED));
        Coerce::put(&mut row, "createdAt", json!(now));
        Coerce::put(&mut row, "updatedAt", json!(now));
        let rows = ParamEntries::section(doc, Self::SECTION)?;
        rows.insert(id, row.clone());
        while rows.len() > Self::KEPT {
            let done =
                rows.iter().find(|(_, row)| !OperationState::under_way(Self::word(row, "state"))).map(|(id, _)| id.clone());
            let Some(done) = done else { break };
            rows.shift_remove(&done);
        }
        Ok(row)
    }

    /// The operation with these fields changed and its time moved; none where it is gone.
    pub fn change(doc: &mut Document, id: &str, fields: &Value, now: i64) -> Option<Value> {
        let row = doc.get_mut(Self::SECTION).and_then(|rows| rows.get_mut(id))?;
        for (key, value) in fields.as_object().into_iter().flatten() {
            Coerce::put(row, key, value.clone());
        }
        Coerce::put(row, "updatedAt", json!(now));
        Some(row.clone())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "fixed input in a test")]

    use super::*;

    #[test]
    fn a_key_names_one_request_and_an_operation_under_way_holds_its_assembly() {
        let mut doc = Document::new();
        let row = json!({"agentId": "a", "kind": "start", "key": "k1", "cellId": "c1", "draftId": null});
        let opened = AgentOperations::open(&mut doc, row, 10).unwrap();
        let id = opened["id"].as_str().unwrap();
        assert!(id.starts_with("op") && id.len() == 18, "{id}");
        assert!(AgentOperations::by_key(&doc, "a", "start", "k1").is_some());
        assert!(AgentOperations::by_key(&doc, "b", "start", "k1").is_none(), "negative: another agent's key is its own");
        assert!(
            AgentOperations::by_key(&doc, "a", "stop", "k1").is_none(),
            "negative: a key is the agent's for one kind of request"
        );
        assert!(AgentOperations::busy(&doc, Some("c1"), None).is_some(), "accepted is under way");
        AgentOperations::change(&mut doc, id, &json!({"state": OperationState::HANDED}), 11);
        assert!(AgentOperations::busy(&doc, Some("c1"), None).is_none(), "negative: a handed operation holds nothing");
        assert_eq!(
            AgentOperations::fingerprint("x", &json!({"key": "a", "cellId": "c1"})),
            AgentOperations::fingerprint("x", &json!({"cellId": "c1", "key": "b"})),
            "the key is no part of the request"
        );
        assert!(AgentOperations::key(&json!({"key": "bad key"})).is_err(), "negative: a space");
    }

    #[test]
    fn the_document_keeps_its_newest_operations_and_never_drops_one_under_way() {
        let mut doc = Document::new();
        let first = AgentOperations::open(&mut doc, json!({"key": "under-way"}), 1).unwrap();
        for at in 0..300 {
            let row = AgentOperations::open(&mut doc, json!({"key": at.to_string()}), at).unwrap();
            AgentOperations::change(&mut doc, row["id"].as_str().unwrap(), &json!({"state": OperationState::HANDED}), at);
        }
        assert!(AgentOperations::get(&doc, first["id"].as_str().unwrap()).is_some(), "an operation under way stays");
        assert_eq!(AgentOperations::rows(&doc).count(), 256);
    }
}
