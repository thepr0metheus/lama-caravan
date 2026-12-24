//! An assembly whose group's machine compares old copies with the library before it can say whether it keeps the assembly's files (issue #763). It
//! waits in the document, a pass asks the machine until it answers, and the rules of a join are held to anew at every step.

use super::*;

#[path = "restart/tests.rs"]
mod restart;

/// A copy as its machine says how far it compared it.
fn how_far(done: i64) -> Value {
    json!({"file": "sierra/old/Old-Q8.gguf", "shelf": "model cache", "doneBytes": done, "bytes": 400})
}

/// A group of `hotel` on GPU 1, and its machine comparing: LLAMA was asked into the group, and waits.
struct Case {
    folder: TestFolder,
    app: Arc<App>,
    scout: SlowScout,
    id: String,
}

impl Case {
    fn new(name: &str) -> Self {
        Self::with(name, &json!({}))
    }

    /// The group and its machine, with nobody asked into it yet.
    fn empty(name: &str) -> Self {
        let (folder, app) = controller(&format!("waits-{name}"));
        let scout = SlowScout::of(&app, "hotel");
        let id = id_of(&made(&app, json!([1]), &[]));
        Self { folder, app, scout, id }
    }

    /// The same as `new`, `more` in the add's request.
    fn with(name: &str, more: &Value) -> Self {
        let case = Self::empty(name);
        case.scout.shelf(Shelf::Checks(how_far(100)));
        let mut body = json!({"groupId": case.id, "cellId": LLAMA});
        Coerce::extend(&mut body, more);
        desk(&case.app).add(&body).unwrap();
        case
    }

    /// One look of the pass at everything that waits.
    fn pass(&self) {
        desk(&self.app).settle_joins();
    }

    /// The group, on whichever machine it is now.
    fn group(&self) -> Value {
        desk(&self.app).list("").unwrap()["groups"][0].clone()
    }

    /// The assemblies of the group, by id.
    fn cells(&self) -> Vec<String> {
        cell_ids(&json!({"group": self.group()}))
    }

    /// The group's rows of those that wait; null where none does.
    fn joining(&self) -> Value {
        self.group()["joining"].clone()
    }

    fn kept(&self) -> Value {
        self.app.admin.read(|doc| doc["topology"].get(OnDemandGroups::JOINS).cloned().unwrap_or(Value::Null))
    }

    fn remove(&self, more: &Value) -> Result<Value, AppError> {
        let mut body = json!({"groupId": self.id, "cellId": LLAMA});
        Coerce::extend(&mut body, more);
        desk(&self.app).remove(&body)
    }

    /// LLAMA written into the group `id` by one that knows of no wait: a controller of before, or a settings file.
    fn written_into(&self, id: &str) {
        self.app.admin.saving(|doc| {
            let mut group = Kept::of(&*doc).group(id).unwrap();
            group.cells.push(LLAMA.to_string());
            OnDemandGroups::put(doc, &group);
        });
    }

    fn settings(&self, change: impl FnOnce(&mut Value)) {
        self.app.admin.saving(|doc| change(&mut Topology::of(doc).find_slot(LLAMA).unwrap()["config"]));
    }
}

fn row(state: &str, checking: Value, refused: Value) -> Value {
    json!([{"cellId": LLAMA, "name": "mini-Q4", "state": state, "switchOn": false, "checking": checking, "why": null, "refused": refused}])
}

#[test]
fn an_assembly_waits_while_its_machine_compares_and_joins_by_itself() {
    let (_folder, app) = controller("waits-whole");
    let scout = SlowScout::of(&app, "hotel");
    let id = id_of(&made(&app, json!([1]), &[]));
    scout.shelf(Shelf::Checks(how_far(100)));
    let answer = desk(&app).add(&json!({"groupId": id, "cellId": LLAMA})).unwrap();
    assert_eq!(answer["group"]["cells"], json!([]), "it is no assembly of the group yet");
    assert_eq!(answer["group"]["joining"], row("checking", how_far(100), Value::Null));
    let shelf = json!({"ok": true, "cellId": LLAMA, "checking": how_far(100)});
    assert_eq!(answer["copies"], json!({"machine": "hotel", "copies": [{"cellId": LLAMA, "asked": true, "shelf": shelf}]}));
    assert_eq!(scout.asked()["answerWithin"], json!(3.0), "the machine is told how long who pressed waits");
    assert_eq!(scout.asked()["workFolder"], json!(true), "and that these are files of a group, on the disk of the groups");
    assert_eq!(desk(&app).held_on(LLAMA), None, "and starts as an assembly of no group");

    let case = Case { folder: _folder, app, scout, id };
    assert_eq!(case.kept(), json!({LLAMA: {"groupId": case.id, "switchOn": false}}), "the document keeps the wait");
    case.scout.shelf(Shelf::Checks(how_far(300)));
    case.pass();
    assert_eq!((case.cells(), case.joining()), (Vec::new(), row("checking", how_far(300), Value::Null)), "how far it came");
    assert_eq!(case.scout.asked()["answerWithin"], json!(0.0), "the pass waits for no machine");
    case.scout.shelf(Shelf::Checks(json!({})));
    case.pass();
    assert_eq!(case.joining(), row("looking", Value::Null, Value::Null), "between two comparisons it looks for room");
    case.scout.shelf(Shelf::Checks(json!({"coming": true})));
    case.pass();
    assert_eq!(case.joining(), row("coming", Value::Null, Value::Null), "the files of its settings of before come first");
    case.scout.shelf(Shelf::Takes);
    case.pass();
    assert_eq!((case.cells(), case.joining(), case.kept()), (vec![LLAMA.to_string()], Value::Null, Value::Null));
    assert_eq!(case.scout.words(), vec![format!("hold {LLAMA}"); 5], "and no word was taken back");
    case.pass();
    assert_eq!(case.scout.words().len(), 5, "negative: an assembly that joined is not asked about again");
    assert_eq!(case.app.on_demand.looks.of(LLAMA), None, "and what its machine said of it is forgotten");
}

/// The wait outlives the page and the controller.
#[test]
fn a_restart_of_the_controller_ends_no_wait() {
    let case = Case::new("restart");
    case.app.admin.save().unwrap();
    let Case { folder, app, scout, id } = case;
    drop(app);
    let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_010));
    let case = Case { folder, app, scout, id };
    assert_eq!(case.joining(), row("looking", Value::Null, Value::Null), "what the machine said last went with the process");
    case.scout.shelf(Shelf::Takes);
    case.pass();
    assert_eq!(case.cells(), [LLAMA]);
}

/// «Take it in and switch the group on» holds at the end of the wait too; the operator's own press of the switch is the later word.
#[test]
fn the_group_is_switched_on_with_the_assembly_unless_its_switch_was_pressed_since() {
    for (name, pressed, on) in [("as-asked", None, true), ("pressed-since", Some(false), false)] {
        let case = Case::with(&format!("switch-{name}"), &json!({"switchOn": true}));
        assert_eq!(case.group()["on"], json!(false), "{name}: not before it joined");
        assert_eq!(case.joining()[0]["switchOn"], json!(true), "{name}: and its row says so");
        if let Some(on) = pressed {
            desk(&case.app).switch(&json!({"groupId": case.id, "on": on})).unwrap();
        }
        assert_eq!(case.joining()[0]["switchOn"], json!(on), "{name}: what the page promises is what will be");
        case.scout.shelf(Shelf::Takes);
        case.pass();
        assert_eq!((case.cells(), case.group()["on"].clone()), (vec![LLAMA.to_string()], json!(on)), "{name}");
        let anew = case.app.on_demand.swap_of(&case.id).failures_reset_at;
        assert_eq!(
            anew,
            on.then_some(1_000),
            "{name}: switched on, its assemblies have a fresh start, as after a press of the switch"
        );
    }
}

/// The refusal at the end stands in the group, in the words of its key, until somebody closes it.
#[test]
fn a_refusal_stands_in_the_group_until_it_is_read() {
    let case = Case::new("refused");
    let params = json!({"need": "9.0", "free": "3.0", "reserve": "20.0", "missing": "26.0"});
    let no_room = json!({"error": "no room for it", "key": "modelDiskNoRoom", "params": params});
    case.scout.shelf(Shelf::Answers("409 Conflict", no_room));
    case.pass();
    let refused = json!({"error": "hotel: no room for it", "key": "modelDiskNoRoom", "params": params});
    assert_eq!((case.cells(), case.joining()), (Vec::new(), row("refused", Value::Null, refused.clone())));
    let words = case.scout.words();
    case.scout.shelf(Shelf::Takes);
    case.pass();
    assert_eq!((case.cells(), case.scout.words()), (Vec::new(), words.clone()), "a refused one is not asked about again");
    case.app.admin.save().unwrap();
    let Case { folder, app, scout, id } = case;
    drop(app);
    let case = Case { app: TestApp::with_clock(&folder.path, &[], HandClock::at(1_010)), folder, scout, id };
    assert_eq!(case.joining(), row("refused", Value::Null, refused), "and a restart loses no word of it");
    let closed = case.remove(&json!({"waiting": true})).unwrap();
    assert_eq!((closed["group"]["joining"].clone(), closed["stopped"]["sent"].clone()), (Value::Null, json!(false)));
    assert_eq!((case.kept(), case.scout.words()), (Value::Null, words), "read: the row goes, and the machine is told nothing");
}

/// Asked again into the same group, the machine is asked again: its last word is the row's.
#[test]
fn an_add_again_asks_again_and_the_row_says_the_last_word() {
    let case = Case::new("again");
    let refuses = |words: &str| Shelf::Answers("409 Conflict", json!({"error": words}));
    let add = || desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA}));
    case.scout.shelf(refuses("no room"));
    case.pass();
    case.scout.shelf(refuses("no room at all"));
    assert_eq!(refused(add()), (409, "hotel: no room at all".to_string()));
    let row = |words: &str| row("refused", Value::Null, json!({"error": words}));
    assert_eq!(case.joining(), row("hotel: no room at all"));
    case.scout.shelf(Shelf::Checks(how_far(1)));
    assert_eq!(add().unwrap()["group"]["joining"][0]["state"], json!("checking"), "it waits again");
    case.scout.shelf(refuses("still no room"));
    assert_eq!(refused(add()).0, 409);
    assert_eq!(case.joining(), row("hotel: still no room"), "whoever pressed first and waits reads it too");
    case.scout.shelf(Shelf::Takes);
    assert_eq!(cell_ids(&add().unwrap()), [LLAMA]);
    assert_eq!(case.kept(), Value::Null);
}

/// A machine that says nothing is asked again; one that does not report is not asked at all.
#[test]
fn a_silent_machine_ends_no_wait() {
    let case = Case::new("silent");
    case.scout.shelf(Shelf::Answers("500 Internal Server Error", json!({"error": "its disk is slow"})));
    case.pass();
    let mut silent = row("silent", Value::Null, Value::Null);
    silent[0]["why"] = json!("hotel: its disk is slow");
    assert_eq!(case.joining(), silent);
    let words = case.scout.words().len();
    case.scout.shelf(Shelf::Takes);
    case.app.admin.saving(|doc| Topology::of(doc).hosts().get_mut("hotel").unwrap()["lastSeen"] = json!(1_000.0 - 181.0));
    case.pass();
    assert_eq!((case.scout.words().len(), case.joining()[0]["state"].clone()), (words, json!("silent")), "it does not report");
    case.app.admin.saving(|doc| Topology::of(doc).hosts().get_mut("hotel").unwrap()["lastSeen"] = json!(1_000.0));
    case.pass();
    assert_eq!(case.cells(), [LLAMA], "it reports again, and is asked");
}

/// The rules of a join are held to anew at every step of the wait, not cleaned up at every door that may break one: what changed ends the wait at the
/// next look, said in the group in words, and the machine is told that the group keeps nothing of the assembly.
#[test]
fn what_changed_since_ends_the_wait_in_words() {
    type Change = (&'static str, fn(&Case), &'static str);
    let changes: [Change; 5] = [
        (
            "no-folder",
            |case| {
                case.app.admin.saving(|doc| {
                    Topology::of(doc).hosts().get_mut("hotel").unwrap()["modelCache"]["work"] = json!({"chosen": false})
                });
            },
            "onDemandJoinNoFolder",
        ),
        ("moved", |case| moved(&case.app, LLAMA, "india"), "onDemandJoinElsewhere"),
        ("on-the-processor", |case| case.settings(|config| config["N_GPU_LAYERS"] = json!("0")), "onDemandJoinProcessor"),
        ("both-cards", |case| case.settings(|config| config["DEVICE"] = json!("CUDA0,CUDA1")), "onDemandJoinCard"),
        (
            "its-name-taken",
            |case| {
                assembly(
                    &case.app,
                    "hotel",
                    "c0a1b2c3a",
                    json!({"MODEL_FILE": "a/b.gguf", "MODEL_NAME": "mini-Q4", "DEVICE": "CUDA1"}),
                )
            },
            "onDemandJoinMachineTwin",
        ),
    ];
    for (name, change, key) in changes {
        let case = Case::new(&format!("changed-{name}"));
        change(&case);
        case.pass();
        let row = case.joining()[0].clone();
        assert_eq!((row["state"].clone(), row["refused"]["key"].clone()), (json!("refused"), json!(key)), "{name}: {row}");
        assert_eq!(case.scout.words(), [format!("hold {LLAMA}"), format!("let-go {LLAMA}")], "{name}");
        assert_eq!(case.cells(), Vec::<String>::new(), "{name}");
    }
}

/// The settings changed while the machine was asked: who pressed hears of it at once, nobody waits, and the machine keeps nothing.
#[test]
fn what_changed_during_the_ask_is_refused_at_the_press() {
    type Press = fn(&Case) -> Result<Value, AppError>;
    let add: Press = |case| desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA}));
    let create: Press = |case| desk(&case.app).create(&json!({"hostId": "hotel", "cards": [0], "cellIds": [LLAMA]}));
    for (name, shelf, press) in
        [("add", Shelf::Takes, add), ("add-waits", Shelf::Checks(how_far(1)), add), ("create", Shelf::Takes, create)]
    {
        let case = Case::empty(&format!("amid-{name}"));
        case.scout.shelf(shelf);
        case.scout.slow(Some("hold"));
        let answer = std::thread::scope(|scope| {
            let pressed = scope.spawn(|| press(&case));
            let asked = case.scout.came(&format!("hold {LLAMA}"), 1, LONG);
            case.settings(|config| config["N_GPU_LAYERS"] = json!("0"));
            case.scout.slow(None);
            assert!(asked, "{name}");
            pressed.join().unwrap()
        });
        assert_eq!(said(&answer.unwrap_err()).0, "onDemandJoinProcessor", "{name}");
        let told = vec![format!("hold {LLAMA}"), format!("let-go {LLAMA}")];
        assert_eq!((case.kept(), case.scout.words()), (Value::Null, told), "{name}");
    }
}

/// What stands on the cards is weighed at the end, when the assembly would join, and not before: it may change many times while its files come.
#[test]
fn what_runs_now_is_weighed_when_the_assembly_joins() {
    let case = Case::new("runs");
    // By hand on GPU 0 meanwhile, a hundred GiB of it: no card of the group takes it.
    case.settings(|config| config["DEVICE"] = json!("CUDA0"));
    let mut runs = hotel(json!([ran(LLAMA, 100_000, true)]), json!([]));
    Coerce::put(&mut runs, "installedEngines", PinsHeld::list(&case.app.runners));
    FleetReads::of(&case.app).record(&runs, false).unwrap();
    case.scout.listens(&case.app);
    case.pass();
    let row = case.joining()[0].clone();
    assert_eq!(row["state"], json!("checking"), "it waits on, and may have stopped by then: {row}");
    case.scout.shelf(Shelf::Takes);
    case.pass();
    assert_eq!(case.joining()[0]["refused"]["key"], json!("onDemandJoinCardFit"));
    assert_eq!(case.scout.words().last(), Some(&format!("let-go {LLAMA}")), "taken by the machine, and let go");
}

/// The files the machine is asked to keep are those of the settings as they stand at each ask.
#[test]
fn the_machine_is_asked_for_the_files_of_the_settings_as_they_are_now() {
    let case = Case::new("other-file");
    case.settings(|config| config["MODEL_FILE"] = json!("proton/Mini-GGUF/Q8/mini-Q8.gguf"));
    case.pass();
    let asked = case.scout.asked().to_string();
    assert!(asked.contains("mini-Q8.gguf") && !asked.contains("mini-Q4.gguf"), "{asked}");
}

/// Nobody is left to read of a wait whose group, or whose assembly, is deleted. The machine hears that the wait is over.
#[test]
fn a_deleted_group_or_assembly_takes_its_wait_along() {
    type Delete = (&'static str, fn(&Case));
    let deletes: [Delete; 2] = [
        ("group", |case| drop(desk(&case.app).delete(&json!({"groupId": case.id})).unwrap())),
        ("assembly", |case| assert!(ServerCells::of(&case.app).delete_slot(LLAMA))),
    ];
    for (name, delete) in deletes {
        let case = Case::new(&format!("deleted-{name}"));
        delete(&case);
        assert_eq!(case.kept(), Value::Null, "{name}");
        assert_eq!(case.scout.words().last(), Some(&format!("let-go {LLAMA}")), "{name}");
        let words = case.scout.words();
        case.pass();
        assert_eq!(case.scout.words(), words, "{name}: and it is not asked about again");
    }
}

/// A controller of before deletes a group and knows nothing of who waited for it, and a settings file may come without the group. Nobody is left to
/// read a refusal there either.
#[test]
fn a_row_whose_group_is_gone_from_the_document_is_dropped() {
    for refused in [false, true] {
        let case = Case::new(&format!("group-gone-{refused}"));
        if refused {
            case.scout.shelf(Shelf::Answers("409 Conflict", json!({"error": "no room"})));
            case.pass();
            assert_eq!(case.joining()[0]["state"], json!("refused"));
        }
        case.app.admin.saving(|doc| Topology::of(doc).named(OnDemandGroups::SECTION).clear());
        case.pass();
        assert_eq!(
            (case.kept(), case.scout.words().last()),
            (Value::Null, Some(&format!("let-go {LLAMA}"))),
            "refused: {refused}"
        );
    }
}

/// «Cancel»: the wait ends, nothing is stopped, and the machine stops looking for room.
#[test]
fn a_wait_is_cancelled_and_nothing_is_stopped() {
    let case = Case::new("cancel");
    let answer = case.remove(&json!({"waiting": true})).unwrap();
    assert_eq!((answer["group"]["joining"].clone(), case.kept()), (Value::Null, Value::Null));
    assert_eq!(
        answer["stopped"],
        json!({"sent": false, "why": format!("{LLAMA} was no assembly of the group: nothing was stopped")})
    );
    assert_eq!(case.scout.words(), [format!("hold {LLAMA}"), format!("let-go {LLAMA}")]);
    let again = case.remove(&json!({"waiting": true}));
    assert_eq!(refused(again), (404, format!("{LLAMA} is no assembly of the group {}", case.id)), "negative: nothing to cancel");
}

/// «Cancel» pressed on a page that did not see it join: the assembly is the group's now, and to take it out would stop it.
#[test]
fn a_cancel_that_came_too_late_takes_nothing_out() {
    let case = Case::new("too-late");
    case.scout.shelf(Shelf::Takes);
    case.pass();
    let error = case.remove(&json!({"waiting": true})).unwrap_err();
    assert_eq!((error.status, said(&error)), (409, ("onDemandJoinedMeanwhile".to_string(), json!({"cell": LLAMA}))));
    assert_eq!(
        (case.cells(), case.scout.words()),
        (vec![LLAMA.to_string()], vec![format!("hold {LLAMA}"); 2]),
        "not a stop sent"
    );
    assert!(case.remove(&json!({})).is_ok(), "negative: taken out by the press that says so");
}

/// The pass is speaking with the machine as the wait is cancelled: the cancel's word is the last one the machine hears.
#[test]
fn a_cancel_during_an_ask_is_the_machine_s_last_word() {
    let case = Case::new("cancel-order");
    case.scout.shelf(Shelf::Takes);
    case.scout.slow(Some("hold"));
    let cancelled = std::thread::scope(|scope| {
        let asks = scope.spawn(|| case.pass());
        let asked = case.scout.came(&format!("hold {LLAMA}"), 2, LONG);
        let cancel = scope.spawn(|| case.remove(&json!({"waiting": true})));
        // One that does not wait for the ask takes the word back by now.
        case.scout.came(&format!("let-go {LLAMA}"), 1, Duration::from_millis(400));
        case.scout.slow(None);
        asks.join().unwrap();
        assert!(asked);
        cancel.join().unwrap()
    });
    let member = case.cells() == [LLAMA];
    let last = if member { "hold" } else { "let-go" };
    assert_eq!(case.scout.words().last(), Some(&format!("{last} {LLAMA}")), "{cancelled:?}");
    assert_eq!(cancelled.map_err(|error| error.status).err(), member.then_some(409), "it joined first, or it waits no more");
}

/// Asked in again by another hand, it waits for that very machine: a door that is late with its word takes nothing back.
#[test]
fn a_late_word_takes_nothing_from_one_that_waits_again() {
    let case = Case::new("late-word");
    let late = desk(&case.app).released("hotel", &[LLAMA.to_string()]);
    let why = format!("the on-demand group {} of hotel holds it", case.id);
    assert_eq!(late["copies"], json!([{"cellId": LLAMA, "asked": false, "why": why}]));
    assert_eq!(case.scout.words(), [format!("hold {LLAMA}")]);
}

/// Somebody asks for it anew while it waits: the pass leaves its machine to that press, and the press is the one that takes it in.
#[test]
fn the_pass_leaves_alone_one_that_somebody_adds() {
    let case = Case::new("add-and-pass");
    let hold = format!("hold {LLAMA}");
    case.scout.shelf(Shelf::Takes);
    case.scout.slow(Some("hold"));
    let added = std::thread::scope(|scope| {
        let adds = scope.spawn(|| desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA})));
        let asked = case.scout.came(&hold, 2, LONG);
        let pass = scope.spawn(|| case.pass());
        let twice = case.scout.came(&hold, 3, Duration::from_millis(400));
        case.scout.slow(None);
        pass.join().unwrap();
        assert!(asked && !twice, "asked by the press: {asked}, and by the pass beside it: {twice}");
        adds.join().unwrap().unwrap()
    });
    assert_eq!((cell_ids(&added), case.kept()), (vec![LLAMA.to_string()], Value::Null));
}

/// One assembly waits for one group: another one refuses it in words, and the list says so before it is dropped there.
#[test]
fn an_assembly_that_waits_for_a_group_is_refused_by_another() {
    let case = Case::new("other-group");
    let other = id_of(&made(&case.app, json!([0]), &[]));
    let error = desk(&case.app).add(&json!({"groupId": other, "cellId": LLAMA})).unwrap_err();
    let waits = ("onDemandJoinWaits".to_string(), json!({"cell": LLAMA, "group": case.id}));
    assert_eq!((error.status, said(&error)), (409, waits.clone()));
    let listed = desk(&case.app).list("hotel").unwrap()["groups"][1]["admits"].clone();
    let verdict = listed.as_array().unwrap().iter().find(|row| row["cellId"] == LLAMA).unwrap();
    assert_eq!(
        (verdict["may"].clone(), verdict["key"].clone(), verdict["params"].clone()),
        (json!(false), json!(waits.0), waits.1)
    );
    case.scout.shelf(Shelf::Answers("409 Conflict", json!({"error": "no room"})));
    case.pass();
    let kept = case.kept();
    assert_eq!(refused(desk(&case.app).add(&json!({"groupId": other, "cellId": LLAMA}))).0, 409);
    assert_eq!(case.kept(), kept, "refused by the other one too, it is the first group's row that nobody has read yet");
    case.scout.shelf(Shelf::Takes);
    let joined = desk(&case.app).add(&json!({"groupId": other, "cellId": LLAMA})).unwrap();
    assert_eq!((cell_ids(&joined), case.kept()), (vec![LLAMA.to_string()], Value::Null), "a refused one waits for nobody");
}

/// Two groups, each with one that waits for it: what is done to one of them touches no row of the other, and a refusal is no wait.
#[test]
fn a_group_pressed_or_deleted_touches_only_its_own_rows() {
    let case = Case::with("two-lists", &json!({"switchOn": true}));
    let (other, second) = (id_of(&made(&case.app, json!([0]), &[])), "c0a1b2c3e");
    assembly(&case.app, "hotel", second, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA0"}));
    desk(&case.app).add(&json!({"groupId": other, "cellId": second, "switchOn": true})).unwrap();
    let waits = |id: &str, switch_on: bool| json!({"groupId": id, "switchOn": switch_on});
    assert_eq!(case.kept(), json!({LLAMA: waits(&case.id, true), second: waits(&other, true)}));
    let press = || desk(&case.app).switch(&json!({"groupId": other, "on": false})).unwrap();
    press();
    assert_eq!(case.kept(), json!({LLAMA: waits(&case.id, true), second: waits(&other, false)}));
    case.scout.shelf(Shelf::Each(vec![(second, Shelf::Answers("409 Conflict", json!({"error": "no room"})))]));
    case.pass();
    let (kept, words) = (case.kept(), case.scout.words());
    assert_eq!(kept[second], json!({"groupId": other, "refused": {"error": "hotel: no room"}}));
    press();
    assert_eq!(case.kept(), kept, "a press makes no wait of a refusal");
    let missed = desk(&case.app).remove(&json!({"groupId": other, "cellId": LLAMA, "waiting": true}));
    assert_eq!((refused(missed).0, case.kept()), (404, kept), "it waits for the first group, not for this one");
    desk(&case.app).delete(&json!({"groupId": other})).unwrap();
    assert_eq!(
        (case.kept(), case.scout.words()),
        (json!({LLAMA: waits(&case.id, true)}), words),
        "nothing was kept for the refused one"
    );
    // The other press of the switch, which stops first what holds the group's cards: here nothing does.
    desk(&case.app).switch(&json!({"groupId": case.id, "on": true, "stopCellId": second})).unwrap();
    assert_eq!((case.group()["on"].clone(), case.kept()), (json!(true), json!({LLAMA: waits(&case.id, false)})));
}

/// A group is made of those its machine keeps already, and the rest join as it answers. One refusal makes no group, and takes back what was asked.
#[test]
fn a_group_is_made_with_those_that_joined_and_those_that_wait() {
    let (folder, app) = controller("waits-create");
    let scout = SlowScout::of(&app, "hotel");
    let other = "c0a1b2c3e";
    assembly(&app, "hotel", other, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1"}));
    let create = || desk(&app).create(&json!({"hostId": "hotel", "cards": [1], "cellIds": [LLAMA, other]}));
    scout.shelf(Shelf::Answers("409 Conflict", json!({"error": "no room"})));
    assert_eq!(refused(create()).0, 409);
    assert_eq!((groups(&app), scout.words().len()), (json!({}), 1), "the first refusal ends it");
    scout.shelf(Shelf::Each(vec![(other, Shelf::Takes)]));
    let answer = create().unwrap();
    assert_eq!((cell_ids(&answer), answer["group"]["joining"][0]["cellId"].clone()), (vec![other.to_string()], json!(LLAMA)));
    let id = id_of(&answer["group"]);
    let case = Case { folder, app, scout, id };
    case.scout.shelf(Shelf::Takes);
    case.pass();
    assert_eq!(case.cells(), [other, LLAMA]);
}

/// The machine refuses one of a list: no group is made, and it keeps nothing of those it took or looked for room for before that one.
#[test]
fn a_refusal_in_a_list_takes_back_what_was_asked_before_it() {
    let (_folder, app) = controller("waits-list");
    let scout = SlowScout::of(&app, "hotel");
    let (looked_for, refused_one) = ("c0a1b2c3e", "c0a1b2c3f");
    for cell in [looked_for, refused_one] {
        assembly(&app, "hotel", cell, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1", "MODEL_NAME": cell}));
    }
    let no_room = Shelf::Answers("409 Conflict", json!({"error": "no room"}));
    scout.shelf(Shelf::Each(vec![(LLAMA, Shelf::Takes), (refused_one, no_room)]));
    let made = desk(&app).create(&json!({"hostId": "hotel", "cards": [1], "cellIds": [LLAMA, looked_for, refused_one]}));
    assert_eq!(refused(made), (409, "hotel: no room".to_string()));
    let told = |word: &str, cells: &[&str]| cells.iter().map(|cell| format!("{word} {cell}")).collect::<Vec<String>>();
    assert_eq!(scout.words(), [told("hold", &[LLAMA, looked_for, refused_one]), told("let-go", &[LLAMA, looked_for])].concat());
    let waits = app.admin.read(|doc| doc["topology"].get(OnDemandGroups::JOINS).cloned());
    assert_eq!((groups(&app), waits), (json!({}), None));
}

/// Who pressed waits for a list of assemblies no longer than for one: the machine is given what is left of the same seconds.
#[test]
fn a_list_of_assemblies_shares_the_seconds_of_one_press() {
    let (folder, app) = controller("waits-seconds");
    let other = "c0a1b2c3e";
    assembly(&app, "hotel", other, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1"}));
    app.admin.save().unwrap();
    drop(app);
    let clock = HandClock::at(1_010);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    let scout = SlowScout::of(&app, "hotel");
    scout.shelf(Shelf::Checks(how_far(1)));
    clock.each_look_takes(1);
    desk(&app).create(&json!({"hostId": "hotel", "cards": [1], "cellIds": [LLAMA, other]})).unwrap();
    let within: Vec<f64> = scout.heard.0.lock().unwrap().asks.iter().map(|ask| ask["answerWithin"].as_f64().unwrap()).collect();
    assert!(within.len() == 2 && within[0] <= 3.0 && within[1] < within[0], "{within:?}");
}

/// One a group did not take may be of another group from its first moment: its refusal in the list of the first one goes, as with an add.
#[test]
fn a_group_made_with_a_refused_assembly_takes_its_refusal_away() {
    let case = Case::new("refused-then-made");
    case.scout.shelf(Shelf::Answers("409 Conflict", json!({"error": "no room"})));
    case.pass();
    assert_eq!(case.joining()[0]["state"], json!("refused"));
    case.scout.shelf(Shelf::Takes);
    let made = desk(&case.app).create(&json!({"hostId": "hotel", "cards": [0], "cellIds": [LLAMA]})).unwrap();
    assert_eq!((cell_ids(&made), case.joining(), case.kept()), (vec![LLAMA.to_string()], Value::Null, Value::Null));
}

/// One that knows of no wait takes a refused assembly into a group (`Case::written_into`): nothing is refused any more.
#[test]
fn a_refusal_of_an_assembly_that_a_group_holds_goes() {
    let case = Case::new("refused-and-held");
    case.scout.shelf(Shelf::Answers("409 Conflict", json!({"error": "no room"})));
    case.pass();
    let other = id_of(&made(&case.app, json!([0]), &[]));
    case.pass();
    assert_eq!(case.joining()[0]["state"], json!("refused"), "negative: it stands while no group holds the assembly");
    case.written_into(&other);
    case.pass();
    assert_eq!((case.joining(), case.kept()), (Value::Null, Value::Null));
    assert_eq!(desk(&case.app).held_on(LLAMA), Some(("hotel".to_string(), other)), "and it stays in the group that holds it");
}

/// The same of one that waits: it is in the group it waited for, nothing is refused, and its machine is asked for nothing more.
#[test]
fn a_wait_for_a_group_that_holds_the_assembly_is_over() {
    let case = Case::new("waits-and-held");
    case.written_into(&case.id);
    case.pass();
    assert_eq!((case.cells(), case.joining(), case.kept()), (vec![LLAMA.to_string()], Value::Null, Value::Null));
    assert_eq!(case.scout.words(), [format!("hold {LLAMA}")]);
}

/// A machine that has no such door, a scout of before, is asked once: the assembly joins as it always did.
#[test]
fn a_scout_of_before_makes_nobody_wait() {
    let (_folder, app) = controller("waits-old");
    let scout = SlowScout::of(&app, "hotel");
    let id = id_of(&made(&app, json!([1]), &[]));
    let add = || desk(&app).add(&json!({"groupId": id, "cellId": LLAMA}));
    let busy = json!({"error": "model comparison in progress, check again"});
    scout.shelf(Shelf::Answers("409 Conflict", busy));
    assert_eq!(refused(add()), (409, "hotel: model comparison in progress, check again".to_string()), "its word is the last one");
    scout.shelf(Shelf::Answers("404 Not Found", json!({})));
    assert_eq!(cell_ids(&add().unwrap()), [LLAMA]);
}

/// All of a machine's assemblies go to another one, and their group with them. The new machine is told what it keeps now, and moved there and back
/// the last word of each machine is what the groups say (issue #763).
#[test]
fn the_machine_a_group_moved_to_is_told_what_it_keeps() {
    let (folder, app) = controller("waits-machines");
    let (hotel, india) = (SlowScout::of(&app, "hotel"), SlowScout::of(&app, "india"));
    let id = id_of(&made(&app, json!([1]), &[LLAMA]));
    let go = |from: &str, to: &str| ServerCells::of(&app).move_host_cells(&json!({"from": from, "to": to})).unwrap();
    let (hold, let_go) = (format!("hold {LLAMA}"), format!("let-go {LLAMA}"));
    india.shelf(Shelf::Checks(how_far(1)));
    go("hotel", "india");
    desk(&app).settle_joins();
    assert_eq!((hotel.words(), india.words()), (vec![hold.clone(), let_go.clone()], vec![hold.clone()]));
    let group = |host: &str| desk(&app).list(host).unwrap()["groups"][0].clone();
    assert_eq!(
        (cell_ids(&json!({"group": group("india")})), group("india")["joining"].clone()),
        (vec![LLAMA.to_string()], Value::Null)
    );
    go("india", "hotel");
    desk(&app).settle_joins();
    assert_eq!(hotel.words().last(), Some(&hold), "there and back: it keeps them again");
    assert_eq!(india.words().last(), Some(&let_go));
    let case = Case { folder, app, scout: hotel, id };
    assert_eq!((case.cells(), case.kept()), (vec![LLAMA.to_string()], Value::Null), "told, and nothing waits any more");
}

/// The new machine has no room for the files of an assembly that is its group's already: they come at its first start, as they always did.
#[test]
fn a_machine_with_no_room_puts_nobody_out_of_the_group_that_moved_there() {
    let (_folder, app) = controller("waits-moved-refused");
    let india = SlowScout::of(&app, "india");
    made(&app, json!([1]), &[LLAMA]);
    india.shelf(Shelf::Answers("409 Conflict", json!({"error": "no room"})));
    ServerCells::of(&app).move_host_cells(&json!({"from": "hotel", "to": "india"})).unwrap();
    desk(&app).settle_joins();
    desk(&app).settle_joins();
    let group = desk(&app).list("india").unwrap()["groups"][0].clone();
    assert_eq!((cell_ids(&json!({"group": group})), group["joining"].clone()), (vec![LLAMA.to_string()], Value::Null));
    assert_eq!(india.words(), [format!("hold {LLAMA}")], "asked once");
}

#[path = "amid/tests.rs"]
mod amid;
#[path = "moving/tests.rs"]
mod moving;
