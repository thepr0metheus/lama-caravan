//! The tools an agent's adapter offers (issue #290), as the API document names them: each route reached by an agent token says its tool
//! (`x-caravan-agent-tool`) and the actions a grant must name for it (`x-caravan-agent-actions`). The document is the one place: the
//! adapter takes the tools' names, paths and input schemas from it, and `/api/agent/me` says which of them the account's grants open.

use super::system::SystemRoutes;
use rules::AppError;
use serde_json::{Value, json};

/// The agent's tools.
pub struct AgentTools;

impl AgentTools {
    const TOOL: &'static str = "x-caravan-agent-tool";
    const ACTIONS: &'static str = "x-caravan-agent-actions";

    /// Every tool, in the document's order: `{name, method, path, actions, granted}`. `granted`: one of `grants` names an action the
    /// tool needs; a tool that needs none (the account's own facts, a check of a right) is always granted.
    pub fn listed(grants: &[Value]) -> Result<Vec<Value>, AppError> {
        let document: Value = serde_json::from_str(SystemRoutes::OPENAPI)
            .map_err(|error| AppError::with_status(format!("openapi.json does not read: {error}"), 500))?;
        let named = |action: &str| grants.iter().any(|grant| grant.get("action").and_then(Value::as_str) == Some(action));
        let operations = document.get("paths").and_then(Value::as_object).into_iter().flatten().flat_map(|(path, operations)| {
            operations.as_object().into_iter().flatten().map(move |(method, operation)| (path, method, operation))
        });
        Ok(operations
            .filter_map(|(path, method, operation)| {
                let name = operation.get(Self::TOOL)?.as_str()?;
                let actions: Vec<&str> = operation
                    .get(Self::ACTIONS)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let granted = actions.is_empty() || actions.iter().any(|action| named(action));
                Some(json!({"name": name, "method": method.to_uppercase(), "path": path, "actions": actions, "granted": granted}))
            })
            .collect())
    }
}
