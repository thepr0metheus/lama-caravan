use super::*;
use rules::AliasRole;

fn ready(app: &App) -> Value {
    machine(app);
    app.admin.saving(|doc| Aliases::ready(doc, &app.runners, &app.alias_ids)).unwrap()
}

fn holder<'a>(table: &'a Value, role: &str) -> &'a Value {
    table["aliases"].as_array().unwrap().iter().find(|row| row["role"] == role).unwrap()
}

fn plan(app: &App, input: &Value) -> Value {
    Train::prepare(app, input, "box").unwrap().preview("box", &PlannedCell::Unnamed).unwrap()
}

#[test]
fn train_ready_parts_are_bound_to_ids_without_replacing_a_custom_alias() {
    let folder = TestFolder::new("ready-placements");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    for (role, mask, flag) in [
        (AliasRole::LazyMode.id(), "per_layer_token_embd.weight", "--lazy-mode"),
        (AliasRole::ExpertLayersInRam.id(), "blk.*.ffn_gate_up_chexps*", "--n-cpu-moe"),
        (AliasRole::ExpertsInRamGib.id(), "experts", "--resident-budget-gib"),
    ] {
        let row = holder(&table, role);
        assert!(row["part"]["masks"].as_array().is_some_and(|names| names.contains(&json!(mask))), "{row}");
        assert!(
            row["commands"].as_object().unwrap().values().all(|cmd| cmd["words"][0] == flag && cmd["places"]["ram"][0] == flag)
        );
    }
    assert!(holder(&table, AliasRole::AllExpertsInRam.id())["part"].is_null());
    assert!(app.admin.saving(|doc| Aliases::ready(doc, &app.runners, &app.alias_ids)).is_err());
    assert_eq!(table["aliases"], app.admin.read(|doc| Aliases::list(doc, &app.runners)).unwrap()["aliases"]);
}

#[test]
fn train_ready_qwen_lazy_and_expert_commands_follow_the_header() {
    let folder = TestFolder::new("ready-gguf");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let lazy = holder(&table, AliasRole::LazyMode.id())["id"].as_str().unwrap();
    let expert = holder(&table, AliasRole::ExpertLayersInRam.id())["id"].as_str().unwrap();
    let ple = 107 * (1_u64 << 30) / 10 / 32 * 32;
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(48))],
        &[
            ("per_layer_token_embd.weight", 0),
            ("blk.0.ffn_up_exps.weight", ple),
            ("blk.1.ffn_gate_chexps.weight", ple + 128),
            ("blk.1.ffn_up_shexp.weight", ple + 256),
        ],
        ple + 384,
    );
    let mut req = json!({"hostId":"box","values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999"}});
    for (id, place, flag, word, bytes) in [
        (lazy, "ssd", "--lazy-mode", "on", ple),
        (lazy, "ram", "--lazy-mode", "off", ple),
        (expert, "ram", "--n-cpu-moe", "48", 256),
        (expert, "card", "--n-cpu-moe", "0", 256),
    ] {
        req["placement"] = json!({"aliasId":id,"place":place});
        if place == "card" {
            req["placement"]["card"] = json!(1);
        }
        let result = plan(&app, &req);
        let row = result["parts"].as_array().unwrap().iter().find(|r| r["aliasId"] == id).unwrap();
        assert_eq!(row["bytes"], bytes);
        let inside = &result["train"]["memory"]["inWeights"];
        if place == "card" {
            assert_eq!(inside, &json!({"aliasId":expert,"card":1,"bytes":256}));
        } else {
            assert!(inside.is_null());
        }
        let args = result["train"]["argv"].as_array().unwrap();
        assert!(args.windows(2).any(|w| w == [flag, word]), "{args:?}");
        if word == "48" {
            assert!(args.windows(2).any(|w| w == ["--fit", "off"]), "{args:?}");
        }
        req["values"] = result["train"]["values"].clone();
        req["config"] = result["train"]["config"].clone();
    }
}

#[test]
fn train_ready_draft_role_and_service_selectors_agree() {
    let folder = TestFolder::new("ready-draft");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let id = holder(&table, AliasRole::DraftDevice.id())["id"].as_str().unwrap();
    let mut body = json!({"hostId":"box","values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999",
        "MMPROJ_FILE":"p.gguf","OFFLOAD_MMPROJ":"1","SPEC_DRAFT_MODEL_FILE":"d.gguf"},
        "placement":{"kind":"model","cards":[1,0],"mode":"row","shares":[3,1]}});
    let result = plan(&app, &body);
    let args = result["train"]["argv"].as_array().unwrap();
    for flag in ["--mmproj-offload", "--mmproj-device", "--device-draft"] {
        assert_eq!(args.iter().filter(|v| **v == flag).count(), 1, "{args:?}");
    }
    assert_eq!(result["train"]["values"][id], "1");
    body["values"] = result["train"]["values"].clone();
    body["config"] = result["train"]["config"].clone();
    body["placement"] = json!({"kind":"draft","place":"card","card":0});
    let next = plan(&app, &body);
    assert!(next["train"]["argv"].as_array().unwrap().windows(2).any(|w| w == ["--device-draft", "CUDA1"]));
    body["placement"] = json!({"kind":"model","place":"ram"});
    let ram = plan(&app, &body);
    let args = ram["train"]["argv"].as_array().unwrap();
    assert!(args.contains(&json!("--no-mmproj-offload")) && !args.contains(&json!("--device-draft")));
    assert!(ram["train"]["values"].get(id).is_none());
}

#[test]
fn train_ready_basalt_pin_accepts_a_blackwell_pair_and_keeps_the_budget() {
    let folder = TestFolder::new("ready-basalt-pair");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let id = holder(&table, AliasRole::ExpertsInRamGib.id())["id"].as_str().unwrap();
    let bytes = 468 * (1_u64 << 30) / 10;
    crate::models::part_index::tests::Sample::with_meta(
        &app.models_dir().join("x.basalt"),
        &[("experts", 2 << 20, bytes), ("mtp/experts", 47 << 30, 128)],
        48 << 30,
        br#"{"gguf_kv":{"general.architecture":"qwen4exp"}}"#,
    );
    app.admin.saving(|doc| {
        let mut t = Topology::of(doc);
        let h = t.hosts().get_mut("box").unwrap();
        h["gpus"][0]["name"] = json!("RTX 5080");
        *h = crate::tests::PinsHeld::in_record(&app.runners, h.clone());
    });
    let mut body = json!({"hostId":"box","values":{id:"30"},"config":{"RUNNER":"basalt","MODEL_FILE":"x.basalt","ENV":"CUDA_VISIBLE_DEVICES=1"},
        "placement":{"kind":"model","cards":[1,0]}});
    let pair = plan(&app, &body);
    assert_eq!(pair["train"]["layout"]["cards"], json!([1, 0]));
    body["config"] = pair["train"]["config"].clone();
    body["placement"] = json!({"aliasId":id,"place":"ram","value":28});
    let after = plan(&app, &body);
    assert_eq!(after["parts"][0]["bytes"], bytes);
    let args = after["train"]["argv"].as_array().unwrap();
    assert!(args.windows(2).any(|w| w == ["--resident-budget-gib", "28"]), "{args:?}");
    assert_eq!(args.iter().filter(|s| **s == "--resident-budget-gib").count(), 1);
    assert!(args.windows(2).any(|w| w == ["--gpu", "0,1"]), "{args:?}");
}

#[test]
fn train_ready_ampere_requires_an_installed_exact_build_and_proven_model() {
    let folder = TestFolder::new("ready-peer");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    ready(&app);
    crate::models::part_index::tests::Sample::with_meta(
        &app.models_dir().join("x.basalt"),
        &[("experts", 2 << 20, 4096)],
        4 << 20,
        br#"{"gguf_kv":{"general.architecture":"qwen4exp"}}"#,
    );
    let version = "0.7.3-peer-aaec0942c";
    let engine = peer_engine(&app, version);
    let install = |confirmed| {
        app.admin.saving(|doc| {
            Topology::of(doc).hosts().get_mut("box").unwrap()["installedEngines"] = json!([{
            "state":"installed","engine":"basalt","version":version,"path":"/fake/engine",
            "commit":"aaec0942c50a7c5877833cab6fc7a8b99df29564","peerAmpere":confirmed}]);
        })
    };
    let mut body = json!({"hostId":"box","engineId":engine,"values":{},"config":{"RUNNER":"basalt","MODEL_FILE":"x.basalt","ENV":"USER_OPT=X\nCUDA_VISIBLE_DEVICES=1"},
        "placement":{"kind":"model","cards":[1,0],"mode":"peer","shares":[3,1]}});
    install(false);
    assert!(Train::prepare(&app, &body, "box").is_err());
    install(true);
    let preview = plan(&app, &body);
    let args = preview["train"]["argv"].as_array().unwrap();
    for words in [["--gpu-mode", "peer"], ["--gpu-share", "3,1"]] {
        assert!(args.windows(2).any(|w| w == words), "{args:?}");
    }
    assert!(!args.contains(&json!("--resident-budget-gib")), "the launcher defaults to auto");
    let proposed = Train::prepare(&app, &body, "box").unwrap();
    let runner = app.runners.for_config(&proposed.fields);
    assert_eq!(runner.card_env(&proposed.fields, &[]), vec![("CUDA_VISIBLE_DEVICES".into(), "1,0".into())]);
    body["config"] = preview["train"]["config"].clone();
    assert_eq!(body["config"]["ENV"], "USER_OPT=X");
    body.as_object_mut().unwrap().remove("placement");
    assert_eq!(plan(&app, &body)["train"]["argv"], json!(args));
    install(false);
    assert!(Train::prepare(&app, &body, "box").is_err());
    install(true);
    for placement in [
        json!({"cards":[1,0],"mode":"split"}),
        json!({"cards":[0,1],"mode":"peer"}),
        json!({"cards":[1,0],"mode":"peer","shares":[1,0]}),
    ] {
        body["placement"] = placement;
        body["placement"]["kind"] = json!("model");
        assert!(Train::prepare(&app, &body, "box").is_err());
    }
    body["placement"] = json!({"kind":"model","cards":[1]});
    let single = plan(&app, &body);
    assert!(!single["train"]["argv"].as_array().unwrap().contains(&json!("--gpu")));
    assert_eq!(single["train"]["config"]["ENV"], "USER_OPT=X\nCUDA_VISIBLE_DEVICES=1");
}

fn peer_engine(app: &App, version: &str) -> Value {
    app.admin
        .saving(|doc| {
            let source = EngineIds::first_of_engine(doc, &app.runners, "basalt").unwrap().unwrap().number;
            EngineIds::put(
                doc,
                &app.runners,
                &json!({"name":"peer","engine":"basalt","version":{"kind":"exact","value":version},"copyCommandsFrom":source}),
            )
        })
        .unwrap()["engineId"]["number"]
        .clone()
}

#[test]
fn train_ready_part_sizes_follow_the_operator_mask_after_a_scan() {
    let folder = TestFolder::new("role-size");
    let clock = HandClock::at(1000);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    let table = ready(&app);
    let role = AliasRole::ExpertLayersInRam.id();
    let alias = holder(&table, role);
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(8))],
        &[("blk.0.ffn_up_exps.weight", 0), ("other", 128)],
        384,
    );
    let req = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1"},"values":{}});
    let bytes = || Train::prepare(&app, &req, "box").unwrap().header["partSizes"][role].clone();
    let listed = || {
        let (rows, stamp) = crate::models::model_list::ModelList::of(&app).current();
        (rows[0]["ggufMeta"]["partSizes"][role].clone(), stamp)
    };
    assert_eq!(bytes(), 128);
    let (initial, mut prev) = listed();
    assert_eq!(initial, 128);
    for (mask, want) in [("other", json!(256)), ("absent", Value::Null)] {
        let mut edited = alias.clone();
        edited["part"]["masks"] = json!([mask]);
        app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &edited)).unwrap();
        assert_eq!(bytes(), want);
        clock.pass(6);
        let (size, stamp) = listed();
        assert_eq!(size, want);
        assert_ne!(stamp, prev);
        prev = stamp;
    }
}

#[test]
fn edited_masks_reweigh_the_split_without_reusing_a_missing_sister() {
    let folder = TestFolder::new("edited-sisters");
    let clock = HandClock::at(1000);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    let table = ready(&app);
    let role = AliasRole::ExpertLayersInRam.id();
    let mut edited = holder(&table, role).clone();
    edited["part"]["masks"] = json!(["other", "oth*"]);
    app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &edited)).unwrap();
    let first = "split-00001-of-00002.gguf";
    let second = app.models_dir().join("split-00002-of-00002.gguf");
    gguf_file(&app.models_dir().join(first), &[("general.architecture", json!("qwen4exp"))], &[("head", 0)], 128);
    gguf_file(&second, &[], &[("other", 0)], 96);
    let listed = || {
        clock.pass(6);
        let list = crate::models::model_list::ModelList::of(&app).rows();
        list.iter().find(|row| row["path"] == first).unwrap().clone()
    };
    let row = listed();
    assert_eq!(row["ggufMeta"]["partSizes"][role], 96);
    assert_eq!(row["splitParts"][0]["partSizes"][role], 0);
    assert_eq!(row["splitParts"][1]["partSizes"][role], 96);
    assert_eq!(listed()["ggufMeta"]["partSizes"][role], 96);
    let replace = app.models_dir().join("new");
    gguf_file(&replace, &[], &[("moved", 0)], 96);
    std::fs::rename(&replace, &second).unwrap();
    assert!(listed()["ggufMeta"]["partSizes"][role].is_null());
    std::fs::remove_file(&second).unwrap();
    assert!(listed()["ggufMeta"]["partSizes"][role].is_null());
}

#[test]
fn train_ready_the_legacy_budget_without_masks_still_works_and_the_part_is_unknown() {
    let folder = TestFolder::new("legacy-budget");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let mut role = holder(&table, AliasRole::ExpertsInRamGib.id()).clone();
    let id = role["id"].as_str().unwrap().to_owned();
    role.as_object_mut().unwrap().remove("part");
    for command in role["commands"].as_object_mut().unwrap().values_mut() {
        command.as_object_mut().unwrap().remove("places");
    }
    app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &role)).unwrap();
    let req = json!({"hostId":"box","config":{"RUNNER":"basalt","MODEL_FILE":"x.basalt","ENV":"CUDA_VISIBLE_DEVICES=1"},"values":{&id:"28"}});
    let result = plan(&app, &req);
    assert!(result["parts"].as_array().unwrap().iter().all(|p| p["aliasId"] != id));
    let args = result["train"]["argv"].as_array().unwrap();
    assert!(args.windows(2).any(|a| a == ["--resident-budget-gib", "28"]));
    assert!(result["train"]["memory"]["modelBytes"].is_null());
}

#[test]
fn train_ready_scalar_commands_keep_all_and_single_flag_priority() {
    let folder = TestFolder::new("old-priority");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let id = |role: AliasRole| holder(&table, role.id())["id"].as_str().unwrap().to_string();
    let mut req = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","FIT":"0"},"values":{}});
    req["values"][id(AliasRole::AllExpertsInRam)] = json!(true);
    let preview = plan(&app, &req);
    let args = preview["train"]["argv"].as_array().unwrap();
    assert!(args.contains(&json!("--cpu-moe")) && args.windows(2).any(|a| a == ["--fit", "off"]));
    assert!(!args.contains(&json!("--n-cpu-moe")));
    req["values"] = json!({});
    req["values"][id(AliasRole::ExpertLayersInRam)] = json!("7");
    let preview = plan(&app, &req);
    let args = preview["train"]["argv"].as_array().unwrap();
    assert!(args.windows(2).any(|a| a == ["--n-cpu-moe", "7"]));
    req["config"]["EXTRA_ARGS"] = json!("--n-cpu-moe 3");
    req["placement"] = json!({"aliasId":id(AliasRole::ExpertLayersInRam),"place":"card","card":1});
    assert!(Train::prepare(&app, &req, "box").is_err());
}

#[test]
fn an_unsplit_model_on_two_visible_cards_has_a_single_destination() {
    let folder = TestFolder::new("unsplit-train");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let mut values = json!({});
    values[holder(&table, "gpu-split-mode")["id"].as_str().unwrap()] = json!("none");
    values[holder(&table, "primary-gpu")["id"].as_str().unwrap()] = json!("1");
    let input = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0,CUDA1"},"values":values});
    let train = Train::prepare(&app, &input, "box").unwrap();
    assert_eq!(train.model_cards(), [1]);
    assert_eq!(train.fields.word(Field::DEVICE), "CUDA0,CUDA1");
}

#[test]
fn train_ready_versions_limit_the_choices_of_each_runner() {
    let folder = TestFolder::new("ready-modes");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let fork = crate::domain::runner::LINKED_FORK.replace("sierra-fork", "ik-llama").replace("v1", "t0002");
    let _catalog = app
        .runners
        .linked(vec![("ik-llama-cpp".to_string(), fork.replace("ik-llama", "ik-llama-cpp")), ("ik-llama".to_string(), fork)]);
    for (engine, version, modes) in [
        ("llama-server", "v1.1.0", &["layer", "row", "tensor"][..]),
        ("llama-server", "b12854", &["layer", "row", "tensor"]),
        ("llama-server", "v1.1.1", &["layer", "row", "tensor"]),
        ("prism", "prism-b10743-adfffbe", &["layer", "row", "tensor"]),
        ("prism", "prism-b12232-f702476", &["layer", "row", "tensor"]),
        ("ik-llama", "t0002", &["layer", "row"]),
        ("ik-llama-cpp", "t0002", &["layer", "row"]),
        ("strata-ds", "v0.2.13.1", &["auto"]),
    ] {
        let runner = app.runners.get(engine);
        assert_eq!(runner.row().id, engine);
        assert_eq!(runner.split_modes(Some(version)), modes, "{engine}");
        assert!(runner.split_modes(Some("unknown")).is_empty());
    }
}

#[test]
fn train_ready_placements_and_their_scalar_equivalents_say_the_same_fields_and_line() {
    let folder = TestFolder::new("ready-equal");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(48))],
        &[("per_layer_token_embd.weight", 0), ("blk.0.ffn_up_exps.weight", 128)],
        256,
    );
    for (role, place, value) in [
        ("lazy-mode", "ram", "off"),
        ("lazy-mode", "ssd", "on"),
        ("expert-layers-in-ram", "ram", "48"),
        ("expert-layers-in-ram", "card", "0"),
        ("projector", "ram", "0"),
        ("projector", "card", "1"),
        ("experts-in-ram-gib", "ram", "28"),
    ] {
        let mut config = json!({"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999"});
        let mut placement = json!({"place":place});
        let mut values = json!({});
        if place == "card" {
            placement["card"] = json!(1);
        }
        if role == "projector" {
            config["MMPROJ_FILE"] = json!("p.gguf");
            placement["kind"] = json!("projector");
        } else {
            let id = holder(&table, role)["id"].as_str().unwrap();
            placement["aliasId"] = json!(id);
            values[id] = json!(value);
            if role == "experts-in-ram-gib" {
                config = json!({"RUNNER":"basalt","MODEL_FILE":"x.basalt","ENV":"CUDA_VISIBLE_DEVICES=1"});
                placement["value"] = json!(28);
            }
        }
        let moved = plan(&app, &json!({"hostId":"box","config":config,"values":{},"placement":placement}));
        let frozen: Value = serde_json::from_str(include_str!("fixtures/commands.json")).unwrap();
        let line = &frozen[format!("{role}/{place}")];
        let expected: Vec<_> = line
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().replace("$MODELS/", &format!("{}/", app.models_dir().display())))
            .collect();
        assert_eq!(moved["train"]["argv"], json!(expected), "{role} {place} changed the frozen line");
        if role == "expert-layers-in-ram" && place == "ram" {
            config["FIT"] = json!("0");
        }
        if role == "projector" {
            config["OFFLOAD_MMPROJ"] = json!(value);
        }
        let scalar = plan(&app, &json!({"hostId":"box","config":config,"values":values}));
        for key in ["argv", "config"] {
            assert_eq!(moved["train"][key], scalar["train"][key], "{role} {place} {key}");
        }
    }
}

#[path = "review/tests.rs"]
mod review;

#[path = "pictures/tests.rs"]
mod pictures;

fn scalar_part(app: &App, table: &Value, role: &str) {
    let mut alias = holder(table, role).clone();
    alias.as_object_mut().unwrap().remove("part");
    for cmd in alias["commands"].as_object_mut().unwrap().values_mut() {
        cmd.as_object_mut().unwrap().remove("places");
    }
    app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &alias)).unwrap();
}

#[test]
fn review_seven_missing_stock_mask_cannot_zero_the_cpu_moe_reservation() {
    let folder = TestFolder::new("missing-stock");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let role = AliasRole::ExpertLayersInRam.id();
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[
            ("general.architecture", json!("qwen4exp")),
            ("qwen4exp.block_count", json!(48)),
            ("qwen4exp.expert_count", json!(128)),
        ],
        &[("language_model.blk.0.ffn_gate_exps.weight", 0)],
        4 << 30,
    );
    let body = json!({"hostId":"box","values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999","EXTRA_ARGS":"--cpu-moe","FIT":"0"}});
    let stock = plan(&app, &body);
    scalar_part(&app, &table, role);
    let old = plan(&app, &body);
    assert!(old["parts"].as_array().unwrap().iter().any(|r| r["role"] == role && r["bytes"].is_null()));
    assert_eq!(old["train"]["argv"], stock["train"]["argv"]);
    assert!(old["train"]["argv"].as_array().unwrap().contains(&json!("--cpu-moe")));
    assert!(old["need"]["weightsMiB"].as_f64().unwrap() >= 4096.);
    assert!(old["train"]["memory"]["ramWeightsBytes"].is_null());
    let field = CellRamPlan::of(&app, &body["config"], "box", &PlannedCell::Unnamed);
    assert_eq!(field["need"]["weightsMiB"], old["need"]["weightsMiB"]);
}

#[test]
fn review_seven_scalar_roles_offer_field_edits_only_without_an_engine_id() {
    let folder = TestFolder::new("no-place");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    for role in [AliasRole::LazyMode, AliasRole::ExpertLayersInRam] {
        scalar_part(&app, &table, role.id());
    }
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(48))],
        &[("per_layer_token_embd.weight", 0), ("blk.0.ffn_gate_exps.weight", 128)],
        512,
    );
    let body = json!({"hostId":"box","values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999"}});
    let preview = plan(&app, &body);
    assert_eq!(preview["parts"].as_array().unwrap().len(), 2);
    for part in preview["parts"].as_array().unwrap() {
        for lane in part["places"].as_array().unwrap() {
            assert_eq!(lane["may"], false);
            assert_eq!(lane["key"], "trainNoPlaces");
            assert_eq!(lane["params"]["engine"], preview["train"]["engineId"]);
            assert!(lane["fields"].is_null());
        }
    }
    let fields = CellRamPlan::of(&app, &body["config"], "box", &PlannedCell::Unnamed);
    assert!(fields["parts"].as_array().unwrap().iter().any(|r| r["places"].as_array().unwrap().iter().any(|l| l["may"] == true)));
}

#[test]
fn review_seven_no_matches_in_a_complete_set_leave_the_total_unknown() {
    let folder = TestFolder::new("empty-masks");
    let clock = HandClock::at(1000);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    let table = ready(&app);
    let role = AliasRole::ExpertLayersInRam.id();
    let first = "split-00001-of-00002.gguf";
    for (file, name) in [(first, "head"), ("split-00002-of-00002.gguf", "tail"), ("x.gguf", "other")] {
        gguf_file(&app.models_dir().join(file), &[("general.architecture", json!("qwen4exp"))], &[(name, 0)], 128);
    }
    for mask in [None, Some("never.*"), Some("tail"), None] {
        let mut alias = holder(&table, role).clone();
        if let Some(pattern) = mask {
            alias["part"]["masks"] = json!([pattern]);
        }
        app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &alias)).unwrap();
        clock.pass(6);
        let listing = crate::models::model_list::ModelList::of(&app).rows();
        let row =
            |name: &str| listing.iter().find(|r| r["path"] == name).unwrap_or_else(|| panic!("missing {name}: {listing:?}"));
        assert!(row("x.gguf")["ggufMeta"]["partSizes"][role].is_null());
        let split = row(first);
        let found = mask == Some("tail");
        assert_eq!(split["ggufMeta"]["partSizes"][role], json!(found.then_some(128)));
        assert_eq!(split["splitParts"][0]["partSizes"][role], json!(found.then_some(0)));
        assert_eq!(split["splitParts"][1]["partSizes"][role], json!(found.then_some(128)));
    }
}

#[path = "cycle/tests.rs"]
mod cycle;

#[test]
fn train_fixed_launch_previews_without_a_cell_or_writes() {
    let folder = TestFolder::new("draft-train");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let id = holder(&table, "experts-in-ram-gib")["id"].as_str().unwrap();
    let engine = peer_engine(&app, "0.8.0");
    crate::models::part_index::tests::Sample::with_meta(
        &app.models_dir().join("x.basalt"),
        &[("dense", 2 << 20, 20 << 30), ("experts", 21 << 30, 25 << 30)],
        48 << 30,
        br#"{"gguf_kv":{"general.architecture":"qwen4exp"}}"#,
    );
    let before = app.admin.read(Clone::clone);
    let mut body = json!({"hostId":"box","train":true,"engineId":engine,"values":{id:"20"},
        "config":{"RUNNER":"basalt","MODEL_FILE":"x.basalt","ENV":"USER_OPT=X"}});
    let preview = |body: &Value| CellRamPlan::asked(&app, body, "box", &PlannedCell::asked(body));
    assert_eq!(preview(&body).unwrap_err().answer()["key"], "trainFirst");
    body["placement"] = json!({"kind":"model","cards":[1]});
    let first = preview(&body).unwrap();
    assert_eq!(first["train"]["layout"]["primary"], 1);
    assert_eq!(first["train"]["memory"]["residentExpertsBytes"], 20_u64 << 30);
    assert!(first["parts"].as_array().unwrap().iter().any(|part| part["aliasId"] == id));
    body["config"] = first["train"]["config"].clone();
    body["values"] = first["train"]["values"].clone();
    body["placement"] = json!({"kind":"part","aliasId":id,"place":"ram","value":"12"});
    let edited = preview(&body).unwrap();
    assert_eq!(edited["train"]["memory"]["residentExpertsBytes"], 12_u64 << 30);
    assert!(edited["train"]["config"]["ENV"].as_str().unwrap().contains("USER_OPT=X"));
    body["placement"] = json!({"kind":"model","cards":[1,0],"mode":"peer"});
    assert!(preview(&body).is_err());
    assert_eq!(before, app.admin.read(Clone::clone));
}

#[test]
fn train_draft_is_not_available_to_a_viewer() {
    use crate::routes::AllRoutes;
    use crate::web::server::ServedOnce;
    let folder = TestFolder::new("draft-train-viewer");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let routes = AllRoutes::table().unwrap();
    app.auth.create_user("owner", "a-long-password", "admin", 1).unwrap();
    app.auth.create_user("reader", "a-long-password", "viewer", 2).unwrap();
    let account = app.auth.verify_login("reader", "a-long-password", "127.0.0.1", app.now()).unwrap();
    let session = app.auth.open_session(&account, "127.0.0.1", "test", app.now_whole()).unwrap();
    let body = json!({"hostId":"box","train":true,"config":{},"values":{},"engineId":"E33"}).to_string();
    let raw = format!(
        "POST /api/cell-ram-plan HTTP/1.1\r\nHost: board\r\nCookie: caravan_session={session}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let answer = ServedOnce::answer(&app, &routes, &raw).unwrap();
    assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
}
