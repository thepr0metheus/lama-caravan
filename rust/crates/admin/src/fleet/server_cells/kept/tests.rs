//! The interval between opening Settings and applying a replacement for a waiting record.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed test inputs")]
use super::*;
use crate::fleet::{cell_ops::CellOps, start_refusal::StartRefusal};
use crate::tests::{HandClock, OwnerAliases, PinsHeld, TestApp, TestFolder};

const CELL: &str = "c00000011";

struct Recovery {
    app: std::sync::Arc<App>,
    _folder: TestFolder,
}

impl Recovery {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        app.admin.saving(|doc| {
            OwnerAliases::put(doc, &app.runners);
            assert_eq!(EngineIds::ensure_for_engine(doc, &app.runners, "llama-server").unwrap().number, "E1");
        });
        PinsHeld::on(&app, "box");
        let test = Self { app, _folder: folder };
        test.report("E9999", "4096");
        test
    }

    fn report(&self, engine: &str, context: &str) {
        let request =
            json!({"config":{"RUNNER":"llama-server","MODEL_FILE":"Q4.gguf"},"engineId":engine,"values":{"context":context}});
        KeptCells::of(&self.app).adopt("box", Some(&json!({CELL:request}))).unwrap();
    }

    fn slot(&self) -> Value {
        self.app.admin.read(|doc| doc["topology"]["serverSlots"][CELL].clone())
    }

    fn refusal(&self) -> Value {
        StartRefusal::kept(Some(&self.slot()))
    }

    fn opened(&self) -> Value {
        json!({"cellId":{"id":CELL,"hostId":"box","version":self.refusal()["version"]},
               "engineId":"E1","config":{"RUNNER":"llama-server","MODEL_FILE":"Q8.gguf"},"values":{"context":"2048"}})
    }

    fn disk(&self) -> Vec<u8> {
        self.app.admin.save().unwrap();
        std::fs::read(&self.app.paths.admin_state_file).unwrap()
    }

    fn refused(&self, body: &Value, status: u16) -> Value {
        let before = self.disk();
        let doc = self.app.admin.read(Clone::clone);
        let error = CellOps::of(&self.app).save_config(body, "").unwrap_err();
        assert_eq!(error.status, status, "{error:?}");
        if status == 409 {
            assert_eq!(error.answer()["key"], "buildRecoveryChanged");
        }
        assert!(!error.answer().to_string().contains("E9999"));
        assert!(self.app.admin.read(|now| *now == doc));
        assert!(!self.app.admin.save().unwrap());
        assert!(before == self.disk());
        error.answer()
    }
}

#[test]
fn cell_id_read_rejects_a_recovery_address() {
    assert_eq!(CellId::read(&json!({"id":CELL,"hostId":"box","version":"v"})), None);
}

#[test]
fn asked_id_rejects_a_recovery_address() {
    assert_eq!(ServerCells::asked_id(&json!({"cellId":{"id":CELL,"hostId":"box","version":"v"}})).unwrap_err().status, 400);
}

#[test]
fn recovery_never_accepts_a_separate_condition_or_an_outer_machine() {
    let test = Recovery::new("recovery-mixed");
    let body = test.opened();
    for value in [json!(null), json!(""), json!("box"), json!({"hostId":"box","version":body["cellId"]["version"]})] {
        let mut mixed = body.clone();
        mixed["recovery"] = value.clone();
        test.refused(&mixed, 400);
        mixed["cellId"] = json!(CELL);
        test.refused(&mixed, 400);
        mixed["hostId"] = json!("box");
        mixed["cellId"] = Value::Null;
        test.refused(&mixed, 400);
        mixed.as_object_mut().unwrap().shift_remove("cellId");
        test.refused(&mixed, 400);
        let mut outer = body.clone();
        outer["hostId"] = value;
        test.refused(&outer, 400);
    }
}

#[test]
fn recovery_requires_a_closed_address_with_a_name_and_two_nonempty_strings() {
    let test = Recovery::new("recovery-address");
    let body = test.opened();
    for key in ["id", "hostId", "version"] {
        let mut invalid = body.clone();
        invalid["cellId"].as_object_mut().unwrap().shift_remove(key);
        test.refused(&invalid, 400);
        for value in [json!(null), json!(""), json!("  "), json!(22001), json!(true), json!([]), json!({})] {
            invalid["cellId"][key] = value;
            test.refused(&invalid, 400);
        }
    }
    for id in ["22001", "C1", " c1", "c00000000000000000"] {
        let mut invalid = body.clone();
        invalid["cellId"]["id"] = json!(id);
        test.refused(&invalid, 400);
    }
    let mut extra = body;
    extra["cellId"]["extra"] = Value::Null;
    test.refused(&extra, 400);
}

#[test]
fn a_late_recovery_never_overwrites_a_report_another_tab_or_a_new_refusal() {
    for event in ["report", "tab", "refusal", "return", "deleted", "rollback", "wrong-id", "host"] {
        let test = Recovery::new(&format!("recovery-{event}"));
        let late = test.opened();
        let ops = CellOps::of(&test.app);
        let target = ops.save_target(&late).unwrap();
        match event {
            "report" => test.report("E1", "8192"),
            "tab" => {
                let mut other = late.clone();
                other["values"]["context"] = json!("6144");
                other["config"]["MODEL_FILE"] = json!("Q4.gguf");
                ops.save_config(&other, "").unwrap();
            }
            "refusal" => test.report("E9998", "4096"),
            "return" => {
                test.report("E9999", "8192");
                test.report("E9999", "4096");
            }
            "deleted" => {
                test.app.admin.saving(|doc| Topology::of(doc).drop_slot(CELL));
            }
            "rollback" => test.app.admin.saving(|doc| Topology::of(doc).find_slot(CELL).unwrap()["config"] = json!({})),
            "wrong-id" => test.app.admin.saving(|doc| Topology::of(doc).find_slot(CELL).unwrap()["id"] = json!("c00000012")),
            _ => test.app.admin.saving(|doc| Topology::of(doc).find_slot(CELL).unwrap()["hostId"] = json!("other")),
        }
        if matches!(event, "report" | "tab") {
            assert_eq!(test.slot()["values"]["context"], if event == "report" { "8192" } else { "6144" });
            assert_eq!(test.slot()["config"]["MODEL_FILE"], "Q4.gguf");
        }
        let status = if event == "deleted" { 404 } else { 409 };
        let before = test.disk();
        let doc = test.app.admin.read(Clone::clone);
        assert_eq!(ops.save_to(&late, "", &target).unwrap_err().status, status, "{event}");
        assert!(test.app.admin.read(|now| *now == doc));
        assert!(!test.app.admin.save().unwrap());
        assert!(before == test.disk());
        test.refused(&late, status);
    }
}

#[test]
fn recovery_needs_the_original_machine_version_cell_and_explicit_values() {
    let test = Recovery::new("recovery-explicit");
    let ops = CellOps::of(&test.app);
    let error = ops.action(&json!({"cellId":CELL,"action":"start"})).unwrap_err();
    assert_eq!(error.status, 409);
    assert_eq!(error.answer()["key"], "buildAdoptRefused");
    let body = test.opened();
    for (field, wrong) in [("version", "wrong"), ("hostId", "other")] {
        let mut late = body.clone();
        late["cellId"][field] = json!(wrong);
        late["engineId"] = json!("E9998");
        test.refused(&late, 409);
        late["values"] = Value::Null;
        test.refused(&late, 409);
    }
    let mut invalid = body.clone();
    invalid["values"] = json!({"deleted-alias":"x"});
    test.refused(&invalid, 404);
    invalid["values"] = json!({"context":"bad"});
    test.refused(&invalid, 400);
    invalid.as_object_mut().unwrap().shift_remove("values");
    assert_eq!(test.refused(&invalid, 400)["key"], "buildValuesRequired");
    invalid["values"] = Value::Null;
    assert_eq!(test.refused(&invalid, 400)["key"], "buildValuesRequired");
    invalid["cellId"] = json!(CELL);
    assert_eq!(test.refused(&invalid, 400)["key"], "buildValuesRequired");
    assert_eq!(ops.save_config(&body, "").unwrap()["cellId"], CELL);
    test.report("E9999", "4096");
    let disk: Value = serde_json::from_slice(&test.disk()).unwrap();
    let slots = &disk["topology"]["serverSlots"];
    assert_eq!(slots.as_object().unwrap().len(), 1);
    assert_eq!(slots[CELL]["values"], body["values"]);
    assert_eq!(slots[CELL]["engineId"], "E1");
    assert_eq!(slots[CELL]["config"]["MODEL_FILE"], "Q8.gguf");
    assert!(slots[CELL].get(KeptCells::REFUSED).is_none());
    test.refused(&body, 409);
}

#[test]
fn recovery_versions_distinguish_changes_in_either_private_part_within_a_second() {
    let test = Recovery::new("recovery-versions");
    let first = test.refusal();
    assert!(first["version"].as_str().is_some_and(|v| !v.is_empty()));
    assert!(!first.to_string().contains("E9999"));
    test.report("E9999", "4096");
    assert_eq!(test.refusal(), first);
    test.report("E9999", "8192");
    let next = test.refusal();
    assert_eq!(first["at"], next["at"]);
    assert_ne!(first["version"], next["version"]);
    let opened = test.opened();
    let request = test.slot()[KeptCells::REFUSED]["request"].clone();
    KeptCells::of(&test.app).wait("box", CELL, &request, &AppError::new("PRIVATE_REASON"));
    let last = test.refusal();
    assert_ne!(last["version"], next["version"]);
    assert!(!last.to_string().contains("PRIVATE_REASON"));
    assert!(!test.refused(&opened, 409).to_string().contains("PRIVATE_REASON"));
}

#[test]
fn recovery_of_an_old_wait_is_versioned_once_before_the_first_read() {
    let test = Recovery::new("recovery-old");
    let kept = KeptCells::of(&test.app);
    let old = test.slot();
    let opened = test.opened();
    test.app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        let slot = topology.find_slot(CELL).unwrap();
        slot[KeptCells::REFUSED].as_object_mut().unwrap().shift_remove("version");
        let mut rollback = slot.clone();
        rollback["config"] = json!({});
        rollback["id"] = json!("c00000012");
        topology.put_slot("c00000012", rollback);
    });
    assert!(test.refusal().get("version").is_none());
    test.refused(&opened, 409);
    kept.version_waits();
    let first = test.refusal();
    assert!(first["version"].is_string());
    assert_ne!(first["version"], old[KeptCells::REFUSED]["version"]);
    let disk = test.disk();
    let saved: Value = serde_json::from_slice(&disk).unwrap();
    assert!(saved["topology"]["serverSlots"]["c00000012"][KeptCells::REFUSED].get("version").is_none());
    assert_eq!(test.refusal(), first);
    kept.version_waits();
    test.report("E9999", "4096");
    assert_eq!(test.refusal(), first);
    assert!(!test.app.admin.save().unwrap());
    let app = TestApp::over(&test._folder.path, &[]);
    KeptCells::of(&app).version_waits();
    let read = || app.admin.read(|doc| StartRefusal::kept(doc["topology"]["serverSlots"].get(CELL)));
    assert_eq!(read(), first);
    KeptCells::of(&app)
        .adopt("box", Some(&json!({CELL:{"config":{"MODEL_FILE":"Q4.gguf"},"engineId":"E9998","values":{}}})))
        .unwrap();
    let changed = read();
    assert_ne!(changed["version"], first["version"]);
    KeptCells::of(&app).version_waits();
    assert_eq!(read(), changed);
}
