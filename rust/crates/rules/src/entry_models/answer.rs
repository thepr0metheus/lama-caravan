//! The shapes the entry answers with: OpenAI's model object and its list, and Ollama's `/api/show`. These change when a
//! protocol's shape changes, not when the files are read, so they stand apart from the reading that answers from them.
//!
//! The reading is `EntryModels` (rust/crates/rules/src/entry_models.rs): nothing is decided here about what a name means —
//! the window and the kind are read from it, and an absence is answered as an absence.

use super::EntryModels;
use crate::client_deny::ClientDeny;
use crate::cloud_pools::{ContextWindow, Pool};
use crate::media_reader::MediaAnswer;
use crate::model_kind::ModelKind;
use crate::route::Route;
use serde_json::{Map, Value, json};

impl EntryModels {
    const CHAT_PATH: &'static str = "/v1/chat/completions";
    /// What the entry hands on to whoever serves a chat, in the words of OpenRouter's `supported_parameters`.
    const HANDED_ON: [&'static str; 2] = ["tools", "reasoning_effort"];

    /// One model of the list in OpenAI's shape, answered at `created`. The window is the pool's against this client's own limit, absent
    /// when neither is known: a guessed window is worse than none.
    pub fn model_object(&self, route: &Route, pool: &Pool, created: i64) -> Value {
        Value::Object(self.model_fields(route, pool, created))
    }

    fn model_fields(&self, route: &Route, pool: &Pool, created: i64) -> Map<String, Value> {
        let mut entry = Map::new();
        entry.insert("id".to_string(), json!(pool.name));
        entry.insert("object".to_string(), json!("model"));
        entry.insert("created".to_string(), json!(created));
        entry.insert("owned_by".to_string(), json!("caravan"));
        if let Some(window) = ContextWindow::effective(route.context_limit, self.window(pool), route.context_auto) {
            entry.insert("context_length".to_string(), json!(window));
            entry.insert("max_model_len".to_string(), json!(window));
        }
        if let Some(kind) = self.kind(pool) {
            entry.extend(kind.models_entry());
        }
        entry
    }

    /// `GET /v1/models`: what a client's key calls now, at `created`.
    pub fn list(&self, route: &Route, created: i64) -> Value {
        let data: Vec<Value> = self.models(&route.deny).into_iter().map(|pool| self.model_object(route, pool, created)).collect();
        json!({"object": "list", "data": data})
    }

    /// The same list with what a request under each name may carry. It is for a client that takes silence for «no»: OpenCode (#786) keeps a
    /// picture to itself unless the model names one, and offers no thinking level. `list` says what every row promises; a promise nobody gave
    /// is no refusal (docs/vision-describe.md).
    pub fn list_of_accepted(&self, route: &Route, created: i64) -> Value {
        let model = |pool: &Pool| {
            let mut entry = self.model_fields(route, pool, created);
            entry.extend(self.accepted(&route.deny, pool));
            Value::Object(entry)
        };
        let data: Vec<Value> = self.models(&route.deny).into_iter().map(model).collect();
        json!({"object": "list", "data": data})
    }

    /// What a chat's request may carry beside its words, nothing for other work. Pictures: wherever `media`, the rule a request with one
    /// meets, does not refuse it — a row reads them, a row said nothing of them, or the board's reader reads them.
    fn accepted(&self, deny: &ClientDeny, pool: &Pool) -> Map<String, Value> {
        let kind = self.kind(pool);
        let mut said = Map::new();
        if kind.as_ref().is_some_and(|kind| !kind.serves(Self::CHAT_PATH)) {
            return said;
        }
        said.insert("supported_parameters".to_string(), json!(Self::HANDED_ON));
        let picture = json!({"messages": [{"role": "user", "content": [{"type": "image_url", "image_url": {"url": "data:,"}}]}]});
        if !matches!(self.media(deny, pool, &picture), MediaAnswer::Refused(_)) {
            // absent-ok: rows that promise nothing add no word; a chat takes text by definition (`ModelKind`).
            let promised = kind.as_ref().and_then(ModelKind::takes).unwrap_or_default();
            let architecture = ModelKind::chat_architecture(promised.iter().copied().chain([Self::READER_WORD]));
            said.extend(architecture.map(|architecture| ("architecture".to_string(), architecture)));
        }
        said
    }

    /// Ollama's `/api/show` for a pool, in Ollama's shape: the window under `model_info` and as `num_ctx` in its `parameters`, the figure
    /// `/v1/models` states. A pool that states no window answers without one.
    pub fn show(&self, route: &Route, pool: &Pool) -> Value {
        let window = ContextWindow::effective(route.context_limit, self.window(pool), route.context_auto);
        let mut model_info = serde_json::Map::new();
        model_info.insert("general.architecture".to_string(), json!("caravan"));
        if let Some(window) = window {
            model_info.insert("caravan.context_length".to_string(), json!(window));
        }
        json!({
            "modelfile": "",
            "parameters": window.map_or(String::new(), |window| format!("num_ctx {window}")),
            "template": "",
            "details": {
                "parent_model": "", "format": "", "family": "caravan", "families": ["caravan"],
                "parameter_size": "", "quantization_level": "",
            },
            "model_info": model_info,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud_accounts::Credentials;
    use crate::cloud_models::ModelCatalogue;

    fn output(name: &str, facts: Value) -> Value {
        let mut out = json!({"id": format!("mm:{name}"), "upstreamType": "machine", "upstreamModel": name, "upstreamHost": "h", "upstreamPort": 1, "copyPorts": [2]});
        out.as_object_mut().unwrap().extend(facts.as_object().unwrap().clone());
        out
    }

    /// Each model with the inputs the two lists name: what every row promises, and what the entry accepts. The rest of a model is the same in both but
    /// the parameters, which a chat alone names and the second list alone.
    fn inputs(cloud: Value) -> Vec<(String, Value, Value)> {
        let outputs = json!([
            output("reads-text", json!({"jobs": ["llm"], "inputs": ["text"], "contextLength": 16384})),
            output("sees", json!({"jobs": ["llm"], "inputs": ["text", "image"]})),
            output("hears", json!({"jobs": ["llm"], "inputs": ["text", "audio"]})),
            output("said-no-inputs", json!({"jobs": ["llm"]})),
            output("said-nothing", json!({})),
            output("finds", json!({"jobs": ["embed"]})),
        ]);
        let models = EntryModels::read(
            Some(&json!([{"outputs": outputs}])),
            Some(&cloud),
            &Credentials::default(),
            ModelCatalogue::default(),
        );
        let route = Route::normalize(&json!({"label": "client", "id": "client-1", "kind": "consumer", "apiKey": "key"})).unwrap();
        let words = |entry: &Value| entry.pointer("/architecture/input_modalities").cloned().unwrap_or(Value::Null);
        let (promised, accepted) = (models.list(&route, 0), models.list_of_accepted(&route, 0));
        let rows = |list: &Value| list.get("data").and_then(Value::as_array).cloned().unwrap();
        rows(&promised)
            .iter()
            .zip(rows(&accepted))
            .map(|(one, other)| {
                let name = one.get("id").and_then(Value::as_str).unwrap().to_string();
                let parameters = (name != "finds").then(|| json!(["tools", "reasoning_effort"]));
                assert_eq!(
                    (one.get("supported_parameters"), other.get("supported_parameters")),
                    (None, parameters.as_ref()),
                    "{name}"
                );
                for field in ["id", "object", "created", "owned_by", "context_length", "max_model_len", "caravan"] {
                    assert_eq!(one.get(field), other.get(field), "{name} {field}");
                }
                (name, words(one), words(&other))
            })
            .collect()
    }

    fn row(name: &str, promised: Value, accepted: Value) -> (String, Value, Value) {
        (name.to_string(), promised, accepted)
    }

    #[test]
    fn a_client_that_reads_silence_as_no_is_told_where_a_picture_goes() {
        let on = |id: &str, name: &str| json!({"id": id, "output": format!("mm:{name}")});
        let pools = json!([{"id": "p", "name": "both", "steps": [on("a", "reads-text"), on("b", "sees")]}, {"id": "q", "name": "text", "steps": [on("a", "reads-text")]}]);
        let of = |reader: Value, bypass: bool| inputs(json!({"pools": pools, "reader": reader, "readerBypass": bypass}));
        let (text, picture) = (json!(["text"]), json!(["text", "image"]));
        let same = |name: &str, words: &Value| row(name, words.clone(), words.clone());
        let nobody_reads = of(Value::Null, true);
        assert_eq!(
            nobody_reads,
            [
                row("both", text.clone(), picture.clone()),
                same("text", &text),
                same("reads-text", &text),
                same("sees", &picture),
                same("hears", &json!(["text", "audio"])),
                row("said-no-inputs", Value::Null, picture.clone()),
                row("said-nothing", Value::Null, picture.clone()),
                same("finds", &text),
            ]
        );
        // The board's reader reads a picture for a row that cannot: such a chat takes one, and other work still takes none.
        assert_eq!(
            of(json!("sees"), true),
            [
                row("both", text.clone(), picture.clone()),
                row("text", text.clone(), picture.clone()),
                row("reads-text", text.clone(), picture.clone()),
                same("sees", &picture),
                row("hears", json!(["text", "audio"]), json!(["text", "image", "audio"])),
                row("said-no-inputs", Value::Null, picture.clone()),
                row("said-nothing", Value::Null, picture.clone()),
                same("finds", &text),
            ]
        );
        // The reader's switch is off, or the name reads no pictures: the entry refuses a picture then, and the list does not name one.
        assert_eq!(of(json!("sees"), false), nobody_reads);
        assert_eq!(of(json!("reads-text"), true), nobody_reads);
    }

    #[test]
    fn a_client_closed_to_the_reader_is_told_no_pictures() {
        let outputs = json!([
            output("reads-text", json!({"jobs": ["llm"], "inputs": ["text"]})),
            output("sees", json!({"jobs": ["llm"], "inputs": ["text", "image"]})),
        ]);
        let cloud = json!({"reader": "sees"});
        let models = EntryModels::read(
            Some(&json!([{"outputs": outputs}])),
            Some(&cloud),
            &Credentials::default(),
            ModelCatalogue::default(),
        );
        let told = |deny: Value| {
            let raw = json!({"label": "client", "id": "client-1", "kind": "consumer", "apiKey": "key", "deny": deny});
            let list = models.list_of_accepted(&Route::normalize(&raw).unwrap(), 0);
            list.pointer("/data/0/architecture/input_modalities").cloned()
        };
        assert_eq!(told(json!([])), Some(json!(["text", "image"])));
        assert_eq!(told(json!(["model:mm:sees"])), Some(json!(["text"])));
    }
}
