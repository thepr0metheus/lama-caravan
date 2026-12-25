//! The values of a build by role (#650 step 2): a build on fields and the same build on values give every place of the role table one
//! value; a role no alias holds is weighed as an empty field and named, and a write of it is refused in words; a holder renamed, or
//! the role given to another alias with its values, weighs the same.

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod cases {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::super::*;
    use crate::common::model_jobs::ModelJobs;
    use crate::config::draft_file::Speculation;
    use crate::config::threads::LaunchThreads;
    use crate::domain::build_fields::BuildFields;
    use crate::domain::own_code::OwnCode;
    use crate::domain::runner::{ExpertLayers, LazyTable, RunnerDefaults, RunnerRegistry, RunnerRow};
    use rules::{AliasRole, BasaltPromise, LlamaRoleFields, MemoryNeed, RoleAnswer, RoleWords};
    use serde_json::{Value, json};

    const E: &str = "E1";

    fn registry() -> RunnerRegistry {
        RunnerRegistry::new(&RunnerDefaults { models_dir: "/m".to_string(), home: "/h".to_string() }).unwrap()
    }

    /// The alias that holds `role`, named `name`, by ID `id`, with a command on the engine ID of the builds below.
    fn holder(id: &str, name: &str, role: AliasRole) -> AliasRecord {
        AliasRecord {
            id: id.to_string(),
            name: name.to_string(),
            comment: "made up".to_string(),
            group: "tabChat".to_string(),
            place: 1,
            role: Some(role),
            template: AliasTemplate::Text,
            commands: BTreeMap::from([(E.to_string(), AliasCommand::Words { words: vec!["--x".into(), "{v}".into()] })]),
            part: None,
            notes: ValueNotes::none(),
            was: None,
        }
    }

    /// Every role held, each by an alias of its own.
    fn every_holder() -> Vec<AliasRecord> {
        AliasRole::ALL.iter().map(|role| holder(&format!("h-{}", role.id()), role.id(), *role)).collect()
    }

    fn base(pairs: &[(&str, &str)]) -> BuildFields {
        pairs.iter().map(|(key, value)| ((*key).to_string(), json!(value))).collect()
    }

    /// The build on fields of `row`'s engine: `base` with each role's word in the fields the engine keeps it in (`RoleWriter`).
    fn on_fields(row: &RunnerRow, base: &BuildFields, words: &[(AliasRole, &str)]) -> BuildFields {
        let mut config = base.clone();
        for (role, word) in words {
            RoleWriter::of(row, &mut config).set(*role, Some(word)).unwrap();
        }
        crate::domain::aliases::BuildRoles::before(row, &config)
    }

    /// The same build on values: `base` and its values by holder ID, its role words laid by `holders`.
    fn on_values(holders: &[AliasRecord], base: &BuildFields, words: &[(AliasRole, &str)]) -> BuildFields {
        let roles = AliasRoles::held_by(holders.to_vec());
        let mut values = BuildValues::default();
        for (role, word) in words {
            values.put(&roles.holder(*role).unwrap().id, BuildValue::Word((*word).to_string()));
        }
        let mut config = base.clone();
        roles.lay(&mut config, &values, E);
        config
    }

    /// A reservation's figures, without its words, which name what the operator lowers (`lower`, `why`): a field on fields, a role
    /// on values.
    fn figure(said: Option<Value>) -> Option<Value> {
        said.map(|mut said| {
            if let Some(said) = said.as_object_mut() {
                said.retain(|key, _| key != "lower" && key != "why");
            }
            said
        })
    }

    /// Both builds of `engine`, on fields and on values, of `base` and `words`.
    fn both(
        registry: &RunnerRegistry,
        engine: &str,
        base: &BuildFields,
        words: &[(AliasRole, &str)],
    ) -> (BuildFields, BuildFields) {
        let row = registry.get(engine).row();
        (on_fields(row, base, words), on_values(&every_holder(), base, words))
    }

    /// Each role an engine keeps, read by the class: the build on fields and the build on values give it one value.
    #[test]
    fn a_build_on_fields_and_on_values_give_each_role_one_value() {
        let registry = registry();
        let sample = |role: AliasRole| match role {
            AliasRole::KvCache | AliasRole::DraftKvCache => "q8_0",
            AliasRole::Jinja
            | AliasRole::AllExpertsInRam
            | AliasRole::SwaFull
            | AliasRole::UnifiedCache
            | AliasRole::FlashAttention
            | AliasRole::KvOffload
            | AliasRole::EmbeddingMode
            | AliasRole::DraftExpertsInRam
            | AliasRole::TrustModelCode
            | AliasRole::Loop => "1",
            AliasRole::LoadMode => "mmap",
            AliasRole::LazyMode => "on",
            AliasRole::DraftType => "draft-mtp",
            AliasRole::DraftLanguage => "cjk",
            AliasRole::TargetLanguage => "deu",
            AliasRole::GpuSplitMode => "row",
            AliasRole::GpuSplitProportions => "3,1",
            AliasRole::GpuMemory => "0.5",
            _ => "2",
        };
        let mut checked = 0;
        for engine in ["llama-server", "prism", "basalt", "strata", "vllm", "seamless", "translate"] {
            let row = registry.get(engine).row();
            for role in AliasRole::ALL {
                if BuildRoles::fields_of(row, role).is_empty() {
                    continue;
                }
                let words = [(role, sample(role))];
                let (fields, values) = both(&registry, engine, &BuildFields::new(), &words);
                let said = BuildRoles::of(row, &fields).value(role);
                assert_eq!(said, RoleAnswer::Present(sample(role).to_string()), "{engine} {}", role.id());
                assert_eq!(BuildRoles::of(row, &values).value(role), said, "{engine} {}: values as fields", role.id());
                checked += 1;
            }
        }
        assert!(checked > 40, "the engines keep the roles of the table: {checked}");
    }

    /// The fields llama.cpp's line keeps each role in (`LlamaRoleFields`, where a fork's package names none) are the fields its own
    /// package keeps it in: one fact, said in the rules for the forks and in `engines/llama-server/engine.toml`, held here.
    #[test]
    fn llama_cpp_s_role_fields_are_its_package_s() {
        let registry = registry();
        let row = registry.get("llama-server").row();
        let mut kept = 0;
        for role in AliasRole::ALL {
            let fields = BuildRoles::fields_of(row, role);
            assert_eq!(fields, LlamaRoleFields::of(role).to_vec(), "{}", role.id());
            kept += usize::from(!fields.is_empty());
        }
        assert_eq!(kept, 25, "llama.cpp keeps 25 of the registered roles in its fields");
    }

    /// The places of the role table, each asked of both builds: the window, the cards, the card and the RAM a start reserves, Strata's
    /// line, the trust in a model's own code, the experts and the table of n-grams, the draft, the threads and the jobs of a cell.
    #[test]
    fn every_place_reads_a_build_on_values_as_its_build_on_fields() {
        let registry = registry();
        let gpus = [
            json!({"index": 0, "memoryTotalMiB": 32_768, "memoryFreeMiB": 30_000}),
            json!({"index": 1, "memoryTotalMiB": 32_768, "memoryFreeMiB": 30_000}),
        ];
        let sizes: crate::config::builder::FileSizes = [("MODEL_FILE".to_string(), 40_i64 << 30)].into_iter().collect();

        // llama.cpp: the window, the memory of its KV cache, slots and experts, the table of n-grams, the refusal of a quantized V cache.
        let llama = registry.get("llama-server");
        let model = base(&[("MODEL_FILE", "m/q.gguf"), ("DEVICE", "CUDA0"), ("N_GPU_LAYERS", "20")]);
        let meta = json!({"blockCount": 40, "contextLength": 131_072, "headCountKv": 8, "keyLength": 128, "valueLength": 128,
            "expertCount": 128, "architecture": "gemma4", "partSizes":{"expert-layers-in-ram":30_i64 << 30,"lazy-mode":5_i64 << 30}});
        let words = [
            (AliasRole::Context, "32768"),
            (AliasRole::Parallel, "2"),
            (AliasRole::KvCache, "q8_0"),
            (AliasRole::FlashAttention, "1"),
            (AliasRole::ExpertLayersInRam, "8"),
            (AliasRole::Batch, "2048"),
            (AliasRole::LazyMode, "on"),
            (AliasRole::LoadMode, "mmap"),
            (AliasRole::Threads, "12"),
        ];
        let (fields, values) = both(&registry, "llama-server", &model, &words);
        assert_eq!(llama.asked_window(&values, Some(4096)), llama.asked_window(&fields, Some(4096)));
        assert_eq!(llama.asked_window(&values, Some(4096)), Some(32768));
        let reserved = figure(llama.ram_reservation(&fields, &sizes, Some(&gpus), &meta));
        assert!(reserved.is_some(), "a model of 40 GiB, 20 of 40 layers on the card: RAM promised");
        assert_eq!(figure(llama.ram_reservation(&values, &sizes, Some(&gpus), &meta)), reserved);
        assert_eq!(llama.preflight_start(&values, "m/q.gguf").is_ok(), llama.preflight_start(&fields, "m/q.gguf").is_ok());
        assert_eq!(LazyTable::mib(llama.row(), &values, &meta), LazyTable::mib(llama.row(), &fields, &meta));
        assert_eq!(LaunchThreads::of(&values).flag(AliasRole::Threads), Some("12".to_string()));
        assert_eq!(LaunchThreads::of(&fields).flag(AliasRole::Threads), Some("12".to_string()));
        let header = json!({"blockCount": 40, "headCountKv": 8, "keyLength": 128, "valueLength": 128});
        let need = |config: &BuildFields| {
            let roles = BuildRoles::of(llama.row(), config).words();
            MemoryNeed::of_llama(10_240., &header, &roles, &None).to_json()
        };
        assert_eq!(need(&values), need(&fields), "the need the scout sizes the scope by");
        let off = [(AliasRole::FlashAttention, "0"), (AliasRole::KvCache, "q8_0")];
        let (fields, values) = both(&registry, "llama-server", &model, &off);
        assert!(llama.preflight_start(&fields, "m/q.gguf").is_err(), "a quantized V cache without flash attention");
        assert!(llama.preflight_start(&values, "m/q.gguf").is_err(), "the same on values");
        let all = [(AliasRole::AllExpertsInRam, "1")];
        let (fields, values) = both(&registry, "llama-server", &model, &all);
        let place = |config: &BuildFields| ExpertLayers::position(llama.row(), config, &meta).map(|now| now["place"].clone());
        assert_eq!(place(&fields), Some(json!("ram")), "every expert in the machine's memory");
        assert_eq!(place(&values), place(&fields));
        let draft =
            [(AliasRole::DraftType, "ngram-simple"), (AliasRole::DraftExpertsInRam, "1"), (AliasRole::EmbeddingMode, "1")];
        let (fields, values) = both(&registry, "llama-server", &model, &draft);
        let (said, laid) = (LlamaRoleFields::words(fields.as_map()), LlamaRoleFields::words(values.as_map()));
        assert_eq!(Speculation::of(&laid, &values), Speculation::of(&said, &fields));
        assert_eq!(Speculation::draft_cpu_moe(&laid), Speculation::draft_cpu_moe(&said));
        let jobs = |config: &BuildFields| ModelJobs::cell_jobs(&["llm"], None, Some(&Value::Object(config.clone().into_map())));
        assert_eq!(jobs(&values), jobs(&fields));
        assert_eq!(jobs(&values), ["embed"]);

        // vLLM: its cards, its share of each card, the RAM it offloads, the trust in a model's own code.
        let vllm = registry.get("vllm");
        let model = base(&[("RUNNER", "vllm"), ("VLLM_MODEL", "x/y")]);
        let words = [
            (AliasRole::TensorParallel, "2"),
            (AliasRole::GpuMemory, "0.5"),
            (AliasRole::CpuOffload, "6"),
            (AliasRole::Context, "8192"),
        ];
        let (fields, values) = both(&registry, "vllm", &model, &words);
        assert_eq!(vllm.row().parallel_cards(&values), vllm.row().parallel_cards(&fields));
        assert_eq!(vllm.row().parallel_cards(&values).count(), 2);
        assert_eq!(figure(vllm.vram_reservation(&values, &gpus)), figure(vllm.vram_reservation(&fields, &gpus)));
        let offload = vllm.ram_reservation(&fields, &sizes, Some(&gpus), &json!({}));
        assert_eq!(offload.as_ref().map(|said| said["lower"].clone()), Some(json!("CPU_OFFLOAD_GB")), "the field, on fields");
        let laid = vllm.ram_reservation(&values, &sizes, Some(&gpus), &json!({}));
        assert_eq!(laid.as_ref().map(|said| said["lower"].clone()), Some(json!("alias role cpu-offload")), "the role, on values");
        assert_eq!(figure(laid), figure(offload), "6 GiB of each of two cards offloaded");
        for trust in ["1", "0"] {
            let (fields, values) = both(&registry, "vllm", &model, &[(AliasRole::TrustModelCode, trust)]);
            assert_eq!(
                OwnCode::refused(vllm.row(), &values, Some(true)),
                OwnCode::refused(vllm.row(), &fields, Some(true)),
                "{trust}"
            );
        }

        // Basalt: the RAM of its experts and of its conversation cache.
        let basalt = registry.get("basalt");
        let model = base(&[("RUNNER", "basalt"), ("MODEL_FILE", "m/pack.basalt")]);
        let words = [
            (AliasRole::Context, "262144"),
            (AliasRole::Parallel, "1"),
            (AliasRole::ExpertsInRamGib, "30"),
            (AliasRole::CacheRam, "6144"),
        ];
        let (fields, values) = both(&registry, "basalt", &model, &words);
        let pack = json!({"blockCount": 48, "contextLength": 262_144, "headCountKv": 2, "keyLength": 256, "valueLength": 256,
            "fullAttentionInterval": 4, "sections": {"dense": 1_485_688_320_u64, "experts": 50_292_326_400_u64}});
        let promise = figure(basalt.ram_reservation(&fields, &sizes, None, &pack));
        assert!(promise.is_some(), "a pack with its sections promises");
        assert_eq!(figure(basalt.ram_reservation(&values, &sizes, None, &pack)), promise);
        let weighed = |config: &BuildFields| {
            let roles = BuildRoles::of(basalt.row(), config).words();
            BasaltPromise::of(pack.get("sections"), &roles).map(|promise| promise.mib())
        };
        assert_eq!(weighed(&values), weighed(&fields));

        // Strata: its line of a Flash-Next pack, its window, its K/V type, the draft's vocabulary and the reserve of its card.
        let strata = registry.get("strata");
        let model = base(&[("RUNNER", "strata"), ("MODEL_FILE", "m/Model-Q2_0.gguf")]);
        let words = [
            (AliasRole::Context, "65536"),
            (AliasRole::KvCache, "q4_0"),
            (AliasRole::DraftLanguage, "cjk"),
            (AliasRole::VramReserve, "512"),
            (AliasRole::CacheRam, "0"),
        ];
        let (fields, values) = both(&registry, "strata", &model, &words);
        let line = strata.command(&fields).unwrap();
        assert!(line.contains("--context 65536 --kv q4_0 --draft-vocab cjk --vram-reserve-mib 512"), "{line}");
        assert_eq!(strata.command(&values).unwrap(), line);
        assert_eq!(strata.asked_window(&values, None), strata.asked_window(&fields, None));
        assert_eq!(figure(strata.vram_reservation(&values, &gpus)), figure(strata.vram_reservation(&fields, &gpus)));
        let looped = [(AliasRole::Loop, "1")];
        let (fields, values) = both(&registry, "strata", &model, &looped);
        assert!(strata.command(&fields).is_err() && strata.command(&values).is_err(), "a Flash-Next pack runs no Loop");

        // A translator: the language its card shows.
        let seamless = registry.get("seamless").row();
        let (fields, values) = both(&registry, "seamless", &BuildFields::new(), &[(AliasRole::TargetLanguage, "deu")]);
        assert_eq!(BuildRoles::of(seamless, &values).word(AliasRole::TargetLanguage), Some("deu".to_string()));
        assert_eq!(
            BuildRoles::of(seamless, &values).word(AliasRole::TargetLanguage),
            BuildRoles::of(seamless, &fields).word(AliasRole::TargetLanguage)
        );
    }

    /// A role no alias holds: the memory is weighed as for an empty field, and the reckoning names the role; a write of it — a drop of
    /// the experts, the main card, the table of n-grams — is refused in words a page says by their key.
    #[test]
    fn a_role_no_alias_holds_is_weighed_as_empty_and_named_and_its_write_is_refused() {
        let registry = registry();
        let llama = registry.get("llama-server");
        let unheld: Vec<AliasRecord> =
            every_holder().into_iter().filter(|alias| alias.role != Some(AliasRole::Context)).collect();
        let model = base(&[("MODEL_FILE", "m/q.gguf"), ("DEVICE", "CUDA0"), ("N_GPU_LAYERS", "0")]);
        let values = on_values(&unheld, &model, &[(AliasRole::Parallel, "1")]);
        let empty = on_fields(llama.row(), &model, &[(AliasRole::Parallel, "1")]);
        let roles = BuildRoles::of(llama.row(), &values);
        assert_eq!(roles.value(AliasRole::Context), RoleAnswer::NoHolder);
        assert_eq!(roles.words().unheld(&rules::LlamaMemory::ROLES), vec![AliasRole::Context], "the reckoning names the role");
        let header = json!({"blockCount": 40, "contextLength": 131_072, "headCountKv": 8, "keyLength": 128, "valueLength": 128});
        assert_eq!(
            rules::LlamaMemory::kv_cache_mib(&header, &roles.words()),
            rules::LlamaMemory::kv_cache_mib(&header, &BuildRoles::of(llama.row(), &empty).words()),
            "weighed as an empty field: the window the model was trained for"
        );
        assert!(rules::LlamaMemory::kv_cache_mib(&header, &roles.words()).is_some(), "the memory is weighed all the same");
        assert_eq!(llama.asked_window(&values, Some(131_072)), Some(131_072), "the window of the model, as for an empty field");

        let no_experts: Vec<AliasRecord> =
            every_holder().into_iter().filter(|alias| alias.role != Some(AliasRole::ExpertLayersInRam)).collect();
        let values = on_values(&no_experts, &base(&[("MODEL_FILE", "m/q.gguf"), ("DEVICE", "CUDA0")]), &[]);
        let refused = ExpertLayers::into_memory(llama.row(), &values).unwrap_err();
        assert_eq!(refused.status, 409);
        assert_eq!(refused.message, "no alias holds the role expert-layers-in-ram: give the role to an alias on /params");
        assert_eq!(refused.said.map(|said| said.key), Some("aliasRoleNoHolder"), "the key a page says it by");
        let mut writer_config = values.clone();
        let refused = RoleWriter::of(llama.row(), &mut writer_config).set(AliasRole::ExpertLayersInRam, Some("4")).unwrap_err();
        assert_eq!(refused.status, 409);
        assert_eq!(writer_config, values, "nothing is written");

        let fields = on_fields(llama.row(), &BuildFields::new(), &[]);
        assert!(
            BuildRoles::of(llama.row(), &fields).refusal(AliasRole::PrimaryGpu).is_none(),
            "negative: llama.cpp keeps the main card"
        );
        let vllm = registry.get("vllm").row();
        let refused = BuildRoles::of(vllm, &BuildFields::new()).refusal(AliasRole::PrimaryGpu).unwrap();
        assert_eq!(
            refused.message, "vllm keeps the role primary-gpu in no field",
            "a build on fields of an engine with no field for it"
        );
    }

    /// The holder of a role renamed, or the role given to another alias with the build's values: the reckoning is the same.
    #[test]
    fn a_holder_renamed_or_another_holder_weighs_the_same() {
        let registry = registry();
        let llama = registry.get("llama-server");
        let model = base(&[("MODEL_FILE", "m/q.gguf"), ("DEVICE", "CUDA0"), ("N_GPU_LAYERS", "0")]);
        let header = json!({"blockCount": 40, "contextLength": 131_072, "headCountKv": 8, "keyLength": 128, "valueLength": 128});
        let weighed = |holders: &[AliasRecord]| {
            let values = on_values(holders, &model, &[(AliasRole::Context, "16384"), (AliasRole::Parallel, "2")]);
            let roles = BuildRoles::of(llama.row(), &values).words();
            (rules::LlamaMemory::kv_cache_mib(&header, &roles), llama.asked_window(&values, None))
        };
        let before = weighed(&every_holder());
        assert_eq!(before.1, Some(16384));
        let renamed: Vec<AliasRecord> =
            every_holder()
                .into_iter()
                .map(|alias| {
                    if alias.role == Some(AliasRole::Context) { AliasRecord { name: "My window".into(), ..alias } } else { alias }
                })
                .collect();
        assert_eq!(weighed(&renamed), before, "renamed");
        let moved: Vec<AliasRecord> = every_holder()
            .into_iter()
            .map(|alias| {
                if alias.role == Some(AliasRole::Context) { holder("u-other", "Other window", AliasRole::Context) } else { alias }
            })
            .collect();
        assert_eq!(weighed(&moved), before, "the role given to another alias, the values moved with it");
        let fields = on_fields(llama.row(), &model, &[(AliasRole::Context, "16384"), (AliasRole::Parallel, "2")]);
        let roles = BuildRoles::of(llama.row(), &fields).words();
        assert_eq!(
            (rules::LlamaMemory::kv_cache_mib(&header, &roles), llama.asked_window(&fields, None)),
            before,
            "as on fields"
        );
    }

    /// The view of the role words is laid where a saved build is read, only for a build of an engine moved, and the save takes it away.
    /// The llama family moved (#651 step 1): llama.cpp and every fork of it, by the package's word that it is one; vLLM by its class's
    /// word (#651 step 2); Basalt by its package's line, whose head takes the commands of aliases (#651 step 3); Strata and Strata
    /// DeepSeek by their classes' word (#651 step 4); InferSSD and GR00T by their packages' lines (#651 step 5). Translate and Seamless
    /// say their languages as words of their own, no flags, and keep them in their fields.
    #[test]
    fn a_build_on_fields_has_no_role_even_if_the_field_has_a_number() {
        let registry = registry();
        let row = registry.get("llama-server").row();
        let config = base(&[("CTX_SIZE", "8192")]);
        let roles = BuildRoles::of(row, &config);
        assert_eq!(roles.word(AliasRole::Context), None);
        assert!(!roles.carried(AliasRole::Context));
        let config = on_values(&every_holder(), &config, &[(AliasRole::Context, "16384")]);
        assert_eq!(BuildRoles::of(row, &config).word(AliasRole::Context).as_deref(), Some("16384"));
    }

    #[test]
    fn the_view_is_laid_for_a_moved_engine_and_never_stored() {
        let mut config = base(&[("RUNNER", "llama-server"), ("CTX_SIZE", "8192")]);
        let words = RoleWords::of([(AliasRole::Context, RoleAnswer::Present("8192".into()))]);
        config.insert(RoleWords::KEY.to_string(), words.json());
        AliasRoles::unlay(config.as_map_mut());
        assert_eq!(config, base(&[("RUNNER", "llama-server"), ("CTX_SIZE", "8192")]));
        let registry = registry();
        for engine in ["llama-server", "prism", "vllm", "basalt", "strata", "strata-ds", "inferssd", "gr00t"] {
            assert!(registry.get(engine).starts_from_commands(), "{engine} moved to its commands");
        }
        for engine in ["seamless", "translate"] {
            assert!(!registry.get(engine).starts_from_commands(), "{engine} keeps its languages in its fields");
        }
    }
}
