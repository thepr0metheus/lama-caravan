//! Strata for DeepSeek-V4.1-Flash (40 layers of 384 experts, 6 per token, a 111 GB n-gram table beside them): ISTA-DASLab's IST-DAS sets of 1.75, 2.00 and 2.25 bits, run by Strata's own
//! engine for this model, `strata-dsv41`, on the chosen cards or, by default, on every supported card: the cards its package names in
//! its field of the placement (`devices.cards_field`, #410).
//!
//! A set is several files the library keeps apart, and Strata's pack is made from all of them: the set's own parts, the n-gram table every set shares (the Engram), the 5.8 MB first part of
//! Unsloth's set that carries the Engram's hash parameters, Unsloth's DSpark drafter, and the picture reader. The operator picks the set; the others are the files Strata pins by name
//! (setup.py `DSV41_*`), found in the library when the cell is saved and written into its settings, where they can be read and changed. A start that lacks one is refused with the file named
//! and where /hf has it, before a byte is copied.

use super::{BuildFields, CardsBy, FileSizes, Runner, RunnerDefaults, RunnerRow, StrataRunner};
use crate::domain::aliases::{BuildRoles, OwnPlace, ServiceText, ZeroWindow};
use crate::domain::build_fields::Field;
use crate::models::walk::Walker;
use regex::{Regex, RegexBuilder};
use rules::{AliasRole, AppError, ShellWord};
use serde_json::{Value, json};
use std::path::Path;

/// A file a set reads beside its own parts: the field it is named in, the name Strata pins, the repository /hf takes it from, and whether a start goes without it.
struct Companion {
    field: &'static str,
    name: &'static str,
    repo: &'static str,
    optional: bool,
}

/// The runner, on the Strata and the DeepSeek engine its package installs (`engines/strata-ds/engine.toml`, #229): its row is the
/// package's, `own_companions` among it — held equal to `COMPANIONS` by a test —, and the cards a start lands on and what it takes of
/// them (#410). What stays the program's is what Strata pins of a set: the files beside it, their names and where /hf has them, the
/// parts a start brings, and the memory its table promises.
pub struct StrataDeepSeekRunner {
    row: RunnerRow,
    set: Regex,
}

mod migration;

impl StrataDeepSeekRunner {
    const ENGRAM: &str = "STRATA_ENGRAM_FILE";
    const META: &str = "STRATA_META_FILE";

    /// What a set reads beside its own parts, as Strata 0.2.9 pins them. The picture reader is ISTA-DASLab's own; without it the cell reads text only.
    const COMPANIONS: [Companion; 4] = [
        Companion {
            field: Self::ENGRAM,
            name: "DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf",
            repo: "ISTA-DASLab/DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF",
            optional: false,
        },
        Companion {
            field: Self::META,
            name: "DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf",
            repo: "unsloth/DeepSeek-V4.1-Flash-1017-GGUF",
            optional: false,
        },
        Companion {
            field: "SPEC_DRAFT_MODEL_FILE",
            name: "dspark-DeepSeek-V4.1-Flash-1017-Q8_0.gguf",
            repo: "unsloth/DeepSeek-V4.1-Flash-1017-GGUF",
            optional: false,
        },
        Companion {
            field: "MMPROJ_FILE",
            name: "mmproj-DeepSeek-V4.1-Flash-1017-BF16.gguf",
            repo: "ISTA-DASLab/DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF",
            optional: true,
        },
    ];
    /// The RAM Strata's table says each set needs (setup.py MULTI_FILE_FAMILIES, `ram_gb`): the engine keeps the experts used most in RAM and reads the rest from the disk, sizing its store itself.
    const RAM_GB: [(&'static str, i64); 3] = [("IQ1_M", 34), ("IQ2_XXS", 40), ("IQ2_XS", 44)];
    /// The parts of a set the library holds under the set's name in ISTA-DASLab's six-part layout of 2026-10-27: the sixth is the Engram.
    const SIX_PART_SETS_BRING: u32 = 5;

    /// The runner, with its package's row. Its pattern is this program's own text.
    pub fn new(row: RunnerRow) -> Result<Self, regex::Error> {
        Ok(Self {
            row,
            set: RegexBuilder::new(r"^DeepSeek-V4\.1-Flash-1017-GSQ-RCO-(IQ1_M|IQ2_XXS|IQ2_XS)-00001-of-0000([46])\.gguf$")
                .case_insensitive(true)
                .build()?,
        })
    }

    fn file_name(path: &str) -> &str {
        path.rsplit('/').next().unwrap_or(path)
    }

    /// `(quant, parts the set is split in)` when `path` names the first part of an IST-DAS set; `None` for any other file.
    fn set_of(&self, path: &str) -> Option<(String, u32)> {
        let found = self.set.captures(Self::file_name(path))?;
        let quant = found.get(1)?.as_str().to_uppercase();
        let parts = found.get(2)?.as_str().parse().ok()?;
        Some((quant, parts))
    }

    fn path(rel: &str) -> String {
        if rel.starts_with('/') || rel.starts_with('$') {
            return ShellWord::quote(rel);
        }
        format!("{}{}", super::MODELS_ROOT, ShellWord::quote(rel))
    }

    /// The cards its package's field names (`CardsField`); none where it names none, and the engine takes every card it sees.
    fn devices(&self, config: &BuildFields) -> Result<Option<Vec<u32>>, AppError> {
        self.row.cards_by.and_then(CardsBy::named_in).map_or(Ok(None), |cards| cards.named(config))
    }

    /// The file named `name` in the library under `root`, by its path there: the one nearest to `near` (most folders in common), the first in path order among equals; `None` when the library
    /// holds none. A file still downloading ends in `.part` and is not this name.
    fn find(root: &Path, name: &str, near: &str) -> Option<String> {
        let found: Vec<String> = Walker::ending_in(root, name)
            .iter()
            .filter(|path| path.file_name().is_some_and(|said| said == name) && path.is_file())
            .filter_map(|path| Walker::relative(path, root))
            .collect();
        let shared = |rel: &str| rel.split('/').zip(near.split('/')).take_while(|(one, other)| one == other).count();
        // max_by_key keeps the last of equals: walked in reverse, the first in path order wins.
        found.iter().rev().max_by_key(|rel| shared(rel)).cloned()
    }

    /// The words a line of the set begins with, on its fields and on its values alike: Strata's launcher with its port and the set's
    /// first part, `--family deepseek41`, the cards its package's field names, and each file the set reads beside it that the build
    /// names.
    fn head_words(&self, config: &BuildFields) -> Result<Vec<String>, AppError> {
        let model = config.word(Field::MODEL_FILE);
        if model.is_empty() {
            return Err(AppError::new("MODEL_FILE is required for a Strata DeepSeek cell"));
        }
        let mut parts = vec![StrataRunner::launcher(&Self::path(&model)), "--family deepseek41".to_string()];
        if let Some(boards) = self.devices(config)? {
            parts.extend(["--cards".to_string(), boards.iter().map(u32::to_string).collect::<Vec<_>>().join(",")]);
        }
        let flags = [
            ("STRATA_ENGRAM_FILE", "--engram"),
            ("STRATA_META_FILE", "--meta"),
            ("SPEC_DRAFT_MODEL_FILE", "--dspark"),
            ("MMPROJ_FILE", "--mmproj"),
        ];
        for (field, flag) in flags {
            let file = config.word_named(field);
            if !file.is_empty() {
                parts.extend([flag.to_string(), Self::path(&file)]);
            }
        }
        Ok(parts)
    }
}

impl Runner for StrataDeepSeekRunner {
    fn split_modes(&self, version: Option<&str>) -> &'static [&'static str] {
        if matches!(version, Some("v0.2.13.1")) { &["auto"] } else { &[] }
    }

    /// Both files Strata reads beside a set lie on the disk by its rule, and no field of the start moves either (#515): the Engram, which
    /// it reads there while it answers; the meta file, whose header alone — the Engram's hash parameters — its pack's maker reads there
    /// (`strata_launch.py` `ds_pack`), while the engine itself is handed the pack and never the file.
    fn companion_parts(&self, config: &BuildFields, sizes: &FileSizes) -> Vec<Value> {
        let on_disk = json!({"place": "disk", "by": "rule", "field": null});
        [(Self::ENGRAM, "engram"), (Self::META, "meta")]
            .into_iter()
            .filter(|(field, _)| !config.word_named(field).is_empty())
            .map(|(field, kind)| json!({"kind": kind, "fileField": field, "bytes": sizes.get(field), "now": on_disk}))
            .collect()
    }

    /// Its builder splits `EXTRA_ARGS` into the line (`command_with`).
    fn takes_extra_args(&self) -> bool {
        true
    }

    /// Its sets start from the commands of their aliases (#651 step 4), by Strata's launcher.
    fn starts_from_commands(&self) -> bool {
        true
    }

    /// Required limits and switches for a version trial, independent of owner aliases.
    fn trial_roles(&self) -> &'static [rules::AliasRole] {
        &[AliasRole::Context]
    }

    /// The service part of the line of a set on values: the words its line begins with (`head_words`), the name the server answers by,
    /// and `--` in front of the own words. A conversation cache Strata does not take is refused, as the line of fields refuses it.
    fn command_service(&self, config: &BuildFields) -> Result<ServiceText, AppError> {
        let mut head = self.head_words(config)?;
        StrataRunner::conversation_cache(&self.row, config)?;
        head.extend(StrataRunner::name_words(config));
        Ok(ServiceText { head: head.join(" "), tail: String::new(), own: OwnPlace::Last(Some(StrataRunner::OWN_MARK)) })
    }

    /// No word for a window of `0`, or none: the launcher takes its own where the line names none and refuses `0`, and the line of
    /// fields said none.
    fn zero_window(&self, _config: &BuildFields, _model_window: Option<i64>) -> ZeroWindow {
        ZeroWindow::Unsaid
    }

    /// Without --context the installed Strata chooses the window, independently of the GGUF header.
    fn asked_window(&self, config: &BuildFields, _trained: Option<i64>) -> Option<i64> {
        StrataRunner::command_window(self, config)
    }

    /// The window and the conversation cache as numbers where they say one, as the line of fields writes them.
    fn fields_as_read(&self, config: &BuildFields) -> BuildFields {
        let mut read = config.clone();
        let config = &BuildRoles::before(&self.row, config);
        if let Ok(Some(window)) = BuildRoles::of(&self.row, config).window(None) {
            StrataRunner::put_read(&self.row, &mut read, AliasRole::Context, Some(window.to_string()));
        }
        if let Ok(Some(mib)) = StrataRunner::conversation_cache(&self.row, config) {
            StrataRunner::put_read(&self.row, &mut read, AliasRole::CacheRam, Some(mib.to_string()));
        }
        read
    }

    fn row(&self) -> &RunnerRow {
        &self.row
    }

    fn artifact_label(&self, config: &BuildFields, _quant_words: &[&str]) -> String {
        let model = config.word(Field::MODEL_FILE);
        self.set_of(&model).map_or_else(|| "DeepSeek-V4.1-Flash".to_string(), |(quant, _)| format!("DeepSeek-V4.1-Flash {quant}"))
    }

    fn command(&self, config: &BuildFields) -> Result<String, AppError> {
        self.command_with(config, None)
    }

    /// Fills in what the set reads beside its own parts, from the library, where the cell names none: a file the operator named stays his. The library is the cell's models
    /// folder where this controller has it, else the controller's own.
    fn complete(&self, config: &mut BuildFields, defaults: &RunnerDefaults) {
        let said = config.word(Field::LLAMA_MODELS_DIR);
        let root = if !said.is_empty() && Path::new(&said).is_dir() { said } else { defaults.models_dir.clone() };
        let model = config.word(Field::MODEL_FILE);
        for companion in &Self::COMPANIONS {
            if config.word_named(companion.field).is_empty()
                && let Some(rel) = Self::find(Path::new(&root), companion.name, &model)
            {
                config.put_named(companion.field.to_string(), json!(rel));
            }
        }
    }

    fn prepare(&self, merged: &mut BuildFields, defaults: &RunnerDefaults) -> Result<String, AppError> {
        defaults.fill_models_dir(merged);
        self.complete(merged, defaults);
        self.command(merged)
    }

    fn preflight_start(&self, config: &BuildFields, model: &str) -> Result<(), AppError> {
        let first = if model.is_empty() { self.model_ref(config) } else { model.to_string() };
        if self.set_of(&first).is_none() {
            return Err(AppError::new(format!(
                "{} is not the first part of an IST-DAS DeepSeek-V4.1-Flash set: pick one (…-IQ1_M-00001-of-00006.gguf, from ISTA-DASLab/DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF on /hf)",
                if first.is_empty() { "The cell's model".to_string() } else { Self::file_name(&first).to_string() }
            )));
        }
        if let Some(missing) =
            Self::COMPANIONS.iter().find(|companion| !companion.optional && config.word_named(companion.field).is_empty())
        {
            return Err(AppError::new(format!(
                "the set needs {} beside it and the cell names none: download it on /hf from {}, then save the cell again — the file is found in the library",
                missing.name, missing.repo
            )));
        }
        Ok(())
    }

    /// The RAM Strata's table says the set needs; `None` for a file that is no set.
    fn ram_reservation(&self, config: &BuildFields, _sizes: &FileSizes, _gpus: Option<&[Value]>, _meta: &Value) -> Option<Value> {
        let (quant, _) = self.set_of(&config.word(Field::MODEL_FILE))?;
        let gib = Self::RAM_GB.iter().find(|(said, _)| *said == quant).map(|(_, gib)| *gib)?;
        Some(json!({
            "reserveMiB": gib * 1024,
            "who": "Strata",
            "why": format!("Strata's table for this set: {gib} GB of RAM — it keeps the experts used most there and reads the rest from the disk"),
            "lower": "nothing — stop another cell",
        }))
    }

    /// Five of a six-part set's parts (the sixth is the Engram, named apart); the metadata part alone (only its header is read).
    fn parts_brought(&self, field: &str, value: &str) -> Option<u32> {
        match field {
            "MODEL_FILE" => self.set_of(value).filter(|(_, parts)| *parts == 6).map(|_| Self::SIX_PART_SETS_BRING),
            "STRATA_META_FILE" => Some(1),
            _ => None,
        }
    }

    fn reserved_flags(&self) -> &'static [&'static str] {
        STRATA_RESERVED_FLAGS
    }
}

/// Service flags reserved by Caravan for the Strata launcher family (`strata` and `strata-ds`).
pub(super) const STRATA_RESERVED_FLAGS: &[&str] =
    &["--host", "--port", "--model", "--name", "--family", "--mtp", "--engram", "--meta", "--work", "--strata-home", "--dspark"];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const SET: &str =
        "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";

    fn config(pairs: &[(&str, &str)]) -> BuildFields {
        pairs.iter().map(|(key, value)| ((*key).to_string(), json!(value))).collect()
    }

    /// The runner as the registry makes it: with its package's row.
    fn runner() -> StrataDeepSeekRunner {
        StrataDeepSeekRunner::new(crate::domain::runner::PackageShelf::built_in().unwrap().take("strata-ds").unwrap()).unwrap()
    }

    fn library(name: &str, files: &[&str]) -> crate::tests::TestFolder {
        let folder = crate::tests::TestFolder::new(name);
        for file in files {
            let path = folder.path.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        folder
    }

    #[test]
    fn a_set_is_known_by_the_name_of_its_first_part() {
        let runner = runner();
        assert_eq!(runner.set_of(SET), Some(("IQ1_M".to_string(), 6)));
        assert_eq!(
            runner.set_of("x/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ2_XS-00001-of-00004.gguf"),
            Some(("IQ2_XS".to_string(), 4)),
            "the pinned four-part layout too"
        );
        for other in [
            "x/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00002-of-00006.gguf",
            "x/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf",
            "x/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf",
            "x/Qwen3.8-Flash-Next-GSQ-RCO-IQ1_M-00001-of-00002.gguf",
            "",
        ] {
            assert_eq!(runner.set_of(other), None, "{other}: no set");
        }
    }

    #[test]
    fn the_line_names_every_file_of_the_set_and_the_window() {
        let settings = config(&[
            ("MODEL_FILE", SET),
            ("STRATA_ENGRAM_FILE", "e/IQ4_NL/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf"),
            ("STRATA_META_FILE", "u/Q8_K_XL/m-00001-of-00009.gguf"),
            ("SPEC_DRAFT_MODEL_FILE", "u/Q8_0/dspark.gguf"),
            ("STRATA_CONTEXT", "32768"),
            ("MODEL_NAME", "deepseek flash"),
        ]);
        let root = super::super::MODELS_ROOT;
        assert_eq!(
            runner().command(&settings).unwrap(),
            format!(
                "bash $HOME/run_strata.sh \"$PORT\" {root}{SET} --family deepseek41 --engram {root}e/IQ4_NL/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf --meta {root}u/Q8_K_XL/m-00001-of-00009.gguf --dspark {root}u/Q8_0/dspark.gguf --context 32768 --name 'deepseek flash'"
            )
        );
        let mut empty = settings.clone();
        empty.insert("STRATA_CONTEXT".to_string(), json!(""));
        assert!(
            runner().command_with(&empty, Some(1_048_576)).unwrap().contains("--context 1048576"),
            "an empty window is the trained one"
        );
        assert!(!runner().command(&empty).unwrap().contains("--context"), "and none, when the header was not read");
        empty.insert("STRATA_CONTEXT".to_string(), json!("lots"));
        assert!(runner().command(&empty).unwrap_err().message.contains("STRATA_CONTEXT must be a number"));
        assert!(runner().command(&config(&[])).unwrap_err().message.contains("MODEL_FILE is required"));
    }

    /// A set on values (#651 step 4): its service part begins as its line of fields does and ends with its name and `--` before the
    /// own words; a conversation cache Strata does not take stays refused; the move writes its window and its cache as the numbers its
    /// line of fields said.
    #[test]
    fn a_set_on_values_begins_as_its_line_of_fields_and_writes_its_numbers() {
        let runner = runner();
        let root = super::super::MODELS_ROOT;
        let set =
            config(&[("MODEL_FILE", SET), ("STRATA_DEVICES", "CUDA1,CUDA0"), ("MODEL_NAME", "ds"), ("STRATA_CONTEXT", "32768")]);
        let service = runner.command_service(&set).unwrap();
        assert_eq!(
            service.head,
            format!("bash $HOME/run_strata.sh \"$PORT\" {root}{SET} --family deepseek41 --cards 1,0 --name ds")
        );
        assert_eq!((service.tail.as_str(), service.own), ("", OwnPlace::Last(Some("--"))), "the own words after --, as before");
        let mut unlimited = set.clone();
        unlimited.insert(rules::RoleWords::KEY.to_string(), json!({"cache-ram":"-1"}));
        assert!(runner.command_service(&unlimited).unwrap_err().message.contains("-1 is unsupported"));
        assert!(runner.command_service(&config(&[])).unwrap_err().message.contains("MODEL_FILE is required"));
        let read = runner.fields_as_read(&config(&[("MODEL_FILE", SET), ("STRATA_CONTEXT", " 032768 "), ("CACHE_RAM", "02048")]));
        assert_eq!(read, config(&[("MODEL_FILE", SET), ("STRATA_CONTEXT", "32768"), ("CACHE_RAM", "2048")]));
        let left = config(&[("MODEL_FILE", SET), ("STRATA_CONTEXT", "lots"), ("CACHE_RAM", "")]);
        assert_eq!(runner.fields_as_read(&left), left, "negative: a word its line refuses, or none, stays as written");
    }

    /// Issue #410: the field a start's cards are named in is its package's (`devices.cards_field`), read by the line and by where the
    /// start lands alike; the class holds no name of it: another field in the row moves both, and a row with none names no cards.
    #[test]
    fn the_cards_of_the_line_are_named_in_the_package_s_field() {
        let set = ("MODEL_FILE", SET);
        let line = runner().command(&config(&[set, ("STRATA_DEVICES", "CUDA1,CUDA0")])).unwrap();
        assert!(line.ends_with(" --cards 1,0"), "{line}");
        let row = crate::domain::runner::PackageShelf::built_in().unwrap().take("strata-ds").unwrap();
        let field = Some(super::super::CardsBy::Named(super::super::CardsField::new("DEVICE")));
        let moved = StrataDeepSeekRunner::new(RunnerRow { cards_by: field, ..row }).unwrap();
        let settings = config(&[set, ("STRATA_DEVICES", "CUDA1"), ("DEVICE", "CUDA0")]);
        assert!(moved.command(&settings).unwrap().ends_with(" --cards 0"), "the package's field, not STRATA_DEVICES");
        assert_eq!(moved.cards(&settings), super::super::RunCards::Named(vec![0]));
        let none = StrataDeepSeekRunner::new(RunnerRow { cards_by: None, ..row }).unwrap();
        assert!(!none.command(&settings).unwrap().contains("--cards"), "negative: a row that names no field names no cards");
    }

    #[test]
    fn a_save_finds_what_the_set_reads_beside_it_and_keeps_what_the_operator_named() {
        let folder = library(
            "strata-ds-find",
            &[
                SET,
                "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ4_NL/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf",
                "Other/copy/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf",
                "DeepSeek-V4.1-Flash-1017-GGUF/unsloth/Q8_K_XL/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf",
                "DeepSeek-V4.1-Flash-1017-GGUF/unsloth/Q8_0/dspark-DeepSeek-V4.1-Flash-1017-Q8_0.gguf.part",
            ],
        );
        let defaults = RunnerDefaults { models_dir: folder.path.to_string_lossy().into_owned(), home: String::new() };
        let mut merged = config(&[("MODEL_FILE", SET), ("MMPROJ_FILE", "mine/mmproj.gguf")]);
        runner().prepare(&mut merged, &defaults).unwrap();
        assert_eq!(
            merged.word(Field::STRATA_ENGRAM_FILE),
            "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ4_NL/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf",
            "the copy beside the set, not the other one"
        );
        assert_eq!(
            merged.word(Field::STRATA_META_FILE),
            "DeepSeek-V4.1-Flash-1017-GGUF/unsloth/Q8_K_XL/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf"
        );
        assert_eq!(merged.word(Field::SPEC_DRAFT_MODEL_FILE), "", "a file still downloading is not there");
        assert_eq!(merged.word(Field::MMPROJ_FILE), "mine/mmproj.gguf", "what the operator named stays");
        let refused = runner().preflight_start(&merged, "").unwrap_err();
        assert!(
            refused.message.contains("dspark-DeepSeek-V4.1-Flash-1017-Q8_0.gguf")
                && refused.message.contains("unsloth/DeepSeek-V4.1-Flash-1017-GGUF"),
            "{}",
            refused.message
        );
        merged.insert("SPEC_DRAFT_MODEL_FILE".to_string(), json!("u/dspark.gguf"));
        merged.remove("MMPROJ_FILE");
        assert!(runner().preflight_start(&merged, "").is_ok(), "without the picture reader it reads text only");
        let other = runner().preflight_start(&merged, "x/Qwen3.8-Flash-Next-GSQ-RCO-IQ1_M-00001-of-00002.gguf").unwrap_err();
        assert!(
            other.message.starts_with("Qwen3.8-Flash-Next-GSQ-RCO-IQ1_M-00001-of-00002.gguf is not the first part"),
            "{}",
            other.message
        );
    }

    #[test]
    fn the_files_a_save_finds_are_the_ones_the_board_leaves_as_the_cell_names_them() {
        let found: Vec<&str> = StrataDeepSeekRunner::COMPANIONS.iter().map(|companion| companion.field).collect();
        assert_eq!(
            found,
            runner().row().own_companions,
            "one list: what `complete` fills is what a form keeps, the package's own_companions"
        );
        assert!(RunnerRow::BASE.own_companions.is_empty(), "a runner that says nothing names no companion itself");
    }

    /// Issue #515: both files Strata reads beside a set lie on the disk by its rule, and no field of the start moves either — the Engram,
    /// which it reads there while it answers, and the meta file, whose header alone it reads there when it makes its pack. A file the cell
    /// names none of is no part.
    #[test]
    fn the_engram_and_the_meta_file_lie_on_the_disk_by_strata_s_rule() {
        let runner = runner();
        let on_disk = json!({"place": "disk", "by": "rule", "field": null});
        let sizes: FileSizes = [("STRATA_META_FILE".to_string(), 5_800_000)].into_iter().collect();
        let named =
            config(&[("MODEL_FILE", SET), ("STRATA_ENGRAM_FILE", "e.gguf"), ("STRATA_META_FILE", "u/m-00001-of-00009.gguf")]);
        assert_eq!(
            runner.companion_parts(&named, &sizes),
            [
                json!({"kind": "engram", "fileField": "STRATA_ENGRAM_FILE", "bytes": null, "now": on_disk}),
                json!({"kind": "meta", "fileField": "STRATA_META_FILE", "bytes": 5_800_000, "now": on_disk}),
            ]
        );
        let no_meta = config(&[("MODEL_FILE", SET), ("STRATA_ENGRAM_FILE", "e.gguf"), ("STRATA_META_FILE", "")]);
        let kinds: Vec<Value> = runner.companion_parts(&no_meta, &sizes).iter().map(|part| part["kind"].clone()).collect();
        assert_eq!(kinds, [json!("engram")], "negative: a file the cell names none of is no part");
    }

    #[test]
    fn a_start_brings_five_parts_of_a_six_part_set_and_the_metadata_part_alone() {
        let runner = runner();
        assert_eq!(runner.parts_brought("MODEL_FILE", SET), Some(5));
        assert_eq!(
            runner.parts_brought("MODEL_FILE", "x/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00004.gguf"),
            None,
            "the four-part layout brings every part"
        );
        assert_eq!(runner.parts_brought("STRATA_META_FILE", "u/m-00001-of-00009.gguf"), Some(1));
        assert_eq!(runner.parts_brought("STRATA_ENGRAM_FILE", "e.gguf"), None);
    }

    #[test]
    fn the_ram_a_set_promises_is_strata_s_table() {
        let runner = runner();
        let said = runner.ram_reservation(&config(&[("MODEL_FILE", SET)]), &BTreeMap::new(), None, &json!({})).unwrap();
        assert_eq!(said["reserveMiB"], json!(34 * 1024));
        assert!(said["why"].as_str().unwrap().contains("34 GB"));
        let big = "x/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ2_XS-00001-of-00006.gguf";
        assert_eq!(
            runner.ram_reservation(&config(&[("MODEL_FILE", big)]), &BTreeMap::new(), None, &json!({})).unwrap()["reserveMiB"],
            json!(44 * 1024)
        );
        assert_eq!(
            runner.ram_reservation(&config(&[("MODEL_FILE", "x/other.gguf")]), &BTreeMap::new(), None, &json!({})),
            None,
            "no set, no figure"
        );
        assert_eq!(
            runner.pinned_card(&config(&[("ENV", "CUDA_VISIBLE_DEVICES=1")]), &[json!({"index": 1})]),
            None,
            "a legacy ENV pin does not select DeepSeek cards"
        );
    }
}
