//! Tests for Step 2 of issue #648: new alias record (`name`, mandatory `comment`, `group`, `place`, `template`, `commands` by engine ID),
//! `AliasCommandRule` (multiple `{v}`, boolean with empty `off`, printable quotes/braces, per-engine reserved flags, duplicate-flag
//! warnings, space/control-char refusals), `AliasTemplate` (integer-only numbers, preserved float spelling, file extensions, list
//! choices), server-minted `u-<uuid>` IDs, unique names naming the holder ID, `move_alias`, `remove` refusals naming assemblies/sets,
//! `copyCommandsFrom` on `EngineIds::put`, and transitional `meanings` projection.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::{AliasCommandRule, AliasIdMint, AliasTemplate, Aliases};
use crate::domain::engine_ids::EngineIds;
use crate::domain::launch_sets::LaunchSets;
use crate::fleet::server_cells::ServerCells;
use crate::tests::{HandClock, TestApp, TestFolder};
use os::clock::SystemClock;
use serde_json::{Value, json};

#[test]
fn command_rule_covers_multiple_placeholders_switches_quotes_reserved_flags_warnings_and_spaces() {
    let folder = TestFolder::new("aliases-command-rule");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let llama_eid = app.admin.read(|doc| EngineIds::first_of_engine(doc, &app.runners, "llama-server").unwrap().unwrap().number);
    let vllm_eid = app.admin.read(|doc| EngineIds::first_of_engine(doc, &app.runners, "vllm").unwrap().unwrap().number);
    let strata_eid = app.admin.read(|doc| EngineIds::first_of_engine(doc, &app.runners, "strata").unwrap().unwrap().number);

    // 1. Multiple {v} in a List command (`--cache-type-k {v} --cache-type-v {v}`).
    let kv = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "name": "KV cache type",
                    "comment": "Quantization of K and V cache tensors.",
                    "group": "tabMemory",
                    "template": {"type": "list"},
                    "commands": {
                        &llama_eid: {"words": ["--cache-type-k", "{v}", "--cache-type-v", "{v}"], "choices": ["f16", "q8_0", "q4_0"]}
                    }
                }),
            )
        })
        .unwrap();
    assert_eq!(kv["id"], json!("u-00000000-0000-4000-8000-000000000001"));
    assert_eq!(kv["examples"][&llama_eid]["words"], json!(["--cache-type-k", "f16", "--cache-type-v", "f16"]));

    // 2. Boolean with printable JSON quotes/braces and empty `off` (`[]`).
    let thinking = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "name": "Thinking mode",
                    "comment": "Enable reasoning in chat template kwargs.",
                    "group": "tabChat",
                    "template": {"type": "boolean"},
                    "commands": {
                        &llama_eid: {"on": ["--chat-template-kwargs", "{\"enable_thinking\":true}"], "off": []}
                    }
                }),
            )
        })
        .unwrap();
    assert!(thinking["warnings"].as_array().unwrap().is_empty());
    assert_eq!(thinking["alias"]["commands"][&llama_eid]["off"], json!([]));

    // 3. Another alias using `--chat-template-kwargs` on the same engine ID produces a warning, NOT a save refusal.
    let kwargs = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "name": "Chat template kwargs",
                    "comment": "Extra JSON kwargs passed to chat template.",
                    "group": "tabChat",
                    "template": {"type": "text"},
                    "commands": {
                        &llama_eid: {"words": ["--chat-template-kwargs", "{v}"]}
                    }
                }),
            )
        })
        .unwrap();
    let warns = kwargs["warnings"].as_array().unwrap();
    assert_eq!(warns.len(), 1, "shared flag on same engineId warns: {warns:?}");
    assert_eq!(warns[0]["flag"], json!("--chat-template-kwargs"));
    assert_eq!(warns[0]["aliasId"], thinking["id"]);

    // When an assembly sets values on BOTH aliases that share a flag on the same engineId, conflict check refuses and names both.
    let conflict = app
        .admin
        .read(|doc| {
            let (rows, _) = Aliases::rows(doc, &app.runners).unwrap();
            Aliases::check_value_flag_conflicts(
                &rows,
                &llama_eid,
                &[thinking["id"].as_str().unwrap(), kwargs["id"].as_str().unwrap()],
            )
        })
        .unwrap_err();
    assert_eq!(conflict.status, 409);
    assert!(
        conflict.message.contains("Thinking mode") && conflict.message.contains("Chat template kwargs"),
        "{}",
        conflict.message
    );

    // 4. Per-engine reserved service flags are refused, whereas `--tensor-parallel-size` on vLLM and `--vram-reserve-mib` on Strata ARE allowed.
    for (eid, eng, bad_flag) in [
        (&llama_eid, "llama-server", "--port"),
        (&llama_eid, "llama-server", "--n-gpu-layers"),
        (&vllm_eid, "vllm", "--served-model-name"),
        (&strata_eid, "strata", "--strata-home"),
    ] {
        let err =
            AliasCommandRule::parse(&json!({"words": [bad_flag, "{v}"]}), &AliasTemplate::Text, &app.runners, eid, Some(eng))
                .unwrap_err();
        assert!(err.message.contains("reserved"), "{bad_flag}: {}", err.message);
    }
    assert!(
        AliasCommandRule::parse(
            &json!({"words": ["--tensor-parallel-size", "{v}"]}),
            &AliasTemplate::Number { integer: true, min: Some(1.0), max: Some(256.0), unit: None },
            &app.runners,
            &vllm_eid,
            Some("vllm"),
        )
        .is_ok()
    );
    assert!(
        AliasCommandRule::parse(
            &json!({"words": ["--vram-reserve-mib", "{v}"]}),
            &AliasTemplate::Number { integer: true, min: Some(0.0), max: None, unit: None },
            &app.runners,
            &strata_eid,
            Some("strata"),
        )
        .is_ok()
    );

    // 5. Word with a space or control character is refused; integer-only Number refuses 4096.5 and preserves "0.70" on float Number.
    let space_err = AliasCommandRule::parse(
        &json!({"words": ["--temp 0.7", "{v}"]}),
        &AliasTemplate::Text,
        &app.runners,
        &llama_eid,
        Some("llama-server"),
    )
    .unwrap_err();
    assert!(space_err.message.contains("spaces"), "{}", space_err.message);

    let int_tmpl = AliasTemplate::read(Some(&json!({"type": "number", "integer": true, "min": 1, "max": 65536}))).unwrap();
    assert!(int_tmpl.check_value(&json!("4096"), None).is_ok());
    assert!(int_tmpl.check_value(&json!("4096.5"), None).is_err());

    let float_tmpl = AliasTemplate::read(Some(&json!({"type": "number", "integer": false, "min": 0.0, "max": 2.0}))).unwrap();
    let float_cmd = AliasCommandRule::parse(
        &json!({"words": ["--temp", "{v}"]}),
        &float_tmpl,
        &app.runners,
        &llama_eid,
        Some("llama-server"),
    )
    .unwrap();
    assert!(float_tmpl.check_value(&json!("0.70"), None).is_ok());
    assert_eq!(float_cmd.render_words(&json!("0.70")).unwrap(), vec!["--temp", "0.70"]);
}

#[test]
fn id_mint_comment_bounds_unique_name_move_remove_and_copy_commands_from() {
    let folder = TestFolder::new("aliases-crud");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let e1 = app.admin.read(|doc| EngineIds::first_of_engine(doc, &app.runners, "llama-server").unwrap().unwrap().number);

    // Missing comment and comment > 4000 chars are refused.
    for bad_comment in [Value::Null, json!("   "), json!("x".repeat(4001))] {
        let err = app
            .admin
            .saving(|doc| {
                Aliases::put(
                    doc,
                    &app.runners,
                    &app.alias_ids,
                    &json!({
                        "name": "No comment",
                        "comment": bad_comment,
                        "group": "tabBasics",
                        "template": {"type": "boolean"},
                        "commands": {}
                    }),
                )
            })
            .unwrap_err();
        assert_eq!(err.status, 400, "{}", err.message);
    }

    // `put` with unknown `id` refuses 404 "no alias u-missing".
    let missing_id = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "id": "u-missing",
                    "name": "Ghost",
                    "comment": "Does not exist.",
                    "group": "tabBasics",
                    "template": {"type": "boolean"},
                    "commands": {}
                }),
            )
        })
        .unwrap_err();
    assert_eq!(missing_id.status, 404);
    assert_eq!(missing_id.message, "no alias u-missing");

    // Create 3 aliases in `tabBasics`: server mints `u-...` IDs, no `help`/`helpKey`/`helpField` in record.
    let make = |name: &str, flag: &str| {
        app.admin
            .saving(|doc| {
                Aliases::put(
                    doc,
                    &app.runners,
                    &app.alias_ids,
                    &json!({
                        "name": name,
                        "comment": format!("Controls {flag}."),
                        "group": "tabBasics",
                        "template": {"type": "number", "integer": true, "min": 1, "max": 8192},
                        "commands": {&e1: {"words": [flag, "{v}"]}}
                    }),
                )
            })
            .unwrap()
    };
    let a1 = make("Alpha", "--alpha");
    let a2 = make("Beta", "--beta");
    let a3 = make("Gamma", "--gamma");
    let id1 = a1["id"].as_str().unwrap().to_string();
    let id2 = a2["id"].as_str().unwrap().to_string();
    let id3 = a3["id"].as_str().unwrap().to_string();
    assert!(id1.starts_with("u-"));
    assert!(a1["alias"].get("help").is_none() && a1["alias"].get("helpKey").is_none() && a1["alias"].get("helpField").is_none());

    // Duplicate name is refused 409 naming the holder ID!
    let dup = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "name": "alpha",
                    "comment": "Duplicate attempt.",
                    "group": "tabChat",
                    "template": {"type": "boolean"},
                    "commands": {}
                }),
            )
        })
        .unwrap_err();
    assert_eq!(dup.status, 409);
    assert!(dup.message.contains(&id1), "refusal must name holder ID {id1}: {}", dup.message);

    // `move_alias`: drag Gamma before Alpha -> places in `tabBasics` become Gamma=1, Alpha=2, Beta=3.
    let moved = app
        .admin
        .saving(|doc| Aliases::move_alias(doc, &app.runners, &json!({"id": id3, "group": "tabBasics", "before": id1})))
        .unwrap();
    let ordered: Vec<(&str, i64)> =
        moved["aliases"].as_array().unwrap().iter().map(|r| (r["id"].as_str().unwrap(), r["place"].as_i64().unwrap())).collect();
    assert_eq!(ordered, vec![(id3.as_str(), 1), (id1.as_str(), 2), (id2.as_str(), 3)]);

    // `copyCommandsFrom` on `EngineIds::put`: without field -> empty commands; with field -> copies `e1` commands into all aliases.
    let empty_eid = app
        .admin
        .saving(|doc| EngineIds::put(doc, &app.runners, &json!({"name": "blank", "engine": "llama-server"})))
        .unwrap()["engineId"]["number"]
        .as_str()
        .unwrap()
        .to_string();
    let copied_eid = app
        .admin
        .saving(|doc| {
            EngineIds::put(doc, &app.runners, &json!({"name": "copied", "engine": "llama-server", "copyCommandsFrom": e1}))
        })
        .unwrap()["engineId"]["number"]
        .as_str()
        .unwrap()
        .to_string();
    let listed = app.admin.read(|doc| Aliases::list(doc, &app.runners)).unwrap();
    for row in listed["aliases"].as_array().unwrap() {
        assert!(row["commands"].get(&empty_eid).is_none(), "new engineId without copyCommandsFrom gets empty commands");
        assert_eq!(row["commands"][&copied_eid], row["commands"][&e1], "copyCommandsFrom copies command into every alias");
    }
    // An ID that lost its last command since the window offered it: a new one with none came of it, and no word of why (#772).
    let from_none = json!({"name": "of nothing", "engine": "llama-server", "copyCommandsFrom": empty_eid});
    let kept = app.admin.read(Clone::clone);
    let refused = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &from_none)).unwrap_err();
    let said = json!({"error": refused.message, "key": "engineIdNothingToCopy", "params": {"id": empty_eid}});
    assert_eq!((refused.status, refused.answer()), (409, said));
    assert_eq!(
        app.admin.read(|doc| EngineIds::preview(doc, &app.runners, &from_none)).unwrap_err(),
        refused,
        "and before the button"
    );
    assert_eq!(app.admin.read(Clone::clone), kept, "nothing written");

    let sets_view = app.admin.read(|doc| LaunchSets::list(doc, &app.runners)).unwrap();
    assert_eq!(sets_view["unread"], json!(0));
    assert!(sets_view.get("entries").is_none() && sets_view.get("meanings").is_none());
    for engine in listed["engineIds"].as_array().unwrap() {
        assert!(engine.get("aliasFields").is_none());
        assert!(engine.get("fromCommands").is_some() && engine.get("serviceFields").is_some());
    }

    // `remove`: alias with a value in an assembly (`slot.values` or `EXTRA_ARGS`) is refused 409 naming the assembly!
    ServerCells::of(&app)
        .fixture_on_engine(
            "box",
            "c22055",
            Some(&json!({"MODEL_FILE": "m/a.gguf", "EXTRA_ARGS": "--alpha 128"})),
            None,
            Some(&json!("Main 70B")),
            Some(&json!(e1)),
        )
        .unwrap();
    let in_use = app.admin.saving(|doc| Aliases::remove(doc, &app.runners, &json!({"id": id1}))).unwrap_err();
    assert_eq!(in_use.status, 409);
    assert!(in_use.message.contains("c22055") && in_use.message.contains("Main 70B"), "{}", in_use.message);

    // Unused alias `id2` removes cleanly.
    app.admin.saving(|doc| Aliases::remove(doc, &app.runners, &json!({"id": id2}))).unwrap();
    assert_eq!(AliasIdMint::random().next(&serde_json::Map::new()).unwrap().len(), 38, "u- + 36-char UUIDv4");
}

#[test]
fn role_claiming_bounds_removal_protection_and_atomic_value_transfer() {
    let folder = TestFolder::new("aliases-roles");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let e1 = app
        .admin
        .saving(|doc| EngineIds::put(doc, &app.runners, &json!({"name": "llama-main", "engine": "llama-server"})))
        .unwrap()["engineId"]["number"]
        .as_str()
        .unwrap()
        .to_string();

    // 0. The role gives the outer bounds: an alias may narrow them (step 1 below), never widen them, and must name both.
    //     `context` is 0..10485760: 0..20000000 widens it and is refused, `max` left out is refused too (#649, plan «Защита», point 3).
    for (template, why) in [
        (json!({"type": "number", "integer": true, "min": 0, "max": 20_000_000}), "wider than the role"),
        (json!({"type": "number", "integer": true, "min": -1, "max": 262_144}), "lower than the role"),
        (json!({"type": "number", "integer": true, "min": 0}), "no upper bound"),
        (json!({"type": "number", "integer": false, "min": 0, "max": 262_144}), "not whole numbers"),
    ] {
        let refused = app
            .admin
            .saving(|doc| {
                Aliases::put(
                    doc,
                    &app.runners,
                    &app.alias_ids,
                    &json!({"name": "Wide context", "comment": "Bounds the role does not allow.", "group": "tabContext", "role": "context",
                            "template": template, "commands": {}}),
                )
            })
            .unwrap_err();
        assert_eq!(refused.status, 409, "{why}");
        assert!(refused.message.contains("requires integer number template within 0..10485760"), "{why}: {}", refused.message);
    }

    // 1. Narrowed bounds fit role `context` (0..262144 inside 0..10485760).
    let holder1 = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "name": "Context window",
                    "comment": "Prompt + generation window in tokens.",
                    "group": "tabContext",
                    "role": "context",
                    "template": {"type": "number", "integer": true, "min": 0, "max": 262_144},
                    "commands": {&e1: {"words": ["-c", "{v}"]}}
                }),
            )
        })
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 2. Second alias claiming `context` is refused 409 naming the current holder.
    let dup_role = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "name": "Second context",
                    "comment": "Tries to take context role.",
                    "group": "tabContext",
                    "role": "context",
                    "template": {"type": "number", "integer": true, "min": 0, "max": 65_536},
                    "commands": {}
                }),
            )
        })
        .unwrap_err();
    assert_eq!(dup_role.status, 409);
    assert!(dup_role.message.contains("Context window") && dup_role.message.contains(&holder1), "{}", dup_role.message);

    // 3. Removing a role holder is refused 409, and clearing its role via `put` is refused 409.
    let rm_err = app.admin.saving(|doc| Aliases::remove(doc, &app.runners, &json!({"id": holder1}))).unwrap_err();
    assert_eq!(rm_err.status, 409);
    assert!(rm_err.message.contains("context"), "{}", rm_err.message);
    let clear_via_put = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "id": holder1,
                    "name": "Context window",
                    "comment": "Prompt + generation window in tokens.",
                    "group": "tabContext",
                    "role": null,
                    "template": {"type": "number", "integer": true, "min": 0, "max": 262_144},
                    "commands": {&e1: {"words": ["-c", "{v}"]}}
                }),
            )
        })
        .unwrap_err();
    assert_eq!(clear_via_put.status, 409);

    // 4. Template wider than role, wrong type, or missing required List choice (`lazy-mode` needs `on` and `off`) -> refused 409.
    let wider = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "id": holder1,
                    "name": "Context window",
                    "comment": "Wider max.",
                    "group": "tabContext",
                    "template": {"type": "number", "integer": true, "min": 0, "max": 99_999_999},
                    "commands": {&e1: {"words": ["-c", "{v}"]}}
                }),
            )
        })
        .unwrap_err();
    assert_eq!(wider.status, 409);
    let wrong_kind = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "name": "Bad jinja",
                    "comment": "Number for boolean role.",
                    "group": "tabChat",
                    "role": "jinja",
                    "template": {"type": "text"},
                    "commands": {}
                }),
            )
        })
        .unwrap_err();
    assert_eq!(wrong_kind.status, 409);
    let missing_choice = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "name": "Lazy incomplete",
                    "comment": "Missing off choice.",
                    "group": "tabMemory",
                    "role": "lazy-mode",
                    "template": {"type": "list"},
                    "commands": {&e1: {"words": ["--lazy-mode", "{v}"], "choices": ["on", "auto"]}}
                }),
            )
        })
        .unwrap_err();
    assert_eq!(missing_choice.status, 409);

    // 5. Role transfer (`preview` + `transfer_role` with `moveValues` and conflict rollback + `to: null`).
    let holder2 = app
        .admin
        .saving(|doc| {
            Aliases::put(
                doc,
                &app.runners,
                &app.alias_ids,
                &json!({
                    "name": "My context",
                    "comment": "Replacement context alias.",
                    "group": "tabContext",
                    "template": {"type": "number", "integer": true, "min": 0, "max": 1_048_576},
                    "commands": {&e1: {"words": ["--ctx-size", "{v}"]}}
                }),
            )
        })
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Seed an assembly (`slot.values`) and a launch set (`set.values`) holding `holder1`, first WITH a conflict on `holder2`.
    app.admin
        .saving(|doc| {
            doc.insert(
                "topology".into(),
                json!({
                    "serverSlots": {
                        "c22001": {
                            "host": "box",
                            "label": "Qwen Coder",
                            "engineId": e1,
                            "values": {&holder1: 32768, &holder2: 16384}
                        }
                    }
                }),
            );
            doc.insert(
                "launchSets".into(),
                json!({
                    "s1": {"id": "s1", "name": "Long coding", "values": {&holder1: 65536}}
                }),
            );
            Ok::<(), rules::AppError>(())
        })
        .unwrap();

    let prev_conflict =
        app.admin.read(|doc| Aliases::role_preview(doc, &app.runners, &json!({"role": "context", "to": holder2}))).unwrap();
    assert_eq!(prev_conflict["ok"], json!(false));
    assert_eq!(prev_conflict["conflictAssemblies"], json!(["c22001 (Qwen Coder)"]));

    let conflict_err = app
        .admin
        .saving(|doc| Aliases::transfer_role(doc, &app.runners, &json!({"role": "context", "to": holder2, "moveValues": true})))
        .unwrap_err();
    assert_eq!(conflict_err.status, 409);
    assert!(conflict_err.message.contains("c22001"), "{}", conflict_err.message);
    // Atomic refusal: nothing was written!
    let listed_after_refusal = app.admin.read(|doc| Aliases::list(doc, &app.runners)).unwrap();
    let ctx_row = listed_after_refusal["roles"].as_array().unwrap().iter().find(|r| r["id"] == "context").unwrap();
    assert_eq!(ctx_row["holder"], json!(holder1));
    // Every role carries the template the contract requires of its holder, so the page keeps no copy of the rule (#649).
    let roles = listed_after_refusal["roles"].as_array().unwrap();
    let template = |id: &str| roles.iter().find(|r| r["id"] == id).unwrap()["template"].clone();
    assert_eq!(template("context"), json!({"type": "number", "integer": true, "min": 0.0, "max": 10485760.0}));
    assert_eq!(template("gpu-memory"), json!({"type": "number", "integer": false, "min": 0.01, "max": 1.0}));
    assert_eq!(template("jinja"), json!({"type": "boolean"}));
    assert_eq!(template("kv-cache"), json!({"type": "list"}));
    assert_eq!(template("lazy-mode"), json!({"type": "list", "requiredChoices": ["on", "off"]}));
    assert!(roles.iter().all(|r| r["template"]["type"].is_string()), "no role is listed without its template");

    // Remove the conflicting value on `holder2`, then transfer with `moveValues: true`.
    app.admin
        .saving(|doc| {
            doc["topology"]["serverSlots"]["c22001"]["values"].as_object_mut().unwrap().shift_remove(&holder2);
            Ok::<(), rules::AppError>(())
        })
        .unwrap();
    let xfer = app
        .admin
        .saving(|doc| Aliases::transfer_role(doc, &app.runners, &json!({"role": "context", "to": holder2, "moveValues": true})))
        .unwrap();
    assert_eq!(xfer["movedAssemblies"], json!(1));
    assert_eq!(xfer["movedLaunchSets"], json!(1));
    app.admin
        .read(|doc| {
            let slot_vals = doc["topology"]["serverSlots"]["c22001"]["values"].as_object().unwrap();
            assert!(!slot_vals.contains_key(&holder1) && slot_vals.get(&holder2) == Some(&json!(32768)));
            let set_vals = doc["launchSets"]["s1"]["values"].as_object().unwrap();
            assert!(!set_vals.contains_key(&holder1) && set_vals.get(&holder2) == Some(&json!(65536)));
            Ok::<(), rules::AppError>(())
        })
        .unwrap();

    // `to: null` leaves the role without a holder.
    app.admin
        .saving(|doc| Aliases::transfer_role(doc, &app.runners, &json!({"role": "context", "to": null, "moveValues": false})))
        .unwrap();
    let listed_cleared = app.admin.read(|doc| Aliases::list(doc, &app.runners)).unwrap();
    assert_eq!(listed_cleared["roles"].as_array().unwrap().len(), 35);
    let cleared_row = listed_cleared["roles"].as_array().unwrap().iter().find(|r| r["id"] == "context").unwrap();
    assert_eq!(cleared_row["holder"], Value::Null);

    let new_shape = app.admin.read(|doc| doc["paramEntries"][&holder2].clone());
    assert!(super::AliasRecord::is_new_shape(&new_shape));
}

#[test]
fn ready_button_one_time_migration_backup_lang_deleted_stays_deleted_and_commands_equal() {
    use super::ready::{AliasesLang, ReadyAliasesTable};
    use crate::domain::param_groups::ParamGroups;
    use crate::store::admin::AdminStore;

    // 1. Empty caravan starts with NO aliases; `Aliases::ready` loads 98 aliases with `u-` IDs, English names, 12 groups, and 35 roles;
    // a second `ready` call on a non-empty caravan refuses 409.
    let empty_folder = TestFolder::new("aliases-ready-empty");
    let empty_app = TestApp::with_clock(&empty_folder.path, &[], HandClock::at(1_000));
    let initial = empty_app.admin.read(|doc| Aliases::list(doc, &empty_app.runners)).unwrap();
    assert_eq!(initial["aliases"].as_array().unwrap().len(), 0, "brand-new caravan starts with zero aliases");

    // Add a second llama-server engineId before calling `ready` so we verify commands are copied to EVERY engineId of an engine!
    let extra_llama_eid = empty_app
        .admin
        .saving(|doc| EngineIds::put(doc, &empty_app.runners, &json!({"name": "llama-alt", "engine": "llama-server"})))
        .unwrap()["engineId"]["number"]
        .as_str()
        .unwrap()
        .to_string();

    let ready_ans = empty_app.admin.saving(|doc| Aliases::ready(doc, &empty_app.runners, &empty_app.alias_ids)).unwrap();
    assert_eq!(ready_ans["added"], json!(98));
    let ready_aliases = ready_ans["aliases"].as_array().unwrap();
    assert_eq!(ready_aliases.len(), 98);
    assert_eq!(ready_ans["groups"].as_array().unwrap().len(), 12);
    assert!(ready_aliases.iter().all(|r| r["id"].as_str().unwrap().starts_with("u-")));
    assert_eq!(ready_ans["roles"].as_array().unwrap().iter().filter(|r| !r["holder"].is_null()).count(), 35);
    let ready_ctx = ready_aliases.iter().find(|r| r["role"] == "context").unwrap();
    assert_eq!(ready_ctx["name"], json!("Context window"));
    assert!(
        ready_ctx["commands"].get(&extra_llama_eid).is_some(),
        "ready copies engine command to every engineId of that engine"
    );

    let second_ready = empty_app.admin.saving(|doc| Aliases::ready(doc, &empty_app.runners, &empty_app.alias_ids)).unwrap_err();
    assert_eq!(second_ready.status, 409);

    // 2. Deleted alias NEVER returns after controller restart!
    let target_to_delete = ready_aliases.iter().find(|r| r["role"].is_null()).unwrap()["id"].as_str().unwrap().to_string();
    empty_app.admin.saving(|doc| Aliases::remove(doc, &empty_app.runners, &json!({"id": target_to_delete}))).unwrap();
    empty_app.admin.save().unwrap();
    drop(empty_app);
    let reopened = TestApp::with_clock(&empty_folder.path, &[], HandClock::at(2_000));
    let after_restart = reopened.admin.read(|doc| Aliases::list(doc, &reopened.runners)).unwrap();
    assert_eq!(after_restart["aliases"].as_array().unwrap().len(), 97, "deleted alias must not return on restart");
    assert!(after_restart["aliases"].as_array().unwrap().iter().all(|r| r["id"] != target_to_delete));

    // 3. One-time migration of a legacy 96-row `admin.json` (`CARAVAN_ALIASES_LANG` default `ru`):
    //    - keeps backup `admin.json.bak-before-aliases-<stamp>`
    //    - produces 97 aliases (96 + `all-experts-in-ram`) + custom operator `u-` alias = 98
    //    - preserves operator `label` & `help`, appends operator `comment` after `\n\n`
    //    - assigns all 34 roles, translates 12+1 group labels to Russian strings
    //    - migrates `"expert-layers-in-ram": "all"` in `launchSets` to `<all-experts-id>: true`
    //    - projects both expert roles into the fields used by a launch set
    //    - matches the per-engine commands produced by `Aliases::ready` across all 97 ready rows!
    let mig_folder = TestFolder::new("aliases-migration-ru");
    let admin_path = mig_folder.path.join("admin.json");
    let mut legacy_entries = serde_json::Map::new();
    for row in ReadyAliasesTable::get().unwrap().aliases() {
        if matches!(row.key.as_str(), "all-experts-in-ram" | "draft-device") {
            continue;
        }
        legacy_entries.insert(
            row.key.clone(),
            json!({"id":row.key,"group":row.group,"kind":row.template.agent_kind(),"memory":true,"carriers":{}}),
        );
    }
    // Customize `temperature` with operator `label`, `help`, and `comment`:
    legacy_entries.get_mut("temperature").unwrap()["label"] = json!("Моя температура");
    legacy_entries.get_mut("temperature").unwrap()["help"] = json!("Своя подсказка владельца");
    legacy_entries.get_mut("temperature").unwrap()["comment"] = json!("Проверить на Qwen3.");
    // Add an operator custom `u-` alias:
    legacy_entries.insert(
        "u-dry".into(),
        json!({
            "id": "u-dry",
            "label": "Dry multiplier",
            "help": "Штраф повторов",
            "comment": "Заметка оператора",
            "group": "tabChat",
            "kind": {"type": "number", "min": 0, "max": 10},
            "memory": false,
            "carriers": {"llama-server": {"args": ["--dry-multiplier", "{v}"]}}
        }),
    );
    let seed_groups: serde_json::Map<String, Value> =
        ParamGroups::seed_rows().into_iter().map(|r| (r["id"].as_str().unwrap().to_string(), r)).collect();
    let legacy_doc = json!({
        "migrations": ["params-all-custom-2026-11"],
        "paramsRetired": ["unused-retired"],
        "paramGroups": {"groups": seed_groups, "order": ParamGroups::SEED},
        "paramEntries": legacy_entries,
        "engineChoices": {"box1": {"llama-server": "b5000"}, "box2": {"llama-server": "b5100"}},
        "launchSets": {"s-moe": {"id": "s-moe", "name": "MoE RAM", "values": {"expert-layers-in-ram": "all"}}}
    });
    std::fs::write(&admin_path, serde_json::to_string_pretty(&legacy_doc).unwrap()).unwrap();

    let mint = AliasIdMint::sequential();
    let store = AdminStore::open_with_aliases(
        admin_path.clone(),
        600,
        &reopened.runners,
        ("20261211-180000", &SystemClock::new()),
        (AliasesLang::Ru, &mint),
    );
    assert!(
        mig_folder.path.join("admin.json.bak-before-aliases-20261211-180000").is_file(),
        "migration must save side-by-side backup of admin.json"
    );

    let migrated = store.read(|doc| Aliases::list(doc, &reopened.runners)).unwrap();
    assert_eq!(migrated["unread"], json!(0));
    let mig_aliases = migrated["aliases"].as_array().unwrap();
    assert_eq!(mig_aliases.len(), 98, "96 migrated + 1 all-experts-in-ram + 1 custom u-dry");
    assert_eq!(migrated["roles"].as_array().unwrap().iter().filter(|r| !r["holder"].is_null()).count(), 34);

    // Russian names & group labels:
    let ctx_ru = mig_aliases.iter().find(|r| r["id"] == "context").unwrap();
    assert_eq!(ctx_ru["name"], json!("Окно контекста"));
    let llama_eids: Vec<String> = migrated["engineIds"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["engine"] == "llama-server")
        .map(|e| e["number"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(llama_eids.len(), 3, "package + two pinned llama-server versions from engineChoices");
    for eid in &llama_eids {
        assert_eq!(ctx_ru["commands"][eid], json!({"words": ["--ctx-size", "{v}"]}));
    }

    // Operator custom label, help, and comment after blank line:
    let temp = mig_aliases.iter().find(|r| r["id"] == "temperature").unwrap();
    assert_eq!(temp["name"], json!("Моя температура"));
    assert_eq!(temp["comment"], json!("Своя подсказка владельца\n\nПроверить на Qwen3."));
    let custom = mig_aliases.iter().find(|r| r["id"] == "u-dry").unwrap();
    assert_eq!(custom["comment"], json!("Штраф повторов\n\nЗаметка оператора"));

    // `expert-layers-in-ram` + `all-experts-in-ram` + launchSet `"all"` migration + `FIT = "0"`:
    let exp_layers = mig_aliases.iter().find(|r| r["id"] == "expert-layers-in-ram").unwrap();
    assert_eq!(exp_layers["name"], json!("Слоёв экспертов в RAM"));
    assert_eq!(exp_layers["role"], json!("expert-layers-in-ram"));
    let all_exp = mig_aliases.iter().find(|r| r["role"] == "all-experts-in-ram").unwrap();
    let all_exp_id = all_exp["id"].as_str().unwrap();
    assert!(all_exp_id.starts_with("u-"));
    assert_eq!(all_exp["name"], json!("Все эксперты в RAM"));
    store.read(|doc| {
        assert!(doc.get("paramsRetired").is_none());
        assert_eq!(doc["launchSets"]["s-moe"]["values"][all_exp_id], json!(true));
        assert!(doc["launchSets"]["s-moe"]["values"].get("expert-layers-in-ram").is_none());
        let (records, _) = Aliases::rows(doc, &reopened.runners).unwrap();
        for (id, value, flag) in [(all_exp_id, json!(true), "--cpu-moe"), ("expert-layers-in-ram", json!(8), "--n-cpu-moe")] {
            let alias = records.iter().find(|alias| alias.id == id).unwrap();
            let words = alias.commands[&llama_eids[0]].render_words(&value).unwrap();
            assert!(words.iter().any(|word| word == flag), "{words:?}");
        }
    });
    for g in migrated["groups"].as_array().unwrap() {
        assert!(g.get("labelKey").is_none() && g["label"].as_str().is_some_and(|s| !s.is_empty()), "group {g}");
    }

    // 4. Commands produced by migration and by `Aliases::ready` match `contract/ready_aliases.json` across all 97 rows!
    let table = ReadyAliasesTable::get().unwrap();
    let ready_fresh_folder = TestFolder::new("aliases-ready-compare");
    let ready_fresh = TestApp::with_clock(&ready_fresh_folder.path, &[], HandClock::at(3_000));
    let ready_cmp = ready_fresh.admin.saving(|doc| Aliases::ready(doc, &ready_fresh.runners, &ready_fresh.alias_ids)).unwrap();
    let ready_eids = ready_cmp["engineIds"].as_array().unwrap();
    for spec_row in table.aliases() {
        if spec_row.key == "draft-device" {
            assert!(!mig_aliases.iter().any(|r| r["role"] == "draft-device"), "no legacy field to convert");
            continue;
        }
        let ready_row =
            ready_cmp["aliases"].as_array().unwrap().iter().find(|r| r["name"] == spec_row.name(AliasesLang::En)).unwrap();
        let mig_row = if spec_row.key == "all-experts-in-ram" {
            all_exp
        } else {
            mig_aliases.iter().find(|r| r["id"] == spec_row.key).unwrap()
        };
        for (eng, want_cmd) in &spec_row.engine_commands {
            let ready_eid = ready_eids.iter().find(|e| e["engine"] == eng.as_str()).unwrap()["number"].as_str().unwrap();
            let mig_eid =
                migrated["engineIds"].as_array().unwrap().iter().find(|e| e["engine"] == eng.as_str()).unwrap()["number"]
                    .as_str()
                    .unwrap();
            assert_eq!(&ready_row["commands"][ready_eid], want_cmd, "ready {} on {}", spec_row.key, eng);
            assert_eq!(&mig_row["commands"][mig_eid], want_cmd, "migrated {} on {}", spec_row.key, eng);
        }
    }

    // 5. `CARAVAN_ALIASES_LANG=en` migrates untranslated ready aliases in English!
    let en_folder = TestFolder::new("aliases-migration-en");
    let en_path = en_folder.path.join("admin.json");
    std::fs::write(&en_path, serde_json::to_string_pretty(&legacy_doc).unwrap()).unwrap();
    let en_store = AdminStore::open_with_aliases(
        en_path,
        600,
        &reopened.runners,
        ("20261211-180500", &SystemClock::new()),
        (AliasesLang::En, &AliasIdMint::sequential()),
    );
    let en_list = en_store.read(|doc| Aliases::list(doc, &reopened.runners)).unwrap();
    let ctx_en = en_list["aliases"].as_array().unwrap().iter().find(|r| r["id"] == "context").unwrap();
    assert_eq!(ctx_en["name"], json!("Context window"));
}

#[test]
fn migration_preserves_a_custom_group_missing_from_the_saved_order() {
    use super::{AliasesLang, AliasesMove};

    let folder = TestFolder::new("aliases-unordered-group");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let mut doc = json!({
        "paramGroups": {"groups": {"custom": {"id": "custom", "label": "Custom group"}}, "order": []},
        "paramEntries": {"u-sample": {"label": "Sample", "help": "Example", "group": "custom", "kind": {"type": "number"}}}
    })
    .as_object()
    .unwrap()
    .clone();
    AliasesMove::migrate(&mut doc, &app.runners, AliasesLang::Ru, &app.alias_ids).unwrap();
    assert_eq!(doc["paramEntries"]["u-sample"]["group"], "custom");
    assert_eq!(Aliases::list(&doc, &app.runners).unwrap()["unread"], 0);
}

#[test]
fn file_places_round_trip_warn_and_leave_the_base_line_alone() {
    let folder = TestFolder::new("alias-file-places");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let mut draft: Value = serde_json::from_str(include_str!("../../../../../../contract/alias_places.json")).unwrap();
    let preview = app.admin.read(|doc| Aliases::preview(doc, &app.runners, &draft)).unwrap();
    assert_eq!(preview["errors"], json!([]));
    let example = &preview["examples"]["E1"];
    assert_eq!(example["line"], "--aux model.gguf");
    assert_eq!(example["places"]["card"], json!({"supported":false}));
    assert_eq!(example["places"]["ram"]["line"], "--aux-ram=model.gguf --depth 32");
    assert_eq!(example["places"]["ssd"]["words"], json!(["--aux-disk", "model.gguf", "--index=model.gguf"]));
    let saved = app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &draft)).unwrap();
    assert_eq!(saved["examples"], preview["examples"]);
    let list = app.admin.read(|doc| Aliases::list(doc, &app.runners)).unwrap();
    assert_eq!(list["unread"], 0);
    let row = list["aliases"].as_array().unwrap().iter().find(|r| r["id"] == saved["id"]).unwrap();
    assert_eq!(row["commands"], draft["commands"]);
    draft["id"] = saved["id"].clone();
    draft["commands"]["E1"]["places"]["card"] = json!(["--aux-gpu", "{v}"]);
    let edited = app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &draft)).unwrap();
    assert_eq!(edited["examples"]["E1"]["places"]["card"]["namesCard"], false);
    assert_eq!(edited["warnings"], json!([]));
    let other = json!({"name":"Second file","comment":"Secondary","group":"tabMemory","template":draft["template"],
                       "commands":{"E1":{"words":["--aux-disk={v}"]}}});
    let saved_other = app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &other)).unwrap();
    assert_eq!(saved_other["warnings"][0]["aliasId"], saved["id"]);
    let again = app.admin.read(|doc| Aliases::preview(doc, &app.runners, &draft)).unwrap();
    assert_eq!(again["warnings"][0]["aliasId"], saved_other["id"]);
    let plain = json!({"words":["--aux","{v}"]});
    let template = AliasTemplate::read(Some(&draft["template"])).unwrap();
    let parse = |raw| AliasCommandRule::parse(raw, &template, &app.runners, "E1", Some("llama-server")).unwrap();
    assert_eq!(parse(&plain).json(), plain);
    let path = json!("my {card} weights.gguf");
    assert_eq!(parse(&plain).render_words(&path), parse(&draft["commands"]["E1"]).render_words(&path));
}

#[test]
fn file_places_check_placeholders_limits_flags_and_agent_access() {
    let folder = TestFolder::new("alias-file-places-rule");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let template = AliasTemplate::File { extensions: vec![".gguf".into()] };
    let parse = |raw: &Value| AliasCommandRule::parse(raw, &template, &app.runners, "E1", Some("llama-server"));
    let mut cmd = json!({"words":["--aux","{v}"],"places":{"card":["--aux={v}","--device-index={card}"],"ram":[],"ssd":[]}});
    let ex = parse(&cmd).unwrap().preview_example(&template);
    assert_eq!(ex["places"]["card"]["namesCard"], true);
    assert_eq!(ex["places"]["card"]["line"], "--aux=model.gguf --device-index=1");
    assert!(AliasCommandRule::parse(&cmd, &AliasTemplate::Text, &app.runners, "E1", None).is_err());
    cmd["places"]["ram"] = json!(vec!["--x={v}"; 32]);
    cmd["places"]["ram"][31] = json!("a".repeat(256));
    assert_eq!(parse(&cmd).unwrap().json(), cmd);
    for bad in [
        json!(["--x"]),
        json!(["--x", "{v}", "{card}"]),
        json!(["--x", "{v}", "{bad}"]),
        json!(["--x", "{v}", "{layers"]),
        json!(["--x", "{v}", "--port=42"]),
        json!(["--x", "{v}", "a b"]),
        json!(["--x", "{v}", 2]),
        json!(["--{v}"]),
        json!(["{v}"]),
        json!(null),
        json!("--x {v}"),
        json!(vec!["--x={v}"; 33]),
        json!(["--x", "{v}", "a".repeat(257)]),
    ] {
        cmd["places"]["ram"] = bad;
        assert!(parse(&cmd).is_err(), "{cmd}");
    }
    cmd["places"]["ram"] = json!(["--aux", "{v}", "--trust-remote-code"]);
    assert!(super::OperatorFlags::check(&json!({"commands":{"E1":cmd}})).is_err());
    for bad in [json!(null), json!([]), json!({"card":[],"ram":[],"ssd":[],"cpu":[]}), json!({"ram":[]})] {
        cmd["places"] = bad;
        assert!(parse(&cmd).is_err(), "{cmd}");
    }
}

#[test]
fn file_places_legacy_draft_round_trips_without_gaining_places_or_changing_argv() {
    use super::{AliasLine, BuildValues, CaravanValues, ServicePart, ZeroWindow};
    use crate::domain::build_fields::BuildFields;

    let folder = TestFolder::new("alias-legacy-file");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let mut draft = json!({"name":"Original file","comment":"No places","group":"tabMemory",
                           "template":{"type":"file","extensions":[".gguf"]},"commands":{"E1":{"words":["--aux","{v}"]}}});
    let saved = app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &draft)).unwrap();
    let id = saved["id"].as_str().unwrap();
    draft["id"] = json!(id);
    draft["comment"] = json!("Edited");
    let preview = app.admin.read(|doc| Aliases::preview(doc, &app.runners, &draft)).unwrap();
    assert_eq!(preview["examples"], json!({"E1":{"words":["--aux","model.gguf"],"line":"--aux model.gguf"}}));
    let edited = app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &draft)).unwrap();
    assert_eq!(edited["examples"], preview["examples"]);
    let (rows, unread) = app.admin.read(|doc| Aliases::rows(doc, &app.runners)).unwrap();
    assert_eq!(unread, 0);
    assert_eq!(rows.iter().find(|row| row.id == id).unwrap().json()["commands"], draft["commands"]);
    let values = BuildValues::read(Some(&json!({id:"a path.gguf"}))).unwrap();
    let caravan = CaravanValues::of(&BuildFields::new(), ZeroWindow::Model(None), false);
    let line = AliasLine::new(&rows, "E1", &values, &caravan).words(&ServicePart::default(), &[]).unwrap();
    assert_eq!(line.argv(), ["--aux", "a path.gguf"]);
}

#[test]
fn alias_part_keeps_masks_and_constant_or_layer_commands() {
    let folder = TestFolder::new("alias-part");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let draft: Value = serde_json::from_str(include_str!("../../../../../../contract/alias_part.json")).unwrap();
    let preview = app.admin.read(|doc| Aliases::preview(doc, &app.runners, &draft)).unwrap();
    assert_eq!(preview["errors"], json!([]));
    let places = &preview["examples"]["E1"]["places"];
    assert_eq!(places["ram"]["line"], "--n-cpu-moe 32");
    assert_eq!(places["card"]["line"], "--n-cpu-moe 0");
    let saved = app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &draft)).unwrap();
    let list = app.admin.read(|doc| Aliases::list(doc, &app.runners)).unwrap();
    let row = list["aliases"].as_array().unwrap().iter().find(|r| r["id"] == saved["id"]).unwrap();
    assert_eq!(row["part"], draft["part"]);
    assert_eq!(row["commands"], draft["commands"]);
}

#[test]
fn alias_part_rejects_empty_masks_even_without_places() {
    let folder = TestFolder::new("alias-part-empty");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let mut draft: Value = serde_json::from_str(include_str!("../../../../../../contract/alias_part.json")).unwrap();
    draft["commands"]["E1"].as_object_mut().unwrap().remove("places");
    draft["part"]["masks"] = json!([]);
    let preview = app.admin.read(|doc| Aliases::preview(doc, &app.runners, &draft)).unwrap();
    assert!(preview["errors"].to_string().contains("masks"), "{preview}");
    assert!(app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &draft)).is_err());
}

#[test]
fn alias_part_list_and_budget_survive_edit_and_engine_copy() {
    let folder = TestFolder::new("alias-part-list");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let mut doc = app.admin.read(Clone::clone);
    let mut draft = json!({"name":"Part table","comment":"Read table on demand","group":"tabMemory",
        "template":{"type":"list"},"part":{"masks":["per_layer_token_embd.weight"]},
        "commands":{"E1":{"words":["--lazy-mode","{v}"], "choices":["on","off","auto"],
        "places":{"card":[],"ram":["--lazy-mode","off"],"ssd":["--lazy-mode","on"]}}}});
    let saved = Aliases::put(&mut doc, &app.runners, &app.alias_ids, &draft).unwrap();
    assert_eq!(saved["examples"]["E1"]["places"]["ssd"]["line"], "--lazy-mode on");
    draft["id"] = saved["id"].clone();
    draft["comment"] = json!("Edited");
    let edited = Aliases::put(&mut doc, &app.runners, &app.alias_ids, &draft).unwrap();
    assert_eq!(edited["alias"]["part"], draft["part"]);
    let cmd = &draft["commands"]["E1"];
    assert_eq!(&edited["alias"]["commands"]["E1"], cmd);
    let budget = json!({"name":"Part budget","comment":"Resident arena","group":"tabMemory",
        "template":{"type":"number","integer":true,"min":1,"max":4096},"part":{"masks":["experts"],"unit":"ГиБ"},
        "commands":{"E1":{"words":["--resident-budget-gib","{v}"],
        "places":{"card":[],"ram":["--resident-budget-gib","{v}"],"ssd":[]}}}});
    let arena = Aliases::put(&mut doc, &app.runners, &app.alias_ids, &budget).unwrap();
    assert_eq!(arena["alias"]["part"], budget["part"]);
    let copy = json!({"engine":"llama-server","copyCommandsFrom":"E1"});
    EngineIds::preview(&doc, &app.runners, &copy).unwrap();
    let created = EngineIds::put(&mut doc, &app.runners, &copy).unwrap();
    let target = created["engineId"]["number"].as_str().unwrap();
    let (rows, unread) = Aliases::rows(&doc, &app.runners).unwrap();
    assert_eq!(unread, 0);
    for record in [&edited, &arena] {
        let row = rows.iter().find(|row| row.id == record["id"]).unwrap();
        assert_eq!(row.commands[target], row.commands["E1"]);
        assert_eq!(row.json()["part"], record["alias"]["part"]);
    }
    let table = rows.iter().find(|row| row.id == saved["id"]).unwrap();
    assert_eq!(table.commands[target].choices().unwrap(), ["on", "off", "auto"]);
    assert_eq!(table.commands[target].render_words(&json!("auto")).unwrap(), ["--lazy-mode", "auto"]);
}

#[test]
fn alias_part_rejects_bad_masks_units_and_commands_without_a_write() {
    let folder = TestFolder::new("alias-part-invalid");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let mut doc = app.admin.read(Clone::clone);
    let before = doc.clone();
    let draft: Value = serde_json::from_str(include_str!("../../../../../../contract/alias_part.json")).unwrap();
    let mut reject = |bad: &Value| {
        let preview = Aliases::preview(&doc, &app.runners, bad).unwrap();
        assert_eq!(preview["ok"], false, "{bad}");
        assert!(Aliases::put(&mut doc, &app.runners, &app.alias_ids, bad).is_err(), "{bad}");
        assert_eq!(doc, before);
    };
    for invalid in [
        Value::Null,
        json!({}),
        json!({"unit":"ГиБ"}),
        json!({"masks":["*"],"unit":"GiB"}),
        json!({"masks":[false]}),
        json!({"masks":["\n"]}),
        json!({"masks":[" "]}),
        json!({"masks":["x".repeat(257)]}),
        json!({"masks":vec!["x";33]}),
        json!({"masks":["*"],"other":false}),
    ] {
        let mut bad = draft.clone();
        bad["part"] = invalid;
        reject(&bad);
    }
    for invalid in [json!(["--port", "2"]), json!(["--x", "{card}"]), json!(["--x", "{bad}"]), json!(["--x", "a b"])] {
        let mut bad = draft.clone();
        bad["commands"]["E1"]["places"]["ram"] = invalid;
        reject(&bad);
    }
    let mut bad = draft.clone();
    bad["template"] = json!({"type":"file","extensions":[".gguf"]});
    reject(&bad);
    bad.as_object_mut().unwrap().remove("part");
    reject(&bad);
    bad["template"] = draft["template"].clone();
    reject(&bad);
}

#[test]
fn review_part_conflicting_units_fail_before_storage() {
    let folder = TestFolder::new("review-part-units");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let mut doc = app.admin.read(Clone::clone);
    let id = EngineIds::put(&mut doc, &app.runners, &json!({"engine":"basalt","name":"Test Basalt"})).unwrap();
    let number = id["engineId"]["number"].as_str().unwrap();
    let mut draft = json!({"name":"Part GiB","comment":"Budget","group":"tabMemory","role":"experts-in-ram-gib",
        "template":{"type":"number","integer":true,"min":1,"max":4096,"unit":"МиБ"},
        "part":{"masks":["experts"],"unit":"ГиБ"},
        "commands":{number:{"words":["--resident-budget-gib","{v}"],
        "places":{"card":[],"ram":["--resident-budget-gib","{v}"],"ssd":[]}}}});
    let before = doc.clone();
    let preview = Aliases::preview(&doc, &app.runners, &draft).unwrap();
    assert!(preview["errors"].to_string().contains("template.unit"), "{preview}");
    assert!(Aliases::put(&mut doc, &app.runners, &app.alias_ids, &draft).is_err());
    assert_eq!(doc, before);
    for unit in [json!("ГиБ"), json!("GiB"), Value::Null] {
        draft["template"]["unit"] = unit;
        let preview = Aliases::preview(&doc, &app.runners, &draft).unwrap();
        assert_eq!(preview["ok"], true, "{preview}");
        let saved = Aliases::put(&mut doc, &app.runners, &app.alias_ids, &draft).unwrap();
        assert_eq!(saved["examples"], preview["examples"]);
        assert_eq!(saved["examples"][number]["places"]["ram"]["line"], "--resident-budget-gib 1");
        draft["id"] = saved["id"].clone();
    }
    draft["template"].as_object_mut().unwrap().remove("unit");
    assert_eq!(Aliases::preview(&doc, &app.runners, &draft).unwrap()["ok"], true);
    assert!(Aliases::put(&mut doc, &app.runners, &app.alias_ids, &draft).is_ok());
    draft["part"].as_object_mut().unwrap().remove("unit");
    draft["template"]["unit"] = json!("МиБ");
    assert!(Aliases::put(&mut doc, &app.runners, &app.alias_ids, &draft).is_ok());
    draft.as_object_mut().unwrap().remove("part");
    draft["commands"][number].as_object_mut().unwrap().remove("places");
    draft["template"]["unit"] = json!("МиБ");
    assert_eq!(Aliases::put(&mut doc, &app.runners, &app.alias_ids, &draft).unwrap()["alias"]["template"]["unit"], "МиБ");
}

#[test]
fn alias_part_preview_and_save_share_the_translatable_refusal() {
    let folder = TestFolder::new("alias-part-refusal");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let mut doc = app.admin.read(Clone::clone);
    let before = doc.clone();
    let draft: Value = serde_json::from_str(include_str!("../../../../../../contract/alias_part.json")).unwrap();
    let mut refuse = |bad: &Value, key: &str, message: &str| {
        let preview = Aliases::preview(&doc, &app.runners, bad).unwrap();
        let error = Aliases::put(&mut doc, &app.runners, &app.alias_ids, bad).unwrap_err().answer();
        assert_eq!(preview["errors"], json!([message]));
        assert_eq!(error["error"], message);
        assert_eq!(error["key"], key);
        assert_eq!(preview["refusal"], error);
        assert_eq!(doc, before);
        error["params"].clone()
    };
    let mut bad = draft.clone();
    bad["part"]["masks"] = json!([]);
    refuse(&bad, "paramsPartMasks", "part.masks requires 1–32 names");
    bad = draft.clone();
    bad["part"]["unit"] = json!("ГиБ");
    bad["template"]["unit"] = json!("layers");
    let params = refuse(&bad, "paramsPartMismatch", "template.unit must agree with part.unit (ГиБ or GiB)");
    assert_eq!(params["unit"], "layers");
    for (words, key, message) in [
        (json!(["--x", "{card}"]), "paramsPlaceVariable", "E1: invalid placeholder in places.ram: {card}"),
        (json!(["--port", "2"]), "paramsPlaceReserved", "E1: flag --port is reserved by Caravan for llama-server"),
        (json!(["broken"]), "paramsPlaceFlag", "E1: first word of places.ram must start with '-'"),
    ] {
        let mut bad = draft.clone();
        bad["commands"]["E1"]["places"]["ram"] = words;
        let params = refuse(&bad, key, message);
        assert_eq!(params["id"], "E1");
        assert_eq!(params["field"], "places.ram");
    }
}
