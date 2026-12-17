//! #673: the line shown, the line sent and both rows of the board, for the very same Strata build.

use super::*;
use crate::tests::gguf_file;
use crate::topology::server::TopologyServer;

const CELL: &str = "c00000673";
const BUILD: &str = "Qwen4-35B-A3B-Strata/strata-engine/compact/Qwen4-35B-A3B-Compact.strata";
const SET: &str =
    "DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF/ISTA-DASLab/IQ1_M/DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-00001-of-00006.gguf";
const PACK: &str = "sierra/flash-next-GGUF/Q4_K_M/flash-next-Q4_K_M-00001-of-00002.gguf";

/// Two IDs of the same engine. Only the first has a command for the window.
struct Window<'a> {
    app: &'a App,
    config: Value,
    trained: Option<i64>,
}

impl<'a> Window<'a> {
    fn new(app: &'a App, model: &str, trained: Option<i64>) -> Self {
        caravan(app);
        let engine = if model == SET { "strata-ds" } else { "strata" };
        app.admin.saving(|doc| {
            let row = |n| json!({"number": format!("E{n}"), "engine": engine, "version": {"kind": "package"}, "place": n});
            doc.insert("engineIds".into(), json!({"next": 3, "ids": [row(1), row(2)]}));
            doc["paramEntries"]["u-window"]["commands"] = json!({"E1": {"words": ["--context", "{v}"]}});
        });
        if let Some(n) = trained {
            let file = app.models_dir().join(model);
            gguf_file(&file, &[("general.architecture", json!("llama")), ("llama.context_length", json!(n))], &[], 4096);
        }
        let mut config = json!({"RUNNER": engine, "MODEL_FILE": model, "STRATA_CONTEXT": "8192"});
        if model == SET {
            config["STRATA_ENGRAM_FILE"] = json!("e/engram.gguf");
            config["STRATA_META_FILE"] = json!("u/meta.gguf");
        }
        Self { app, config, trained }
    }

    fn build(&self, id: &str, values: Value) -> Value {
        json!({"id": CELL, "hostId": "box", "config": self.config, "engineId": id, "values": values})
    }

    fn check(&self, id: &str, values: Value, flag: Option<i64>, asked_window: Option<i64>) {
        let build = self.build(id, values);
        let line = BuildLine::of(self.app).command(&build, &BuildFields::of_value(&self.config)).unwrap();
        let words = crate::config::shell::ShellSplit::split(&line).unwrap();
        let flags: Vec<_> = words.windows(2).filter(|pair| pair[0] == "--context").map(|pair| pair[1].clone()).collect();
        assert_eq!(flags, flag.map(|n| n.to_string()).into_iter().collect::<Vec<_>>(), "{build}: {line}");
        let mut request = build.clone();
        request["runnerCommand"] = json!(true);
        request.as_object_mut().unwrap().remove("hostId");
        let (_, preview) = asked(self.app, "/api/llama-command-preview", &request);
        assert_eq!(preview["basis"], "values", "{preview}");
        assert!(Coerce::text(preview.get("command")).ends_with(&line), "{line}: {preview}");
        self.app.admin.saving(|doc| Topology::of(doc).put_slot(CELL, build.clone()));
        for (running, served) in [(false, None), (true, None), (true, Some(16384))] {
            self.app.admin.saving(|doc| {
                let node = json!({"id": CELL, "running": running, "port": 22001, "modelPath": self.config["MODEL_FILE"], "ctxMax": served});
                Topology::of(doc).hosts().insert("box".into(), json!({"id":"box", "ip":"127.0.0.1", "llamaNodes":[node]}));
            });
            let board = TopologyServer::of(self.app).state();
            let row = &board["llamaServers"][0];
            assert_eq!(row["cellId"], CELL, "{row}");
            assert_eq!(row["phase"], if running { "running" } else { "stopped" });
            assert_eq!(row["savedCommand"], line);
            assert_eq!(row.get("ctxTrained"), Some(&json!(self.trained)), "{build} {running} {}", row["modelPath"]);
            assert_eq!(row.get("ctxServed"), Some(&json!(served)));
            assert_eq!(row.get("ctxMax"), Some(&json!(served.or(asked_window))), "{build}: {line}");
        }
    }

    fn cases(&self, flag: Option<i64>, window: Option<i64>) {
        self.check("E1", json!({"u-window": 32768}), Some(32768), Some(32768));
        self.check("E1", json!({}), flag, window);
        for raw in [Value::Null, json!(""), json!(0), json!("0")] {
            self.check("E1", json!({"u-window": raw}), flag, window);
        }
    }

    fn without_holder(&self, window: Option<i64>) {
        self.app.admin.saving(|doc| {
            ParamEntries::section(doc, "paramEntries").unwrap().remove("u-window");
        });
        self.check("E1", json!({}), None, window);
    }
}

#[test]
fn deepseek_leaves_the_window_to_the_installed_engine() {
    let folder = TestFolder::new("window-ds");
    let app = TestApp::over(&folder.path, &[]);
    let test = Window::new(&app, SET, Some(1_048_576));
    test.cases(None, None);
    test.check("E2", json!({}), None, None);
    test.check("E2", json!({"u-window": 32768}), None, None);
}

#[test]
fn deepseek_without_a_holder_asks_no_window() {
    let folder = TestFolder::new("window-ds-no-holder");
    let app = TestApp::over(&folder.path, &[]);
    Window::new(&app, SET, Some(1_048_576)).without_holder(None);
}

#[test]
fn flash_next_keeps_its_trained_window() {
    let folder = TestFolder::new("window-pack");
    let app = TestApp::over(&folder.path, &[]);
    let test = Window::new(&app, PACK, Some(262_144));
    test.cases(None, test.trained);
    test.check("E2", json!({}), None, test.trained);
    test.check("E2", json!({"u-window": 32768}), None, test.trained);
}

#[test]
fn flash_next_without_a_holder_keeps_its_trained_window() {
    let folder = TestFolder::new("window-pack-no-holder");
    let app = TestApp::over(&folder.path, &[]);
    let test = Window::new(&app, PACK, Some(262_144));
    test.without_holder(test.trained);
}

#[test]
fn qwen4_asks_its_table_only_through_a_command() {
    let folder = TestFolder::new("window-build");
    let app = TestApp::over(&folder.path, &[]);
    let test = Window::new(&app, BUILD, None);
    let table: Value =
        serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../engines/strata/qwen4_files.json")))
            .unwrap();
    let own = table["window"]["default"].as_i64().unwrap();
    test.cases(Some(own), Some(own));
    test.check("E2", json!({}), None, None);
    test.check("E2", json!({"u-window": 32768}), None, None);
}

#[test]
fn qwen4_without_a_holder_asks_no_window() {
    let folder = TestFolder::new("window-no-holder");
    let app = TestApp::over(&folder.path, &[]);
    Window::new(&app, BUILD, None).without_holder(None);
}

#[test]
fn qwen4_refuses_a_window_wider_than_its_table() {
    let folder = TestFolder::new("window-refused");
    let app = TestApp::over(&folder.path, &[]);
    let test = Window::new(&app, BUILD, None);
    let mut build = test.build("E1", json!({"u-window": 1048576}));
    let refused = BuildLine::of(&app).command(&build, &BuildFields::of_value(&test.config)).unwrap_err();
    assert!(refused.message.contains("takes a window of at most"), "{refused:?}");
    app.admin.saving(|doc| Topology::of(doc).put_slot(CELL, build.clone()));
    let board = TopologyServer::of(&app).state();
    let row = &board["llamaServers"][0];
    assert_eq!(row["cellId"], CELL);
    assert_eq!(row.get("ctxMax"), Some(&Value::Null));
    build.as_object_mut().unwrap().remove("hostId");
    build["runnerCommand"] = json!(true);
    let (_, preview) = asked(&app, "/api/llama-command-preview", &build);
    assert_eq!(preview["ok"], false, "{preview}");
}
