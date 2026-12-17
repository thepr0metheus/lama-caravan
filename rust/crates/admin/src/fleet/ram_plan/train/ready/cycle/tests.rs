//! The layer-following zero must survive a change of layout and a full round trip through JSON.
use super::*;

fn returned(app: &App, disk: bool) -> (Value, String, String) {
    let table = ready(app);
    app.admin.saving(|doc| {
        for card in 0..2 {
            Topology::of(doc).hosts().get_mut("box").unwrap()["gpus"][card]["memoryFreeMiB"] = json!(16000);
        }
    });
    let exp = holder(&table, "expert-layers-in-ram")["id"].as_str().unwrap().to_owned();
    let mut lazy = holder(&table, "lazy-mode").clone();
    let id = lazy["id"].as_str().unwrap().to_owned();
    lazy["part"]["masks"] = json!(["per_layer_token_embd.weight", "blk.*.ffn_gate_exps*"]);
    app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &lazy)).unwrap();
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[("general.architecture", json!("qwen4exp")), ("qwen4exp.block_count", json!(48)), ("qwen4exp.expert_count", json!(8))],
        &[("blk.0.ffn_gate_exps.weight", 0), ("per_layer_token_embd.weight", 4 << 20), ("other", 9 << 20)],
        17 << 20,
    );
    let mut b = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":"999"},"values":{}});
    for step in [
        json!({"aliasId":exp,"place":"ram"}),
        json!({"aliasId":id,"place":if disk {"ssd"} else {"ram"}}),
        json!({"aliasId":exp,"place":"card","card":1}),
    ] {
        b["placement"] = step;
        let train = &plan(app, &b)["train"];
        b = json!({"hostId":"box","config":train["config"],"values":train["values"]});
    }
    (b, exp, id)
}

#[test]
fn final_cycle_preserves_the_first_mask_on_both_sides_of_a_split() {
    for disk in [false, true] {
        let folder = TestFolder::new("expert-cycle");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let (mut b, exp, lazy) = returned(&app, disk);
        let mut scalar = b.clone();
        scalar["values"][&exp] = json!("0");
        let plain = plan(&app, &scalar);
        let bytes = std::fs::metadata(app.models_dir().join("x.gguf")).unwrap().len();
        assert_eq!(plain["train"]["memory"]["weightsBytes"], bytes - (9 << 20));
        for cards in [json!([0]), json!([0, 1]), json!([0])] {
            b["placement"] = if cards == json!([0]) {
                json!({"kind":"model","cards":cards})
            } else {
                json!({"kind":"model","cards":cards,"mode":"row","shares":[3,2]})
            };
            let result = plan(&app, &b);
            let train = &result["train"];
            let mem = &train["memory"];
            assert_eq!(mem["weightsBytes"], bytes - (5 << 20));
            if disk {
                assert_eq!(mem["diskParts"][&lazy], 5 << 20);
                assert_eq!(mem["ramWeightsBytes"], 0);
            } else {
                assert_eq!(mem["ramWeightsBytes"], 5 << 20);
                assert_eq!(result["need"]["weightsMiB"], 5);
            }
            b = json!({"hostId":"box","config":train["config"],"values":train["values"]});
            let again = plan(&app, &b);
            assert_eq!(again["train"]["memory"], *mem);
            assert_eq!(again["train"]["argv"], train["argv"]);
        }
    }
}

#[test]
fn final_cycle_rejects_extra_expert_arguments_before_writing() {
    let folder = TestFolder::new("expert-conflict");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let (mut b, exp, _) = returned(&app, false);
    b["config"]["EXTRA_ARGS"] = json!("--n-cpu-moe 48");
    for target in [json!({"cards":[0]}), json!({"cards":[0,1]}), json!({"place":"ram"})] {
        b["placement"] = target;
        b["placement"]["kind"] = json!("model");
        let error = Train::for_save(&app, &b, "box").unwrap_err();
        assert_eq!(error.status, 409);
        assert!(error.message.contains("--n-cpu-moe"));
    }
    b.as_object_mut().unwrap().remove("placement");
    b["values"][exp] = json!("0");
    assert!(Train::for_save(&app, &b, "box").is_ok());
}

#[test]
fn final_cycle_following_is_only_for_a_placed_zero_without_a_gpu_selector() {
    let folder = TestFolder::new("expert-follow");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    let (mut b, exp, _) = returned(&app, false);
    b["placement"] = json!({"kind":"model","cards":[1,0]});
    let train = &plan(&app, &b)["train"];
    assert_eq!(train["values"][&exp], json!({"place":"card","followLayers":true,"value":"0"}));
    b = json!({"hostId":"box","config":train["config"],"values":train["values"]});
    for invalid in [
        json!({"place":"card","followLayers":true,"value":"1"}),
        json!({"place":"card","followLayers":true,"value":"0","card":9}),
        json!({"place":"ram","followLayers":true,"value":"0"}),
        json!({"place":"card","value":"0"}),
        json!({"place":"card","card":0,"value":"0"}),
    ] {
        b["values"][&exp] = invalid;
        assert!(Train::for_save(&app, &b, "box").is_err());
    }
    b["values"] = train["values"].clone();
    b["config"]["EXTRA_ARGS"] = json!("-ncmoe=48");
    assert_eq!(Train::for_save(&app, &b, "box").unwrap_err().status, 409);
    b["config"]["EXTRA_ARGS"] = json!("--verbose");
    assert!(Train::for_save(&app, &b, "box").is_ok());
    let table = app.admin.read(|doc| Aliases::list(doc, &app.runners)).unwrap();
    let mut alias = holder(&table, "expert-layers-in-ram").clone();
    alias["commands"][train["engineId"].as_str().unwrap()]["places"]["card"] =
        json!(["--n-cpu-moe", "0", "--expert-card", "{card}"]);
    app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &alias)).unwrap();
    assert_eq!(Train::for_save(&app, &b, "box").unwrap_err().status, 409);
}
