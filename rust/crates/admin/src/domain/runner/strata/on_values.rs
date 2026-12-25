//! A Strata build on values (#651 step 4, plan #627 «Служебная часть» and «Перевод»): the service part of its line, what its window of
//! `0` says, and the move of a build of before onto its values — its fields as its line of fields reads them, and the word it keeps on
//! them for the owner.
use super::qwen4::Qwen4Builds;
use super::{AppError, BuildFields, RunnerRow, StrataRunner, VramReserve};
use crate::domain::aliases::{BuildRoles, OwnPlace, ServiceText, ZeroWindow};
use rules::AliasRole;
use serde_json::json;

impl StrataRunner {
    /// The service part of the line of build `config` on values: the launcher with its port and model; `--family qwen4` for a build of
    /// Strata's own format, `--mtp` and its place for a pack that names a draft layer; the name the server answers by; `--` in front of
    /// the own words. The line of fields' checks stay the start's, by the same words: a build's draft layer, its VRAM reserve and a
    /// window wider than its table weighs, a pack's Loop, a conversation cache Strata does not take.
    pub(super) fn service(&self, config: &BuildFields) -> Result<ServiceText, AppError> {
        let mut head = vec![Self::launcher(&Self::path(&Self::model(config)?))];
        match self.build(config)? {
            Some(build) => {
                self.build_refusals(config, build)?;
                self.build_window(config, build)?;
                head.extend(["--family".to_string(), Qwen4Builds::FAMILY.to_string()]);
            }
            None => {
                self.pack_refusals(config)?;
                head.extend(Self::draft_words(config));
            }
        }
        Self::conversation_cache(&self.row, config)?;
        head.extend(Self::name_words(config));
        Ok(ServiceText { head: head.join(" "), tail: String::new(), own: OwnPlace::Last(Some(Self::OWN_MARK)) })
    }

    /// What a window of `0`, or none, of build `config` says: a build's own window, its table's, which its line of fields always said;
    /// nothing for a pack, whose launcher takes the model's window where its line names none, as its line of fields did, and refuses `0`.
    pub(super) fn zero_window_of(&self, config: &BuildFields) -> ZeroWindow {
        match self.build(config) {
            Ok(Some(build)) => ZeroWindow::Model(Some(build.own_window)),
            Ok(None) | Err(_) => ZeroWindow::Unsaid,
        }
    }

    /// The fields of build `config` as its line of fields reads them (plan #627 «Перевод»): the KV type in its set's spelling, its set's
    /// first for none; the conversation cache as a number; the window as a number where it says one, and as written at 0 or none; a
    /// pack's draft vocabulary as the KV type, its VRAM reserve as a number and gone at 0; a build's vocabulary and reserve gone where
    /// they say nothing. A field its line refuses stays as written: the line of before is refused, and the build stays on its fields.
    pub(super) fn fields_read(&self, config: &BuildFields) -> BuildFields {
        let mut read = config.clone();
        let config = &BuildRoles::before(&self.row, config);
        let roles = BuildRoles::of(&self.row, config);
        let mut put = |role: AliasRole, word: Option<String>| Self::put_read(&self.row, &mut read, role, word);
        if let Ok(kv) = self.choice(&roles, AliasRole::KvCache) {
            put(AliasRole::KvCache, Some(kv));
        }
        if let Ok(Some(mib)) = Self::conversation_cache(&self.row, config) {
            put(AliasRole::CacheRam, Some(mib.to_string()));
        }
        let build = self.build(config);
        // A window said is written as the number it says. A window of 0 or none stays as written: a pack's launcher takes the pack's
        // own, and the caravan takes a build's own from Strata's table at each start (`zero_window_of`). A model changed later then
        // keeps no number of the one before (the review of #651 steps 2–4, point 5).
        if build.is_ok()
            && let Ok(Some(window)) = roles.window(None)
        {
            put(AliasRole::Context, Some(window.to_string()));
        }
        match build {
            Ok(Some(_)) => {
                if self.said(config, AliasRole::DraftLanguage).is_none() {
                    put(AliasRole::DraftLanguage, None);
                }
                if VramReserve::mib(&roles).is_ok_and(|mib| mib == 0) {
                    put(AliasRole::VramReserve, None);
                }
            }
            Ok(None) => {
                if let Ok(vocabulary) = self.choice(&roles, AliasRole::DraftLanguage) {
                    put(AliasRole::DraftLanguage, Some(vocabulary));
                }
                match VramReserve::mib(&roles) {
                    Ok(0) => put(AliasRole::VramReserve, None),
                    Ok(mib) => put(AliasRole::VramReserve, Some(mib.to_string())),
                    Err(_) => {}
                }
            }
            Err(_) => {}
        }
        read
    }

    /// The field of a draft's word the line of fields leaves out of build `config`, which its values leave out
    /// (`Runner::unsaid_on_values`): the draft vocabulary of a build of Strata's own format, which drafts nothing.
    pub(super) fn unsaid(&self, config: &BuildFields) -> Vec<String> {
        let Ok(Some(_)) = self.build(config) else {
            return Vec::new();
        };
        self.said(config, AliasRole::DraftLanguage).map(|(field, _)| field.to_string()).into_iter().collect()
    }

    /// The field the engine of `row` keeps `role` in, in `read`, made to say `word` (`None`: taken away). A role its package keeps in no
    /// field is left alone.
    pub(in crate::domain::runner) fn put_read(row: &RunnerRow, read: &mut BuildFields, role: AliasRole, word: Option<String>) {
        let Some(field) = BuildRoles::field_of(row, role) else {
            return;
        };
        match word {
            Some(word) => read.put_named(field.to_string(), json!(word)),
            None => read.take_named(field),
        };
    }

    /// The field this engine keeps `role` in, with the word build `config` writes there; none where it writes none.
    fn said(&self, config: &BuildFields, role: AliasRole) -> Option<(&'static str, String)> {
        let field = BuildRoles::field_of(&self.row, role)?;
        let word = config.word_named(field);
        (!word.is_empty()).then_some((field, word))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::super::super::{PackageShelf, RunnerRegistry, TableAsset};
    use super::*;
    use crate::domain::build_fields::Field;
    use crate::domain::runner::Runner;

    const PACK: &str = "sierra/flash-next-GGUF/Q4_K_M/flash-next-Q4_K_M-00001-of-00002.gguf";

    fn config(pairs: &[(&str, &str)]) -> BuildFields {
        let fields = pairs.iter().map(|(key, value)| ((*key).to_string(), json!(value))).collect();
        crate::domain::aliases::BuildRoles::before(&runner().row, &fields)
    }
    fn fields(pairs: &[(&str, &str)]) -> BuildFields {
        pairs.iter().map(|(key, value)| ((*key).to_string(), json!(value))).collect()
    }

    /// The runner as the registry makes it, with the table of its builds.
    fn runner() -> StrataRunner {
        let mut shelf = PackageShelf::built_in().unwrap();
        let table: Option<TableAsset> = shelf.held_table("strata", StrataRunner::BUILDS).unwrap();
        StrataRunner::new(shelf.take("strata").unwrap()).unwrap().with_builds(table).unwrap()
    }

    /// The `.strata` file of the table's first build.
    fn build_file(runner: &StrataRunner) -> String {
        runner.builds.as_ref().unwrap().paths()[0].clone()
    }

    /// The window the table gives the build of `file`.
    fn own_window(runner: &StrataRunner, file: &str) -> i64 {
        runner.builds.as_ref().unwrap().of(file).unwrap().own_window
    }

    #[test]
    fn the_service_part_says_the_launcher_the_family_or_the_draft_layer_and_the_name() {
        let runner = runner();
        let root = super::super::super::MODELS_ROOT;
        let pack = runner
            .service(&config(&[("MODEL_FILE", PACK), ("SPEC_DRAFT_MODEL_FILE", "s/mtp.gguf"), ("MODEL_NAME", "my pack")]))
            .unwrap();
        assert_eq!(pack.head, format!("bash $HOME/run_strata.sh \"$PORT\" {root}{PACK} --mtp {root}s/mtp.gguf --name 'my pack'"));
        assert_eq!((pack.tail.as_str(), pack.own), ("", OwnPlace::Last(Some("--"))), "the own words after --, as before");
        let file = build_file(&runner);
        let build = runner.service(&config(&[("MODEL_FILE", &file), ("ALIAS", "q4")])).unwrap();
        assert_eq!(build.head, format!("bash $HOME/run_strata.sh \"$PORT\" {root}{file} --family qwen4 --name q4"));
        assert!(
            !runner.service(&config(&[("MODEL_FILE", PACK)])).unwrap().head.contains("--mtp"),
            "negative: no draft, no --mtp"
        );
    }

    /// The refusals of the line of fields stay a start's checks on values (#651 step 4, point 3), by the same words.
    #[test]
    fn the_checks_of_a_build_and_of_a_pack_stay_the_start_s() {
        let runner = runner();
        let file = build_file(&runner);
        let refused = |pairs: &[(&str, &str)]| runner.service(&config(pairs)).unwrap_err().message;
        assert!(refused(&[("MODEL_FILE", &file), ("SPEC_DRAFT_MODEL_FILE", "d.gguf")]).contains("takes no draft layer"));
        assert!(refused(&[("MODEL_FILE", &file), ("STRATA_VRAM_RESERVE_MIB", "2048")]).contains("takes no VRAM reserve"));
        assert!(refused(&[("MODEL_FILE", &file), ("STRATA_CONTEXT", "99999999")]).contains("takes a window of at most"));
        assert!(refused(&[("MODEL_FILE", PACK), ("STRATA_LOOP", "1")]).contains("is a Flash-Next pack"));
        assert!(refused(&[("MODEL_FILE", PACK), ("CACHE_RAM", "-1")]).contains("-1 is unsupported"));
        assert!(refused(&[("MODEL_FILE", "")]).contains("MODEL_FILE is required"));
        assert!(refused(&[("MODEL_FILE", "x/other.strata")]).contains("is no"), "a file of no build of the table");
        assert!(
            runner.service(&config(&[("MODEL_FILE", &file), ("STRATA_VRAM_RESERVE_MIB", "0")])).is_ok(),
            "negative: 0 is none"
        );
    }

    #[test]
    fn a_window_of_0_is_a_build_s_own_and_a_pack_says_none() {
        let runner = runner();
        let file = build_file(&runner);
        let own = own_window(&runner, &file);
        assert_eq!(runner.zero_window(&config(&[("MODEL_FILE", &file)]), Some(9)), ZeroWindow::Model(Some(own)));
        assert_eq!(runner.zero_window(&config(&[("MODEL_FILE", PACK)]), Some(9)), ZeroWindow::Unsaid, "not the header's");
        let registry = RunnerRegistry::new(&crate::domain::runner::RunnerDefaults {
            models_dir: "/models".into(),
            home: "/home/test".into(),
        })
        .unwrap();
        assert_eq!(registry.get("strata-ds").zero_window(&config(&[]), Some(9)), ZeroWindow::Unsaid);
        assert_eq!(registry.get("basalt").zero_window(&config(&[]), Some(9)), ZeroWindow::AsSaid, "negative: Basalt reads 0");
        assert_eq!(registry.get("llama-server").zero_window(&config(&[]), Some(9)), ZeroWindow::Model(Some(9)));
    }

    /// Plan #627 «Перевод» for Strata: the first KV type written, a reserve of 0 gone, a build's own window written; a field the line
    /// leaves out goes where it says nothing and stays, named, where it says a word.
    #[test]
    fn the_fields_as_the_line_reads_them() {
        let runner = runner();
        let read = runner.fields_read(&fields(&[
            ("MODEL_FILE", PACK),
            ("STRATA_KV", ""),
            ("STRATA_DRAFT_VOCAB", ""),
            ("STRATA_VRAM_RESERVE_MIB", "0"),
            ("STRATA_CONTEXT", ""),
            ("CACHE_RAM", " 04096 "),
        ]));
        assert_eq!(
            read,
            fields(&[
                ("MODEL_FILE", PACK),
                ("STRATA_KV", "int8"),
                ("STRATA_DRAFT_VOCAB", "cyrillic"),
                ("STRATA_CONTEXT", ""),
                ("CACHE_RAM", "4096")
            ])
        );
        let said = runner.fields_read(&config(&[
            ("MODEL_FILE", PACK),
            ("STRATA_KV", "K8V4"),
            ("STRATA_VRAM_RESERVE_MIB", "2048"),
            ("STRATA_CONTEXT", "0"),
        ]));
        assert_eq!(said.word(Field::STRATA_KV), "k8v4", "in its set's spelling");
        assert_eq!(said.word(Field::STRATA_VRAM_RESERVE_MIB), "2048");
        assert_eq!(said.word(Field::STRATA_CONTEXT), "0", "a pack's 0 stays: its line says nothing of it");
        let window = runner.fields_read(&config(&[("MODEL_FILE", PACK), ("STRATA_CONTEXT", " 08192 ")]));
        assert_eq!(window["STRATA_CONTEXT"], json!("8192"), "a pack's window as the number its line said");
        let wrong = config(&[("MODEL_FILE", PACK), ("STRATA_KV", "fp8"), ("STRATA_VRAM_RESERVE_MIB", "lots")]);
        assert_eq!(runner.fields_read(&wrong)["STRATA_KV"], json!("fp8"), "negative: a word the line refuses stays");
        assert_eq!(runner.fields_read(&wrong)["STRATA_VRAM_RESERVE_MIB"], json!("lots"));
        let file = build_file(&runner);
        let own = own_window(&runner, &file);
        let build = fields(&[
            ("MODEL_FILE", &file),
            ("STRATA_CONTEXT", "0"),
            ("STRATA_DRAFT_VOCAB", ""),
            ("STRATA_VRAM_RESERVE_MIB", ""),
        ]);
        let read = runner.fields_read(&build);
        assert_eq!(
            read,
            fields(&[("MODEL_FILE", &file), ("STRATA_CONTEXT", "0"), ("STRATA_KV", "int8")]),
            "a build's 0 stays: the caravan takes its own window from the table at each start"
        );
        assert_eq!(runner.zero_window_of(&read), ZeroWindow::Model(Some(own)), "what the 0 says at the start");
        let said = runner.fields_read(&config(&[("MODEL_FILE", &file), ("STRATA_CONTEXT", " 016384 ")]));
        assert_eq!(said["STRATA_CONTEXT"], json!("16384"), "a build's window as the number its line said");
        let none = runner.fields_read(&config(&[("MODEL_FILE", &file), ("STRATA_CONTEXT", "")]));
        assert_eq!(none["STRATA_CONTEXT"], json!(""), "a build's empty window stays empty");
        assert!(runner.unsaid(&build).is_empty());
        let vocabulary = config(&[("MODEL_FILE", &file), ("STRATA_DRAFT_VOCAB", "cjk")]);
        assert_eq!(runner.fields_read(&vocabulary)["STRATA_DRAFT_VOCAB"], json!("cjk"), "kept as written");
        assert_eq!(runner.unsaid(&vocabulary), ["STRATA_DRAFT_VOCAB"], "a build of Strata's own format drafts nothing");
        assert!(
            runner.unsaid(&config(&[("MODEL_FILE", PACK), ("STRATA_DRAFT_VOCAB", "cjk")])).is_empty(),
            "negative: a pack says it"
        );
    }
}
