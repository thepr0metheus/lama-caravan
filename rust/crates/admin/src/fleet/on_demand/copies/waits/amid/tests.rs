//! What is saved and what is pressed while a machine has yet to answer for the files of an assembly (issue #763). Its answer is a word on the files it
//! was asked for: with others saved meanwhile it takes nobody into the group and refuses nobody, and the next question is about those. And of two
//! presses of a group's switch the later one counts, whenever the first is answered.

use super::*;
use crate::domain::aliases::Aliases;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::server_cells::BuildRead;
use crate::store::base::Document;
use crate::tests::Meanwhile;

/// The file saved as LLAMA's while its machine is asked for the first one.
const Q8: &str = "proton/Mini-GGUF/Q8/mini-Q8.gguf";

type Ask = (&'static str, fn(&Case) -> Option<Result<Value, AppError>>);

/// Whoever asks a machine for the files of an assembly that joins: each with the answer it gives, where it gives one.
const ASKS: [Ask; 4] = [
    ("add", |case| Some(desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA})))),
    ("add again", |case| Some(desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA})))),
    ("create", |case| Some(desk(&case.app).create(&json!({"hostId": "hotel", "cards": [0], "cellIds": [LLAMA]})))),
    ("pass", |case| {
        case.pass();
        None
    }),
];

/// When the other file is saved.
#[derive(Clone, Copy, Debug)]
enum When {
    /// After the machine was asked, and before it answers.
    Asked,
    /// Later still: it answered, and what it said is about to be written.
    Written,
}

impl When {
    const EACH: [Self; 2] = [Self::Asked, Self::Written];

    /// What `ask` of the machine of `scout` came to, with another file saved then.
    fn saves<T: Send>(self, case: &Case, scout: &SlowScout, ask: impl FnOnce() -> T + Send) -> T {
        match self {
            Self::Asked => amid(scout, ask, || case.saves_another_file()),
            Self::Written => {
                let (app, heard, answers) = (Arc::clone(&case.app), Arc::clone(&scout.heard), scout.words().len());
                let _hand = Meanwhile::before_a_change(move || {
                    let answered = heard.0.lock().unwrap().done.len() > answers;
                    if answered {
                        Case::another_file(&app);
                    }
                    answered
                });
                ask()
            }
        }
    }
}

impl Case {
    /// A group with nobody in it, and nobody waiting for it but where somebody is to ask once more.
    fn before(ask: &str, name: &str) -> Self {
        if ["pass", "add again"].contains(&ask) { Self::new(name) } else { Self::empty(name) }
    }

    /// Another file of LLAMA's in the document.
    fn another_file(app: &App) {
        app.admin.saving(|doc| Topology::of(doc).find_slot(LLAMA).unwrap()["config"]["MODEL_FILE"] = json!(Q8));
    }

    /// Another file saved by the door of an assembly's settings.
    fn saves_another_file(&self) {
        let mut config = self.app.admin.read(|doc| Kept::of(doc).slot(LLAMA).unwrap()["config"].clone());
        config["MODEL_FILE"] = json!(Q8);
        CellOps::of(&self.app).save_config(&json!({"cellId": LLAMA, "values": {}, "config": config}), "").unwrap();
    }

    /// Whether the machine was asked for the new file last, and not for the first one.
    fn asked_for_the_new_file(&self) -> bool {
        let asked = self.scout.asked().to_string();
        asked.contains(Q8) && !asked.contains("mini-Q4.gguf")
    }
}

/// What `ask` came to, with `meanwhile` done after the machine was asked and before it answers.
fn amid<T: Send>(scout: &SlowScout, ask: impl FnOnce() -> T + Send, meanwhile: impl FnOnce()) -> T {
    let hold = format!("hold {LLAMA}");
    let asked = scout.words().iter().filter(|word| **word == hold).count() + 1;
    scout.slow(Some("hold"));
    std::thread::scope(|scope| {
        let asks = scope.spawn(ask);
        let came = scout.came(&hold, asked, LONG);
        meanwhile();
        scout.slow(None);
        assert!(came, "the machine was asked");
        asks.join().unwrap()
    })
}

/// Whether the machine took the first file or still compares an old copy for it: that copy is none of the new file's, and the group's list does not show it.
#[test]
fn a_word_on_the_files_of_before_takes_nobody_in() {
    // The pass writes nothing of a machine that still compares: there is no write to come before.
    let late = |said: &str, ask: &str| (said, ask) != ("checks", "pass");
    for (said, when) in ["taken", "checks"].into_iter().flat_map(|said| When::EACH.map(|when| (said, when))) {
        for (ask, press) in ASKS.into_iter().filter(|(ask, _)| matches!(when, When::Asked) || late(said, ask)) {
            let name = format!("{ask}, {said}, {when:?}");
            let case = Case::before(ask, &format!("amid-{said}-{when:?}-{ask}"));
            case.scout.shelf(if said == "checks" { Shelf::Checks(how_far(200)) } else { Shelf::Takes });
            let earlier = case.scout.words();
            let answer = when.saves(&case, &case.scout, || press(&case)).map(Result::unwrap);
            let id = answer.as_ref().map_or_else(|| case.id.clone(), |answer| id_of(&answer["group"]));
            assert_eq!(desk(&case.app).held_on(LLAMA), None, "{name}: nobody asked its machine for the new file yet");
            assert_eq!(case.kept(), json!({LLAMA: {"groupId": id, "switchOn": false}}), "{name}: it waits");
            let told = [format!("hold {LLAMA}"), format!("let-go {LLAMA}")];
            assert_eq!(
                case.scout.words(),
                [earlier.clone(), told.to_vec()].concat(),
                "{name}: and the first file is held no more"
            );
            let joining = answer.as_ref().map_or_else(|| case.joining(), |answer| answer["group"]["joining"].clone());
            let row = &joining[0];
            assert_eq!(
                (&row["state"], &row["checking"], &row["refused"]),
                (&json!("looking"), &Value::Null, &Value::Null),
                "{name}"
            );
            if let Some(answer) = answer {
                let line = &answer["copies"]["copies"][0];
                assert_eq!((line["asked"].clone(), line["shelf"].clone()), (json!(false), Value::Null), "{name}: {line}");
                assert!(line["why"].as_str().unwrap().contains("settings"), "{name}: {line}");
            }
            case.scout.shelf(Shelf::Takes);
            case.pass();
            assert!(case.asked_for_the_new_file(), "{name}: {}", case.scout.asked());
            assert_eq!((desk(&case.app).held_on(LLAMA), case.kept()), (Some(("hotel".to_string(), id)), Value::Null), "{name}");
            assert_eq!(case.scout.words().last(), Some(&format!("hold {LLAMA}")), "{name}");
        }
    }
}

/// The files of a build follow from its fields, its model, its values, its engine ID and the commands the aliases of its line have there. With one of
/// these changed a word on them is a word of before. Its machine and what a person wrote of it say nothing of its files.
#[test]
fn whatever_its_files_follow_from_makes_a_word_on_them_one_of_before() {
    type Change = (&'static str, bool, fn(&mut Document, &str));
    const CHANGES: [Change; 8] = [
        ("a field", true, |doc, _| doc["topology"]["serverSlots"][LLAMA]["config"]["CTX_SIZE"] = json!("4096")),
        ("the model", true, |doc, _| doc["topology"]["serverSlots"][LLAMA]["model"] = json!("proton/Mini-GGUF/Q8")),
        ("a value", true, |doc, _| doc["topology"]["serverSlots"][LLAMA]["values"] = json!({"u-window": "4096"})),
        ("the engine ID", true, |doc, _| doc["topology"]["serverSlots"][LLAMA]["engineId"] = json!("E2")),
        ("a command", true, |doc, alias| doc["paramEntries"][alias]["commands"]["E1"]["words"][0] = json!("--window")),
        ("the build itself", true, |doc, _| drop(doc["topology"]["serverSlots"].as_object_mut().unwrap().remove(LLAMA))),
        ("the machine", false, |doc, _| doc["topology"]["serverSlots"][LLAMA]["hostId"] = json!("india")),
        ("a note", false, |doc, _| doc["topology"]["serverSlots"][LLAMA]["note"] = json!("the quiet one")),
    ];
    let (_folder, app) = controller("waits-amid-build");
    let window = json!({"name": "Window", "comment": "How many tokens it keeps.", "group": "tabMemory", "commands": {"E1": {"words": ["--ctx-size", "{v}"]}},
        "template": {"type": "number", "integer": true, "min": 512, "max": 131_072}});
    let saved = app.admin.saving(|doc| Aliases::put(doc, &app.runners, &app.alias_ids, &window)).unwrap();
    let before = app.admin.read(Document::clone);
    let read = BuildRead::of(&app, &before, Kept::of(&before).slot(LLAMA).unwrap());
    assert!(!read.outdated(&app, &before, Kept::of(&before).slot(LLAMA)), "negative: nothing changed");
    for (what, is_outdated, change) in CHANGES {
        let mut doc = before.clone();
        change(&mut doc, saved["id"].as_str().unwrap());
        assert_ne!(doc, before, "{what}");
        assert_eq!(read.outdated(&app, &doc, Kept::of(&doc).slot(LLAMA)), is_outdated, "{what}");
    }
}

/// No room for the first file, and a smaller one saved meanwhile: who reads the refusal would take it for a word on the smaller one. The assembly waits,
/// the machine keeps nothing of the first file, and is asked for the new one.
fn a_refusal_of_before_refuses_nobody(asks: &[&str]) {
    for (when, (ask, press)) in When::EACH.into_iter().flat_map(|when| ASKS.map(|ask| (when, ask))) {
        if !asks.contains(&ask) {
            continue;
        }
        let name = format!("{ask}, {when:?}");
        let case = Case::before(ask, &format!("amid-refused-{when:?}-{ask}"));
        case.scout.shelf(Shelf::Answers("409 Conflict", json!({"error": "no room"})));
        let earlier = case.scout.words();
        let answer = when.saves(&case, &case.scout, || press(&case));
        let id = match &answer {
            Some(Ok(answer)) => id_of(&answer["group"]),
            _ => case.id.clone(),
        };
        assert_eq!(case.kept(), json!({LLAMA: {"groupId": id, "switchOn": false}}), "{name}: it waits, {answer:?}");
        assert!(answer.is_none_or(|answer| answer.is_ok()), "{name}: and whoever pressed hears that");
        let told = [format!("hold {LLAMA}"), format!("let-go {LLAMA}")];
        assert_eq!(case.scout.words(), [earlier, told.to_vec()].concat(), "{name}");
        case.pass();
        assert!(case.asked_for_the_new_file(), "{name}: {}", case.scout.asked());
        assert_eq!(case.kept()[LLAMA]["refused"], json!({"error": "hotel: no room"}), "{name}: this one is of the new file");
    }
}

#[test]
fn a_refusal_of_the_files_of_before_ends_no_wait_by_the_pass() {
    a_refusal_of_before_refuses_nobody(&["pass"]);
}

#[test]
fn a_refusal_of_the_files_of_before_ends_no_wait_by_a_press_again() {
    a_refusal_of_before_refuses_nobody(&["add again"]);
}

#[test]
fn a_refusal_of_the_files_of_before_refuses_no_first_press() {
    a_refusal_of_before_refuses_nobody(&["add", "create"]);
}

/// One of a list is refused, and that refusal is of the files of before. Nobody else was asked for after it: the group is made, and they all wait.
#[test]
fn whoever_was_not_asked_for_after_a_refusal_of_before_waits_too() {
    let other = "c0a1b2c3e";
    for when in When::EACH {
        let case = Case::empty(&format!("amid-list-{when:?}"));
        assembly(&case.app, "hotel", other, json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA0"}));
        case.scout.shelf(Shelf::Answers("409 Conflict", json!({"error": "no room"})));
        let create = || desk(&case.app).create(&json!({"hostId": "hotel", "cards": [0], "cellIds": [LLAMA, other]})).unwrap();
        let answer = when.saves(&case, &case.scout, create);
        let rows: Vec<(&Value, &Value)> =
            answer["group"]["joining"].as_array().unwrap().iter().map(|row| (&row["cellId"], &row["state"])).collect();
        let looking = json!("looking");
        assert_eq!(rows, [(&json!(LLAMA), &looking), (&json!(other), &looking)], "{when:?}: {answer}");
        let line = &answer["copies"]["copies"][1];
        assert!(line["asked"] == json!(false) && line["why"].as_str().unwrap().contains("not asked"), "{when:?}: {line}");
        assert_eq!(case.scout.words(), [format!("hold {LLAMA}"), format!("let-go {LLAMA}")], "{when:?}");
        case.scout.shelf(Shelf::Takes);
        case.pass();
        assert_eq!(cell_ids(&json!({"group": desk(&case.app).list("").unwrap()["groups"][1]})), [LLAMA, other], "{when:?}");
        assert!(case.scout.words().contains(&format!("hold {other}")), "{when:?}");
    }
}

/// The same of an assembly that went to another machine with its group: the machine is told what it keeps until it was asked for the files of now.
#[test]
fn the_machine_a_group_moved_to_is_asked_for_the_files_of_now() {
    let no_room = Shelf::Answers("409 Conflict", json!({"error": "no room"}));
    for (said, shelf, when) in [("taken", Shelf::Takes), ("refused", no_room)]
        .into_iter()
        .flat_map(|(said, shelf)| When::EACH.map(|when| (said, shelf.clone(), when)))
    {
        let name = format!("{said}, {when:?}");
        let case = Case::new(&format!("amid-moved-{said}-{when:?}"));
        case.scout.shelf(Shelf::Takes);
        case.pass();
        let india = SlowScout::of(&case.app, "india");
        india.shelf(shelf);
        ServerCells::of(&case.app).move_host_cells(&json!({"from": "hotel", "to": "india"})).unwrap();
        when.saves(&case, &india, || case.pass());
        assert_eq!(case.kept(), json!({LLAMA: {"moved": true}}), "{name}: it has yet to be told");
        assert_eq!(india.words(), [format!("hold {LLAMA}"), format!("let-go {LLAMA}")], "{name}");
        india.shelf(Shelf::Takes);
        case.pass();
        assert!(india.asked().to_string().contains(Q8), "{name}: {}", india.asked());
        assert_eq!((case.cells(), case.kept()), (vec![LLAMA.to_string()], Value::Null), "{name}: the group's all the time");
        assert_eq!(india.words().last(), Some(&format!("hold {LLAMA}")), "{name}");
    }
}

/// A rule of the group refuses by the document its refusal is written to. The assembly was on the processor at the look, and is on the card again by
/// the write: nothing is refused, and nobody has to press anew.
#[test]
fn a_rule_kept_again_by_the_write_refuses_nobody() {
    let case = Case::new("amid-mended");
    let layers = case.app.admin.read(|doc| Kept::of(doc).slot(LLAMA).unwrap()["config"]["N_GPU_LAYERS"].clone());
    case.settings(|config| config["N_GPU_LAYERS"] = json!("0"));
    let app = Arc::clone(&case.app);
    let hand = Meanwhile::before_a_change(move || {
        app.admin.saving(|doc| Topology::of(doc).find_slot(LLAMA).unwrap()["config"]["N_GPU_LAYERS"] = layers.clone());
        true
    });
    case.pass();
    drop(hand);
    assert_eq!(case.kept(), json!({LLAMA: {"groupId": case.id, "switchOn": false}}), "it waits on");
    case.scout.shelf(Shelf::Takes);
    case.pass();
    assert_eq!((case.cells(), case.kept()), (vec![LLAMA.to_string()], Value::Null));
}

/// A note on the assembly is no change of its files: the answer stands, and nobody waits a second longer for it.
#[test]
fn what_is_none_of_its_files_leaves_the_answer_as_it_is() {
    for (name, ask) in ASKS {
        let case = Case::before(name, &format!("amid-note-{name}"));
        case.scout.shelf(Shelf::Takes);
        let note = || drop(ServerCells::of(&case.app).set_note(LLAMA, Some(&json!("the quiet one"))).unwrap());
        amid(&case.scout, || ask(&case), note).map(Result::unwrap);
        assert!(desk(&case.app).held_on(LLAMA).is_some(), "{name}");
        assert!(!case.scout.words().contains(&format!("let-go {LLAMA}")), "{name}");
    }
}

/// The folder of the fast disk given up while the machine answers: the files it took have nowhere to lie, and who pressed hears it as at the ask.
#[test]
fn nobody_joins_a_group_whose_folder_was_given_up_meanwhile() {
    for (name, ask) in ASKS {
        let case = Case::before(name, &format!("amid-folder-{name}"));
        case.scout.shelf(Shelf::Takes);
        let earlier = case.scout.words();
        let gives_up = || {
            case.app.admin.saving(|doc| {
                Topology::of(doc).hosts().get_mut("hotel").unwrap()["modelCache"]["work"] = json!({"chosen": false})
            });
        };
        let answer = amid(&case.scout, || ask(&case), gives_up);
        let key = match answer {
            Some(answer) => said(&answer.unwrap_err()).0,
            None => Coerce::text(case.joining()[0]["refused"].get("key")),
        };
        assert_eq!((key.as_str(), desk(&case.app).held_on(LLAMA)), ("onDemandJoinNoFolder", None), "{name}");
        // A wait goes on after a press that a rule refused, and the next look at it finds the same.
        case.pass();
        let told = [format!("hold {LLAMA}"), format!("let-go {LLAMA}")];
        assert_eq!(case.scout.words(), [earlier, told.to_vec()].concat(), "{name}");
        assert_eq!(groups(&case.app).as_object().unwrap().len(), 1, "{name}: and no other group is made");
    }
}

/// «Take it in and switch the group on», and the group's switch pressed before the machine answered: whether it takes the files at once or looks for
/// room first, the press is the later word. A press of another group's switch says nothing of this one.
#[test]
fn the_switch_pressed_during_the_first_ask_is_the_later_word() {
    for (name, shelf) in [("taken", Shelf::Takes), ("checking", Shelf::Checks(how_far(1)))] {
        for own in [true, false] {
            let case = Case::empty(&format!("amid-switch-{name}-{own}"));
            let other = id_of(&made(&case.app, json!([0]), &[]));
            case.scout.shelf(shelf.clone());
            let add = || desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA, "switchOn": true})).unwrap();
            let pressed = json!({"groupId": if own { &case.id } else { &other }, "on": false});
            amid(&case.scout, add, || drop(desk(&case.app).switch(&pressed).unwrap()));
            if name == "checking" {
                assert_eq!(case.joining()[0]["switchOn"], json!(!own), "{name}, its own switch: {own}");
                case.scout.shelf(Shelf::Takes);
                case.pass();
            }
            assert_eq!(
                (case.cells(), case.group()["on"].clone()),
                (vec![LLAMA.to_string()], json!(!own)),
                "{name}, its own: {own}"
            );
        }
    }
}

/// Asked into its group once more while it waits: a machine that says nothing ends no wait, and «switch the group on» of either press holds until the
/// group's own switch is pressed.
#[test]
fn a_press_again_adds_to_the_wait() {
    let silent = Shelf::Answers("503 Service Unavailable", json!({"error": "its disk is slow"}));
    for (name, shelf, state) in [("silent", silent, "silent"), ("checking", Shelf::Checks(how_far(1)), "checking")] {
        for (first, second) in [(false, true), (true, false)] {
            let named = format!("{name}, {first} then {second}");
            let case = Case::with(&format!("amid-again-{name}-{first}"), &json!({"switchOn": first}));
            let press = |on: bool| desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA, "switchOn": on})).unwrap();
            case.scout.shelf(shelf.clone());
            let answer = press(second);
            let joining = &answer["group"]["joining"][0];
            assert_eq!((&answer["group"]["cells"], &joining["state"]), (&json!([]), &json!(state)), "{named}");
            assert_eq!(answer["copies"]["copies"][0]["asked"], json!(name == "checking"), "{named}: {answer}");
            assert_eq!(case.kept(), json!({LLAMA: {"groupId": case.id, "switchOn": true}}), "{named}");
            desk(&case.app).switch(&json!({"groupId": case.id, "on": false})).unwrap();
            press(false);
            assert_eq!(
                case.kept(),
                json!({LLAMA: {"groupId": case.id, "switchOn": false}}),
                "{named}: its switch was the later word"
            );
            press(true);
            case.scout.shelf(Shelf::Takes);
            press(false);
            assert_eq!(
                (case.cells(), case.group()["on"].clone()),
                (vec![LLAMA.to_string()], json!(true)),
                "{named}: both hold as it joins"
            );
        }
    }
}

/// It waits to join a group that is to come on with it, and by now an assembly of no group holds the group's card. A press that asks for no switch is not
/// refused for that: whether the group may come on is weighed as the assembly joins. One that asks for it is refused, and the wait goes on.
#[test]
fn a_press_that_asks_for_no_switch_is_not_refused_for_one() {
    let case = Case::with("amid-held", &json!({"switchOn": true}));
    assembly(&case.app, "hotel", OTHER, json!({"MODEL_FILE": "a/other.gguf", "DEVICE": "CUDA1", "MODEL_NAME": "sierra-other"}));
    let other_runs = || {
        let mut machine = hotel(json!([running(OTHER, 41)]), json!([]));
        machine["installedEngines"] = PinsHeld::list(&case.app.runners);
        FleetReads::of(&case.app).record(&machine, false).unwrap();
        case.scout.listens(&case.app);
    };
    let press = |on: bool| desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA, "switchOn": on}));
    let amid = amid(&case.scout, || press(true), other_runs);
    assert_eq!(said(&amid.unwrap_err()).0, "onDemandCardsHeld", "the card was taken while the machine looked");
    assert_eq!(case.kept(), json!({LLAMA: {"groupId": case.id, "switchOn": true}}), "that is no refusal of the wait");
    assert_eq!(said(&press(true).unwrap_err()).0, "onDemandCardsHeld", "and known before it is asked");
    let answer = press(false).unwrap();
    assert_eq!(answer["group"]["joining"][0]["state"], json!("checking"), "{answer}");
    assert_eq!(case.kept(), json!({LLAMA: {"groupId": case.id, "switchOn": true}}));
    case.scout.shelf(Shelf::Takes);
    case.pass();
    assert_eq!(case.joining()[0]["refused"]["key"], json!("onDemandCardsHeld"), "{}", case.joining());
}

/// Where nobody waits, a machine that says nothing keeps nobody out: the files come at the first start, as they always did.
#[test]
fn a_first_press_at_a_silent_machine_takes_the_assembly_in() {
    let case = Case::empty("amid-first-silent");
    case.scout.shelf(Shelf::Answers("503 Service Unavailable", json!({"error": "its disk is slow"})));
    let answer = desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA})).unwrap();
    assert_eq!((cell_ids(&answer), case.kept()), (vec![LLAMA.to_string()], Value::Null));
}

/// A machine with no folder for the files of groups is not asked for them: whoever pressed hears the Caravan's own refusal at once, and there is no word
/// to take back.
#[test]
fn a_press_asks_nothing_of_a_machine_with_no_folder() {
    for (ask, press) in ASKS.into_iter().filter(|(ask, _)| ["add", "create"].contains(ask)) {
        let case = Case::empty(&format!("amid-no-folder-{ask}"));
        case.scout.shelf(Shelf::Takes);
        case.app
            .admin
            .saving(|doc| Topology::of(doc).hosts().get_mut("hotel").unwrap()["modelCache"] = json!({"work": {"chosen": false}}));
        assert_eq!(said(&press(&case).unwrap().unwrap_err()).0, "onDemandJoinNoFolder", "{ask}");
        assert_eq!(case.scout.words(), Vec::<String>::new(), "{ask}");
    }
}

/// The wait is gone by the time the machine answered: the pass takes nobody in for it, and the machine keeps nothing.
#[test]
fn one_that_waits_no_more_is_taken_in_by_no_pass() {
    let case = Case::new("amid-waits-no-more");
    case.scout.shelf(Shelf::Takes);
    let gone = || drop(case.app.admin.saving(|doc| crate::fleet::on_demand::pending::Pending::take(doc, LLAMA)));
    amid(&case.scout, || case.pass(), gone);
    assert_eq!((case.cells(), case.kept()), (Vec::new(), Value::Null));
    assert_eq!(case.scout.words(), [format!("hold {LLAMA}"), format!("hold {LLAMA}"), format!("let-go {LLAMA}")]);
}
