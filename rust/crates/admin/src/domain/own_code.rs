//! A model that loads with its own Python code (issue #154). Any of the files `transformers` reads `auto_map` from names the classes of that
//! code (`models::model_code`, and `models::checkpoints::CheckpointConfig::custom_code` carries the answer), and vLLM refuses to load it —
//! «contains custom code which must be executed to correctly load the model» — unless it is started with `--trust-remote-code`. That code is
//! the model's authors', and it runs on the
//! machine: the trust is the operator's word on each assembly, the role `trust-model-code` its runner keeps (`legacy field mapping`
//! of its package, engines/vllm), and nothing here turns it on. A start of such a model with that role off — or held by no alias, on a
//! build on values (#650 step 2) — is refused before the scout is asked, in words that say why and where to turn it on, rather than
//! failing in the cell's log. The page holds the same rule (`static/js/model-code.js`); the two run one table of cases,
//! `contract/model_code.json`.

use crate::domain::aliases::BuildRoles;
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::RunnerRow;
use rules::{AliasRole, AppError};

/// The rule.
pub struct OwnCode;

impl OwnCode {
    /// The config field that tells `row`'s runner to trust a model's own code: the field its package keeps the role
    /// `trust-model-code` in. None for a runner that keeps none — it runs no such code, or a launcher of its own says the word itself.
    pub fn field(row: &RunnerRow) -> Option<&'static str> {
        BuildRoles::field_of(row, AliasRole::TrustModelCode)
    }

    /// Whether a start of `config` on `row`'s runner is refused: its model loads with its own code (`needs`), the runner runs that code
    /// only when told, and the build does not tell it. A need nobody knows (`None`: no config.json read) refuses nothing — the start is
    /// not refused on a guess.
    pub fn refused(row: &RunnerRow, config: &BuildFields, needs: Option<bool>) -> bool {
        needs == Some(true) && Self::field(row).is_some() && !BuildRoles::of(row, config).words().on(AliasRole::TrustModelCode)
    }

    /// The same as a start says it: why, and where the trust is turned on. `model` is the model as the cell names it. The refusal carries the
    /// key a page says it by and its params (issue #167: it reached the operator as an English toast); the English stays in the body, where the
    /// log and `curl` read it.
    pub fn check(row: &RunnerRow, config: &BuildFields, needs: Option<bool>, model: &str) -> Result<(), AppError> {
        if !Self::refused(row, config, needs) {
            return Ok(());
        }
        let said = BuildRoles::of(row, config).said_as(AliasRole::TrustModelCode);
        let field = said.as_str();
        Err(AppError::new(format!(
            "{model} loads with its own Python code (its auto_map, in config.json or in the tokenizer's or the processor's file), which the \
             engine runs only when the assembly trusts it: turn on Trust model code ({field}) in the assembly's settings, and only for \
             authors you trust — that code runs on the machine"
        ))
        .said("startCodeRefused", [("model", model), ("field", field)]))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
    use serde_json::json;

    fn registry() -> RunnerRegistry {
        RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".to_string(), home: "/h".to_string() }).unwrap()
    }

    fn config(value: serde_json::Value) -> BuildFields {
        BuildFields::of_value(&value)
    }

    #[test]
    fn the_field_is_the_carrier_of_the_meaning() {
        let runners = registry();
        assert_eq!(OwnCode::field(runners.get("vllm").row()), Some("TRUST_REMOTE_CODE"));
        assert_eq!(OwnCode::field(runners.get("llama-server").row()), None, "negative: llama.cpp runs no model's code");
        assert_eq!(
            OwnCode::field(runners.get("minicpm-omni").row()),
            None,
            "negative: a launcher of its own says the word itself"
        );
    }

    #[test]
    fn a_start_of_a_model_of_its_own_code_waits_for_the_trust() {
        let runners = registry();
        let vllm = runners.get("vllm").row();
        let refused = OwnCode::check(vllm, &config(json!({"VLLM_MODEL": "M/o/AWQ"})), Some(true), "M/o/AWQ").unwrap_err();
        for said in ["M/o/AWQ", "auto_map", "Trust model code", "TRUST_REMOTE_CODE", "runs on the machine"] {
            assert!(refused.message.contains(said), "the refusal says {said}: {}", refused.message);
        }
        // The page says these words in its own language (issue #167): the answer carries the key and its params beside the English.
        assert_eq!(
            refused.answer(),
            json!({"error": refused.message, "key": "startCodeRefused", "params": {"field": "TRUST_REMOTE_CODE", "model": "M/o/AWQ"}})
        );
        assert!(
            OwnCode::check(vllm, &config(json!({"TRUST_REMOTE_CODE": "1"})), Some(true), "m").is_err(),
            "an old field cannot grant trust"
        );
        assert!(
            OwnCode::check(vllm, &config(json!({"roleWords":{"trust-model-code": "1"}})), Some(true), "m").is_ok(),
            "trusted, it starts"
        );
        assert!(OwnCode::check(vllm, &config(json!({})), Some(false), "m").is_ok(), "negative: a model of no code of its own");
        assert!(OwnCode::check(vllm, &config(json!({})), None, "m").is_ok(), "negative: a need nobody knows refuses nothing");
        let llama = runners.get("llama-server").row();
        assert!(OwnCode::check(llama, &config(json!({})), Some(true), "m").is_ok(), "negative: a runner that carries no trust");
    }

    /// A refusal nobody translates stays the body it was: only a keyed one grows `key` and `params`, so every answer held in the frozen
    /// tables (`tests/frozen`) is untouched by this.
    #[test]
    fn a_refusal_without_a_key_answers_as_it_always_did() {
        assert_eq!(AppError::new("no such cell").answer(), json!({"error": "no such cell"}));
        assert_eq!(AppError::with_status("no such cell", 404).answer(), json!({"error": "no such cell"}));
    }
}
