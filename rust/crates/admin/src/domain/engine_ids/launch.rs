//! Custom launch configuration stored on an engine ID (`engineIds.ids[*].launch`, issue #719).
//!
//! When an engine ID carries `launch`, it runs its own command line (with Caravan placeholders) and readiness path instead of
//! relying solely on a runner compiled into `RunnerRegistry`.

use super::adapter::EngineIdAdapter;
use super::{CommandOffers, EngineIds};
use crate::config::shown::ShownLine;
use crate::config::shown::viewer::ViewerSight;
use crate::domain::aliases::agent::AgentAliases;
use crate::store::{agent_access::AgentCall, base::Document};
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};

/// Custom launch configuration held on an engine ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineIdLaunch {
    /// Launch command template with Caravan placeholders.
    pub command: String,
    /// Readiness HTTP path (default `"/health"`).
    pub health: String,
    /// Optional versioned adapter files delivered to the scout.
    pub adapter: Option<EngineIdAdapter>,
}

impl EngineIds {
    /// `answer` with its engine IDs, a list of them or one, as the agent of `call` reads them: what it may not change it reads with the keys hidden (#772).
    pub fn read_by(call: &AgentCall<'_>, doc: &Document, mut answer: Value) -> Value {
        for (name, said) in answer.as_object_mut().into_iter().flatten() {
            match name.as_str() {
                "engineIds" => said.as_array_mut().into_iter().flatten().for_each(|row| Self::row_read_by(call, doc, row)),
                "engineId" => Self::row_read_by(call, doc, said),
                _ => {}
            }
        }
        answer
    }

    /// One of them: its launch, without the right to write lines, and each command offered for an alias of `doc`, without the right to change that alias. Who
    /// reviews an adapter reads how it is started, but for the keys in that. Anybody else reads which program starts: a key under a name that says nothing
    /// cannot be told from the other words.
    fn row_read_by(call: &AgentCall<'_>, doc: &Document, row: &mut Value) {
        if let Some(launch) = row.get_mut("launch").and_then(Value::as_object_mut).filter(|_| !call.holds_any("engine_ids.write"))
        {
            let line = if call.holds_any("engine_ids.review") { ShownLine::text } else { ShownLine::program };
            for (name, said) in launch {
                match name.as_str() {
                    "command" => *said = said.as_str().map_or(Value::Null, |command| json!(line(command))),
                    "health" => *said = json!(ShownLine::MASK),
                    _ => {}
                }
            }
        }
        for offer in row.get_mut(CommandOffers::FIELD).and_then(Value::as_array_mut).into_iter().flatten() {
            let alias = doc.get("paramEntries").and_then(|entries| entries.get(offer.get("alias")?.as_str()?));
            if let Some(command) = offer.get_mut("command")
                && !alias.is_some_and(|alias| AgentAliases::may_change(call, alias))
            {
                *command = ShownLine::commands(command, alias.is_some_and(ViewerSight::open_alias));
            }
        }
    }
}

impl EngineIdLaunch {
    /// Default readiness path when omitted.
    pub const DEFAULT_HEALTH: &'static str = "/health";
    /// Maximum length of a launch command string.
    pub const COMMAND_MAX: usize = 4096;
    /// Maximum length of a readiness path.
    pub const HEALTH_MAX: usize = 256;
    /// All supported placeholders in `command`.
    pub const PLACEHOLDERS: [&'static str; 8] = ["home", "adapter", "model", "host", "port", "name", "extra", "commands"];

    /// Stored JSON representation for `admin.json`.
    pub fn json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("command".to_string(), json!(self.command));
        obj.insert("health".to_string(), json!(self.health));
        if let Some(adapter) = &self.adapter {
            obj.insert("adapter".to_string(), adapter.json());
        }
        Value::Object(obj)
    }

    /// API response representation for `GET /api/engine-ids` and `GET /api/agent/engine-ids`.
    pub fn view_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("command".to_string(), json!(self.command));
        obj.insert("health".to_string(), json!(self.health));
        if let Some(adapter) = &self.adapter {
            obj.insert("adapter".to_string(), adapter.view_json());
        }
        Value::Object(obj)
    }

    /// Validate a launch command: non-empty, no NUL/CR/LF, only known `{placeholder}` names (`${VAR}` shell syntax is allowed).
    pub fn validate_command(raw: &str) -> Result<String, AppError> {
        if raw.contains(['\0', '\r', '\n']) {
            return Err(AppError::new("launch.command cannot contain NUL or newline characters"));
        }
        let trimmed = Coerce::strip(raw);
        if trimmed.is_empty() {
            return Err(AppError::new("launch.command must not be empty"));
        }
        if trimmed.len() > Self::COMMAND_MAX {
            return Err(AppError::new(format!("launch.command exceeds {} characters", Self::COMMAND_MAX)));
        }
        Self::check_placeholders(trimmed)?;
        Ok(trimmed.to_string())
    }

    fn check_placeholders(text: &str) -> Result<(), AppError> {
        let mut rest = text;
        while !rest.is_empty() {
            if let Some(after) = rest.strip_prefix("${") {
                let Some((_, tail)) = after.split_once('}') else {
                    return Err(AppError::new("launch.command has an unclosed shell variable '${'"));
                };
                rest = tail;
                continue;
            }
            if let Some(after) = rest.strip_prefix('{') {
                let Some((name, tail)) = after.split_once('}') else {
                    return Err(AppError::new("launch.command has an unclosed '{' placeholder"));
                };
                if !Self::PLACEHOLDERS.contains(&name) {
                    return Err(AppError::new(format!(
                        "launch.command has unknown placeholder {{{name}}}; allowed: {}",
                        Self::PLACEHOLDERS.iter().map(|p| format!("{{{p}}}")).collect::<Vec<_>>().join(", ")
                    )));
                }
                rest = tail;
                continue;
            }
            if rest.starts_with('}') {
                return Err(AppError::new("launch.command has an unmatched '}'"));
            }
            let mut chars = rest.chars();
            let _ = chars.next();
            rest = chars.as_str();
        }
        Ok(())
    }

    /// Validate a readiness path: starts with `/`, no whitespace, control chars, `?`, `#`, or URL scheme.
    pub fn validate_health(raw: &str) -> Result<String, AppError> {
        if raw.is_empty() {
            return Ok(Self::DEFAULT_HEALTH.to_string());
        }
        if raw.len() > Self::HEALTH_MAX {
            return Err(AppError::new(format!("launch.health exceeds {} characters", Self::HEALTH_MAX)));
        }
        if !raw.starts_with('/') || raw.starts_with("//") {
            return Err(AppError::new("launch.health must be a path starting with '/' without a scheme"));
        }
        if raw.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '?' | '#')) || raw.contains("://") {
            return Err(AppError::new("launch.health cannot contain spaces, control characters, '?', '#', or a scheme"));
        }
        Ok(raw.to_string())
    }

    /// Read from `admin.json`.
    pub(super) fn read_stored(raw: &Value) -> Result<Self, String> {
        let obj = raw.as_object().ok_or_else(|| "launch is not an object".to_string())?;
        let raw_cmd = obj.get("command").and_then(Value::as_str).ok_or_else(|| "launch.command is missing".to_string())?;
        let command = Self::validate_command(raw_cmd).map_err(|e| e.message)?;
        let raw_health = obj.get("health").and_then(Value::as_str).unwrap_or(Self::DEFAULT_HEALTH); // absent-ok: default readiness path
        let health = Self::validate_health(raw_health).map_err(|e| e.message)?;
        let adapter = match obj.get("adapter") {
            None | Some(Value::Null) => None,
            Some(said) => Some(EngineIdAdapter::read_stored(said)?),
        };
        Ok(Self { command, health, adapter })
    }

    /// Parse user/agent input in `POST /api/engine-ids/put`, preserving `prev_adapter` unless `adapter: null` explicitly clears it.
    pub(super) fn read_input(raw: &Value, prev_adapter: Option<EngineIdAdapter>) -> Result<Self, AppError> {
        let obj = raw.as_object().ok_or_else(|| AppError::new("launch must be an object or null"))?;
        let raw_cmd = obj.get("command").and_then(Value::as_str).ok_or_else(|| AppError::new("launch.command must be text"))?;
        let command = Self::validate_command(raw_cmd)?;
        let health = match obj.get("health") {
            None | Some(Value::Null) => Self::DEFAULT_HEALTH.to_string(),
            Some(Value::String(s)) => Self::validate_health(s)?,
            Some(_) => return Err(AppError::new("launch.health must be text or null")),
        };
        let adapter = match obj.get("adapter") {
            None => prev_adapter,
            Some(Value::Null) => None,
            Some(_) => {
                return Err(AppError::new("launch.adapter cannot be written via put: use /adapter/save or null to clear"));
            }
        };
        Ok(Self { command, health, adapter })
    }

    /// Whether `command` references `{home}`.
    pub fn uses_home(&self) -> bool {
        self.command.contains("{home}")
    }

    /// Whether `command` references `{adapter}`.
    pub fn uses_adapter(&self) -> bool {
        self.command.contains("{adapter}")
    }

    /// Whether `command` references `{model}`.
    pub fn uses_model(&self) -> bool {
        self.command.contains("{model}")
    }

    /// Whether `command` references `{commands}`.
    pub fn uses_commands(&self) -> bool {
        self.command.contains("{commands}")
    }

    /// Whether `command` references `{extra}`: the operator's own words of a build go into the line.
    pub fn uses_extra(&self) -> bool {
        self.command.contains("{extra}")
    }

    /// Why a start on this line is refused now by the row alone (`LineRefusal`); none when it may start.
    pub fn refusal(&self) -> Option<LineRefusal> {
        match &self.adapter {
            Some(adapter) if !adapter.ready() => Some(LineRefusal::Unreviewed),
            Some(_) => None,
            None if self.uses_adapter() => Some(LineRefusal::NoAdapter),
            None => None,
        }
    }
}

/// Why a start on an engine ID's own line is refused by the ID's row alone, before the scout is asked (#719). The start answers it with
/// 409, and the build window closes the ID's card with it (#721): one answer for both, so the window never offers a start the controller
/// refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineRefusal {
    /// The line names `{adapter}`, and the ID keeps no adapter.
    NoAdapter,
    /// The adapter's current revision is not marked as read by another agent.
    Unreviewed,
}

impl LineRefusal {
    /// What a start answers for an adapter whose current revision nobody else has read.
    pub const UNREVIEWED: &'static str = "переходник не готов: ждёт проверки другим агентом";

    /// The word the build window says it by.
    pub fn word(self) -> &'static str {
        match self {
            Self::NoAdapter => "noAdapter",
            Self::Unreviewed => "unreviewed",
        }
    }

    /// The start's refusal of a build on engine ID `number`: 409, before the scout is asked.
    pub fn error(self, number: &str) -> AppError {
        match self {
            Self::NoAdapter => {
                AppError::with_status(format!("launch command of {number} uses {{adapter}}, but no adapter is attached"), 409)
            }
            Self::Unreviewed => AppError::with_status(Self::UNREVIEWED, 409),
        }
    }
}
