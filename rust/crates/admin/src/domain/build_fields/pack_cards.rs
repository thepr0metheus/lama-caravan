//! The same ordered physical pair in the queue, the launch environment and the service command.
use super::{BuildFields, CompanionCards};
use rules::AppError;

use serde_json::Value;
pub(crate) struct PackCards {
    /// Machine indices, primary first.
    pub cards: [u32; 2],
    /// Auto is the implicit distribution of the pinned archive.
    pub mode: String,
    /// Explicit proportions only when both the build and the model support them.
    pub shares: Option<[f64; 2]>,
}
impl PackCards {
    /// How a pair of cards may share a model.
    pub const MODES: [&'static str; 3] = ["peer", "split", "auto"];

    /// An empty layout still means the single-card ENV path.
    pub fn read(config: &BuildFields) -> Result<Option<Self>, AppError> {
        let Some(layout) = config.get(CompanionCards::KEY) else { return Ok(None) };
        if layout.as_object().is_some_and(|row| row.is_empty()) {
            return Ok(None);
        }
        let bad = || AppError::new("invalid pack card layout").said("trainUnconfirmed", std::iter::empty::<(&str, &str)>());
        if layout.as_object().is_none_or(|m| m.keys().any(|k| !matches!(k.as_str(), "cards" | "mode" | "shares"))) {
            return Err(bad());
        }
        let pair = Self {
            cards: serde_json::from_value(layout.get("cards").ok_or_else(bad)?.clone()).map_err(|_| bad())?,
            mode: layout.get("mode").and_then(Value::as_str).ok_or_else(bad)?.to_owned(),
            shares: layout.get("shares").cloned().map(serde_json::from_value).transpose().map_err(|_| bad())?,
        };
        let [a, b] = pair.cards;
        if a == b
            || !Self::MODES.contains(&pair.mode.as_str())
            || pair.shares.is_some_and(|[x, y]| {
                pair.mode == "auto" || !(x > 0. && y > 0. && (x + y).is_finite() && x / (x + y) > 0. && y / (x + y) > 0.)
            })
        {
            return Err(
                AppError::new("invalid pack mode, cards or shares").said("trainPackMode", std::iter::empty::<(&str, &str)>())
            );
        }
        Ok(Some(pair))
    }

    /// Never put physical indices into a process with a CUDA mask.
    pub fn options(&self) -> String {
        let mut flags = " --gpu 0,1".to_string();
        if self.mode != "auto" {
            flags.push_str(&format!(" --gpu-mode {}", self.mode));
        }
        if let Some([a, b]) = self.shares {
            flags.push_str(&format!(" --gpu-share {a},{b}"));
        }
        flags
    }
}
