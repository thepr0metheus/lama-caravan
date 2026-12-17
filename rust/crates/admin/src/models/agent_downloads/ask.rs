//! What an agent asks a download of, and the controller's refusals of it, each with its code and its words.

use crate::store::agent_access::AgentRequest;
use rules::Coerce;
use serde_json::{Map, Value, json};

/// A refusal of a model request: the status, the code an adapter acts on, the words, and the figures the words name.
#[derive(Debug)]
pub struct ModelRefusal {
    /// The HTTP status.
    pub status: u16,
    /// The code an adapter acts on.
    pub code: &'static str,
    error: String,
    extra: Map<String, Value>,
}

impl ModelRefusal {
    /// The action of every model request: one grant, apart from the drafts' and the starts' (issue #291).
    pub const ACTION: &'static str = "models.download";

    /// A refusal.
    pub fn new(status: u16, code: &'static str, error: impl Into<String>) -> Self {
        Self { status, code, error: error.into(), extra: Map::new() }
    }

    /// The refusal with one more figure.
    #[must_use]
    pub fn with(mut self, key: &str, value: Value) -> Self {
        self.extra.insert(key.to_string(), value);
        self
    }

    /// A store outside the account's grants. The words name the grant the agent lacks and who gives it; they say nothing of the store
    /// beyond the ID the agent itself sent.
    pub fn denied(store: &str) -> Self {
        Self::new(
            403,
            "insufficient_scope",
            format!(
                "this agent account holds no {} grant for store «{store}»: an administrator gives it in System → Security → Agent accounts",
                Self::ACTION
            ),
        )
    }

    /// A download job outside what the agent may cancel: one its own account did not start.
    pub fn not_yours(author: &str) -> Self {
        Self::new(
            403,
            "insufficient_scope",
            format!("an agent cancels only a download its own account started; this one was started by {author}"),
        )
    }

    /// The body of the answer.
    pub fn answer(&self) -> Value {
        let mut out = json!({"ok": false, "error": self.error, "code": self.code});
        if let Value::Object(fields) = &mut out {
            fields.extend(self.extra.clone());
        }
        out
    }
}

/// A download an agent asks for: the store it lands in, the repository, and the paths of its files as the hub's listing names them.
pub struct ModelAsk {
    /// The store's ID, the grant's target.
    pub store: String,
    /// The hub's repository.
    pub repo: String,
    /// The files' paths in the repository.
    pub paths: Vec<String>,
}

impl ModelAsk {
    const FIELDS: [&'static str; 3] = ["storeId", "repo", "files"];
    const FILES_MAX: usize = 64;

    /// The body, its shape checked before any grant is read.
    pub fn read(body: &Value) -> Result<Self, ModelRefusal> {
        let invalid = |words: String| ModelRefusal::new(400, "invalid_parameter", words);
        let said = body.as_object().ok_or_else(|| invalid("Expected an object".to_string()))?;
        if let Some(unknown) = said.keys().find(|key| !Self::FIELDS.contains(&key.as_str())) {
            return Err(invalid(format!("unknown field: {unknown}")));
        }
        let store = said.get("storeId").ok_or_else(|| invalid("storeId is required".to_string()))?;
        let store = AgentRequest::resource_id(store, "storeId").map_err(|error| invalid(error.message))?;
        let repo = Coerce::stripped(said.get("repo"));
        if repo.is_empty() {
            return Err(invalid("repo is required".to_string()));
        }
        let files = said
            .get("files")
            .and_then(Value::as_array)
            .filter(|files| (1..=Self::FILES_MAX).contains(&files.len()))
            .ok_or_else(|| invalid(format!("files must be a list of 1 to {} paths", Self::FILES_MAX)))?;
        let mut paths = Vec::with_capacity(files.len());
        for file in files {
            let path =
                file.as_str().filter(|path| !path.is_empty()).ok_or_else(|| invalid("each file is its path".to_string()))?;
            if paths.iter().any(|said: &String| said == path) {
                return Err(invalid(format!("{path} is listed twice")));
            }
            paths.push(path.to_string());
        }
        Ok(Self { store, repo, paths })
    }

    /// The grant's target.
    pub fn target(&self) -> Value {
        json!({"storeId": self.store})
    }

    /// What the journal keeps of the request: the store and the repository, never the whole body.
    pub fn journalled(&self) -> Value {
        json!({"storeId": self.store, "repo": self.repo})
    }
}
