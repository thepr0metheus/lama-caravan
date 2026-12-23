//! The projector of a vision model in llama.cpp's launch: where it lies, and what a drop of it writes (#517).

use super::{BuildFields, RunCards, Runner, RunnerRow};
use crate::config::args::{OwnSwitches, ProjectorSwitch};
use crate::config::builder::FileSizes;
use crate::config::extra::ExtraFlags;
use crate::config::shell::ShellSplit;
use rules::AppError;
use serde_json::{Value, json};

/// Where llama.cpp keeps the projector of a vision model (`MMPROJ_FILE`, `--mmproj`), and what moves it apart from its assembly: the
/// switch `OFFLOAD_MMPROJ`, on a card of the start or in the machine's memory. What a silent field is, and what the line says of either, is
/// the one rule the builder writes by (`ProjectorSwitch`): the memory for llama.cpp's own server and PrismML's, a card for a fork added by
/// link (#758). The server reads the projector whole when it starts and nothing of it from the disk while it answers: no field lays it on
/// the disk.
///
/// Which card an offloaded projector lies on, llama.cpp decides: `--mmproj-device` follows `--device`, and the caravan has no field for
/// it. Where the start's cards are one card, it is that card; where they are several, it is one of them nobody says — not said, never
/// guessed into the first. A start on the processor (`N_GPU_LAYERS=0`) sees no card, and keeps the projector in the machine's memory
/// whatever the switch says.
///
/// Only for an engine that starts llama.cpp's line (`cell.llama_config`) and whose package names the projector among the files it reads:
/// Strata · DeepSeek reads a projector into the pack it makes, where its pack's rule lays it, by no switch of llama.cpp's.
pub(crate) struct Projector;

impl Projector {
    /// The projector among the parts of a plan (`part`), and the kind the drop of a part reads this rule by (`PartPlaces`, #517).
    pub(crate) const KIND: &'static str = "mmproj";
    /// The field that names the projector's file.
    const FILE: &'static str = "MMPROJ_FILE";
    /// The switch that lays it on a card or keeps it in the machine's memory, and its two words.
    const FIELD: &'static str = "OFFLOAD_MMPROJ";
    const ON: &'static str = "1";
    const OFF: &'static str = "0";
    /// The field whose 0 keeps every layer in the machine's memory, and the projector with them.
    const LAYERS: &'static str = "N_GPU_LAYERS";
    /// The cell's own words, said after the fields and leading them where both speak.
    const OWN_WORDS: &'static str = "EXTRA_ARGS";
    /// The flag that names the card of the projector, as the line would say it, and in both of its spellings: no field of the caravan
    /// says it.
    const DEVICE_FLAG: &'static str = "--mmproj-device";
    const DEVICE_FLAGS: [&'static str; 2] = [Self::DEVICE_FLAG, "-mmdev"];

    /// The projector among the parts of a start of `config` on `runner`, on a machine of the cards `machine`: its file's bytes — null where
    /// the controller finds no such file to weigh —, and where it lies (`now`). None where the start names no projector, or its engine does
    /// not start llama.cpp's line with it.
    pub(crate) fn part(runner: &dyn Runner, config: &BuildFields, sizes: &FileSizes, machine: &[u32]) -> Option<Value> {
        let row = runner.row();
        let named = row.llama_config && row.model_files.contains(&Self::FILE) && !config.word_named(Self::FILE).is_empty();
        named.then(|| {
            let now = Self::now(config, &runner.own_switches(), &runner.cards(config), machine);
            json!({"kind": Self::KIND, "fileField": Self::FILE, "bytes": sizes.get(Self::FILE), "now": now})
        })
    }

    /// Where the projector lies, as the fields of the start say it on an engine that adds the switches of `own` by itself: in the machine's
    /// memory where the start keeps every layer there, or where its switch keeps it there (`ProjectorSwitch`); on a card where the switch
    /// lays it on one and the start's cards on `machine` (`lands`) are that one
    /// card. None where they are several or not said — llama.cpp picks one —, and where the cell's own words say a flag of it: the rule
    /// reads no cell's own words, and the line says those last.
    fn now(config: &BuildFields, own: &OwnSwitches, lands: &RunCards, machine: &[u32]) -> Option<Value> {
        if Self::own_flag(config).is_some() {
            return None;
        }
        if *lands == RunCards::Processor {
            return Some(json!({"place": "ram", "by": "rule", "field": Self::LAYERS}));
        }
        if !ProjectorSwitch::of(config, own).on_card() {
            return Some(json!({"place": "ram", "by": "rule", "field": Self::FIELD}));
        }
        match lands.on(machine)?.as_slice() {
            [card] => Some(json!({"place": "card", "card": card, "by": "rule", "field": Self::FIELD})),
            _ => None,
        }
    }

    /// What a drop into the machine's memory writes into the config of a start of `config`: the switch off. Refused where the cell's own
    /// words say a flag of the projector.
    pub(crate) fn into_memory(config: &BuildFields) -> Result<BuildFields, AppError> {
        Self::unled(config)?;
        Ok(Self::switch(Self::OFF))
    }

    /// What a drop onto card `card` writes into the config of a start of `config` on runner `row`, which lays its layers on `lands`
    /// (`Runner::cards`) of the machine's cards `machine`: the switch on. Refused where the projector would not go onto that card: the cell's
    /// own words say a flag of it; the start keeps every layer in the machine's memory, lays its layers on other cards, or on cards its
    /// settings do not say; or on several cards, one of which llama.cpp picks for the projector, and no field names which.
    pub(crate) fn onto_card(
        row: &RunnerRow,
        config: &BuildFields,
        card: u32,
        lands: &RunCards,
        machine: &[u32],
    ) -> Result<BuildFields, AppError> {
        Self::unled(config)?;
        let cards = match (lands, lands.on(machine)) {
            (RunCards::Processor, _) => Err(format!(
                "this start keeps every layer in the machine's memory ({} 0): move the assembly onto a card",
                Self::LAYERS
            )),
            (_, None) => Err(format!(
                "which cards this start lays its layers on its DEVICE does not say: move the assembly onto GPU {card}"
            )),
            (_, Some(cards)) if !cards.contains(&card) => {
                Err(format!("this start lays its layers on GPU {}: move the assembly onto GPU {card}", Self::listed(&cards)))
            }
            (_, Some(cards)) => Ok(cards),
        }
        .map_err(|why| Self::with_layers(&why))?;
        match cards.as_slice() {
            [_] => Ok(Self::switch(Self::ON)),
            _ => Err(Self::no_field(row.id, &cards)),
        }
    }

    /// The refusal of the disk for the projector, whatever the start: llama.cpp reads it whole when it starts.
    pub(crate) fn off_disk() -> AppError {
        let words = "llama.cpp reads the projector whole when it starts and nothing of it from the disk while it answers: it keeps it on a card or in the machine's memory, and no field of the start lays it on the disk";
        AppError::with_status(words, 409).said("partMoveOffDisk", std::iter::empty::<(&str, &str)>())
    }

    /// The fields a drop writes: the switch, at `word`.
    fn switch(word: &str) -> BuildFields {
        let mut fields = BuildFields::new();
        fields.put_named(Self::FIELD.to_string(), json!(word));
        fields
    }

    /// The flag of the projector the cell's own words say, as they spell it; none where they say none. The switch the builder says from
    /// `OFFLOAD_MMPROJ` (`ExtraFlags::flag_to_field`: `--mmproj-offload`, `--no-mmproj-offload`), or the device it is laid on, alone or
    /// with its value after `=`.
    fn own_flag(config: &BuildFields) -> Option<&'static str> {
        let flags = ExtraFlags::flag_to_field();
        ShellSplit::words(&config.word_named(Self::OWN_WORDS)).iter().find_map(|word| {
            let flag = word.split_once('=').map_or(word.as_str(), |(flag, _)| flag);
            let switch = flags.get_key_value(flag).filter(|(_, field)| **field == Self::FIELD).map(|(flag, _)| *flag);
            switch.or_else(|| Self::DEVICE_FLAGS.into_iter().find(|device| *device == flag))
        })
    }

    /// The refusal where the cell's own words say a flag of the projector: they say where it lies after the switch on the start line, and
    /// the word a drop writes would change nothing there.
    pub(crate) fn unled(config: &BuildFields) -> Result<(), AppError> {
        let Some(flag) = Self::own_flag(config) else {
            return Ok(());
        };
        let words = format!(
            "the assembly's own words say {flag} in {}, and they say where the projector lies after {} on its start line: change them in its settings",
            Self::OWN_WORDS,
            Self::FIELD
        );
        Err(AppError::with_status(words, 409).said("partMoveOwnWords", [("field", Self::OWN_WORDS), ("flag", flag)]))
    }

    /// The refusal of a card where the projector would not go onto it with the layers, and `why`.
    fn with_layers(why: &str) -> AppError {
        let words = format!("llama.cpp lays the projector on a card only with the layers, and {why}");
        AppError::with_status(words, 409).said("partMoveWithLayers", std::iter::empty::<(&str, &str)>())
    }

    /// The refusal of a card of a start on several, `cards`: runner `engine` has no field for `--mmproj-device`, and llama.cpp picks one of
    /// them for the projector.
    fn no_field(engine: &'static str, cards: &[u32]) -> AppError {
        let words = format!(
            "{engine} has no field for {}: llama.cpp lays the projector on one of GPU {} by its own choice, and no drop names the card",
            Self::DEVICE_FLAG,
            Self::listed(cards)
        );
        AppError::with_status(words, 409).said("partMoveNoField", [("engine", engine), ("flag", Self::DEVICE_FLAG)])
    }

    /// Cards by their numbers, as a refusal says them.
    fn listed(cards: &[u32]) -> String {
        cards.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
    }
}
