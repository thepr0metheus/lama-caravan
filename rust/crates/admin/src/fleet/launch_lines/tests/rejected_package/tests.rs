//! #688. The test harness calls free functions. Each test reloads a saved build with a package of its own.
use super::*;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::runner::LINKED_FORK;
use std::sync::Arc;

struct Fork {
    app: Arc<App>,
    _folder: TestFolder,
}

impl Fork {
    const CELL: &'static str = "c00000688";
    const BAD: &'static str = "format = 1\n[engine\npath = '/private/SEC-688'";

    fn legacy() -> String {
        format!("meanings.context.fields = [\"CTX_SIZE\"]\n{LINKED_FORK}")
    }

    fn reload(name: &str, package: &str) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        caravan(&app);
        app.admin.saving(|doc| {
            let link = json!({"url":"https://example.org/sierra-fork.git","tag":"v1","commit":"0123456789abcdef0123456789abcdef01234567"});
            let entry = json!({"from":"link","by":"admin","at":900,"agreed":[],"link":link,"package":LINKED_FORK});
            doc.insert("addedEngines".into(), json!({"sierra-fork":entry}));
            EngineAdds::linked(doc, &app.runners).unwrap();
        });
        let id = engine_id_of(&app, "sierra-fork");
        context_command(&app, id.as_str().unwrap(), &["--ctx-size", "{v}"]);
        let saved = save_on(&app, Self::CELL, json!({"RUNNER":"sierra-fork","CTX_SIZE":"8192"}), &json!({"u-window":"8192"}));
        app.admin.saving(|doc| doc.get_mut("addedEngines").unwrap()["sierra-fork"]["package"] = json!(package));
        app.admin.save().unwrap();
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1001));
        assert_eq!(slot(&app, Self::CELL), saved);
        Self { app, _folder: folder }
    }

    fn row(&self) -> Value {
        LaunchLines::of(&self.app).report_on(Some(Self::CELL)).unwrap()["builds"][0].clone()
    }

    fn request(&self) -> Value {
        CellOps::of(&self.app).start_request("box", Self::CELL)
    }
}

#[test]
fn report_keeps_the_saved_basis_when_the_fork_no_longer_reads() {
    let fork = Fork::reload("688-report", &Fork::legacy());
    let before = slot(&fork.app, Fork::CELL);
    assert_eq!(before["values"], json!({"u-window":"8192"}));
    for _ in 0..2 {
        assert!(LaunchLines::move_saved(&fork.app).unwrap().is_none());
    }
    let row = fork.row();
    assert_eq!(slot(&fork.app, Fork::CELL), before);
    assert_eq!(row["verdict"], "noLine");
    assert_eq!(row["basis"], "values", "{row}");
    assert!(row["error"].as_str().unwrap().contains("meanings"));
    assert!(row.get("keptRefused").is_none());
}

#[test]
fn saved_start_refuses_before_preparing_a_request() {
    let fork = Fork::reload("688-start", &Fork::legacy());
    let kept = slot(&fork.app, Fork::CELL);
    let answer = fork.request();
    assert_eq!(answer["refused"], true, "{answer}");
    assert_eq!(answer["ok"], false);
    assert!(answer.get("request").is_none());
    let refusal = ScoutStart::of(&fork.app).check_kept_start("box", &kept).unwrap_err();
    assert_eq!(refusal.status, 409);
    assert_eq!(answer["error"], refusal.message);
    assert_eq!(answer["error"], fork.row()["error"]);
    assert_eq!(slot(&fork.app, Fork::CELL), kept);
}

#[test]
fn malformed_package_names_only_the_category_even_without_values() {
    let fork = Fork::reload("688-toml", Fork::BAD);
    put_before(&fork.app, Fork::CELL, json!({"RUNNER":"sierra-fork"}));
    let row = fork.row();
    assert_eq!(row["basis"], "fields");
    assert_eq!(row["verdict"], "noLine");
    assert_eq!(row["error"], "The engine package is not valid TOML.");
    let answer = fork.request();
    assert_eq!(answer["refused"], true);
    assert_eq!(answer["error"], row["error"]);
}

#[test]
fn a_readable_fork_and_an_unknown_engine_have_no_package_refusal() {
    let fork = Fork::reload("688-control", LINKED_FORK);
    let row = fork.row();
    assert_eq!(row["basis"], "values");
    assert_eq!(row["verdict"], "same");
    let fork = Fork::reload("688-unrelated", Fork::BAD);
    put_before(&fork.app, Fork::CELL, json!({"RUNNER":"no-such-engine"}));
    let unknown = fork.row();
    assert_eq!(unknown["basis"], "fields");
    assert_eq!(unknown["verdict"], "noLine");
    assert!(!unknown["error"].as_str().unwrap().contains("package"));
    assert!(ScoutStart::of(&fork.app).check_kept_start("box", &slot(&fork.app, Fork::CELL)).is_ok());
}

#[test]
fn an_unresolved_engine_id_cannot_confirm_a_package_from_stale_fields() {
    let fork = Fork::reload("688-unknown-id", Fork::BAD);
    fork.app.admin.saving(|doc| Topology::of(doc).find_slot(Fork::CELL).unwrap()["engineId"] = json!("E9999"));
    let row = fork.row();
    assert_eq!(row["verdict"], "noLine");
    assert!(!row["error"].as_str().unwrap().contains("package"), "{row}");
    assert!(fork.request()["error"].as_str().unwrap().contains("E9999"));
}
