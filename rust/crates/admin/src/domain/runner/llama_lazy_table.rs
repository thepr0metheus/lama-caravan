//! The n-gram table in llama.cpp's launch and memory accounting.

use super::{BuildFields, RunnerRow, llama::LlamaRam};
use crate::config::shell::ShellSplit;
use crate::domain::aliases::{BuildRoles, RoleRefusal};
use rules::{AliasRole, AppError, Coerce};
use serde_json::{Value, json};

/// What llama.cpp reads of a model from the disk, row by row, and keeps out of the machine's memory (`--lazy-mode`, #502): the table
/// of n-grams, `per_layer_token_embd`, of the architectures whose loader marks it to be read so (`TENSOR_READ_LAZY` in
/// `src/models/*.cpp` of llama.cpp v1.1.1, read on the GPU machine for the analysis of #501). Its server reads it so by default (`auto`) when
/// the tensor is over 4 GiB, and only from a map: a start that loads the model with no map (`--load-mode none`, `dio`, a model read
/// over the network) or locks it in memory (`mlock`) holds the table like any tensor. The GPU machine's Qwen4 cell mapped its 10.7 GiB table
/// and held none of it in memory (2026-12-06, `/proc/<pid>/smaps`).
///
/// The word is the start line's (#503): the build's value of the role `lazy-mode`, which the builder says `--lazy-mode` from, and a word
/// of the cell's own arguments after it, which leads; none is the server's `auto`.
///
/// The same word is what a drop of the table writes (#504), by the role (`BuildRoles::write`, #650): onto the disk its file lies on, `on`;
/// into the machine's memory, `off`. Never onto a card: the table is an input tensor, which llama.cpp keeps on the host, and no field of
/// the start lays it on a card.
pub struct LazyTable;

impl LazyTable {
    /// The architectures whose loader reads the table lazily.
    const ARCHITECTURES: [&'static str; 4] = ["qwen4exp", "deepseek41", "gemma4", "hy-v4-flash"];
    /// The size over which `auto` reads a tensor lazily.
    const AUTO_OVER_BYTES: f64 = 4.0 * 1024.0 * 1024.0 * 1024.0;
    /// The loading modes that map the model and let its pages go: the server's own `auto` (a map where the card allows one), and `mmap`.
    const MAPPED: [&'static str; 3] = ["", "auto", "mmap"];
    /// The flag, as the line says it, and in both of its spellings.
    const FLAG: &'static str = "--lazy-mode";
    pub(super) const FLAGS: [&'static str; 2] = [Self::FLAG, "-lzm"];
    /// The word that reads the table from the disk, and the one that keeps it in memory: two of the role's own (`contract/alias_roles.json`).
    const ON: &'static str = "on";
    const OFF: &'static str = "off";
    /// The cell's own words, said after the role's value and leading it where both speak.
    const OWN_WORDS: &'static str = "EXTRA_ARGS";

    /// Known loader flags must agree with a selected place, including in a command
    /// read from an older dictionary. Unrelated options have no implied semantics.
    pub(crate) fn check_command(engine: &str, place: &str, words: &[String]) -> Result<(), AppError> {
        let expected = match place {
            "ram" => Self::OFF,
            "ssd" => Self::ON,
            _ => return Ok(()),
        };
        for (at, word) in words.iter().enumerate() {
            let (flag, joined) = word.split_once('=').map_or((word.as_str(), None), |(f, v)| (f, Some(v)));
            if Self::FLAGS.contains(&flag) {
                let actual = joined.or_else(|| words.get(at + 1).map(String::as_str));
                if actual != Some(expected) {
                    return Err(AppError::with_status(format!("{engine}: places.{place} requires {flag} {expected}"), 409)
                        .said("trainLazyFlag", [("id", engine), ("place", place), ("flag", flag), ("expected", expected)]));
                }
            }
        }
        Ok(())
    }

    /// The MiB of `meta`'s model a start of `config` on runner `row` leaves on the disk; 0 where it leaves nothing there: no table, an
    /// architecture that does not read it lazily, a start that does not map the model or that turns lazy reading off. `config` carries
    /// the loading mode the start will carry (`CellRamPlan::promise`).
    pub fn mib(row: &RunnerRow, config: &BuildFields, meta: &Value) -> f64 {
        let roles = BuildRoles::of(row, config);
        let table = Coerce::float_or_zero(rules::PartSizes::read(meta, AliasRole::LazyMode));
        if table <= 0.0 || !Self::architecture_reads_lazily(meta) || !Self::maps(&roles) {
            return 0.0;
        }
        let lazy = match Self::asked(&roles, config).0.as_deref() {
            Some(Self::ON) => true,
            Some(Self::OFF) => false,
            _ => table > Self::AUTO_OVER_BYTES,
        };
        if lazy { table / LlamaRam::MIB } else { 0.0 }
    }

    fn architecture_reads_lazily(meta: &Value) -> bool {
        Self::ARCHITECTURES.contains(&Coerce::text(meta.get("architecture")).as_str())
    }

    /// Whether the start maps the model, by the loading mode the build carries (`CellRamPlan::weighed_config`).
    fn maps(roles: &BuildRoles) -> bool {
        Self::MAPPED.contains(&Self::load_mode(roles).to_lowercase().as_str())
    }

    /// The loading mode the build says; the empty word where it says none, the server's own `auto`.
    fn load_mode(roles: &BuildRoles) -> String {
        // absent-ok: a loading mode nobody gives is the server's own, which the empty word names here as on the line.
        roles.word(AliasRole::LoadMode).unwrap_or_default()
    }

    /// How the RAM rule places a known table: by the start's own word (`by: rule`). The scout says what a cell maps of each file and
    /// how much of it is in memory (`mappedFiles`, #516), never of a tensor inside a file, and this rule does not read it.
    pub(crate) fn position(row: &RunnerRow, config: &BuildFields, meta: &Value) -> Option<Value> {
        rules::PartSizes::read(meta, AliasRole::LazyMode)?.as_i64().filter(|bytes| *bytes > 0)?;
        let roles = BuildRoles::of(row, config);
        let now = Self::governs(&roles, row, meta).ok().map(|_| {
            let place = if Self::mib(row, config, meta) > 0.0 { "disk" } else { "ram" };
            json!({"place": place, "by": "rule", "field": Self::asked(&roles, config).1})
        });
        Some(json!(now))
    }

    /// Whether the role `lazy-mode` decides where `meta`'s table lies on a start of a build of runner `row`: its engine hears the role
    /// (its package's `legacy field mapping`, or an alias that holds it with a command on the build's engine ID) and the architecture's
    /// loader reads the table lazily. Otherwise no word of the start moves the table, and a drop of it is refused in words, under the key
    /// a page says them by.
    fn governs(roles: &BuildRoles, row: &RunnerRow, meta: &Value) -> Result<(), AppError> {
        if !roles.carried(AliasRole::LazyMode) {
            if roles.on_values() {
                return Err(RoleRefusal::NoHolder(AliasRole::LazyMode).error());
            }
            let words = format!("{} has no field for --lazy-mode: where it keeps the table of n-grams, no drop changes", row.id);
            return Err(AppError::with_status(words, 409).said("partMoveNoField", [("engine", row.id), ("flag", Self::FLAG)]));
        }
        if !Self::architecture_reads_lazily(meta) {
            let architecture = Coerce::text(meta.get("architecture"));
            let words = format!(
                "the loader of {architecture} reads no table of n-grams from the disk: llama.cpp keeps it in memory whatever --lazy-mode says"
            );
            return Err(AppError::with_status(words, 409).said("partMoveNotLazy", [("architecture", architecture)]));
        }
        Ok(())
    }

    /// What a drop of the table writes into the config of a start of `config` on runner `row` (#504): onto the disk its file lies on
    /// (`onto_disk`), the field's `on`; into the machine's memory, its `off` — the same word the rule above reads, so the place a drop
    /// lays is the place the rule then says. The refusal otherwise: no field moves the table (`governs`), the cell's own words say the flag
    /// and lead the field (the field's word would change nothing on the line), or the disk is asked of a start that maps no model.
    pub(crate) fn fields(row: &RunnerRow, config: &BuildFields, meta: &Value, onto_disk: bool) -> Result<BuildFields, AppError> {
        Self::check(row, config, meta, onto_disk)?;
        BuildRoles::of(row, config).write(AliasRole::LazyMode, Some(if onto_disk { Self::ON } else { Self::OFF }))
    }

    /// Validate the engine constraints without inventing a legacy field for a command by ID.
    pub(crate) fn check(row: &RunnerRow, config: &BuildFields, meta: &Value, onto_disk: bool) -> Result<(), AppError> {
        let roles = BuildRoles::of(row, config);
        Self::governs(&roles, row, meta)?;
        if Self::asked(&roles, config).1.as_deref() == Some(Self::OWN_WORDS) {
            let words = format!(
                "the assembly's own words say --lazy-mode in {}, and they lead {} on its start line: change them in its settings",
                Self::OWN_WORDS,
                roles.said_as(AliasRole::LazyMode)
            );
            let params = [("field", Self::OWN_WORDS), ("flag", Self::FLAG)];
            return Err(AppError::with_status(words, 409).said("partMoveOwnWords", params));
        }
        if onto_disk && !Self::maps(&roles) {
            let mode = Self::load_mode(&roles);
            let words = format!(
                "llama.cpp reads the table of n-grams from the disk only out of a mapped model, and this start loads it with --load-mode {mode}: {} empty, auto or mmap maps it, and a model read over the network is never mapped",
                roles.said_as(AliasRole::LoadMode)
            );
            return Err(AppError::with_status(words, 409).said("partMoveNeedsMap", [("mode", mode)]));
        }
        Ok(())
    }

    /// The refusal of a card for the table, whatever the card: llama.cpp keeps it on the host, in memory or read from the disk.
    pub(crate) fn off_cards() -> AppError {
        let words = "llama.cpp keeps the table of n-grams off the cards — in the machine's memory, or read from the disk (--lazy-mode): no field of the start lays it on a card";
        AppError::with_status(words, 409).said("partMoveOffCards", [("flag", Self::FLAG)])
    }

    /// The word the start line gives `--lazy-mode`, as the server reads it: the build's value of the role, which the builder says
    /// first, and after it the cell's own arguments, the last of their words where they give it twice — the server keeps the last word
    /// of a flag said twice. No word where neither gives one; the role names the control for the runtime rule.
    pub(super) fn asked(roles: &BuildRoles, config: &BuildFields) -> (Option<String>, Option<String>) {
        let mut said = roles.word(AliasRole::LazyMode).map(|word| word.to_lowercase());
        let mut source = Some(roles.said_as(AliasRole::LazyMode));
        let words = ShellSplit::words(&config.word_named(Self::OWN_WORDS));
        for (at, word) in words.iter().enumerate() {
            if let Some((_, value)) = word.split_once('=').filter(|(flag, _)| Self::FLAGS.contains(flag)) {
                said = Some(value.to_lowercase());
                source = Some(Self::OWN_WORDS.to_string());
            } else if Self::FLAGS.contains(&word.as_str()) {
                said = words.get(at + 1).map(|value| value.to_lowercase());
                source = Some(Self::OWN_WORDS.to_string());
            }
        }
        (said, source)
    }
}
