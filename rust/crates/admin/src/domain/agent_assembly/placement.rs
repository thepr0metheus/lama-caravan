//! Where a draft runs, written as its runner's own fields (issue #288): the cards the agent named by UUID, by the numbers the machine's
//! report gives them, or the processor. The page's planner places a cell the same way (`ComputeFields`, `CardPin`, static/js/placement.js):
//! llama.cpp by `DEVICE` and its layers, a runner that loads on one card by the card its ENV pins. An engine its package puts on the
//! processor alone is placed there by an ENV that shows it no card, as its trial is (#414, #520). What the controller cannot write for a
//! runner is refused by name, never guessed, and every written placement is read back by the runner's own reading (`Runner::cards`):
//! a placement the start would read otherwise is no placement of the draft's.

use crate::domain::aliases::RoleWriter;
use crate::domain::build_fields::BuildFields;
use crate::domain::build_fields::Field;
use crate::domain::runner::Runner;
use rules::{AliasRole, LlamaRoleFields};
use serde_json::json;

/// The placement of one draft on one runner.
pub struct DraftPlacement<'a> {
    runner: &'a dyn Runner,
    /// The cards by the board's numbers, ascending; empty for the processor.
    cards: Vec<u32>,
}

impl<'a> DraftPlacement<'a> {
    /// The fields a placement writes, whichever runner it is: a setting may write none of them. The main card is the role
    /// `primary-gpu`, which a llama.cpp draft keeps in llama.cpp's field.
    pub const FIELDS: [&'static str; 4] = ["N_GPU_LAYERS", "DEVICE", LlamaRoleFields::MAIN_GPU, "ENV"];

    /// The placement on `cards` (board numbers; empty: the processor).
    pub fn new(runner: &'a dyn Runner, mut cards: Vec<u32>) -> Self {
        cards.sort_unstable();
        cards.dedup();
        Self { runner, cards }
    }

    /// The fields that place the draft, or the reason the controller cannot place this runner so: `placement_cpu_unsupported` for a
    /// runner the controller does not put on the processor, `placement_cards_unsupported` for more than one card of a runner other than
    /// llama.cpp's. A runner other than llama.cpp's goes on the processor only where its package says its engine computes there alone
    /// (`devices.cpu_only`, issue #520): its ENV then shows it no card, as its trial is shown none (#414); of any other the controller
    /// does not know how its engine is kept off a card, and says so.
    pub fn fields(&self) -> Result<BuildFields, &'static str> {
        let row = self.runner.row();
        if row.llama_config {
            return self.llama();
        }
        match self.cards.as_slice() {
            [] if row.cpu_only => Ok(Self::shown("")),
            [] => Err("placement_cpu_unsupported"),
            [card] => Ok(Self::shown(&card.to_string())),
            _ => Err("placement_cards_unsupported"),
        }
    }

    /// The ENV that shows the engine the cards `visible` names (`CUDA_VISIBLE_DEVICES`): one card's number, or nothing for no card.
    fn shown(visible: &str) -> BuildFields {
        let mut fields = BuildFields::new();
        fields.put(Field::ENV, json!(format!("CUDA_VISIBLE_DEVICES={visible}")));
        fields
    }

    /// llama.cpp: on the processor every layer stays in RAM; on cards `DEVICE` names them and the server fits its layers itself. The
    /// main card goes in the role `primary-gpu` (`RoleWriter`): `placement_main_gpu_unwritten` where the draft has no place for it.
    fn llama(&self) -> Result<BuildFields, &'static str> {
        let mut fields = BuildFields::new();
        let main = if self.cards.is_empty() {
            fields.put(Field::N_GPU_LAYERS, json!("0"));
            fields.put(Field::DEVICE, json!(""));
            String::new()
        } else {
            let named: Vec<String> = self.cards.iter().map(|card| format!("CUDA{card}")).collect();
            fields.put(Field::N_GPU_LAYERS, json!("auto"));
            fields.put(Field::DEVICE, json!(named.join(",")));
            // absent-ok: a card list is not empty here.
            self.cards.first().map(u32::to_string).unwrap_or_default()
        };
        let mut writer = RoleWriter::of(self.runner.row(), &mut fields);
        writer.set(AliasRole::PrimaryGpu, Some(&main)).map_err(|_no_place| "placement_main_gpu_unwritten")?;
        Ok(fields)
    }

    /// Whether the runner reads `config` as this placement on a machine of `machine` cards: the read-back every written placement passes.
    pub fn holds(&self, config: &BuildFields, machine: &[u32]) -> bool {
        self.runner.cards(config).on(machine).is_some_and(|mut read| {
            read.sort_unstable();
            read == self.cards
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "fixed input in a test")]

    use super::DraftPlacement;
    use crate::domain::build_fields::BuildFields;
    use crate::domain::runner::{RunCards, RunnerRegistry};
    use crate::tests::{TestApp, TestFolder};
    use serde_json::{Value, json};

    fn placed(registry: &RunnerRegistry, runner: &str, cards: Vec<u32>) -> Result<BuildFields, &'static str> {
        let placement = DraftPlacement::new(registry.get(runner), cards);
        let mut config = placement.fields()?;
        config.insert("RUNNER".to_string(), json!(runner));
        assert!(placement.holds(&config, &[0, 1, 2]), "{runner}: the runner reads back the placement it was given");
        Ok(config)
    }

    #[test]
    fn llama_cpp_takes_its_cards_by_device_and_the_processor_by_no_layers() {
        let folder = TestFolder::new("draft-placement-llama");
        let app = TestApp::over(&folder.path, &[]);
        let config = placed(&app.runners, "llama-server", vec![2, 0]).unwrap();
        assert_eq!(config["DEVICE"], "CUDA0,CUDA2");
        assert_eq!(config["MAIN_GPU"], "0");
        assert_eq!(config["N_GPU_LAYERS"], "auto");
        let cpu = placed(&app.runners, "llama-server", vec![]).unwrap();
        assert_eq!(cpu["N_GPU_LAYERS"], "0", "on the processor no layer is on a card");
    }

    #[test]
    fn a_runner_of_one_card_is_pinned_and_refuses_what_the_controller_cannot_write() {
        let folder = TestFolder::new("draft-placement-pin");
        let app = TestApp::over(&folder.path, &[]);
        let config = placed(&app.runners, "vllm", vec![1]).unwrap();
        assert_eq!(config["ENV"], "CUDA_VISIBLE_DEVICES=1");
        assert_eq!(placed(&app.runners, "vllm", vec![0, 1]).err(), Some("placement_cards_unsupported"));
        assert_eq!(placed(&app.runners, "vllm", vec![]).err(), Some("placement_cpu_unsupported"));
    }

    /// Issue #520: an engine its package says computes on the processor alone (`devices.cpu_only`, moonshine) is placed there by an ENV
    /// that shows it no card, as its trial is (#414), and its runner reads that back as the processor, on a machine with cards (`placed`)
    /// and on one without; without that pin its settings say nowhere. An engine whose package does not say so is still refused the
    /// processor: the controller writes none for it.
    #[test]
    fn an_engine_on_the_processor_alone_is_shown_no_card_and_no_other_is_put_there() {
        let folder = TestFolder::new("draft-placement-cpu-only");
        let app = TestApp::over(&folder.path, &[]);
        let moonshine = app.runners.get("moonshine");
        assert!(moonshine.row().cpu_only, "moonshine's package says the processor alone");
        let config = placed(&app.runners, "moonshine", vec![]).unwrap();
        assert_eq!(config["ENV"], "CUDA_VISIBLE_DEVICES=", "the engine is shown no card");
        assert_eq!(moonshine.cards(&config), RunCards::Processor, "the caravan counts no card of it");
        let placement = DraftPlacement::new(moonshine, vec![]);
        assert!(placement.holds(&config, &[]), "read back on a machine of no card");
        let mut unpinned = config.clone();
        unpinned.remove("ENV");
        assert!(!placement.holds(&unpinned, &[0, 1]), "negative: with no pin its settings say nowhere, not the processor");
        for runner in ["transcribe", "voice-clone"] {
            assert!(!app.runners.get(runner).row().cpu_only, "{runner}: a package that does not say the processor alone");
            assert_eq!(placed(&app.runners, runner, vec![]).err(), Some("placement_cpu_unsupported"), "negative: {runner}");
        }
    }

    #[test]
    fn a_placement_the_runner_reads_otherwise_does_not_hold() {
        let folder = TestFolder::new("draft-placement-readback");
        let app = TestApp::over(&folder.path, &[]);
        let placement = DraftPlacement::new(app.runners.get("llama-server"), vec![1]);
        let mut config = placement.fields().unwrap();
        config.insert("N_GPU_LAYERS".to_string(), Value::from("0"));
        assert!(!placement.holds(&config, &[0, 1]), "negative: no layer on a card is the processor, not card 1");
    }
}
