//! Alias value templates (`number`, `boolean`, `file`, `list`, `text`, issue #648 step 2): validation of the template definition, value
//! checks in assemblies and launch sets, example probe values for command previews, and transitional projection to legacy `kind`.

use rules::{AppError, Coerce};
use serde_json::{Map, Number, Value, json};

/// Value template of an alias record.
#[derive(Debug, Clone, PartialEq)]
pub enum AliasTemplate {
    /// Numeric word (`"0.70"` stays `"0.70"`), optional unit and bounds, optional integer-only constraint.
    Number {
        /// Whether only integer values are accepted.
        integer: bool,
        /// Lower bound, when given.
        min: Option<f64>,
        /// Upper bound, when given.
        max: Option<f64>,
        /// Optional human unit label (`MiB`, `GiB`, `tokens`, …).
        unit: Option<String>,
    },
    /// On/off boolean (`true` or `false`).
    Boolean,
    /// File path ending with one of `extensions` (such as `.gguf`).
    File {
        /// Allowed file endings, each starting with `.`.
        extensions: Vec<String>,
    },
    /// Choice list whose allowed words live per engine ID inside `commands[eid].choices`.
    List,
    /// Free text up to 160 characters without control characters.
    Text,
}

impl AliasTemplate {
    const UNIT_MAX: usize = 24;
    const EXT_MAX: usize = 24;
    const EXT_COUNT_MAX: usize = 16;
    const TEXT_MAX: usize = 160;

    /// Parse and validate a `template` JSON object.
    pub fn read(raw: Option<&Value>) -> Result<Self, AppError> {
        let obj = raw.and_then(Value::as_object).ok_or_else(|| AppError::new("template must be an object"))?;
        match obj.get("type").and_then(Value::as_str) {
            Some("number") => Self::read_number(obj),
            Some("boolean") => Ok(Self::Boolean),
            Some("file") => Self::read_file(obj),
            Some("list") => Ok(Self::List),
            Some("text") => Ok(Self::Text),
            _ => Err(AppError::new("template.type must be number, boolean, file, list, or text")),
        }
    }

    fn read_number(obj: &Map<String, Value>) -> Result<Self, AppError> {
        let integer = match obj.get("integer") {
            None => false,
            Some(Value::Bool(flag)) => *flag,
            Some(_) => return Err(AppError::new("template.integer must be a boolean")),
        };
        let min = Self::read_bound(obj.get("min"), "template.min", integer)?;
        let max = Self::read_bound(obj.get("max"), "template.max", integer)?;
        if let (Some(lo), Some(hi)) = (min, max)
            && lo > hi
        {
            return Err(AppError::new("template.min cannot exceed template.max"));
        }
        let unit = match obj.get("unit") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => {
                if s.chars().any(char::is_control) {
                    return Err(AppError::new("template.unit cannot contain control characters"));
                }
                let trimmed = Coerce::strip(s);
                if trimmed.is_empty() {
                    None
                } else if trimmed.chars().count() > Self::UNIT_MAX {
                    return Err(AppError::new(format!("template.unit must be at most {} characters", Self::UNIT_MAX)));
                } else {
                    Some(trimmed.to_string())
                }
            }
            Some(_) => return Err(AppError::new("template.unit must be text or null")),
        };
        Ok(Self::Number { integer, min, max, unit })
    }

    fn read_bound(raw: Option<&Value>, label: &str, integer: bool) -> Result<Option<f64>, AppError> {
        let Some(v) = raw.filter(|v| !v.is_null()) else {
            return Ok(None);
        };
        let num =
            v.as_f64().filter(|n| n.is_finite()).ok_or_else(|| AppError::new(format!("{label} must be a finite number")))?;
        if integer && num.fract() != 0.0 {
            return Err(AppError::new(format!("{label} must be an integer when integer is true")));
        }
        Ok(Some(num))
    }

    fn read_file(obj: &Map<String, Value>) -> Result<Self, AppError> {
        let list = obj
            .get("extensions")
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty() && a.len() <= Self::EXT_COUNT_MAX)
            .ok_or_else(|| AppError::new("file template requires 1–16 extensions"))?;
        let mut extensions = Vec::with_capacity(list.len());
        for item in list {
            let ext = item.as_str().map(Coerce::strip).unwrap_or("");
            let valid = ext.starts_with('.')
                && ext.len() >= 2
                && ext.chars().count() <= Self::EXT_MAX
                && !ext.chars().any(|c| c.is_whitespace() || c.is_control() || c == '/' || c == '\\');
            if !valid {
                return Err(AppError::new(format!("invalid file extension {ext:?}: start with '.' without spaces or slashes")));
            }
            let lower = ext.to_ascii_lowercase();
            if !extensions.contains(&lower) {
                extensions.push(lower);
            }
        }
        Ok(Self::File { extensions })
    }

    /// Stored JSON representation of the template.
    pub fn json(&self) -> Value {
        match self {
            Self::Number { integer, min, max, unit } => {
                let mut map = Map::new();
                map.insert("type".into(), json!("number"));
                map.insert("integer".into(), json!(integer));
                if let Some(lo) = min {
                    map.insert("min".into(), Self::num_json(*lo, *integer));
                }
                if let Some(hi) = max {
                    map.insert("max".into(), Self::num_json(*hi, *integer));
                }
                if let Some(u) = unit {
                    map.insert("unit".into(), json!(u));
                }
                Value::Object(map)
            }
            Self::Boolean => json!({"type": "boolean"}),
            Self::File { extensions } => json!({"type": "file", "extensions": extensions}),
            Self::List => json!({"type": "list"}),
            Self::Text => json!({"type": "text"}),
        }
    }

    fn num_json(n: f64, integer: bool) -> Value {
        if (integer || n.fract() == 0.0) && n.abs() <= 9_007_199_254_740_991.0 {
            json!(n as i64)
        } else {
            Number::from_f64(n).map_or(Value::Null, Value::Number)
        }
    }

    /// Validate a stored or submitted value against this template (`choices` supplied for `List` when checking against an engine ID).
    pub fn check_value(&self, value: &Value, choices: Option<&[String]>) -> Result<(), String> {
        self.check_input(value, choices).map_err(|error| error.message)
    }

    /// Preserve the exact rule for clients which can translate a placement refusal.
    pub(super) fn check_input(&self, value: &Value, choices: Option<&[String]>) -> Result<(), AppError> {
        match self {
            Self::Number { integer, min, max, .. } => Self::check_number_value(value, *integer, *min, *max),
            Self::Boolean => {
                if value.is_boolean() {
                    Ok(())
                } else {
                    Err(AppError::new("boolean alias requires true or false")
                        .said("bvNotSwitch", std::iter::empty::<(&str, &str)>()))
                }
            }
            Self::File { extensions } => {
                let path = value.as_str().filter(|s| !s.is_empty() && !s.chars().any(char::is_control)).ok_or_else(|| {
                    AppError::new("file alias requires a non-empty file path")
                        .said("trainPath", std::iter::empty::<(&str, &str)>())
                })?;
                let lower = path.to_ascii_lowercase();
                if extensions.iter().any(|ext| lower.ends_with(ext)) {
                    Ok(())
                } else {
                    Err(AppError::new(format!("file path must end with {}", extensions.join(", ")))
                        .said("bvFileExtension", [("ext", extensions.join(", "))]))
                }
            }
            Self::List => {
                let word = value.as_str().filter(|s| !s.is_empty() && !s.chars().any(char::is_control)).ok_or_else(|| {
                    AppError::new("list alias requires a non-empty choice word")
                        .said("bvNotChoice", std::iter::empty::<(&str, &str)>())
                })?;
                if let Some(allowed) = choices
                    && !allowed.iter().any(|c| c == word)
                {
                    return Err(AppError::new(format!("{word:?} is not among allowed choices [{}]", allowed.join(", ")))
                        .said("trainChoices", [("word", word.to_string()), ("choices", allowed.join(", "))]));
                }
                Ok(())
            }
            Self::Text => {
                let ok = value
                    .as_str()
                    .is_some_and(|s| !s.is_empty() && s.chars().count() <= Self::TEXT_MAX && !s.chars().any(char::is_control));
                if ok {
                    Ok(())
                } else {
                    Err(AppError::new(format!("text value must be 1–{} characters without control characters", Self::TEXT_MAX))
                        .said("bvTextLength", [("n", Self::TEXT_MAX.to_string())]))
                }
            }
        }
    }

    fn check_number_value(value: &Value, integer: bool, min: Option<f64>, max: Option<f64>) -> Result<(), AppError> {
        let (parsed, is_int_spelling) = match value {
            Value::String(word) => {
                let trimmed = word.trim();
                if trimmed.is_empty() || trimmed != word {
                    return Err(AppError::new("numeric value word must have no surrounding whitespace")
                        .said("bvNotNumber", std::iter::empty::<(&str, &str)>()));
                }
                let n = word.parse::<f64>().ok().filter(|n| n.is_finite()).ok_or_else(|| {
                    AppError::new(format!("{word:?} is not a number")).said("bvNotNumber", std::iter::empty::<(&str, &str)>())
                })?;
                let int_word = word.parse::<i64>().is_ok();
                (n, int_word)
            }
            Value::Number(num) => {
                let n = num.as_f64().filter(|n| n.is_finite()).ok_or_else(|| {
                    AppError::new("value is not a finite number").said("bvNotNumber", std::iter::empty::<(&str, &str)>())
                })?;
                (n, num.is_i64() || num.is_u64() || n.fract() == 0.0)
            }
            _ => {
                return Err(
                    AppError::new("numeric alias requires a number word").said("bvNotNumber", std::iter::empty::<(&str, &str)>())
                );
            }
        };
        if integer && (!is_int_spelling || parsed.fract() != 0.0) {
            return Err(AppError::new("alias accepts integers only").said("bvNotInteger", std::iter::empty::<(&str, &str)>()));
        }
        if let Some(lo) = min
            && parsed < lo
        {
            return Err(AppError::new(format!("value {parsed} is below min {lo}"))
                .said("trainMinimum", [("value", parsed.to_string()), ("limit", lo.to_string())]));
        }
        if let Some(hi) = max
            && parsed > hi
        {
            return Err(AppError::new(format!("value {parsed} exceeds max {hi}"))
                .said("trainMaximum", [("value", parsed.to_string()), ("limit", hi.to_string())]));
        }
        Ok(())
    }

    /// Sample value word used to render an example command line in `/api/aliases/preview`.
    pub fn sample_word(&self, choices: Option<&[String]>) -> String {
        match self {
            Self::Number { integer, min, max, .. } => {
                let sample = match (*min, *max) {
                    (Some(lo), Some(hi)) if lo <= 1.0 && 1.0 <= hi => 1.0,
                    (Some(lo), _) => lo,
                    (None, Some(hi)) if hi < 1.0 => hi,
                    _ => 1.0,
                };
                if *integer || sample.fract() == 0.0 { format!("{}", sample as i64) } else { format!("{sample}") }
            }
            Self::Boolean => "true".into(),
            Self::File { extensions } => format!("model{}", extensions.first().map_or(".gguf", String::as_str)),
            Self::List => choices.and_then(|c| c.first()).cloned().unwrap_or_else(|| "auto".into()),
            Self::Text => "value".into(),
        }
    }

    /// Value type of an agent's launch-set parameter.
    pub fn agent_kind(&self) -> Value {
        match self {
            Self::Number { integer, min, max, .. } => {
                let mut map = Map::new();
                map.insert("type".into(), json!(if *integer { "integer" } else { "number" }));
                map.insert("min".into(), Self::num_json(min.unwrap_or(-1_000_000_000.0), *integer));
                map.insert("max".into(), Self::num_json(max.unwrap_or(1_000_000_000.0), *integer));
                Value::Object(map)
            }
            Self::Boolean => json!({"type": "boolean"}),
            Self::File { .. } | Self::List | Self::Text => json!({"type": "text"}),
        }
    }
}
