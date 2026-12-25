//! Value and refusal tests for portable sets, user entries and startup migration.

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod cases {
    use super::super::*;
    use crate::domain::build_fields::BuildFields;
    use crate::domain::engine_ids::EngineIds;
    use crate::domain::launch_sets_migration::LaunchSetsMigration;
    use crate::domain::runner::RunnerDefaults;
    use crate::tests::OwnerAliases;
    use crate::web::access::RouteAccess;

    fn registry() -> RunnerRegistry {
        RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/operator".into() }).unwrap()
    }

    fn owner() -> Value {
        json!({"id": "s-test", "name": "Long context", "source": "owner", "values": {"context": 65536, "temperature": 0.6, "prompt-cache": false}})
    }

    #[test]
    fn legacy_stars_are_only_a_fallback_and_presets_require_complete_coverage() {
        use crate::domain::param_favorites::ParamFavorites;
        let registry = registry();
        let mut doc = Document::new();
        OwnerAliases::put(&mut doc, &registry);
        doc.insert("favFields".into(), json!(["CTX_SIZE", "TEMPERATURE", "CTX_SIZE", "PORT"]));
        doc.shift_remove("paramFavorites");
        let before = doc.clone();
        assert_eq!(ParamFavorites::list(&doc, &registry), ["context", "temperature"]);
        assert_eq!(doc, before);
        for stars in [json!([]), json!(["temperature"])] {
            doc.insert("paramFavorites".into(), stars.clone());
            let kept = doc.clone();
            ParamFavorites::migrate(&mut doc, &registry);
            assert_eq!(json!(ParamFavorites::list(&doc, &registry)), stars);
            assert_eq!(doc, kept);
        }
        let presets = json!({"llama-server":{"empty":{},"missing":{"CACHE_TYPE_K":"f16"},
            "unknown":{"CTX_SIZE":"4096","NOT_A_FIELD":"value"},"good":{"CTX_SIZE":"8192"}}});
        doc.insert("runnerPresets".into(), presets.clone());
        doc.insert("launchSets".into(), json!({"s-legacy-1":owner()}));
        assert!(LaunchSetsMigration::apply(&mut doc, &registry, "first").unwrap());
        assert_eq!(doc["runnerPresetsRetired"]["unread"], 3);
        assert_eq!(doc["runnerPresetsRetired"]["presets"], presets);
        assert_eq!(doc["launchSets"]["s-legacy-1"], owner());
        assert_eq!(doc["launchSets"]["s-legacy-2"]["values"], json!({"context":8192}));
        let kept = doc.clone();
        assert!(!LaunchSetsMigration::apply(&mut doc, &registry, "second").unwrap());
        assert_eq!(doc, kept);
    }

    #[test]
    fn schema_and_standing_offer_only_the_same_command_on_every_id() {
        use crate::domain::param_agent::ParamAgent;
        let registry = registry();
        let mut doc = Document::new();
        OwnerAliases::put(&mut doc, &registry);
        doc.insert("topology".into(), json!({"hosts":{"box":{"id":"box"}}}));
        let mut ids = vec![
            json!({"number":"E1","engine":"llama-server","place":1,"version":{"kind":"package"}}),
            json!({"number":"E2","engine":"llama-server","place":2,"version":{"kind":"package"}}),
        ];
        let command = json!({"words":["--ctx-size","{v}"]});
        for state in ["same", "different", "missing", "none"] {
            if state == "none" {
                ids.clear();
            }
            for _ in 0..2 {
                ids.reverse();
                doc.insert("engineIds".into(), json!({"next":3,"ids":ids}));
                let mut commands = json!({"E1":command});
                match state {
                    "same" => commands["E2"] = command.clone(),
                    "different" => commands["E2"] = json!({"words":["--window","{v}"]}),
                    _ => {}
                }
                doc["paramEntries"]["context"]["commands"] = commands;
                let (aliases, _) = Aliases::bindings(&doc, &registry).unwrap();
                let schema = LaunchSchema::of("llama-server", &aliases);
                let (rows, _) =
                    ParamAgent::of(&doc, &registry, 100, 100).unwrap().bindings_of("llama-server", "box", |_| true).unwrap();
                assert_eq!(rows.iter().any(|r| r["aliasId"] == "context"), state == "same", "{state}");
                assert_eq!(schema.check(&json!({"context":8192})).is_ok(), state == "same", "{state}");
            }
        }
    }

    #[test]
    fn sets_validate_values_and_never_coerce_invalid_data() {
        let registry = registry();
        let mut doc = Document::new();
        OwnerAliases::put(&mut doc, &registry);
        let saved = LaunchSets::put(&mut doc, &registry, owner(), "", "now").unwrap();
        assert_eq!(saved["values"]["prompt-cache"], false);
        for values in [
            json!({}),
            json!({"MODEL_FILE": "x"}),
            json!({"temperature": "0.6"}),
            json!({"temperature": 3}),
            json!({"parallel": 1.5}),
            json!({"prompt-cache": 1}),
            json!({"unknown": true}),
        ] {
            let mut row = owner();
            row["values"] = values;
            assert!(LaunchSets::put(&mut doc, &registry, row, "", "now").is_err());
        }
        for name in [" bad", "bad\nname", &"x".repeat(81)] {
            let mut row = owner();
            row["name"] = json!(name);
            assert!(LaunchSets::put(&mut doc, &registry, row, "", "now").is_err());
        }
    }

    #[test]
    fn empty_owner_title_is_automatic_but_missing_and_nontext_titles_are_invalid() {
        let registry = registry();
        let mut doc = Document::new();
        OwnerAliases::put(&mut doc, &registry);
        let mut row = owner();
        row["name"] = json!("");
        assert_eq!(LaunchSets::put(&mut doc, &registry, row.clone(), "", "now").unwrap()["name"], "");
        for bad in [Value::Null, json!(42)] {
            row["name"] = bad;
            assert!(LaunchSets::put(&mut doc, &registry, row.clone(), "", "now").is_err());
        }
        row.as_object_mut().unwrap().remove("name");
        assert!(LaunchSets::put(&mut doc, &registry, row, "", "now").is_err());
        assert_eq!(LaunchSets::list(&doc, &registry).unwrap()["unread"], 0);
    }

    #[test]
    fn maker_confirmation_is_enforced_and_an_owner_cannot_overwrite_a_maker_id() {
        let registry = registry();
        let mut doc = Document::new();
        OwnerAliases::put(&mut doc, &registry);
        let row = json!({"id": "s-maker-test", "name": "Maker", "model": "gemma-4-12B-it-GGUF", "source": "maker", "values": {"temperature": 0.2}});
        for confirm in ["", "wrong"] {
            assert!(LaunchSets::put(&mut doc, &registry, row.clone(), confirm, "now").is_err());
        }
        let saved = LaunchSets::put(&mut doc, &registry, row, "gemma-4-12B-it-GGUF", "now").unwrap();
        assert_eq!(saved["edited"], true);
        assert_eq!(saved["editedAt"], "now");
        let mut replacement = owner();
        replacement["id"] = json!("s-maker-test");
        assert!(LaunchSets::put(&mut doc, &registry, replacement, "", "now").is_err());
        assert!(LaunchSets::remove(&mut doc, "s-maker-test").is_err());
    }

    #[test]
    fn migration_keeps_originals_is_idempotent_and_respects_owner_edits() {
        let registry = registry();
        let mut doc = json!({"runnerPresets": {"llama-server": {"quiet": {"TEMPERATURE": 0.2, "CACHE_PROMPT": false}, "broken": {"PORT": 123}}}}).as_object().unwrap().clone();
        // The maker's sets are its flags placed on the aliases of llama.cpp's ID (#651): a caravan with its aliases, as every one has.
        OwnerAliases::put(&mut doc, &registry);
        assert!(LaunchSetsMigration::apply(&mut doc, &registry, "first").unwrap());
        assert_eq!(doc["runnerPresetsRetired"]["presets"]["llama-server"]["broken"]["PORT"], 123);
        assert_eq!(doc["runnerPresetsRetired"]["unread"], 1);
        let answer = LaunchSets::list(&doc, &registry).unwrap();
        let quiet = answer["sets"].as_array().unwrap().iter().find(|s| s["name"] == "quiet").unwrap();
        assert_eq!(quiet["values"]["prompt-cache"], false);
        assert_eq!(answer["unread"], 1);
        let before = doc.clone();
        assert!(!LaunchSetsMigration::apply(&mut doc, &registry, "second").unwrap());
        assert_eq!(doc, before);
        let mut maker = answer["sets"].as_array().unwrap().iter().find(|s| s["source"] == "maker").unwrap().clone();
        let id = maker["id"].as_str().unwrap().to_string();
        let model = maker["model"].as_str().unwrap().to_string();
        maker["values"] = json!({"temperature": 0.1});
        LaunchSets::put(&mut doc, &registry, maker, &model, "edited").unwrap();
        assert!(!LaunchSetsMigration::apply(&mut doc, &registry, "third").unwrap());
        assert_eq!(doc["launchSets"][&id]["values"]["temperature"], 0.1);
    }

    /// The maker's flags go to the aliases of an engine ID by the one rule of advice (#651, the coordinator's answer to question 1 of
    /// step 1): on an ID with no alias that writes `--temp`, the maker's `--temp 0.7` is not a value of its set, and is named.
    #[test]
    fn a_maker_s_flag_no_alias_of_the_id_takes_is_skipped_and_named() {
        const CODER: &str = "Qwen3-Coder-30B-A3B-Instruct-GGUF";
        let registry = registry();
        let mut doc = Document::new();
        OwnerAliases::put(&mut doc, &registry);
        let id = EngineIds::first_of_engine(&doc, &registry, "llama-server").unwrap().unwrap().number;
        let whole = MakerSets::on(&doc, &registry, &id).unwrap();
        assert_eq!(whole.values_of(CODER), Some(&json!({"temperature": 0.7, "top-p": 0.8, "top-k": 20})));
        let commands = doc
            .get_mut("paramEntries")
            .and_then(|entries| entries.get_mut("temperature"))
            .and_then(|alias| alias.get_mut("commands"))
            .and_then(Value::as_object_mut)
            .unwrap();
        assert!(commands.shift_remove(&id).is_some(), "the temperature had a command on {id}");
        let sets = MakerSets::on(&doc, &registry, &id).unwrap();
        assert_eq!(sets.values_of(CODER), Some(&json!({"top-p": 0.8, "top-k": 20})));
        let (_, said_id, skipped) = sets.answer();
        assert_eq!(said_id, json!(id));
        assert_eq!(skipped[CODER], json!([{"words": ["--temp", "0.7"], "why": "none", "flag": "--temp"}]));
        // PhoneLLM's maker says only `--temp 0`: nothing is left of its set, and an empty set is no set.
        assert_eq!(sets.values_of("PhoneLLM-alpha-1-Q4_K_M"), None);
        // Negative: the list answers the sets on the ID a new llama.cpp build gets, the skipped flags with them.
        let answer = LaunchSets::list(&doc, &registry).unwrap();
        assert_eq!((&answer["makerEngineId"], &answer["makerSkipped"][CODER][0]["flag"]), (&json!(id), &json!("--temp")));
        assert!(answer["makerNow"][CODER].get("temperature").is_none());
    }

    #[test]
    fn migration_accepts_equal_cache_types_and_preserves_asymmetric_or_invalid_values() {
        let registry = registry();
        let presets = json!({"llama-server": {
            "equal": {"CACHE_TYPE_K": "q4_0", "CACHE_TYPE_V": "q4_0"},
            "different": {"CACHE_TYPE_K": "q8_0", "CACHE_TYPE_V": "q4_0"},
            "missing": {"CACHE_TYPE_K": "q4_0"},
            "invalid": {"CACHE_PROMPT": "not-a-switch"},
            "draft-equal": {"SPEC_DRAFT_CACHE_TYPE_K": "q4_0", "SPEC_DRAFT_CACHE_TYPE_V": "q4_0"},
            "draft-different": {"SPEC_DRAFT_CACHE_TYPE_K": "q8_0", "SPEC_DRAFT_CACHE_TYPE_V": "q4_0"}
        }});
        let mut doc = json!({"runnerPresets": presets}).as_object().unwrap().clone();
        OwnerAliases::put(&mut doc, &registry);
        LaunchSetsMigration::apply(&mut doc, &registry, "now").unwrap();
        assert_eq!(doc["runnerPresetsRetired"]["presets"], presets);
        assert_eq!(doc["runnerPresetsRetired"]["unread"], 4);
        let answer = LaunchSets::list(&doc, &registry).unwrap();
        let equal = answer["sets"].as_array().unwrap().iter().find(|set| set["name"] == "equal").unwrap();
        assert_eq!(equal["values"]["kv-cache"], "q4_0");
        // Issue #202: the draft's pair migrates the same way — one type for K and V, an asymmetric pair stays unread.
        let draft = answer["sets"].as_array().unwrap().iter().find(|set| set["name"] == "draft-equal").unwrap();
        assert_eq!(draft["values"]["draft-kv-cache"], "q4_0");
        assert!(!LaunchSetsMigration::apply(&mut doc, &registry, "again").unwrap());
    }

    #[test]
    fn malformed_rows_are_named_and_never_destroyed_by_a_write_or_migration() {
        let registry = registry();
        let mut doc = json!({"launchSets": ["broken"], "paramEntries": {"u-bad": false}}).as_object().unwrap().clone();
        assert_eq!(LaunchSets::list(&doc, &registry).unwrap()["unread"], 2);
        let before = doc.clone();
        assert!(LaunchSets::put(&mut doc, &registry, owner(), "", "now").is_err());
        assert!(LaunchSetsMigration::apply(&mut doc, &registry, "now").is_err());
        assert_eq!(doc, before);
    }

    #[test]
    fn a_set_holds_its_alias_until_the_set_is_removed() {
        use crate::domain::aliases::AliasIdMint;
        let mut doc = Document::new();
        let registry = registry();
        OwnerAliases::put(&mut doc, &registry);
        let created = Aliases::put(
            &mut doc,
            &registry,
            &AliasIdMint::sequential(),
            &json!({"name":"Free setting","group":"tabContext","comment":"Test","template":{"type":"boolean"},"commands":{}}),
        )
        .unwrap();
        let id = created["id"].as_str().unwrap();
        let mut row = owner();
        row["values"] = json!({id:true});
        LaunchSets::put(&mut doc, &registry, row, "", "now").unwrap();
        let before = doc.clone();
        assert_eq!(Aliases::remove(&mut doc, &registry, &json!({"id":id})).unwrap_err().status, 409);
        assert_eq!(doc, before);
        LaunchSets::remove(&mut doc, "s-test").unwrap();
        Aliases::remove(&mut doc, &registry, &json!({"id":id})).unwrap();
    }

    #[test]
    fn every_dictionary_write_is_administrator_only() {
        for path in [
            "/api/launch-sets/put",
            "/api/launch-sets/remove",
            "/api/aliases/put",
            "/api/aliases/remove",
            "/api/param-groups/put",
            "/api/param-groups/remove",
            "/api/param-groups/order",
            "/api/model-runner-warning",
        ] {
            assert!(!RouteAccess::viewer_may("POST", path));
        }
        assert!(RouteAccess::viewer_may("GET", "/api/launch-sets"));
        assert!(RouteAccess::viewer_may("GET", "/api/param-groups"));
    }

    #[test]
    fn raw_argument_words_reach_each_builder_without_shell_expansion() {
        let registry = registry();
        for runner in ["vllm", "strata", "strata-ds"] {
            let config = json!({"RUNNER": runner, "VLLM_MODEL": "model", "MODEL_FILE": "model.gguf", "EXTRA_ARGS": "--future-word 'a;$(not-a-command)'"}).as_object().unwrap().clone();
            let command = registry.get(runner).command(&BuildFields::of_map(config.clone())).unwrap();
            assert!(command.contains("--future-word"));
            assert!(command.contains("'a;$(not-a-command)'"));
            if runner.starts_with("strata") {
                assert!(command.contains(" -- --future-word"));
            }
        }
        struct Headers;
        impl crate::config::args::ModelHeaders for Headers {
            fn model_header(&self, _config: &crate::domain::build_fields::BuildFields, _path: &str) -> Value {
                json!({})
            }
        }
        let config = json!({"EXTRA_ARGS": "--dry-multiplier 1.05"}).as_object().unwrap().clone();
        let args = crate::config::args::LlamaArgs::build(
            &BuildFields::of_map(config.clone()),
            &crate::config::args::ArgPaths::default(),
            &Headers,
        );
        assert!(args.windows(2).any(|pair| pair == ["--dry-multiplier", "1.05"]));
    }
}
