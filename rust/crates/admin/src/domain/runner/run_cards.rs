//! The cards a start of a config lands on, as its runner reads its settings (issue #301): an on-demand group shares its cards among its
//! assemblies, and one whose start lands elsewhere is refused in words. Read from the settings, never from a run: a group is made before
//! its assemblies ran, and the settings are what the next start does. Each runner says its own (`Runner::cards`): llama.cpp by
//! `DEVICE`, the runners that load on one card by the card their ENV pins, a package that names its cards in a field of its own by that
//! field (`devices.cards_field`, #410), one that counts them by the field of its tensor parallel (`devices.cards_by`, #411); what a
//! runner cannot tell from its settings is said to be unsaid, never guessed into a card.

use super::{BuildFields, PinnedCard};
use rules::{AliasRole, AppError, CudaCards, RoleWords};
use serde_json::{Value, json};

/// Where a start of a config lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunCards {
    /// These cards, by the board's numbers: the order `nvidia-smi` and the board count them in, as every engine is started with
    /// (`CUDA_DEVICE_ORDER=PCI_BUS_ID`).
    Named(Vec<u32>),
    /// Every card its machine has: the settings name none, and the engine takes the cards it sees.
    Every,
    /// No card: it computes on the processor.
    Processor,
    /// Not to be told from its settings: a command of the operator's own, a pin that names no card.
    Unsaid,
}

impl RunCards {
    /// The card the ENV's `CUDA_VISIBLE_DEVICES` pins (`PinnedCard::written`), or none where no row pins one. An empty value shows the
    /// process no card; a word that is no card's number is unsaid — ENV rows are cut at commas (`EnvField`), so a row names one card.
    pub fn pinned(config: &BuildFields) -> Option<Self> {
        let written = PinnedCard::written(config)?;
        if written.is_empty() {
            return Some(Self::Processor);
        }
        Some(PinnedCard::number(&written).map_or(Self::Unsaid, |card| Self::Named(vec![card])))
    }

    /// The cards of a runner that loads on one card: the one its ENV pins, else card 0, where an unpinned start lands; a runner that picks
    /// its device itself while nothing pins one (`auto_device`) lands where it decides, which its settings do not say.
    pub fn one_card(config: &BuildFields, picks_itself: bool) -> Self {
        Self::pinned(config).unwrap_or(if picks_itself { Self::Unsaid } else { Self::Named(vec![0]) })
    }

    /// The cards this placement takes on a machine of `cards`: none where the settings do not say; an empty list on the processor.
    pub fn on(&self, cards: &[u32]) -> Option<Vec<u32>> {
        match self {
            Self::Named(named) => Some(named.clone()),
            Self::Every => Some(cards.to_vec()),
            Self::Processor => Some(Vec::new()),
            Self::Unsaid => None,
        }
    }
}

/// The config field a package names the cards of a start in (`devices.cards_by = "visible-gpus"` with `devices.cards_field`, #410):
/// CUDA's names of the cards (`CUDA1,CUDA0`), every card of the machine where it names none. The field is the placement's, the way
/// llama.cpp's `DEVICE` is: no meaning carries it, and a portable set never copies it (#251). The one reading of that field, for where the
/// start lands, whether its settings place it, and the line that tells the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardsField {
    field: &'static str,
}

impl CardsField {
    /// The word of `devices.cards_by` that says the cards are named in a field: the one the format takes.
    pub const WORD: &'static str = "visible-gpus";

    /// The field `field` names the cards.
    pub fn new(field: &'static str) -> Self {
        Self { field }
    }

    /// The config field.
    pub fn field(self) -> &'static str {
        self.field
    }

    /// The distinct cards the field names, by the board's numbers; none where it is empty or absent: the engine takes every card it
    /// sees. A value that names no distinct cards is refused with the field's name, never read as none.
    pub fn named(self, config: &BuildFields) -> Result<Option<Vec<u32>>, AppError> {
        let Some(value) = config.get_named(self.field).filter(|value| !value.is_null()) else {
            return Ok(None);
        };
        let named = value.as_str().map(str::trim);
        if named == Some("") {
            return Ok(None);
        }
        named.and_then(CudaCards::named_boards).map(Some).ok_or_else(|| {
            AppError::new(format!("{} must name distinct CUDA cards (for example CUDA1), got {value}", self.field))
        })
    }

    /// The cards a start lands on: the ones the field names, every card where it names none, unsaid where it does not read.
    pub fn cards(self, config: &BuildFields) -> RunCards {
        match self.named(config) {
            Ok(Some(cards)) => RunCards::Named(cards),
            Ok(None) => RunCards::Every,
            Err(_) => RunCards::Unsaid,
        }
    }
}

/// How the cards of a start are picked, as its package says (`devices.cards_by`): named in a field of the placement (`visible-gpus`,
/// #410), or counted by the field of the meaning `tensor-parallel` (#411). A row that says neither lands as its runner's rule says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardsBy {
    /// The cards a field of the placement names (`devices.cards_field`), every card where it names none.
    Named(CardsField),
    /// As many cards as the field of `tensor-parallel` counts (`ParallelCards`).
    Parallel,
}

impl CardsBy {
    /// What the format's word says, with the field its cards are named in: none for a word this reader does not read, or for cards
    /// named in no field.
    pub fn of(word: &str, field: Option<&'static str>) -> Option<Self> {
        match (word, field) {
            (CardsField::WORD, Some(field)) => Some(Self::Named(CardsField::new(field))),
            (word, None) if AliasRole::from_id(word) == Some(AliasRole::TensorParallel) => Some(Self::Parallel),
            _ => None,
        }
    }

    /// The field the cards are named in; none for cards counted by a number.
    pub fn named_in(self) -> Option<CardsField> {
        match self {
            Self::Named(cards) => Some(cards),
            Self::Parallel => None,
        }
    }

    /// The row's snapshot of it: the word of `devices.cards_by`, and the field a start's cards are named in where it names them.
    pub fn fields(self) -> Value {
        match self {
            Self::Named(cards) => json!({"by": CardsField::WORD, "field": cards.field()}),
            Self::Parallel => json!({"by": AliasRole::TensorParallel.id()}),
        }
    }
}

/// How many cards a start over tensor parallel takes, by the build's value of the role `tensor-parallel` (#411): one where it says one,
/// nought or nothing; that many where it says a whole number above one; unsaid where it says no number. The one reading of that role,
/// for the cards a start lands on and what it keeps of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelCards {
    /// One card: the one its ENV pins, else card 0.
    One,
    /// The first cards of the machine, this many.
    Many(u32),
    /// A count that is no number.
    Unsaid,
}

impl ParallelCards {
    /// What the build says; one for a build that says nothing, or whose engine hears no such role.
    pub fn of(roles: &RoleWords) -> Self {
        let Some(said) = roles.word(AliasRole::TensorParallel) else { return Self::One };
        match said {
            "0" | "1" => Self::One,
            said => said.parse::<u32>().ok().filter(|cards| *cards > 1).map_or(Self::Unsaid, Self::Many),
        }
    }

    /// The cards a start lands on. One: the card its ENV pins, else card 0. Several: the first cards of the machine, as many as it
    /// says; a pin of one card under a start over several, or a count that is no number, does not say where it lands.
    pub fn cards(self, config: &BuildFields) -> RunCards {
        match (self, RunCards::pinned(config)) {
            (Self::One, _) => RunCards::one_card(config, false),
            (Self::Many(cards), None) => RunCards::Named((0..cards).collect()),
            _ => RunCards::Unsaid,
        }
    }

    /// How many cards a start keeps its weights for (`RamOffload`): a count that is no number keeps those of one, the least a start
    /// takes.
    pub fn count(self) -> u32 {
        match self {
            Self::Many(cards) => cards,
            Self::One | Self::Unsaid => 1,
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn config(value: serde_json::Value) -> BuildFields {
        BuildFields::of_map(value.as_object().cloned().unwrap_or_default())
    }

    #[test]
    fn a_numeric_pin_reserves_the_card_it_names() {
        let gpus = [json!({"index": 0}), json!({"index": "1"})];
        for (word, device, cards) in [
            ("01", Some(1), RunCards::Named(vec![1])),
            ("00", Some(0), RunCards::Named(vec![0])),
            ("0", Some(0), RunCards::Named(vec![0])),
            ("1", Some(1), RunCards::Named(vec![1])),
            ("", None, RunCards::Processor),
            ("two", None, RunCards::Unsaid),
            ("+1", None, RunCards::Unsaid),
            ("4294967296", None, RunCards::Unsaid),
            ("02", None, RunCards::Named(vec![2])),
            ("0,1", Some(0), RunCards::Named(vec![0])), // EnvField splits rows at commas.
        ] {
            let cfg = config(json!({"ENV": format!("CUDA_VISIBLE_DEVICES={word}")}));
            assert_eq!((PinnedCard::of(&cfg, &gpus), RunCards::pinned(&cfg)), (device, Some(cards)), "{word:?}");
            assert_eq!(PinnedCard::of(&cfg, &[]), None, "no cards reported: {word:?}");
        }
    }

    #[test]
    fn a_pin_is_one_card_none_or_unsaid() {
        let pinned = |env: &str| RunCards::pinned(&config(json!({"ENV": env})));
        assert_eq!(pinned("CUDA_VISIBLE_DEVICES=1"), Some(RunCards::Named(vec![1])));
        assert_eq!(
            pinned("A=1\nCUDA_VISIBLE_DEVICES=0\nCUDA_VISIBLE_DEVICES=\"1\""),
            Some(RunCards::Named(vec![1])),
            "the last row is the pin"
        );
        assert_eq!(
            pinned("TTS_DEVICE=cpu\nCUDA_VISIBLE_DEVICES="),
            Some(RunCards::Processor),
            "an empty pin shows the process no card"
        );
        assert_eq!(pinned("CUDA_VISIBLE_DEVICES=GPU-3f9a"), Some(RunCards::Unsaid), "negative: a word that is no card's number");
        assert_eq!(pinned("A=1"), None, "negative: no row pins nothing");
        assert_eq!(
            RunCards::one_card(&config(json!({})), false),
            RunCards::Named(vec![0]),
            "unpinned, a one-card start lands on card 0"
        );
        assert_eq!(RunCards::one_card(&config(json!({})), true), RunCards::Unsaid, "negative: one that picks its device itself");
    }

    /// Issue #411: a start over tensor parallel lands on the card its ENV pins, else card 0, while its field says one card; on the
    /// first cards of the machine where it says more; and nowhere its settings say where a pin of one card stands under several, or
    /// the count is no number. What it keeps of each card counts one card where the count says none.
    #[test]
    fn a_start_over_tensor_parallel_lands_on_the_cards_its_field_counts() {
        // A build on fields of an engine that keeps the role `tensor-parallel` in `TENSOR_PARALLEL`, as vLLM's package does.
        let keeps = |role: AliasRole| if role == AliasRole::TensorParallel { vec!["TENSOR_PARALLEL"] } else { Vec::new() };
        let read = |value: serde_json::Value| {
            let config = config(value);
            let parallel = ParallelCards::of(&RoleWords::of_fields(config.as_map(), keeps));
            (parallel, parallel.cards(&config), parallel.count())
        };
        assert_eq!(read(json!({})), (ParallelCards::One, RunCards::Named(vec![0]), 1));
        assert_eq!(read(json!({"TENSOR_PARALLEL": "1", "ENV": "CUDA_VISIBLE_DEVICES=1"})).1, RunCards::Named(vec![1]));
        assert_eq!(read(json!({"TENSOR_PARALLEL": "2"})), (ParallelCards::Many(2), RunCards::Named(vec![0, 1]), 2));
        assert_eq!(read(json!({"TENSOR_PARALLEL": 4})).2, 4, "a number in the field counts as its word");
        assert_eq!(
            read(json!({"TENSOR_PARALLEL": "2", "ENV": "CUDA_VISIBLE_DEVICES=1"})).1,
            RunCards::Unsaid,
            "negative: one pin, two cards"
        );
        assert_eq!(read(json!({"TENSOR_PARALLEL": "two"})), (ParallelCards::Unsaid, RunCards::Unsaid, 1), "negative: no number");
        assert_eq!(read(json!({"TENSOR_PARALLEL": "01"})).0, ParallelCards::Unsaid, "negative: one card written as no count");
        let none = config(json!({"TENSOR_PARALLEL": "2"}));
        let unkept = RoleWords::of_fields(none.as_map(), |_| Vec::new());
        assert_eq!(ParallelCards::of(&unkept), ParallelCards::One, "a row that carries no such field counts one card");
    }

    #[test]
    fn the_word_of_the_cards_reads_with_its_field() {
        let named = CardsBy::of(CardsField::WORD, Some("STRATA_DEVICES"));
        assert_eq!(named.and_then(CardsBy::named_in).map(CardsField::field), Some("STRATA_DEVICES"));
        assert_eq!(CardsBy::of(AliasRole::TensorParallel.id(), None), Some(CardsBy::Parallel));
        assert_eq!(CardsBy::Parallel.named_in(), None, "cards counted are named in no field");
        assert_eq!(CardsBy::of(CardsField::WORD, None), None, "negative: cards named in no field");
        assert_eq!(
            CardsBy::of(AliasRole::TensorParallel.id(), Some("TENSOR_PARALLEL")),
            None,
            "negative: cards counted and named"
        );
        assert_eq!(CardsBy::of("nvlink", Some("DEVICE")), None, "negative: a word this reader does not read");
    }

    #[test]
    fn a_placement_takes_the_cards_of_its_machine() {
        let machine = [0, 1];
        assert_eq!(RunCards::Named(vec![1]).on(&machine), Some(vec![1]));
        assert_eq!(RunCards::Every.on(&machine), Some(vec![0, 1]));
        assert_eq!(RunCards::Processor.on(&machine), Some(Vec::new()));
        assert_eq!(RunCards::Unsaid.on(&machine), None, "negative: unsaid is no list of cards");
    }
}
