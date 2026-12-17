//! The reasoning controls a request actually carries, not proof of a model's current phase.

use crate::{Coerce, RequestJson};
use serde_json::{Map, Value, json};

/// One vocabulary for requested and forwarded reasoning metadata.
pub struct Reasoning;

impl Reasoning {
    const SWITCHES: [&'static str; 2] = ["/enable_thinking", "/chat_template_kwargs/enable_thinking"];
    const EFFORTS: [&'static str; 8] = ["none", "minimal", "low", "medium", "high", "xhigh", "max", "auto"];

    /// A JSON object's controls; non-JSON and other JSON values are unobserved.
    pub fn body(body: &[u8]) -> Option<Value> {
        let payload = RequestJson::read(body)?;
        payload.is_object().then(|| Self::of(&payload))
    }

    fn switches(payload: &Value) -> (Map<String, Value>, Vec<&'static str>) {
        let mut fields = Map::new();
        let mut modes = Vec::new();
        for pointer in Self::SWITCHES {
            if let Some(value) = payload.pointer(pointer) {
                fields.insert(pointer.to_string(), value.as_bool().map_or(Value::Null, Value::Bool));
                modes.push(match value.as_bool() {
                    Some(true) => "on",
                    Some(false) => "off",
                    None => "unknown",
                });
            }
        }
        if let Some(value) = payload.pointer("/thinking/type") {
            let word = value.as_str().unwrap_or("");
            fields.insert("/thinking/type".to_string(), json!(Coerce::first_letters(word, 32)));
            modes.push(match word {
                "enabled" => "on",
                "disabled" => "off",
                "adaptive" => "auto",
                _ => "unknown",
            });
        }
        (fields, modes)
    }

    /// Scalars only: reasoning text, arbitrary objects and messages never enter these metadata.
    pub fn of(payload: &Value) -> Value {
        if !payload.is_object() {
            return json!({"mode": "unknown"});
        }
        let (mut fields, mut modes) = Self::switches(payload);
        let mut efforts = Vec::new();
        for pointer in ["/reasoning_effort", "/reasoning/effort", "/output_config/effort"] {
            if let Some(value) = payload.pointer(pointer) {
                let word = value.as_str().map(Coerce::strip).unwrap_or("");
                let word = Coerce::first_letters(word, 32).to_string();
                fields.insert(pointer.to_string(), json!(word));
                efforts.push(word);
            }
        }
        let mut out = Map::new();
        if let Some(effort) = efforts.first() {
            out.insert("effort".to_string(), json!(effort));
        }
        let mut budgets = Vec::new();
        for pointer in ["/thinking/budget_tokens", "/thinking_budget", "/reasoning/max_tokens"] {
            if let Some(value) = payload.pointer(pointer) {
                fields.insert(pointer.to_string(), value.as_u64().map_or(Value::Null, |value| json!(value)));
                if let Some(budget) = value.as_u64() {
                    budgets.push(budget);
                    out.insert("budgetTokens".to_string(), json!(budget));
                } else {
                    modes.push("unknown");
                }
            }
        }
        let mode = if efforts.windows(2).any(|pair| pair.first() != pair.get(1))
            || budgets.windows(2).any(|pair| pair.first() != pair.get(1))
        {
            "conflict"
        } else if modes.contains(&"unknown") {
            "unknown"
        } else if modes.windows(2).any(|pair| pair.first() != pair.get(1)) {
            "conflict"
        } else if let Some(mode) = modes.first() {
            mode
        } else if let Some(effort) = efforts.first() {
            match effort.as_str() {
                "none" => "off",
                "auto" => "auto",
                word if Self::EFFORTS.contains(&word) => "on",
                _ => "unknown",
            }
        } else if fields.is_empty() {
            "default"
        } else {
            "specified"
        };
        out.insert("mode".to_string(), json!(mode));
        if !fields.is_empty() {
            out.insert("fields".to_string(), Value::Object(fields));
        }
        Value::Object(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absence_is_not_off_and_minimal_is_not_universally_disabled() {
        assert_eq!(Reasoning::of(&json!({})), json!({"mode":"default"}));
        assert!(Reasoning::body(b"broken").is_none());
        assert_eq!(Reasoning::of(&json!({"reasoning_effort":"minimal"}))["mode"], "on");
        assert_eq!(Reasoning::of(&json!({"reasoning_effort":"none"}))["mode"], "off");
        assert_eq!(Reasoning::of(&json!({"reasoning_effort":"mystery"}))["mode"], "unknown");
    }

    #[test]
    fn explicit_switches_budgets_and_conflicts_keep_their_own_meaning() {
        let sent = Reasoning::of(&json!({"reasoning_effort":"minimal", "chat_template_kwargs":{"enable_thinking":false}}));
        assert_eq!(sent["mode"], "off");
        assert_eq!(sent["effort"], "minimal");
        let budget = Reasoning::of(&json!({"thinking":{"type":"enabled","budget_tokens":8192}}));
        assert_eq!(budget["budgetTokens"], 8192);
        assert_eq!(budget["mode"], "on");
        assert!(budget.get("effort").is_none());
        assert_eq!(Reasoning::of(&json!({"thinking_budget":0}))["mode"], "specified");
        assert_eq!(Reasoning::of(&json!({"enable_thinking":"false"}))["mode"], "unknown");
        assert_eq!(Reasoning::of(&json!({"enable_thinking":true,"thinking":{"type":"disabled"}}))["mode"], "conflict");
        assert_eq!(Reasoning::of(&json!({"reasoning_effort":"high","reasoning":{"effort":"low"}}))["mode"], "conflict");
        assert!(!budget.to_string().contains("messages"));
    }
}
