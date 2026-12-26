//! Tests of issue #772: a start runs the model its engine's own field names, the one the preview of its line and the build's form show. The
//! model of an engine that keeps it in a field of its own was read from `MODEL_FILE` and from the record's `model`, the last `MODEL_FILE`
//! saved: a new build was refused as one with no model, and one moved to such an engine ran the model of the engine before.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::app::App;
use crate::config::shell::ShellSplit;
use crate::domain::build_fields::BuildFields;
use crate::domain::runner::{LINKED_FORK, hold_fork};
use crate::fleet::machine_cells::SlotModel;
use crate::tests::{PinsHeld, StandIn, TestApp, TestFolder};
use rules::ModelName;

/// A line of an engine ID's own that takes the build's model.
const LINE: &str = "{home}/bin/serve --model {model} --host {host} --port {port}";
const LLAMA_MODEL: &str = "/srv/models/first/M.gguf";
const VLLM_MODEL: &str = "/srv/models/second/M";
/// The engines whose field takes words of their own alone — a size of whisper's, a language, a voice engine — and never a path.
const OWN_WORDS: [&str; 3] = ["whisper", "moonshine", "voice-clone"];
/// How a start of a build with no model is refused.
const NO_MODEL: &str = "the launch line needs a model file or folder path — select one first";

/// An engine ID of `engine` that starts by `LINE`: its number.
fn on_own_line(app: &App, engine: &str) -> String {
    on_line(app, engine, LINE)
}

/// An engine ID of `engine` that starts by `command`: its number. On the version its package pins; an engine with no package names one.
fn on_line(app: &App, engine: &str, command: &str) -> String {
    let mut said = json!({"engine": engine, "launch": {"command": command, "health": "/health"}});
    if app.runners.plan(engine).is_none() {
        Coerce::put(&mut said, "version", json!({"kind": "exact", "value": "v1.0"}));
    }
    app.admin.saving(|doc| {
        let made = EngineIds::put(doc, &app.runners, &said).unwrap();
        made["engineId"]["number"].as_str().unwrap().to_string()
    })
}

/// The word after `--model` in the words of a line.
fn model_in(words: &[String]) -> Option<&String> {
    words.iter().skip_while(|word| *word != "--model").nth(1)
}

/// The model the preview shows of build `config` on engine ID `number`; none where it shows no words.
fn shown(app: &App, number: &str, config: &Value) -> Option<String> {
    let body = json!({"hostId": "box", "engineId": number, "config": config});
    let assets = AdapterAssets::of(app);
    let row = assets.launch_row(&body).unwrap().unwrap();
    let line = assets.preview(&row, &body, &BuildFields::of_value(config)).unwrap();
    model_in(&line.line.tokens).cloned()
}

/// The build `config` saved on engine ID `number` as the page saves it, into cell `cell` or a new one: its cell.
fn saved(app: &App, cell: Option<&str>, number: Option<&str>, config: &Value) -> String {
    let mut body = json!({"values": {}, "config": config});
    Coerce::put(&mut body, if cell.is_some() { "cellId" } else { "hostId" }, json!(cell.unwrap_or("box")));
    if let Some(number) = number {
        Coerce::put(&mut body, "engineId", json!(number));
    }
    CellOps::of(app).save_config(&body, "").unwrap()["cellId"].as_str().unwrap().to_string()
}

/// The request that starts cell `cell` on its machine.
fn request(app: &App, cell: &str) -> Value {
    let said = CellOps::of(app).start_request("box", cell);
    assert_eq!(said["ok"], json!(true), "it starts: {said}");
    said["request"].clone()
}

/// The start of `request` runs `model` alone: its line, the files its machine brings, and the model it is called by.
fn runs(request: &Value, model: &str) {
    let words = ShellSplit::split(request["command"].as_str().unwrap()).unwrap();
    assert_eq!(model_in(&words).map(String::as_str), Some(model), "the line: {request}");
    assert_eq!(request["modelFiles"], json!([model]), "the files the machine brings, on its fast disk too: {request}");
    assert_eq!(request["modelPath"], json!(model), "the model the run is called by: {request}");
}

#[test]
fn a_new_build_on_an_own_line_starts_with_the_model_of_its_engine_s_own_field() {
    let folder = TestFolder::new("start-model-new");
    let app = TestApp::over(&folder.path, &[]);
    PinsHeld::on(&app, "box");
    for (engine, config, model) in [
        ("llama-server", json!({"RUNNER": "llama-server", "MODEL_FILE": LLAMA_MODEL}), LLAMA_MODEL),
        ("vllm", json!({"RUNNER": "vllm", "VLLM_MODEL": VLLM_MODEL}), VLLM_MODEL),
        ("vllm", json!({"RUNNER": "vllm", "VLLM_MODEL": VLLM_MODEL, "MODEL_FILE": "", "CTX_SIZE": "8192"}), VLLM_MODEL),
        // An engine of no package, as an agent installs one: its builds keep their model in `MODEL_FILE`.
        ("lineengine", json!({"RUNNER": "lineengine", "MODEL_FILE": LLAMA_MODEL}), LLAMA_MODEL),
    ] {
        let number = on_own_line(&app, engine);
        assert_eq!(shown(&app, &number, &config).as_deref(), Some(model), "the preview shows it: {config}");
        let cell = saved(&app, None, Some(&number), &config);
        runs(&request(&app, &cell), model);
    }
}

/// Every engine of the program that names its model by a field a path may stand in, on a line of its own: the start's model is the preview's.
#[test]
fn the_start_and_the_preview_of_a_line_name_one_model_whatever_field_the_engine_keeps_it_in() {
    let folder = TestFolder::new("start-model-every-engine");
    let app = TestApp::over(&folder.path, &[]);
    PinsHeld::on(&app, "box");
    let mut own_fields = Vec::new();
    for runner in app.runners.all() {
        let (engine, Some(field)) = (runner.row().id, runner.row().model_field) else { continue };
        if OWN_WORDS.contains(&engine) {
            continue;
        }
        let number = on_own_line(&app, engine);
        let mut config = json!({"RUNNER": engine, "MODEL_FILE": LLAMA_MODEL});
        Coerce::put(&mut config, field, json!(VLLM_MODEL));
        // The record's word is the engine's of before: no start reads it here.
        let slot = json!({"hostId": "box", "engineId": number, "model": LLAMA_MODEL, "config": config, "values": {}});
        let body = CellOps::of(&app).scout_start_body("box", "c00000001", &slot, true).unwrap();
        assert_eq!(shown(&app, &number, &config).as_deref(), Some(VLLM_MODEL), "{engine}");
        runs(&ScoutStart::of(&app).payload(&body).unwrap(), VLLM_MODEL);
        if field != Field::MODEL_FILE.name() {
            own_fields.push(engine);
        }
    }
    assert!(own_fields.len() > 3, "engines with a field of their own were asked: {own_fields:?}");
}

#[test]
fn a_build_moved_to_another_engine_starts_with_the_model_of_the_engine_it_is_on_now() {
    let folder = TestFolder::new("start-model-moved");
    let app = TestApp::over(&folder.path, &[]);
    PinsHeld::on(&app, "box");
    let (llama, vllm) = (on_own_line(&app, "llama-server"), on_own_line(&app, "vllm"));
    let before = json!({"RUNNER": "llama-server", "MODEL_FILE": LLAMA_MODEL});
    let cell = saved(&app, None, Some(&llama), &before);
    runs(&request(&app, &cell), LLAMA_MODEL);

    // The page sends the field of the engine before empty.
    let after = json!({"RUNNER": "vllm", "VLLM_MODEL": VLLM_MODEL, "MODEL_FILE": ""});
    saved(&app, Some(&cell), Some(&vllm), &after);
    assert_eq!(shown(&app, &vllm, &after).as_deref(), Some(VLLM_MODEL));
    let start = request(&app, &cell);
    runs(&start, VLLM_MODEL);
    assert!(!start.to_string().contains(LLAMA_MODEL), "negative: nothing of the start names the model before: {start}");

    // The copies a group asks its fast disk for are the start's files, and so is what the machine keeps for its boot.
    let slot = app.admin.change(|doc| Topology::of(doc).slot(&cell));
    let unchecked = CellOps::of(&app).scout_start_body("box", &cell, &slot, false).unwrap();
    runs(&ScoutStart::of(&app).payload(&unchecked).unwrap(), VLLM_MODEL);

    // And back: the model of llama-server again.
    saved(&app, Some(&cell), Some(&llama), &before);
    runs(&request(&app, &cell), LLAMA_MODEL);
}

#[test]
fn a_build_whose_engine_s_own_field_names_no_model_is_refused_and_never_runs_the_model_before() {
    let folder = TestFolder::new("start-model-none");
    let app = TestApp::over(&folder.path, &[]);
    PinsHeld::on(&app, "box");
    let (llama, vllm) = (on_own_line(&app, "llama-server"), on_own_line(&app, "vllm"));
    let cell = saved(&app, None, Some(&llama), &json!({"RUNNER": "llama-server", "MODEL_FILE": LLAMA_MODEL}));
    let none = json!({"RUNNER": "vllm", "VLLM_MODEL": "", "MODEL_FILE": ""});
    saved(&app, Some(&cell), Some(&vllm), &none);
    assert_eq!(shown(&app, &vllm, &none), None, "the preview shows no line");
    let said = CellOps::of(&app).start_request("box", &cell);
    assert!(said["error"].as_str().is_some_and(|words| words.contains("no saved model")), "{said}");
    let slot = app.admin.change(|doc| Topology::of(doc).slot(&cell));
    let unchecked = CellOps::of(&app).scout_start_body("box", &cell, &slot, false).unwrap();
    let refused = ScoutStart::of(&app).payload(&unchecked).unwrap_err();
    assert!(refused.message.contains("modelPath is required"), "the request for the boot too: {}", refused.message);
}

/// A size of whisper's, a language, a checkpoint of the translator's table, a voice engine: a word of the engine's own names no file, and a line that
/// takes the model has none to take. Its start is refused for lack of a model path, before its machine is asked: it looked for a folder of that
/// name, and the start ended there as a download that did not come. So is the request the machine would keep for its boot.
#[test]
fn a_line_that_takes_the_model_is_refused_where_the_field_holds_a_word_of_the_engine_s_own() {
    let folder = TestFolder::new("start-model-word");
    let app = TestApp::over(&folder.path, &[]);
    PinsHeld::on(&app, "box");
    let scout = StandIn::scout("box", |_| StandIn::answer("200 OK", "", br#"{"ok": true, "port": 25001}"#));
    app.admin.saving(|doc| Coerce::put(&mut Topology::of(doc).hosts()["box"], "agentUrl", json!(scout.address())));
    let press = |cell: &str| CellOps::of(&app).action(&json!({"cellId": cell, "action": "start", "force": true}));
    for (engine, config) in [
        ("whisper", json!({"RUNNER": "whisper", "WHISPER_MODEL": "large-v3-turbo"})),
        ("moonshine", json!({"RUNNER": "moonshine", "MOONSHINE_MODEL": "en"})),
        ("translate", json!({"RUNNER": "translate", "TRANSLATE_MODEL": "facebook/nllb-200-distilled-600M"})),
        ("translate", json!({"RUNNER": "translate", "TRANSLATE_MODEL": "maker/of-no-row"})),
        ("voice-clone", json!({"RUNNER": "voice-clone", "TTS_ENGINE": "f5"})),
        // Its package names a voice engine where the field names none.
        ("voice-clone", json!({"RUNNER": "voice-clone"})),
    ] {
        let cell = saved(&app, None, Some(&on_own_line(&app, engine)), &config);
        assert_eq!(press(&cell).unwrap_err().message, NO_MODEL, "{config}");
        assert_eq!(CellOps::of(&app).start_request("box", &cell)["error"], json!(NO_MODEL), "its machine asks: {config}");
        let slot = app.admin.change(|doc| Topology::of(doc).slot(&cell));
        let boot = CellOps::of(&app).scout_start_body("box", &cell, &slot, false).unwrap();
        let refused = ScoutStart::of(&app).payload(&boot).unwrap_err();
        assert!(refused.message.contains("modelPath is required"), "the request for the boot: {config}: {}", refused.message);
    }
    assert_eq!(scout.targets(), Vec::<String>::new(), "nobody asked the machine");

    // Negative: a folder of the operator's own in the same field is a path, and so is the model of vLLM.
    for (engine, field) in [("translate", "TRANSLATE_MODEL"), ("vllm", "VLLM_MODEL")] {
        let cell = saved(&app, None, Some(&on_own_line(&app, engine)), &json!({"RUNNER": engine, field: VLLM_MODEL}));
        runs(&request(&app, &cell), VLLM_MODEL);
        assert_eq!(press(&cell).unwrap()["ok"], json!(true), "{engine}");
    }
    assert!(scout.targets().iter().any(|target| target == "/api/llama-node/start"), "{:?}", scout.targets());
}

/// A folder of the library, vLLM's model: the start of an own line brings the folder its line names, as the engine's own start brings it.
#[test]
fn a_folder_of_the_library_comes_to_an_own_line_as_to_the_engine_s_own() {
    const PLACE: &str = "maker/second/NVFP4";
    let folder = TestFolder::new("start-model-folder");
    let app = TestApp::over(&folder.path, &[]);
    PinsHeld::on(&app, "box");
    std::fs::create_dir_all(app.models_dir().join(PLACE)).unwrap();
    let config = json!({"RUNNER": "vllm", "VLLM_MODEL": format!("{PLACE}/")});
    let number = on_own_line(&app, "vllm");
    let engine_s = request(&app, &saved(&app, None, None, &config));
    let line_s = request(&app, &saved(&app, None, Some(&number), &config));
    let command = line_s["command"].as_str().unwrap();
    assert!(command.contains(&format!("--model {}{PLACE} ", crate::domain::runner::MODELS_ROOT)), "{command}");
    assert_eq!(line_s["modelFiles"], json!([PLACE]), "{line_s}");
    for word in ["modelFiles", "inPlace"] {
        assert_eq!(line_s[word], engine_s[word], "{word}");
    }
}

/// A line that names no model starts as it did. Its machine brings the file of a field of files, as before, and looks for no word that is no
/// file: a size of whisper's, the voice engine a package names by itself, a repository in vLLM's field. The library holds none of them, and a
/// start that asked for one would end there.
#[test]
fn a_line_that_takes_no_model_asks_its_machine_for_no_word_that_is_no_file() {
    let folder = TestFolder::new("start-model-no-hole");
    let app = TestApp::over(&folder.path, &[]);
    PinsHeld::on(&app, "box");
    // An engine added by link whose package names no field of files: nobody knows what it reads, and its `MODEL_FILE` comes as before.
    hold_fork(&app, "sierra-fork", &LINKED_FORK.replace("model_files = [\"MODEL_FILE\"]\n", ""));
    app.admin.saving(|doc| {
        let held =
            json!({"engine": "sierra-fork", "version": "v1.0", "state": "installed", "path": "/home/u/engines/sierra-fork/v1.0"});
        Topology::of(doc).hosts()["box"]["installedEngines"].as_array_mut().unwrap().push(held);
    });
    assert!(app.runners.get("sierra-fork").row().model_files.is_empty(), "its package names none");
    for (engine, config, files) in [
        ("llama-server", json!({"RUNNER": "llama-server", "MODEL_FILE": LLAMA_MODEL}), json!([LLAMA_MODEL])),
        ("sierra-fork", json!({"RUNNER": "sierra-fork", "MODEL_FILE": LLAMA_MODEL}), json!([LLAMA_MODEL])),
        ("whisper", json!({"RUNNER": "whisper", "WHISPER_MODEL": "large-v3-turbo"}), json!([])),
        ("voice-clone", json!({"RUNNER": "voice-clone"}), json!([])),
        ("vllm", json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/second"}), json!([])),
    ] {
        let number = on_line(&app, engine, "{home}/bin/serve --host {host} --port {port}");
        let start = request(&app, &saved(&app, None, Some(&number), &config));
        assert_eq!(start["modelFiles"], files, "{engine}: {start}");
    }
}

/// The record's `model` is no second word for the model of a build: the settings say it, as its form shows them.
#[test]
fn the_record_s_own_word_is_the_model_of_a_typed_command_alone() {
    let folder = TestFolder::new("start-model-record");
    let app = TestApp::over(&folder.path, &[]);
    PinsHeld::on(&app, "box");
    let started = |slot: Value| CellOps::of(&app).scout_start_body("box", "c00000001", &slot, true);
    let model = |slot: Value| started(slot).unwrap()["modelPath"].clone();
    let field = json!({"hostId": "box", "values": {}, "config": {"RUNNER": "llama-server", "MODEL_FILE": "a/b.gguf"}});
    assert_eq!(model(field), json!("a/b.gguf"));
    let both = json!({"hostId": "box", "values": {}, "model": "a/old.gguf", "config": {"RUNNER": "llama-server", "MODEL_FILE": "a/b.gguf"}});
    assert_eq!(model(both), json!("a/b.gguf"), "the field is the build's word, as its form and its line show it");
    let beside = json!({"hostId": "box", "values": {}, "model": "a/old.gguf", "config": {"RUNNER": "llama-server"}});
    assert!(started(beside).unwrap_err().message.contains("no saved model"), "its form and its line show none");
    // A command somebody typed names no model by a field: its run is called by the record's word, as before.
    let command = json!({"RUNNER": "custom", "COMMAND": "echo synthetic"});
    let typed = json!({"hostId": "box", "model": "a/old.gguf", "config": command});
    assert_eq!(model(typed), json!("a/old.gguf"));
    // On an engine ID whose own line takes the model there is none to hand it: the preview shows no line, and the start is refused.
    let number = on_own_line(&app, "custom");
    assert_eq!(shown(&app, &number, &command), None);
    let on_line = json!({"hostId": "box", "engineId": number, "model": "a/old.gguf", "config": command});
    assert!(started(on_line).unwrap_err().message.contains("no saved model"));
}

/// With no line of its own the engine reads its field itself, and the start tells its machine the same model. A build nobody named answers by it at
/// its machine's entry, and by one name whether it runs (the start's words) or stands (the controller's, `SlotModel`).
#[test]
fn a_run_is_called_by_the_model_its_engine_reads() {
    let folder = TestFolder::new("start-model-name");
    let app = TestApp::over(&folder.path, &[]);
    PinsHeld::on(&app, "box");
    let cell = saved(&app, None, None, &json!({"RUNNER": "llama-server", "MODEL_FILE": LLAMA_MODEL}));
    saved(&app, Some(&cell), None, &json!({"RUNNER": "vllm", "VLLM_MODEL": VLLM_MODEL, "MODEL_FILE": ""}));
    let start = request(&app, &cell);
    assert_eq!(start["modelPath"], json!(VLLM_MODEL), "{start}");
    assert!(!start.to_string().contains(LLAMA_MODEL), "negative: {start}");
    let slot = app.admin.change(|doc| Topology::of(doc).slot(&cell));
    let runs_as = ModelName::of(start.get("config"), start["modelPath"].as_str().unwrap(), &cell);
    let stands_as = ModelName::of(slot.get("config"), &SlotModel::path(&app, &slot), &cell);
    assert_eq!((runs_as.as_str(), stands_as.as_str()), ("second", "second"), "the name at the machine's entry");
}
