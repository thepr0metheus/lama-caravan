//! The threads a llama.cpp start computes with (issue #127).
//!
//! Threads that follow from where a model lies are the place's own field, `PLACE_THREADS`: "1" with the whole model on the cards, the
//! machine's cores with a part of it in RAM, as the page's placement plan works them out (static/js/placement.js `PlacementPlan.fields`).
//! Threads the operator sets are settings, `THREADS` and `THREADS_BATCH`, and win. Until issue #127 the place wrote `THREADS` and
//! `THREADS_BATCH` itself, and the rule of one assembly reads every field outside its groups as a setting (`contract/assembly.json`): an
//! assembly moved from the cards into RAM, or back, came out another assembly, the controller no longer knew it, and a draft of the same
//! settings made a second copy. `PLACE_THREADS` stands in the table's `place` group, so a move changes no setting. The page draws by the
//! same rule (static/js/placement.js `LaunchThreads`), and one table holds the two (`contract/place_threads.json`).

use crate::domain::build_fields::BuildFields;
use rules::{AliasRole, Coerce, LlamaRoleFields, RoleWords};
use serde_json::json;

/// The threads of one config.
pub struct LaunchThreads<'config> {
    /// The build's words for the operator's roles (`OWN`).
    roles: RoleWords,
    config: &'config BuildFields,
}

impl<'config> LaunchThreads<'config> {
    /// The field the place writes its threads in.
    pub const PLACE: &'static str = "PLACE_THREADS";
    /// The operator's roles, each the flag's first word: `--threads`, then `--threads-batch`.
    pub const OWN: [AliasRole; 2] = [AliasRole::Threads, AliasRole::BatchThreads];

    /// The threads a llama.cpp build of `config` says (`LlamaRoleFields::words`).
    pub fn of(config: &'config BuildFields) -> Self {
        Self { roles: LlamaRoleFields::words(config.as_map()), config }
    }

    /// The operator's role of `OWN` a field of llama.cpp's line keeps; none for another field.
    pub fn own_role(field: &str) -> Option<AliasRole> {
        Self::OWN.into_iter().find(|role| LlamaRoleFields::of(*role).contains(&field))
    }

    /// What a field says, or `None`: an empty value is no value, and spaces are no part of one — as the command builder reads every
    /// field (`LlamaArgs`).
    fn said(&self, key: &str) -> Option<String> {
        let value = self.config.get_named(key).filter(|value| !value.is_null());
        let word = Coerce::strip(&Coerce::str_of(value)).to_string();
        (!word.is_empty()).then_some(word)
    }

    /// The value of the flag of `role` (one of `OWN`): what the operator set there, else the place's threads; `None` is no flag, and
    /// llama.cpp takes its own.
    pub fn flag(&self, role: AliasRole) -> Option<String> {
        self.roles.word(role).map(str::to_string).or_else(|| self.said(Self::PLACE))
    }

    /// A config saved before issue #127, its threads made the place's: `THREADS` and `THREADS_BATCH` said alike go to `PLACE_THREADS`
    /// and leave the settings. Every writer of the caravan's own — the placement plan, the GPU and the CPU tiles, the RAM lane's
    /// "Use N" and a new cell's defaults — wrote the two at once and alike, and the operator sets each by itself (the settings' panel
    /// has a meaning for each). Said apart, one of them at least is the operator's, and both stay settings; a config that has a
    /// `PLACE_THREADS` already was saved after the change, and is left alone. The start is given the very same flags either way
    /// (`flag`). Whether it moved them.
    pub fn place_pair(config: &mut BuildFields) -> bool {
        let this = LaunchThreads::of(config);
        let [threads, batch] = Self::OWN.map(|role| this.roles.word(role).map(str::to_string));
        let (Some(threads), Some(batch)) = (threads, batch) else {
            return false;
        };
        if threads != batch || this.said(Self::PLACE).is_some() {
            return false;
        }
        for field in Self::OWN.iter().flat_map(|role| LlamaRoleFields::of(*role)) {
            config.take_in_order(field);
        }
        config.put_named(Self::PLACE.to_string(), json!(threads));
        true
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn config(value: Value) -> BuildFields {
        BuildFields::of_map(value.as_object().cloned().unwrap_or_default())
    }

    #[test]
    fn a_pair_said_alike_is_the_place_s_and_the_start_keeps_its_flags() {
        let flags = |config: &BuildFields| {
            let threads = LaunchThreads::of(config);
            (threads.flag(AliasRole::Threads), threads.flag(AliasRole::BatchThreads))
        };
        let mut placed = config(json!({"MODEL_FILE": "m.gguf", "THREADS": "16", "THREADS_BATCH": " 16 "}));
        let before = flags(&placed);
        assert!(LaunchThreads::place_pair(&mut placed), "a pair said alike moves");
        assert_eq!(placed, config(json!({"MODEL_FILE": "m.gguf", "PLACE_THREADS": "16"})), "into the place, out of the settings");
        assert_eq!(flags(&placed), before, "and the start is given the same flags");
        for kept in [
            json!({"THREADS": "8", "THREADS_BATCH": "1"}),
            json!({"THREADS": "8"}),
            json!({"THREADS_BATCH": "8"}),
            json!({"THREADS": "", "THREADS_BATCH": ""}),
            json!({"THREADS": "4", "THREADS_BATCH": "4", "PLACE_THREADS": "16"}),
        ] {
            let mut settings = config(kept.clone());
            assert!(!LaunchThreads::place_pair(&mut settings), "negative: {kept} stays as it was");
            assert_eq!(settings, config(kept), "and nothing in it is touched");
        }
    }
}
