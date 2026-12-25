//! The move of the ready aliases onto `u-<uuid>` IDs (#651 step 7): every ID, every value that names one, the copy, the journal, a second
//! start, and what still reads an alias by the key the dictionary gave it (`AliasMeaning`).

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod cases {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

    use super::super::{
        AliasIdMint, AliasIdsMove, AliasMeaning, Aliases, AliasesLang, AliasesMove, FieldsToValues, ReadyAliasesTable,
    };
    use crate::app::App;
    use crate::domain::assembly::AssemblyFields;
    use crate::domain::build_fields::BuildFields;
    use crate::domain::engine_ids::EngineIds;
    use crate::domain::param_favorites::ParamFavorites;
    use crate::fleet::server_cells::RunMeasure;
    use crate::store::base::Document;
    use crate::tests::{TestApp, TestFolder};
    use rules::AliasRole;
    use serde_json::{Map, Value, json};
    use std::collections::BTreeMap;

    /// What a caravan of before the move holds, and every kind of value that names an alias by its ID.
    struct OldCaravan;

    impl OldCaravan {
        /// A ready alias with no role and a field pair the frozen table knows on llama.cpp: its old ID is all its meaning.
        const PLAIN: &'static str = "temperature";

        /// A document with the dictionary of before #648 migrated as a caravan of before this move has it: the 96 aliases keep their keys.
        fn document(app: &App) -> Document {
            let table = ReadyAliasesTable::get().unwrap();
            let entries: Map<String, Value> = table
                .aliases()
                .iter()
                .filter(|row| row.key != "all-experts-in-ram")
                .map(|row| {
                    (
                        row.key.clone(),
                        json!({"id": row.key, "group": row.group, "kind": row.template.json(), "memory": true, "carriers": {}}),
                    )
                })
                .collect();
            let mut doc = Document::new();
            doc.insert("paramEntries".into(), Value::Object(entries));
            AliasesMove::migrate(&mut doc, &app.runners, AliasesLang::Ru, &app.alias_ids).unwrap();
            doc.insert("paramFavorites".into(), json!(["context", "cache-ram", Self::PLAIN]));
            doc.insert("favFields".into(), json!(["CTX_SIZE", "TEMPERATURE"]));
            doc.insert(
                "launchSets".into(),
                json!({
                    "s-1": {"id": "s-1", "name": "Long", "source": "owner", "values": {"context": 32768, "temperature": 0.2}},
                    "s-maker-1": {"id": "s-maker-1", "name": "m", "source": "maker", "model": "m", "edited": false,
                                  "values": {"temperature": 0.3, "top-p": 0.9}, "seed": {"temperature": 0.3, "top-p": 0.9}},
                }),
            );
            doc.insert(
                "topology".into(),
                json!({"serverSlots": {
                    "c1": {"hostId": "h", "values": {"context": "4096", "parallel": "2", "thinking": false}, "config": {"RUNNER": "llama-server"}},
                    "c2": {"hostId": "h", "config": {"RUNNER": "llama-server", "TEMPERATURE": "0.7", "roleWords": {"context": "8"}}},
                }}),
            );
            doc.insert(
                "agentDrafts".into(),
                json!({"d1": {"id": "d1", "setId": "s-1", "values": {"context": "2048"}, "fields": {"CTX_SIZE": "2048"}}}),
            );
            doc.insert(
                "runnerPresetsRetired".into(),
                json!({"at": "t", "presets": {"llama-server": {"fast": {"CTX_SIZE": "1024"}}}, "unread": 0}),
            );
            doc
        }

        /// Every string in `value`, keys included, that is one of `olds`, with where it stands.
        fn left(value: &Value, olds: &[String], at: &str, found: &mut Vec<String>) {
            match value {
                Value::String(word) if olds.contains(word) => found.push(format!("{at} = {word}")),
                Value::Array(list) => {
                    list.iter().enumerate().for_each(|(n, one)| Self::left(one, olds, &format!("{at}[{n}]"), found))
                }
                Value::Object(map) => {
                    for (key, one) in map {
                        let here = format!("{at}/{key}");
                        if olds.contains(key) {
                            found.push(here.clone());
                        }
                        Self::left(one, olds, &here, found);
                    }
                }
                _ => {}
            }
        }
    }

    /// Where an old ID may stay in a document: a role (`role`, `roleWords`) is the key the ID was and still is, and the history of what was
    /// retired is what it was.
    fn stays(place: &str) -> bool {
        place.split(" = ").next().unwrap_or("").ends_with("/role")
            || place.contains("/roleWords")
            || place.starts_with("/runnerPresetsRetired")
            || place.starts_with("/aliasIdsMoved")
    }

    #[test]
    fn every_old_id_is_new_and_every_value_that_named_one_follows() {
        let folder = TestFolder::new("alias-ids-move");
        let app = TestApp::over(&folder.path, &[]);
        let mut doc = OldCaravan::document(&app);
        let before = doc.clone();
        let olds: Vec<String> = Aliases::rows(&doc, &app.runners)
            .unwrap()
            .0
            .into_iter()
            .map(|rec| rec.id)
            .filter(|id| !id.starts_with("u-"))
            .collect();
        assert!(olds.len() >= 90, "the ready aliases keep their keys: {}", olds.len());

        let moves = AliasIdsMove::apply(&mut doc, &app.alias_ids, &|_, _| {}).unwrap();
        let renamed: BTreeMap<&str, &str> = moves.iter().map(|(old, new)| (old.as_str(), new.as_str())).collect();
        assert_eq!(renamed.len(), olds.len());

        // No alias keeps an ID without `u-`, and each row says its own.
        for (id, row) in doc["paramEntries"].as_object().unwrap() {
            assert!(id.starts_with("u-"), "{id}");
            assert_eq!(row["id"], json!(id));
        }
        // Everything else of a row is what it was: its role, its template, its commands.
        for (old, new) in &moves {
            let (was, now) = (&before["paramEntries"][old], &doc["paramEntries"][new]);
            for key in ["name", "comment", "group", "place", "role", "template", "commands"] {
                assert_eq!(was[key], now[key], "{old}: {key}");
            }
        }
        // The values of the five places say the same under the new IDs, in the same order.
        let new = |old: &str| renamed[old];
        assert_eq!(doc["paramFavorites"], json!([new("context"), new("cache-ram"), new("temperature")]));
        assert_eq!(doc["launchSets"]["s-1"]["values"], json!({new("context"): 32768, new("temperature"): 0.2}),);
        assert_eq!(doc["launchSets"]["s-maker-1"]["values"], doc["launchSets"]["s-maker-1"]["seed"]);
        assert_eq!(
            doc["topology"]["serverSlots"]["c1"]["values"],
            json!({new("context"): "4096", new("parallel"): "2", new("thinking"): false})
        );
        assert_eq!(doc["agentDrafts"]["d1"]["values"], json!({new("context"): "2048"}));
        assert_eq!(
            doc["topology"]["serverSlots"]["c1"]["values"].as_object().unwrap().keys().next().unwrap(),
            new("context"),
            "the order of a build's values stays"
        );
        // The journal: new ID → old ID, for each of them.
        for (old, new) in &moves {
            assert_eq!(doc["aliasIdsMoved"][new], json!(old));
        }
        // Where an old ID is left in the document, it is a role or history.
        let mut left = Vec::new();
        OldCaravan::left(&Value::Object(doc.clone()), &olds, "", &mut left);
        let left: Vec<&String> = left.iter().filter(|place| !stays(place)).collect();
        assert!(left.is_empty(), "an old ID is left outside roles and history: {left:?}");

        // A second start finds nothing waiting and changes nothing.
        let once = doc.clone();
        assert!(AliasIdsMove::apply(&mut doc, &app.alias_ids, &|_, _| {}).unwrap().is_empty());
        assert_eq!(doc, once);
    }

    #[test]
    fn the_move_keeps_a_copy_of_the_file_says_what_it_did_and_runs_once() {
        let folder = TestFolder::new("alias-ids-run");
        let app = TestApp::over(&folder.path, &[]);
        let doc = OldCaravan::document(&app);
        app.admin.saving(|stored| *stored = doc.clone());
        app.admin.save().unwrap();
        let path = app.admin.store().path().to_path_buf();
        let on_disk = std::fs::read(&path).unwrap();

        let done = AliasIdsMove::run(&app.admin, &app.alias_ids, "20261214-120000", &|_, _| {}).unwrap().unwrap();
        let said = AliasIdsMove::said(&done);
        assert!(said.contains("context → u-"), "{said}");
        let copy =
            path.with_file_name(format!("{}.bak-before-alias-ids-20261214-120000", path.file_name().unwrap().to_string_lossy()));
        assert_eq!(std::fs::read(&copy).unwrap(), on_disk, "the copy holds the file as it was");
        let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert!(saved["paramEntries"].as_object().unwrap().keys().all(|id| id.starts_with("u-")));
        assert_eq!(saved["aliasIdsMoved"].as_object().unwrap().len(), done["moves"].as_array().unwrap().len());

        // The next start: nothing waits, nothing is written, no second copy.
        let again = AliasIdsMove::run(&app.admin, &app.alias_ids, "20261214-120001", &|_, _| {}).unwrap();
        assert!(again.is_none());
        assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap(), saved);
        assert!(
            !path
                .with_file_name(format!("{}.bak-before-alias-ids-20261214-120001", path.file_name().unwrap().to_string_lossy()))
                .exists()
        );
    }

    #[test]
    fn a_document_whose_aliases_wait_for_their_own_move_waits() {
        let mut doc = Document::new();
        doc.insert(
            "paramEntries".into(),
            json!({"context": {"id": "context", "group": "tabContext", "kind": {"type": "integer"}}}),
        );
        assert!(!AliasIdsMove::pending(&doc), "a row of the old shape is the move of the aliases first");
        let mint = AliasIdMint::sequential();
        assert!(AliasIdsMove::apply(&mut doc, &mint, &|_, _| {}).unwrap().is_empty());
        assert_eq!(doc["paramEntries"]["context"]["id"], json!("context"));
    }

    /// What each reader that still names a build's fields by an alias's old meaning answers for an alias with no role, before and after.
    #[test]
    fn every_reader_of_an_old_meaning_answers_the_same_for_an_alias_with_no_role() {
        let folder = TestFolder::new("alias-ids-readers");
        let app = TestApp::over(&folder.path, &[]);
        let mut doc = OldCaravan::document(&app);
        doc.shift_remove("paramFavorites");
        let engine_id = EngineIds::first_of_engine(&doc, &app.runners, "llama-server").unwrap().unwrap().number;
        let readers = |doc: &Document, id: &str| {
            let (records, _) = Aliases::rows(doc, &app.runners).unwrap();
            let config: BuildFields = BuildFields::of_value(&json!({"TEMPERATURE": "0.7", "CTX_SIZE": "8192"}));
            let row = app.runners.get("llama-server").row();
            let translated = FieldsToValues::new(&records, &engine_id, row).translate(&config);
            let by_meaning: BTreeMap<String, String> = translated
                .values
                .json()
                .as_object()
                .unwrap()
                .iter()
                .map(|(id, value)| (AliasMeaning::in_doc(doc, id).to_string(), value.to_string()))
                .collect();
            let record = records.iter().find(|rec| rec.id == id);
            let held = Aliases::holders(doc, &app.runners, id, record).0;
            let starred: Vec<String> = ParamFavorites::fields(doc, &app.runners);
            let mut replaced = doc.clone();
            ParamFavorites::replace_fields(&mut replaced, &app.runners, &["TEMPERATURE".to_string()]);
            let by_replace: Vec<String> = ParamFavorites::list(&replaced, &app.runners)
                .iter()
                .map(|id| AliasMeaning::in_doc(&replaced, id).to_string())
                .collect();
            (by_meaning, translated.refused, held, starred, by_replace, ParamFavorites::list(doc, &app.runners).len())
        };

        let before = readers(&doc, "temperature");
        assert!(AliasRole::from_id("temperature").is_none(), "the alias must hold no role for this test to prove the bridge");
        assert_eq!(before.0.get("temperature").map(String::as_str), Some("\"0.7\""), "{:?}", before.0);
        assert_eq!(before.2, vec!["c2".to_string()], "the build that says the field holds the alias");
        assert_eq!(before.3, vec!["CTX_SIZE".to_string(), "TEMPERATURE".to_string()]);

        let moves = AliasIdsMove::apply(&mut doc, &app.alias_ids, &|_, _| {}).unwrap();
        let new_plain = &moves.iter().find(|(old, _)| old == "temperature").unwrap().1;
        let after = readers(&doc, new_plain);
        assert_eq!(after, before, "the same answers by meaning, under the new ID");
        assert_eq!(AliasMeaning::alias_of(&doc, "temperature").as_deref(), Some(new_plain.as_str()));
    }

    #[test]
    fn the_meaning_of_an_alias_is_its_role_then_its_old_id_then_its_id() {
        assert_eq!(AliasMeaning::of("u-1", Some(AliasRole::Context), Some("other")), AliasRole::Context.id());
        assert_eq!(AliasMeaning::of("u-1", None, Some("temperature")), "temperature");
        assert_eq!(AliasMeaning::of("u-1", None, None), "u-1");
    }

    /// A run measured for a build stays that build's: its print weighs by the build's values, which name aliases by ID.
    #[test]
    fn a_run_measured_before_the_move_is_still_the_builds_after_it() {
        let folder = TestFolder::new("alias-ids-measured");
        let app = TestApp::over(&folder.path, &[]);
        let fields = AssemblyFields::read(&app.runners).unwrap();
        let plain = json!({"hostId": "foxtrot", "config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "CTX_SIZE": "4096", "DEVICE": "CUDA0"},
            "lastRun": {"at": 1000, "healthSeconds": 20.5, "vramMiB": [{"card": 0, "mib": 9000}], "ramMiB": 4096, "of": "7cb1e2785ce707ec"}});
        // The build as the move onto values left it: the same run, printed by the values it has.
        let mut slot = plain.clone();
        slot["values"] = json!({"context": "4096"});
        RunMeasure::carried(&fields, &mut slot, &plain);
        assert_eq!(RunMeasure::of(&fields, &slot)["state"], "measured");
        let mut doc = OldCaravan::document(&app);
        doc["topology"]["serverSlots"]["c3"] = slot;

        let mut uncarried = doc.clone();
        AliasIdsMove::apply(&mut uncarried, &app.alias_ids, &|_, _| {}).unwrap();
        assert_eq!(
            RunMeasure::of(&fields, &uncarried["topology"]["serverSlots"]["c3"])["state"],
            "stale",
            "the print names the old ID"
        );

        AliasIdsMove::apply(&mut doc, &app.alias_ids, &|slot, before| RunMeasure::carried(&fields, slot, before)).unwrap();
        let moved = &doc["topology"]["serverSlots"]["c3"];
        assert_eq!(RunMeasure::of(&fields, moved)["state"], "measured");
        assert_eq!(moved["lastRun"]["at"], json!(1000), "the run itself is what it was");
    }
}
