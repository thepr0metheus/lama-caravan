//! Effective reasoning on the launch line. Missing and automatic are both unknown.
use crate::config::shell::ShellSplit;
use crate::domain::build_fields::{BuildFields, Field};
use serde_json::Value;

pub(crate) struct Thinking;

impl Thinking {
    fn switch(word: &str) -> Option<bool> {
        match word.trim().to_ascii_lowercase().as_str() {
            "true" | "on" | "1" => Some(true),
            "false" | "off" | "0" => Some(false),
            _ => None,
        }
    }

    fn setting(value: &Value) -> Option<bool> {
        match value {
            Value::Bool(b) => Some(*b),
            Value::String(s) => Self::switch(s),
            Value::Number(n) => Self::switch(&n.to_string()),
            _ => None,
        }
    }

    pub(crate) fn read(config: &BuildFields, line: &str) -> Option<bool> {
        let args = ShellSplit::split(line).ok()?;
        let mut selected = config.get(Field::ENABLE_THINKING).and_then(Self::setting);
        let mut words = args.iter().map(String::as_str).peekable();
        while let Some(word) = words.next() {
            let (flag, inline) = word.split_once('=').map_or((word, None), |(k, v)| (k, Some(v)));
            let mut value = || inline.or_else(|| words.next_if(|v| !v.starts_with("--")));
            match flag {
                "--reasoning" | "--thinking" => selected = value().and_then(Self::switch),
                "--disable-thinking" => selected = Some(false),
                "--enable-thinking" => selected = Some(true),
                "--reasoning-budget" if value().and_then(|s| s.parse::<i64>().ok()) == Some(0) => return Some(false),
                "--chat-template-kwargs" | "--default-chat-template-kwargs" => {
                    match value().and_then(|v| serde_json::from_str::<Value>(v).ok()) {
                        Some(Value::Object(fields)) => {
                            if let Some(v) = fields.get("enable_thinking") {
                                selected = Self::setting(v);
                            }
                        }
                        _ => selected = None,
                    }
                }
                _ => {}
            }
        }
        selected
    }
}
