use super::*;

#[test]
fn train_review_scalar_draft_cannot_skip_the_selector() {
    let folder = TestFolder::new("scalar-draft");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let draft = holder(&table, "draft-device")["id"].as_str().unwrap();
    let mut body = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999","SPEC_DRAFT_MODEL_FILE":"d.gguf"},"values":{}});
    assert!(Train::for_save(&app, &body, "box").unwrap().is_none());
    for value in ["9", "0", "1"] {
        body["values"][draft] = json!(value);
        assert!(Train::for_save(&app, &body, "box").is_err());
    }
    body["placement"] = json!({"kind":"draft","place":"card","card":0});
    let proposal = plan(&app, &body);
    assert!(proposal["train"]["argv"].as_array().unwrap().windows(2).any(|w| w == ["--device-draft", "CUDA1"]));
    body["config"]["EXTRA_ARGS"] = json!("--device-draft CUDA2");
    assert!(Train::for_save(&app, &body, "box").is_err());
}

#[test]
fn train_review_placed_experts_keep_fit_off() {
    let folder = TestFolder::new("placed-fit");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let id = holder(&table, "expert-layers-in-ram")["id"].as_str().unwrap();
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(2))],
        &[("blk.0.ffn_gate_exps.weight", 0)],
        128,
    );
    let mut body = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999"},"values":{},"placement":{"aliasId":id,"place":"ram"}});
    let picked = plan(&app, &body);
    body = json!({"hostId":"box","config":picked["train"]["config"],"values":picked["train"]["values"]});
    assert!(Train::for_save(&app, &body, "box").is_ok());
    for fit in [json!("1"), Value::Null, json!("")] {
        body["config"]["FIT"] = fit;
        assert!(Train::for_save(&app, &body, "box").is_err());
    }
    body["values"][id] = json!("1");
    assert!(Train::for_save(&app, &body, "box").is_ok());
}

#[test]
fn train_review_experts_follow_layer_numbers_not_file_order() {
    let folder = TestFolder::new("expert-slices");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let id = holder(&table, "expert-layers-in-ram")["id"].as_str().unwrap();
    let all = holder(&table, "all-experts-in-ram")["id"].as_str().unwrap();
    let path = app.models_dir().join("z.gguf");
    app.admin.saving(|doc| Topology::of(doc).hosts().get_mut("box").unwrap()["gpus"][1]["memoryFreeMiB"] = json!(16000));
    let meta =
        [("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(2)), ("qwen4exp.expert_count", json!(8))];
    gguf_file(
        &path,
        &meta,
        &[("blk.1.ffn_up_exps.weight", 0), ("blk.0.ffn_gate_exps.weight", 3 << 20), ("blk.0.ffn_up_shexp.weight", 4 << 20)],
        5 << 20,
    );
    let size = std::fs::metadata(&path).unwrap().len();
    let mut body = json!({"hostId":"box","config":{"MODEL_FILE":"z.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999","FIT":"0"},"values":{},"train":true});
    for (values, ram) in
        [(json!({id:"1"}), 1u64 << 20), (json!({id:"0"}), 0), (json!({id:"2"}), 4 << 20), (json!({all:true}), 4 << 20)]
    {
        body["values"] = values;
        let answer = plan(&app, &body);
        let mem = &answer["train"]["memory"];
        assert_eq!(mem["ramWeightsBytes"], ram, "{mem}");
        assert_eq!(
            mem["cards"][1]["weightsBytes"].as_u64().unwrap() + mem["cards"][1]["partsBytes"].as_u64().unwrap(),
            size - ram
        );
        assert_eq!(mem["cards"][0]["weightsBytes"], 0);
        if ram == 1 << 20 {
            let form = Train::prepare(&app, &body, "box").unwrap();
            let old = CellRamPlan::of(&app, &form.fields.to_value(), "box", &PlannedCell::Unnamed);
            assert_eq!(old["ram"]["reserveMiB"], 1, "a scalar without the layout uses the same block numbers");
        }
        if ram > 0 {
            assert_eq!(answer["ram"]["reserveMiB"], ram >> 20);
        }
    }
    body["values"] = json!({id:"1"});
    body["config"]["N_GPU_LAYERS"] = json!("1");
    let half = plan(&app, &body);
    let ram = (1_u64 << 20) + (size - (4 << 20)) / 2;
    assert_eq!(half["train"]["memory"]["ramWeightsBytes"], ram);
    assert_eq!(half["train"]["memory"]["cards"][1]["weightsBytes"], size - ram);
    assert_eq!(half["need"]["weightsMiB"], 1);
    assert_eq!(half["ram"]["reserveMiB"], 1);
    body["config"]["N_GPU_LAYERS"] = json!("999");
    // The alias already selected block zero. A later zero appends no rules and cannot undo the earlier one.
    for (flag, mib) in [("--cpu-moe", 4), ("-cmoe", 4), ("--n-cpu-moe=2", 4), ("--n-cpu-moe 0", 1)] {
        body["config"]["EXTRA_ARGS"] = json!(flag);
        let overridden = plan(&app, &body);
        assert_eq!(overridden["train"]["memory"]["ramWeightsBytes"], mib << 20, "{flag}");
        assert_eq!(overridden["train"]["memory"]["cards"][1]["weightsBytes"], size - (mib << 20));
    }
    body["config"]["EXTRA_ARGS"] = json!("");
    gguf_file(&path, &meta, &[("blk.1.ffn_up_shexp.weight", 0)], 128);
    let unknown = plan(&app, &body);
    assert!(unknown["train"]["memory"]["ramWeightsBytes"].is_null());
    assert!(unknown["train"]["memory"]["cards"][1]["weightsBytes"].is_null());
}

#[test]
fn train_review_peer_keeps_dense_and_cache_on_primary() {
    let folder = TestFolder::new("peer-dense");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let budget = holder(&table, "experts-in-ram-gib")["id"].as_str().unwrap();
    let version = "0.7.3-peer-aaec0942c";
    let engine = peer_engine(&app, version);
    app.admin.saving(|doc|{
        let mut topology=Topology::of(doc);
        let host=topology.hosts().get_mut("box").unwrap();
        host["installedEngines"]=json!([{"state":"installed","engine":"basalt","version":version,"path":"/fake","commit":"aaec0942c50a7c5877833cab6fc7a8b99df29564","peerAmpere":true}]);
        host["cpu"]=json!({"ram":{"totalGb":32,"usedGb":0}});
        for gpu in host["gpus"].as_array_mut().unwrap(){gpu["memoryFreeMiB"]=json!(16000);}
    });
    crate::models::part_index::tests::Sample::with_meta(
        &app.models_dir().join("x.basalt"),
        &[("dense", 2 << 20, 20 << 30), ("experts", 21 << 30, 25 << 30)],
        48 << 30,
        br#"{"gguf_kv":{"general.architecture":"qwen4exp"}}"#,
    );
    let mut body = json!({"hostId":"box","engineId":engine,"config":{"RUNNER":"basalt","MODEL_FILE":"x.basalt","ENV":"CUDA_VISIBLE_DEVICES=1"},"values":{budget:"24"},"placement":{"kind":"model","cards":[1,0],"mode":"peer","shares":[1,3]}});
    let result = plan(&app, &body);
    let m = &result["train"]["memory"];
    assert_eq!(m["cards"][1]["weightsBytes"], 20_u64 << 30);
    assert_eq!(m["cards"][0]["weightsBytes"], 0);
    assert_eq!(m["cards"][1]["shortGiB"], 4.375);
    assert!(m["cards"][0]["shortGiB"].is_null());
    assert!(m["cards"][1]["totalBytes"].is_null());
    assert_eq!(m["residentExpertsBytes"], 24_u64 << 30);
    assert!(result["need"]["totalMiB"].is_null());
    assert_eq!(result["needVsBound"]["said"], "above");
    assert!(result["train"]["ramShortGiB"].as_f64().unwrap() >= 15.);
    assert!(Train::for_save(&app, &body, "box").is_ok());
    body["values"] = json!({});
    let unknown = plan(&app, &body);
    assert!(unknown["train"]["memory"]["ramWeightsBytes"].is_null());
    assert_eq!(unknown["needVsBound"]["said"], "needUnweighed");
    assert!(unknown["train"]["memory"]["ramLowerBytes"].as_u64().unwrap() >= 20_u64 << 30);
}

#[test]
fn train_review_glm_has_one_slot_even_after_return() {
    let folder = TestFolder::new("peer-slots");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let slots = holder(&table, "parallel")["id"].as_str().unwrap();
    let engine = peer_engine(&app, "0.7.3");
    crate::models::part_index::tests::Sample::with_meta(
        &app.models_dir().join("x.basalt"),
        &[("experts", 2 << 20, 4096)],
        4 << 20,
        br#"{"gguf_kv":{"general.architecture":"glm5next"}}"#,
    );
    let mut body = json!({"hostId":"box","engineId":engine,"config":{"RUNNER":"basalt","MODEL_FILE":"x.basalt","ENV":"CUDA_VISIBLE_DEVICES=1"},"values":{slots:"2"}});
    assert!(Train::for_save(&app, &body, "box").is_err());
    body["placement"] = json!({"kind":"model","cards":[1]});
    assert!(Train::for_save(&app, &body, "box").is_err());
    body["values"][slots] = json!("1");
    assert!(Train::for_save(&app, &body, "box").is_ok());
}

#[test]
fn train_review_kv_follows_model_before_and_after_a_move() {
    let folder = TestFolder::new("kv-formats");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let kv = holder(&table, "kv-cache")["id"].as_str().unwrap();
    let slots = holder(&table, "parallel")["id"].as_str().unwrap();
    let engine = peer_engine(&app, "0.7.3");
    for (arch, count) in [("deepseek41", "2"), ("ernie55", "1")] {
        let file = format!("{arch}.basalt");
        crate::models::part_index::tests::Sample::with_meta(
            &app.models_dir().join(&file),
            &[("experts", 2 << 20, 4096)],
            4 << 20,
            json!({"gguf_kv":{"general.architecture":arch}}).to_string().as_bytes(),
        );
        for format in ["int8", "fp16", "fp8", "q4_0", "k8v4"] {
            let valid = matches!(format, "fp8" | "fp16");
            let mut body = json!({"hostId":"box","engineId":engine,"config":{"RUNNER":"basalt","MODEL_FILE":file,"ENV":"CUDA_VISIBLE_DEVICES=1"},"values":{slots:count,kv:format}});
            assert_eq!(Train::for_save(&app, &body, "box").is_ok(), valid, "{arch} {format}");
            body["placement"] = json!({"kind":"model","cards":[1]});
            assert_eq!(Train::for_save(&app, &body, "box").is_ok(), valid, "{arch} {format} on return");
        }
    }
}

#[test]
fn residual_full_expert_count_reserves_the_balance_without_claiming_exact_bytes() {
    let folder = TestFolder::new("unknown-full");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    app.admin.saving(|doc| Topology::of(doc).hosts().get_mut("box").unwrap()["gpus"][1]["memoryFreeMiB"] = json!(16000));
    let row = holder(&table, "expert-layers-in-ram");
    let id = row["id"].as_str().unwrap();
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[
            ("general.architecture", json!("qwen4exp")),
            ("qwen4exp.block_count", json!(48)),
            ("qwen4exp.expert_count", json!(128)),
        ],
        &[("blk.0.ffn_gate_exps.weight", 0), ("other", 4 << 20)],
        12 << 20,
    );
    let body = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999","FIT":"0"},"values":{},"placement":{"aliasId":id,"place":"ram"}});
    let saved = plan(&app, &body);
    assert_eq!(saved["ram"]["reserveMiB"], 4);
    let mut req = json!({"hostId":"box","config":saved["train"]["config"],"values":saved["train"]["values"]});
    let mut changed = row.clone();
    changed["part"]["masks"] = json!(["never.*"]);
    app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &changed)).unwrap();
    let unknown = plan(&app, &req);
    assert_eq!(unknown["train"]["argv"], saved["train"]["argv"]);
    assert!(unknown["train"]["memory"]["ramWeightsBytes"].is_null());
    assert!(unknown["need"]["totalMiB"].is_null());
    assert_eq!(unknown["ram"]["reserveMiB"], 12);
    req["values"] = json!({});
    for (flag, amount) in [("--cpu-moe", 12), ("--n-cpu-moe 48", 12), ("-ncmoe=47", 0)] {
        req["config"]["EXTRA_ARGS"] = json!(flag);
        let answer = plan(&app, &req);
        assert_eq!(answer["need"]["weightsMiB"], amount, "{flag}");
        assert!(answer["train"]["memory"]["ramWeightsBytes"].is_null(), "{flag}");
    }
    app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, row)).unwrap();
    assert_eq!(plan(&app, &body)["ram"]["reserveMiB"], 4);
}

#[test]
fn residual_scalar_plan_requires_a_command_for_the_requested_place_on_its_id() {
    let folder = TestFolder::new("per-lane");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(48))],
        &[("blk.0.ffn_gate_exps.weight", 0), ("per_layer_token_embd.weight", 128)],
        512,
    );
    let mut body = json!({"hostId":"box","values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999"}});
    let engine = plan(&app, &body)["train"]["engineId"].as_str().unwrap().to_owned();
    body["engineId"] = json!(engine);
    for (role, word, target) in [
        ("lazy-mode", "off", "ssd"),
        ("lazy-mode", "on", "ram"),
        ("expert-layers-in-ram", "0", "ram"),
        ("expert-layers-in-ram", "48", "card"),
    ] {
        let original = holder(&table, role);
        let id = original["id"].as_str().unwrap();
        body["values"] = json!({id:word});
        // The legacy return patch clears the layer field that originally moved the experts.
        if target == "card" {
            body["config"]["N_CPU_MOE"] = json!(word);
        }
        let mut missing = original.clone();
        missing["commands"][&engine]["places"][target] = json!([]);
        for enabled in [true, false, true] {
            let row = if enabled { original } else { &missing };
            app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, row)).unwrap();
            let config = Train::scalar_config(&app, &body, body["config"].clone()).unwrap();
            let scalar = CellRamPlan::scalar(&app, &config, "box", &PlannedCell::Unnamed, &engine).unwrap();
            let joint = plan(&app, &body);
            for (result, key) in [(&scalar, if target == "ssd" { "disk" } else { target }), (&joint, target)] {
                let part = result["parts"].as_array().unwrap().iter().find(|p| p["role"] == role || p["aliasId"] == id).unwrap();
                let lanes = part["places"].as_array().unwrap();
                let lane = lanes.iter().find(|l| l["place"] == key && (key != "card" || l["card"] == 1)).unwrap();
                assert_eq!(lane["may"], enabled, "{role} {word} {key} {lane}");
                if !enabled {
                    assert_eq!(lane["key"], "trainNoPlace");
                    assert_eq!(lane["params"]["place"], target);
                    assert_eq!(lane["params"]["engine"], engine);
                    assert!(lane["fields"].is_null());
                }
            }
        }
    }
}

#[test]
fn final_train_expert_prefix_owns_its_ranges_in_dictionary_order() {
    let folder = TestFolder::new("ordered-parts");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let expert = holder(&table, "expert-layers-in-ram");
    let exp = expert["id"].as_str().unwrap();
    let mut lazy = holder(&table, "lazy-mode").clone();
    let id = lazy["id"].as_str().unwrap().to_owned();
    let path = app.models_dir().join("x.gguf");
    gguf_file(
        &path,
        &[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(2)), ("qwen4exp.expert_count", json!(8))],
        &[
            ("blk.1.ffn_up_exps.weight", 0),
            ("blk.0.ffn_gate_exps.weight", 3 << 20),
            ("per_layer_token_embd.weight", 4 << 20),
            ("other", 6 << 20),
        ],
        8 << 20,
    );
    let size = std::fs::metadata(path).unwrap().len();
    lazy["part"]["masks"] = json!(["per_layer_token_embd.weight", "blk.*.ffn_*"]);
    app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &lazy)).unwrap();
    let mut b = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999","FIT":"0"},
        "values":{},"placement":{"aliasId":id,"place":"ssd"}});
    for first in [true, false] {
        if !first {
            app.admin
                .saving(|doc| Aliases::move_alias(doc, &app.runners, &json!({"id":id,"group":expert["group"],"before":exp})))
                .unwrap();
        }
        for (value, mib) in [(json!({"place":"ram","value":"2","layers":2}), 4), (json!("1"), 1)] {
            b["values"][exp] = value;
            let result = plan(&app, &b);
            let ram = if first { mib } else { 0 };
            assert_eq!(result["train"]["memory"]["ramWeightsBytes"], ram << 20);
            assert_eq!(result["train"]["memory"]["diskParts"][&id], (6 - ram) << 20);
            assert_eq!(result["need"]["weightsMiB"], ram);
            assert_eq!(result["train"]["memory"]["weightsBytes"], size - (6 << 20));
        }
    }
}

#[test]
fn final_train_lazy_place_flag_must_agree_at_edit_and_start() {
    let folder = TestFolder::new("lazy-flag");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let mut lazy = holder(&table, "lazy-mode").clone();
    let id = lazy["id"].as_str().unwrap().to_owned();
    let eid = app.admin.read(|doc| EngineIds::first_of_engine(doc, &app.runners, "llama-server")).unwrap().unwrap().number;
    let draft = |r: &Value| app.admin.read(|doc| Aliases::preview(doc, &app.runners, r)).unwrap();
    for (place, words) in
        [("ssd", json!(["--lazy-mode", "off"])), ("ram", json!(["-lzm=on"])), ("ssd", json!(["--lazy-mode=auto"]))]
    {
        lazy["commands"][&eid]["places"][place] = words;
        let preview = draft(&lazy);
        assert_eq!(preview["refusal"]["key"], "trainLazyFlag", "{preview}");
        assert!(app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &lazy)).is_err());
        lazy = holder(&table, "lazy-mode").clone();
    }
    for words in [json!(["--lazy-mode=on"]), json!(["--custom", "off"])] {
        lazy["commands"][&eid]["places"]["ssd"] = words;
        assert_eq!(draft(&lazy)["ok"], true);
    }
    app.admin.saving(|doc| doc["paramEntries"][&id]["commands"][&eid]["places"]["ssd"] = json!(["--lazy-mode", "off"]));
    let records = app.admin.read(|doc| Aliases::list(doc, &app.runners)).unwrap();
    assert_eq!(holder(&records, "lazy-mode")["id"], id);
    let b = json!({"hostId":"box","engineId":eid,"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1"},"values":{id:{"place":"ssd","value":"on"}}});
    assert!(Train::for_save(&app, &b, "box").is_err());
}

#[test]
fn final_train_zero_experts_follow_layers_not_the_previous_gpu() {
    let folder = TestFolder::new("follow-experts");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let id = holder(&table, "expert-layers-in-ram")["id"].as_str().unwrap();
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(48))],
        &[("blk.0.ffn_up_exps.weight", 0)],
        1024,
    );
    let mut b = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999","FIT":"0"},"values":{id:{"place":"card","card":1,"value":"0"}}});
    for cards in [json!([0]), json!([]), json!([1, 0])] {
        b["placement"] =
            if cards == json!([]) { json!({"kind":"model","place":"ram"}) } else { json!({"kind":"model","cards":cards}) };
        let moved = plan(&app, &b);
        assert_eq!(moved["train"]["layout"]["cards"], cards);
        assert!(moved["train"]["argv"].as_array().unwrap().windows(2).any(|w| w == ["--n-cpu-moe", "0"]));
        let saved = json!({"hostId":"box","config":moved["train"]["config"],"values":moved["train"]["values"]});
        assert_eq!(plan(&app, &saved)["train"]["argv"], moved["train"]["argv"]);
    }
    b["placement"] = json!({"kind":"model","cards":[9]});
    assert!(Train::for_save(&app, &b, "box").is_err());
}

#[test]
fn final_train_changed_bytes_count_one_path_per_destination() {
    let folder = TestFolder::new("joint-size");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    ready(&app);
    for (file, n) in [("x.gguf", 1024), ("p.gguf", 256), ("d.gguf", 128)] {
        std::fs::write(app.models_dir().join(file), vec![0; n]).unwrap();
    }
    for (draft, amount) in [("d.gguf", 1408), ("x.gguf", 1280), ("p.gguf", 1280)] {
        let b = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","MMPROJ_FILE":"p.gguf","OFFLOAD_MMPROJ":"1","SPEC_DRAFT_MODEL_FILE":draft},"values":{},"placement":{"kind":"model","cards":[0]}});
        let train = &plan(&app, &b)["train"];
        assert_eq!(train["changes"].as_array().unwrap().len(), 3);
        assert_eq!(train["changedBytes"], amount);
    }
}

#[test]
fn typed_experts_follow_the_tensor_override_in_both_plans() {
    let folder = TestFolder::new("typed-experts");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let all = holder(&table, "all-experts-in-ram")["id"].as_str().unwrap();
    let first = holder(&table, "expert-layers-in-ram")["id"].as_str().unwrap();
    app.admin.saving(|doc| Topology::of(doc).hosts().get_mut("box").unwrap()["gpus"][1]["memoryFreeMiB"] = json!(16000));
    let names = (0..40).map(|n| format!("blk.{n}.ffn_up_exps.weight")).collect::<Vec<_>>();
    let tensors = names.iter().enumerate().map(|(n, name)| (name.as_str(), (n as u64 * 150) << 20)).collect::<Vec<_>>();
    let meta =
        [("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(40)), ("qwen4exp.expert_count", json!(8))];
    gguf_file(&app.models_dir().join("x.gguf"), &meta, &tensors, 6000 << 20);
    let mut wrong = Vec::new();
    for (flags, values, mib) in [
        ("--cpu-moe -ot 'blk[.](2[5-9]|3[0-9])[.]ffn_.*_exps.*=CUDA0'", json!({}), 6000_u64),
        ("-ot 'blk[.](2[5-9]|3[0-9])[.]ffn_.*_exps.*=CUDA0' --cpu-moe", json!({}), 3750),
        ("--cpu-moe --override-tensor=.*_exps.*=CUDA0", json!({}), 6000),
        ("--override-tensor=.*_exps.*=CUDA0 -cmoe", json!({}), 0),
        ("--n-cpu-moe 3 -ot blk.1.ffn_up_exps=CUDA0", json!({}), 450),
        ("-ot blk.1.ffn_up_exps=CUDA0 -ncmoe=3", json!({}), 300),
        ("-ot blk.1.ffn_up_exps=CPU", json!({}), 150),
        ("--cpu-moe -ot other=CUDA0", json!({}), 6000),
        ("-ot .*_exps=CUDA0,.*_exps=CPU", json!({}), 0),
        ("-ot .*_exps=CPU -ot .*_exps=CUDA0", json!({}), 6000),
        ("-ot .*_exps=CUDA0", json!({all:true}), 6000),
        ("-ot .*_exps=CUDA0", json!({first:"3"}), 450),
    ] {
        let body = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999","FIT":"0","EXTRA_ARGS":flags},"values":values,"train":true});
        let answer = plan(&app, &body);
        let form = Train::prepare(&app, &body, "box").unwrap();
        let plain = CellRamPlan::of(&app, &form.fields.to_value(), "box", &PlannedCell::Unnamed);
        let got =
            json!([answer["train"]["memory"]["ramWeightsBytes"], answer["need"]["weightsMiB"], plain["need"]["weightsMiB"]]);
        if got != json!([mib << 20, mib, mib]) {
            wrong.push(json!([flags, values, mib, got]));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn typed_expert_words_say_where_the_whole_part_is() {
    let folder = TestFolder::new("typed-place");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let id = holder(&table, "expert-layers-in-ram")["id"].as_str().unwrap();
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(2)), ("qwen4exp.expert_count", json!(8))],
        &[("blk.0.ffn_up_exps.weight", 0), ("blk.1.ffn_up_exps.weight", 128)],
        256,
    );
    for (flags, place) in [
        ("--cpu-moe", json!("ram")),
        ("--n-cpu-moe=2", json!("ram")),
        ("-ncmoe 1", Value::Null),
        ("-ot '(?=blk).*_exps=CUDA0' --cpu-moe", Value::Null),
        ("--cpu-moe -ot '(?=blk).*_exps=CUDA0'", json!("ram")),
        ("-ot .*_exps=CUDA0 --cpu-moe", json!("card")),
        ("--n-cpu-moe 0", json!("card")),
    ] {
        let body = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999","FIT":"0","EXTRA_ARGS":flags},"values":{},"train":true});
        let answer = plan(&app, &body);
        let row = answer["parts"].as_array().unwrap().iter().find(|r| r["aliasId"] == id).unwrap();
        assert_eq!(row["now"]["place"], place, "{flags}: {row}");
    }
}

#[test]
fn unknown_placement_keeps_the_expert_budget_in_the_form_and_start() {
    let folder = TestFolder::new("expert-budget");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let table = ready(&app);
    let id = holder(&table, "expert-layers-in-ram")["id"].as_str().unwrap();
    app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let host = topology.hosts().get_mut("box").unwrap();
        host["cpu"]["ram"] = json!({"totalGb":64,"usedGb":1});
        host["gpus"][1]["memoryFreeMiB"] = json!(16000);
        *host = crate::tests::PinsHeld::in_record(&app.runners, host.clone());
    });
    let names = (0..40).map(|n| format!("blk.{n}.ffn_up_exps.weight")).collect::<Vec<_>>();
    let tensors = names.iter().enumerate().map(|(n, name)| (name.as_str(), (n as u64 * 150) << 20)).collect::<Vec<_>>();
    let meta =
        [("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(40)), ("qwen4exp.expert_count", json!(8))];
    gguf_file(&app.models_dir().join("x.gguf"), &meta, &tensors, 8000 << 20);
    let mut wrong = Vec::new();
    for (flags, measured, amount) in [
        ("-ot '(?=blk).*_exps=CUDA0' --cpu-moe", None, 8000_u64),
        ("-ot 'blk.0.ffn_up_exps=CPU_REPACK' --cpu-moe", None, 8000_u64),
        ("--n-cpu-moe 3 -ot 'blk.30.ffn_up_exps=CPU_REPACK'", None, 450_u64),
        ("-ot 'blk.*_exps=CPU_REPACK'", None, 0_u64),
        ("-ot 'blk.0.ffn_up_exps=CPU' -ot 'blk.30.ffn_up_exps=CPU_REPACK'", None, 150),
        ("--cpu-moe -ot '(?=blk).*_exps=CUDA0'", Some(8000_u64), 8000_u64),
        ("-ot .*_exps=CUDA0 -ot bad=UNKNOWN", Some(0), 0),
        ("--n-cpu-moe 3", Some(450), 450),
    ] {
        let body = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999","FIT":"0","EXTRA_ARGS":flags},"values":{},"train":true});
        let answer = plan(&app, &body);
        let train = &answer["train"];
        let plain = CellRamPlan::of(&app, &train["config"], "box", &PlannedCell::Unnamed);
        let start = json!({"hostId":"box","cellId":"c22100","modelPath":"x.gguf","config":train["config"],"values":train["values"],"engineId":train["engineId"]});
        let request = crate::fleet::start::ScoutStart::of(&app).payload(&start).unwrap();
        let row = answer["parts"].as_array().unwrap().iter().find(|r| r["aliasId"] == id).unwrap();
        let reserve = (amount != 0).then_some(amount);
        let fit = if measured.is_some() { "fits" } else { "needUnweighed" };
        let form = |p: &Value| json!([p["ram"]["reserveMiB"], p["need"]["weightsMiB"], p["needVsBound"]["said"]]);
        let got = json!([
            form(&plain),
            form(&answer),
            request["ram"]["reserveMiB"],
            request["ram"]["need"]["weightsMiB"],
            train["memory"]["ramWeightsBytes"]
        ]);
        let want = json!([[reserve, amount, fit], [reserve, amount, fit], reserve, amount, measured.map(|m| m << 20)]);
        if got != want || (measured.is_none() && !row["now"]["place"].is_null()) {
            wrong.push(json!([flags, got, want, row["now"]["place"]]));
        }
    }
    app.admin.saving(|doc| Topology::of(doc).hosts().get_mut("box").unwrap()["cpu"]["ram"] = json!({"totalGb":16,"usedGb":1}));
    gguf_file(&app.models_dir().join("unknown.gguf"), &meta, &[("blk.0.attn.weight", 0)], 8000 << 20);
    for (file, flags, expected) in [
        ("x.gguf", "-ot blk.*=CPU_REPACK --cpu-moe", "above"),
        ("x.gguf", "-ot blk.*=CPU_REPACK", "needUnweighed"),
        ("unknown.gguf", "-ot blk.*=CPU_REPACK", "needUnweighed"),
    ] {
        let config = json!({"MODEL_FILE":file,"DEVICE":"CUDA1","N_GPU_LAYERS":"999","FIT":"0","EXTRA_ARGS":flags});
        let plain = CellRamPlan::of(&app, &config, "box", &PlannedCell::Unnamed);
        let preview = plan(&app, &json!({"hostId":"box","config":config,"values":{},"train":true}));
        for answer in [plain, preview] {
            if answer["needVsBound"]["said"] != expected {
                wrong.push(json!([file, answer["needVsBound"]]));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
