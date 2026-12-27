use super::*;
use crate::fleet::reports::FleetReads;
use crate::models::gc::tests::{controller_at, put, topology};
use serde_json::json;

/// What the machine says of a command that it only puts up: its first letters.
const LINE: &str = "cd ~/engine && exec python3 server.py --port $PORT --model ~/caravan-models/M/ol";

/// The build of machine `box` by its settings now.
fn build(model: &str) -> Value {
    json!({"RUNNER": "custom", "MODEL_FILE": model, "COMMAND": "exec python3 server.py --model $MODEL"})
}

/// A report of machine `box`, whose build `c1` is at `phase` and is said to read `model`.
fn hears(app: &App, phase: &str, model: &str) {
    let node = json!({"id": "c1", "port": 22007, "running": phase == "running", "phase": phase, "modelPath": model});
    FleetReads::of(app).record(&json!({"host": {"id": "box", "name": "Box"}, "llamaNodes": [node]}), false).unwrap();
}

/// A caravan of three models; `c1` was started with `M/old.gguf` and `save` was saved in its settings while its files came.
fn starting(name: &str, save: &str) -> (crate::tests::TestFolder, std::sync::Arc<App>) {
    let (folder, app) = controller_at(name, 1_000);
    for rel in ["M/old.gguf", "K/new.gguf", "N/other.gguf"] {
        put(&app, rel, b"m");
    }
    topology(&app, &[("box", 1, build("M/old.gguf"))], json!({"box": {"id": "box", "lastSeen": 1_000}}));
    hears(&app, "resolving", "M/old.gguf");
    app.admin.saving(|doc| Topology::of(doc).find_slot("c1").unwrap()["config"] = build(save));
    (folder, app)
}

/// Who reads each of the three models now, as the page of the models is told.
fn read_by(app: &App) -> Vec<(String, bool)> {
    let said = ModelGc::of(app).list_unused();
    let rows = said["files"].as_array().unwrap().iter();
    rows.map(|row| (Coerce::text(row.get("path")), row["readBy"] == json!(["box:c1"]))).collect()
}

fn all_are_read(app: &App) -> bool {
    read_by(app).iter().all(|(_, is_read)| *is_read)
}

/// For some seconds a machine names a command in the place of the model it brought (#793). The settings named another model by then, and the one the start was
/// about to read was offered as unused.
#[test]
fn a_command_on_its_way_up_holds_every_model_once_its_settings_are_others() {
    let (_folder, app) = starting("rises", "K/new.gguf");
    let old = app.models_dir().join("M/old.gguf");
    let deletes = |files: Value| ModelGc::of(&app).delete(&json!({"files": files}));
    for said in [LINE, "./start.sh", "", "~/engine/run.sh ~/caravan-models/N/other.gguf"] {
        hears(&app, "loading", said);
        assert!(all_are_read(&app), "said {said:?}: {:?}", read_by(&app));
        assert_eq!(deletes(json!(["M/old.gguf"])).unwrap_err().status, 409, "said {said:?}");
        assert!(old.exists());
    }
    hears(&app, "running", &old.to_string_lossy());
    let reads = |rel: &str| read_by(&app).contains(&(rel.to_string(), true));
    assert_eq!(
        (reads("M/old.gguf"), reads("N/other.gguf")),
        (true, false),
        "it runs, and says what it reads: {:?}",
        read_by(&app)
    );
    assert_eq!(deletes(json!(["N/other.gguf"])).unwrap()["deleted"], json!(["N/other.gguf"]));
}

/// The settings a start was sent with name what it reads, and a machine that names a model of the library says it: neither holds the others.
#[test]
fn a_start_whose_files_are_known_holds_no_other_model() {
    for (save, said) in [("M/old.gguf", LINE), ("K/new.gguf", "M/old.gguf")] {
        let (_folder, app) = starting("known", save);
        hears(&app, "loading", said);
        let expected = [("K/new.gguf", save == "K/new.gguf"), ("M/old.gguf", true), ("N/other.gguf", false)];
        let mut told = read_by(&app);
        told.sort();
        assert_eq!(told, expected.map(|(rel, is_read)| (rel.to_string(), is_read)), "saved {save}, said {said}");
    }
}

/// A build of no record, and one the controller never heard of: nobody says what they read.
#[test]
fn a_command_of_no_settings_holds_every_model_on_its_way_up() {
    let (_folder, app) = starting("no-record", "M/old.gguf");
    app.admin.saving(|doc| Topology::of(doc).drop_slot("c1"));
    hears(&app, "loading", LINE);
    assert!(all_are_read(&app), "{:?}", read_by(&app));
    hears(&app, "error", LINE);
    assert!(!read_by(&app).iter().any(|(_, is_read)| *is_read), "it failed, and reads nothing: {:?}", read_by(&app));
}

/// A person who agrees to stop the start by its name deletes the model, and the build keeps its record: its settings name another one.
#[test]
fn who_agrees_to_stop_such_a_start_deletes_the_model_and_keeps_the_build() {
    let (_folder, app) = starting("agreed-to-stop-a-start", "K/new.gguf");
    hears(&app, "loading", LINE);
    let found = ModelGc::of(&app).references();
    assert!(crate::models::gc::Owners::of(&found).of_file("N/other.gguf").contains(&"box:c1".to_string()));
    assert!(crate::models::gc::Owners::for_good(&found).of_file("N/other.gguf").is_empty(), "it loses no record with that file");
}
