//! Entire candidate assembly on a private controller, with synthetic headers.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests name expected words and rows")]
use super::*;
use crate::domain::aliases::Aliases;
use crate::store::topology::Topology;
use crate::tests::{HandClock, TestApp, TestFolder, gguf_file};

fn machine(app: &App) {
    app.admin.saving(|doc| {
        Topology::of(doc).hosts().insert(
            "box".to_owned(),
            json!({"gpus":[
        {"index":0,"name":"GeForce RTX 3090","memoryFreeMiB":1},{"index":1,"name":"GeForce RTX 5090","memoryFreeMiB":2}],
        "cpu":{"ram":{"totalGb":4,"usedGb":3}}}),
        )
    });
    std::fs::create_dir_all(app.models_dir()).unwrap();
}

fn alias(app: &App, engine: &str, name: &str, template: Value, cmd: Value, part: Option<Value>) -> String {
    app.admin.saving(|doc| {
        let id = EngineIds::first_of_engine(doc, &app.runners, engine).unwrap().unwrap().number;
        let mut raw = json!({"name":name,"group":"tabMemory","comment":"test alias","template":template,"commands":{id:cmd}});
        if name != "new-part" {
            raw["role"] = json!(name);
        }
        if let Some(part) = part {
            raw["part"] = part;
        }
        Aliases::put(doc, &app.runners, &app.alias_ids, &raw).unwrap()["id"].as_str().unwrap().to_owned()
    })
}

fn multi(app: &App) -> [String; 4] {
    let number = |max| json!({"type":"number","integer":true,"min":0,"max":max});
    let put = |name, t, c| alias(app, "llama-server", name, t, c, None);
    [
        put("primary-gpu", number(255), json!({"words":["--main-gpu","{v}"]})),
        put("gpu-split-mode", json!({"type":"list"}), json!({"words":["--split-mode","{v}"],"choices":["layer","row","tensor"]})),
        put("gpu-split-proportions", json!({"type":"text"}), json!({"words":["--tensor-split","{v}"]})),
        put("draft-layers", number(999), json!({"words":["--gpu-layers-draft","{v}"]})),
    ]
}

#[test]
fn train_place_joint_move_order_return_and_refusals() {
    let folder = TestFolder::new("train-joint");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let [primary, mode, ratio, draft] = multi(&app);
    let path = app.models_dir().join("sample.gguf");
    gguf_file(&path, &[], &[("a", 0)], 32 << 20);
    let mut body = json!({"config":{"MODEL_FILE":"sample.gguf","DEVICE":"CUDA0","N_GPU_LAYERS":"999",
        "MMPROJ_FILE":"p.gguf","OFFLOAD_MMPROJ":"1","SPEC_DRAFT_MODEL_FILE":"d.gguf"},"values":{},
        "placement":{"kind":"model","cards":[1,0],"mode":"row","shares":[6,4]}});
    let moved = Train::prepare(&app, &body, "box").unwrap();
    let preview = moved.preview("box", &PlannedCell::Unnamed).unwrap();
    let out = &preview["train"];
    assert_eq!(out["changes"].as_array().unwrap().len(), 3);
    assert_eq!(out["config"]["DEVICE"], "CUDA1,CUDA0");
    assert_eq!(out["values"][&primary], "1");
    assert_eq!(out["values"][&mode], "row");
    assert_eq!(out["values"][&ratio], "6,4");
    let line = BuildLine::of(&app).local(&moved.fields, &moved.values, &moved.id, &moved.aliases, None).unwrap().shell_line();
    for phrase in ["--main-gpu 0", "--device-draft CUDA0", "--mmproj-device CUDA0", "--tensor-split 6,4"] {
        assert!(line.contains(phrase), "{phrase}: {line}");
    }
    let memory = &out["memory"];
    assert_eq!(memory["cards"][0]["cacheBytes"], 0);
    assert_eq!(
        memory["cards"][0]["weightsBytes"].as_u64().unwrap() + memory["cards"][1]["weightsBytes"].as_u64().unwrap(),
        memory["modelBytes"].as_u64().unwrap()
    );
    let mut saved = moved.candidate(&json!({}));
    assert_eq!(Train::prepare(&app, &saved, "box").unwrap().candidate(&json!({})), saved);
    saved["placement"] = json!({"kind":"model","place":"ram"});
    let mut ram = Train::prepare(&app, &saved, "box").unwrap().candidate(&json!({}));
    assert_eq!(ram["values"][&draft], "0");
    assert!(ram["values"].get(&mode).is_none() && ram["values"].get(&ratio).is_none());
    ram["placement"] = json!({"kind":"model","cards":[0]});
    let back = Train::prepare(&app, &ram, "box").unwrap().candidate(&json!({}));
    assert_eq!(back["values"][&draft], "0");
    assert_eq!(back["config"]["OFFLOAD_MMPROJ"], "0");
    for change in [
        json!({"cards":[0,0]}),
        json!({"cards":[0,2]}),
        json!({"cards":[0,1],"shares":[0,1]}),
        json!({"cards":[0,1],"mode":"pool"}),
        json!({"cards":[0],"mode":"row"}),
    ] {
        body["placement"] = change;
        body["placement"]["kind"] = json!("model");
        assert!(Train::prepare(&app, &body, "box").is_err());
    }
    body["placement"] = json!({"kind":"draft","place":"card","card":1});
    let draft_only = Train::prepare(&app, &body, "box").unwrap();
    assert_eq!(draft_only.model_cards(), [0]);
    assert_eq!(crate::domain::build_fields::CompanionCards::visible(&draft_only.fields), Some(vec![0, 1]));
    body["placement"] = json!({"kind":"projector","place":"card","card":1});
    let refusal = Train::prepare(&app, &body, "box").err().unwrap().answer();
    assert_eq!(refusal["error"], "projector needs model layers on GPU 1");
    assert_eq!(refusal["key"], "trainNeedsGpu");
    assert_eq!(refusal["params"], json!({"kind":"projector","card":"1"}));
}

#[test]
fn train_place_any_part_has_its_own_lanes_and_exact_size() {
    let folder = TestFolder::new("train-part");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    gguf_file(
        &app.models_dir().join("model.gguf"),
        &[("general.architecture", json!("llama")), ("llama.block_count", json!(40))],
        &[("a", 0), ("b", 64)],
        128,
    );
    let id = alias(
        &app,
        "llama-server",
        "new-part",
        json!({"type":"number","integer":true}),
        json!({"words":["--new","{v}"],"places":{"card":[],"ram":["--new","{layers}"],"ssd":["--from-disk"]}}),
        Some(json!({"masks":["a","a*"]})),
    );
    let mut body =
        json!({"values":{},"config":{"MODEL_FILE":"model.gguf","DEVICE":"CUDA1"},"placement":{"aliasId":id,"place":"ram"}});
    let candidate = Train::prepare(&app, &body, "box").unwrap();
    let plan = candidate.preview("box", &PlannedCell::Unnamed).unwrap();
    assert_eq!(plan["train"]["values"][&id]["value"], "40");
    let row = &plan["parts"][0];
    assert_eq!(row["bytes"], 64);
    assert_eq!(row["places"][0]["may"], false);
    assert_eq!(row["places"][3]["may"], true);
    body["config"]["EXTRA_ARGS"] = json!("--new=13");
    assert!(Train::prepare(&app, &body, "box").is_err());
    body["config"]["EXTRA_ARGS"] = json!("");
    body["placement"] = json!({"aliasId":id,"place":"card","card":1,"value":1});
    assert!(Train::prepare(&app, &body, "box").is_err());
}

#[test]
fn train_place_basalt_budget_uses_one_section_and_refuses_unconfirmed_pair() {
    let folder = TestFolder::new("train-basalt");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    crate::models::part_index::tests::Sample::pack(
        &app.models_dir().join("model.basalt"),
        &[("experts", 2 << 20, 2 << 20)],
        4 << 20,
    );
    let id = alias(
        &app,
        "basalt",
        "experts-in-ram-gib",
        json!({"type":"number","integer":true,"min":1,"max":4096}),
        json!({"words":["--resident-budget-gib","{v}"],"places":{"card":[],"ram":["--resident-budget-gib","{v}"],"ssd":[]}}),
        Some(json!({"masks":["experts"],"unit":"ГиБ"})),
    );
    let mut body = json!({"values":{},"config":{"RUNNER":"basalt","MODEL_FILE":"model.basalt","ENV":"CUDA_VISIBLE_DEVICES=1"},
        "placement":{"aliasId":id,"place":"ram","value":1}});
    let plan = Train::prepare(&app, &body, "box").unwrap().preview("box", &PlannedCell::Unnamed).unwrap();
    assert_eq!(plan["parts"][0]["bytes"], 2 << 20);
    let lanes = plan["parts"][0]["places"].as_array().unwrap();
    assert!(lanes.iter().any(|lane| lane["place"] == "ram" && lane["takesValue"] == true));
    let card = lanes.iter().find(|lane| lane["place"] == "card").unwrap();
    assert_eq!(card["key"], "trainNoPlace");
    assert_eq!(card["params"]["alias"], "experts-in-ram-gib");
    let partner = &plan["train"]["layout"]["partners"][0];
    assert_eq!(partner["error"], partner["reason"]);
    assert!(partner["key"].is_string());
    body["placement"]["value"] = json!(0);
    assert_eq!(Train::prepare(&app, &body, "box").err().unwrap().answer()["key"], "trainBudget");
    body["placement"] = json!({"kind":"model","cards":[1,0],"mode":"peer"});
    assert!(Train::prepare(&app, &body, "box").is_err());
}

#[test]
fn train_place_save_restart_and_no_write_on_refusal() {
    let folder = TestFolder::new("train-save");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let [primary, mode, ratio, _] = multi(&app);
    measured_gguf(&app);
    let mut ask = json!({"hostId":"box","values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0","N_GPU_LAYERS":"999"},
        "placement":{"kind":"model","cards":[1,0],"mode":"layer","shares":[3,1]}});
    let ops = crate::fleet::cell_ops::CellOps::of(&app);
    let preview = Train::prepare(&app, &ask, "box").unwrap().preview("box", &PlannedCell::Unnamed).unwrap();
    let plan = &preview["train"];
    let mem = &plan["memory"];
    assert_eq!(plan["changedBytes"], mem["modelBytes"]);
    let cache = mem["cacheBytes"].as_u64().unwrap();
    assert!(cache > 0);
    assert_eq!(mem["cards"][0]["cacheBytes"], cache / 4);
    assert_eq!(mem["cards"][1]["cacheBytes"], cache * 3 / 4);
    assert!(mem["cards"][0]["shortGiB"].as_f64().unwrap() > 0.);
    let saved = ops.save_config(&ask, "").unwrap();
    let id = saved["cellId"].as_str().unwrap();
    let read = || app.admin.read(|doc| doc["topology"]["serverSlots"][id].clone());
    let before = read();
    assert_eq!(before["config"]["DEVICE"], "CUDA1,CUDA0");
    assert_eq!(before["values"][&primary], "1");
    assert_eq!(before["values"][&mode], "layer");
    assert_eq!(before["values"][&ratio], "3,1");
    let start = ops.scout_start_body("box", id, &before, true).unwrap();
    assert_eq!(start["values"], plan["values"]);
    assert_eq!(
        Train::prepare(&app, &before, "box").unwrap().argv.unwrap(),
        serde_json::from_value::<Vec<String>>(plan["argv"].clone()).unwrap()
    );
    ask["cellId"] = json!(id);
    ask["placement"]["cards"] = json!([0, 3]);
    assert!(ops.save_config(&ask, "").is_err());
    assert_eq!(before, read());
}

#[test]
fn train_place_table_gates_and_generic_advice() {
    let folder = TestFolder::new("train-table");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    for arch in ["llama", "gemma4"] {
        gguf_file(&app.models_dir().join(format!("{arch}.gguf")), &[("general.architecture", json!(arch))], &[("table", 0)], 128);
    }
    let id = alias(
        &app,
        "llama-server",
        "lazy-mode",
        json!({"type":"list"}),
        json!({"words":["--lazy-mode","{v}"],"choices":["on","auto","off"],"places":{"card":[],"ram":["--lazy-mode","off"],"ssd":["--lazy-mode","on"]}}),
        Some(json!({"masks":["table"]})),
    );
    let load = alias(
        &app,
        "llama-server",
        "load-mode",
        json!({"type":"list"}),
        json!({"words":["--load-mode","{v}"],"choices":["mmap","none","auto"]}),
        None,
    );
    let mut ask =
        json!({"config":{"MODEL_FILE":"llama.gguf","DEVICE":"CUDA0"},"values":{},"placement":{"aliasId":id,"place":"ssd"}});
    let refused = |body: &Value| Train::prepare(&app, body, "box").err().unwrap().message;
    assert!(refused(&ask).contains("loader"));
    ask["config"]["MODEL_FILE"] = json!("gemma4.gguf");
    ask["values"][&load] = json!("none");
    assert!(refused(&ask).contains("mapped"));
    ask["values"][&load] = json!("mmap");
    let moved = Train::prepare(&app, &ask, "box").unwrap();
    assert_eq!(moved.values.json()[&id]["value"], "on");
    let now = json!({"place":"ram"});
    let fit = json!({"said":"above","needMiB":8200,"roomMiB":100,"boundMiB":8000});
    let mut lanes = [json!({"place":"ram","may":true}), json!({"place":"ssd","may":true})];
    assert_eq!(
        Train::advice(&now, &lanes, &fit).unwrap(),
        json!({"place":"ssd","card":null,"why":"ramShort","params":{"shortMiB":300}})
    );
    lanes[1]["may"] = json!(false);
    assert!(Train::advice(&now, &lanes, &fit).is_none());
}

#[test]
fn train_place_ordered_automatic_split_keeps_disk_companions() {
    let folder = TestFolder::new("train-auto");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let mut ask = json!({"values":{},"config":{"RUNNER":"strata-ds","STRATA_DEVICES":"CUDA0",
        "MODEL_FILE":"DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf",
        "STRATA_META_FILE":"meta.gguf","STRATA_ENGRAM_FILE":"engram.gguf","SPEC_DRAFT_MODEL_FILE":"dspark.gguf"},
        "placement":{"kind":"model","cards":[1,0]}});
    let candidate = Train::prepare(&app, &ask, "box").unwrap();
    let plan = candidate.preview("box", &PlannedCell::Unnamed).unwrap();
    assert_eq!(plan["train"]["layout"]["cards"], json!([1, 0]));
    assert!(candidate.argv.as_ref().unwrap().windows(2).any(|w| w == ["--cards", "1,0"]));
    for kind in ["engram", "meta"] {
        let row = plan["parts"].as_array().unwrap().iter().find(|r| r["kind"] == kind).unwrap();
        assert_eq!(row["now"]["place"], "disk");
    }
    ask["placement"]["shares"] = json!([1, 1]);
    assert!(Train::prepare(&app, &ask, "box").is_err());
    ask["placement"] = json!({"kind":"model","cards":[1]});
    assert_eq!(Train::prepare(&app, &ask, "box").unwrap().model_cards(), [1]);
}

fn review_part(app: &App, mask: &str) -> String {
    alias(
        app,
        "llama-server",
        "new-part",
        json!({"type":"number","integer":true}),
        json!({"words":["--x","{v}"],"places":{"card":[],"ram":["--x-ram"],"ssd":["--x-ssd"]}}),
        Some(json!({"masks":[mask]})),
    )
}

fn refused_everywhere(app: &App, body: &Value) {
    let ops = crate::fleet::cell_ops::CellOps::of(app);
    let preview = Train::prepare(app, body, "box").and_then(|candidate| candidate.preview("box", &PlannedCell::Unnamed));
    let start = ops.scout_start_body("box", "c0a1b2c40", body, true);
    let save = ops.save_config(body, "");
    assert!(
        preview.is_err() && start.is_err() && save.is_err(),
        "{body} preview={} start={} save={}",
        preview.is_ok(),
        start.is_ok(),
        save.is_ok()
    );
}

#[test]
fn train_review_pair_without_layout_checks_shares_and_rechecks_after_save() {
    let folder = TestFolder::new("train-final");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let [primary, mode, ratio, _] = multi(&app);
    let mut body = json!({"hostId":"box","train":true,"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1,CUDA0"},
        "values":{primary:"1",mode:"row",&ratio:"bad"}});
    refused_everywhere(&app, &body);
    body["values"][&ratio] = json!("2,1");
    let ops = crate::fleet::cell_ops::CellOps::of(&app);
    let save = ops.save_config(&body, "").unwrap();
    let id = save["cellId"].as_str().unwrap();
    let slot = app.admin.read(|doc| doc["topology"]["serverSlots"][id].clone());
    ops.scout_start_body("box", id, &slot, true).unwrap();
    app.admin.saving(|doc| Topology::of(doc).hosts().get_mut("box").unwrap()["gpus"][1]["available"] = json!(false));
    assert!(ops.scout_start_body("box", id, &slot, true).is_err());
}

#[test]
fn train_review_checks_the_remaining_model_for_a_part_gesture() {
    let folder = TestFolder::new("train-rest");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let id = review_part(&app, "expert");
    let mut body = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA8"},"values":{},
        "placement":{"aliasId":id,"place":"ram","value":1}});
    refused_everywhere(&app, &body);
    body["config"]["DEVICE"] = json!("CUDA0");
    for bad in ["00", "-2", "none", "1.1"] {
        body["config"]["N_GPU_LAYERS"] = json!(bad);
        refused_everywhere(&app, &body);
    }
    body["config"]["N_GPU_LAYERS"] = json!("auto");
    Train::prepare(&app, &body, "box").unwrap();
}

#[test]
fn train_review_explicit_expert_conflicts() {
    let folder = TestFolder::new("train-expert");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let expert = alias(
        &app,
        "llama-server",
        "expert-layers-in-ram",
        json!({"type":"number","integer":true,"min":0,"max":999}),
        json!({"words":["--n-cpu-moe","{v}"],"places":{"card":["--n-cpu-moe","0"],"ram":["--n-cpu-moe","{v}"],"ssd":[]}}),
        Some(json!({"masks":["expert"]})),
    );
    let all =
        alias(&app, "llama-server", "all-experts-in-ram", json!({"type":"boolean"}), json!({"on":["--cpu-moe"],"off":[]}), None);
    let mut body = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0"},"values":{&expert:{"place":"card","card":0,"value":"0"},&all:true}});
    refused_everywhere(&app, &body);
    body["placement"] = json!({"aliasId":expert,"place":"card","card":0});
    let fixed = Train::prepare(&app, &body, "box").unwrap().candidate(&json!({}));
    assert!(fixed["values"].get(&all).is_none());
    body["config"]["EXTRA_ARGS"] = json!("--n-gpu-layers 0");
    refused_everywhere(&app, &body);
}

#[test]
fn train_review_companion_flags_and_cache_conflicts() {
    let folder = TestFolder::new("train-controls");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    multi(&app);
    let req = json!({"values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0","MMPROJ_FILE":"p.gguf",
        "OFFLOAD_MMPROJ":"1","SPEC_DRAFT_MODEL_FILE":"d.gguf"},"placement":{"kind":"model","cards":[1,0],"mode":"row","shares":[3,1]}});
    let mut body = Train::prepare(&app, &req, "box").unwrap().candidate(&json!({"hostId":"box"}));
    for flag in ["--mmproj-device CUDA0", "--device-draft=CUDA0", "--no-kv-offload", "--n-gpu-layers 0"] {
        body["config"]["EXTRA_ARGS"] = json!(flag);
        refused_everywhere(&app, &body);
    }
}

#[test]
fn train_review_ratio_or_mode_does_not_move_companions() {
    let folder = TestFolder::new("train-shares");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    multi(&app);
    let mut req = json!({"values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0","MMPROJ_FILE":"p.gguf",
        "OFFLOAD_MMPROJ":"1","SPEC_DRAFT_MODEL_FILE":"d.gguf"}});
    for change in [
        json!({"kind":"model","cards":[1,0],"mode":"row","shares":[3,1]}),
        json!({"kind":"projector","place":"card","card":0}),
        json!({"kind":"draft","place":"card","card":0}),
        json!({"kind":"model","cards":[1,0],"mode":"row","shares":[2,1]}),
        json!({"kind":"model","cards":[1,0],"mode":"layer","shares":[2,1]}),
    ] {
        req["placement"] = change.clone();
        let candidate = Train::prepare(&app, &req, "box").unwrap();
        req = candidate.candidate(&json!({}));
        if change["shares"] == json!([2, 1]) {
            assert_eq!(req["config"]["trainLayout"], json!({"projector":0,"draft":0}));
            assert_eq!(candidate.changes.len(), 1);
        }
    }
}

#[test]
fn train_review_constant_needs_no_invented_scalar() {
    let folder = TestFolder::new("train-constant");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let id = review_part(&app, "expert");
    let mut req = json!({"values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0"}});
    for place in ["ram", "ssd", "ram"] {
        req["placement"] = json!({"aliasId":id,"place":place});
        let moved = Train::prepare(&app, &req, "box").unwrap();
        req = moved.candidate(&json!({"hostId":"box"}));
        assert_eq!(req["values"][&id], json!({"place":place}));
        let loaded = Train::prepare(&app, &req, "box").unwrap();
        assert!(loaded.argv.unwrap().contains(&format!("--x-{place}")));
    }
}

#[test]
fn train_review_missing_part_propagates_to_dependent_totals() {
    let folder = TestFolder::new("train-unknown");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    gguf_file(&app.models_dir().join("x.gguf"), &[], &[("expert", 0)], 256);
    let id = review_part(&app, "missing");
    let body =
        json!({"values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0"},"placement":{"aliasId":id,"place":"ram","value":1}});
    let out = Train::prepare(&app, &body, "box").unwrap().preview("box", &PlannedCell::Unnamed).unwrap();
    let mem = &out["train"]["memory"];
    assert!(mem["ramWeightsBytes"].is_null() && mem["cards"][0]["weightsBytes"].is_null(), "{mem}");
    assert_eq!(mem["cards"][1]["weightsBytes"], 0);
    // Even the cache alone exceeds the small host's bound. On a larger host a partial sum cannot prove a fit.
    assert!(out["need"]["totalMiB"].is_null());
    assert!(out["train"]["ramShortGiB"].as_f64().unwrap() > 0.);
    app.admin.saving(|doc| Topology::of(doc).hosts().get_mut("box").unwrap()["cpu"]["ram"]["totalGb"] = json!(32));
    let out = Train::prepare(&app, &body, "box").unwrap().preview("box", &PlannedCell::Unnamed).unwrap();
    assert!(out["train"]["ramShortGiB"].is_null());
    assert_eq!(out["needVsBound"]["said"], "needUnweighed");
}

#[test]
fn train_review_file_adds_memory_without_subtracting_main_weights() {
    let folder = TestFolder::new("train-file");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    for name in ["x.gguf", "p.gguf"] {
        gguf_file(&app.models_dir().join(name), &[], &[("expert", 0)], 256);
    }
    let id = alias(
        &app,
        "llama-server",
        "new-part",
        json!({"type":"file","extensions":[".gguf"]}),
        json!({"words":["--aux","{v}"],"places":{"card":["--aux","{v}","--aux-gpu","{card}"],"ram":["--aux-ram","{v}"],"ssd":[]}}),
        None,
    );
    let body = json!({"values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0"},"placement":{"aliasId":id,"place":"card","card":0,"value":"p.gguf"}});
    let out = Train::prepare(&app, &body, "box").unwrap().preview("box", &PlannedCell::Unnamed).unwrap();
    let size = std::fs::metadata(app.models_dir().join("p.gguf")).unwrap().len();
    let mem = &out["train"]["memory"];
    assert_eq!(out["train"]["changedBytes"], size);
    assert_eq!(mem["cards"][0]["partsBytes"], size);
    assert_eq!(mem["weightsBytes"], mem["modelBytes"]);
}

#[test]
fn train_review_ram_need_tracks_one_physical_slice() {
    let folder = TestFolder::new("train-short");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    app.admin.saving(|doc| {
        let mut t = Topology::of(doc);
        let host = t.hosts().get_mut("box").unwrap();
        host["cpu"]["ram"] = json!({"totalGb":14,"usedGb":1});
        host["gpus"][0]["memoryFreeMiB"] = json!(16000);
        *host = crate::tests::PinsHeld::in_record(&app.runners, host.clone());
    });
    gguf_file(&app.models_dir().join("x.gguf"), &[], &[("expert", 0)], 13 << 30);
    let id = review_part(&app, "expert");
    let plan = |place: &str| {
        let body = json!({"values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0","N_GPU_LAYERS":"999"},"placement":{"aliasId":id,"place":place,"value":1}});
        Train::prepare(&app, &body, "box").unwrap().preview("box", &PlannedCell::Unnamed).unwrap()
    };
    let (ram, disk) = (plan("ram"), plan("ssd"));
    assert_eq!(ram["needVsBound"]["said"], "above");
    assert_eq!(disk["needVsBound"]["said"], "fits");
    assert!(ram["train"]["ramShortGiB"].as_f64().unwrap() > 0.);
    assert_eq!(ram["parts"][0]["recommend"]["why"], "ramShort");
    for preview in [ram, disk] {
        let train = &preview["train"];
        let body = json!({"hostId":"box","cellId":"c22100","modelPath":"x.gguf","config":train["config"],"values":train["values"],"engineId":train["engineId"]});
        let start = crate::fleet::start::ScoutStart::of(&app).payload(&body).unwrap();
        assert_eq!(start["ram"]["need"], preview["need"]);
    }
}

#[test]
fn train_repeat_cannot_remove_the_saved_layout_check() {
    let folder = TestFolder::new("repeat-layout");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let [primary, mode, ratio, _] = multi(&app);
    let ops = crate::fleet::cell_ops::CellOps::of(&app);
    let mut body = json!({"hostId":"box","train":true,"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA1,CUDA0"},
        "values":{primary:"1",mode:"row",&ratio:"3,1"}});
    let saved = ops.save_config(&body, "").unwrap();
    let id = saved["cellId"].as_str().unwrap();
    body["cellId"] = json!(id);
    Coerce::take(&mut body, "train");
    body["values"][&ratio] = json!("bad");
    for flag in [None, Some(json!(false)), Some(Value::Null)] {
        if let Some(v) = flag {
            body["train"] = v;
        }
        assert!(ops.save_config(&body, "").is_err());
        let slot = app.admin.read(|doc| doc["topology"]["serverSlots"][id].clone());
        assert_eq!(slot["values"][&ratio], "3,1");
        ops.scout_start_body("box", id, &slot, true).unwrap();
    }
    body["values"][&ratio] = json!("2,1");
    ops.save_config(&body, "").unwrap();
    let slot = app.admin.read(|doc| doc["topology"]["serverSlots"][id].clone());
    assert!(Train::requested(&slot));
    body["placement"] = json!({"kind":"model","cards":[1]});
    ops.save_config(&body, "").unwrap();
}

#[test]
fn train_repeat_ram_requires_positive_expert_layers() {
    let folder = TestFolder::new("repeat-moe");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let id = alias(
        &app,
        "llama-server",
        "expert-layers-in-ram",
        json!({"type":"number","integer":true,"min":0,"max":999}),
        json!({"words":["--n-cpu-moe","{v}"],"places":{"card":["--n-cpu-moe","0"],"ram":["--n-cpu-moe","{v}"],"ssd":[]}}),
        Some(json!({"masks":["expert"]})),
    );
    let mut body = json!({"hostId":"box","config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0"},"values":{&id:{"place":"card","card":0,"value":"0"}}});
    Train::prepare(&app, &body, "box").unwrap();
    body["placement"] = json!({"aliasId":id,"place":"ram"});
    assert!(Train::prepare(&app, &body, "box").is_err());
    body["placement"]["value"] = json!(2);
    Train::prepare(&app, &body, "box").unwrap();
    Coerce::take(&mut body, "placement");
    body["values"][&id] = json!({"place":"ram","value":"0"});
    refused_everywhere(&app, &body);
    body["values"][&id] = json!("0");
    assert!(!Train::requested(&body));
}

fn train_repeat_memory(companion: &str, mask: Option<&str>) -> (Value, Value) {
    let folder = TestFolder::new(&format!("repeat-memory-{companion}-{mask:?}"));
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    multi(&app);
    app.admin.saving(|doc| {
        let mut t = Topology::of(doc);
        let host = t.hosts().get_mut("box").unwrap();
        host["cpu"]["ram"] = json!({"totalGb":14,"usedGb":1});
        for n in [0, 1] {
            host["gpus"][n]["memoryFreeMiB"] = json!(16000);
        }
        *host = crate::tests::PinsHeld::in_record(&app.runners, host.clone());
    });
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[
            ("general.architecture", json!("llama")),
            ("llama.block_count", json!(16)),
            ("llama.context_length", json!(8192)),
            ("llama.embedding_length", json!(4096)),
            ("llama.attention.head_count", json!(32)),
            ("llama.attention.head_count_kv", json!(4)),
        ],
        &[("expert", 0), ("layer", 128)],
        256,
    );
    std::fs::File::create(app.models_dir().join("big.gguf")).unwrap().set_len(13 << 30).unwrap();
    let mut body = json!({"hostId":"box","values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0","N_GPU_LAYERS":"999"},
        "placement":{"kind":"model","cards":[1,0],"mode":"row","shares":[3,1]}});
    body["config"][if companion == "draft" { "SPEC_DRAFT_MODEL_FILE" } else { "MMPROJ_FILE" }] = json!("big.gguf");
    let mut next = Train::prepare(&app, &body, "box").unwrap().candidate(&json!({"hostId":"box"}));
    next["placement"] = json!({"kind":companion,"place":"ram"});
    let mut next = Train::prepare(&app, &next, "box").unwrap().candidate(&json!({"hostId":"box"}));
    if let Some(mask) = mask {
        next["placement"] = json!({"aliasId":review_part(&app,mask),"place":if mask=="expert" {"ram"} else {"ssd"}});
    }
    let plan = Train::prepare(&app, &next, "box").unwrap().preview("box", &PlannedCell::Unnamed).unwrap();
    let train = &plan["train"];
    let start = json!({"hostId":"box","cellId":"c22100","modelPath":"x.gguf","config":train["config"],"values":train["values"],"engineId":train["engineId"]});
    let request = crate::fleet::start::ScoutStart::of(&app).payload(&start).unwrap();
    (plan, request)
}

#[test]
fn train_repeat_draft_with_no_other_weights() {
    let (plan, req) = train_repeat_memory("draft", None);
    assert_eq!(plan["need"]["draftMiB"], 13312);
    assert_eq!(plan["need"], req["ram"]["need"]);
    assert_eq!(plan["needVsBound"]["said"], "above");
    assert!(plan["need"]["totalMiB"].is_null());
}

#[test]
fn train_repeat_draft_beside_a_slice() {
    let (plan, req) = train_repeat_memory("draft", Some("expert"));
    assert_eq!(plan["need"]["draftMiB"], 13312);
    assert_eq!(plan["need"]["weightsMiB"], 1);
    assert_eq!(plan["need"], req["ram"]["need"]);
    assert_eq!(plan["needVsBound"]["said"], "above");
    assert_eq!(plan["need"]["cacheMiB"], 8192);
    assert!(plan["train"]["ramShortGiB"].as_f64().unwrap() > 0.);
}

#[test]
fn train_repeat_missing_slice_preserves_known_projector() {
    let (plan, req) = train_repeat_memory("projector", Some("missing"));
    assert_eq!(req["ram"]["reserveMiB"], 13312);
    assert_eq!(plan["need"], req["ram"]["need"]);
    assert_eq!(plan["need"]["weightsMiB"], 13312);
    assert!(plan["need"]["totalMiB"].is_null());
    assert!(plan["train"]["memory"]["weightsBytes"].is_null());
    assert_eq!(plan["needVsBound"]["said"], "above");
}

#[test]
fn train_repeat_a_draft_reusing_the_same_ram_file_is_not_a_second_weight() {
    let folder = TestFolder::new("repeat-duplicate-draft");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let [_, _, _, draft] = multi(&app);
    std::fs::File::create(app.models_dir().join("same.gguf")).unwrap().set_len(13 << 30).unwrap();
    let body = json!({"hostId":"box","train":true,"values":{draft:"0"},
        "config":{"MODEL_FILE":"same.gguf","SPEC_DRAFT_MODEL_FILE":"same.gguf","DEVICE":"none","N_GPU_LAYERS":"0"}});
    let plan = Train::prepare(&app, &body, "box").unwrap().preview("box", &PlannedCell::Unnamed).unwrap();
    assert_eq!(plan["train"]["memory"]["ramWeightsBytes"], 13_u64 << 30);
    assert_eq!(plan["need"]["draftMiB"], 0);
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
#[path = "ready/tests.rs"]
mod ready;

#[test]
fn train_review_cpu_keeps_the_model_balance_after_a_slice_is_placed() {
    let folder = TestFolder::new("train-cpu-balance");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    gguf_file(&app.models_dir().join("x.gguf"), &[], &[("expert", 0), ("layer", 128)], 256);
    let id = review_part(&app, "expert");
    let body = json!({"values":{},"config":{"MODEL_FILE":"x.gguf","N_GPU_LAYERS":"0"},"placement":{"aliasId":id,"place":"ram","value":1}});
    let out = Train::prepare(&app, &body, "box").unwrap().preview("box", &PlannedCell::Unnamed).unwrap();
    let mem = &out["train"]["memory"];
    assert_eq!(mem["ramWeightsBytes"], mem["modelBytes"]);
    assert_eq!(mem["weightsBytes"], mem["modelBytes"].as_u64().unwrap() - 128);
}

fn measured_gguf(app: &App) {
    gguf_file(
        &app.models_dir().join("x.gguf"),
        &[
            ("general.architecture", json!("llama")),
            ("llama.block_count", json!(16)),
            ("llama.context_length", json!(8192)),
            ("llama.embedding_length", json!(4096)),
            ("llama.attention.head_count", json!(32)),
            ("llama.attention.head_count_kv", json!(4)),
        ],
        &[("x", 0)],
        8 << 20,
    );
}

#[test]
fn replacement_counts_only_the_named_process_once_per_card() {
    let folder = TestFolder::new("train-replacement");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    multi(&app);
    measured_gguf(&app);
    let ask = json!({"hostId":"box","cellId":"c22100","values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0","N_GPU_LAYERS":"999"},
        "placement":{"kind":"model","cards":[1,0],"mode":"layer","shares":[3,1]}});
    let lanes = |pid: Value, other: i64, cell: PlannedCell| {
        app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let host = topology.hosts().get_mut("box").unwrap();
            host["gpus"][0]["uuid"] = json!("A");
            host["gpus"][1]["uuid"] = json!("B");
            host["llamaNodes"] = json!([{"id":"c22100","running":true,"pid":pid,"pids":[pid]},
                {"id":"c22101","running":true,"pid":other}]);
            host["computeApps"] = json!([{"pid":21,"gpuUuid":"A","usedMiB":3},{"pid":21,"gpuUuid":"A","usedMiB":3},
                {"pid":21,"gpuUuid":"B","usedMiB":7},{"pid":22,"gpuUuid":"A","usedMiB":900}]);
        });
        Train::prepare(&app, &ask, "box").unwrap().preview("box", &cell).unwrap()["train"]["memory"]["cards"].clone()
    };
    let named = PlannedCell::asked(&ask);
    let fresh = lanes(json!(21), 22, PlannedCell::Unnamed);
    let edited = lanes(json!(21), 22, named.clone());
    assert_eq!(edited[0]["freeMiB"], 1.0);
    for (i, mib) in [3., 7.].into_iter().enumerate() {
        assert_eq!(edited[i]["releaseMiB"], mib);
        assert_eq!(edited[i]["shortGiB"], fresh[i]["shortGiB"].as_f64().unwrap() - mib / 1024.);
    }
    for (pid, other) in [(Value::Null, 22), (json!(21), 21), (json!(99), 22)] {
        let unknown = lanes(pid, other, named.clone());
        assert_eq!(unknown[0]["releaseMiB"], Value::Null);
        assert_eq!(unknown[0]["shortGiB"], Value::Null);
    }
}

#[test]
fn draft_after_confirmed_stops_uses_one_report_and_each_charge_once() {
    let folder = TestFolder::new("train-evict");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    measured_gguf(&app);
    app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let host = topology.hosts().get_mut("box").unwrap();
        host["gpus"][0]["uuid"] = json!("A");
        host["gpus"][1]["uuid"] = json!("B");
        host["cpu"]["ram"] = json!({"usedGb":30,"totalGb":32});
        host["llamaNodes"] = json!([{"id":"c22100","running":true,"pid":21,"memory":{"chargeBytes":17179869184_u64}},
            {"id":"c22101","running":true,"pid":22}]);
        host["computeApps"] = json!([{"pid":21,"gpuUuid":"A","usedMiB":8192},{"pid":21,"gpuUuid":"A","usedMiB":8192},
            {"pid":22,"gpuUuid":"A","usedMiB":900}]);
    });
    let mut ask = json!({"train":true,"values":{},"config":{"MODEL_FILE":"x.gguf","DEVICE":"CUDA0","N_GPU_LAYERS":"999"}});
    let read = |body: &Value| CellRamPlan::asked(&app, body, "box", &PlannedCell::asked(body));
    let before = read(&ask).unwrap();
    ask["evict"] = json!([{"cellId":"c22100","pid":21}]);
    let after = read(&ask).unwrap();
    assert_eq!(after["train"]["memory"]["cards"][0]["freeMiB"], 8193., "{after}");
    assert_eq!(after["train"]["memory"]["cards"][1]["freeMiB"], 2.);
    assert!(before["train"]["ramShortGiB"].as_f64().unwrap() > 0.);
    assert_ne!(after["needVsBound"]["said"], "above");
    assert!(before["train"]["memory"]["cards"][0]["shortGiB"].as_f64().unwrap() > 0.);
    assert_eq!(after["train"]["memory"]["cards"][0]["shortGiB"], 0.);
    assert_eq!(read(&ask).unwrap(), after);
    app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let host = topology.hosts().get_mut("box").unwrap();
        host["computeApps"] = json!([{"pid":21,"gpuUuid":"A","usedMiB":1}]);
        host["llamaNodes"][0]["memory"] = Value::Null;
    });
    let small = read(&ask).unwrap();
    assert!(small["train"]["memory"]["cards"][0]["shortGiB"].as_f64().unwrap() > 0.);
    assert!(small["train"]["ramShortGiB"].as_f64().unwrap() > 0.);
    ask["evict"][0]["pid"] = json!(99);
    assert!(read(&ask).is_err());
    ask["evict"] = json!([{"cellId":"c22100","pid":21},{"cellId":"c22100","pid":21}]);
    assert!(read(&ask).is_err());
}

#[test]
fn draft_on_fields_preserves_absence_through_save() {
    let folder = TestFolder::new("train-on-fields");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    machine(&app);
    let body = json!({"train":true,"hostId":"box","config":{"RUNNER":"translate","TRANSLATE_MODEL":"nllb","ENV":"CUDA_VISIBLE_DEVICES=0"}});
    let plan = CellRamPlan::asked(&app, &body, "box", &PlannedCell::asked(&body)).unwrap();
    let save = json!({"hostId":"box","config":plan["train"]["config"],"engineId":plan["train"]["engineId"]});
    let candidate = Train::for_save(&app, &save, "box").unwrap().unwrap();
    assert_eq!(candidate["config"]["TRANSLATE_MODEL"], "nllb");
    assert_eq!(candidate["config"]["ENV"], "CUDA_VISIBLE_DEVICES=0");
    assert_eq!(candidate, save);
    let ops = crate::fleet::cell_ops::CellOps::of(&app);
    let saved = ops.save_config(&save, "").unwrap();
    let slot = app.admin.read(|doc| doc["topology"]["serverSlots"][saved["cellId"].as_str().unwrap()].clone());
    assert_eq!(slot["config"]["TRANSLATE_MODEL"], "nllb");
    assert!(slot.get("values").is_none());
}
