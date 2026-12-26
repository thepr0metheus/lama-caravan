//! Where a start lays its projector (`MMPROJ_FILE`), and the word its line says of it: the one reading of `OFFLOAD_MMPROJ` (#517), for the
//! line of values and the line of fields the migration holds it against, for the parts and the train of the page, and for the memory a start
//! promises. Two readings would let the page show the memory while the server fills a card.
//!
//! The server's own default is a card. The caravan's, for llama.cpp's own server and PrismML's, is the machine's memory: their line always
//! says the place, in either word. A fork added by link is told only what it does not do by itself (`OwnSwitches`, #324), because its version
//! may not know the word (#758: ik_llama.cpp 4b410dc refuses `--mmproj-offload`, t0002 `--no-mmproj-offload` too). So a silent field is the
//! fork's default, a card, and so is a card the operator chose: the line names the file alone. The memory, which the operator chose, is
//! `--no-mmproj-offload`, and a version that does not know it refuses the start in its own words: the projector is never laid on a card in
//! silence. A start with every layer in the memory sees no card (`CudaCards::is_cpu`), and nothing has to be said of the place.

use super::OwnSwitches;
use crate::domain::build_fields::{BuildFields, Field};
use rules::{CudaCards, Flag};

/// The switch of one start's projector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectorSwitch {
    on_card: bool,
    word: Option<&'static str>,
}

impl ProjectorSwitch {
    const ON: &'static str = "--mmproj-offload";
    const OFF: &'static str = "--no-mmproj-offload";

    /// The switch of a start of `config` on an engine that adds the switches of `own` by itself.
    pub fn of(config: &BuildFields, own: &OwnSwitches) -> Self {
        let said = Flag::yes(config.get(Field::OFFLOAD_MMPROJ));
        if own.adds(Field::OFFLOAD_MMPROJ.name()) {
            return Self { on_card: said, word: Some(if said { Self::ON } else { Self::OFF }) };
        }
        let silent =
            config.get(Field::OFFLOAD_MMPROJ).is_none_or(|v| v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty()));
        let on_card = said || silent;
        let sees_a_card = !CudaCards::of(config.as_map()).is_cpu();
        Self { on_card, word: (!on_card && sees_a_card).then_some(Self::OFF) }
    }

    /// Whether it lays the projector on a card of the start rather than in the machine's memory. A start that sees no card lays it in the
    /// memory whatever the switch says.
    pub fn on_card(self) -> bool {
        self.on_card
    }

    /// The word the line says of the place, after the file; none where the engine does it by itself.
    pub fn word(self) -> Option<&'static str> {
        self.word
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use crate::config::args::{ArgPaths, LlamaArgs, LlamaServicePart, ModelHeaders};
    use rules::RoleWords;
    use serde_json::{Value, json};

    struct NoHeaders;

    impl ModelHeaders for NoHeaders {
        fn model_header(&self, _config: &BuildFields, _model_path: &str) -> Value {
            json!({})
        }
    }

    #[test]
    fn a_fork_keeps_an_explicit_no_even_when_it_is_not_text() {
        let place = |value: Value| {
            let fields = BuildFields::of_value(&json!({"OFFLOAD_MMPROJ":value}));
            ProjectorSwitch::of(&fields, &OwnSwitches::Named(vec![]))
        };
        for value in [json!(false), json!(0), json!("0")] {
            assert_eq!(place(value).word(), Some("--no-mmproj-offload"));
        }
        for value in [Value::Null, json!(""), json!(true), json!(1)] {
            assert!(place(value).on_card());
        }
    }

    /// The line of values and the line of fields say the same of the projector, for every engine and every word of its field: a build the
    /// migration moves starts as it did.
    #[test]
    fn both_lines_say_the_same_of_a_projector() {
        let paths = ArgPaths { model: "/m.gguf", mmproj: "/p.gguf", ..ArgPaths::default() };
        let roles = RoleWords::of([]);
        let after = |line: Vec<String>| {
            let at = line.iter().position(|word| word == "--mmproj").unwrap();
            line.iter()
                .skip(at)
                .take_while(|word| *word != "--metrics" && *word != "--no-jinja" && *word != "--no-webui")
                .cloned()
                .collect::<Vec<_>>()
        };
        let mut seen = std::collections::BTreeSet::new();
        for own in [OwnSwitches::Every, OwnSwitches::Named(vec![])] {
            for layers in ["", "0", "999"] {
                for offload in ["", "0", "1", "off", "on"] {
                    let config = json!({"MMPROJ_FILE": "p.gguf", "N_GPU_LAYERS": layers, "OFFLOAD_MMPROJ": offload});
                    let config = BuildFields::of_value(&config);
                    let values =
                        LlamaServicePart::new(&config, &roles, &own).part(&paths).head.into_iter().flat_map(|unit| unit.words);
                    let values = after(values.collect());
                    let fields = after(LlamaArgs::build_with(&config, &paths, &NoHeaders, &own));
                    assert_eq!(values, fields, "{own:?}, N_GPU_LAYERS={layers:?}, OFFLOAD_MMPROJ={offload:?}");
                    let place = ProjectorSwitch::of(&config, &own);
                    let said = std::iter::once("--mmproj").chain(["/p.gguf"]).chain(place.word()).collect::<Vec<_>>();
                    assert_eq!(values, said, "the line says the switch and nothing beside it");
                    seen.insert((place.on_card(), place.word()));
                }
            }
        }
        let every = [(false, None), (false, Some("--no-mmproj-offload")), (true, None), (true, Some("--mmproj-offload"))];
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), every, "every answer was met");
    }
}
