//! The trials as the controller plans them and keeps them (#223), with a stand-in scout: what a trial of a catalog engine starts, what
//! is refused before a machine is asked and kept as refused, a verdict kept from a trial's status and from a report, and an install that
//! hands its version's trial to a scout that runs one.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;
use crate::fleet::reports::FleetReads;
use crate::store::topology::Topology;
use crate::tests::{HandClock, PackageTable, TestApp, TestFolder, gguf_of};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

/// A scout that answers each request by the first path its target starts with, and keeps each request whole.
struct StandInScout {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
}

impl StandInScout {
    fn routed(answers: &[(&str, Value)]) -> Self {
        let answers: Vec<(String, String)> = answers
            .iter()
            .map(|(path, body)| {
                let text = body.to_string();
                let http = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
                (path.to_string(), http)
            })
            .collect();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&asked);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut bytes = Vec::new();
                let mut chunk = [0u8; 65536];
                while let Ok(count) = stream.read(&mut chunk) {
                    bytes.extend_from_slice(&chunk[..count]);
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    let length = text
                        .lines()
                        .find_map(|line| line.to_lowercase().strip_prefix("content-length:").map(|said| said.trim().to_string()));
                    let whole = text
                        .split_once("\r\n\r\n")
                        .is_some_and(|(_, body)| body.len() >= length.and_then(|said| said.parse().ok()).unwrap_or(0));
                    if count == 0 || whole {
                        break;
                    }
                }
                let request = String::from_utf8_lossy(&bytes).into_owned();
                let target = request.split_whitespace().nth(1).unwrap_or_default().to_string();
                let missing = "HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}".to_string();
                let answer =
                    answers.iter().find(|(path, _)| target.starts_with(path.as_str())).map_or(&missing, |(_, answer)| answer);
                // Kept before it is answered: a test reads the requests once its call came back.
                kept.lock().unwrap().push(request);
                drop(stream.write_all(answer.as_bytes()));
            }
        });
        Self { address, asked }
    }

    fn bodies(&self) -> Vec<Value> {
        let asked = self.asked.lock().unwrap().clone();
        asked.iter().filter_map(|request| serde_json::from_str(request.split_once("\r\n\r\n")?.1).ok()).collect()
    }
}

fn installed(engine: &str, version: &str) -> Value {
    json!({"engine": engine, "version": version, "state": "installed", "path": format!("/home/u/engines/{engine}/{version}")})
}

/// A controller with the machine `box`: its scout at `scout` of `version`, `basalt` 0.5.5 and `moonshine` 0.1.6 installed whole, its SSD
/// cache chosen; two Basalt packs in the library.
fn controller(name: &str, scout: &str, version: &str) -> (TestFolder, Arc<App>) {
    let folder = TestFolder::new(name);
    let app = TestApp::over(&folder.path, &[]);
    laid(folder, app, scout, version)
}

/// The same, on a clock of the test's hand.
fn controller_on(clock: &Arc<HandClock>, name: &str, scout: &str, version: &str) -> (TestFolder, Arc<App>) {
    let folder = TestFolder::new(name);
    let app = TestApp::with_clock(&folder.path, &[], Arc::clone(clock) as Arc<dyn os::clock::Clock>);
    laid(folder, app, scout, version)
}

fn laid(folder: TestFolder, app: Arc<App>, scout: &str, version: &str) -> (TestFolder, Arc<App>) {
    for (pack, bytes) in [("Q/a/Q4/small.basalt", 3 << 20), ("Q/a/Q8/big.basalt", 9 << 20)] {
        let file = app.models_dir().join(pack);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::File::create(&file).unwrap().set_len(bytes).unwrap();
    }
    let host = json!({
        "id": "box", "name": "Box", "agentUrl": scout, "scoutVersion": version, "scoutPlatform": "linux-x86_64",
        "installedEngines": [installed("basalt", "0.5.5"), installed("moonshine", "0.1.6")],
        "modelCache": {"work": {"chosen": true}}, "gpus": [{"index": "0", "memoryFreeMiB": "20000"}],
    });
    app.admin.change(|doc| {
        Topology::of(doc).hosts().insert("box".to_string(), host);
    });
    (folder, app)
}

fn verdict(state: &str, started_at: i64) -> Value {
    let why = if state == "passed" { "" } else { "the engine did not answer its health on /health in 600 s" };
    json!({
        "engine": "basalt", "version": "0.5.5", "job": "llm", "model": "Q/a/Q4/small.basalt", "state": state, "why": why,
        "startedAt": started_at, "endedAt": started_at + 30, "on": {"card": 0, "name": "RTX 5090"},
        "figures": {"healthSeconds": 9.5, "askSeconds": 0.7, "vramMiB": [{"card": 0, "mib": 4100}], "ramMiB": 2200},
        "caches": [], "answer": "Hello.", "log": ["ready"],
    })
}

#[test]
fn a_trial_of_a_catalog_engine_starts_what_its_cell_would_on_the_version_s_folder_with_its_smallest_model() {
    let (_folder, app) = controller("trial-plan", "http://127.0.0.1:9", "2.65.0");
    let plan = EngineTrialRuns::of(&app).plan("box", "basalt", "0.5.5").unwrap().unwrap();
    assert_eq!((plan.tag(), plan.job.as_str(), plan.model.as_str()), ("basalt@0.5.5".to_string(), "llm", "Q/a/Q4/small.basalt"));
    let line = &plan.start.shell_line;
    assert!(
        line.contains(&format!("export CARAVAN_ENGINE_HOME=\"{}\"", TrialPlan::HOME_MARK)),
        "the version's folder, as a cell's: {line}"
    );
    assert!(line.contains(&format!("export PORT={}", TrialPlan::PORT_MARK)), "{line}");
    let command = &plan.start.command;
    assert!(
        command.contains("run_basalt.sh") && command.contains("--context 4096") && command.contains("--parallel 1"),
        "{command}"
    );
    assert_eq!(plan.start.files, ["Q/a/Q4/small.basalt"]);
    assert!(plan.start.in_place.contains_key("Q/a/Q4/small.basalt"), "where the controller reads it: {:?}", plan.start.in_place);
    assert_eq!(plan.need_mib, Some(4 + 1024), "a model of 3 MiB and the margin");
    assert_eq!(plan.devices, TrialDevices::CardOnly, "Basalt runs on a card only");
    assert_eq!(TrialPlan::read(&plan.json()).unwrap(), plan, "the plan reads back as the scout reads it");
}

/// A trial weighs the machine's memory by the promise a cell of its start would carry, so the plan carries that promise (`ram`): Strata
/// keeps its weights in memory and says how much, as its cell's start says it; a Basalt pack whose table nobody read promises nothing,
/// and the plan carries none — an absence, never a promise of nought.
#[test]
fn a_trial_carries_the_memory_its_cell_would_promise() {
    let (_folder, app) = controller("trial-ram", "http://127.0.0.1:9", "2.65.0");
    let pack = app.models_dir().join("S/a/IQ2_M/model.gguf");
    std::fs::create_dir_all(pack.parent().unwrap()).unwrap();
    std::fs::write(&pack, gguf_of(&[("general.architecture", json!("qwen4exp"))])).unwrap();
    std::fs::OpenOptions::new().write(true).open(&pack).unwrap().set_len(6 << 20).unwrap();
    let plan = EngineTrialRuns::of(&app).plan("box", "strata", "0.2.19").unwrap().unwrap();
    assert_eq!(plan.model, "S/a/IQ2_M/model.gguf");
    let ram = plan.start.ram.clone().expect("Strata promises the memory its weights stay in");
    assert_eq!(
        (ram["reserveMiB"].clone(), ram["who"].clone()),
        (json!(6 + 1024), json!("Strata")),
        "its weights and the overhead"
    );
    assert!(
        ram.get("need").is_some_and(Value::is_object),
        "and the whole of what it will hold, as a cell's start says it: {ram:?}"
    );
    assert_eq!(TrialPlan::read(&plan.json()).unwrap(), plan, "the scout reads the promise as it was sent");
    let basalt = EngineTrialRuns::of(&app).plan("box", "basalt", "0.5.5").unwrap().unwrap();
    assert_eq!(basalt.start.ram, None, "negative: a pack whose table nobody read promises nothing, and nothing is drawn for it");
}

#[test]
fn a_trial_with_no_model_of_its_kind_is_refused_kept_and_never_asked_of_the_machine() {
    let scout = StandInScout::routed(&[("/api/engines/trial", json!({"running": true}))]);
    let (_folder, app) = controller("trial-no-model", &scout.address, "2.65.0");
    let answer = EngineTrialRuns::of(&app).start(&json!({"hostId": "box", "engine": "moonshine", "version": "0.1.6"})).unwrap();
    let record = &answer["trial"];
    assert_eq!(record["verdict"]["state"], json!("refused"), "{answer}");
    let why = record["verdict"]["why"].as_str().unwrap();
    for word in [
        "moonshine-lang",
        "en",
        "medium-streaming-en/moonshine-ai/quantized_26_11_02",
        "es",
        "small-streaming-es/moonshine-ai/quantized_26_08_24",
        "downloads none",
    ] {
        assert!(why.contains(word), "missing {word:?} in the refusal: {why}");
    }
    assert_eq!(record["memory"]["kept"], json!("unweighed"), "nothing was weighed, and nothing is drawn as 0");
    assert!(scout.bodies().is_empty(), "the machine was not asked");
    let kept = app.admin.read(|doc| EngineTrials::state(doc, "box", "moonshine", "0.1.6")).unwrap();
    assert_eq!(kept, Some(TrialState::Refused));
}

/// Lays the files `files` (name, bytes) in the library's folder `folder` of `app`.
fn lay(app: &App, folder: &str, files: &[(&str, u64)]) {
    let at = app.models_dir().join(folder);
    std::fs::create_dir_all(&at).unwrap();
    for (name, bytes) in files {
        std::fs::File::create(at.join(name)).unwrap().set_len(*bytes).unwrap();
    }
}

/// The library's folder of moonshine's English, and of its Spanish.
const MOONSHINE_EN: &str = "medium-streaming-en/moonshine-ai/quantized_26_11_02";
const MOONSHINE_ES: &str = "small-streaming-es/moonshine-ai/quantized_26_08_24";

/// Lays the files moonshine's table names for `lang`, each of its size, in the library's folder `folder` of `app`.
fn lay_moonshine(app: &App, lang: &str, folder: &str) {
    let table = PackageTable::weights("moonshine");
    let files: Vec<_> = PackageTable::row(&table, lang)["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| (file["name"].as_str().unwrap(), file["bytes"].as_u64().unwrap()))
        .collect();
    lay(app, folder, &files);
}

/// Issue #414: where a trial may run is what the engine's package says it computes on, and the plan carries it to the scout. Moonshine
/// computes on the processor alone (`devices.cpu_only`): its plan says so (`cpuOnly`) and asks no room of a card, so the scout runs it
/// there whatever room a card has — before, the trial took the card with room, and its verdict named a card the engine never computed
/// on. Whisper loads its model on CUDA alone (`devices.gpu_only`): its plan says a card only, so with no card that has room the trial is
/// refused in words — before, it started on the processor and failed on CUDA's error. NLLB's package says neither, nor does its plan.
/// vLLM's package takes any model, and its trial is refused before any machine is asked, whatever its devices say.
#[test]
fn a_trial_says_where_its_engine_computes_as_the_package_says_it() {
    let (_folder, app) = controller("trial-devices", "http://127.0.0.1:9", "2.73.0");
    lay_moonshine(&app, "en", MOONSHINE_EN);
    let whisper = [("config.json", 2), ("model.bin", 5 << 20), ("tokenizer.json", 2), ("vocabulary.txt", 2)];
    lay(&app, "faster-whisper-small/Systran/default", &whisper);
    let nllb = [("config.json", 2), ("tokenizer_config.json", 2), ("sentencepiece.bpe.model", 2), ("pytorch_model.bin", 6 << 20)];
    lay(&app, "nllb-200-distilled-600M/facebook/default", &nllb);
    let trials = EngineTrialRuns::of(&app);
    let said = |engine: &str, version: &str| trials.plan("box", engine, version).unwrap().unwrap().json();
    let moonshine = said("moonshine", "0.1.6");
    assert_eq!(
        (moonshine["cpuOnly"].clone(), moonshine["gpuOnly"].clone(), moonshine["needMiB"].clone()),
        (json!(true), json!(false), Value::Null),
        "moonshine: the processor alone, no room asked of a card — not its model and a margin: {moonshine}"
    );
    assert_eq!(
        TrialPlan::read(&moonshine).unwrap().devices,
        TrialDevices::CpuOnly,
        "and the scout reads it so, by the same rule"
    );
    let whisper = said("whisper", "1.2.1");
    assert_eq!((whisper.get("cpuOnly"), whisper["gpuOnly"].clone()), (None, json!(true)), "whisper: a card only: {whisper}");
    assert_eq!(whisper["needMiB"], json!(5 + 1 + 1024), "and the room of its model and the margin on that card");
    let nllb = said("translate", "1.0.0");
    assert_eq!(
        (nllb.get("cpuOnly"), nllb["gpuOnly"].clone()),
        (None, json!(false)),
        "negative: a package that says neither — a card with room, else the processor: {nllb}"
    );
    let vllm = trials.plan("box", "vllm", "0.30.0").unwrap().unwrap_err();
    assert_eq!(vllm, "vllm takes any model, and a trial picks none for it", "vLLM: refused before its devices are asked");
}

/// Issue #414: a scout before 2.73.0 does not know the plan's `cpuOnly`: it would refuse the plan by its field, and before, ran a trial
/// of an engine on the processor alone on a card with room. Such a trial is refused in words that say to update the scout, kept as the
/// version's verdict, and never handed; a trial of an engine that takes a card goes to that scout as it always did, its plan saying no
/// field the scout does not know.
#[test]
fn a_scout_that_cannot_try_an_engine_on_the_processor_alone_is_told_to_update() {
    let scout = StandInScout::routed(&[("/api/engines/trial", json!({"running": true}))]);
    let (_folder, app) = controller("trial-cpu-old-scout", &scout.address, "2.72.0");
    lay_moonshine(&app, "en", MOONSHINE_EN);
    let trials = EngineTrialRuns::of(&app);
    let answer = trials.start(&json!({"hostId": "box", "engine": "moonshine", "version": "0.1.6"})).unwrap();
    let verdict = &answer["trial"]["verdict"];
    assert_eq!(verdict["state"], json!("refused"), "{answer}");
    assert_eq!(
        verdict["why"],
        json!(
            "box: its scout 2.72.0 does not run the trial of an engine on the processor alone there — update the scout to 2.73.0"
        )
    );
    assert!(scout.bodies().is_empty(), "the machine was not asked");
    let basalt = trials.start(&json!({"hostId": "box", "engine": "basalt", "version": "0.5.5"})).unwrap();
    assert_eq!(basalt["job"], json!({"running": true}), "negative: an engine that takes a card goes to the same scout: {basalt}");
    assert!(scout.bodies()[0]["trial"].get("cpuOnly").is_none(), "and its plan says no field that scout does not know");
}

#[test]
fn a_moonshine_trial_uses_the_same_library_folder_and_command_as_a_cell() {
    const EN: &str = MOONSHINE_EN;
    const ES: &str = MOONSHINE_ES;
    let scout = StandInScout::routed(&[("/api/engines/trial", json!({"running": true}))]);
    let (_folder, app) = controller("trial-moonshine-library", &scout.address, "2.73.0");
    let request = json!({"hostId": "box", "engine": "moonshine", "version": "0.1.6"});
    let trials = EngineTrialRuns::of(&app);
    let lay_model = |lang: &str, folder: &str| lay_moonshine(&app, lang, folder);
    let cell_of = |lang| {
        ScoutStart::of(&app)
            .payload(&json!({"hostId": "box", "cellId": "c0a1b2c3d", "config": {"RUNNER": "moonshine", "MOONSHINE_MODEL": lang}}))
            .unwrap()
    };

    lay_model("en", EN);
    for (lang, folder) in [("en", EN), ("es", ES)] {
        let answer = trials.start(&request).unwrap();
        assert_eq!(answer["job"], json!({"running": true}), "{answer}");
        let plan = TrialPlan::read(&scout.bodies().last().unwrap()["trial"]).unwrap();
        assert_eq!(plan.job, "asr");
        assert_eq!(plan.model, folder);
        assert!(plan.choice.contains(&format!("moonshine {lang} from the library")), "{}", plan.choice);
        assert_eq!(plan.start.files, [folder]);
        assert_eq!(plan.start.in_place[folder], json!({"path": app.models_dir().join(folder), "dir": true}));
        let cell = cell_of(lang);
        assert_eq!(cell["command"], json!(plan.start.command));
        assert!(plan.start.command.ends_with(&format!(" {lang}")));
        assert_eq!(cell["healthPath"], json!(plan.start.health_path));
        assert_eq!(cell["modelFiles"], json!(plan.start.files));
        assert_eq!(cell["inPlace"][folder], plan.start.in_place[folder]);
        assert_eq!(
            cell["shellLine"],
            json!(plan.start.shell_line.replace(TrialPlan::HOME_MARK, "/home/u/engines/moonshine/0.1.6"))
        );
        if lang == "en" {
            lay(&app, EN, &[("tokenizer.bin", 1)]);
            let refused = trials.plan("box", "moonshine", "0.1.6").unwrap().unwrap_err();
            for word in ["moonshine-lang", "moonshine en:", EN, "tokenizer.bin must be a file of "] {
                assert!(refused.contains(word), "missing {word:?} in the refusal: {refused}");
            }
            std::fs::remove_dir_all(app.models_dir().join(EN)).unwrap();
            assert_eq!(cell_of("en")["modelFiles"], json!([]), "an ordinary cell can still read its legacy cache");
            lay_model("es", ES);
        }
    }
}

/// Issue #228: a trial of a speech engine picks the smallest folder of its kind in the library — a whisper size's CTranslate2 folder, an
/// NLLB repository's checkpoint folder —, never a cache of before, which no start hands a scout, though it is smaller (#436: the trial's
/// library does not list it at all); it starts the cell by the word its runner's field holds, the size or the repository, and hands the
/// folder to the scout as a cell's start does.
#[test]
fn a_trial_of_a_speech_engine_starts_its_smallest_library_folder_by_the_word_its_field_holds() {
    let (_folder, app) = controller("trial-speech", "http://127.0.0.1:9", "2.65.0");
    let whisper = |bytes| [("config.json", 2), ("model.bin", bytes), ("tokenizer.json", 2), ("vocabulary.txt", 2)];
    lay(&app, "faster-whisper-small/Systran/default", &whisper(5 << 20));
    lay(&app, "faster-whisper-large-v3/Systran/default", &whisper(9 << 20));
    lay(&app, "whisper/models--Systran--faster-whisper-tiny/snapshots/h1", &[("model.bin", 1 << 20)]);
    let nllb =
        |bytes| [("config.json", 2), ("tokenizer_config.json", 2), ("sentencepiece.bpe.model", 2), ("pytorch_model.bin", bytes)];
    lay(&app, "nllb-200-distilled-600M/facebook/default", &nllb(6 << 20));
    lay(&app, "nllb-200-3.3B/facebook/default", &nllb(12 << 20));
    lay(&app, "translate/models--facebook--nllb-200-distilled-1.3B/snapshots/h1", &[("pytorch_model.bin", 1 << 20)]);
    let library: Vec<String> = EngineTrialRuns::of(&app).library().iter().map(|row| Coerce::text(row.get("path"))).collect();
    for cache in ["whisper/models--Systran--faster-whisper-tiny", "translate/models--facebook--nllb-200-distilled-1.3B"] {
        assert!(
            !library.iter().any(|path| path.starts_with(cache)),
            "negative: no row of the smaller cache of before: {library:?}"
        );
    }
    for (engine, folder, before, after) in [
        ("whisper", "faster-whisper-small/Systran/default", "small ", ""),
        ("translate", "nllb-200-distilled-600M/facebook/default", "", " eng_Latn rus_Cyrl"),
    ] {
        let plan = EngineTrialRuns::of(&app).plan("box", engine, "1.0.0").unwrap().unwrap();
        assert_eq!(plan.model, folder, "{engine}: the smallest folder of its kind, not the cache of before");
        let command = &plan.start.command;
        let arguments = format!("\"$PORT\" {before}{}{folder}{after}", crate::domain::runner::MODELS_ROOT);
        assert!(command.ends_with(&arguments), "{engine}: {command}");
        assert!(!command.contains("HF_HUB_OFFLINE"), "{engine}: the command carries no environment");
        for flag in ["HF_HUB_OFFLINE", "TRANSFORMERS_OFFLINE"] {
            assert!(plan.start.shell_line.contains(&format!("export {flag}=\"1\"")), "{engine}: {flag} comes from give");
        }
        assert_eq!(plan.start.files, [folder], "{engine}: the scout is handed the folder");
        assert_eq!(plan.start.in_place[folder]["dir"], json!(true), "{engine}: {:?}", plan.start.in_place);
    }
}

#[test]
fn a_trial_is_refused_by_name_before_the_machine_is_asked() {
    let scout = StandInScout::routed(&[("/api/engines/trial", json!({"running": true}))]);
    let (_folder, app) = controller("trial-refused", &scout.address, "2.65.0");
    let trials = EngineTrialRuns::of(&app);
    let refused = |body: Value| trials.start(&body).unwrap_err();
    assert_eq!(refused(json!({"hostId": "box", "engine": "basalt"})).status, 400, "no version");
    assert_eq!(refused(json!({"hostId": "far", "engine": "basalt", "version": "0.5.5"})).status, 404, "no such machine");
    let missing = refused(json!({"hostId": "box", "engine": "basalt", "version": "0.6.0"}));
    assert_eq!((missing.status, missing.message.as_str()), (409, "basalt 0.6.0 is not installed whole on Box: install it first"));
    let (_old_folder, old) = controller("trial-old-scout", &scout.address, "2.64.0");
    let older = EngineTrialRuns::of(&old).start(&json!({"hostId": "box", "engine": "basalt", "version": "0.5.5"})).unwrap_err();
    assert_eq!((older.status, older.message.contains("update the scout to 2.65.0")), (409, true), "{}", older.message);
    assert!(scout.bodies().is_empty(), "none of them reached the machine");
}

#[test]
fn a_trial_goes_to_the_machine_and_its_verdict_is_kept_once_from_its_status_or_its_report() {
    let status =
        json!({"running": false, "done": true, "rc": 0, "tag": "basalt@0.5.5", "lines": [], "verdict": verdict("passed", 500)});
    let scout = StandInScout::routed(&[("/api/engines/trial-status", status), ("/api/engines/trial", json!({"running": true}))]);
    let (_folder, app) = controller("trial-kept", &scout.address, "2.65.0");
    let trials = EngineTrialRuns::of(&app);
    let started = trials.start(&json!({"hostId": "box", "engine": "basalt", "version": "0.5.5"})).unwrap();
    assert_eq!(started["job"], json!({"running": true}), "{started}");
    let handed = &scout.bodies()[0]["trial"];
    assert_eq!((handed["engine"].clone(), handed["version"].clone()), (json!("basalt"), json!("0.5.5")));
    assert_eq!(TrialPlan::read(handed).unwrap().model, "Q/a/Q4/small.basalt", "the plan as the scout reads it");
    trials.status("box", "").unwrap();
    let kept = app.admin.read(|doc| EngineTrials::of(doc, "box", "basalt", "0.5.5")).unwrap().unwrap();
    assert_eq!(kept["verdict"]["state"], json!("passed"));
    assert_eq!(
        kept["memory"],
        json!({"rule": "free", "kept": "rule", "floorMiB": 256}),
        "Basalt takes what is free on its card (#410): its rule stands, not what that card had free at the trial"
    );
    let report = json!({"host": {"id": "box", "name": "Box"}, "agentUrl": scout.address, "scoutVersion": "2.65.0",
                        "engineTrial": {"running": false, "done": true, "verdict": verdict("failed", 900)}});
    FleetReads::of(&app).record(&report, false).unwrap();
    let state = app.admin.read(|doc| EngineTrials::state(doc, "box", "basalt", "0.5.5")).unwrap();
    assert_eq!(state, Some(TrialState::Failed), "a later trial, from the report, is the version's");
    let machines = crate::fleet::engine_installs::EngineInstalls::of(&app).installed().unwrap();
    let machine = &machines["machines"][0];
    assert_eq!(machine["trials"]["basalt"]["0.5.5"]["verdict"]["startedAt"], json!(900), "{machine}");
    assert_eq!((machine["tries"].clone(), machines["needs"]["trials"].clone()), (json!(true), json!("2.65.0")));
    assert_eq!(machine["trial"]["verdict"]["state"], json!("failed"), "the job as the report said it");
}

#[test]
fn an_install_hands_its_version_s_trial_to_a_scout_that_runs_one_and_to_no_other() {
    let scout = StandInScout::routed(&[("/api/engines/install", json!({"running": true}))]);
    let (_folder, app) = controller("trial-install", &scout.address, "2.65.0");
    let installs = crate::fleet::engine_installs::EngineInstalls::of(&app);
    let plan = app.runners.plan("basalt").unwrap().clone();
    let answer = installs.install_plan("box", &plan).unwrap();
    assert_eq!(answer["trial"], json!("planned"), "{answer}");
    let body = &scout.bodies()[0];
    assert_eq!((body["trial"]["engine"].clone(), body["trial"]["version"].clone()), (json!("basalt"), json!("0.5.5")));
    let (_old_folder, old) = controller("trial-install-old", &scout.address, "2.64.0");
    let before = crate::fleet::engine_installs::EngineInstalls::of(&old).install_plan("box", &plan).unwrap();
    assert_eq!(before["trial"], Value::Null, "a scout of before runs no trial, and its version stays untried");
    assert!(scout.bodies()[1].get("trial").is_none(), "negative: no trial goes to it");
}

/// Lays a GGUF of an architecture nobody but llama.cpp reads, of `mib` MiB, at `path` of the library of `app`: a model of its own, its
/// header says its window.
fn gguf(app: &App, path: &str, mib: u64) {
    let file = app.models_dir().join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, gguf_of(&[("general.architecture", json!("qwen3")), ("qwen3.context_length", json!(40_960))])).unwrap();
    std::fs::OpenOptions::new().write(true).open(&file).unwrap().set_len(mib << 20).unwrap();
}

/// An assembly `cell` of machine `box` on `config`.
fn assembly(app: &App, cell: &str, config: Value) {
    crate::fleet::server_cells::ServerCells::of(app).fixture_slot("box", cell, Some(&config), None, None).unwrap();
    app.admin.change(|doc| {
        crate::tests::OwnerAliases::put(doc, &app.runners);
        let roles = crate::domain::aliases::AliasRoles::of(doc, &app.runners).unwrap();
        let slot = &mut doc.get_mut("topology").unwrap()["serverSlots"][cell];
        if let Some(old) = config.get("ENABLE_EMBEDDINGS") {
            let holder = roles.holder(rules::AliasRole::EmbeddingMode).unwrap();
            let enabled = old == "1";
            assert!(holder.commands.contains_key(slot["engineId"].as_str().unwrap()));
            slot["values"] = json!({(holder.id.clone()):enabled});
            slot["config"]["ENABLE_EMBEDDINGS"] = json!(if enabled { "0" } else { "1" });
        }
    });
}

/// The library of the machine of #313 by neutral names: the smallest GGUF is an embedding model, its name says nothing,
/// and only the assemblies that run the two models say which of them chats.
const EMBED: &str = "proton-GGUF/proton/Q8_0/proton-Q8_0.gguf";
const CHAT_SMALL: &str = "sierra-GGUF/sierra/Q4_K_M/sierra-Q4_K_M.gguf";
const CHAT_BIG: &str = "sierra-GGUF/sierra/Q8_0/sierra-Q8_0.gguf";

#[test]
fn a_chat_trial_starts_a_model_known_to_chat_and_not_the_smaller_embedding_model() {
    let (_folder, app) = controller("trial-job", "http://127.0.0.1:9", "2.65.0");
    gguf(&app, EMBED, 1);
    gguf(&app, CHAT_SMALL, 5);
    gguf(&app, CHAT_BIG, 8);
    assembly(&app, "c0a1b2c3d", json!({"MODEL_FILE": EMBED, "ENABLE_EMBEDDINGS": "1"}));
    assembly(&app, "c0a1b2c3e", json!({"MODEL_FILE": CHAT_BIG, "CTX_SIZE": "8192"}));
    // The machine runs PrismML's fork: its scout says so.
    app.admin.change(|doc| Topology::of(doc).hosts()["box"]["prismRuntime"] = json!({"supported": true}));
    for engine in ["llama-server", "prism"] {
        let plan = EngineTrialRuns::of(&app).plan("box", engine, "b1").unwrap().unwrap();
        assert_eq!(
            (plan.job.as_str(), plan.model.as_str()),
            ("llm", CHAT_SMALL),
            "{engine}: the smallest file of the model an assembly chats with; negative: not the embedding model, smaller as it is"
        );
    }
    let rows = EngineTrialRuns::of(&app).library();
    let root = app.models_dir().to_string_lossy().into_owned();
    let work = app.admin.read(|doc| ModelWork::read(doc, &app.runners, &root));
    let picked = work
        .pick(&rows, &["llm-gguf"], "embed", TrialBuild { engine: "llama-server", version: "b1", passed_model: None })
        .unwrap();
    assert_eq!(picked.row["path"], json!(EMBED), "a trial of embeddings starts the model its assembly makes them with");
}

#[test]
fn a_trial_does_not_use_another_engines_claim_as_proof_for_this_build() {
    let (_folder, app) = controller("trial-unproven-architecture", "http://127.0.0.1:9", "2.65.0");
    let qwen4 = "Qwen4-GGUF/unsloth/Q4/model.gguf";
    let file = app.models_dir().join(qwen4);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, gguf_of(&[("general.architecture", json!("qwen4exp")), ("qwen4exp.context_length", json!(4096))]))
        .unwrap();
    gguf(&app, CHAT_SMALL, 5);
    let plan = |version| EngineTrialRuns::of(&app).plan("box", "llama-server", version).unwrap();
    let result = plan("v1.1.0");
    assert!(result.is_err(), "llama-server v1.1.0 must not trial qwen4exp solely on Strata's declaration");
    assert!(result.unwrap_err().contains("compatibility with llama-server v1.1.0 has not been confirmed"));
    let mut passed = verdict("passed", 500);
    passed["engine"] = json!("llama-server");
    passed["version"] = json!("v1.1.1");
    passed["model"] = json!(qwen4);
    let passed = TrialVerdict::read(&passed).unwrap();
    let record = EngineTrials::record(&passed, None, "test", 600);
    app.admin.change(|doc| EngineTrials::keep(doc, "box", &passed, record)).unwrap();
    assert_eq!(plan("v1.1.1").unwrap().model, qwen4, "a build with its own passing trial can use the file");
    assert!(plan("v1.1.0").is_err(), "this machine's newer build cannot confirm the older build");
    assembly(&app, "c0a1b2c3d", json!({"MODEL_FILE": CHAT_SMALL}));
    let older = plan("v1.1.0").unwrap();
    assert_eq!(older.model, CHAT_SMALL, "the known chat model is usable even though it is larger");
    assert!(older.choice.contains("compatibility with llama-server v1.1.0 has not been confirmed"));
}

#[test]
fn a_trial_with_no_model_known_to_do_its_job_is_refused_in_words_and_guesses_none() {
    let (_folder, app) = controller("trial-unknown", "http://127.0.0.1:9", "2.65.0");
    gguf(&app, EMBED, 1);
    gguf(&app, CHAT_SMALL, 5);
    assembly(&app, "c0a1b2c3d", json!({"MODEL_FILE": EMBED, "ENABLE_EMBEDDINGS": "1"}));
    let why = EngineTrialRuns::of(&app).plan("box", "llama-server", "b1").unwrap().unwrap_err();
    assert_eq!(
        why,
        "no model in the library is known to chat: no assembly of the caravan runs one of its llm-gguf models for it, and their files do not say what they do — a trial does not guess"
    );
    assembly(
        &app,
        "c0a1b2c3e",
        json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": "serve", "MODEL_FILE": CHAT_SMALL}),
    );
    let still = EngineTrialRuns::of(&app).plan("box", "llama-server", "b1").unwrap();
    assert_eq!(still.unwrap_err(), why, "negative: an assembly of a command does not say what its model does");
}

#[test]
fn a_trial_starts_a_model_a_working_assembly_runs_before_a_smaller_one_nobody_saw_work() {
    let (_folder, app) = controller("trial-working", "http://127.0.0.1:9", "2.65.0");
    gguf(&app, CHAT_SMALL, 3);
    gguf(&app, "hotel-GGUF/hotel/Q4_K_M/hotel-Q4_K_M.gguf", 6);
    assembly(&app, "c0a1b2c3d", json!({"MODEL_FILE": CHAT_SMALL}));
    assembly(&app, "c0a1b2c3e", json!({"MODEL_FILE": "hotel-GGUF/hotel/Q4_K_M/hotel-Q4_K_M.gguf"}));
    let plan = |app: &App| EngineTrialRuns::of(app).plan("box", "llama-server", "b1").unwrap().unwrap().model;
    assert_eq!(plan(&app), CHAT_SMALL, "both known to chat, neither seen working: the smaller");
    app.admin.change(|doc| {
        let mut topology = Topology::of(doc);
        let slot = topology.find_slot("c0a1b2c3e").unwrap();
        slot["lastRun"] = json!({"at": 900, "healthSeconds": 4.2, "vramMiB": [{"card": 0, "mib": 6100}], "ramMiB": 300});
    });
    assert_eq!(plan(&app), "hotel-GGUF/hotel/Q4_K_M/hotel-Q4_K_M.gguf", "the one an assembly ran to its health comes first");
}

/// Issue #315, the machine's assemblies by neutral names: one runs an embedding model's Q8_0 file as a chat (its embeddings switched
/// off, no kind said), another its f16 file, of the same folder, as embeddings — and a chat trial believed the first, and passed on
/// words that answered nothing. A model any assembly makes embeddings with is no chat model for a trial, and the plan says it passed
/// it over.
#[test]
fn a_model_an_assembly_makes_embeddings_with_is_no_chat_model_for_a_trial_whatever_another_does_with_it() {
    let (_folder, app) = controller("trial-ruled-out", "http://127.0.0.1:9", "2.65.0");
    let f16 = "proton-GGUF/proton/F16/proton-F16.gguf";
    gguf(&app, EMBED, 1);
    gguf(&app, f16, 2);
    gguf(&app, CHAT_SMALL, 5);
    assembly(&app, "c0a1b2c3d", json!({"MODEL_FILE": EMBED, "ENABLE_EMBEDDINGS": "0", "CELL_KIND": ""}));
    let plan = |app: &App| EngineTrialRuns::of(app).plan("box", "llama-server", "b1").unwrap();
    assert_eq!(plan(&app).unwrap().model, EMBED, "negative: an assembly that chats with it alone makes it a chat model");
    assembly(&app, "c0a1b2c3e", json!({"MODEL_FILE": f16, "ENABLE_EMBEDDINGS": "1"}));
    assembly(&app, "c0a1b2c3f", json!({"MODEL_FILE": CHAT_SMALL}));
    let chosen = plan(&app).unwrap();
    assert_eq!(chosen.model, CHAT_SMALL, "the chat model, bigger as it is");
    let passed = "proton-GGUF, which c0a1b2c3e runs to make embeddings: no model to chat for a trial, whatever another assembly does with it";
    assert_eq!(
        chosen.choice,
        format!("c0a1b2c3f runs it to chat; passed over: {passed}"),
        "the plan says what it passed over and why"
    );
    app.admin.change(|doc| Topology::of(doc).drop_slot("c0a1b2c3f"));
    assert_eq!(
        plan(&app).unwrap_err(),
        format!("no model in the library is known to chat — a trial does not guess; passed over: {passed}"),
        "with no other chat model the trial is refused, in the words of what it passed over"
    );
}

/// Issue #314: a trial asks the card for the room a cell of its start reserves, never its model's size with a
/// margin, which a server of several stages outgrows: Step-Audio 2's trial went to a 24 GB card with a 16 GB model and died there.
#[test]
fn a_launcher_engine_s_trial_asks_the_room_its_cell_reserves() {
    let (_folder, app) = controller("trial-room", "http://127.0.0.1:9", "2.65.0");
    let config =
        serde_json::to_vec(&json!({"model_type": "qwen3_tts", "architectures": ["Qwen3TTSForConditionalGeneration"]})).unwrap();
    let at = app.models_dir().join("sierra-TTS/sierra/SAFETENSORS");
    std::fs::create_dir_all(&at).unwrap();
    std::fs::write(at.join("config.json"), config).unwrap();
    std::fs::File::create(at.join("model.safetensors")).unwrap().set_len(3 << 20).unwrap();
    let plan = EngineTrialRuns::of(&app).plan("box", "qwen3-tts", "0.30.0").unwrap().unwrap();
    assert_eq!(plan.need_mib, Some(9216), "the room its cell reserves; negative: not 3 MiB and the margin");
}

#[test]
fn catalog_gr00t_trial_asks_for_its_fixed_reservation() {
    let (_folder, app) = controller("trial-gr00t-room", "http://127.0.0.1:9", "2.65.0");
    let row = app.runners.get("gr00t").row();
    let model = json!({"size": 3 << 20});
    assert_eq!(
        EngineTrialRuns::card_room(row, &model),
        Some(7680),
        "GR00T trial: the fixed reservation, regardless of model size"
    );
}

/// Issue #318: PrismML's fork was tried on the Inkling an assembly of llama.cpp ran, the smallest model a working assembly chatted with,
/// and ended before its health: the fork reads its own models. A trial starts a model an assembly of its own engine runs first, whatever
/// another engine's assembly does with a smaller one; an engine no assembly of which runs a model of the job keeps the rule of before.
#[test]
fn a_trial_starts_a_model_its_own_engine_s_assembly_runs_before_another_engine_s() {
    let (_folder, app) = controller("trial-own", "http://127.0.0.1:9", "2.65.0");
    let hotel = "hotel-GGUF/hotel/Q1_0/hotel-Q1_0.gguf";
    gguf(&app, CHAT_SMALL, 3);
    gguf(&app, hotel, 6);
    assembly(&app, "c0a1b2c3d", json!({"MODEL_FILE": CHAT_SMALL}));
    assembly(&app, "c0a1b2c3e", json!({"RUNNER": "prism", "MODEL_FILE": hotel}));
    // llama.cpp runs the bigger model too, seen ready: of the assemblies on one model, PrismML's own says how its trial stands on it.
    assembly(&app, "c0a1b2c3f", json!({"MODEL_FILE": hotel}));
    app.admin.change(|doc| {
        let mut topology = Topology::of(doc);
        topology.hosts()["box"]["prismRuntime"] = json!({"supported": true});
        for cell in ["c0a1b2c3d", "c0a1b2c3f"] {
            let slot = topology.find_slot(cell).unwrap();
            slot["lastRun"] = json!({"at": 900, "healthSeconds": 4.2, "vramMiB": [{"card": 0, "mib": 3100}], "ramMiB": 300});
        }
    });
    let plan = |engine: &str| EngineTrialRuns::of(&app).plan("box", engine, "b1").unwrap().unwrap();
    let prism = plan("prism");
    assert_eq!(prism.model, hotel, "the model PrismML's own assembly runs, bigger and never seen ready as it is");
    assert_eq!(prism.choice, "c0a1b2c3e runs it to chat", "and the plan says by whom");
    assert_eq!(
        plan("llama-server").model,
        CHAT_SMALL,
        "negative: llama.cpp's own assembly runs the smaller one, seen ready — the trial of llama.cpp stays on it"
    );
}

/// Issue #318: a chat is asked through its model's own template — the trial of llama.cpp's v1.1.0 asked Inkling without it, the server
/// answered «this custom template is not supported, try using --jinja», and a sound version failed. The assemblies the cell form makes
/// start with the template on; the trial of an engine whose package names the template's carrier starts so too, and an engine whose
/// package names none is started as it was.
#[test]
fn a_chat_trial_asks_through_the_model_s_own_template() {
    let (_folder, app) = controller("trial-template", "http://127.0.0.1:9", "2.65.0");
    gguf(&app, CHAT_SMALL, 3);
    assembly(&app, "c0a1b2c3d", json!({"MODEL_FILE": CHAT_SMALL}));
    let llama = EngineTrialRuns::of(&app).plan("box", "llama-server", "b1").unwrap().unwrap();
    assert_eq!(llama.job, "llm");
    assert!(
        llama.start.command.contains("--jinja") && !llama.start.command.contains("--no-jinja"),
        "the template on: {}",
        llama.start.command
    );
    let basalt = EngineTrialRuns::of(&app).plan("box", "basalt", "0.5.5").unwrap().unwrap();
    assert!(
        !basalt.start.command.contains("jinja"),
        "negative: Basalt's package names no such carrier: {}",
        basalt.start.command
    );
    assert!(!basalt.start.command.contains("N_GPU_LAYERS"), "negative: no llama.cpp field for another engine (#326)");
}

/// Issue #322: a fork of llama.cpp added by link is tried as llama.cpp's own server is — the version's folder holds llama.cpp's tree, and
/// the trial starts its `build/bin/llama-server` with llama.cpp's arguments; before #322 the trial said there was nothing to start it with.
#[test]
fn a_trial_of_a_fork_added_by_link_starts_the_server_of_its_version_s_tree() {
    let (_folder, app) = controller("trial-fork", "http://127.0.0.1:9", "2.66.0");
    let link =
        json!({"url": "https://example.org/sierra-fork.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
    let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": crate::domain::runner::LINKED_FORK});
    app.admin.change(|doc| doc.insert("addedEngines".to_string(), json!({"sierra-fork": entry})));
    gguf(&app, CHAT_SMALL, 3);
    assembly(&app, "c0a1b2c3d", json!({"RUNNER": "sierra-fork", "MODEL_FILE": CHAT_SMALL}));
    let plan = EngineTrialRuns::of(&app).plan("box", "sierra-fork", "v1").unwrap().unwrap();
    assert_eq!((plan.job.as_str(), plan.model.as_str()), ("llm", CHAT_SMALL), "its own assembly's chat model");
    let server = format!("{}/build/bin/llama-server", TrialPlan::HOME_MARK);
    assert!(plan.start.shell_line.contains(&server), "the server of the version's llama.cpp tree: {}", plan.start.shell_line);
    assert!(plan.start.shell_line.contains("--port"), "llama.cpp's arguments: {}", plan.start.shell_line);
    assert!(
        plan.start.shell_line.contains("--n-gpu-layers 999"),
        "#326: every layer on the card the scout shows it — a fork may keep none there by itself: {}",
        plan.start.shell_line
    );
    let old_folder_app = controller("trial-fork-old", "http://127.0.0.1:9", "2.65.0");
    let (_old_folder, old) = old_folder_app;
    old.admin.change(|doc| doc.insert("addedEngines".to_string(), json!({"sierra-fork": entry.clone()})));
    gguf(&old, CHAT_SMALL, 3);
    assembly(&old, "c0a1b2c3d", json!({"RUNNER": "sierra-fork", "MODEL_FILE": CHAT_SMALL}));
    let refused = EngineTrialRuns::of(&old).plan("box", "sierra-fork", "v1").unwrap().unwrap_err();
    assert!(refused.contains("2.66.0"), "negative: a scout that runs no fork, in words: {refused}");
}

fn trial_package() -> String {
    crate::domain::runner::LINKED_SERVE
        .replace("[start]", "[trial]\ncontext_field = \"CTX_SIZE\"\nparallel_field = \"PARALLEL\"\n[start]")
        .replace("fields = [\"CTX_SIZE\"]", "fields = [\"CTX_SIZE\", \"PARALLEL\"]")
        .replace("words = [\"{extra}\"]", "words = [\"--slots\", \"{PARALLEL}\"]\n[[start.args]]\nwords = [\"{extra}\"]")
}

/// Issue #398: a package added by link that says its start line is tried by that line — on the version's folder its scout fills in —,
/// where before it was refused with nothing to start it with. Its small window and its one request at a time go by the set's rule: the
/// window in the field its package names, the one request as the words its package says among the operator's, which its line takes.
/// The same package with no start line is refused in words.
#[test]
fn a_trial_of_a_package_added_by_link_starts_its_line_with_the_values_by_the_set_s_rule() {
    let (_folder, app) = controller("trial-linked-line", "http://127.0.0.1:9", "2.66.0");
    let link =
        json!({"url": "https://example.org/sierra-serve.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
    let add = |package: &str| {
        let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": package});
        app.admin.change(|doc| doc.insert("addedEngines".to_string(), json!({"sierra-serve": entry})));
    };
    add(crate::domain::runner::LINKED_SERVE);
    gguf(&app, CHAT_SMALL, 3);
    assembly(&app, "c0a1b2c3d", json!({"RUNNER": "sierra-serve", "MODEL_FILE": CHAT_SMALL}));
    let refusal = EngineTrialRuns::of(&app).plan("box", "sierra-serve", "v1").unwrap_err();
    assert_eq!(refusal.answer()["key"], "trialPackageUpdate");
    let old = format!("meanings.gpu-memory.fields = [\"GPU_MEMORY_UTILIZATION\"]\n{}", crate::domain::runner::LINKED_SERVE);
    add(&old);
    let refusal = EngineTrialRuns::of(&app).plan("box", "sierra-serve", "v1").unwrap_err();
    assert_eq!(refusal.answer()["key"], "packageMemoryUpdate");
    add(&trial_package());
    let plan = EngineTrialRuns::of(&app).plan("box", "sierra-serve", "v1").unwrap().unwrap();
    assert_eq!((plan.job.as_str(), plan.model.as_str()), ("llm", CHAT_SMALL), "its own assembly's chat model");
    let line = &plan.start.shell_line;
    assert!(line.contains(&format!("export CARAVAN_ENGINE_HOME=\"{}\"", TrialPlan::HOME_MARK)), "the version it tries: {line}");
    assert!(line.contains("exec \"$CARAVAN_ENGINE_HOME\"/bin/serve --host 127.0.0.1 --port \"$PORT\" --model "), "{line}");
    let config = json!({"MODEL_FILE":CHAT_SMALL,"CTX_SIZE":"8192"});
    let ordinary = app.runners.get("sierra-serve").command(&BuildFields::of_value(&config)).unwrap();
    assert!(ordinary.ends_with("--ctx 8192") && !ordinary.contains("--slots"), "{ordinary}");
    assert!(line.ends_with(" --ctx 4096 --slots 1"), "the window in its field, one request by its words: {line}");
    assert_eq!(plan.start.health_path, "/health");
    let (words, rest) = crate::domain::runner::LINKED_SERVE.split_once("[start]").unwrap();
    add(&format!("{words}[source.git]{}", rest.split_once("[source.git]").unwrap().1));
    let refused = EngineTrialRuns::of(&app).plan("box", "sierra-serve", "v1").unwrap().unwrap_err();
    assert!(refused.contains("nothing starts it") && refused.contains("[start]"), "negative: no start line, in words: {refused}");
}

/// Issue #452: a file of a format only a package added by link declares is of the kind that package names, and the trial of its engine
/// knows the file for its own, as a trial of Basalt knows a Basalt pack nobody runs. Before, the trial looked for that kind's engine in the
/// program's list alone, knew nothing of the file and was refused: no model known to chat.
#[test]
fn a_trial_of_a_package_added_by_link_starts_a_file_of_its_own_format_that_no_assembly_runs() {
    let (_folder, app) = controller("trial-linked-format", "http://127.0.0.1:9", "2.66.0");
    let link =
        json!({"url": "https://example.org/sierra-serve.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
    let package = trial_package()
        .replace("artifacts = [\"llm-gguf\"]\nformats = [\"gguf\"]", "artifacts = [\"sierra-pack\"]\nformats = [\"spack\"]");
    assert_ne!(package, crate::domain::runner::LINKED_SERVE, "the package says a format of its own");
    let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": package});
    app.admin.change(|doc| doc.insert("addedEngines".to_string(), json!({"sierra-serve": entry})));
    let pack = "sierra-pack/sierra/model.spack";
    let file = app.models_dir().join(pack);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::File::create(&file).unwrap().set_len(2 << 20).unwrap();
    let plan = EngineTrialRuns::of(&app).plan("box", "sierra-serve", "v1").unwrap();
    let plan = plan.unwrap_or_else(|why| panic!("refused: {why}"));
    assert_eq!((plan.job.as_str(), plan.model.as_str()), ("llm", pack), "its own file, which no assembly runs");
    assert!(plan.choice.contains("sierra-serve declares support for its file"), "by its package's word: {}", plan.choice);
}

/// Issue #451: a package added by link may say not what its engine does (`engine.jobs` is not asked of a link), and its fork of llama.cpp
/// still starts. Its trial is refused in the words /engines writes in the gap of that field, which name the silence — not as a list of
/// its jobs that comes out empty («does ()»). The same fork that says its job is planned: the words are for the silence alone.
#[test]
fn a_trial_of_a_package_that_says_not_what_its_engine_does_is_refused_in_the_words_of_that_gap() {
    let (_folder, app) = controller("trial-silent-fork", "http://127.0.0.1:9", "2.66.0");
    let link =
        json!({"url": "https://example.org/sierra-fork.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
    let add = |package: &str| {
        let entry = json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": package});
        app.admin.change(|doc| doc.insert("addedEngines".to_string(), json!({"sierra-fork": entry})));
    };
    let silent = crate::domain::runner::LINKED_FORK.replace("jobs = [\"llm\"]\n", "");
    assert_ne!(silent, crate::domain::runner::LINKED_FORK, "the fork's package says its job, and the test takes it away");
    add(&silent);
    gguf(&app, CHAT_SMALL, 3);
    assembly(&app, "c0a1b2c3d", json!({"RUNNER": "sierra-fork", "MODEL_FILE": CHAT_SMALL}));
    let refused = EngineTrialRuns::of(&app).plan("box", "sierra-fork", "v1").unwrap().unwrap_err();
    assert_eq!(refused, "sierra-fork: the package says not what the engine does: a trial asks it nothing", "the gap's words");
    assert!(!refused.contains("()"), "negative: no empty list of jobs: {refused}");
    add(crate::domain::runner::LINKED_FORK);
    let plan = EngineTrialRuns::of(&app).plan("box", "sierra-fork", "v1").unwrap().unwrap();
    assert_eq!(plan.job, "llm", "negative: a package that says its job is tried by it");
}

/// A report of the machine `box`, `after` seconds from now, that says no install and no trial runs there (#361).
fn the_machine_says_no_trial_runs(app: &App, after: i64) {
    let now = app.now_whole() + after;
    let report = json!({"engineInstall": {"running": false}, "engineTrial": {"running": false}});
    app.admin.saving(|doc| HandedTrials::heard(doc, "box", &report, now));
}

/// An on-demand group of the machine `box` on its card 0, made with no assembly and switched on by the operator, as a group is made off
/// (issue #460).
fn group_on_card_0(app: &App) -> String {
    let groups = OnDemandGroups::of(app);
    let id = groups.create(&json!({"hostId": "box", "cards": [0]})).unwrap()["group"]["id"].as_str().unwrap().to_string();
    let on = groups.switch(&json!({"groupId": id, "on": true})).unwrap();
    assert_eq!(on["group"]["on"], json!(true), "{on}");
    id
}

/// Issue #345: the cards of a group switched on are no room for a trial. The plan names them, read where the start of an assembly reads
/// them, and the scout runs on none of them (its rule, `TrialRoom::choose`); a machine with no group on is planned as before, and the
/// plan says no field an older scout would refuse.
#[test]
fn a_trial_is_told_the_cards_of_a_group_switched_on_and_a_plan_with_none_on_says_no_field() {
    let scout = StandInScout::routed(&[("/api/engines/trial", json!({"running": true}))]);
    let (_folder, app) = controller("trial-held-cards", &scout.address, "2.70.0");
    let trials = EngineTrialRuns::of(&app);
    let before = trials.plan("box", "basalt", "0.5.5").unwrap().unwrap();
    assert!(before.held_cards.is_empty(), "negative: no group, no card held back");
    assert!(before.json().get("heldCards").is_none(), "and no field: the plan an older scout runs, as before");

    let id = group_on_card_0(&app);
    trials.start(&json!({"hostId": "box", "engine": "basalt", "version": "0.5.5"})).unwrap();
    let handed = TrialPlan::read(&scout.bodies()[0]["trial"]).unwrap();
    assert_eq!(handed.held_cards, vec![TrialHeldCard { card: 0, group: id.clone() }], "the group's card, named with its group");

    // The same fact the start of an assembly reads: the group switched off, its card is anybody's — for a trial as for a start.
    OnDemandGroups::of(&app).switch(&json!({"groupId": id, "on": false})).unwrap();
    let off = trials.plan("box", "basalt", "0.5.5").unwrap().unwrap();
    assert!(off.held_cards.is_empty(), "negative: a group switched off holds no card back");
}

/// Issue #345: a scout older than `HOLDS_BACK` would run a trial on the card of a group switched on, and would refuse a plan that names
/// it. While a group of its machine is on, the trial is refused before the machine is asked, kept as refused, in words that say why and
/// what mends it — the scout, not the room or the engine; with no group on, the older scout tries the version as it always did.
#[test]
fn a_scout_that_cannot_keep_a_trial_off_a_group_s_cards_is_told_to_update_while_a_group_is_on() {
    let scout = StandInScout::routed(&[("/api/engines/trial", json!({"running": true}))]);
    let (_folder, app) = controller("trial-held-old-scout", &scout.address, "2.68.0");
    let trials = EngineTrialRuns::of(&app);
    let asked = || json!({"hostId": "box", "engine": "basalt", "version": "0.5.5"});
    assert_eq!(
        trials.start(&asked()).unwrap()["job"],
        json!({"running": true}),
        "negative: no group on, an older scout tries it"
    );
    // That trial over by its machine's word: while it runs, no group of the machine is switched on (#361).
    the_machine_says_no_trial_runs(&app, 60);
    let id = group_on_card_0(&app);
    let answer = trials.start(&asked()).unwrap();
    let words = "box: its scout 2.68.0 does not keep a trial off the cards an on-demand group switched on holds — update the scout to 2.70.0";
    assert_eq!(
        (answer["trial"]["verdict"]["state"].clone(), answer["trial"]["verdict"]["why"].clone()),
        (json!("refused"), json!(words))
    );
    assert_eq!(scout.bodies().len(), 1, "nothing asked of the machine past the first trial");
    OnDemandGroups::of(&app).switch(&json!({"groupId": id, "on": false})).unwrap();
    assert_eq!(trials.start(&asked()).unwrap()["job"], json!({"running": true}), "negative: the group off, it is tried again");
}

/// Issue #345: an install hands its version's trial with the cards held back as well; to an older scout, while a group is on, it hands
/// none — the trial kept as refused in the words of the update —, and the install goes on all the same.
#[test]
fn an_install_hands_the_held_cards_with_its_trial_and_to_an_older_scout_no_trial_while_a_group_is_on() {
    let scout = StandInScout::routed(&[("/api/engines/install", json!({"running": true}))]);
    let (_folder, app) = controller("trial-install-held", &scout.address, "2.70.0");
    let id = group_on_card_0(&app);
    let package = app.runners.plan("basalt").unwrap().clone();
    let answer = crate::fleet::engine_installs::EngineInstalls::of(&app).install_plan("box", &package).unwrap();
    assert_eq!(answer["trial"], json!("planned"), "{answer}");
    assert_eq!(scout.bodies()[0]["trial"]["heldCards"], json!([{"card": 0, "group": id}]));

    let (_old_folder, old) = controller("trial-install-held-old", &scout.address, "2.68.0");
    group_on_card_0(&old);
    let answer = crate::fleet::engine_installs::EngineInstalls::of(&old).install_plan("box", &package).unwrap();
    assert_eq!(answer["trial"]["verdict"]["state"], json!("refused"), "{answer}");
    assert!(answer["trial"]["verdict"]["why"].as_str().unwrap().contains("update the scout to 2.70.0"), "{answer}");
    assert!(scout.bodies()[1].get("trial").is_none(), "no trial to the older scout");
    assert_eq!(scout.bodies()[1]["plan"]["engine"], json!("basalt"), "the install goes all the same");
}

/// A report of the machine `box` now: its scout where it was, its card 0, and its install and trial jobs as `install` and `trial` say
/// them (#361).
fn reported(app: &App, install: Value, trial: Value) {
    let was = app.admin.read(|doc| doc["topology"]["hosts"]["box"].clone());
    let payload = json!({
        "host": {"id": "box", "name": "Box"}, "scoutVersion": "2.70.0", "agentUrl": was["agentUrl"],
        "gpus": [{"index": 0, "uuid": "GPU-0", "name": "NVIDIA GeForce RTX 5090"}],
        "engineInstall": install, "engineTrial": trial,
    });
    FleetReads::of(app).record(&payload, false).unwrap();
}

/// The switch of the group `id` on, refused: its status, its words, its key and params.
fn switch_on_refused(app: &App, id: &str) -> (u16, String, Value) {
    let error = OnDemandGroups::of(app).switch(&json!({"groupId": id, "on": true})).unwrap_err();
    let answer = error.answer();
    (error.status, error.message, json!({"key": answer["key"], "params": answer["params"]}))
}

fn switch_on(app: &App, id: &str) -> Value {
    OnDemandGroups::of(app).switch(&json!({"groupId": id, "on": true})).unwrap()["group"]["on"].clone()
}

fn switch_off(app: &App, id: &str) {
    OnDemandGroups::of(app).switch(&json!({"groupId": id, "on": false})).unwrap();
}

/// Issue #361, the first hole: a trial runs on the machine, and its scout does not say on which card — so the group of card 0 is not
/// switched on: the refusal names the group's cards and the trial, why its card is not said, and how long it may take. Its machine
/// saying it is over, the group is switched on. A word of a machine silent for longer than `WORD_SECONDS` holds nothing: a scout gone
/// with a trial «running» in its last report does not bar the group for good.
#[test]
fn a_group_is_not_switched_on_while_a_trial_runs_on_its_machine_and_a_silent_machine_holds_it_no_longer() {
    let clock = HandClock::at(1_800_000_000);
    let (_folder, app) = controller_on(&clock, "trial-runs-group", "http://127.0.0.1:9", "2.70.0");
    let id = group_on_card_0(&app);
    switch_off(&app, &id);
    reported(&app, json!({"running": false}), json!({"running": true, "tag": "basalt@0.5.5"}));
    let (status, words, said) = switch_on_refused(&app, &id);
    assert_eq!(
        (status, words.as_str()),
        (409, format!("the on-demand group {id} cannot take its cards: GPU 0: the trial of basalt@0.5.5 runs on this machine, and its scout does not say on which card; it ends by its own limits in 15 min at most once it starts — wait for its end, then try again").as_str())
    );
    assert_eq!(said, json!({"key": "onDemandCardsTrial", "params": {"group": id, "cards": "GPU 0", "trial": "basalt@0.5.5"}}));
    clock.pass(60);
    reported(&app, json!({"running": false}), json!({"running": false, "tag": "basalt@0.5.5"}));
    assert_eq!(switch_on(&app, &id), json!(true), "negative: the trial over by its machine's word, the group is on");

    switch_off(&app, &id);
    reported(&app, json!({"running": false}), json!({"running": true, "tag": "basalt@0.5.5"}));
    clock.pass(HandedTrials::WORD_SECONDS as u64);
    assert_eq!(switch_on_refused(&app, &id).0, 409, "a word {} s old still holds", HandedTrials::WORD_SECONDS);
    clock.pass(1);
    assert_eq!(switch_on(&app, &id), json!(true), "a machine silent longer holds nothing: its last word is no trial for good");
}

/// Issue #361, the second hole: a trial is planned before it is handed — before an install, to run after it. A group switched on in
/// between is read into the plan as it is handed, under the lock its switch takes: the trial runs on none of its cards.
#[test]
fn a_group_switched_on_after_a_trial_is_planned_is_in_the_plan_as_it_is_handed() {
    let scout = StandInScout::routed(&[]);
    let (_folder, app) = controller("trial-held-on-hand", &scout.address, "2.70.0");
    let trials = EngineTrialRuns::of(&app);
    let planned = trials.plan("box", "basalt", "0.5.5").unwrap().unwrap();
    assert!(planned.held_cards.is_empty(), "no group when it was planned");
    let id = group_on_card_0(&app);
    let handing = trials.hand("box", planned).unwrap();
    assert_eq!(
        handing.plan.held_cards,
        vec![TrialHeldCard { card: 0, group: id.clone() }],
        "the group switched on since is in it"
    );
    drop(handing);
    switch_off(&app, &id);
    assert_eq!(switch_on(&app, &id), json!(true), "negative: a trial dropped before its scout took it leaves no mark behind");
}

/// Issue #361, the second hole from the other side: a trial handed with an install waits for the install, however long it takes, and no
/// group of its machine is switched on meanwhile — each report that says the install runs renews the word, every minute for twenty —;
/// then the trial runs, and still none is; the machine says neither, and the group is on. A trial its scout never took — the install
/// refused — leaves no mark, and a mark whose machine falls silent goes after `WORD_SECONDS`.
#[test]
fn while_a_trial_handed_with_an_install_waits_or_runs_no_group_of_its_machine_is_switched_on() {
    let clock = HandClock::at(1_800_000_000);
    let scout = StandInScout::routed(&[("/api/engines/install", json!({"running": true}))]);
    let (_folder, app) = controller_on(&clock, "trial-install-waits", &scout.address, "2.70.0");
    let id = group_on_card_0(&app);
    switch_off(&app, &id);
    let laid_record = app.admin.read(|doc| doc["topology"]["hosts"]["box"].clone());
    let package = app.runners.plan("basalt").unwrap().clone();
    let again = EngineTrialRuns::of(&app).plan("box", "basalt", "0.5.5").unwrap().unwrap();
    let installs = crate::fleet::engine_installs::EngineInstalls::of(&app);
    assert_eq!(installs.install_plan("box", &package).unwrap()["trial"], json!("planned"));
    let (status, words, _) = switch_on_refused(&app, &id);
    assert_eq!(status, 409);
    assert!(words.contains("GPU 0: the trial of basalt@0.5.5 was just handed to this machine's scout"), "{words}");

    for minute in 1..=20 {
        clock.pass(60);
        reported(&app, json!({"running": true, "tag": "basalt@0.5.5"}), json!({"running": false}));
        let (status, words, _) = switch_on_refused(&app, &id);
        assert_eq!(status, 409, "minute {minute} of the install");
        assert!(words.contains("the trial of basalt@0.5.5 waits for its install to end on this machine"), "{words}");
        if minute == 10 {
            // The same version handed again meanwhile, and not taken — its scout refuses a second install —: the mark of the one that
            // runs comes back.
            drop(EngineTrialRuns::of(&app).hand("box", again.clone()).unwrap());
            assert!(switch_on_refused(&app, &id).1.contains("waits for its install"), "the install that runs still holds them");
        }
    }
    clock.pass(60);
    reported(&app, json!({"running": true, "tag": "basalt@0.5.5"}), json!({"running": true, "tag": "basalt@0.5.5"}));
    assert!(switch_on_refused(&app, &id).1.contains("runs on this machine"), "the install handed over to its trial");
    clock.pass(60);
    reported(&app, json!({"running": false, "tag": "basalt@0.5.5"}), json!({"running": false, "tag": "basalt@0.5.5"}));
    assert_eq!(switch_on(&app, &id), json!(true), "negative: neither runs, the group is on");

    // A mark whose machine says nothing after it goes once the word is older than the rule: the trial never went, as far as anyone knows.
    switch_off(&app, &id);
    app.admin.change(|doc| Topology::of(doc).hosts().insert("box".to_string(), laid_record.clone()));
    assert_eq!(installs.install_plan("box", &package).unwrap()["trial"], json!("planned"));
    clock.pass(HandedTrials::WORD_SECONDS as u64);
    assert_eq!(switch_on_refused(&app, &id).0, 409, "a word {} s old still holds", HandedTrials::WORD_SECONDS);
    clock.pass(1);
    assert_eq!(switch_on(&app, &id), json!(true), "a mark nobody renewed holds nothing for good");

    // An install its scout refuses hands no trial: the mark goes with the refusal.
    switch_off(&app, &id);
    let (_folder, refusing) = controller_on(&clock, "trial-install-refused", &StandInScout::routed(&[]).address, "2.70.0");
    let other = group_on_card_0(&refusing);
    switch_off(&refusing, &other);
    assert!(crate::fleet::engine_installs::EngineInstalls::of(&refusing).install_plan("box", &package).is_err());
    assert_eq!(switch_on(&refusing, &other), json!(true), "negative: an install refused leaves no trial behind");
}

/// A report of the machine `box` now, as a scout of #362 makes it: its two cards, both engines installed whole, its SSD cache with a
/// folder chosen for what a cell makes, no install running, and its trial job as `trial` says it.
fn reported_trial(app: &App, trial: Value) {
    let was = app.admin.read(|doc| doc["topology"]["hosts"]["box"].clone());
    let payload = json!({
        "host": {"id": "box", "name": "Box"}, "scoutVersion": "2.70.0", "agentUrl": was["agentUrl"],
        "gpus": [
            {"index": 0, "uuid": "GPU-0", "name": "NVIDIA GeForce RTX 5090"},
            {"index": 1, "uuid": "GPU-1", "name": "NVIDIA GeForce RTX 3090"},
        ],
        "installedEngines": [installed("basalt", "0.5.5"), installed("moonshine", "0.1.6")],
        "modelCache": {"keep": 3, "work": {"dir": "/ssd/caravan-work", "chosen": true}},
        "engineInstall": {"running": false}, "engineTrial": trial,
    });
    FleetReads::of(app).record(&payload, false).unwrap();
}

/// The job of the trial `tag` that runs, as its scout says it: where it runs as `on` says, and no field at all where `on` is none — a
/// scout before #362.
fn running(tag: &str, on: Option<Value>) -> Value {
    let mut job = json!({"running": true, "tag": tag});
    if let Some(on) = on {
        job["on"] = on;
    }
    job
}

/// An on-demand group of the machine `box` on its card 1, made while nothing runs there: off, as a group is made (issue #460).
fn group_off_on_card_1(app: &App) -> String {
    reported_trial(app, json!({"running": false}));
    let made = OnDemandGroups::of(app).create(&json!({"hostId": "box", "cards": [1]})).unwrap();
    assert_eq!(made["group"]["on"], json!(false), "{made}");
    made["group"]["id"].as_str().unwrap().to_string()
}

/// Issue #362: a scout that says where its trial runs holds off the group of that card alone. On card 0 the group of card 1 is switched
/// on beside it, and so it is beside a trial on the processor; on card 1, the group's own, it is not, and the refusal names the card
/// under its own key. A trial that has not chosen yet (`on` null), a scout before #362 (no `on`) and an `on` that does not read hold
/// the machine whole, under the key of #361.
#[test]
fn a_trial_its_scout_says_on_a_card_holds_off_the_group_of_that_card_and_no_other() {
    let clock = HandClock::at(1_800_000_000);
    let (_folder, app) = controller_on(&clock, "trial-on-a-card", "http://127.0.0.1:9", "2.70.0");
    let id = group_off_on_card_1(&app);
    let tag = "basalt@0.5.5";
    for (on, where_) in
        [(json!({"card": 0, "name": "NVIDIA GeForce RTX 5090"}), "card 0"), (json!({"cpu": true}), "the processor")]
    {
        reported_trial(&app, running(tag, Some(on)));
        assert_eq!(switch_on(&app, &id), json!(true), "a trial on {where_} holds no card of the group of card 1");
        switch_off(&app, &id);
    }

    reported_trial(&app, running(tag, Some(json!({"card": 1, "name": "NVIDIA GeForce RTX 3090"}))));
    let (status, words, said) = switch_on_refused(&app, &id);
    assert_eq!(
        (status, words.as_str()),
        (409, format!("the on-demand group {id} cannot take its cards: GPU 1: the trial of {tag} runs on GPU 1 of this machine; it ends by its own limits in 15 min at most once it starts — wait for its end, then try again").as_str())
    );
    let params = json!({"group": id, "cards": "GPU 1", "trial": tag, "card": "GPU 1"});
    assert_eq!(said, json!({"key": "onDemandCardsTrialOn", "params": params}));

    for (on, why) in [
        (Some(Value::Null), "runs on this machine and has not chosen its card yet"),
        (None, "runs on this machine, and its scout does not say on which card"),
        (Some(json!({"card": "one"})), "runs on this machine, and its scout does not say on which card"),
    ] {
        reported_trial(&app, running(tag, on.clone()));
        let (status, words, said) = switch_on_refused(&app, &id);
        assert_eq!(
            (status, said["key"].clone()),
            (409, json!("onDemandCardsTrial")),
            "{on:?}: the machine whole, as #361 has it"
        );
        assert!(words.contains(why), "{on:?}: {words}");
    }
    reported_trial(&app, json!({"running": false, "tag": tag, "on": null}));
    assert_eq!(switch_on(&app, &id), json!(true), "negative: no trial runs, the group is on");
}

/// Issue #362: a machine may hold two trials at once — one its report says runs on a card, and one handed since, which takes a card free
/// when it starts. Each is weighed: the one handed holds the machine whole until its own report says its card. A report heard so soon
/// after its scout took a trial of the same version that it may have been made before says the run before: its card is not believed,
/// and the mark speaks for the trial until a later report.
#[test]
fn a_trial_handed_beside_one_said_on_another_card_holds_the_machine_until_its_own_card_is_said() {
    let clock = HandClock::at(1_800_000_000);
    let scout = StandInScout::routed(&[("/api/engines/trial", json!({"running": true}))]);
    let (_folder, app) = controller_on(&clock, "trial-beside-trial", &scout.address, "2.70.0");
    let id = group_off_on_card_1(&app);
    let card_0 = || Some(json!({"card": 0, "name": "NVIDIA GeForce RTX 5090"}));
    let basalt = json!({"hostId": "box", "engine": "basalt", "version": "0.5.5"});
    reported_trial(&app, running("moonshine@0.1.6", card_0()));
    assert_eq!(switch_on(&app, &id), json!(true), "the one trial there runs on card 0");
    switch_off(&app, &id);

    // moonshine's trial ended since that report, and basalt's is handed: it takes a card free when it starts, card 1 among them.
    clock.pass(30);
    let handed = EngineTrialRuns::of(&app).start(&basalt).unwrap();
    assert_eq!(handed["job"], json!({"running": true}), "handed and taken: {handed}");
    let (status, words, said) = switch_on_refused(&app, &id);
    assert_eq!((status, said["key"].clone()), (409, json!("onDemandCardsTrial")), "{words}");
    assert!(words.contains("the trial of basalt@0.5.5 was just handed to this machine's scout"), "{words}");
    clock.pass(30);
    reported_trial(&app, running("basalt@0.5.5", card_0()));
    assert_eq!(switch_on(&app, &id), json!(true), "its own report says card 0: the group of card 1 is on");
    switch_off(&app, &id);

    // The same version tried again at once: a report heard 5 s after the take may be one made before it, of the run before.
    clock.pass(60);
    reported_trial(&app, json!({"running": false, "tag": "basalt@0.5.5", "on": null}));
    assert_eq!(EngineTrialRuns::of(&app).start(&basalt).unwrap()["job"], json!({"running": true}), "handed again and taken");
    clock.pass(5);
    reported_trial(&app, running("basalt@0.5.5", card_0()));
    let (status, words, _) = switch_on_refused(&app, &id);
    assert_eq!(status, 409, "a report 5 s after the take does not say this run's card: {words}");
    clock.pass(60);
    reported_trial(&app, running("basalt@0.5.5", card_0()));
    assert_eq!(switch_on(&app, &id), json!(true), "negative: a report past the settle says this run's card, card 0");
}

#[test]
fn the_trial_has_its_own_window() {
    let (_folder, app) = controller("trial-window-one-place", "http://127.0.0.1:9", "2.65.0");
    let trial = || {
        let commands = TrialCommands::of(&app.runners, "llama-server", "llm").unwrap().unwrap();
        commands.values.get(rules::AliasRole::Context.id()).map(crate::domain::aliases::BuildValue::json)
    };
    assert_eq!(trial(), Some(json!("4096")), "negative: and the trial keeps its own window");
}

#[test]
fn a_trial_uses_neither_the_first_nor_the_second_owner_binding() {
    let (_folder, app) = controller("trial-independent", "http://127.0.0.1:9", "2.65.0");
    gguf(&app, CHAT_SMALL, 3);
    assembly(&app, "c0a1b2c3d", json!({"MODEL_FILE": CHAT_SMALL}));
    app.admin.change(|doc| {
        doc.get_mut("topology").unwrap()["serverSlots"]["c0a1b2c3d"] =
            json!({"config":{"MODEL_FILE":CHAT_SMALL,"ENABLE_EMBEDDINGS":"0"}});
        doc.remove("engineIds");
        doc.remove("paramEntries");
    });
    let plan = || EngineTrialRuns::of(&app).plan("box", "llama-server", "b1").unwrap().unwrap();
    let original = plan();
    let line = &original.start.command;
    for flag in ["--ctx-size 4096", "--parallel 1", "--jinja", "--n-gpu-layers 999"] {
        assert!(line.contains(flag), "{flag} missing in {line}");
    }
    app.admin.read(|doc| assert!(!doc.contains_key("engineIds") && !doc.contains_key("paramEntries")));
    for (a, b) in [(1, 2), (2, 1)] {
        app.admin.change(|doc| {
            doc.insert(
                "engineIds".into(),
                json!({"next":3,"ids":[
                    {"number":"E1","engine":"llama-server","version":{"kind":"package"},"place":a},
                    {"number":"E2","engine":"llama-server","version":{"kind":"package"},"place":b}
                ]}),
            );
            crate::tests::OwnerAliases::put(doc, &app.runners);
            doc.get_mut("paramEntries").unwrap()["context"]["commands"] =
                json!({"E1":{"words":["--first","{v}"]},"E2":{"words":["--second","{v}"]}});
        });
        let before = app.admin.read(|doc| doc.clone());
        assert_eq!(plan(), original);
        app.admin.read(|doc| assert_eq!(&before, doc));
    }
}

#[test]
fn uncertain_old_embeddings_rule_out_every_quant_without_proving_embedding_work() {
    let (_folder, app) = controller("trial-uncertain-embeddings", "http://127.0.0.1:9", "2.65.0");
    let other = "proton-GGUF/proton/F16/proton-F16.gguf";
    gguf(&app, EMBED, 1);
    gguf(&app, other, 2);
    gguf(&app, CHAT_SMALL, 5);
    for (chat, old) in [("c0a1b2c3d", "c0a1b2c3e"), ("c0a1b2c3e", "c0a1b2c3d")] {
        assembly(&app, chat, json!({"MODEL_FILE": EMBED}));
        for bad in [
            json!({"config":{"MODEL_FILE":other,"ENABLE_EMBEDDINGS":[]}}),
            json!({"config":{"MODEL_FILE":other},"valuesRefused":["opaque"]}),
            json!({"config":{"MODEL_FILE":other},"values":{},"engineId":"E98765"}),
        ] {
            app.admin.change(|doc| {
                let slots = &mut doc.get_mut("topology").unwrap()["serverSlots"];
                slots[old] = bad;
                slots[chat]["config"]["ENABLE_EMBEDDINGS"] = json!("1");
                slots[chat]["config"]["roleWords"] = json!({(rules::AliasRole::EmbeddingMode.id()):"true"});
            });
            let plan = || EngineTrialRuns::of(&app).plan("box", "llama-server", "b1").unwrap();
            let why = plan().unwrap_err();
            assert!(why.contains("unknown") && why.contains(old), "{why}");
            let rows = EngineTrialRuns::of(&app).library();
            app.admin.read(|doc| {
                let work = ModelWork::read(doc, &app.runners, "");
                assert!(
                    work.pick(
                        &rows,
                        &["llm-gguf"],
                        "embed",
                        TrialBuild { engine: "llama-server", version: "b1", passed_model: None }
                    )
                    .is_err()
                );
            });
            assembly(&app, "c0a1b2c3f", json!({"MODEL_FILE":CHAT_SMALL}));
            assert_eq!(plan().unwrap().model, CHAT_SMALL);
            app.admin.change(|doc| Topology::of(doc).drop_slot("c0a1b2c3f"));
        }
        app.admin.change(|doc| {
            doc.get_mut("topology").unwrap()["serverSlots"][old] = json!({"config":{"MODEL_FILE":other,"ENABLE_EMBEDDINGS":"0"}});
        });
        assert_eq!(EngineTrialRuns::of(&app).plan("box", "llama-server", "b1").unwrap().unwrap().model, EMBED);
    }
}

#[test]
fn the_embedding_switch_must_have_a_command_on_this_slots_id() {
    use crate::domain::aliases::AliasRoles;
    let (_folder, app) = controller("trial-selected-id", "http://127.0.0.1:9", "2.65.0");
    gguf(&app, EMBED, 1);
    for (a, b) in [(1, 2), (2, 1)] {
        app.admin.change(|doc| {
            doc.insert(
                "engineIds".into(),
                json!({"next":3,"ids":[
                    {"number":"E1","engine":"llama-server","version":{"kind":"package"},"place":a},
                    {"number":"E2","engine":"llama-server","version":{"kind":"package"},"place":b}
                ]}),
            );
            crate::tests::OwnerAliases::put(doc, &app.runners);
            let roles = AliasRoles::of(doc, &app.runners).unwrap();
            let holder = roles.holder(rules::AliasRole::EmbeddingMode).unwrap();
            doc.get_mut("paramEntries").unwrap()[&holder.id]["commands"].as_object_mut().unwrap().remove("E1");
            Topology::of(doc).slots().insert(
                "c0a1b2c3d".into(),
                json!({
                    "engineId":"E2","config":{"MODEL_FILE":EMBED,"ENABLE_EMBEDDINGS":"0"},
                    "values":{(holder.id.clone()):true}
                }),
            );
        });
        let plan = || EngineTrialRuns::of(&app).plan("box", "llama-server", "b1").unwrap();
        let before = app.admin.read(|doc| doc.clone());
        assert!(plan().is_err());
        app.admin.read(|doc| assert_eq!(doc, &before));
        app.admin.change(|doc| doc.get_mut("topology").unwrap()["serverSlots"]["c0a1b2c3d"]["engineId"] = json!("E1"));
        assert_eq!(plan().unwrap().model, EMBED);
        app.admin.change(|doc| doc.get_mut("topology").unwrap()["serverSlots"]["c0a1b2c3d"]["engineId"] = Value::Null);
        assert!(plan().unwrap_err().contains("unknown"));
    }
}
