//! #648 removes the binding grant without replacing it with a wider alias grant.

use super::{AgentDocument, AtomicFile};
use serde_json::Value;
use std::path::Path;

pub(super) struct RetiredBindingGrants {
    changed: bool,
    lost_writers: Vec<String>,
}

impl RetiredBindingGrants {
    pub(super) fn take(accounts: &mut [Value]) -> Self {
        let mut migration = Self { changed: false, lost_writers: Vec::new() };
        for row in accounts {
            if let Some(grants) = row.get_mut("grants").and_then(Value::as_array_mut) {
                let before = grants.len();
                grants.retain(|grant| grant.get("action").and_then(Value::as_str) != Some("bindings.write"));
                if grants.len() != before {
                    migration.changed = true;
                    if !grants.iter().any(|grant| grant.get("action").and_then(Value::as_str) == Some("aliases.write")) {
                        let label = super::Coerce::text(row.get("name"));
                        let id = super::Coerce::text(row.get("id"));
                        migration.lost_writers.push(format!("{label} ({id})"));
                    }
                }
            }
        }
        migration
    }

    pub(super) fn keep(self, path: &Path, old: &[u8], doc: &AgentDocument) -> Option<()> {
        if !self.changed {
            return Some(());
        }
        let backup = path.with_extension("json.bak-before-alias-grants");
        let saved = if backup.is_file() { Ok(()) } else { AtomicFile::write_private(&backup, old) };
        if let Err(error) = saved.and_then(|()| AtomicFile::write_private(path, doc.text().as_bytes())) {
            plumbing::Log::line(&format!("agent access: could not retire the old binding grants: {error}"));
            return None;
        }
        for agent in self.lost_writers {
            plumbing::Log::line(&format!("agent access: removed the last alias writing grant from {agent}"));
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "test fixture checks fail at the mismatched record")]
    use crate::store::agent_access::AgentAccess;
    use crate::tests::TestFolder;
    use serde_json::{Value, json};

    #[test]
    fn retiring_binding_grants_preserves_tokens_and_does_not_promote_writers() {
        let folder = TestFolder::new("agent-retired-grants");
        let path = folder.path.join("agent-access.json");
        let access = AgentAccess::open(path.clone());
        let account = access.create("operator", "Binding writer", 1_000).unwrap();
        let id = account["account"]["id"].as_str().unwrap();
        let issued = access.issue("operator", id, 1, 9_000, 1_000).unwrap();
        let token = issued["token"].as_str().unwrap();
        drop(access);

        let mut old: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let read = json!({"action": "params.read", "target": {"groupId": "tabChat"}});
        old["accounts"][0]["grants"] = json!([read,
            {"action": "bindings.write", "target": {"groupId": "tabChat", "hostId": "box", "engineId": "llama-server"}}]);
        let old = old.to_string();
        std::fs::write(&path, &old).unwrap();

        let access = AgentAccess::open(path.clone());
        let identity = access.identify(&format!("Bearer {token}"), 1_001).unwrap().unwrap();
        assert_eq!(identity.grants, [read]);
        assert_eq!(std::fs::read_to_string(path.with_extension("json.bak-before-alias-grants")).unwrap(), old);
        assert!(!std::fs::read_to_string(path).unwrap().contains("bindings.write"));
    }
}
