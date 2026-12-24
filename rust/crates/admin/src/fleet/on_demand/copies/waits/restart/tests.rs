//! A restart owns its card until it finishes. The pass can retry a join, while the person gets a named refusal.
use super::*;

impl Case {
    fn restart(&self, cell: &str) {
        let group = (cell == PINNED).then(|| json!({"id":self.id}));
        self.app.admin.saving(|doc| {
            doc.insert(
                "engineMoves".into(),
                json!({"sample":{"restarts":[{
                    "cellId":cell,"hostId":"hotel","output":"old","name":"Reading","place":{"group":group},
                    "to":{"number":"E1","rowId":"r-0000000000000001","version":"v1"},"tries":0,
                    "after":null,"phase":"draining","silent":false
                }]}}),
            );
        });
    }

    fn join_after_restart(&self) {
        self.app.admin.saving(|doc| {
            doc.remove("engineMoves");
        });
        self.pass();
        assert!(self.cells().iter().any(|cell| cell == LLAMA));
        assert_eq!(self.kept(), Value::Null);
    }

    fn add_again(&self) -> Result<Value, AppError> {
        desk(&self.app).add(&json!({"groupId":self.id,"cellId":LLAMA}))
    }

    fn busy(result: Result<Value, AppError>) {
        let why = result.unwrap_err();
        assert_eq!((why.status, said(&why)), (409, ("engineRestartBusy".to_string(), json!({"name":"Reading"}))));
    }

    fn document(&self) -> Value {
        self.app.admin.read(|doc| Value::Object(doc.clone()))
    }

    /// The hold has reached the scout but the group cannot be written until we release membership.
    fn during_hold<T: Send>(&self, cell: &str, action: impl FnOnce() -> T + Send) -> (T, Value) {
        self.scout.slow(Some("hold"));
        let count = self.scout.words().len() + 1;
        std::thread::scope(|scope| {
            let work = scope.spawn(action);
            let came = self.scout.came(&format!("hold {LLAMA}"), count, LONG);
            let membership = self.app.on_demand.membership();
            self.scout.slow(None);
            assert!(came);
            let (heard, answered) = &*self.scout.heard;
            let (heard, _) = answered.wait_timeout_while(heard.lock().unwrap(), LONG, |heard| heard.done.len() < count).unwrap();
            assert_eq!(heard.done.len(), count);
            drop(heard);
            self.restart(cell);
            let doc = self.document();
            drop(membership);
            (work.join().unwrap(), doc)
        })
    }
}

#[test]
fn a_waiting_build_is_not_asked_while_its_group_or_the_build_restarts() {
    for cell in [PINNED, LLAMA] {
        let case = Case::new(&format!("wait-restart-{cell}"));
        case.scout.shelf(Shelf::Takes);
        desk(&case.app).add(&json!({"groupId":case.id,"cellId":PINNED})).unwrap();
        case.restart(cell);
        let (doc, words) = (case.document(), case.scout.words());
        case.pass();
        assert_eq!(case.scout.words(), words);
        assert_eq!(case.document(), doc);
        assert_eq!(case.joining()[0]["state"], "checking");
        case.join_after_restart();
    }
}

#[test]
fn the_pass_keeps_the_wait_and_the_files_if_a_restart_won_during_the_ask() {
    for cell in [PINNED, LLAMA] {
        for refused in [false, true] {
            let case = Case::new(&format!("race-restart-{cell}-{refused}"));
            case.scout.shelf(if refused { Shelf::Answers("409 Conflict", json!({"error":"no room"})) } else { Shelf::Takes });
            let ((), doc) = case.during_hold(cell, || case.pass());
            assert_eq!(case.scout.words(), [format!("hold {LLAMA}"), format!("hold {LLAMA}")]);
            assert_eq!(case.document(), doc);
            assert_eq!(case.joining()[0]["state"], "checking");
            case.scout.shelf(Shelf::Takes);
            case.join_after_restart();
        }
    }
}

#[test]
fn a_press_losing_the_race_returns_the_new_hold_and_preserves_any_previous_wait() {
    for waiting in [false, true] {
        let case = if waiting { Case::new("press-waiting") } else { Case::empty("press-now") };
        case.scout.shelf(Shelf::Takes);
        let (result, doc) = case.during_hold(PINNED, || case.add_again());
        Case::busy(result);
        assert_eq!(case.document(), doc);
        let last = if waiting { "hold" } else { "let-go" };
        assert_eq!(case.scout.words().last(), Some(&format!("{last} {LLAMA}")));
        if waiting {
            case.join_after_restart();
        }
    }
}

#[test]
fn a_press_during_a_restart_never_contacts_the_machine() {
    for cell in [LLAMA, PINNED] {
        let case = Case::new(&format!("press-restart-{cell}"));
        case.restart(cell);
        let (doc, words) = (case.document(), case.scout.words());
        Case::busy(case.add_again());
        assert_eq!(case.scout.words(), words);
        assert_eq!(case.document(), doc);
    }
}

#[test]
fn a_new_group_checks_the_build_before_and_after_asking() {
    for late in [false, true] {
        let case = Case::empty(&format!("create-restart-{late}"));
        desk(&case.app).delete(&json!({"groupId":case.id})).unwrap();
        let create = || desk(&case.app).create(&json!({"hostId":"hotel","cards":[1],"cellIds":[LLAMA]}));
        if late {
            let (result, doc) = case.during_hold(LLAMA, create);
            Case::busy(result);
            assert_eq!(case.document(), doc);
            assert_eq!(case.scout.words(), [format!("hold {LLAMA}"), format!("let-go {LLAMA}")]);
        } else {
            case.restart(LLAMA);
            Case::busy(create());
            assert!(case.scout.words().is_empty());
        }
    }
}

#[test]
fn removing_an_assembly_during_a_restart_never_stops_it() {
    let case = Case::empty("remove-restart");
    case.add_again().unwrap();
    case.restart(PINNED);
    let (doc, words) = (case.document(), case.scout.words());
    Case::busy(case.remove(&json!({})));
    assert_eq!(case.scout.words(), words);
    assert_eq!(case.document(), doc);
}

#[test]
fn deleting_a_restarting_group_releases_no_files() {
    for cell in [LLAMA, PINNED] {
        let case = Case::new(&format!("delete-restart-{cell}"));
        case.restart(cell);
        let (doc, words) = (case.document(), case.scout.words());
        Case::busy(desk(&case.app).delete(&json!({"groupId":case.id})));
        assert_eq!(case.scout.words(), words);
        assert_eq!(case.document(), doc);
    }
}

#[test]
fn a_restart_defers_a_pending_refusal_until_the_next_pass() {
    let case = Case::new("restart-defer-error");
    case.settings(|config| config["N_GPU_LAYERS"] = json!("0"));
    case.restart(PINNED);
    let (doc, words) = (case.document(), case.scout.words());
    case.pass();
    assert_eq!(case.scout.words(), words);
    assert_eq!(case.document(), doc);
    case.app.admin.saving(|doc| {
        doc.remove("engineMoves");
    });
    case.pass();
    assert_eq!(case.joining()[0]["state"], "refused");
}

#[test]
fn a_moved_build_and_a_waiting_neighbour_keep_separate_rows_until_the_restart_finishes() {
    let case = Case::new("moved-restart");
    case.scout.shelf(Shelf::Takes);
    desk(&case.app).add(&json!({"groupId":case.id,"cellId":PINNED})).unwrap();
    case.restart(PINNED);
    let wait = case.kept()[LLAMA].clone();
    case.app.admin.saving(|doc| {
        OnDemandGroups::follow_move(doc, "hotel", "india");
    });
    let doc = case.document();
    assert_eq!(case.kept()[LLAMA], wait);
    assert!(!case.kept()[PINNED].is_null());
    case.pass();
    assert_eq!(case.document(), doc);
    case.app.admin.saving(|doc| {
        OnDemandGroups::let_go(doc, PINNED);
    });
    assert_eq!(case.kept(), json!({LLAMA:wait}));
    assert_eq!(case.document()["engineMoves"], doc["engineMoves"]);
}

#[test]
fn a_restart_keeps_a_waiting_builds_files_even_if_the_answer_is_for_its_previous_settings() {
    let case = Case::new("restart-other-files");
    case.scout.shelf(Shelf::Takes);
    case.scout.slow(Some("hold"));
    std::thread::scope(|scope| {
        let work = scope.spawn(|| case.pass());
        let came = case.scout.came(&format!("hold {LLAMA}"), 2, LONG);
        case.settings(|config| config["MODEL_FILE"] = json!("proton/Mini-GGUF/Q8/mini-Q8.gguf"));
        case.restart(LLAMA);
        case.scout.slow(None);
        work.join().unwrap();
        assert!(came);
    });
    assert_eq!(case.scout.words(), [format!("hold {LLAMA}"), format!("hold {LLAMA}")]);
    case.join_after_restart();
    assert!(case.scout.asked().to_string().contains("mini-Q8.gguf"));
}
