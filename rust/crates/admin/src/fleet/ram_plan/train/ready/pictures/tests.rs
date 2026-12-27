//! A fork added by link and its pictures (#758). Where the projector lies is one fact: the line says it, and the train, the sums, the
//! promise of the start and the refusals follow it.
use super::*;
use crate::domain::runner::{hold_fork, seeing_fork};

const PROJECTOR: u64 = 32 << 20;

/// A machine of two cards, the fork `sierra-fork` and the two files of a vision build: the whole of its model goes onto a card.
fn seeing(app: &App) {
    ready(app);
    hold_fork(app, "sierra-fork", &seeing_fork());
    let head = [("general.architecture", json!("gemma3")), ("gemma3.block_count", json!(2))];
    gguf_file(&app.models_dir().join("x.gguf"), &head, &[("blk.0.attn_q.weight", 0), ("blk.1.attn_q.weight", 1 << 20)], 2 << 20);
    std::fs::write(app.models_dir().join("p.gguf"), vec![0; PROJECTOR as usize]).unwrap();
}

/// A build of the fork on GPU 1 with `layers` layers there and its projector placed by the word `offload`; none is the field unsaid.
fn build(layers: &str, offload: Option<&str>) -> Value {
    let mut config =
        json!({"RUNNER":"sierra-fork","MODEL_FILE":"x.gguf","MMPROJ_FILE":"p.gguf","DEVICE":"CUDA1","N_GPU_LAYERS":layers});
    if let Some(word) = offload {
        config["OFFLOAD_MMPROJ"] = json!(word);
    }
    json!({"hostId":"box","values":{},"config":config})
}

fn row(out: &Value) -> Value {
    out["parts"].as_array().unwrap().iter().find(|row| row["kind"] == "projector").unwrap().clone()
}

fn says(out: &Value, word: &str) -> bool {
    out["train"]["argv"].as_array().unwrap().contains(&json!(word))
}

/// The four starts of the issue. The word of the line and the place of the wagon say the same, and the sums count the file once, there.
#[test]
fn a_fork_s_projector_stands_where_its_line_lays_it() {
    let folder = TestFolder::new("fork-pictures");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    seeing(&app);
    let (card, ram) = (json!({"place":"card","card":1}), json!({"place":"ram"}));
    let sums = |body: &Value| {
        let out = plan(&app, body);
        let memory = &out["train"]["memory"];
        let start = Train::prepare(&app, body, "box").unwrap().launch_ram(None).unwrap();
        let on_card = memory["cards"].as_array().unwrap().iter().find(|row| row["card"] == 1).unwrap()["partsBytes"].as_u64();
        (on_card.unwrap(), memory["ramWeightsBytes"].as_u64().unwrap(), start["need"]["weightsMiB"].as_f64().unwrap())
    };
    // The same build with no pictures: what the file adds, and where, is what is left of the sums.
    let mut blind = build("999", None);
    blind["config"]["MMPROJ_FILE"] = json!("");
    let blind = sums(&blind);
    assert_eq!(blind.0, 0, "no part beside the layers");
    for (layers, offload, at, word) in [
        ("999", None, &card, false),
        ("999", Some(""), &card, false),
        ("999", Some("1"), &card, false),
        ("999", Some("0"), &ram, true),
        ("0", None, &ram, false),
        ("0", Some("0"), &ram, false),
    ] {
        let body = build(layers, offload);
        let out = plan(&app, &body);
        let case = format!("{layers} layers on the card, OFFLOAD_MMPROJ={offload:?}");
        assert_eq!(&out["train"]["layout"]["projector"], at, "{case}: the train");
        assert_eq!((&row(&out)["now"], &row(&out)["bytes"]), (at, &json!(PROJECTOR)), "{case}: the wagon");
        assert_eq!(says(&out, "--no-mmproj-offload"), word, "{case}: the line");
        assert!(!says(&out, "--mmproj-offload") && !says(&out, "--mmproj-device"), "{case}: no word a fork may not know");
        if layers == "999" {
            let (on_card, in_ram) = if at == &ram { (0, PROJECTOR) } else { (PROJECTOR, 0) };
            let of = sums(&body);
            assert_eq!((of.0, of.1), (on_card, blind.1 + in_ram), "{case}: the sums of the train");
            assert_eq!(of.2, blind.2 + (in_ram >> 20) as f64, "{case}: what the start promises of the machine's memory");
        }
    }
}

/// The wagon goes between the card of its model and the memory, and what the drop writes the line says. The model moved into the memory
/// takes it along: no card is left, and no word has to say so.
#[test]
fn a_fork_s_projector_goes_into_the_memory_and_back_onto_the_card_of_its_model() {
    let folder = TestFolder::new("fork-pictures-moves");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    seeing(&app);
    let mut body = build("999", None);
    for (placement, word, place, says_off) in [
        (json!({"kind":"projector","place":"ram"}), "0", "ram", true),
        (json!({"kind":"projector","place":"card","card":1}), "1", "card", false),
        (json!({"kind":"model","place":"ram"}), "0", "ram", false),
    ] {
        body["placement"] = placement.clone();
        let out = plan(&app, &body);
        assert_eq!(out["train"]["config"]["OFFLOAD_MMPROJ"], word, "{placement}");
        assert_eq!(out["train"]["layout"]["projector"]["place"], place, "{placement}");
        assert_eq!(says(&out, "--no-mmproj-offload"), says_off, "{placement}");
        body = json!({"hostId":"box","values":out["train"]["values"],"config":out["train"]["config"]});
    }
}

/// No fork's line is known to take `--mmproj-device`: another card is refused in words before a start, at the drop, and where the build
/// carries the place from the engine it was on before.
#[test]
fn a_fork_s_projector_goes_onto_no_card_of_its_own() {
    let folder = TestFolder::new("fork-pictures-card");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    seeing(&app);
    let mut body = build("999", None);
    body["placement"] = json!({"kind":"projector","place":"card","card":0});
    let refusal = Train::prepare(&app, &body, "box").err().unwrap().answer();
    assert_eq!((&refusal["key"], &refusal["params"]), (&json!("trainNeedsGpu"), &json!({"kind":"projector","card":"0"})));
    for offload in [None, Some("1")] {
        let mut kept = build("999", offload);
        kept["config"]["trainLayout"] = json!({"projector":1});
        let refusal = Train::prepare(&app, &kept, "box").err().unwrap().answer();
        assert_eq!(
            (&refusal["key"], &refusal["params"]["kind"], &refusal["params"]["card"]),
            (&json!("trainSelector"), &json!("projector"), &json!("1"))
        );
        refused_everywhere(&app, &kept);
    }
}

/// The build's own words lead the field: where they say a flag of the projector, the train says so and names it, and promises no place.
#[test]
fn a_fork_s_own_words_about_its_projector_lead_the_field() {
    let folder = TestFolder::new("fork-pictures-own");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    seeing(&app);
    for offload in [None, Some("1")] {
        let mut body = build("999", offload);
        body["config"]["EXTRA_ARGS"] = json!("--no-mmproj-offload");
        let refusal = Train::prepare(&app, &body, "box").err().unwrap().answer();
        assert_eq!(refusal["key"], "partMoveOwnWords", "OFFLOAD_MMPROJ={offload:?}: {refusal}");
        assert_eq!(refusal["params"], json!({"field":"EXTRA_ARGS","flag":"--no-mmproj-offload"}));
    }
}

/// Compare the two saves with the same running build, as the board does after its first report.
fn projector_restart(name: &str, extra: Option<(&str, &str)>) {
    use crate::domain::assembly::AssemblyFields;
    use crate::fleet::server_cells::{RunEngine, ServerCells};

    let folder = TestFolder::new(name);
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
    seeing(&app);
    let fields = AssemblyFields::read(&app.runners).unwrap();
    let mut slot = build("999", extra.map(|_| "1"));
    if let Some((key, value)) = extra {
        Coerce::put(&mut slot["config"], key, json!(value));
    }
    let cell = "c0a1b2c3d";
    let report = json!({"llamaNodes":[{"id":cell,"running":true,"phase":"running","pid":41}]});
    app.admin.saving(|doc| {
        Topology::of(doc).slots().insert(cell.into(), slot.clone());
        RunEngine::follow(doc, &app.runners, Some(&fields), "box", (&Value::Null, &report), 1000);
        slot = Topology::of(doc).find_slot(cell).unwrap().clone();
    });
    let pending = |slot: &Value| app.admin.read(|doc| RunEngine::restart_pending(doc, &fields, slot));
    assert_eq!(pending(&slot), Some(false));
    let save = |slot: &mut Value, placement: Value| {
        let mut request = slot.clone();
        request["placement"] = placement;
        let train = Train::prepare(&app, &request, "box").unwrap();
        let candidate = train.candidate(&json!({}));
        slot["config"] = ServerCells::kept_config(&app.runners, &BuildFields::of_value(&candidate["config"]), None).to_value();
        slot["values"] = candidate["values"].clone();
    };
    save(&mut slot, json!({"kind":"projector","place":"ram"}));
    assert_eq!(Field::OFFLOAD_MMPROJ.in_value(&slot["config"]), Some(&json!("0")));
    assert_eq!(pending(&slot), Some(true), "moving off the card");
    if let Some((key, _)) = extra {
        assert!(slot["config"].get(key).is_none());
        save(&mut slot, json!({"kind":"projector","place":"card","card":1}));
        assert_eq!(pending(&slot), Some(false), "back on the same card without {key}");
    }
}

#[test]
fn projector_restart_ignores_the_controllers_folder() {
    projector_restart("projector-folder", Some(("LLAMA_MODELS_DIR", "/models")));
}

#[test]
fn projector_restart_ignores_the_leased_port() {
    projector_restart("projector-port", Some(("PORT", "22003")));
}

#[test]
fn projector_restart_keeps_an_explicit_off_when_the_default_is_on() {
    projector_restart("projector-default", None);
}
