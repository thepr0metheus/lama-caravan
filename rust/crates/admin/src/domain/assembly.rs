//! What a launch runs, apart from what it is called and where it lies: its engine ID, its engine, its model and its settings (issue #110,
//! #724). The owner, 2026-11-15: the operator sees one word, an assembly, and a machine keeps no second copy of one; and 08.12.2026 (epic
//! #626): «Сборка выбирает айдишник движка, а не движок» — so two versions of one engine run on one machine at once, and one build on two
//! engine IDs is two assemblies. Which fields are which is the table the page is held to as well (`contract/assembly.json`), so the page
//! that starts the saved copy and the save that refuses a second one agree.

use crate::config::args::ProjectorSwitch;
use crate::domain::aliases::AliasRoles;
use crate::domain::build_fields::{BuildFields, CompanionCards, Field};
use crate::domain::runner::RunnerRegistry;
use rules::{AliasRole, AppError, Coerce};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The fields of a config by what they are to an assembly, as the table groups them: the engine and the model are the assembly's own, the
/// name, the companions and the place are no part of it, and every other field is a setting. Of the model group, the assembly's model is
/// the one field its engine launches by — the runner registry's `model_field` — and the others are no part of it (issue #128: a llama.cpp
/// cell saved with a stale `VLLM_MODEL` beside its `MODEL_FILE` was another assembly than a draft of the very same file).
pub struct AssemblyFields<'runners> {
    model: Vec<String>,
    outside: Vec<String>,
    /// The group of what the assembly is called and where it answers: the one group no run weighs by (`weighed`).
    name: Vec<String>,
    /// The roles whose value says where a build lies, as the table names them (`placeRoles`).
    place_roles: Vec<AliasRole>,
    /// The names the values of those roles' holders are said under among a build's settings (`placing`): where it lies, no part of it.
    place_values: BTreeSet<String>,
    runners: &'runners RunnerRegistry,
}

/// What a launch runs, as one value to compare: the engine ID it is kept on, the engine's id, the model fields and the settings, each said
/// as text and none empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assembly {
    /// The number of the engine ID it is kept on (#724, `on`): none where nobody said one — a config compared by its fields alone.
    engine_id: Option<String>,
    engine: String,
    model: BTreeMap<String, String>,
    settings: BTreeMap<String, String>,
}

impl Assembly {
    /// Whether it says what it runs at all: a model or a setting. One that says neither is not known, and two of them are not one
    /// assembly: absence is no sameness.
    pub fn known(&self) -> bool {
        !self.model.is_empty() || !self.settings.is_empty()
    }

    /// Whether `other` is this assembly: both known, and the same engine ID, engine, model and settings. An ID said on one of them and
    /// none on the other are two: none is no ID.
    pub fn same_as(&self, other: &Self) -> bool {
        self.known() && self == other
    }

    /// This assembly kept on engine ID `number` (#724): its number as text with spaces trimmed, an empty one none. Which ID a build is
    /// kept on is the controller's to say (`EngineIds::kept_on`); the config does not carry it.
    #[must_use]
    pub fn on(mut self, number: Option<&str>) -> Self {
        self.engine_id = number.map(Coerce::strip).filter(|number| !number.is_empty()).map(str::to_string);
        self
    }

    /// Of the saved cells `kept` — each its id, its machine and its assembly, in the order the controller keeps them — every one whose
    /// assembly another cell of the same machine keeps too: a copy saved before a start ran the saved one (issue #110). By its id, with
    /// the id of the first such other cell. A cell that repeats none is not named, and one whose config says nothing repeats nothing:
    /// absence is no sameness. The page marks the copies by this answer and holds no rule of its own (issue #122).
    pub fn repeats(kept: &[(String, String, Self)]) -> BTreeMap<String, String> {
        kept.iter()
            .filter_map(|(id, host, assembly)| {
                let other =
                    kept.iter().find(|(other, its_host, its)| other != id && its_host == host && assembly.same_as(its))?;
                Some((id.clone(), other.0.clone()))
            })
            .collect()
    }
}

impl<'runners> AssemblyFields<'runners> {
    const TABLE: &'static str = include_str!("../../../../../contract/assembly.json");
    /// What a build's value is said under among its settings, before its alias ID (`with_values`).
    pub(crate) const VALUE_MARK: char = '@';
    const OUTSIDE: [&'static str; 4] = ["engine", "name", "companions", "place"];

    /// The groups, read from the table, and the engines that say which model field each launches by. A table that does not read is the
    /// program's own fault, and said as one.
    pub fn read(runners: &'runners RunnerRegistry) -> Result<Self, AppError> {
        let table: Value = serde_json::from_str(Self::TABLE).map_err(|error| Self::broken(&error.to_string()))?;
        let group = |name: &str| -> Result<Vec<String>, AppError> {
            let words = table.get("fields").and_then(|fields| fields.get(name)).and_then(Value::as_array);
            let words = words.ok_or_else(|| Self::broken(&format!("no group {name}")))?;
            words
                .iter()
                .map(|word| {
                    word.as_str().map(str::to_string).ok_or_else(|| Self::broken(&format!("a field of {name} is no name")))
                })
                .collect()
        };
        let mut outside = Vec::new();
        for name in Self::OUTSIDE {
            outside.extend(group(name)?);
        }
        let roles = table.get("placeRoles").and_then(Value::as_array).ok_or_else(|| Self::broken("no placeRoles"))?;
        let place_roles = roles
            .iter()
            .map(|word| word.as_str().and_then(AliasRole::from_id).ok_or_else(|| Self::broken(&format!("{word} is no role"))))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { model: group("model")?, outside, name: group("name")?, place_roles, place_values: BTreeSet::new(), runners })
    }

    /// The rule over a caravan whose roles are held so — each a role with the ID of the alias that holds it: the value of a holder of a
    /// role of the place says where a build lies, as a field of the place does, and is no part of its assembly (the reader's Important 1
    /// on !1149: a build kept on card 0 went unnamed when it was asked for on card 1). A holder of another role, and an alias that holds
    /// none, give settings. Without it, every value is a setting: the rule of a caravan whose holders are not read.
    #[must_use]
    pub fn placing(mut self, holders: impl IntoIterator<Item = (AliasRole, String)>) -> Self {
        let place = holders.into_iter().filter(|(role, _)| self.place_roles.contains(role));
        self.place_values = place.map(|(_, alias)| format!("{}{alias}", Self::VALUE_MARK)).collect();
        self
    }

    /// `placing` by the holders `roles` of a caravan's aliases.
    #[must_use]
    pub fn placed_by(self, roles: &AliasRoles) -> Self {
        let held: Vec<(AliasRole, String)> =
            self.place_roles.iter().filter_map(|role| Some((*role, roles.holder(*role)?.id.clone()))).collect();
        self.placing(held)
    }

    fn broken(why: &str) -> AppError {
        AppError::with_status(format!("contract/assembly.json: {why}"), 500)
    }

    /// The engines whose fields these are.
    pub(crate) fn runners(&self) -> &'runners RunnerRegistry {
        self.runners
    }

    /// A value as the assembly says it: text with its spaces trimmed, a decimal number as its value, a JSON true or false as 1 or 0,
    /// nothing for null.
    fn word(value: &Value) -> String {
        let text = match value {
            Value::Bool(flag) => return if *flag { "1" } else { "0" }.to_string(),
            Value::Null => return String::new(),
            Value::String(text) => Coerce::strip(text).to_string(),
            other => other.to_string(),
        };
        Self::decimal(&text).unwrap_or(text)
    }

    /// A decimal number said as its value, or `None` for any other text: "1.0", "1." and "01" are "1", "0.50" and ".5" are "0.5", "-0" is
    /// "0". One setting written two ways is one setting: a saved TEMPERATURE "1.0" and a draft's "1" made two assemblies of one (issue
    /// #128). By its digits, not as a float, so a seed of twenty digits stays the seed it is; an exponent ("1e3") is text.
    fn decimal(text: &str) -> Option<String> {
        let (negative, unsigned) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        let digits = |part: &str| part.chars().all(|letter| letter.is_ascii_digit());
        if (whole.is_empty() && fraction.is_empty()) || !digits(whole) || !digits(fraction) {
            return None;
        }
        let (whole, fraction) = (whole.trim_start_matches('0'), fraction.trim_end_matches('0'));
        let whole = if whole.is_empty() { "0" } else { whole };
        let magnitude = if fraction.is_empty() { whole.to_string() } else { format!("{whole}.{fraction}") };
        Some(if negative && magnitude != "0" { format!("-{magnitude}") } else { magnitude })
    }

    /// The fields of `config` that `keep` lets through, each said as text, the empty ones left out.
    fn said(config: &BuildFields, keep: impl Fn(&str) -> bool) -> BTreeMap<String, String> {
        config
            .iter()
            .filter(|(key, _)| keep(key))
            .map(|(key, value)| (key.clone(), Self::word(value)))
            .filter(|(_, word)| !word.is_empty())
            .collect()
    }

    /// The settings of a build as this rule reads them (#651 step 5): its fields `config`, and its values by alias ID beside them where it
    /// keeps some (`values`), each under `@<alias ID>` — a name no field has. A save writes a build's values and none of its fields (the
    /// coordinator's variant 1): two builds whose values differ are two assemblies, and runs of them weigh by their values, though their
    /// fields say one.
    pub fn with_values(config: &BuildFields, values: Option<&Value>) -> BuildFields {
        let mut settings = config.clone();
        if let Some(values) = values.and_then(Value::as_object) {
            settings.extend(values.iter().map(|(alias, value)| (format!("{}{alias}", Self::VALUE_MARK), value.clone())));
        }
        settings
    }

    /// The settings of saved build `slot` (`with_values`): its fields and the values it keeps.
    pub fn of_slot(slot: &Value) -> BuildFields {
        Self::with_values(&slot.get("config").map_or_else(BuildFields::new, BuildFields::of_value), slot.get("values"))
    }

    /// Whether the machine's assembly builder carries this field as a reusable setting; of a build's values (`with_values`), whether its
    /// alias holds no role of the place (`placing`).
    pub(crate) fn is_setting(&self, field: &str) -> bool {
        !self.model.iter().chain(&self.outside).any(|outside| outside == field) && !self.place_values.contains(field)
    }

    /// The assembly of `config`: its model is the field of the model group its engine launches by; another of the group is no part of it.
    pub fn assembly(&self, config: &BuildFields) -> Assembly {
        let engine = RunnerRegistry::runner_id(config);
        let launched = self.runners.get(&engine).row().model_field;
        let model = Self::said(config, |key| launched == Some(key) && self.model.iter().any(|field| field == key));
        let settings = Self::said(config, |key| self.is_setting(key));
        Assembly { engine_id: None, engine, model, settings }
    }

    /// What a save can change about a running build. Unlike a measurement this also includes the line's alias and API prefix.
    /// The form can write its unchecked defaults as zero. Explicit zero on a default-on switch must survive (#772).
    pub(crate) fn restart_inputs(&self, slot: &Value) -> BTreeMap<String, String> {
        // Held to the form's switches by test_js_settings_run.py. The projector default belongs to the engine.
        const OFF: &[Field] = &[
            Field::CACHE_IDLE_SLOTS,
            Field::CHECK_TENSORS,
            Field::CONTEXT_SHIFT,
            Field::CORS_CREDENTIALS,
            Field::CPU_MOE,
            Field::CPU_MOE_DRAFT,
            Field::CPU_STRICT,
            Field::ENABLE_AGENT,
            Field::ENABLE_CONT_BATCHING,
            Field::ENABLE_EMBEDDINGS,
            Field::ENABLE_FLASH_ATTN,
            Field::ENABLE_JINJA,
            Field::ENABLE_MCP_PROXY,
            Field::ENABLE_MLOCK,
            Field::ENABLE_PROPS,
            Field::ENABLE_RERANK,
            Field::ENABLE_TOOLS,
            Field::ENABLE_WEBUI,
            Field::KV_UNIFIED,
            Field::MMPROJ_AUTO,
            Field::REASONING_PRESERVE,
            Field::SKIP_CHAT_PARSING,
            Field::SWA_FULL,
        ];
        let config = Self::of_slot(slot);
        let mut words = Self::said(&config, crate::fleet::start::ScoutCellConfig::sends);
        let off = |key: Field| words.get(key.name()).is_some_and(|word| word == "0");
        let projector = Field::OFFLOAD_MMPROJ;
        if off(projector)
            && !ProjectorSwitch::of(&BuildFields::default(), &self.runners.for_config(&config).own_switches()).on_card()
        {
            words.remove(projector.name());
        }
        if config.get(CompanionCards::KEY).and_then(Value::as_object).is_some_and(|layout| layout.is_empty()) {
            words.remove(CompanionCards::KEY.name());
        }
        for key in OFF {
            if words.get(key.name()).is_some_and(|word| word == "0") {
                words.remove(key.name());
            }
        }
        words
    }

    /// What a run of `config` weighs by (issue #301): every field but the name a client calls it by and where it answers — its engine,
    /// its model and settings, the files that come with the model and the place it lies in alike, each said as the assembly says it. Two
    /// configs alike here start runs that take the same room and time; a measurement of one run is a measurement of the other.
    pub fn weighed(&self, config: &BuildFields) -> BTreeMap<String, String> {
        Self::said(config, |key| !self.name.iter().any(|field| field == key))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::runner::RunnerDefaults;
    use serde_json::json;

    fn config(value: Value) -> BuildFields {
        BuildFields::of_map(value.as_object().cloned().unwrap_or_default())
    }

    fn runners() -> RunnerRegistry {
        RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".into(), home: "/h".into() })
            .unwrap_or_else(|error| panic!("{error}"))
    }

    /// Issue #128: of the model group, the field the engine launches by is the model; another is no part of it.
    #[test]
    fn the_model_is_the_field_its_engine_launches_by() {
        let registry = runners();
        let fields = AssemblyFields::read(&registry).unwrap_or_else(|error| panic!("{error}"));
        let same = |a: Value, b: Value| fields.assembly(&config(a)).same_as(&fields.assembly(&config(b)));
        let q5 = "bartowski/gemma-GGUF/Q5_K_M/gemma-Q5_K_M.gguf";
        assert!(
            same(
                json!({"RUNNER": "llama-server", "MODEL_FILE": q5, "VLLM_MODEL": "/home/caravan/models/gemma/Q8_0/gemma-Q8_0.gguf", "CTX_SIZE": "5000"}),
                json!({"RUNNER": "llama-server", "MODEL_FILE": q5, "VLLM_MODEL": q5, "CTX_SIZE": "5000"})
            ),
            "llama-server runs MODEL_FILE: a stale VLLM_MODEL beside it is no part of the assembly"
        );
        assert!(
            same(
                json!({"RUNNER": "vllm", "VLLM_MODEL": "/srv/qwen3-8b", "MODEL_FILE": "x.gguf", "MAX_MODEL_LEN": "32768"}),
                json!({"RUNNER": "vllm", "VLLM_MODEL": "/srv/qwen3-8b", "MAX_MODEL_LEN": "32768"})
            ),
            "and vLLM runs VLLM_MODEL: a MODEL_FILE left beside it is none"
        );
        // The negatives share a setting, so that the model alone tells them apart: two configs that say nothing are not one anyway.
        assert!(
            !same(
                json!({"RUNNER": "vllm", "VLLM_MODEL": "/srv/qwen3-8b", "MAX_MODEL_LEN": "32768"}),
                json!({"RUNNER": "vllm", "VLLM_MODEL": "/srv/qwen3-14b", "MAX_MODEL_LEN": "32768"})
            ),
            "negative: the field it runs is its model, and another model is another assembly"
        );
        assert!(
            !same(
                json!({"MODEL_FILE": q5, "VLLM_MODEL": q5, "CTX_SIZE": "5000"}),
                json!({"MODEL_FILE": "gemma-Q8_0.gguf", "VLLM_MODEL": q5, "CTX_SIZE": "5000"})
            ),
            "negative: a VLLM_MODEL alike does not make another MODEL_FILE the same llama.cpp assembly"
        );
        assert!(
            !fields.assembly(&config(json!({"RUNNER": "llama-server", "VLLM_MODEL": q5}))).known(),
            "negative: a model field the engine does not run says nothing of what it runs"
        );
    }

    /// Issue #128: a decimal number is its value, by its digits.
    #[test]
    fn a_decimal_number_is_its_value() {
        let decimal = |text: &str| AssemblyFields::decimal(text);
        for (text, value) in [
            ("1.0", "1"),
            ("1", "1"),
            ("1.", "1"),
            ("01", "1"),
            ("0.50", "0.5"),
            (".5", "0.5"),
            ("+2.10", "2.1"),
            ("-0.0", "0"),
            ("-1.50", "-1.5"),
            ("12345678901234567890", "12345678901234567890"),
        ] {
            assert_eq!(decimal(text).as_deref(), Some(value), "{text}");
        }
        for text in ["", ".", "-", "1e3", "v1.0", "1.2.3", "1 000", "0x10", "inf"] {
            assert_eq!(decimal(text), None, "negative: {text:?} is text");
        }
        assert_ne!(
            decimal("12345678901234567890"),
            decimal("12345678901234567891"),
            "negative: by its digits — two seeds that one float would hold alike stay two"
        );
        let registry = runners();
        let fields = AssemblyFields::read(&registry).unwrap_or_else(|error| panic!("{error}"));
        let same = |a: Value, b: Value| fields.assembly(&config(a)).same_as(&fields.assembly(&config(b)));
        assert!(
            same(
                json!({"MODEL_FILE": "m.gguf", "TEMPERATURE": "1.0", "TOP_P": 0.95}),
                json!({"MODEL_FILE": "m.gguf", "TEMPERATURE": "1", "TOP_P": "0.950"})
            ),
            "a setting is its value: 1.0 and 1, a JSON 0.95 and 0.950"
        );
        assert!(
            !same(json!({"MODEL_FILE": "m.gguf", "TEMPERATURE": "1.5"}), json!({"MODEL_FILE": "m.gguf", "TEMPERATURE": "1.05"})),
            "negative: another value is another setting"
        );
    }

    #[test]
    fn the_name_and_the_place_are_no_part_of_it_and_the_engine_is() {
        let registry = runners();
        let fields = AssemblyFields::read(&registry).unwrap_or_else(|error| panic!("{error}"));
        let one =
            fields.assembly(&config(json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "a", "MAIN_GPU": "0"})));
        let named =
            fields.assembly(&config(json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "b", "MAIN_GPU": "1"})));
        assert!(one.same_as(&named), "the name and the card are no part of an assembly");
        let other = fields.assembly(&config(json!({"RUNNER": "basalt", "MODEL_FILE": "m.gguf", "CTX_SIZE": "4096"})));
        assert!(!one.same_as(&other), "negative: another engine is another assembly");
        let empty = fields.assembly(&config(json!({"MODEL_NAME": "a"})));
        assert!(
            !empty.known() && !empty.same_as(&empty),
            "negative: a config that says nothing is the same as nothing, not even itself"
        );
    }

    #[test]
    fn a_copy_of_an_assembly_on_its_machine_is_named_with_the_cell_it_repeats() {
        let registry = runners();
        let fields = AssemblyFields::read(&registry).unwrap_or_else(|error| panic!("{error}"));
        let cell = |id: &str, host: &str, value: Value| (id.to_string(), host.to_string(), fields.assembly(&config(value)));
        let on = |id: &str, number: &str| {
            let assembly = fields.assembly(&config(json!({"MODEL_FILE": "n.gguf", "CTX_SIZE": "4096"}))).on(Some(number));
            (id.to_string(), "box".to_string(), assembly)
        };
        let kept = [
            cell("c1", "box", json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "a", "MAIN_GPU": "0"})),
            cell("c2", "box", json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "8192"})),
            cell("c3", "box", json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "b", "MAIN_GPU": "1"})),
            cell("c4", "far", json!({"MODEL_FILE": "m.gguf", "CTX_SIZE": "4096"})),
            cell("c5", "box", json!({"MODEL_NAME": "a"})),
            cell("c6", "box", json!({"MODEL_NAME": "b"})),
            on("c7", "E1"),
            on("c8", "E2"),
        ];
        let repeats = Assembly::repeats(&kept);
        assert_eq!(
            repeats.get("c1").map(String::as_str),
            Some("c3"),
            "a copy names the first other cell that keeps its assembly"
        );
        assert_eq!(repeats.get("c3").map(String::as_str), Some("c1"), "and that cell names it back");
        assert_eq!(repeats.get("c2"), None, "negative: another setting is another assembly, and repeats none");
        assert_eq!(repeats.get("c4"), None, "negative: another machine's copy is its own");
        assert!(
            !repeats.contains_key("c5") && !repeats.contains_key("c6"),
            "negative: two configs that say nothing repeat nothing: {repeats:?}"
        );
        assert!(
            !repeats.contains_key("c7") && !repeats.contains_key("c8"),
            "negative (#724): two builds apart only by their engine ID repeat nothing: {repeats:?}"
        );
        assert_eq!(repeats.len(), 2, "nothing else is named: {repeats:?}");
    }
}
