//! The experts of a MoE in llama.cpp's launch: where they lie, and what a drop of them writes (#514).

use super::{BuildFields, RunCards, RunnerRow};
use crate::config::extra::ExtraFlags;
use crate::config::shell::ShellSplit;
use crate::domain::aliases::BuildRoles;
use rules::{AliasRole, AppError, Coerce, CudaCards};
use serde_json::{Value, json};

/// Where llama.cpp keeps the experts of a MoE, and what moves them apart from their assembly: the meaning «Experts in RAM» of its package
/// (`legacy field mapping`, #485) — the experts of the first N layers kept in the machine's memory (the role
/// `expert-layers-in-ram`, `--n-cpu-moe`), or all of them (the role `all-experts-in-ram`, `--cpu-moe`), which the contract's dictionary
/// writes with auto-fit off (`FIT=0`). The rule reads where they lie by the two roles (`BuildRoles`, #650 step 2). Otherwise
/// the experts lie with their layers: on the cards the start lays its layers on, or in the machine's memory where it keeps every layer
/// there (`N_GPU_LAYERS=0`). llama.cpp reads no expert from the disk: only the table of n-grams (`LazyTable`).
///
/// A drop says the parameter's own words (#514): into the memory «all», onto a card 0  — what the operator
/// would write in the parameter —, and the rule reads back what it wrote by the two roles (`keeping_all`), so the place a drop lays is the
/// place the rule then says.
pub(crate) struct ExpertLayers {
    /// The runner, for the words of a refusal.
    engine: &'static str,
    /// The fields of the start that carry the meaning, as the runner's row names them.
    fields: &'static [&'static str],
}

impl ExpertLayers {
    /// The flag that keeps every expert in the machine's memory, as the line says it.
    const FLAG: &'static str = "--cpu-moe";
    /// The cell's own words, said after the fields and leading them where both speak.
    const OWN_WORDS: &'static str = "EXTRA_ARGS";
    /// The field whose 0 keeps every layer in the machine's memory, and the experts with them.
    const LAYERS: &'static str = "N_GPU_LAYERS";

    /// The rule of runner `row`'s experts: the fields its package carries the meaning in, and the meaning's kind. Refused where its row
    /// carries the meaning in no field: then no drop moves the experts apart from their layers.
    fn of(row: &RunnerRow) -> Result<Self, AppError> {
        let fields = row.expert_fields().ok_or_else(|| Self::no_field(row.id, "where it keeps the experts, no drop changes"))?;
        Ok(Self { engine: row.id, fields })
    }

    /// The experts among the parts of `meta`'s model on a start of runner `row`: their bytes, and where they lie (`now`). None where the
    /// model has no experts.
    pub(crate) fn position(row: &RunnerRow, config: &BuildFields, meta: &Value) -> Option<Value> {
        // A mask can miss an entire family of names even on a model that declares experts.
        let bytes = rules::PartSizes::read(meta, AliasRole::ExpertLayersInRam).and_then(Value::as_u64);
        if bytes.or_else(|| meta.get("expertCount").and_then(Value::as_u64)).is_none_or(|n| n == 0) {
            return None;
        }
        let now = Self::of(row).ok().and_then(|rule| rule.now(&BuildRoles::of(row, config), config, meta));
        Some(json!(now))
    }

    /// Where the experts lie, as the start says it: in the machine's memory where it keeps every layer there, or where its roles keep
    /// all of them there — «all», or a count that covers every layer of the model. None where they lie with their layers on the cards,
    /// where some lie on the cards and some in the memory, and where the cell's own words say a flag of them: the rule reads no cell's
    /// own words, and the line says those last.
    fn now(&self, roles: &BuildRoles, config: &BuildFields, meta: &Value) -> Option<Value> {
        if self.own_flag(config).is_some() {
            return None;
        }
        let field =
            if CudaCards::of(config.as_map()).is_cpu() { Self::LAYERS.to_string() } else { self.keeping_all(roles, meta)? };
        Some(json!({"place": "ram", "by": "rule", "field": field}))
    }

    /// The name of the role whose value keeps every expert in the machine's memory (`BuildRoles::said_as`): «all», where the runner
    /// carries it and no count of layers stands beside it — a positive count with it has no one meaning —; or the count where it
    /// covers every layer of `meta`'s model. None where neither does.
    fn keeping_all(&self, roles: &BuildRoles, meta: &Value) -> Option<String> {
        let words = roles.words();
        let count = words.word(AliasRole::ExpertLayersInRam);
        if self.carries_all() && words.on(AliasRole::AllExpertsInRam) {
            return count.is_none_or(|count| count == "0").then(|| roles.said_as(AliasRole::AllExpertsInRam));
        }
        let layers = Coerce::float_or_zero(meta.get("blockCount"));
        let covers = words.number(AliasRole::ExpertLayersInRam).is_some_and(|count| layers > 0.0 && count >= layers);
        covers.then(|| roles.said_as(AliasRole::ExpertLayersInRam))
    }

    /// Whether the runner carries «all» beside the count: Prism's pinned release keeps a count of layers alone.
    fn carries_all(&self) -> bool {
        self.fields.contains(&"CPU_MOE")
    }

    /// The refusal of a write of the experts' roles on a build with no place for one: a build on values whose role no alias holds
    /// (#650 step 2, `BuildRoles::refusal`).
    fn placed(&self, row: &RunnerRow, config: &BuildFields) -> Result<(), AppError> {
        let roles = BuildRoles::of(row, config);
        let written = [Some(AliasRole::ExpertLayersInRam), self.carries_all().then_some(AliasRole::AllExpertsInRam)];
        written.into_iter().flatten().find_map(|role| roles.refusal(role)).map_or(Ok(()), Err)
    }

    /// What a drop into the machine's memory writes into the config of a start of `config` on runner `row`: the meaning's «all» — the
    /// switch on, the count empty and auto-fit off (#485). Refused where the cell's own words say a flag of the experts, and where the
    /// runner carries no «all»: Prism's pinned release keeps a count of layers alone.
    pub(crate) fn into_memory(row: &RunnerRow, config: &BuildFields) -> Result<BuildFields, AppError> {
        let rule = Self::of(row)?;
        rule.unled(config)?;
        rule.placed(row, config)?;
        if !rule.carries_all() {
            return Err(Self::no_field(rule.engine, "only a count of layers keeps its experts in the machine's memory"));
        }
        Ok(BuildFields::from_iter([("N_CPU_MOE".into(), json!("")), ("CPU_MOE".into(), json!("1")), ("FIT".into(), json!("0"))]))
    }

    /// What a drop onto card `card` writes into the config of a start of `config` on runner `row`, which lays its layers on `lands`
    /// (`Runner::cards`): the meaning's 0 — the experts go with their layers. Refused where they would not go onto that card: the cell's
    /// own words lead the fields; the start keeps every layer in the machine's memory, lays its layers on other cards, or on cards its
    /// settings do not say; or nothing keeps the experts apart from their layers, and they lie with them already.
    pub(crate) fn onto_card(row: &RunnerRow, config: &BuildFields, card: u32, lands: &RunCards) -> Result<BuildFields, AppError> {
        let rule = Self::of(row)?;
        rule.unled(config)?;
        rule.placed(row, config)?;
        let away = match lands {
            RunCards::Processor => Some(format!(
                "this start keeps every layer in the machine's memory ({} 0): move the assembly onto a card",
                Self::LAYERS
            )),
            RunCards::Named(cards) if !cards.contains(&card) => {
                let named: Vec<String> = cards.iter().map(u32::to_string).collect();
                Some(format!("this start lays its layers on GPU {}: move the assembly onto GPU {card}", named.join(", ")))
            }
            RunCards::Unsaid => Some(format!(
                "which cards this start lays its layers on its DEVICE does not say: move the assembly onto GPU {card}"
            )),
            RunCards::Named(_) | RunCards::Every => None,
        };
        let back = rule.fields.iter().map(|field| (field.to_string(), json!("0"))).collect();
        let there = Self::keeps_nothing(config, &back)
            .then(|| "they lie with them already: no field of this start keeps them in the machine's memory".to_string());
        match away.or(there) {
            Some(why) => Err(Self::with_layers(&why)),
            None => Ok(back),
        }
    }

    /// The refusal of the disk for the experts, whatever the start: llama.cpp reads only the table of n-grams from it.
    pub(crate) fn off_disk() -> AppError {
        let words = "llama.cpp reads only the table of n-grams from the disk (--lazy-mode): it keeps the experts on a card or in the machine's memory, and no field of the start lays them on the disk";
        AppError::with_status(words, 409).said("partMoveOffDisk", std::iter::empty::<(&str, &str)>())
    }

    /// Whether nothing keeps the experts in the machine's memory apart from their layers: each field a drop onto a card writes says its
    /// word already, or says nothing — the server's own 0.
    fn keeps_nothing(config: &BuildFields, back: &BuildFields) -> bool {
        back.iter().all(|(field, word)| {
            let said = config.word_named(field);
            said.is_empty() || Some(said.as_str()) == word.as_str()
        })
    }

    /// The flag of the experts the cell's own words say, as they spell it; none where they say none. A flag the builder says from a field
    /// of the meaning (`ExtraFlags::flag_to_field`: `--cpu-moe`, `-cmoe`, `--n-cpu-moe`), alone or with its value after `=`.
    fn own_flag(&self, config: &BuildFields) -> Option<&'static str> {
        let flags = ExtraFlags::flag_to_field();
        ShellSplit::words(&config.word_named(Self::OWN_WORDS)).iter().find_map(|word| {
            let flag = word.split_once('=').map_or(word.as_str(), |(flag, _)| flag);
            flags.get_key_value(flag).filter(|(_, field)| self.fields.contains(field)).map(|(flag, _)| *flag)
        })
    }

    /// The refusal where the cell's own words say a flag of the experts: they lead the fields on the start line, and the words a drop
    /// writes would change nothing there.
    fn unled(&self, config: &BuildFields) -> Result<(), AppError> {
        let Some(flag) = self.own_flag(config) else {
            return Ok(());
        };
        let words = format!(
            "the assembly's own words say {flag} in {}, and they lead {} on its start line: change them in its settings",
            Self::OWN_WORDS,
            self.fields.join(" and ")
        );
        Err(AppError::with_status(words, 409).said("partMoveOwnWords", [("field", Self::OWN_WORDS), ("flag", flag)]))
    }

    /// The refusal of a card where the experts would not go onto it with their layers, and `why`.
    fn with_layers(why: &str) -> AppError {
        let words = format!("llama.cpp lays the experts on a card only with their layers, and {why}");
        AppError::with_status(words, 409).said("partMoveWithLayers", std::iter::empty::<(&str, &str)>())
    }

    /// The refusal where runner `engine` carries no field for `--cpu-moe`, and `why`.
    fn no_field(engine: &'static str, why: &str) -> AppError {
        let words = format!("{engine} has no field for {}: {why}", Self::FLAG);
        AppError::with_status(words, 409).said("partMoveNoField", [("engine", engine), ("flag", Self::FLAG)])
    }
}
