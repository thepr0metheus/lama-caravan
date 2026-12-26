//! A change of settings is for the next start. What is running belongs to this one (#772).
use super::*;
use crate::tests::{HandClock, StandIn, TestApp, TestFolder, gguf_file};

struct Card {
    _folder: TestFolder,
    app: std::sync::Arc<App>,
}

impl Card {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(&format!("model-of-the-run-{name}"));
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        Self { _folder: folder, app }
    }

    fn read(&self, slot: Value, path: &str, word: &str) -> Value {
        let body = json!({"status": "ok","model":word}).to_string();
        let scout = StandIn::serving_at_once(move |_| StandIn::answer("200 OK", "", body.as_bytes()));
        self.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let node = json!({"id":"c1","running":true,"phase":"running","modelPath":path,"port":22001,"listening":true});
            topology
                .hosts()
                .insert("box".to_string(), json!({"id":"box","ip":"127.0.0.1","agentUrl":scout.address(),"llamaNodes":[node]}));
            topology.put_slot("c1", slot);
        });
        TopologyServer::of(&self.app).state()["llamaServers"][0].clone()
    }
}

#[test]
fn the_running_card_and_its_window_stay_with_the_file_on_the_machine() {
    let card = Card::new("window");
    let root = card.app.models_dir();
    std::fs::create_dir_all(&root).unwrap();
    gguf_file(
        &root.join("after.gguf"),
        &[("general.architecture", json!("llama")), ("llama.context_length", json!(8192))],
        &[],
        4096,
    );
    assert_eq!(CellCommand::of(&card.app).trained_window("after.gguf", Some(&root)), Some(8192), "{root:?}");
    let slot = json!({"hostId":"box","config":{"MODEL_FILE":"after.gguf"}});
    let before = card.read(slot.clone(), "/cache/before.gguf", "ignore");
    assert_eq!(before["model"], "before.gguf");
    assert_eq!(before["modelPath"], "/cache/before.gguf");
    assert_eq!(before["ctxTrained"], Value::Null);
    let same = card.read(slot, "/cache/after.gguf", "");
    assert_eq!(same["ctxTrained"], 8192, "{same}");
}

#[test]
fn a_run_names_a_checkpoint_by_its_library_folder_or_its_table_word() {
    let card = Card::new("checkpoint");
    let place = "Iris/Maker/Other";
    std::fs::create_dir_all(card.app.models_dir().join(place)).unwrap();
    let saved = json!({"hostId":"box","config":{"RUNNER":"vllm","VLLM_MODEL":"New/Maker/Other"}});
    assert_eq!(card.read(saved.clone(), "/copy/Iris/Maker/Other", "")["model"], "Iris");
    assert_eq!(card.read(saved, "/copy/New/Maker/Other", "")["model"], "New");
    let home = json!({"hostId":"box","config":{"RUNNER":"vllm","VLLM_MODEL":"~/Iris/Maker/Other"}});
    assert_eq!(card.read(home, "/copy/Iris/Maker/Other", "")["model"], "Other");
    let speech = json!({"hostId":"box","config":{"RUNNER":"whisper","WHISPER_MODEL":"base"}});
    assert_eq!(card.read(speech, "/copy/faster-whisper-tiny/Systran/default", "")["model"], "tiny");
}

#[test]
fn a_health_word_can_name_a_run_but_does_not_relabel_the_same_model() {
    let card = Card::new("health-word");
    let said =
        |saved: &str, live: &str| card.read(json!({"hostId":"box","config":{"RUNNER":"ollama","ENGINE_MODEL":saved}}), "", live);
    let other = said("iris:v2", "iris:v1");
    assert_eq!(other["cellMeta"]["model"], "iris:v1", "{other}");
    assert_eq!(other["model"], "iris:v1");
    assert_eq!(other["modelPath"], "iris:v1");
    assert_eq!(said("maker/Iris", "iris:v1")["model"], "Iris");
    let moved = json!({"hostId":"box","config":{"RUNNER":"vllm","VLLM_MODEL":"next"},"runsOn":{"engine":"moonshine","at":900}});
    assert_eq!(card.read(moved, "", "moonshine-ru")["model"], "ru");
}
