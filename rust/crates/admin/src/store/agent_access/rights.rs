//! Recognized delegated actions and the exact resources a grant for each action names.

use rules::AppError;
use serde_json::{Map, Value, json};

/// A typed authorization target, normalized before a grant is stored or checked.
pub struct AgentRequest {
    /// The delegated action.
    pub action: &'static str,
    /// The action's resource identifiers.
    pub target: Map<String, Value>,
}

impl AgentRequest {
    const GRANTS_MAX: usize = 128;
    const ID_MAX: usize = 512;
    const GPU_MAX: usize = 16;
    const GPU: &'static str = "gpuUuids";
    const PLACEMENT: &[&str] = &["hostId", "engineId", "modelId", Self::GPU];
    const ACTIONS: &[(&str, &[&str])] = &[
        ("catalog.read", &["hostId"]),
        ("params.read", &["groupId"]),
        ("aliases.write", &["groupId"]),
        ("sets.write", &["engineId"]),
        // The operator's list of weight endings (#722): one list for the whole caravan, so a grant for it names no resource at all.
        ("weightEndings.write", &[]),
        ("nominations.write", &[]),
        ("nominations.results", &[]),
        // Engine ID custom launch & versioned adapters (#719): caravan-wide grants, with strict self-review prohibition on agents.
        ("engine_ids.write", &[]),
        ("engine_ids.review", &[]),
        // The engine IDs a model is marked for (#720): one set of marks for the whole caravan, so a grant for it names no resource.
        ("model_fits.write", &[]),
        ("drafts.prepare", Self::PLACEMENT),
        ("assemblies.start", Self::PLACEMENT),
        ("assemblies.startAssigned", &["hostId", "engineId", "modelId", Self::GPU, "cellId"]),
        ("assemblies.stop", &["hostId", "cellId"]),
        ("assemblies.restart", &["hostId", "cellId"]),
        ("models.download", &["storeId"]),
    ];

    /// The action and field names the editor draws from the same table the controller enforces.
    pub fn choices() -> Vec<Value> {
        Self::ACTIONS.iter().map(|(id, fields)| json!({"id": id, "fields": fields})).collect()
    }

    /// A bounded resource ID that is safe to include in the journal.
    pub fn resource_id(value: &Value, field: &str) -> Result<String, AppError> {
        value
            .as_str()
            .filter(|text| {
                !text.is_empty()
                    && text.len() <= Self::ID_MAX
                    && text.trim() == *text
                    && !text.chars().any(char::is_control)
                    && !text.split_ascii_whitespace().any(super::AgentAccess::is_token)
            })
            .map(str::to_string)
            .ok_or_else(|| AppError::new(format!("{field} must be a resource ID")))
    }

    fn gpus(value: &Value) -> Result<Value, AppError> {
        let list = value
            .as_array()
            .filter(|items| items.len() <= Self::GPU_MAX)
            .ok_or_else(|| AppError::new("gpuUuids must be a list of up to 16 GPU UUIDs"))?;
        let mut ids = list.iter().map(|value| Self::resource_id(value, Self::GPU)).collect::<Result<Vec<_>, _>>()?;
        ids.sort_unstable();
        if ids.windows(2).any(|pair| pair.first() == pair.last()) {
            return Err(AppError::new("gpuUuids has a duplicate GPU"));
        }
        Ok(json!(ids))
    }

    /// Reads one grant or one access check. Empty GPU lists name CPU explicitly, and only for placement actions.
    pub fn read(value: &Value) -> Result<Self, AppError> {
        let said = value
            .as_object()
            .filter(|row| row.len() == 2)
            .ok_or_else(|| AppError::new("an agent permission needs action and target"))?;
        let action = said.get("action").and_then(Value::as_str);
        let (action, fields) = Self::ACTIONS
            .iter()
            .copied()
            .find(|(id, _)| action == Some(*id))
            .ok_or_else(|| AppError::new("unknown agent action"))?;
        let raw = said
            .get("target")
            .and_then(Value::as_object)
            .filter(|scope| scope.len() == fields.len())
            .ok_or_else(|| AppError::new("target must have exactly the fields of the action"))?;
        let mut target = Map::new();
        for &field in fields {
            let value = raw.get(field).ok_or_else(|| AppError::new(format!("target needs {field}")))?;
            let cleaned = if field == Self::GPU { Self::gpus(value)? } else { json!(Self::resource_id(value, field)?) };
            target.insert(field.to_string(), cleaned);
        }
        Ok(Self { action, target })
    }

    /// A complete replacement for the rights of one agent.
    pub fn grants(value: &Value) -> Result<Vec<Value>, AppError> {
        let rows = value
            .as_array()
            .filter(|rows| rows.len() <= Self::GRANTS_MAX)
            .ok_or_else(|| AppError::new("grants must be a list of up to 128 permissions"))?;
        let mut grants = Vec::with_capacity(rows.len());
        for row in rows {
            let grant = Self::read(row)?;
            let item = json!({"action": grant.action, "target": grant.target});
            if grants.contains(&item) {
                return Err(AppError::new("the same agent permission is listed twice"));
            }
            grants.push(item);
        }
        Ok(grants)
    }

    /// One grant must cover the whole target. GPU access never implies CPU access, and grants are never combined.
    pub fn allowed(&self, grants: &[Value]) -> bool {
        grants.iter().any(|grant| {
            grant["action"] == self.action
                && grant["target"].as_object().is_some_and(|scope| {
                    scope.len() == self.target.len()
                        && self.target.iter().all(|(field, requested)| {
                            scope.get(field).is_some_and(|permitted| {
                                if field == Self::GPU { Self::gpu_covered(requested, permitted) } else { requested == permitted }
                            })
                        })
                })
        })
    }

    fn gpu_covered(request: &Value, grant: &Value) -> bool {
        let (Some(ask), Some(allow)) = (request.as_array(), grant.as_array()) else {
            return false;
        };
        ask.is_empty() == allow.is_empty() && ask.iter().all(|id| allow.contains(id))
    }
}
