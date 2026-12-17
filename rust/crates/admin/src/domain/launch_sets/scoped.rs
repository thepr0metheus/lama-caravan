//! Engine-scoped sets use the same carrier and meaning records as the launch page.
use super::LaunchSets;
use crate::domain::aliases::Aliases;
use crate::domain::aliases::OperatorFlags;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::param_entries::ParamEntries;
use crate::domain::runner::RunnerRegistry;
use crate::store::agent_access::{AgentCall, AgentRequest};
use crate::store::base::Document;
use net::Sha256;
use rules::{AppError, PinForms};
use serde_json::{Value, json};

/// The parameters an agent may set on one engine: the launch dictionary's carriers, without what stays the operator's.
pub(crate) struct LaunchSchema<'a> {
    parameters: Vec<(&'a Value, &'a Value)>,
    delegated: bool,
}

impl<'a> LaunchSchema<'a> {
    pub(crate) fn of(engine: &str, dictionary: &'a [Value]) -> Self {
        let parameters = dictionary
            .iter()
            .filter_map(|row| {
                let carrier = row.get("carriers")?.get(engine)?;
                if carrier["documentedOnly"] == true {
                    return None;
                }
                let fields = carrier["fields"].as_array().is_some_and(|fields| !fields.is_empty());
                let args = carrier["args"].as_array().is_some_and(|args| !args.is_empty());
                let choices = carrier["choices"].as_array().is_some_and(|choices| !choices.is_empty());
                // Help can establish that a raw flag exists without defining which text it consumes.
                let kind = row.get("kind")?.get("type")?.as_str()?;
                let usable = fields || (args && (kind != "text" || choices));
                usable.then_some((row, carrier))
            })
            .collect();
        Self { parameters, delegated: false }
    }

    pub(crate) fn visible(mut self, call: &AgentCall<'_>) -> Self {
        self.delegated = true;
        self.parameters.retain(|(row, carrier)| {
            OperatorFlags::allowed_value(row, carrier, None)
                && call.allows("params.read", &json!({"groupId": row["group"]})).unwrap_or(false)
        });
        self
    }

    fn find(&self, id: &str) -> Option<(&Value, &Value)> {
        self.parameters.iter().find(|(row, _)| row["id"] == id).copied()
    }

    fn listing(&self) -> Vec<Value> {
        self.parameters.iter().map(|(row, carrier)| {
            json!({"id": row["id"], "group": row["group"], "kind": row["kind"], "label": row["label"], "labelKey": row["labelKey"],
                "choices": carrier["choices"]})
        }).collect()
    }

    pub(crate) fn check(&self, values: &Value) -> Result<(), AppError> {
        let values = values
            .as_object()
            .filter(|values| !values.is_empty())
            .ok_or_else(|| AppError::new("values must be a non-empty object"))?;
        for (id, value) in values {
            let (row, carrier) = self.find(id).ok_or_else(AgentCall::denied)?;
            if self.delegated && !OperatorFlags::allowed_value(row, carrier, Some(value)) {
                return Err(AgentCall::denied());
            }
            let choices = carrier["choices"].as_array().filter(|choices| !choices.is_empty());
            if !ParamEntries::valid(&row["kind"], value)
                || choices.is_some_and(|choices| !choices.contains(&json!(ParamEntries::word(value))))
            {
                return Err(AppError::new(format!("invalid value for {id} on this engine")));
            }
        }
        Ok(())
    }

    fn revision_inputs(&self, values: &Value) -> serde_json::Map<String, Value> {
        values
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(id, _)| {
                let (row, carrier) = self.find(id)?;
                Some((id.clone(), json!([row["kind"], row["group"], carrier])))
            })
            .collect()
    }
}

/// One engine-scoped owner set submitted by an agent.
pub struct ScopedSet<'a> {
    id: String,
    engine: String,
    body: &'a Value,
}

impl<'a> ScopedSet<'a> {
    /// Read the route's exact shape. Control fields such as source and model are set by the controller.
    pub fn read(body: &'a Value) -> Result<Self, AppError> {
        let fields = body.as_object().ok_or_else(|| AppError::new("Expected an object"))?;
        if fields.keys().any(|key| !["id", "engine", "name", "values", "revision"].contains(&key.as_str())) {
            return Err(AppError::new("Unknown launch set field"));
        }
        let id = AgentRequest::resource_id(&body["id"], "setId")?;
        ParamEntries::id(&id)?;
        let engine = AgentRequest::resource_id(&body["engine"], "engineId")?;
        Ok(Self { id, engine, body })
    }

    /// IDs for the journal, without names and values.
    pub fn target(&self) -> Value {
        json!({"engineId": self.engine, "setId": self.id})
    }

    fn granted(call: &AgentCall<'_>, engine: &str) -> Result<(), AppError> {
        call.require("sets.write", &json!({"engineId": engine}))
    }

    fn dictionary(doc: &Document, registry: &RunnerRegistry, engine: &str) -> Result<Vec<Value>, AppError> {
        if !EngineCatalog::rows(doc, registry)?.iter().any(|row| row["id"] == engine) {
            return Err(AppError::with_status("Unknown engine", 404));
        }
        Ok(Aliases::bindings(doc, registry)?.0)
    }

    /// Parameter IDs, types and choices for the engine, limited to groups the token can read.
    pub fn schema(doc: &Document, registry: &RunnerRegistry, call: &AgentCall<'_>, engine: &str) -> Result<Value, AppError> {
        Self::granted(call, engine)?;
        let dictionary = Self::dictionary(doc, registry, engine)?;
        let parameters = LaunchSchema::of(engine, &dictionary).visible(call).listing();
        Ok(json!({"ok": true, "engine": engine, "parameters": parameters}))
    }

    fn prepare(
        &self,
        doc: &Document,
        registry: &RunnerRegistry,
        call: &AgentCall<'_>,
    ) -> Result<(Value, String, bool), AppError> {
        Self::granted(call, &self.engine)?;
        let previous = doc.get("launchSets").and_then(|sets| sets.get(&self.id));
        if previous.is_some_and(|row| row["source"] != "owner" || row["engine"] != self.engine) {
            return Err(AgentCall::denied());
        }
        let dictionary = Self::dictionary(doc, registry, &self.engine)?;
        let schema = LaunchSchema::of(&self.engine, &dictionary).visible(call);
        schema.check(&self.body["values"])?;
        let row = json!({"id": self.id, "engine": self.engine, "source": "owner", "name": self.body["name"], "values": self.body["values"]});
        LaunchSets::validate(&row, &dictionary)?;
        let unchanged = previous
            .is_some_and(|previous| row.as_object().into_iter().flatten().all(|(key, value)| previous.get(key) == Some(value)));
        let mut compared = json!([previous, row, schema.revision_inputs(&self.body["values"])]);
        compared.sort_all_objects();
        Ok((row, Sha256::of(compared.to_string().as_bytes()), unchanged))
    }

    /// Rehearse against the same launch dictionary and existing set that save will check.
    pub fn preview(&self, doc: &Document, registry: &RunnerRegistry, call: &AgentCall<'_>) -> Result<Value, AppError> {
        let (row, revision, unchanged) = self.prepare(doc, registry, call)?;
        Ok(json!({"ok": true, "status": "ready", "set": row, "revision": revision, "unchanged": unchanged}))
    }

    /// Compare the revision inside the store lock. An identical retry changes nothing.
    pub fn save(
        &self,
        doc: &mut Document,
        registry: &RunnerRegistry,
        call: &AgentCall<'_>,
        stamp: &str,
    ) -> Result<Value, AppError> {
        let (row, revision, unchanged) = self.prepare(doc, registry, call)?;
        let expected = self
            .body
            .get("revision")
            .and_then(Value::as_str)
            .filter(|word| PinForms::sha256(word))
            .ok_or_else(|| AppError::new("revision from preview is required"))?;
        if !unchanged && revision != expected {
            return Err(AppError::with_status("The set or its launch schema changed. Preview it again.", 409));
        }
        let row = if unchanged {
            doc.get("launchSets").and_then(|sets| sets.get(&self.id)).cloned().ok_or_else(AgentCall::denied)?
        } else {
            LaunchSets::put(doc, registry, row, "", stamp)?
        };
        Ok(json!({"ok": true, "status": "saved", "set": row, "unchanged": unchanged}))
    }
}
