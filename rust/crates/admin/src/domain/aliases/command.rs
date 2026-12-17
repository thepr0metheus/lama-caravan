//! The one command rule class (`AliasCommand` and `AliasCommandRule`, issue #648 step 2), shared by the `/params` editor, the agent
//! endpoints, and engine-package `legacy field mapping` checks — replacing `domain/args_template.rs`.

mod places;

use super::template::AliasTemplate;
use crate::domain::runner::RunnerRegistry;
use rules::{AppError, Coerce, ShellWord};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Stored command object for one engine ID inside an alias's `commands`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AliasCommand {
    /// Number, File, or Text command: `{"words": ["--ctx-size", "{v}"]}` (one or more `{v}`).
    Words {
        /// Command tokens with at least one `{v}` placeholder.
        words: Vec<String>,
    },
    /// File or part with alternative commands, keyed by the place on this engine ID.
    Placed {
        /// Base command used until a place is selected.
        words: Vec<String>,
        /// The base command keeps its list constraint.
        choices: Option<Vec<String>>,
        /// All three places. An empty sequence means unsupported.
        places: BTreeMap<String, Vec<String>>,
    },
    /// List command: `{"words": ["--kv", "{v}"], "choices": ["f16", "q8_0"]}`.
    List {
        /// Command tokens with at least one `{v}` placeholder.
        words: Vec<String>,
        /// Allowed list values for this engine ID.
        choices: Vec<String>,
    },
    /// Boolean command: `{"on": ["--jinja"], "off": ["--no-jinja"]}` (`off` may be empty `[]`, neither contains `{v}`).
    Switch {
        /// Words emitted when the alias is `true` (non-empty).
        on: Vec<String>,
        /// Words emitted when the alias is `false` (may be empty `[]`).
        off: Vec<String>,
    },
}

impl AliasCommand {
    /// Stored JSON including place alternatives only when declared.
    pub fn json(&self) -> Value {
        match self {
            Self::Words { words } => json!({"words": words}),
            Self::Placed { words, places, choices } => {
                let mut cmd = json!({"words": words, "places": places});
                if let Some(values) = choices {
                    Coerce::put(&mut cmd, "choices", json!(values));
                }
                cmd
            }
            Self::List { words, choices } => json!({"words": words, "choices": choices}),
            Self::Switch { on, off } => json!({"on": on, "off": off}),
        }
    }

    /// Allowed choice words when this command is a `List`.
    pub fn choices(&self) -> Option<&[String]> {
        match self {
            Self::List { choices, .. } => Some(choices.as_slice()),
            Self::Placed { choices, .. } => choices.as_deref(),
            Self::Words { .. } | Self::Switch { .. } => None,
        }
    }

    /// Only the base flags can collide in a build's current launch line.
    pub fn flags(&self) -> Vec<String> {
        self.collect_flags(false)
    }

    /// The editor, service flag check and agent search also see alternatives.
    pub(crate) fn declared_flags(&self) -> Vec<String> {
        self.collect_flags(true)
    }

    /// Patterns of the current launch command, paired with the value that selects each switch branch.
    pub(super) fn base_patterns(&self) -> Vec<(&[String], Option<bool>)> {
        match self {
            Self::Switch { on, off } => vec![(on, Some(true)), (off, Some(false))],
            Self::Words { words } | Self::Placed { words, .. } | Self::List { words, .. } => vec![(words, None)],
        }
    }

    fn collect_flags(&self, alternatives: bool) -> Vec<String> {
        let mut out = Vec::new();
        let mut lists = self.base_patterns();
        if alternatives && let Self::Placed { places, .. } = self {
            lists.extend(places.values().map(|words| (words.as_slice(), None)));
        }
        for (words, _) in lists {
            for word in words {
                if let Some(flag) = AliasCommandRule::flag_of(word)
                    && !out.iter().any(|seen| seen == flag)
                {
                    out.push(flag.to_string());
                }
            }
        }
        out
    }

    /// Render concrete argument words for `value` (`{v}` substituted whole as a single word).
    pub fn render_words(&self, value: &Value) -> Result<Vec<String>, String> {
        match self {
            Self::Words { words } | Self::Placed { words, .. } | Self::List { words, .. } => {
                let text = match value {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    _ => return Err("value must be a word".into()),
                };
                Ok(words.iter().map(|w| w.replace("{v}", &text)).collect())
            }
            Self::Switch { on, off } => match value.as_bool() {
                Some(true) => Ok(on.clone()),
                Some(false) => Ok(off.clone()),
                None => Err("boolean command requires true or false".into()),
            },
        }
    }

    /// Render an example preview object for `template`: `{"words": [...], "line": "..."}` (for `Switch`, includes `on` and `off`).
    pub fn preview_example(&self, template: &AliasTemplate) -> Value {
        match self {
            Self::Words { .. } | Self::Placed { .. } | Self::List { .. } => {
                let sample = template.sample_word(self.choices());
                let words = self.render_words(&Value::String(sample.clone())).unwrap_or_default(); // absent-ok: sample_word is always a valid string
                let mut example = json!({"words": words, "line": Self::join_shell(&words)});
                if let Self::Placed { places, .. } = self {
                    Coerce::put(&mut example, "places", Self::place_examples(places, &sample));
                }
                example
            }
            Self::Switch { on, off } => json!({
                "on": {"words": on, "line": Self::join_shell(on)},
                "off": {"words": off, "line": Self::join_shell(off)},
                "words": on,
                "line": Self::join_shell(on),
            }),
        }
    }

    fn join_shell(words: &[String]) -> String {
        words.iter().map(|w| Self::display_word(w)).collect::<Vec<_>>().join(" ")
    }

    fn display_word(word: &str) -> String {
        if word.chars().all(|c| c.is_ascii_alphanumeric() || "-_=.,/:+".contains(c)) {
            word.to_string()
        } else {
            ShellWord::quote(word)
        }
    }
}

/// Validation of alias commands and legacy package carrier templates.
pub struct AliasCommandRule;

impl AliasCommandRule {
    pub(super) const MAX_WORDS: usize = 32;
    pub(super) const MAX_WORD_CHARS: usize = 256;
    const MAX_CHOICES: usize = 64;
    const MAX_CHOICE_CHARS: usize = 80;

    /// Reserved service flags owned by Caravan on `engine` (empty when `engine` is `None`).
    pub fn reserved_flags<'a>(registry: &'a RunnerRegistry, engine: Option<&str>) -> &'a [&'static str] {
        match engine {
            None => &[],
            Some(eng) => registry.get(eng).reserved_flags(),
        }
    }

    /// Extract the flag name (`--foo` from `--foo=bar` or `--foo`) when `word` is a flag token (starts with `-` and is not a negative number).
    pub fn flag_of(word: &str) -> Option<&str> {
        if !word.starts_with('-') || word == "-" || word.as_bytes().get(1).copied().is_some_and(|b| b.is_ascii_digit()) {
            return None;
        }
        let head = word.split('=').next().unwrap_or(word);
        (!head.contains("{v}")).then_some(head)
    }

    /// Parse and validate one `command` object for `template` against the reserved service flags of `engine` (`engine_id` named in errors).
    pub fn parse(
        raw: &Value,
        template: &AliasTemplate,
        registry: &RunnerRegistry,
        engine_id: &str,
        engine: Option<&str>,
    ) -> Result<AliasCommand, AppError> {
        Self::for_alias(raw, template, None, registry, engine_id, engine)
    }

    /// The same rule checks draft, disk and the target of an engine ID copy or change.
    pub fn for_alias(
        raw: &Value,
        template: &AliasTemplate,
        part: Option<&super::AliasPart>,
        registry: &RunnerRegistry,
        engine_id: &str,
        engine: Option<&str>,
    ) -> Result<AliasCommand, AppError> {
        let obj = raw.as_object().ok_or_else(|| AppError::new(format!("{engine_id}: command must be an object")))?;
        let reserved = Self::reserved_flags(registry, engine);
        let cmd = match template {
            AliasTemplate::Boolean => {
                if obj.keys().any(|k| !matches!(k.as_str(), "on" | "off")) {
                    return Err(AppError::new(format!("{engine_id}: boolean command takes only 'on' and 'off'")));
                }
                let on = Self::read_word_list(obj.get("on"), engine_id, "on", false, Some(false))?;
                let off = match obj.get("off") {
                    None => Vec::new(),
                    Some(v) => Self::read_word_list(Some(v), engine_id, "off", true, Some(false))?,
                };
                AliasCommand::Switch { on, off }
            }
            _ => {
                let list = matches!(template, AliasTemplate::List);
                let file = matches!(template, AliasTemplate::File { .. });
                let placed = file || part.is_some();
                if obj.keys().any(|k| k != "words" && !(list && k == "choices") && !(placed && k == "places")) {
                    return Err(AppError::new(format!("{engine_id}: unexpected command field for this template")));
                }
                let words = Self::read_word_list(obj.get("words"), engine_id, "words", false, Some(true))?;
                let choices = list.then(|| Self::read_choices(obj.get("choices"), engine_id)).transpose()?;
                match (obj.get("places"), choices) {
                    (Some(raw), choices) => {
                        let places = Self::places(
                            raw,
                            engine_id,
                            if file {
                                Some(true)
                            } else if list {
                                Some(false)
                            } else {
                                None
                            },
                        )?;
                        AliasCommand::Placed { words, choices, places }
                    }
                    (None, Some(choices)) => AliasCommand::List { words, choices },
                    (None, None) => AliasCommand::Words { words },
                }
            }
        };
        for flag in cmd.declared_flags() {
            if reserved.contains(&flag.as_str()) {
                let who = engine.unwrap_or(engine_id);
                return Err(cmd.reserved_error(engine_id, &flag, who));
            }
        }
        Ok(cmd)
    }

    fn read_word_list(
        raw: Option<&Value>,
        engine_id: &str,
        field: &str,
        allow_empty: bool,
        needs_placeholder: Option<bool>,
    ) -> Result<Vec<String>, AppError> {
        let refused = |msg, key| Self::place_error(AppError::new(msg), engine_id, field, key);
        let list = raw
            .and_then(Value::as_array)
            .ok_or_else(|| refused(format!("{engine_id}: {field} must be a list of words"), "paramsPlaceList"))?;
        if list.is_empty() {
            return if allow_empty {
                Ok(Vec::new())
            } else {
                Err(AppError::new(format!("{engine_id}: {field} must contain at least one word")))
            };
        }
        if list.len() > Self::MAX_WORDS {
            return Err(refused(format!("{engine_id}: {field} cannot exceed {} words", Self::MAX_WORDS), "paramsPlaceLength"));
        }
        let mut out = Vec::with_capacity(list.len());
        let mut placeholders = 0_usize;
        for item in list {
            let word = item
                .as_str()
                .ok_or_else(|| refused(format!("{engine_id}: each item in {field} must be text"), "paramsPlaceText"))?;
            Self::check_word(word, engine_id).map_err(|e| Self::place_error(e, engine_id, field, "paramsPlaceWord"))?;
            placeholders += word.matches("{v}").count();
            out.push(word.to_string());
        }
        if !out.first().is_some_and(|first| first.starts_with('-') && first != "-") {
            return Err(refused(format!("{engine_id}: first word of {field} must start with '-'"), "paramsPlaceFlag"));
        }
        match needs_placeholder {
            Some(true) if placeholders == 0 => {
                return Err(refused(
                    format!("{engine_id}: {field} must contain at least one {{v}} placeholder"),
                    "paramsPlaceValue",
                ));
            }
            Some(false) if placeholders > 0 => {
                let prefix = if field.starts_with("places.") { "" } else { "boolean " };
                return Err(refused(format!("{engine_id}: {prefix}{field} cannot contain {{v}}"), "paramsPlaceConstant"));
            }
            _ => {}
        }
        Ok(out)
    }

    /// Validate a single command word: 1–256 printable characters, no whitespace and no control characters (quotes and braces allowed).
    pub fn check_word(word: &str, where_at: &str) -> Result<(), AppError> {
        if word.is_empty() || word.chars().count() > Self::MAX_WORD_CHARS {
            return Err(AppError::new(format!("{where_at}: word must be 1–{} characters", Self::MAX_WORD_CHARS)));
        }
        if word.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(AppError::new(format!("{where_at}: command word {word:?} cannot contain spaces or control characters")));
        }
        Ok(())
    }

    fn read_choices(raw: Option<&Value>, engine_id: &str) -> Result<Vec<String>, AppError> {
        let list = raw
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty() && a.len() <= Self::MAX_CHOICES)
            .ok_or_else(|| AppError::new(format!("{engine_id}: list command requires 1–{} choices", Self::MAX_CHOICES)))?;
        let mut choices = Vec::with_capacity(list.len());
        for item in list {
            let text = item.as_str().ok_or_else(|| AppError::new(format!("{engine_id}: choice must be text")))?;
            if text.chars().any(char::is_control) {
                return Err(AppError::new(format!("{engine_id}: choice cannot contain control characters")));
            }
            let trimmed = Coerce::strip(text);
            if trimmed.is_empty() || trimmed.chars().count() > Self::MAX_CHOICE_CHARS {
                return Err(AppError::new(format!("{engine_id}: each choice must be 1–{} characters", Self::MAX_CHOICE_CHARS)));
            }
            if choices.iter().any(|c| c == trimmed) {
                return Err(AppError::new(format!("{engine_id}: duplicate choice {trimmed:?}")));
            }
            choices.push(trimmed.to_string());
        }
        Ok(choices)
    }
}

/// Flags that the delegated alias and launch APIs leave to the operator.
pub struct OperatorFlags;

impl OperatorFlags {
    const FLAGS: &[&str] = &[
        "--trust-remote-code",
        "--lora",
        "--lora-scaled",
        "--enable-lora",
        "--lora-modules",
        "--main-gpu",
        "--split-mode",
        "--tensor-split",
    ];

    fn words(command: &Value) -> impl Iterator<Item = &str> {
        let base = ["words", "on", "off"].into_iter().filter_map(|key| command.get(key));
        let places = command.get("places").and_then(Value::as_object).into_iter().flat_map(|obj| obj.values());
        base.chain(places).filter_map(Value::as_array).flatten().filter_map(Value::as_str)
    }

    fn protected(word: &str) -> bool {
        AliasCommandRule::flag_of(word).is_some_and(|flag| Self::FLAGS.contains(&flag))
    }

    fn dynamic_flag(word: &str) -> bool {
        word.starts_with('-') && word.split('=').next().is_some_and(|name| name.contains("{v}"))
    }

    /// An agent may change neither a protected command nor the flags that a placeholder would select.
    pub fn check(alias: &Value) -> Result<(), AppError> {
        let denied = alias
            .get("commands")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|commands| commands.values())
            .flat_map(Self::words)
            .any(|word| Self::protected(word) || Self::dynamic_flag(word));
        if denied { Err(AppError::with_status("the alias contains an operator-only or variable flag", 403)) } else { Ok(()) }
    }

    /// Check both the full alias and the legacy carrier used during the transition.
    pub fn allowed_value(alias: &Value, carrier: &Value, value: Option<&Value>) -> bool {
        let words = |key| carrier.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str);
        if Self::check(alias).is_err() || words("flags").chain(words("args")).any(Self::protected) {
            return false;
        }
        let Some(value) = value else {
            return true;
        };
        let text = crate::domain::param_entries::ParamEntries::word(value);
        !words("args").any(|word| Self::protected(&word.replace("{v}", &text)))
    }
}
