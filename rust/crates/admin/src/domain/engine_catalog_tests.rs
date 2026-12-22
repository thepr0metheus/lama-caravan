#[cfg(test)]
mod cases {
    use super::super::*;
    use crate::domain::engine_icon::{ByAddress, IconGiven};
    use crate::domain::launch_sets::LaunchSets;
    use crate::domain::runner::RunnerDefaults;
    use crate::tests::CatalogBefore;
    use crate::web::access::{Access, RouteAccess};

    fn registry() -> RunnerRegistry {
        RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
    }

    #[test]
    fn catalog_labels_do_not_install_or_claim_an_integration() {
        let registry = registry();
        let mut doc = Document::new();
        let count = registry.all().count();
        let rows = EngineCatalog::list(&doc, &registry).unwrap();
        assert_eq!(rows["engines"].as_array().unwrap().len(), count);
        assert!(rows["engines"].as_array().unwrap().iter().all(|r| r["registered"] == true));
        let answer = EngineCatalog::put(
            &mut doc,
            &registry,
            &json!({"id": "vortex", "name": "Vortex", "registered": true}),
            IconGiven::Kept,
        )
        .unwrap();
        let custom = answer["engines"].as_array().unwrap().iter().find(|r| r["id"] == "vortex").unwrap();
        assert_eq!(custom["registered"], false);
        assert_eq!(custom["arguments"], false);
        assert_eq!(registry.all().count(), count);
        assert!(!registry.all().any(|r| r.row().id == "vortex"));
        EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "My Vortex"}), IconGiven::Kept).unwrap();
        assert_eq!(doc["engineCatalog"]["groups"]["vortex"]["id"], "vortex");
        assert_eq!(doc["engineCatalog"]["groups"]["vortex"]["name"], "My Vortex");
    }

    #[test]
    fn the_catalog_runner_and_model_mark_say_the_package_name() {
        let registry = registry();
        let doc = Document::new();
        let catalog = EngineCatalog::rows(&doc, &registry).unwrap();
        let runners = EngineCatalog::runner_rows(&doc, &registry);
        let marks = EngineCatalog::mark_rows(&doc, &registry).unwrap();
        for rows in [&catalog, runners.as_array().unwrap(), marks.as_array().unwrap()] {
            for id in ["moonshine", "transcribe", "whisper"] {
                let row = rows.iter().find(|row| row["id"] == id).unwrap();
                let name = &registry.catalog_facts(id).unwrap().name;
                assert!(name.said(), "{id}: its package names the runner");
                assert_eq!(row["words"]["name"], name.json(), "{id}: the row says exactly the package name");
                assert_eq!(row["labelKey"], "", "{id}: the old dictionary cannot supply a competing name");
            }
            let legacy = rows.iter().find(|row| row["id"] == "prism").unwrap();
            assert!(legacy.get("words").is_none(), "a package without words.name keeps its previous row");
            assert_eq!(legacy["labelKey"], "runnerPrism");
        }
    }

    /// #363: which runners take the operator's own words (EXTRA_ARGS) is said by each runner of itself, no longer by a list of ids in the
    /// catalog. The answer is the one the list gave: a llama.cpp config's runner, vLLM and both Strata runners — and no other.
    #[test]
    fn the_runners_that_take_extra_args_say_it_of_themselves() {
        let registry = registry();
        for runner in registry.all() {
            let id = runner.row().id;
            let before = runner.row().llama_config || ["vllm", "strata", "strata-ds"].contains(&id);
            assert_eq!(EngineCatalog::raw_args(&registry, id), before, "{id}");
        }
        assert!(EngineCatalog::raw_args(&registry, "vllm") && EngineCatalog::raw_args(&registry, "strata-ds"));
        assert!(!EngineCatalog::raw_args(&registry, "whisper") && !EngineCatalog::raw_args(&registry, "vortex"));
    }

    /// Issue #398 (finding 2 of plan #378): which start takes the operator's words is asked of the engine's runner wherever it lives — a
    /// package added by link's too. A fork of llama.cpp's start takes them, and a start line's where it says `{extra}`: their rows say
    /// so, and their carriers on /params apply — a field their runner reads, words their line takes. A package nothing starts documents
    /// its carriers only, as before.
    #[test]
    fn a_package_added_by_link_whose_start_takes_the_operator_s_words_says_so_and_its_carriers_apply() {
        let registry = registry();
        let mut doc = Document::new();
        let add = |doc: &mut Document, id: &str, package: &str| {
            let link = json!({"url": format!("https://example.org/{id}.git"), "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
            let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": package});
            let mut added = doc.get("addedEngines").cloned().unwrap_or_else(|| json!({}));
            added[id] = entry;
            doc.insert("addedEngines".to_string(), added);
        };
        add(&mut doc, "sierra-serve", crate::domain::runner::LINKED_SERVE);
        add(&mut doc, "sierra-fork", crate::domain::runner::LINKED_FORK);
        let rows = EngineCatalog::rows(&doc, &registry).unwrap();
        let arguments = |id: &str| rows.iter().find(|row| row["id"] == id).unwrap()["arguments"].clone();
        assert_eq!(arguments("sierra-serve"), json!(true), "its line says {{extra}}");
        assert_eq!(arguments("sierra-fork"), json!(true), "a fork of llama.cpp's start takes them, as llama.cpp's does");
        let (words, rest) = crate::domain::runner::LINKED_SERVE.split_once("[start]").unwrap();
        add(&mut doc, "sierra-serve", &format!("{words}[source.git]{}", rest.split_once("[source.git]").unwrap().1));
        let rows = EngineCatalog::rows(&doc, &registry).unwrap();
        assert_eq!(
            rows.iter().find(|row| row["id"] == "sierra-serve").unwrap()["arguments"],
            json!(false),
            "negative: nothing starts it"
        );
    }

    /// Issue #451: a package added by link says what its engine does on its row by the rule a package of the catalog's row says it by
    /// (`PackageFacts::say_jobs`): the vocabulary's words in the vocabulary's order, whatever order the package wrote them in — the order
    /// moonshine's row of the catalog says the same two jobs in. A package that says none says none.
    #[test]
    fn a_package_added_by_link_says_its_jobs_on_its_row_as_a_package_of_the_catalog_does() {
        let registry = registry();
        let mut doc = Document::new();
        let add = |doc: &mut Document, package: &str| {
            let link = json!({"url": "https://example.org/sierra-serve.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
            let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": package});
            doc.insert("addedEngines".to_string(), json!({"sierra-serve": entry}));
        };
        let said = |doc: &Document, id: &str| {
            let rows = EngineCatalog::rows(doc, &registry).unwrap();
            rows.iter().find(|row| row["id"] == id).unwrap()["jobs"].clone()
        };
        let backwards = crate::domain::runner::LINKED_SERVE.replace("jobs = [\"llm\"]", "jobs = [\"tts\", \"asr\"]");
        assert_ne!(backwards, crate::domain::runner::LINKED_SERVE, "the package's jobs, written against the vocabulary's order");
        add(&mut doc, &backwards);
        assert_eq!(said(&doc, "moonshine"), json!(["asr", "tts"]), "the catalog's row, in the vocabulary's order");
        assert_eq!(said(&doc, "sierra-serve"), said(&doc, "moonshine"), "the linked row, by the same rule");
        add(&mut doc, &crate::domain::runner::LINKED_SERVE.replace("jobs = [\"llm\"]\n", ""));
        assert_eq!(said(&doc, "sierra-serve"), json!([]), "negative: a package that says no job says none, and no guessed chat");
    }

    /// #306: an engine's row says what its package offers beside its own version, which the card says at the machines that lack it, and a
    /// frozen package's reason instead. Since #715 the caravan installs nothing: a version past the pin says no `installs`.
    #[test]
    fn a_row_says_the_versions_its_package_offers_beside_its_own() {
        let registry = registry();
        let rows = EngineCatalog::rows(&Document::new(), &registry).unwrap();
        let versions = |id: &str| rows.iter().find(|row| row["id"] == id).unwrap()["versions"].clone();
        assert_eq!(versions("strata"), json!({"from": "tags", "url": "https://github.com/Niko1221/Strata.git"}));
        assert_eq!(versions("strata-ds")["from"], "frozen", "negative: a frozen package offers no tag");
        assert!(versions("strata-ds")["why"].as_str().unwrap().contains("0.2.13.1"), "its reason, in its words");
        assert_eq!(versions("basalt")["newer"][0]["version"], "0.6.0");
        assert!(
            versions("basalt")["newer"][0].get("installs").is_none(),
            "negative: no word of what the caravan would install (#715)"
        );
        assert_eq!(versions("moonshine"), json!({"from": "newer", "newer": []}), "nothing named past the pin: nothing offered");
        assert_eq!(
            versions("whisper"),
            json!({"from": "newer", "newer": []}),
            "faster-whisper's pin is its newest: nothing offered"
        );
        let before = CatalogBefore::source_of("whisper")
            .registry(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() });
        let rows = EngineCatalog::rows(&Document::new(), &before).unwrap();
        let sourceless = rows.iter().find(|row| row["id"] == "whisper").unwrap();
        assert_eq!(sourceless["versions"], Value::Null, "a package that says no source offers nothing");
        let ollama = rows.iter().find(|row| row["id"] == "ollama").unwrap();
        assert!(ollama.get("versions").is_none(), "an engine next to the cells is the user's own, and says none of it");
    }

    #[test]
    fn every_registered_identity_is_protected_even_after_renaming() {
        let registry = registry();
        let mut doc = Document::new();
        EngineCatalog::put(&mut doc, &registry, &json!({"id": "llama-server", "name": "My llama"}), IconGiven::Kept).unwrap();
        for runner in registry.all() {
            let before = doc.clone();
            assert!(EngineCatalog::remove(&mut doc, &registry, runner.row().id).is_err());
            assert_eq!(doc, before);
        }
        assert_eq!(EngineCatalog::list(&doc, &registry).unwrap()["engines"][0]["registered"], true);
    }

    #[test]
    fn shared_order_survives_reopening_and_rejects_a_stale_or_partial_editor() {
        let registry = registry();
        let mut doc = Document::new();
        let read = EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "Vortex"}), IconGiven::Kept).unwrap();
        let mut ids: Vec<Value> = read["engines"].as_array().unwrap().iter().map(|row| row["id"].clone()).collect();
        ids.reverse();
        EngineCatalog::order(&mut doc, &registry, &json!(ids)).unwrap();
        let reopened: Document = serde_json::from_str(&serde_json::to_string(&doc).unwrap()).unwrap();
        let ordered = EngineCatalog::list(&reopened, &registry).unwrap();
        assert_eq!(ordered["engines"][0]["id"], "vortex");
        assert_eq!(ordered["engines"].as_array().unwrap().iter().map(|r| r["id"].clone()).collect::<Vec<_>>(), ids);
        for bad in [json!(ids[..ids.len() - 1]), json!(["vortex", "vortex"]), json!(["missing"]), Value::Null] {
            let before = doc.clone();
            assert!(EngineCatalog::order(&mut doc, &registry, &bad).is_err());
            assert_eq!(doc, before);
        }
    }

    #[test]
    fn removing_a_custom_group_preserves_the_operators_aliases_and_sets() {
        let registry = registry();
        let mut doc = Document::new();
        crate::tests::OwnerAliases::put(&mut doc, &registry);
        EngineCatalog::put(&mut doc, &registry, &json!({"id":"vortex","name":"Vortex"}), IconGiven::Kept).unwrap();
        doc.insert("launchSets".into(), json!({"s":{"id":"s","values":{"context":4096}}}));
        let before = doc.clone();
        EngineCatalog::remove(&mut doc, &registry, "vortex").unwrap();
        for key in ["paramEntries", "launchSets"] {
            assert_eq!(doc[key], before[key]);
        }
    }

    #[test]
    fn a_note_is_kept_by_the_permanent_id_and_said_only_when_there_is_one() {
        let registry = registry();
        let mut doc = Document::new();
        // A fresh catalog says no note: no key, not an empty text.
        let fresh = EngineCatalog::list(&doc, &registry).unwrap();
        assert!(fresh["engines"].as_array().unwrap().iter().all(|r| r.get("note").is_none()));
        // The owner's note on a registered integration and on a custom group, keyed by the Permanent ID.
        EngineCatalog::put(
            &mut doc,
            &registry,
            &json!({"id": "llama-server", "name": "My llama", "note": "Runs on the GPU\nand likes long context"}),
            IconGiven::Kept,
        )
        .unwrap();
        EngineCatalog::put(
            &mut doc,
            &registry,
            &json!({"id": "vortex", "name": "Vortex", "note": "A group of my own"}),
            IconGiven::Kept,
        )
        .unwrap();
        assert_eq!(doc["engineCatalog"]["groups"]["llama-server"]["note"], "Runs on the GPU\nand likes long context");
        let rows = EngineCatalog::list(&doc, &registry).unwrap();
        let llama = rows["engines"].as_array().unwrap().iter().find(|r| r["id"] == "llama-server").unwrap();
        let vortex = rows["engines"].as_array().unwrap().iter().find(|r| r["id"] == "vortex").unwrap();
        assert_eq!(llama["note"], "Runs on the GPU\nand likes long context");
        assert_eq!(vortex["note"], "A group of my own");
        // The mark rows join the same note by id; an engine without one keeps no key.
        let marks = EngineCatalog::mark_rows(&doc, &registry).unwrap();
        let marked = marks.as_array().unwrap().iter().find(|r| r["id"] == "llama-server").unwrap();
        assert_eq!(marked["note"], "Runs on the GPU\nand likes long context");
        assert!(marks.as_array().unwrap().iter().filter(|r| r["id"] != "llama-server").all(|r| r.get("note").is_none()));
        // A rename that states no note keeps it: the id is the home, not the name. Null states none either.
        EngineCatalog::put(&mut doc, &registry, &json!({"id": "llama-server", "name": "Renamed llama"}), IconGiven::Kept)
            .unwrap();
        assert_eq!(doc["engineCatalog"]["groups"]["llama-server"]["note"], "Runs on the GPU\nand likes long context");
        assert_eq!(doc["engineCatalog"]["groups"]["llama-server"]["name"], "Renamed llama");
        EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "Vortex", "note": Value::Null}), IconGiven::Kept)
            .unwrap();
        assert_eq!(doc["engineCatalog"]["groups"]["vortex"]["note"], "A group of my own");
        // A stated note replaces it; line ends are normalised and edges stripped, as every owner note.
        EngineCatalog::put(
            &mut doc,
            &registry,
            &json!({"id": "llama-server", "name": "Renamed llama", "note": "  new\r\nwords  "}),
            IconGiven::Kept,
        )
        .unwrap();
        assert_eq!(doc["engineCatalog"]["groups"]["llama-server"]["note"], "new\nwords");
        // An empty note takes it away: no key is left, not an empty text.
        EngineCatalog::put(
            &mut doc,
            &registry,
            &json!({"id": "llama-server", "name": "Renamed llama", "note": "   "}),
            IconGiven::Kept,
        )
        .unwrap();
        assert!(doc["engineCatalog"]["groups"]["llama-server"].get("note").is_none());
        let rows = EngineCatalog::list(&doc, &registry).unwrap();
        let llama = rows["engines"].as_array().unwrap().iter().find(|r| r["id"] == "llama-server").unwrap();
        assert!(llama.get("note").is_none());
    }

    /// Issue #143: InferSSD's card said «no description has been added» where an operator needs to know what it takes. Its own
    /// description rides, by its word, on both rows a page reads an engine's note from, beside the owner's note when he writes one.
    #[test]
    fn an_engine_s_own_description_rides_on_the_rows_its_note_is_read_from() {
        let registry = registry();
        let mut doc = Document::new();
        let find = |rows: &Value, id: &str| rows.as_array().unwrap().iter().find(|r| r["id"] == id).cloned().unwrap();
        let catalog = EngineCatalog::list(&doc, &registry).unwrap()["engines"].clone();
        let marks = EngineCatalog::mark_rows(&doc, &registry).unwrap();
        for rows in [&registry.registry_json(), &catalog, &marks] {
            assert_eq!(find(rows, "inferssd")["noteKey"], "runnerInferssdNote", "{rows}");
            assert!(find(rows, "inferssd").get("note").is_none(), "negative: its word is no note of the owner's");
            assert!(
                find(rows, "llama-server").get("noteKey").is_none(),
                "negative: an engine with none says no key, not an empty one"
            );
        }
        EngineCatalog::put(&mut doc, &registry, &json!({"id": "inferssd", "name": "InferSSD", "note": "Mine"}), IconGiven::Kept)
            .unwrap();
        EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "Vortex"}), IconGiven::Kept).unwrap();
        let catalog = EngineCatalog::list(&doc, &registry).unwrap()["engines"].clone();
        let marks = EngineCatalog::mark_rows(&doc, &registry).unwrap();
        for rows in [&catalog, &marks] {
            let inferssd = find(rows, "inferssd");
            assert_eq!((inferssd["note"].clone(), inferssd["noteKey"].clone()), (json!("Mine"), json!("runnerInferssdNote")));
        }
        assert!(
            find(&catalog, "vortex").get("noteKey").is_none(),
            "negative: a group of the owner's own has no description of a runner"
        );
    }

    #[test]
    fn icon_override_is_resolved_in_every_projection_and_clears_to_the_original() {
        let registry = registry();
        let mut doc = Document::new();
        let row = |rows: Value, id: &str| rows.as_array().unwrap().iter().find(|row| row["id"] == id).unwrap()["icon"].clone();
        let registered = registry.registry_json();
        let base = EngineCatalog::runner_rows(&doc, &registry);
        for runner in registry.all() {
            assert_eq!(row(base.clone(), runner.row().id), row(registered.clone(), runner.row().id), "{}", runner.row().id);
        }
        let original = row(base, "whisper");
        let chosen = IconGiven::Chosen(EngineIcon::emoji("🧪").unwrap());
        EngineCatalog::put(&mut doc, &registry, &json!({"id":"whisper","name":"Whisper"}), chosen).unwrap();
        for rows in [
            EngineCatalog::runner_rows(&doc, &registry),
            EngineCatalog::mark_rows(&doc, &registry).unwrap(),
            json!(EngineCatalog::rows(&doc, &registry).unwrap()),
        ] {
            assert_eq!(row(rows, "whisper"), "🧪");
        }
        EngineCatalog::put(&mut doc, &registry, &json!({"id":"whisper","name":"Whisper renamed"}), IconGiven::Kept).unwrap();
        assert_eq!(row(EngineCatalog::runner_rows(&doc, &registry), "whisper"), "🧪");
        EngineCatalog::put(&mut doc, &registry, &json!({"id":"whisper","name":"Whisper renamed"}), IconGiven::Cleared).unwrap();
        assert_eq!(row(EngineCatalog::runner_rows(&doc, &registry), "whisper"), original);
    }

    /// #723: what an address points at is fetched and made to size before the write is even begun, so a body whose icon is refused
    /// never reaches it. The catalog and the icons stay as they were, and nothing of an address the person wrote is kept.
    #[test]
    fn an_icon_refused_before_the_write_leaves_the_state_as_it_was() {
        let registry = registry();
        let mut doc = Document::new();
        EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "Vortex"}), IconGiven::Kept).unwrap();
        let mark = IconGiven::Chosen(EngineIcon::emoji("🧪").unwrap());
        EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "Vortex"}), mark).unwrap();
        let (catalog, icons) = (doc["engineCatalog"].clone(), doc["engineIcons"].clone());
        let (http, clock) = (plumbing::HttpClient::new(), crate::tests::HandClock::at(0));
        // Every one of these is refused before a socket is opened, so none of them knocks on the network.
        for asked in [
            json!({"icon": {"url": "ftp://example.org/logo.png"}}),
            json!({"icon": {"url": "https://user:password@example.org/logo.png"}}),
            json!({"icon": {"url": "https://example.org:0/logo.png"}}),
            json!({"icon": {"url": ""}}),
            json!({"icon": "🙂🙂"}),
        ] {
            let read = IconGiven::of(&asked, &http, clock.as_ref(), ByAddress::Editor);
            assert!(read.is_err(), "{asked} is refused");
        }
        assert_eq!(doc["engineCatalog"], catalog, "no name was written");
        assert_eq!(doc["engineIcons"], icons, "no icon was written");
        assert!(!format!("{doc:?}").contains("example.org"), "and no address that was asked is kept");
    }

    #[test]
    fn a_note_refuses_what_is_not_text_or_too_long_and_a_malformed_one_is_not_overwritten() {
        let registry = registry();
        let mut doc = Document::new();
        let long = "x".repeat(ModelNotes::LIMIT + 1);
        for bad in [json!(1), json!(["a"]), json!({"a": 1}), json!(long)] {
            let before = doc.clone();
            assert!(
                EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "Vortex", "note": bad}), IconGiven::Kept)
                    .is_err()
            );
            assert_eq!(doc, before);
        }
        // A stored note that is not cleaned text refuses the reading, and no write overwrites it.
        for malformed in [json!(""), json!("  padded  "), json!("a\rb"), json!(1), json!("x".repeat(ModelNotes::LIMIT + 1))] {
            let mut doc = Document::new();
            doc.insert(
                "engineCatalog".into(),
                json!({"groups": {"vortex": {"id": "vortex", "name": "Vortex", "note": malformed}}, "order": []}),
            );
            let before = doc.clone();
            assert!(EngineCatalog::list(&doc, &registry).is_err());
            assert!(EngineCatalog::mark_rows(&doc, &registry).is_err());
            assert!(
                EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "Vortex"}), IconGiven::Kept).is_err()
            );
            assert_eq!(doc, before);
        }
    }

    #[test]
    fn malformed_catalog_is_not_overwritten_and_viewers_cannot_write() {
        let registry = registry();
        for malformed in [
            json!([]),
            json!({"groups": [], "order": []}),
            json!({"groups": {}, "order": ["x", "x"]}),
            json!({"groups": {}, "order": [], "futureVersion": 2}),
        ] {
            let mut doc = Document::new();
            doc.insert("engineCatalog".into(), malformed);
            let before = doc.clone();
            assert!(EngineCatalog::list(&doc, &registry).is_err());
            assert!(EngineCatalog::put(&mut doc, &registry, &json!({"id": "test", "name": "Test"}), IconGiven::Kept).is_err());
            assert_eq!(doc, before);
        }
        assert!(RouteAccess::viewer_may("GET", "/api/engine-catalog"));
        for path in ["/api/engine-catalog/put", "/api/engine-catalog/remove", "/api/engine-catalog/order"] {
            assert_eq!(RouteAccess::kind("POST", path), Access::Session);
            assert!(!RouteAccess::viewer_may("POST", path));
        }
    }

    #[test]
    fn removing_a_group_removes_its_old_binding_without_changing_aliases() {
        let registry = registry();
        let mut doc = Document::new();
        EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "Vortex"}), IconGiven::Kept).unwrap();
        crate::tests::OwnerAliases::put(&mut doc, &registry);
        doc.insert(
            "paramBindings".into(),
            json!({"context:vortex": {"meaning": "context", "runner": "vortex", "args": ["--context", "{v}"]}}),
        );
        let entries = doc["paramEntries"].clone();
        let list = LaunchSets::list(&doc, &registry).unwrap();
        assert!(list.get("meanings").is_none() && list.get("entries").is_none());
        EngineCatalog::remove(&mut doc, &registry, "vortex").unwrap();
        assert!(doc["paramBindings"].as_object().unwrap().is_empty(), "the group's legacy carrier went with the group");
        assert_eq!(doc["paramEntries"], entries);
    }

    /// The board's list of engines answers with the number of comments of each engine (#339), and the rows the dictionary reads —
    /// `rows`, what the launch sets and the model marks go through — are drawn without paying for a reading of comments.
    #[test]
    fn the_list_says_the_comments_and_the_dictionary_rows_do_not_read_them() {
        let registry = registry();
        let mut doc = Document::new();
        doc.insert(
            "comments".into(),
            json!({"engine": {"llama-server": [{"id": "cmt-00000001", "author": "alice", "createdAt": 1, "text": "ok", "pinned": false}]}}),
        );
        let list = EngineCatalog::list(&doc, &registry).unwrap();
        let engines = list["engines"].as_array().unwrap();
        let llama = engines.iter().find(|row| row["id"] == "llama-server").unwrap();
        assert_eq!(llama["comments"], json!(1), "an engine with a comment says one");
        assert!(
            engines.iter().any(|row| row["comments"] == json!(0)),
            "an engine without comments says nought, and the key is on its row"
        );
        let rows = EngineCatalog::rows(&doc, &registry).unwrap();
        assert!(
            rows.iter().all(|row| row.get("comments").is_none()),
            "a row the dictionary reads is not drawn with a reading of comments: {rows:?}"
        );
    }

    /// Issue #452: /models and the machine's page draw a model's engine marks and their toggles by the rows `mark_rows` gives
    /// (/api/model-notes `runners`), keep only the marks those rows name (static/js/model-engines.js), and tell a folder's job by their
    /// `jobs`. An engine added by link that a runner starts — a fork of llama.cpp, a package with its start line — has its row there as
    /// it has one among the form's rows: after the program's, in its own words, with the jobs its package says and the same icon. A
    /// package that starts nothing is no engine to mark, and an engine taken away leaves no row.
    #[test]
    fn an_engine_added_by_link_has_its_mark_row_in_its_own_words() {
        let registry = registry();
        let mut doc = Document::new();
        let entry = |id: &str, package: &str| {
            let link = json!({"url": format!("https://example.org/{id}.git"), "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
            json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": package})
        };
        let serve = crate::domain::runner::LINKED_SERVE;
        let embeds = serve.replace("jobs = [\"llm\"]", "jobs = [\"embed\"]");
        let (words, rest) = serve.split_once("[start]").unwrap();
        let still =
            format!("{words}[source.git]{}", rest.split_once("[source.git]").unwrap().1).replace("sierra-serve", "sierra-still");
        doc.insert(
            "addedEngines".into(),
            json!({
                "sierra-fork": entry("sierra-fork", crate::domain::runner::LINKED_FORK),
                "sierra-serve": entry("sierra-serve", &embeds),
                "sierra-still": entry("sierra-still", &still),
            }),
        );
        let read = EngineAdds::linked(&doc, &registry).unwrap();
        assert!(
            read.get("sierra-still").unwrap().reading.is_ok(),
            "the package that starts nothing reads: {:?}",
            read.get("sierra-still")
        );
        let marks = EngineCatalog::mark_rows(&doc, &registry).unwrap();
        let rows = marks.as_array().unwrap();
        let ids: Vec<&str> = rows.iter().filter_map(|row| row["id"].as_str()).collect();
        assert_eq!(ids.first(), Some(&"llama-server"), "the program's rows first: {ids:?}");
        assert_eq!(ids[ids.len() - 2..], ["sierra-fork", "sierra-serve"], "the engines added by link last, in the data's order");
        let form = EngineCatalog::runner_rows(&doc, &registry);
        for (id, name, jobs) in
            [("sierra-fork", "Sierra fork", json!(["llm"])), ("sierra-serve", "Sierra serve", json!(["embed"]))]
        {
            let mark = rows.iter().find(|row| row["id"] == id).unwrap();
            assert_eq!((&mark["words"]["name"]["en"], &mark["jobs"]), (&json!(name), &jobs), "{id}: its own words and jobs");
            let drawn = form.as_array().unwrap().iter().find(|row| row["id"] == id).unwrap();
            assert_eq!(mark["icon"], drawn["icon"], "{id}: the icon of its row in the form");
        }
        assert!(!ids.contains(&"sierra-still"), "negative: a package that starts nothing is no engine to mark");
        doc.insert("addedEngines".into(), json!({}));
        EngineAdds::linked(&doc, &registry).unwrap();
        let left = EngineCatalog::mark_rows(&doc, &registry).unwrap();
        assert!(
            left.as_array().unwrap().iter().all(|row| !row["id"].as_str().unwrap().starts_with("sierra-")),
            "negative: taken away, no row left"
        );
    }
}
