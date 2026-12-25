//! The card a cell's ENV pins: one fact of a config, read the same by every runner that lands on one card.

use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use rules::{Coerce, EnvField};
use serde_json::Value;

/// The card ENV pins.
pub struct PinnedCard;

impl PinnedCard {
    /// An absent pin defaults to card 0. An empty or invalid pin, or a card absent from this machine, reserves nothing.
    pub fn of(config: &BuildFields, gpus: &[Value]) -> Option<i64> {
        let card = Self::number(Self::written(config).as_deref().unwrap_or("0"))?;
        Self::on(gpus, card)
    }

    /// Card `card` by the board's number, where the machine `gpus` has a card of that index; none where it has none.
    pub fn on(gpus: &[Value], card: u32) -> Option<i64> {
        gpus.iter().any(|gpu| Coerce::str_of(gpu.get("index")) == card.to_string()).then_some(i64::from(card))
    }

    /// Decimal board index for both placement and reservation. Leading zeroes do not change the card.
    pub(super) fn number(word: &str) -> Option<u32> {
        word.chars().all(|letter| letter.is_ascii_digit()).then(|| word.parse().ok()).flatten()
    }

    /// The value of the ENV's last `CUDA_VISIBLE_DEVICES` row as it is written, quotes taken off; `None` when the ENV has no such row —
    /// which is not the empty value: `CUDA_VISIBLE_DEVICES=` shows the process no card at all.
    pub fn written(config: &BuildFields) -> Option<String> {
        let pinned: Vec<String> = EnvField::pairs(config.get(Field::ENV))
            .into_iter()
            .filter(|(key, _)| key == "CUDA_VISIBLE_DEVICES")
            .map(|(_, value)| value)
            .collect();
        pinned.last().map(|value| Coerce::strip(value).trim_matches('"').to_string())
    }

    /// `config` with its ENV pinning card `card`, and no other pin: what an on-demand group starts an assembly of a one-card runner with on
    /// the card it fits (issue #317). The other rows stay, in their order, one to a line, as the ENV is read (`EnvField::pairs`).
    pub fn pin(config: &BuildFields, card: u32) -> BuildFields {
        Self::with_pin(config, Some(card))
    }

    /// A pair supplies its CUDA mask outside ENV, which splits at commas.
    pub(crate) fn with_pin(config: &BuildFields, card: Option<u32>) -> BuildFields {
        let mut rows: Vec<String> = EnvField::pairs(config.get(Field::ENV))
            .into_iter()
            .filter(|(key, _)| key != "CUDA_VISIBLE_DEVICES")
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        if let Some(card) = card {
            rows.push(format!("CUDA_VISIBLE_DEVICES={card}"));
        }
        let mut pinned = config.clone();
        pinned.put(Field::ENV, Value::String(rows.join("\n")));
        pinned
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn config(env: &str) -> BuildFields {
        BuildFields::of_map(json!({"ENV": env, "MODEL_FILE": "m"}).as_object().cloned().unwrap_or_default())
    }

    #[test]
    fn a_pin_moves_a_one_card_start_and_keeps_the_other_rows() {
        let pinned = PinnedCard::pin(&config("A=1\nCUDA_VISIBLE_DEVICES=1\nB=two"), 0);
        assert_eq!(pinned.get_named("ENV"), Some(&json!("A=1\nB=two\nCUDA_VISIBLE_DEVICES=0")));
        assert_eq!(PinnedCard::written(&pinned).as_deref(), Some("0"), "read back as the card it names");
        assert_eq!(pinned.get_named("MODEL_FILE"), Some(&json!("m")), "the rest of the settings stays");
        let unpinned = PinnedCard::pin(&config(""), 1);
        assert_eq!(
            unpinned.get_named("ENV"),
            Some(&json!("CUDA_VISIBLE_DEVICES=1")),
            "negative: an ENV of no row gets the one pin"
        );
    }

    #[test]
    fn a_card_is_on_a_machine_that_reports_its_index() {
        let gpus = [json!({"index": 0}), json!({"index": "1"})];
        assert_eq!(
            (PinnedCard::on(&gpus, 0), PinnedCard::on(&gpus, 1)),
            (Some(0), Some(1)),
            "an index said as a number or a word"
        );
        assert_eq!(PinnedCard::on(&gpus, 2), None, "negative: no such card");
        assert_eq!(PinnedCard::on(&[], 0), None, "negative: a machine that reports none");
    }
}
