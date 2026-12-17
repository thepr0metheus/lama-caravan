//! A trial of `llama.cpp`'s own server (#223, #229): its cell starts no command line, and the trial starts the same start as a line.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;
use crate::fleet::engine_trials::EngineTrialRuns;
use crate::tests::{TestApp, TestFolder, gguf_of};
use serde_json::json;

/// Independent expectations for this one synthetic trial. Only the duplicate check folds spellings.
struct TrialFlags;

impl TrialFlags {
    fn expected(network: bool) -> Vec<&'static str> {
        let mut flags = vec![
            "--host",
            "127.0.0.1",
            "--port",
            "{{PORT}}",
            "--model",
            "{{MODEL_PATH}}",
            "--n-gpu-layers",
            "999",
            "--metrics",
            "--no-webui",
            "--ctx-size",
            "4096",
            "--parallel",
            "1",
            "--jinja",
        ];
        if network {
            flags.extend(["--load-mode", "none"]);
        }
        flags
    }

    /// All trial arguments are non-negative. Keep spelling, polarity, arguments and multiplicity intact.
    fn groups<'a>(words: &'a [&str]) -> Vec<&'a [&'a str]> {
        let mut groups: Vec<_> = words.chunk_by(|_, next| !next.starts_with('-')).collect();
        groups.sort();
        groups
    }

    /// Short and long names in contract/llama-server-help.txt for the trial parameters only.
    fn repeated<'a>(words: &[&'a str]) -> Option<&'a str> {
        let mut seen = std::collections::BTreeSet::new();
        for &flag in words.iter().filter(|word| word.starts_with('-')) {
            let name = match flag {
                "-m" => "model",
                "-c" => "ctx-size",
                "-np" => "parallel",
                "-lm" => "load-mode",
                "-ngl" | "--n-gpu-layers" => "gpu-layers",
                "--ui" | "--no-ui" => "webui",
                _ => flag.strip_prefix("--no-").unwrap_or_else(|| flag.trim_start_matches('-')),
            };
            if !seen.insert(name) {
                return Some(flag);
            }
        }
        None
    }
}

#[test]
fn a_permutation_survives_sorting_but_changes_the_trial_order() {
    for network in [false, true] {
        let expected = TrialFlags::expected(network);
        let mut changed = expected.clone();
        let metrics = changed.iter().position(|word| *word == "--metrics").unwrap();
        changed.swap(metrics, metrics + 1);
        assert_eq!(TrialFlags::groups(&changed), TrialFlags::groups(&expected));
        assert_ne!(changed, expected);
    }
}

#[test]
fn another_spelling_cannot_repeat_a_trial_parameter() {
    for alias in ["-m", "-c", "-np", "-lm", "-ngl", "--gpu-layers", "--no-ui"] {
        let mut changed = TrialFlags::expected(true);
        changed.push(alias);
        assert_eq!(TrialFlags::repeated(&changed), Some(alias));
    }
    assert_ne!(TrialFlags::groups(&["-c", "4096"]), TrialFlags::groups(&["-c", "8192"]));
    assert_ne!(TrialFlags::groups(&["--metrics"]), TrialFlags::groups(&["--metrics", "--metrics"]));
}

#[test]
fn opposing_switches_are_one_parameter_but_different_groups() {
    for opposite in ["--no-jinja", "--ui", "--webui"] {
        let mut changed = TrialFlags::expected(false);
        changed.push(opposite);
        assert_eq!(TrialFlags::repeated(&changed), Some(opposite));
    }
    assert_ne!(TrialFlags::groups(&["--jinja"]), TrialFlags::groups(&["--no-jinja"]));
}

/// A controller whose library holds two llama GGUFs of one model, the smaller one a trial's: an assembly of the machine chats with the
/// bigger, and so the caravan knows the model chats (#313).
fn controller(name: &str) -> (TestFolder, std::sync::Arc<crate::app::App>) {
    let folder = TestFolder::new(name);
    let app = TestApp::over(&folder.path, &[]);
    for (model, bytes) in [("L/a/Q4_K_M/small.gguf", 3 << 20), ("L/a/Q8_0/big.gguf", 9 << 20)] {
        let file = app.models_dir().join(model);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, gguf_of(&[("general.architecture", json!("llama")), ("llama.context_length", json!(4096))]))
            .unwrap();
        std::fs::OpenOptions::new().write(true).open(&file).unwrap().set_len(bytes).unwrap();
    }
    let config = json!({"MODEL_FILE": "L/a/Q8_0/big.gguf"});
    crate::fleet::server_cells::ServerCells::of(&app).fixture_slot("box", "c0a1b2c3d", Some(&config), None, None).unwrap();
    (folder, app)
}

#[test]
fn a_trial_of_llama_cpp_starts_its_cell_s_start_as_a_line_on_the_version_s_server() {
    let (_folder, app) = controller("trial-llama");
    let plan = EngineTrialRuns::of(&app).plan("box", "llama-server", "v1.1.0").unwrap().unwrap();
    assert_eq!((plan.tag(), plan.model.as_str()), ("llama-server@v1.1.0".to_string(), "L/a/Q4_K_M/small.gguf"));
    let config = Coerce::fields(
        &json!({"RUNNER":"llama-server","MODEL_FILE":plan.model, "N_GPU_LAYERS":"999", "ENABLE_JINJA":"1","CTX_SIZE":"4096","PARALLEL":"1"}),
    );
    let header = app.models_dir().join(&plan.model);
    let trial = crate::fleet::engine_trials::TrialCommands::of(&app.runners, "llama-server", "llm").unwrap().unwrap();
    let service = Coerce::fields(&json!({"RUNNER":"llama-server","MODEL_FILE":plan.model,"N_GPU_LAYERS":"999"}));
    for network in [false, true] {
        let before = crate::fleet::launch::LaunchScript::of(&app).remote_args(
            &BuildFields::of_map(config.clone()),
            network,
            &header.to_string_lossy(),
        );
        let now = crate::fleet::build_line::BuildLine::of(&app)
            .remote(
                &BuildFields::of_map(service.clone()),
                &trial.values,
                &trial.engine,
                &trial.aliases,
                network,
                &header.to_string_lossy(),
            )
            .unwrap()
            .argv();
        let now: Vec<_> = now.iter().map(String::as_str).collect();
        let before: Vec<_> = before.iter().map(String::as_str).collect();
        assert_eq!(now, TrialFlags::expected(network), "network {network}");
        for words in [&now, &before] {
            assert_eq!(TrialFlags::repeated(words), None, "network {network}: {words:?}");
        }
        assert_eq!(TrialFlags::groups(&now), TrialFlags::groups(&before), "network {network}");
    }
    let line = &plan.start.shell_line;
    let server = format!("exec {}/build/bin/llama-server ", TrialPlan::HOME_MARK);
    assert!(line.starts_with(&server), "the server of the version tried, which the scout fills in: {line}");
    assert!(
        line.contains(&format!("--model {MODELS_ROOT}L/a/Q4_K_M/small.gguf")),
        "the model where a cell's line finds the library: {line}"
    );
    assert!(line.contains(&format!("--port '{}'", TrialPlan::PORT_MARK)), "the port the scout fills: {line}");
    assert!(line.contains("--ctx-size 4096"), "a trial's small window, by the package's carrier of the context: {line}");
    assert!(!line.contains("{{MODEL_PATH}}"), "negative: no placeholder of a cell's start is left for the scout to miss: {line}");
    let command = &plan.start.command;
    assert!(
        command.starts_with("llama-server ") && command.contains(" --model L/a/Q4_K_M/small.gguf "),
        "for the words: {command}"
    );
    assert_eq!(plan.start.files, ["L/a/Q4_K_M/small.gguf"]);
    assert_eq!(plan.start.health_path, "/health");
    assert!(
        plan.start.in_place.contains_key("L/a/Q4_K_M/small.gguf"),
        "where the controller reads it: {:?}",
        plan.start.in_place
    );
    assert_eq!(plan.start.env.get("CUDA_DEVICE_ORDER").map(String::as_str), Some("PCI_BUS_ID"), "the start's own environment");
    assert_eq!(TrialPlan::read(&plan.json()).unwrap(), plan, "the plan reads back as the scout reads it");
}

#[test]
fn a_trial_starts_a_server_of_the_version_s_folder_and_the_model_alone() {
    let (_folder, app) = controller("trial-llama-refused");
    app.admin.change(|doc| {
        let host = json!({"id": "box", "name": "Box", "prismRuntime": {"supported": true}});
        crate::store::topology::Topology::of(doc).hosts().insert("box".to_string(), host);
    });
    let trial = |config: Value| {
        let body = json!({"hostId": "box", "modelPath": "L/a/Q4_K_M/small.gguf", "config": config});
        crate::fleet::start::ScoutStart::trial_start(&app, &body, "llm").map_or_else(|refused| refused.message, |_| String::new())
    };
    let body = json!({"hostId": "box", "modelPath": "L/a/Q4_K_M/small.gguf", "config": {"RUNNER": "prism", "MODEL_FILE": "L/a/Q4_K_M/small.gguf"}});
    let prism = crate::fleet::start::ScoutStart::trial_start(&app, &body, "llm").unwrap();
    let release = format!("cd {}/llama-* && LD_LIBRARY_PATH=\"$PWD\" exec ./llama-server ", TrialPlan::HOME_MARK);
    assert!(
        prism.shell_line.starts_with(&release),
        "PrismML's release in its top folder, its libraries first: {}",
        prism.shell_line
    );
    assert!(prism.command.starts_with("llama-server "), "{}", prism.command);
    let payload = json!({"args": ["--model", CellCommand::MODEL_MARK]});
    let config: BuildFields = BuildFields::of_map(Coerce::fields(&json!({"MODEL_FILE": "L/a/Q4_K_M/small.gguf"})));
    let refused = ServerTrialLine::of(app.runners.get("no-such-runner"), &config, &payload).unwrap_err().message;
    assert!(
        refused.contains("lies in no folder of a version"),
        "negative: a runner of no version folder is tried by nothing: {refused}"
    );
    let refused =
        trial(json!({"RUNNER": "llama-server", "MODEL_FILE": "L/a/Q4_K_M/small.gguf", "MMPROJ_FILE": "L/a/mmproj.gguf"}));
    assert!(refused.contains("starts its model alone"), "negative: a projector beside the model: {refused}");
    let refused = trial(json!({"RUNNER": "llama-server"}));
    assert!(refused.contains("names no model"), "negative: a config of no model, whatever the start's path says: {refused}");
    assert_eq!(trial(json!({"RUNNER": "llama-server", "MODEL_FILE": "L/a/Q4_K_M/small.gguf"})), "", "the model alone starts");
}
