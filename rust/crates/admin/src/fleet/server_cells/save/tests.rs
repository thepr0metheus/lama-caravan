//! Tests of issue #772: the record of a build names the model its settings name, by the field its engine keeps it in. A save wrote `MODEL_FILE`
//! alone. A build of any other engine kept the model of before in its record: the clean-up held that model's files for the build and offered
//! to delete both, and a release of before started it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::fleet::cell_ops::CellOps;
use crate::models::gc::ModelGc;
use crate::tests::{PinsHeld, TestApp, TestFolder};
use std::path::Path;
use std::sync::Arc;

const CELL: &str = "c00000001";
const FIRST: &str = "first/M";
const SECOND: &str = "second/M";

/// One build, kept as a test says, and its settings saved as the page saves them.
struct KeptBuild {
    app: Arc<App>,
    _folder: TestFolder,
}

impl KeptBuild {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::over(&folder.path, &[]);
        PinsHeld::on(&app, "box");
        Self { app, _folder: folder }
    }

    /// The build stands on settings `config` alone, its record naming `model`: as its last start or a release of before left it.
    fn stands(&self, model: &str, config: &Value) {
        let slot = json!({"id": CELL, "hostId": "box", "model": model, "config": config});
        self.app.admin.saving(|doc| Topology::of(doc).put_slot(CELL, slot));
    }

    /// Settings `config` saved, on engine ID `engine_id` where one is said: the model its record names then.
    fn save(&self, config: &Value, engine_id: Option<&str>) -> Option<String> {
        let mut body = json!({"cellId": CELL, "values": {}, "config": config});
        if let Some(number) = engine_id {
            Coerce::put(&mut body, "engineId", json!(number));
        }
        CellOps::of(&self.app).save_config(&body, "").unwrap();
        self.app.admin.read(|doc| doc["topology"]["serverSlots"][CELL].get("model").map(|model| Coerce::text(Some(model))))
    }

    /// The builds the clean-up names for the model at `path` of the library.
    fn holders(&self, path: &str) -> Vec<String> {
        let listed = ModelGc::of(&self.app).list_unused();
        let row = listed["files"].as_array().unwrap().iter().find(|row| row["path"] == json!(path)).unwrap();
        row["referencedBy"].as_array().unwrap().iter().map(|who| Coerce::text(Some(who))).collect()
    }
}

#[test]
fn the_record_names_the_model_of_the_settings_saved_whatever_field_the_engine_keeps_it_in() {
    let build = KeptBuild::new("record-model-every-engine");
    let mut own_fields = Vec::new();
    for runner in build.app.runners.all() {
        let (engine, Some(field)) = (runner.row().id, runner.row().model_field) else { continue };
        let settings = |model: &str| json!({"RUNNER": engine, field: model});
        build.stands(FIRST, &settings(FIRST));
        assert_eq!(build.save(&settings(SECOND), None).as_deref(), Some(SECOND), "{engine}");
        if field != Field::MODEL_FILE.name() {
            own_fields.push(engine);
        }
    }
    assert!(own_fields.len() > 3, "engines with a field of their own were asked: {own_fields:?}");
}

/// What the operator met: the model changed in the settings, and the clean-up still named the build for the one before, to be deleted with it.
#[test]
fn the_clean_up_holds_the_model_of_the_settings_saved_and_not_the_one_before() {
    let build = KeptBuild::new("record-model-clean-up");
    for (engine, field, before, after) in
        [("vllm", "VLLM_MODEL", FIRST, SECOND), ("llama-server", "MODEL_FILE", "first/M/m.gguf", "second/M/m.gguf")]
    {
        for place in [FIRST, SECOND] {
            let folder = build.app.models_dir().join(place);
            std::fs::create_dir_all(&folder).unwrap();
            for file in ["config.json", "model.safetensors", "m.gguf"] {
                std::fs::write(folder.join(file), b"{}").unwrap();
            }
        }
        let settings = |model: &str| json!({"RUNNER": engine, field: model});
        build.stands(before, &settings(before));
        assert_eq!(build.holders(before), ["box:c00000001"], "negative: the model it is set to is held: {engine}");
        build.save(&settings(after), None);
        assert_eq!(build.holders(after), ["box:c00000001"], "{engine}");
        assert!(build.holders(before).is_empty(), "nothing names the model before: {engine}");
    }
}

/// Saving the next model does not change what the process is reading. The same report with a stopped cell releases only the old model.
#[test]
fn a_run_holds_its_model_until_it_stops_even_after_another_model_is_saved() {
    for (engine, field, before, after) in
        [("vllm", "VLLM_MODEL", FIRST, SECOND), ("llama-server", "MODEL_FILE", "first/M/m.gguf", "second/M/m.gguf")]
    {
        let build = KeptBuild::new("record-model-running");
        for place in [FIRST, SECOND] {
            let folder = build.app.models_dir().join(place);
            std::fs::create_dir_all(&folder).unwrap();
            for file in ["config.json", "model.safetensors", "m.gguf"] {
                std::fs::write(folder.join(file), b"{}").unwrap();
            }
        }
        let settings = |model: &str| json!({"RUNNER": engine, field: model});
        build.stands(before, &settings(before));
        let report = |path: &Path, phase: &str| {
            build.app.admin.saving(|doc| {
                let mut topology = Topology::of(doc);
                let host = &mut topology.hosts()["box"];
                host["modelCache"] = json!({"dir": "/cache", "work": {"dir": "/fast"}});
                host["llamaNodes"] = json!([{"id": CELL, "phase": phase, "running": phase == "running", "modelPath": path}]);
            });
        };
        let original = build.app.models_dir().join(before);
        report(&original, "running");
        assert_eq!(build.save(&settings(after), None).as_deref(), Some(after));
        let gc = ModelGc::of(&build.app);
        for root in [build.app.models_dir(), "/cache".into(), "/fast".into(), "/mount/models".into(), "".into()] {
            report(&root.join(before), "running");
            assert_eq!(build.holders(before), ["box:c00000001"], "{engine}: {root:?}");
            assert_eq!(build.holders(after), ["box:c00000001"], "{engine}");
            assert_eq!(gc.holders_in("first"), ["box:c00000001"]);
            assert_eq!(gc.delete(&json!({"files": [before]})).unwrap_err().status, 409);
            assert!(original.exists());
        }
        report(&original, "loading");
        assert_eq!(build.holders(before), ["box:c00000001"]);
        report(&original, "stopped");
        assert!(build.holders(before).is_empty());
        assert_eq!(build.holders(after), ["box:c00000001"]);
    }
}

/// The projector and draft model belong to the running process until it lets go of them, just like the main model.
#[test]
fn a_run_holds_its_model_projector_and_draft_after_other_settings_are_saved() {
    use crate::models::moves::planner::MovePlanner;
    let build = KeptBuild::new("record-model-companions");
    let files = ["one/model.gguf", "one/projector.gguf", "one/draft.gguf"];
    let next = "one/next.gguf";
    let root = build.app.models_dir();
    std::fs::create_dir_all(root.join("one")).unwrap();
    for file in files.into_iter().chain([next]) {
        std::fs::write(root.join(file), b"model").unwrap();
    }
    let settings = |model: &str| json!({"RUNNER": "llama-server", "MODEL_FILE": model});
    build.stands(files[0], &settings(files[0]));
    let report = |projector: &str, draft: &str| {
        build.app.admin.saving(|doc| {
            Topology::of(doc).hosts()["box"]["llamaNodes"] = json!([{
                "id": CELL, "running": true, "phase": "running", "modelPath": root.join(files[0]),
                "mmprojPath": projector, "specPath": draft
            }]);
        });
    };
    report(&root.join(files[1]).to_string_lossy(), &root.join(files[2]).to_string_lossy());
    assert_eq!(build.save(&settings(next), None).as_deref(), Some(next));
    let gc = ModelGc::of(&build.app);
    let planner = MovePlanner::of(&build.app);
    for file in files {
        assert_eq!(build.holders(file), ["box:c00000001"], "{file}");
        assert_eq!(gc.delete(&json!({"files": [file]})).unwrap_err().status, 409, "{file}");
        let renamed = planner.plan(&[json!(file)], "local", &Default::default(), Some("local"), Some("one/new.gguf"));
        assert_eq!(renamed.err().map(|why| why.code).as_deref(), Some("in-use"), "{file}");
    }
    assert_eq!(gc.list_unused()["unusedCount"], 0);
    report("", " ");
    assert_eq!(build.holders(files[0]), ["box:c00000001"]);
    assert!(build.holders(files[1]).is_empty() && build.holders(files[2]).is_empty());
    assert_eq!(gc.list_unused()["unusedCount"], 2);
}

/// The field emptied, or sent no more: the build has no model, and its record names none. So it does where a release of before emptied the
/// field and left the record.
#[test]
fn a_model_taken_out_of_the_settings_leaves_the_record_too() {
    let build = KeptBuild::new("record-model-emptied");
    for (engine, field) in [("vllm", "VLLM_MODEL"), ("strata", "MODEL_FILE"), ("whisper", "WHISPER_MODEL")] {
        for (was, sent) in [
            (json!({"RUNNER": engine, field: FIRST}), json!({"RUNNER": engine, field: ""})),
            (json!({"RUNNER": engine, field: FIRST}), json!({"RUNNER": engine})),
            (json!({"RUNNER": engine, field: ""}), json!({"RUNNER": engine, field: "", "NOTES": "x"})),
            (json!({"RUNNER": engine}), json!({"RUNNER": engine, field: ""})),
        ] {
            build.stands(FIRST, &was);
            assert_eq!(build.save(&sent, None), None, "{was} saved as {sent}");
        }
    }
}

/// A build of before may name its model in its record alone, and a typed command's record is all that names its model: nobody emptied a
/// field, and a save of another setting leaves the word where it is.
#[test]
fn a_model_named_by_the_record_alone_outlives_a_save_of_another_setting() {
    let build = KeptBuild::new("record-model-alone");
    for (was, sent) in [
        (json!({"RUNNER": "llama-server", "PARALLEL": "1"}), json!({"RUNNER": "llama-server", "PARALLEL": "2"})),
        (json!({"RUNNER": "vllm", "MAX_MODEL_LEN": "4096"}), json!({"RUNNER": "vllm", "MAX_MODEL_LEN": "8192"})),
        (json!({"RUNNER": "custom", "COMMAND": "run one"}), json!({"RUNNER": "custom", "COMMAND": "run two"})),
    ] {
        build.stands(FIRST, &was);
        assert_eq!(build.save(&sent, None).as_deref(), Some(FIRST), "{was} saved as {sent}");
    }
}

/// The engine the save leaves the build on says which field names its model: the one of the engine ID, whatever engine the settings were sent for.
#[test]
fn the_record_follows_the_engine_the_save_puts_the_build_on() {
    let build = KeptBuild::new("record-model-engine");
    let was = json!({"RUNNER": "llama-server", "MODEL_FILE": FIRST});
    let vllm = build.app.admin.saving(|doc| EngineIds::ensure_for_engine(doc, &build.app.runners, "vllm").unwrap().number);
    build.stands(FIRST, &was);
    let both = json!({"RUNNER": "llama-server", "MODEL_FILE": FIRST, "VLLM_MODEL": SECOND});
    assert_eq!(build.save(&both, Some(&vllm)).as_deref(), Some(SECOND), "the engine ID puts it on vLLM");
    build.stands(FIRST, &was);
    let typed = json!({"RUNNER": "custom", "COMMAND": "run one"});
    assert_eq!(build.save(&typed, None), None, "a typed command keeps no model of the engine before");
}
