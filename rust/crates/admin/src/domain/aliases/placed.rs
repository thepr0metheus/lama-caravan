//! An explicit placement lives with the value that selects the command. A scalar keeps the original command.
use super::{AliasCommand, AliasRecord, AliasTemplate};
use rules::{AliasRole, AppError, CudaCards};
use serde_json::{Value, json};

/// A physical target, before numbering the devices visible to an engine process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Destination {
    /// Physical GPU number on this machine.
    Card(u32),
    /// Stored return to the model layers, with no single physical card to name.
    Layers,
    /// Host memory.
    Ram,
    /// Model file on disk.
    Ssd,
}

impl Destination {
    /// Only a card may have a number, and every card must have one.
    pub fn read(raw: &Value) -> Result<Self, AppError> {
        match (raw.get("place").and_then(Value::as_str), raw.get("card")) {
            (Some("card"), Some(card)) => card
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .map(Self::Card)
                .ok_or_else(|| AppError::new("card must be a nonnegative integer")),
            (Some("ram"), None) => Ok(Self::Ram),
            (Some("ssd"), None) => Ok(Self::Ssd),
            _ => Err(AppError::new("choose ram, ssd or card with a physical card number")),
        }
    }
    /// Command key on this engine ID.
    pub fn key(self) -> &'static str {
        match self {
            Self::Card(_) | Self::Layers => "card",
            Self::Ram => "ram",
            Self::Ssd => "ssd",
        }
    }
    /// Wire representation of a target.
    pub fn json(self) -> Value {
        match self {
            Self::Layers => json!({"place":"card","followLayers":true}),
            Self::Card(n) => json!({"place":"card","card":n}),
            _ => json!({"place":self.key()}),
        }
    }
}

/// The chosen command and its checked scalar argument, stored together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedValue {
    /// Location chosen by the operator.
    pub at: Destination,
    /// File path, number or choice. A constant unitless part may need none.
    pub word: Option<String>,
    /// Count derived from the header, independent of the file path or alias scalar.
    pub layers: Option<u32>,
}

impl PlacedValue {
    pub(crate) fn read(raw: &Value) -> Result<Self, AppError> {
        // Only a stored value may follow the layers. A drop still names a real destination.
        let at = match raw.get("followLayers") {
            None => Destination::read(raw)?,
            Some(Value::Bool(true)) if raw.get("place").and_then(Value::as_str) == Some("card") && raw.get("card").is_none() => {
                Destination::Layers
            }
            _ => return Err(AppError::new("invalid layer placement")),
        };
        if raw.as_object().is_none_or(|fields| {
            fields.keys().any(|k| !matches!(k.as_str(), "place" | "card" | "value" | "layers" | "followLayers"))
        }) {
            return Err(AppError::new("unexpected field in placed alias value"));
        }
        let word = match raw.get("value") {
            None => None,
            Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_owned()),
            Some(Value::Number(n)) => Some(n.to_string()),
            _ => return Err(AppError::new("placed alias needs a file, number or choice as value")),
        };
        let layers = raw
            .get("layers")
            .map(|n| {
                n.as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(|| AppError::new("invalid layer count"))
            })
            .transpose()?;
        Ok(Self { at, word, layers })
    }

    pub(super) fn json(&self) -> Value {
        let mut out = self.at.json();
        if let Some(word) = &self.word {
            rules::Coerce::put(&mut out, "value", json!(word));
        }
        if let Some(layers) = self.layers {
            rules::Coerce::put(&mut out, "layers", json!(layers));
        }
        out
    }

    /// A missing alternative is a refusal even if the alias still has a base command.
    pub fn pattern<'a>(alias: &'a AliasRecord, engine: &str, at: Destination) -> Result<&'a [String], AppError> {
        let key = at.key();
        if let Some(AliasCommand::Placed { places, .. }) = alias.commands.get(engine)
            && let Some(words) = places.get(key).filter(|words| !words.is_empty())
        {
            if alias.role == Some(AliasRole::LazyMode) {
                crate::domain::runner::LazyTable::check_command(engine, key, words)?;
            }
            return Ok(words);
        }
        Err(AppError::with_status(format!("{} ({}): {engine} does not support {key}", alias.name, alias.id), 409)
            .said("trainNoPlace", [("alias", alias.name.as_str()), ("engine", engine), ("place", key)]))
    }

    /// A place alone selects a literal command. File aliases and budgets keep their scalar contract.
    pub(crate) fn constant(alias: &AliasRecord, pattern: &[String]) -> bool {
        alias.part.as_ref().is_some_and(|part| !part.has_unit())
            && !matches!(alias.template, AliasTemplate::Number { unit: Some(_), .. })
            && !pattern.iter().any(|w| w.contains('{'))
            && !matches!(alias.role, Some(AliasRole::LazyMode | AliasRole::ExpertLayersInRam | AliasRole::ExpertsInRamGib))
    }

    pub(super) fn check(&self, alias: &AliasRecord, engine: &str) -> Result<(), AppError> {
        let pattern = Self::pattern(alias, engine, self.at)?;
        if self.at == Destination::Layers
            && (alias.role != Some(AliasRole::ExpertLayersInRam)
                || self.word.as_deref() != Some("0")
                || pattern.iter().any(|word| word.contains("{card}")))
        {
            return Err(AppError::with_status(format!("{} cannot follow the model layers", alias.id), 409)
                .said("trainConflict", [("alias", alias.name.as_str())]));
        }
        let Some(word) = &self.word else {
            if Self::constant(alias, pattern) {
                return Ok(());
            }
            return Err(
                AppError::new(format!("{} needs a value", alias.id)).said("trainNeedValue", [("alias", alias.name.as_str())])
            );
        };
        if alias.part.is_none() && !matches!(alias.template, AliasTemplate::File { .. }) {
            return Err(
                AppError::new(format!("{} is not a file or part", alias.id)).said("trainKind", [("alias", alias.name.as_str())])
            );
        }
        if alias.role == Some(AliasRole::ExpertsInRamGib) && !word.parse::<u32>().is_ok_and(|n| (1..=4096).contains(&n)) {
            return Err(AppError::new(format!("{} needs an expert budget of 1–4096 GiB", alias.id))
                .said("trainBudget", [("alias", alias.name.as_str())]));
        }
        if alias.role == Some(AliasRole::LazyMode)
            && !matches!((self.at, word.as_str()), (Destination::Ram, "off") | (Destination::Ssd, "on"))
        {
            return Err(AppError::new("lazy-mode must be off in RAM and on on disk")
                .said("trainLazy", std::iter::empty::<(&str, &str)>()));
        }
        Ok(())
    }

    pub(crate) fn render(&self, alias: &AliasRecord, engine: &str, cards: &CudaCards) -> Result<Vec<String>, AppError> {
        let pattern = Self::pattern(alias, engine, self.at)?;
        self.check(alias, engine)?;
        let named = pattern.iter().any(|word| word.contains("{card}"));
        let card = match self.at {
            Destination::Card(n) => {
                if !named && alias.role != Some(AliasRole::ExpertLayersInRam) {
                    return Err(AppError::with_status(format!("{} cannot name GPU {n} without {{card}}", alias.id), 409).said(
                        "trainMissingCard",
                        [("alias", alias.name.clone()), ("card", n.to_string()), ("token", "{card}".to_string())],
                    ));
                }
                if let Some(visible) = cards.visible() {
                    let mut ids = visible.split(',');
                    if !ids.clone().any(|id| id == n.to_string()) || (!named && ids.nth(1).is_some()) {
                        return Err(AppError::with_status(format!("{} cannot select GPU {n} on {engine}", alias.id), 409).said(
                            "trainCardSelect",
                            [("alias", alias.name.clone()), ("card", n.to_string()), ("engine", engine.to_string())],
                        ));
                    }
                } else if !named {
                    return Err(AppError::with_status(format!("{} needs a card command with {{card}}", alias.id), 409)
                        .said("trainCardToken", [("alias", alias.name.as_str()), ("token", "{card}")]));
                }
                cards.main_gpu(&n.to_string())
            }
            _ => String::new(),
        };
        if pattern.iter().any(|w| w.contains("{layers}")) != self.layers.is_some() {
            return Err(AppError::new(format!("{} needs a positive layer count", alias.id))
                .said("trainPositiveLayers", [("alias", alias.name.as_str())]));
        }
        // absent-ok: without a placeholder there is no replacement.
        let layers = self.layers.map(|n| n.to_string()).unwrap_or_default();
        Ok(pattern
            .iter()
            .map(|w| {
                let rendered = w.replace("{card}", &card).replace("{layers}", &layers);
                match &self.word {
                    Some(value) => rendered.replace("{v}", value),
                    None => rendered,
                }
            })
            .collect())
    }
}
