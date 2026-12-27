use super::*;
use crate::fleet::machine_models::MachineOutputs;
use crate::tests::{HandClock, SilentFolder, StandIn, TestApp, TestFolder};

/// The door of a machine to its cells: a chat that sees pictures, a server of speech, a cell nobody keeps the settings of, and one that loads.
fn door() -> StandIn {
    StandIn::serving_at_once(|request| {
        let path = request.split_whitespace().nth(1).unwrap_or_default();
        let (status, said) = match path.strip_prefix("/api/cell/").unwrap_or_default() {
            "c22001/health" => ("200 OK", json!({"status": "ok"})),
            "c22001/props" => ("200 OK", json!({"modalities": {"vision": true}})),
            "c22002/health" => ("200 OK", json!({"status": "ok", "langs": ["ru", "en"], "maxAudioMs": 30_000})),
            "c22003/health" => ("200 OK", json!({"status": "ok", "kinds": ["stt.whisper"], "langs": ["fr"]})),
            "c22004/health" => ("503 Service Unavailable", json!({"error": {"message": "Loading model"}})),
            _ => ("404 Not Found", json!({})),
        };
        StandIn::answer(status, "", said.to_string().as_bytes())
    })
}

/// Issue #793: the groups write their marks with these outputs, holding every group, and the disk with the models may hang. Made with no look at it, they say what
/// the whole answer says, which looks: of cells at work, of one that loads, and of builds that do not run, one of them on an engine ID that is not of its settings.
#[test]
fn the_outputs_are_those_of_the_whole_answer_and_ask_no_disk_of_a_model() {
    let folder = TestFolder::new("outputs-no-file");
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
    let scout = door();
    let cells = ["c22001", "c22002", "c22003", "c22004", "c22005", "c22006"];
    let node = |at: usize| json!({"id": cells[at], "running": true, "phase": "running", "pid": 11 + at, "port": 22_001 + at, "listening": true, "ctxMax": 8_192});
    let model = |cell: &&str| json!({"id": format!("model of {cell}"), "copies": [{"id": cell, "state": "running", "port": 1}]});
    let host = json!({"id": "box", "ip": "127.0.0.1", "agentUrl": scout.address(), "llamaNodes": (0..4).map(node).collect::<Vec<_>>(),
        "entryModels": cells.iter().map(model).collect::<Vec<_>>()});
    app.admin.saving(|doc| {
        let speech = EngineIds::first_of_engine(doc, &app.runners, "whisper").unwrap().unwrap().number;
        let mut topology = Topology::of(doc);
        topology.hosts().insert("box".to_string(), host.clone());
        for (cell, engine, config) in [
            ("c22001", None, json!({"MODEL_FILE": "a/chat.gguf"})),
            ("c22002", None, json!({"RUNNER": "whisper", "WHISPER_MODEL": "base"})),
            ("c22004", None, json!({"MODEL_FILE": "a/slow.gguf"})),
            ("c22005", None, json!({"MODEL_FILE": "a/words.gguf", "ENABLE_EMBEDDINGS": "1"})),
            ("c22006", Some(speech), json!({"RUNNER": "llama-server", "WHISPER_MODEL": "base"})),
        ] {
            topology.put_slot(cell, json!({"hostId": "box", "engineId": engine, "config": config}));
        }
    });
    let whole = TopologyServer::of(&app).state();
    let silent = SilentFolder::of(&app.models_dir());
    let read = TopologyServer::of(&app).cells();
    drop(silent);
    let outputs = |state: &Value| MachineOutputs::outputs(std::slice::from_ref(&host), state, &app.runners);
    let (made, drawn) = (outputs(&read.state), outputs(&whole));
    assert_eq!(made, drawn);
    let facts = |cell: usize| ["jobs", "inputs", "languages", "maxAudioMs", "contextLength"].map(|fact| made[cell][fact].clone());
    let none = Value::Null;
    assert_eq!(facts(0), [json!(["llm"]), json!(["text", "image"]), none.clone(), none.clone(), json!(8_192)], "{made:?}");
    assert_eq!(facts(1), [json!(["asr"]), none.clone(), json!(["ru", "en"]), json!(30_000), json!(8_192)]);
    assert_eq!(facts(2), [json!(["asr"]), none.clone(), json!(["fr"]), none.clone(), json!(8_192)], "by its own word");
    assert_eq!((facts(4)[0].clone(), facts(5)[0].clone()), (json!(["embed"]), json!(["asr"])), "neither runs");
    assert_eq!(read.unsaid, ["c22004 14"], "one that loads has yet to say what it is");
}
