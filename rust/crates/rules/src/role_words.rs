//! A build's words for the alias roles, as the rules weigh it (issue #650 step 2, plan #627 B13).
//!
//! The rules weigh a build — its memory, its cache, its cards — by roles, never by a field or an alias ID: the controller's
//! `AliasRoles` (`admin/src/domain/aliases/role_values.rs`) reads the build and hands the rules its `RoleWords`. Absence is said
//! out loud: a role the build gives no word is `Unset`, a role no alias holds is `NoHolder`, and a reckoning names the roles it took
//! without a holder (`RoleWords::unheld`).

use crate::{AliasRole, Coerce, RoleAnswer};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// One build's answers for the roles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoleWords {
    answers: BTreeMap<AliasRole, RoleAnswer>,
    /// The second word of a role a build on fields keeps in two fields that disagree: the values side of a KV cache whose keys say
    /// another type. An alias says one word for both, so a build on values has none.
    seconds: BTreeMap<AliasRole, RoleAnswer>,
}

impl RoleWords {
    /// The key a build on values hands its readers its words under, in the config they read it by (`json`): the controller lays them
    /// there where it reads a saved build (`AliasRoles::lay`), and takes them away before it stores one. Never stored.
    pub const KEY: &'static str = "roleWords";

    /// The answers given, one per role; a role left out is held by no alias.
    pub fn of(answers: impl IntoIterator<Item = (AliasRole, RoleAnswer)>) -> Self {
        Self { answers: answers.into_iter().collect(), seconds: BTreeMap::new() }
    }

    /// The roles whose JSON nought is a value said — a budget of none —, as their rules read the field before the roles
    /// (`CacheRam::of`, `ExpertBudget::of`).
    const NOUGHT_SAID: [AliasRole; 2] = [AliasRole::CacheRam, AliasRole::ExpertsInRamGib];

    /// What a build on fields says, by the fields `fields_of` names for each role. A role kept in no field has no place in such a
    /// build, and no holder; a role whose field is empty is unset. A field reads as the rules read it before the roles
    /// (`ConfigField::word`): null, `false`, a nought and blank say nothing — but for the budgets of `NOUGHT_SAID`.
    pub fn of_fields(config: &Map<String, Value>, fields_of: impl Fn(AliasRole) -> Vec<&'static str>) -> Self {
        let mut words = Self::default();
        for role in AliasRole::ALL {
            let fields = fields_of(role);
            let Some((first, rest)) = fields.split_first() else {
                continue;
            };
            let nought_said = Self::NOUGHT_SAID.contains(&role);
            let answer = Self::field(config.get(*first), nought_said);
            let second = rest.first().map(|field| Self::field(config.get(*field), nought_said));
            if let Some(second) = second.filter(|second| *second != answer) {
                words.seconds.insert(role, second);
            }
            words.answers.insert(role, answer);
        }
        words
    }

    /// One field's answer: its word, or unset.
    fn field(said: Option<&Value>, nought_said: bool) -> RoleAnswer {
        let word = match said {
            Some(Value::Number(number)) if nought_said => number.to_string(),
            other => Coerce::stripped(other),
        };
        if word.is_empty() { RoleAnswer::Unset } else { RoleAnswer::Present(word) }
    }

    /// The answer for `role`.
    pub fn answer(&self, role: AliasRole) -> &RoleAnswer {
        self.answers.get(&role).unwrap_or(&RoleAnswer::NoHolder)
    }

    /// The word the build gives `role`; none where it gives none, or where no alias holds the role.
    pub fn word(&self, role: AliasRole) -> Option<&str> {
        match self.answer(role) {
            RoleAnswer::Present(word) => Some(word),
            RoleAnswer::Unset | RoleAnswer::NoHolder => None,
        }
    }

    /// The two words of a role a build on fields may keep apart — the KV cache's keys and values: `(first, second)`. A build on
    /// values, and a build whose two fields agree, says one word for both.
    pub fn pair(&self, role: AliasRole) -> (Option<&str>, Option<&str>) {
        let first = self.word(role);
        let second = match self.seconds.get(&role) {
            Some(RoleAnswer::Present(word)) => Some(word.as_str()),
            Some(RoleAnswer::Unset | RoleAnswer::NoHolder) => None,
            None => first,
        };
        (first, second)
    }

    /// Whether the build switches `role` on: its word is one of the closed list `Flag::yes` reads (`1`, `true`, `yes`, `on`).
    pub fn on(&self, role: AliasRole) -> bool {
        self.word(role).is_some_and(|word| matches!(Coerce::strip(word).to_lowercase().as_str(), "1" | "true" | "yes" | "on"))
    }

    /// The number the build gives `role`; none where it gives no word, or a word that is no number.
    pub fn number(&self, role: AliasRole) -> Option<f64> {
        self.word(role).and_then(|word| Coerce::strip(word).parse::<f64>().ok())
    }

    /// Of `roles`, the ones no alias holds: what a reckoning took as an empty field, and says so.
    pub fn unheld(&self, roles: &[AliasRole]) -> Vec<AliasRole> {
        roles.iter().copied().filter(|role| *self.answer(*role) == RoleAnswer::NoHolder).collect()
    }

    /// The answers as they travel: the word of each held role, `null` for a held role the build leaves unset; a role no alias holds
    /// is no key. A KV cache whose two fields disagree travels as its first word: a reader of the travelled words is a build on values.
    pub fn json(&self) -> Value {
        let held = self.answers.iter().filter_map(|(role, answer)| match answer {
            RoleAnswer::Present(word) => Some((role.id().to_string(), Value::from(word.as_str()))),
            RoleAnswer::Unset => Some((role.id().to_string(), Value::Null)),
            RoleAnswer::NoHolder => None,
        });
        Value::Object(held.collect())
    }

    /// The words laid on `config` under `KEY`: a build on values; none for a build on fields.
    pub fn laid(config: &Map<String, Value>) -> Option<Self> {
        config.get(Self::KEY).and_then(Value::as_object).map(Self::from_json)
    }

    /// The answers `json` wrote: a key's role is held, a string is its word, anything else leaves it unset. A key no role has is
    /// left out.
    pub fn from_json(said: &Map<String, Value>) -> Self {
        Self::of(said.iter().filter_map(|(id, word)| {
            let role = AliasRole::from_id(id)?;
            let word = word.as_str().map(Coerce::strip).filter(|word| !word.is_empty());
            Some((role, word.map_or(RoleAnswer::Unset, |word| RoleAnswer::Present(word.to_string()))))
        }))
    }
}

mod migration;
pub use migration::LlamaRoleFields;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn config(raw: Value) -> Map<String, Value> {
        raw.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn a_build_on_fields_says_each_role_by_its_field_and_names_what_has_no_place() {
        let fields = json!({"CTX_SIZE": "8192", "PARALLEL": 0, "SWA_FULL": true, "MAIN_GPU": " 1 ", "CACHE_RAM": 0});
        let words = LlamaRoleFields::words(&config(fields));
        assert_eq!(words.answer(AliasRole::Context), &RoleAnswer::Present("8192".into()));
        assert_eq!(
            words.answer(AliasRole::Parallel),
            &RoleAnswer::Unset,
            "a nought says nothing, as `ConfigField::word` reads it"
        );
        assert_eq!(words.word(AliasRole::CacheRam), Some("0"), "but a budget's nought is a budget said: no cache");
        assert_eq!(words.answer(AliasRole::Batch), &RoleAnswer::Unset, "an absent field is a role left unset");
        assert!(words.on(AliasRole::SwaFull), "a switch on reads on");
        assert_eq!(words.number(AliasRole::PrimaryGpu), Some(1.), "a word is read without its edge spaces");
        assert_eq!(words.answer(AliasRole::VramReserve), &RoleAnswer::NoHolder, "negative: llama.cpp keeps no field for it");
        assert_eq!(words.unheld(&[AliasRole::Context, AliasRole::VramReserve]), [AliasRole::VramReserve]);
    }

    #[test]
    fn a_kv_cache_whose_fields_disagree_keeps_both_words_and_one_that_agrees_one() {
        let apart = LlamaRoleFields::words(&config(json!({"CACHE_TYPE_K": "q8_0", "CACHE_TYPE_V": "f16"})));
        assert_eq!(apart.pair(AliasRole::KvCache), (Some("q8_0"), Some("f16")));
        let keys_only = LlamaRoleFields::words(&config(json!({"CACHE_TYPE_K": "q8_0"})));
        assert_eq!(keys_only.pair(AliasRole::KvCache), (Some("q8_0"), None), "an empty values side stays empty");
        let same = LlamaRoleFields::words(&config(json!({"CACHE_TYPE_K": "q4_0", "CACHE_TYPE_V": "q4_0"})));
        assert_eq!(same.pair(AliasRole::KvCache), (Some("q4_0"), Some("q4_0")));
        let values = RoleWords::of([(AliasRole::KvCache, RoleAnswer::Present("q4_0".into()))]);
        assert_eq!(values.pair(AliasRole::KvCache), same.pair(AliasRole::KvCache), "one value says both sides");
    }

    #[test]
    fn the_travelled_words_read_back_the_same_and_an_unheld_role_stays_unheld() {
        let words = RoleWords::of([
            (AliasRole::Context, RoleAnswer::Present("4096".into())),
            (AliasRole::Batch, RoleAnswer::Unset),
            (AliasRole::PrimaryGpu, RoleAnswer::NoHolder),
        ]);
        let said = words.json();
        assert_eq!(said, json!({"context": "4096", "batch": null}));
        let read = RoleWords::from_json(said.as_object().unwrap());
        assert_eq!(read.answer(AliasRole::Context), words.answer(AliasRole::Context));
        assert_eq!(read.answer(AliasRole::Batch), &RoleAnswer::Unset);
        assert_eq!(read.answer(AliasRole::PrimaryGpu), &RoleAnswer::NoHolder);
        assert!(!read.on(AliasRole::Context), "negative: a number is no switch");
    }
}
