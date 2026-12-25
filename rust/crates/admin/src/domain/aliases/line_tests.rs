//! The values of a build, their translation from its fields, the line from alias commands and its comparison with the line of before
//! (#650 step 1), on made-up aliases: what each class answers, and where it refuses.

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod cases {
    use super::super::*;
    use crate::domain::build_fields::BuildFields;
    use crate::domain::runner::{RunnerDefaults, RunnerRegistry};
    use rules::AliasRole;
    use serde_json::{Value, json};

    const E: &str = "E1";

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| (*word).to_string()).collect()
    }

    fn alias(id: &str, role: Option<AliasRole>, template: AliasTemplate, command: AliasCommand) -> AliasRecord {
        AliasRecord {
            id: id.to_string(),
            name: format!("Alias {id}"),
            comment: "made up".to_string(),
            group: "tabChat".to_string(),
            place: 1,
            role,
            template,
            commands: BTreeMap::from([(E.to_string(), command)]),
            part: None,
            notes: ValueNotes::none(),
            was: None,
        }
    }

    fn number() -> AliasTemplate {
        AliasTemplate::Number { integer: true, min: Some(0.0), max: None, unit: None }
    }

    fn said(list: &[&str]) -> AliasCommand {
        AliasCommand::Words { words: words(list) }
    }

    fn switch(on: &[&str], off: &[&str]) -> AliasCommand {
        AliasCommand::Switch { on: words(on), off: words(off) }
    }

    /// The aliases of a made-up llama.cpp engine ID, in the order of their groups and places.
    fn aliases() -> Vec<AliasRecord> {
        let kv = AliasCommand::List {
            words: words(&["--cache-type-k", "{v}", "--cache-type-v", "{v}"]),
            choices: words(&["f16", "q8_0", "q4_0"]),
        };
        vec![
            alias("context", Some(AliasRole::Context), number(), said(&["--ctx-size", "{v}"])),
            alias("kv-cache", Some(AliasRole::KvCache), AliasTemplate::List, kv),
            alias("temperature", None, AliasTemplate::Text, said(&["--temp", "{v}"])),
            alias("cont", None, AliasTemplate::Boolean, switch(&["--cont-batching"], &[])),
            alias("jinja", Some(AliasRole::Jinja), AliasTemplate::Boolean, switch(&["--jinja"], &["--no-jinja"])),
            alias("threads", Some(AliasRole::Threads), number(), said(&["--threads", "{v}"])),
            alias("main-gpu", Some(AliasRole::PrimaryGpu), number(), said(&["--main-gpu", "{v}"])),
            alias("load-mode", Some(AliasRole::LoadMode), AliasTemplate::Text, said(&["--load-mode", "{v}"])),
            alias("layers", Some(AliasRole::ExpertLayersInRam), number(), said(&["--n-cpu-moe", "{v}"])),
            alias("all-experts", Some(AliasRole::AllExpertsInRam), AliasTemplate::Boolean, switch(&["--cpu-moe"], &[])),
            alias("template", None, AliasTemplate::Text, said(&["--chat-template", "{v}"])),
            alias("lora", None, AliasTemplate::Text, said(&["--lora", "{v}"])),
        ]
    }

    fn config(fields: Value) -> BuildFields {
        serde_json::from_value(fields).unwrap()
    }

    fn values(raw: Value) -> BuildValues {
        BuildValues::read(Some(&raw)).unwrap()
    }

    fn registry() -> RunnerRegistry {
        RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/operator".into() }).unwrap()
    }

    fn no_caravan() -> CaravanValues {
        CaravanValues::of(&BuildFields::new(), ZeroWindow::Model(None), false)
    }

    #[test]
    fn a_value_is_one_word_or_one_switch_and_nothing_else() {
        assert_eq!(BuildValue::read(&json!(null)).unwrap(), None);
        assert_eq!(BuildValue::read(&json!("   ")).unwrap(), None, "an empty word is no value");
        assert_eq!(BuildValue::read(&json!(" 0.70 ")).unwrap(), Some(BuildValue::Word("0.70".into())), "kept as written");
        assert_eq!(BuildValue::read(&json!(4096)).unwrap(), Some(BuildValue::Word("4096".into())));
        assert_eq!(BuildValue::read(&json!(false)).unwrap(), Some(BuildValue::Switch(false)));
        assert!(BuildValue::read(&json!(["a"])).is_err());
        assert!(BuildValues::read(Some(&json!(["context"]))).is_err(), "values are an object of alias IDs");
        let read = values(json!({"context": 8192, "temperature": null, "jinja": true}));
        assert_eq!(read.aliases().collect::<Vec<_>>(), ["context", "jinja"], "null leaves the alias without a value");
        assert_eq!(read.json(), json!({"context": "8192", "jinja": true}));
        assert!(BuildValues::of_slot(&json!({"config": {}})).unwrap().is_empty(), "a build on its fields keeps no values");
    }

    #[test]
    fn values_are_checked_against_their_aliases_on_the_build_engine_id() {
        let aliases = aliases();
        values(json!({"context": "8192", "kv-cache": "q8_0", "jinja": false})).check(&aliases, E).unwrap();
        let unknown = values(json!({"nobody": "1"})).check(&aliases, E).unwrap_err();
        assert_eq!(unknown.status, 404, "{}", unknown.message);
        let outside = values(json!({"kv-cache": "q5_1"})).check(&aliases, E).unwrap_err();
        assert!(outside.message.contains("q5_1"), "{}", outside.message);
        let mut twice = aliases.clone();
        twice.push(alias("context-again", None, number(), said(&["--ctx-size", "{v}"])));
        let both = values(json!({"context": "1", "context-again": "2"})).check(&twice, E).unwrap_err();
        assert_eq!(both.status, 409, "two aliases write --ctx-size: {}", both.message);
    }

    /// A page says a refused value in its reader's words, with the alias by its name before them (`errorWords`, static/js/i18n.js): every way a value can be
    /// refused carries a key, and the name rides beside what the key's own words say (#760). A sentence without a key reached the reader in English.
    #[test]
    fn a_refused_value_is_said_by_a_key_and_the_name_of_its_alias() {
        let mut aliases = aliases();
        let file = AliasTemplate::File { extensions: vec![".gguf".to_string()] };
        let bounded = AliasTemplate::Number { integer: false, min: Some(1.0), max: Some(9.0), unit: None };
        aliases.push(alias("draft", None, file, said(&["--draft", "{v}"])));
        aliases.push(alias("top", None, bounded, said(&["--top", "{v}"])));
        let cases = [
            ("kv-cache", json!("q5_1"), "trainChoices", json!({"word": "q5_1", "choices": "f16, q8_0, q4_0"})),
            ("kv-cache", json!(true), "bvNotChoice", json!({})),
            ("context", json!("many"), "bvNotNumber", json!({})),
            ("context", json!("1.5"), "bvNotInteger", json!({})),
            ("top", json!("0.5"), "trainMinimum", json!({"value": "0.5", "limit": "1"})),
            ("top", json!("9.5"), "trainMaximum", json!({"value": "9.5", "limit": "9"})),
            ("jinja", json!("yes"), "bvNotSwitch", json!({})),
            ("draft", json!("x/y.bin"), "bvFileExtension", json!({"ext": ".gguf"})),
            ("temperature", json!("x".repeat(161)), "bvTextLength", json!({"n": "160"})),
        ];
        for (id, value, key, mut params) in cases {
            let refused = values(json!({id: value})).check(&aliases, E).unwrap_err();
            let name = format!("Alias {id}");
            assert!(refused.message.starts_with(&format!("{name} ({id}): ")), "{}", refused.message);
            params["inputAlias"] = json!(name);
            let said = refused.said.unwrap();
            assert_eq!((said.key, json!(said.params)), (key, params), "{id}");
        }
    }

    #[test]
    fn fields_translate_to_values_and_a_field_one_value_cannot_say_is_refused() {
        let registry = registry();
        let row = registry.get("llama-server").row();
        let aliases = aliases();
        let translate = FieldsToValues::new(&aliases, E, row);
        let read = translate.translate(&config(json!({
            "RUNNER": "llama-server",
            "CTX_SIZE": " 32768 ",
            "CACHE_TYPE_K": "q8_0",
            "CACHE_TYPE_V": "q8_0",
            "TEMPERATURE": "0.70",
            "ENABLE_JINJA": "off",
            "N_CPU_MOE": "12",
            "CPU_MOE": "1",
        })));
        assert!(read.accepted(), "{:?}", read.refused);
        let want = values(
            json!({"context": "32768", "kv-cache": "q8_0", "temperature": "0.70", "jinja": false, "layers": "12", "all-experts": true}),
        );
        assert_eq!(read.values, want, "each field read as the line reads it, the expert pair split between its two aliases");

        let refused = translate.translate(&config(json!({
            "RUNNER": "llama-server",
            "CACHE_TYPE_K": "q8_0",
            "CACHE_TYPE_V": "q4_0",
            "CTX_SIZE": "big",
            "TOP_P": "0.9",
        })));
        assert_eq!(refused.refused.len(), 3, "{:?}", refused.refused);
        assert!(
            refused.refused.iter().any(|why| why.contains("CACHE_TYPE_K") && why.contains("differ")),
            "{:?}",
            refused.refused
        );
        assert!(refused.refused.iter().any(|why| why.contains("CTX_SIZE") && why.contains("big")), "{:?}", refused.refused);
        assert!(refused.refused.iter().any(|why| why.starts_with("TOP_P") && why.contains("no alias")), "{:?}", refused.refused);
        assert!(refused.values.get("kv-cache").is_none(), "a refused field gives no value");
    }

    #[test]
    fn the_fields_each_alias_reads_its_value_from_are_said_by_alias() {
        let registry = registry();
        let row = registry.get("llama-server").row();
        let aliases = aliases();
        let fields = FieldsToValues::new(&aliases, E, row).fields_by_alias();
        assert_eq!(fields.get("context"), Some(&json!(["CTX_SIZE"])));
        assert_eq!(fields.get("kv-cache"), Some(&json!(["CACHE_TYPE_K", "CACHE_TYPE_V"])), "the pair is one value in two fields");
        assert_eq!(
            fields.get("layers"),
            Some(&json!(["N_CPU_MOE"])),
            "the expert pair splits its carrier between its two aliases"
        );
        assert_eq!(fields.get("all-experts"), Some(&json!(["CPU_MOE"])));
        assert_eq!(fields.get("lora"), None, "an alias whose value no field of the engine keeps is absent, not an empty list");
        assert!(FieldsToValues::new(&aliases, "E9", row).fields_by_alias().is_empty(), "no alias has a command on another ID");
    }

    #[test]
    fn a_line_lays_the_service_part_the_commands_and_the_own_words_last() {
        let aliases = aliases();
        let given = values(json!({
            "kv-cache": "q8_0",
            "cont": false,
            "jinja": true,
            "template": "{% if a %}it's {{ b }}{% endif %}",
            "context": "4096",
        }));
        let caravan = no_caravan();
        let service = ServicePart {
            head: vec![LineUnit::of(LineSource::Service, words(&["--host", "127.0.0.1"]))],
            tail: Vec::new(),
            own: OwnPlace::Last(None),
        };
        let line = AliasLine::new(&aliases, E, &given, &caravan).words(&service, &words(&["--ctx-size", "1024"])).unwrap();
        assert_eq!(
            line.argv(),
            words(&[
                "--host",
                "127.0.0.1",
                "--ctx-size",
                "4096",
                "--cache-type-k",
                "q8_0",
                "--cache-type-v",
                "q8_0",
                "--jinja",
                "--chat-template",
                "{% if a %}it's {{ b }}{% endif %}",
                "--ctx-size",
                "1024",
            ]),
            "every {{v}} of one command takes the value, an empty «выкл» writes nothing, the own words come last and beat a command"
        );
        let sources: Vec<LineSource> = line.units().iter().map(|unit| unit.source.clone()).collect();
        assert_eq!(sources.first(), Some(&LineSource::Service));
        assert_eq!(sources.last(), Some(&LineSource::Own));
        assert!(
            line.shell_line().contains(r#"--chat-template '{% if a %}it'"'"'s {{ b }}{% endif %}'"#),
            "a word with spaces and a quote is one word of the shell line: {}",
            line.shell_line()
        );
        let marked = ServicePart { own: OwnPlace::Last(Some("--".into())), ..ServicePart::default() };
        let own =
            AliasLine::new(&aliases, E, &BuildValues::default(), &caravan).words(&marked, &words(&["--seed", "1"])).unwrap();
        assert_eq!(own.argv(), words(&["--", "--seed", "1"]), "the engine's mark stands in front of the own words");
        let by: Vec<(&str, Vec<String>)> = own.units().iter().map(|unit| (unit.source.word(), unit.words.clone())).collect();
        assert_eq!(
            by,
            [("service", words(&["--"])), ("own", words(&["--seed", "1"]))],
            "the mark the engine's word, only the words after it the operator's (the review's finding 5 on !1149)"
        );
    }

    /// Item 10 of the fixes of !1149 (#670): where a package's line says the own words itself (`{extra}`), the builder lays them and
    /// what the line says after them, once, and none of the own words it is handed. The part of the text says the operator's words
    /// alone `own`; the words of their group around them are the line's, `service`, as what follows them is (the reader's C on !1149).
    #[test]
    fn a_line_that_says_its_own_words_takes_none_from_the_builder() {
        let (aliases, given) = (aliases(), values(json!({"context": "4096"})));
        let laid = |text: &ServiceText, own: &[String]| {
            AliasLine::new(&aliases, E, &given, &no_caravan()).words(&text.part().unwrap(), own).unwrap()
        };
        let said = OwnPlace::Said { own: "--label a --label a 'two words'".to_string(), after: "--log-format json".to_string() };
        let text = ServiceText { head: "serve --port \"$PORT\"".to_string(), tail: "m.gguf --".to_string(), own: said };
        let own = words(&["--label", "a", "--label", "a", "two words"]);
        let line = laid(&text, &own);
        let mut expected = words(&["serve", "--port", "$PORT", "--ctx-size", "4096", "m.gguf", "--"]);
        expected.extend(own.iter().cloned().chain(words(&["--log-format", "json"])));
        assert_eq!(line.argv(), expected, "once, where the line says them, a flag said twice twice");
        let sources: Vec<&str> = line.units().iter().map(|unit| unit.source.word()).collect();
        assert_eq!(sources, ["service", "alias", "service", "own", "service"]);
        let silent =
            ServiceText { own: OwnPlace::Said { own: String::new(), after: "--log-format json".to_string() }, ..text.clone() };
        assert!(
            !laid(&silent, &own).argv().contains(&own[0]),
            "negative: a group that does not stand says none, nor the builder"
        );
        let last = ServiceText { own: OwnPlace::Last(None), ..text };
        assert!(laid(&last, &own).argv().ends_with(&own), "negative: a line that leaves them to the builder gets them last");
    }

    #[test]
    fn the_caravan_computes_its_four_values_and_only_the_word() {
        let aliases = aliases();
        let fields = config(json!({"DEVICE": "CUDA2,CUDA0", "PLACE_THREADS": "12"}));
        let line = |given: Value, zero_window: ZeroWindow, network: bool| {
            let caravan = CaravanValues::of(&fields, zero_window, network);
            let given = values(given);
            AliasLine::new(&aliases, E, &given, &caravan).words(&ServicePart::default(), &[]).unwrap().argv()
        };
        let (known, unknown) = (ZeroWindow::Model(Some(32768)), ZeroWindow::Model(None));
        assert_eq!(line(json!({"context": "0"}), known, false), words(&["--ctx-size", "32768", "--threads", "12"]));
        assert_eq!(line(json!({}), known, false), words(&["--ctx-size", "32768", "--threads", "12"]), "none is 0");
        assert_eq!(line(json!({"context": "0"}), unknown, false), words(&["--ctx-size", "0", "--threads", "12"]));
        assert_eq!(line(json!({}), unknown, false), words(&["--threads", "12"]), "no window known, none asked: no flag");
        assert_eq!(
            line(json!({"context": "0"}), ZeroWindow::AsSaid, false),
            words(&["--ctx-size", "0", "--threads", "12"]),
            "a launcher that reads its own window gets the word"
        );
        // Issue #651 step 4: Strata's launcher takes the model's window where its line names none and refuses `0`.
        for asked in [json!({"context": "0"}), json!({})] {
            assert_eq!(line(asked.clone(), ZeroWindow::Unsaid, false), words(&["--threads", "12"]), "{asked}: no window said");
        }
        assert_eq!(
            line(json!({"context": "8192"}), ZeroWindow::Unsaid, false),
            words(&["--ctx-size", "8192", "--threads", "12"]),
            "negative: a window of its own is said"
        );
        assert_eq!(line(json!({"threads": "4"}), unknown, false), words(&["--threads", "4"]), "the build's own threads win");
        assert_eq!(line(json!({"main-gpu": "2"}), unknown, false), words(&["--threads", "12", "--main-gpu", "0"]), "card 2 is 0");
        assert_eq!(
            line(json!({"load-mode": "mmap+mlock"}), unknown, true),
            words(&["--threads", "12", "--load-mode", "mlock"]),
            "a model read over the network is not mapped"
        );
        assert_eq!(line(json!({}), unknown, true), words(&["--threads", "12", "--load-mode", "none"]));
    }

    #[test]
    fn the_own_words_are_those_the_engine_takes() {
        let fields = config(json!({"EXTRA_ARGS": "--seed 7 --port 9 --host 0.0.0.0 'a b'"}));
        assert_eq!(
            OwnWords::of(&fields, true, true),
            words(&["--seed", "7", "a b"]),
            "llama.cpp keeps the caravan's --host and --port"
        );
        assert_eq!(OwnWords::of(&fields, true, false), words(&["--seed", "7", "--port", "9", "--host", "0.0.0.0", "a b"]));
        assert!(OwnWords::of(&fields, false, false).is_empty(), "an engine that takes no own words gets none");
    }

    fn script(exec: &str) -> String {
        [
            "#!/usr/bin/env bash",
            "export CUDA_DEVICE_ORDER=\"PCI_BUS_ID\"",
            "export CUDA_VISIBLE_DEVICES=\"1\"",
            "# BEGIN LLAMA COMMAND",
            exec,
            "# END LLAMA COMMAND",
        ]
        .join("\n")
    }

    #[test]
    fn the_line_of_before_is_read_from_its_start_script() {
        let old = OldLaunch::from_script(&script(
            r#"exec "$LLAMA_HOME/build/bin/llama-server" --host 127.0.0.1 --temp 0.7 --chat-template 'a b' "$@""#,
        ))
        .unwrap();
        assert_eq!(old.program.as_deref(), Some("$LLAMA_HOME/build/bin/llama-server"));
        assert_eq!(old.args, words(&["--host", "127.0.0.1", "--temp", "0.7", "--chat-template", "a b"]));
        assert!(old.passthrough);
        assert_eq!(old.env, [("CUDA_DEVICE_ORDER".into(), "PCI_BUS_ID".into()), ("CUDA_VISIBLE_DEVICES".into(), "1".into())]);
        let command = OldLaunch::from_script(&script(r#"exec bash $HOME/run.sh "$PORT" model.pack --kv q4_0"#)).unwrap();
        assert_eq!((command.program, command.passthrough), (None, false), "a launcher's line is all words");
        assert!(OldLaunch::from_script("__REFUSED__ MODEL_FILE is required").unwrap_err().contains("MODEL_FILE is required"));
        assert!(OldLaunch::from_script("#!/usr/bin/env bash\n").is_err(), "a script with no exec line is said");
    }

    /// The reader's A on !1149: the line of before holds its own words where its builder says it laid them, among the words of its
    /// `exec` line, its program counted; a place that does not fall within the line, or that holds no word, is no place.
    #[test]
    fn the_line_of_before_holds_the_own_words_where_its_builder_laid_them() {
        let old =
            OldLaunch::from_script(&script(r#"exec "$LLAMA_HOME/build/bin/llama-server" --temp 0.7 --seed 1 "$@""#)).unwrap();
        assert_eq!(old.own, None, "the script alone says no place: none is guessed");
        let at = |start: usize, len: usize| old.clone().with_own(Some(OwnRun { start, len })).own;
        assert_eq!(at(3, 2), Some(OwnRun { start: 2, len: 2 }), "the program is no word of the line here");
        assert_eq!(at(4, 2), None, "negative: past the line");
        assert_eq!(at(3, 0), None, "negative: no word");
        let command = OldLaunch::from_script(&script("exec serve --seed 1")).unwrap();
        assert_eq!(command.with_own(Some(OwnRun { start: 1, len: 2 })).own, Some(OwnRun { start: 1, len: 2 }), "all words");
    }

    fn launch(args: &[&str], env: &[(&str, &str)]) -> OldLaunch {
        OldLaunch {
            program: None,
            args: words(args),
            passthrough: false,
            env: env.iter().map(|(name, value)| ((*name).to_string(), (*value).to_string())).collect(),
            own: None,
        }
    }

    /// The line of `args` whose builder laid its own words at `start`, `len` of them.
    fn laid(args: &[&str], start: usize, len: usize) -> OldLaunch {
        launch(args, &[]).with_own(Some(OwnRun { start, len }))
    }

    fn line(units: &[(LineSource, &[&str])]) -> LaunchWords {
        let service = ServicePart {
            head: units
                .iter()
                .filter(|(source, _)| *source != LineSource::Own)
                .map(|(s, w)| LineUnit::of(s.clone(), words(w)))
                .collect(),
            tail: Vec::new(),
            own: OwnPlace::Last(None),
        };
        let own: Vec<String> =
            units.iter().filter(|(source, _)| *source == LineSource::Own).flat_map(|(_, w)| words(w)).collect();
        AliasLine::new(&[], E, &BuildValues::default(), &no_caravan()).words(&service, &own).unwrap()
    }

    #[test]
    fn flags_are_held_as_a_set_words_without_a_flag_by_their_place() {
        let aliases = aliases();
        let flags = AliasFlags::of(&aliases, E);
        let compare = LineComparison::new(&flags);
        let env = [("CUDA_VISIBLE_DEVICES", "1")];
        let args = ["run.sh", "$PORT", "--temp", "0.7", "--lora", "a.gguf", "--lora", "b.gguf", "--jinja", "--seed", "1"];
        let old = launch(&args, &env).with_own(Some(OwnRun { start: 9, len: 2 }));
        let same = line(&[
            (LineSource::Service, &["run.sh", "$PORT"]),
            (LineSource::Command("jinja".into()), &["--jinja"]),
            (LineSource::Command("lora".into()), &["--lora", "a.gguf"]),
            (LineSource::Command("lora".into()), &["--lora", "b.gguf"]),
            (LineSource::Command("temperature".into()), &["--temp", "0.7"]),
            (LineSource::Own, &["--seed", "1"]),
        ]);
        assert_eq!(compare.of(&old, &same, &old.env), [], "another order of flags is the same line");

        let other = line(&[
            (LineSource::Service, &["$PORT", "run.sh"]),
            (LineSource::Command("lora".into()), &["--lora", "b.gguf"]),
            (LineSource::Command("lora".into()), &["--lora", "a.gguf"]),
            (LineSource::Command("temperature".into()), &["--temp", "0.8"]),
            (LineSource::Command("cont".into()), &["--cont-batching"]),
            (LineSource::Own, &["--seed", "1"]),
        ]);
        let found = compare.of(&old, &other, &[("CUDA_VISIBLE_DEVICES".into(), "0".into())]);
        let said: Vec<String> = found.iter().map(Discrepancy::sentence).collect();
        assert_eq!(
            said,
            [
                "places: run.sh $PORT -> $PORT run.sh",
                "changed: --lora a.gguf -> --lora b.gguf",
                "changed: --lora b.gguf -> --lora a.gguf",
                "changed: --temp 0.7 -> --temp 0.8",
                "added: --cont-batching",
                "lost: --jinja",
                "env CUDA_VISIBLE_DEVICES: Some(\"1\") -> Some(\"0\")",
            ],
            "words without a flag by their place, a flag said twice in its order, each difference once"
        );
    }

    /// The review's group 4 of #651 step 3: a flag said at its launcher's own word (`LauncherDefault`) is the same as not said, in either
    /// line. Word for word without the defaults, and at another word the flag is said.
    #[test]
    fn a_flag_at_its_launcher_s_own_word_is_the_same_as_none() {
        let flags = AliasFlags::of(&aliases(), E);
        let defaults = [LauncherDefault { flag: "--temp", word: "auto" }];
        let compare = LineComparison::new(&flags).with_defaults(&defaults);
        let temperature = |word: &'static str| (LineSource::Command("temperature".into()), vec!["--temp", word]);
        let said = |units: Vec<(LineSource, Vec<&str>)>| {
            let mut all = vec![(LineSource::Service, vec!["run.sh"])];
            all.extend(units);
            all.push((LineSource::Command("jinja".into()), vec!["--jinja"]));
            let units: Vec<(LineSource, &[&str])> = all.iter().map(|(source, w)| (source.clone(), w.as_slice())).collect();
            line(&units)
        };
        let sentences = |found: Vec<Discrepancy>| found.iter().map(Discrepancy::sentence).collect::<Vec<_>>();
        let (auto, none) = (launch(&["run.sh", "--temp", "auto", "--jinja"], &[]), launch(&["run.sh", "--jinja"], &[]));
        assert_eq!(compare.of(&auto, &said(vec![]), &[]), [], "`auto` before, none now: the same line");
        assert_eq!(compare.of(&none, &said(vec![temperature("auto")]), &[]), [], "none before, `auto` now: the same");
        assert_eq!(compare.of(&auto, &said(vec![temperature("auto")]), &[]), [], "`auto` on both");
        let word_for_word = LineComparison::new(&flags).of(&auto, &said(vec![]), &[]);
        assert_eq!(sentences(word_for_word), ["lost: --temp auto"], "negative: word for word");
        let number = compare.of(&auto, &said(vec![temperature("0.7")]), &[]);
        assert_eq!(sentences(number), ["added: --temp 0.7"], "negative: another word is a word said");
        let other = launch(&["run.sh", "--temp", "0.7", "--jinja"], &[]);
        assert_eq!(sentences(compare.of(&other, &said(vec![]), &[])), ["lost: --temp 0.7"], "negative: lost at another word");
    }

    /// The own words of both lines are where their builders laid them: the same words, with the same words after them. A line of before
    /// whose builder said no place has none, and the own words of the line of values are held to none — never found by their text (the
    /// reader's A on !1149).
    #[test]
    fn the_own_words_must_be_the_same_and_the_last() {
        let flags = AliasFlags::of(&aliases(), E);
        let compare = LineComparison::new(&flags);
        let old = laid(&["--temp", "0.7", "--seed", "1"], 2, 2);
        let own = words(&["--seed", "1"]);
        let first = ServicePart {
            head: vec![
                LineUnit::of(LineSource::Own, own.clone()),
                LineUnit::of(LineSource::Command("temperature".into()), words(&["--temp", "0.7"])),
            ],
            ..ServicePart::default()
        };
        let early = AliasLine::new(&[], E, &BuildValues::default(), &no_caravan()).words(&first, &[]).unwrap();
        let found = compare.of(&old, &early, &[]);
        let before_temp = words(&["--seed", "1", "--temp", "0.7"]);
        assert_eq!(found, [Discrepancy::OwnWords { before: own.clone(), now: before_temp }], "{found:?}");
        let missing = line(&[(LineSource::Command("temperature".into()), &["--temp", "0.7"])]);
        let found = compare.of(&old, &missing, &[]);
        assert_eq!(found, [Discrepancy::OwnWords { before: own.clone(), now: Vec::new() }], "{found:?}");
        assert_eq!(found[0].json()["kind"], "own");
        let last = line(&[(LineSource::Command("temperature".into()), &["--temp", "0.7"]), (LineSource::Own, &["--seed", "1"])]);
        assert_eq!(compare.of(&old, &last, &[]), [], "the same words, last in both");
        // Without its builder's word the line of before has no own words: its words are words like any other, and the own words of the
        // line of values are held to none.
        let unsaid = launch(&["--temp", "0.7", "--seed", "1"], &[]);
        let found = compare.of(&unsaid, &last, &[]);
        let wanted = [Discrepancy::OwnWords { before: Vec::new(), now: own.clone() }, Discrepancy::Lost(own.clone())];
        assert_eq!(found, wanted, "negative: no place, none: {found:?}");
    }

    /// Item 10 of the fixes of !1149 (#670): a package's line says words after its own (`{extra}`). Where they stand before the same
    /// words the line of before said after them, the lines are the same; before other words, or with none after them where that line
    /// said some, they differ, and the difference says the own words and every word after them in each line (the reader's A on !1149).
    #[test]
    fn the_own_words_may_stand_before_the_words_the_line_of_before_said_after_them() {
        let flags = AliasFlags::of(&aliases(), E);
        let compare = LineComparison::new(&flags);
        let own = words(&["--label", "a"]);
        let said = |after: &[&str]| {
            LaunchWords::of(vec![
                LineUnit::of(LineSource::Service, words(&["serve"])),
                LineUnit::of(LineSource::Command("temperature".into()), words(&["--temp", "0.7"])),
                LineUnit::of(LineSource::Own, own.clone()),
                LineUnit::of(LineSource::Service, words(after)),
            ])
        };
        let old = laid(&["serve", "--temp", "0.7", "--label", "a", "--log-format", "json"], 3, 2);
        assert_eq!(compare.of(&old, &said(&["--log-format", "json"]), &[]), [], "the same line");
        let other = compare.of(&old, &said(&["--log-format", "text"]), &[]);
        let (json, text) = (words(&["--label", "a", "--log-format", "json"]), words(&["--label", "a", "--log-format", "text"]));
        assert!(other.contains(&Discrepancy::OwnWords { before: json.clone(), now: text }), "{other:?}");
        let last = laid(&["serve", "--temp", "0.7", "--log-format", "json", "--label", "a"], 5, 2);
        let found = compare.of(&last, &said(&["--log-format", "json"]), &[]);
        assert_eq!(found, [Discrepancy::OwnWords { before: own.clone(), now: json }], "they were last: {found:?}");
    }

    #[test]
    fn the_transitional_service_part_is_the_line_of_before_without_the_commands() {
        let aliases = aliases();
        let flags = AliasFlags::of(&aliases, E);
        let old = laid(
            &["run.sh", "$PORT", "--ctx-size", "4096", "--port-x", "1", "model.pack", "--temp", "0.7", "--", "--seed", "1"],
            9,
            3,
        );
        let service = old.transitional_service(&flags);
        let said = |units: &[LineUnit]| units.iter().map(|unit| unit.words.join(" ")).collect::<Vec<_>>();
        assert_eq!(said(&service.head), ["run.sh", "$PORT", "--port-x 1 model.pack"], "a flag no alias writes keeps its words");
        assert!(service.tail.is_empty());
        assert_eq!(service.own, OwnPlace::Last(Some("--".to_string())));
        let pack = launch(&["run.sh", "$PORT", "--ctx-size", "4096", "model.pack", "--temp", "0.7"], &[]);
        let service = pack.transitional_service(&flags);
        assert_eq!(said(&service.head), ["run.sh", "$PORT"]);
        assert_eq!(
            said(&service.tail),
            ["model.pack"],
            "a word after an alias's flag and its words is the launcher's pack, read last"
        );
        assert_eq!(service.own, OwnPlace::Last(None));
    }

    #[test]
    fn train_place_uses_real_command_and_visible_number_for_a_new_part() {
        let mut a = alias(
            "new",
            None,
            number(),
            AliasCommand::Placed {
                words: words(&["--base", "{v}"]),
                choices: None,
                places: BTreeMap::from([
                    ("card".into(), words(&["--new={card}", "{v}"])),
                    ("ram".into(), words(&["--cpu", "{layers}"])),
                    ("ssd".into(), vec![]),
                ]),
            },
        );
        a.part = AliasPart::read(Some(&json!({"masks":["layer*"]})), &a.template).unwrap();
        let records = [a];
        let car = CaravanValues::of(&config(json!({"DEVICE":"CUDA3,CUDA1"})), ZeroWindow::Unsaid, false);
        for (raw, want) in [
            (json!({"new":{"place":"card","card":1,"value":"12"}}), words(&["--new=1", "12"])),
            (json!({"new":{"place":"ram","value":"12","layers":40}}), words(&["--cpu", "40"])),
            (json!({"new":"12"}), words(&["--base", "12"])),
        ] {
            let given = values(raw.clone());
            assert_eq!(given.json(), raw);
            given.check(&records, E).unwrap();
            assert_eq!(AliasLine::new(&records, E, &given, &car).commands().unwrap()[0].words, want);
        }
        let bad = values(json!({"new":{"place":"ssd","value":"12"}}));
        assert!(bad.check(&records, E).unwrap_err().message.contains("ssd"));
        assert!(bad.check(&records, "E2").is_err());
    }

    #[test]
    fn train_place_budget_bounds_are_independent_of_the_alias_template() {
        let mut a = alias(
            "budget",
            Some(AliasRole::ExpertsInRamGib),
            number(),
            AliasCommand::Placed {
                words: words(&["--resident-budget-gib", "{v}"]),
                choices: None,
                places: BTreeMap::from([("ram".into(), words(&["--resident-budget-gib", "{v}"]))]),
            },
        );
        a.part = AliasPart::read(Some(&json!({"masks":["experts"],"unit":"ГиБ"})), &a.template).unwrap();
        for n in [0, 1, 28, 4096, 4097] {
            let given = values(json!({"budget":{"place":"ram","value":n}}));
            assert_eq!(given.check(std::slice::from_ref(&a), E).is_ok(), (1..=4096).contains(&n));
        }
    }
}
