//! What a repository's card says its model is made of. The hub writes it in labels, `base_model:<how>:<id>`, and they are read here alone: the
//! model's tree of /hf and the name the benchmarks look a model up by (#776) go by the same words.

use super::HubBrowser;
use plumbing::HttpError;
use rules::Coerce;
use serde_json::Value;
use std::collections::BTreeSet;
use std::time::Duration;
use wire::Percent;

/// What a card says of the model's making.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardBase {
    /// The card names no base.
    Unsaid,
    /// The base itself in another packing (`quantized`): the base's id.
    Packed(String),
    /// Packed out of more than one base: which file is whose the card does not say.
    Several,
    /// Another model, made out of others (`adapter`, `finetune`, `merge`): the ids of every base its card names, in small letters.
    Changed(BTreeSet<String>),
    /// Another model, a part of the base taken out of it (`pruning`), whatever else the card calls it.
    Pruned,
}

impl CardBase {
    const BASE: &'static str = "base_model:";
    const PACKED: &'static str = "base_model:quantized:";
    const CHANGED: [&'static str; 3] = ["base_model:adapter:", "base_model:finetune:", "base_model:merge:"];
    /// Whole labels, in any capitals: a longer one that has the word in it says something else.
    const PRUNED: [&'static str; 2] = ["pruning", "expert-pruning"];

    fn labels(card: &Value) -> impl Iterator<Item = &str> {
        card.get("tags").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
    }

    /// The bases the card's labels call packed, in the hub's order.
    pub fn packed(card: &Value) -> impl Iterator<Item = &str> {
        Self::labels(card).filter_map(|label| label.strip_prefix(Self::PACKED)).map(Coerce::strip).filter(|base| !base.is_empty())
    }

    /// The bases the card's author wrote down, each once whatever its capitals. The labels do not carry them all: of a card with two
    /// bases the hub labels one.
    fn written(card: &Value) -> BTreeSet<String> {
        let said = card.get("cardData").and_then(|data| data.get("base_model"));
        let bases = said.map_or(&[][..], |said| said.as_array().map_or(std::slice::from_ref(said), Vec::as_slice));
        bases
            .iter()
            .filter_map(Value::as_str)
            .map(|base| Coerce::strip(base).to_lowercase())
            .filter(|base| !base.is_empty())
            .collect()
    }

    /// Every base the card names, in its labels and in its author's words, whatever it was used for.
    fn named(card: &Value) -> BTreeSet<String> {
        let labelled = Self::labels(card).filter_map(|label| label.strip_prefix(Self::BASE)?.rsplit(':').next());
        let labelled = labelled.map(|base| Coerce::strip(base).to_lowercase()).filter(|base| !base.is_empty());
        Self::written(card).into_iter().chain(labelled).collect()
    }

    /// What `card` says. A label of another model weighs more than a label of a packing: a packed copy of a tuned model is a tuned model.
    /// A label of pruning weighs more than either.
    pub fn of(card: &Value) -> Self {
        if Self::labels(card).any(|label| Self::PRUNED.iter().any(|word| label.eq_ignore_ascii_case(word))) {
            return Self::Pruned;
        }
        if Self::labels(card).any(|label| Self::CHANGED.iter().any(|how| label.starts_with(how))) {
            return Self::Changed(Self::named(card));
        }
        let mut packed = Self::packed(card);
        let Some(base) = packed.next() else {
            return Self::Unsaid;
        };
        let another = packed.any(|other| !other.eq_ignore_ascii_case(base));
        if another || Self::written(card).len() > 1 { Self::Several } else { Self::Packed(base.to_string()) }
    }
}

impl HubBrowser<'_> {
    /// What the card of `repo_id` says, read now: the two fields that say it and no more, under 1 KB of a card's 18. What is no card is an
    /// error, and so is a card that did not come: neither is a card that names no base.
    pub fn card_base(&self, repo_id: &str, timeout: Duration) -> Result<CardBase, HttpError> {
        let url = format!("{}/api/models/{}?expand=tags&expand=cardData", self.app.hub(), Percent::encode_path(repo_id));
        let (card, _) = self.get(&url, timeout)?;
        if !card.get("tags").is_some_and(Value::is_array) {
            return Err(HttpError::Io(std::io::Error::other("the hub's answer is no card")));
        }
        Ok(CardBase::of(&card))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn said(labels: &[&str], written: Value) -> CardBase {
        CardBase::of(&json!({"id": "packer/Otter-7B-GGUF", "tags": labels, "cardData": {"base_model": written}}))
    }

    #[test]
    fn a_packed_copy_names_its_base_and_a_changed_model_does_not() {
        let base = json!("acme/Otter-7B");
        let packed = said(&["gguf", "base_model:acme/Otter-7B", "base_model:quantized:acme/Otter-7B"], base.clone());
        assert_eq!(packed, CardBase::Packed("acme/Otter-7B".to_string()));
        let changed = CardBase::Changed(BTreeSet::from(["acme/otter-7b".to_string()]));
        for how in ["adapter", "finetune", "merge"] {
            let label = format!("base_model:{how}:acme/Otter-7B");
            assert_eq!(said(&["base_model:acme/Otter-7B", &label], base.clone()), changed, "{how}");
            let both = said(&["base_model:quantized:acme/Otter-7B", &label], base.clone());
            assert_eq!(both, changed, "{how}: a packed copy of a changed model is a changed model");
        }
        assert_eq!(said(&["gguf", "license:mit"], Value::Null), CardBase::Unsaid);
        assert_eq!(said(&["base_model:acme/Otter-7B"], base), CardBase::Unsaid, "a base with no word on how it was used");
    }

    #[test]
    fn a_changed_model_names_every_base_it_was_made_out_of() {
        let of = |bases: &[&str]| CardBase::Changed(bases.iter().map(|base| (*base).to_string()).collect());
        let labels = ["base_model:acme/Otter-7B", "base_model:merge:acme/Otter-7B", "base_model:merge:jo/Heron-9B"];
        assert_eq!(said(&labels, Value::Null), of(&["acme/otter-7b", "jo/heron-9b"]));
        let written = json!(["acme/Otter-7B", "jo/Heron-9B "]);
        assert_eq!(said(&labels[..2], written), of(&["acme/otter-7b", "jo/heron-9b"]), "the hub labels one, the card names both");
    }

    #[test]
    fn a_label_of_pruning_weighs_more_than_whatever_the_card_says_of_a_base() {
        let base = json!("acme/Otter-7B");
        for label in ["pruning", "expert-pruning", "Pruning", "EXPERT-Pruning"] {
            assert_eq!(said(&["gguf", label], Value::Null), CardBase::Pruned, "{label}: no base is named");
            for how in ["quantized", "adapter", "finetune", "merge"] {
                let made = format!("base_model:{how}:acme/Otter-7B");
                assert_eq!(said(&[&made, label], base.clone()), CardBase::Pruned, "{label} after {how}");
                assert_eq!(said(&[label, &made], base.clone()), CardBase::Pruned, "{label} before {how}");
            }
        }
        for word in ["structured-pruning-notes", "expert-pruning-notes", "no-pruning", "pruned"] {
            let packed = said(&["base_model:quantized:acme/Otter-7B", word], base.clone());
            assert_eq!(packed, CardBase::Packed("acme/Otter-7B".to_string()), "negative: {word} is another label");
            assert_eq!(said(&[word], Value::Null), CardBase::Unsaid, "negative: {word} says nothing of the model");
        }
    }

    #[test]
    fn a_copy_of_several_bases_is_a_copy_of_none() {
        let one = "base_model:quantized:acme/Otter-7B";
        let two = json!(["acme/Otter-7B", "acme/Heron-9B"]);
        assert_eq!(said(&[one], two), CardBase::Several, "the hub labels the first alone, the card names both");
        assert_eq!(said(&[one, "base_model:quantized:acme/Heron-9B"], Value::Null), CardBase::Several);
        // One base under two spellings, or under the name it had before it was renamed, is one base.
        let packed = CardBase::Packed("acme/Otter-7B".to_string());
        assert_eq!(said(&[one], json!(["acme/Otter-7B", "ACME/otter-7b "])), packed);
        assert_eq!(said(&[one, "base_model:quantized:acme/otter-7b"], Value::Null), packed);
        assert_eq!(said(&[one], json!("acme/Otter-7B-Old-Name")), packed, "the label says where the base is now");
    }
}
