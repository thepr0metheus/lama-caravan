//! What the file keeps beside its accounts and pools, each as the controller reads and writes it: levels of the subscription models, models added to Routing's right column, and what the operator said a key's model does.

use super::model_jobs::ModelJobs;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

mod levels;
pub use levels::AccountModelJobs;
pub use levels::AddedModels;
pub use levels::ModelLevels;
pub use levels::UsageLevels;

/// `str(value or "").strip()`.
struct Word;

impl Word {
    fn of(value: Option<&Value>) -> String {
        if Coerce::truthy(value) { Coerce::stripped(value) } else { String::new() }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_read_from_the_file_and_the_old_steps() {
        let data = json!({"levels": {"a": {"m": {"stopAt": {"18000": 95}, "switchAt": {"18000": 5, "604800": 7}}}}, "pools": [{"steps": [{"accountId": "b", "model": "n", "switchAt": {"18000": 3}}, {"accountId": "b", "model": "n", "stopAt": {"18000": 8}}, {"accountId": "a", "model": "m", "stopAt": {"18000": 1}}]}]});
        let mut levels = ModelLevels::new(&data);
        assert_eq!(levels.of("a", "m"), (json!({"18000": 90}), json!({"18000": 90, "604800": 7})));
        assert_eq!(levels.of("b", "n"), (json!({"18000": 8}), json!({"18000": 8})));
        assert_eq!(levels.of("c", "x"), (json!({"18000": 10, "604800": 10}), json!({"18000": 10, "604800": 10})));
        assert!(!levels.is_set("c", "x"));
        levels.put("c", "x", &json!({"18000": 20}), &json!({"18000": 10}));
        assert_eq!(levels.of("c", "x"), (json!({"18000": 20}), json!({"18000": 20})));
        levels.forget_account("a");
        assert!(!levels.is_set("a", "m"));
    }

    #[test]
    fn added_models_keep_their_order() {
        let mut added = AddedModels::new(&json!({"addedModels": {"a": ["x", "y", "x", "z"]}}));
        assert_eq!(added.of("a"), ["x", "y", "z"]);
        added.put_first("a", &["z".to_string(), "nope".to_string()]);
        assert_eq!(added.of("a"), ["z", "x", "y"]);
        assert!(added.remove("a", "x"));
        assert!(!added.remove("a", "x"));
        assert_eq!(added.stored(), json!({"a": ["z", "y"]}));
    }

    #[test]
    fn what_is_said_of_a_keys_model_is_in_the_vocabulary() {
        let mut jobs = AccountModelJobs::new(&json!({"modelJobs": {"a": {"m": ["tts", "llm", "voice-chat"]}}}));
        assert_eq!(jobs.of("a", "m"), Some(vec!["llm", "tts"]));
        assert_eq!(jobs.of("  a ", " m "), Some(vec!["llm", "tts"]));
        assert_eq!(jobs.put("a", "m", &[]), None);
        assert_eq!(AccountModelJobs::unknown(&[json!("llm"), json!("x"), json!(1)]), [json!("x"), json!(1)]);
    }
}
