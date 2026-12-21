//! Which version an engine ID runs on (`version` of a row): the package's pin, one exact folder, or none.

use crate::domain::engine_choices::EnginePins;
use rules::{AppError, EngineFolder};
use serde_json::{Value, json};

/// Which version an engine ID runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineIdVersion {
    /// Follows the version pinned by the engine's package.
    Package,
    /// Pinned to one exact installed version folder.
    Exact(String),
    /// No package version: an engine ID without an engine, or a runner that does not run from package versions.
    None,
}

impl EngineIdVersion {
    /// Serialized form stored in `engineIds.ids[*].version`.
    pub fn json(&self) -> Value {
        match self {
            Self::Package => json!({"kind": "package"}),
            Self::Exact(value) => json!({"kind": "exact", "value": value}),
            Self::None => json!({"kind": "none"}),
        }
    }

    /// Exact version string when `Exact`, `None` otherwise (`Package` follows the package pin).
    pub fn exact(&self) -> Option<&str> {
        match self {
            Self::Exact(value) => Some(value.as_str()),
            Self::Package | Self::None => None,
        }
    }

    /// Concrete version string for display and machine checks, given the package's current `pin`.
    pub fn resolved<'a>(&'a self, pin: Option<&'a str>) -> Option<&'a str> {
        match self {
            Self::Package => pin,
            Self::Exact(value) => Some(value.as_str()),
            Self::None => None,
        }
    }

    pub(super) fn read_stored(raw: Option<&Value>) -> Result<Self, String> {
        let obj = raw.and_then(Value::as_object).ok_or_else(|| "version is not an object".to_string())?;
        match obj.get("kind").and_then(Value::as_str) {
            Some("package") if obj.len() == 1 => Ok(Self::Package),
            Some("none") if obj.len() == 1 => Ok(Self::None),
            Some("exact") if obj.len() == 2 => {
                let value = obj.get("value").and_then(Value::as_str).ok_or_else(|| "exact version lacks value".to_string())?;
                if !EngineFolder::holds(value) {
                    return Err(format!("exact version {value:?} names no folder"));
                }
                Ok(Self::Exact(value.to_string()))
            }
            _ => Err("unknown version shape".to_string()),
        }
    }

    pub(super) fn read_input(
        raw: Option<&Value>,
        engine: Option<&str>,
        pins: &EnginePins<'_>,
        has_launch: bool,
    ) -> Result<Self, AppError> {
        let Some(eng) = engine else {
            return match raw {
                None => Ok(Self::None),
                Some(said) => match Self::read_stored(Some(said)).map_err(AppError::new)? {
                    Self::None => Ok(Self::None),
                    Self::Package | Self::Exact(_) => Err(AppError::new("an engine id without an engine must use version none")),
                },
            };
        };
        let versioned = pins.packaged(eng) && pins.pin(eng).is_some();
        if has_launch && !pins.packaged(eng) {
            return match raw {
                Some(said) => match Self::read_stored(Some(said)).map_err(AppError::new)? {
                    ver @ Self::Exact(_) => Ok(ver),
                    Self::Package | Self::None => {
                        Err(AppError::new(format!("{eng} has custom launch outside the catalog: version must be exact")))
                    }
                },
                None => Err(AppError::new(format!("{eng} has custom launch outside the catalog: version must be exact"))),
            };
        }
        let parsed = match raw {
            None => return Ok(if versioned { Self::Package } else { Self::None }),
            Some(said) => Self::read_stored(Some(said)).map_err(AppError::new)?,
        };
        match (versioned, parsed) {
            (true, ver @ (Self::Package | Self::Exact(_))) => Ok(ver),
            (true, Self::None) => Err(AppError::new(format!("{eng} runs from package versions: choose package or exact"))),
            (false, Self::None) => Ok(Self::None),
            (false, Self::Package | Self::Exact(_)) => {
                Err(AppError::new(format!("{eng} has no package versions: version must be none")))
            }
        }
    }
}
