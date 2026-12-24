//! A group goes to another machine, with all of its machine's assemblies, while the machine it stood on is asked for their files (issue #763). That
//! answer speaks of a disk the group has left: it takes nobody into the group and refuses nobody, and the machine the group stands on is asked next.

use super::*;

/// LLAMA waits to join a group of `hotel`, and `india` has the same cards.
struct Moving {
    case: Case,
    india: SlowScout,
}

impl Moving {
    fn new(name: &str) -> Self {
        let case = Case::new(&format!("moving-{name}"));
        case.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let cards = topology.hosts()["hotel"]["gpus"].clone();
            topology.hosts()["india"]["gpus"] = cards;
        });
        let india = SlowScout::of(&case.app, "india");
        Self { case, india }
    }

    fn goes(&self, from: &str, to: &str) {
        ServerCells::of(&self.case.app).move_host_cells(&json!({"from": from, "to": to})).unwrap();
    }

    /// What `ask` came to: it asks the machine of `from` for the files, and the group goes to the other machine before that one answers.
    fn left_meanwhile<T: Send>(&self, from: &SlowScout, ask: impl FnOnce() -> T + Send) -> T {
        let to = if from.host == "hotel" { "india" } else { "hotel" };
        let hold = format!("hold {LLAMA}");
        let asked = from.words().iter().filter(|word| **word == hold).count() + 1;
        from.slow(Some("hold"));
        std::thread::scope(|scope| {
            let asks = scope.spawn(ask);
            let came = from.came(&hold, asked, LONG);
            // The move writes the document at once, and waits for the one who speaks with the machine only to tell it that the group is gone.
            let goes = scope.spawn(|| self.goes(&from.host, to));
            let went = Self::until(|| self.case.group()["hostId"] == json!(to));
            from.slow(None);
            goes.join().unwrap();
            assert!(came && went, "asked: {came}, the group went: {went}");
            asks.join().unwrap()
        })
    }

    /// Whether `seen` came true; only a failure looks as long as `LONG`.
    fn until(seen: impl Fn() -> bool) -> bool {
        let look = Duration::from_millis(10);
        (0..LONG.as_millis() / look.as_millis()).any(|_| {
            std::thread::sleep(look);
            seen()
        })
    }

    fn last(scout: &SlowScout) -> Option<String> {
        scout.words().last().cloned()
    }
}

#[test]
fn a_machine_the_group_left_takes_nobody_into_it() {
    let moving = Moving::new("taken");
    let (case, india) = (&moving.case, &moving.india);
    case.scout.shelf(Shelf::Takes);
    india.shelf(Shelf::Checks(how_far(5)));
    moving.left_meanwhile(&case.scout, || case.pass());
    assert_eq!(case.cells(), Vec::<String>::new(), "nobody asked india yet");
    assert_eq!(case.kept(), json!({LLAMA: {"groupId": case.id, "switchOn": false}}), "it waits on");
    case.pass();
    assert_eq!(case.joining(), row("checking", how_far(5), Value::Null), "and india is asked");
    india.shelf(Shelf::Takes);
    case.pass();
    assert_eq!((case.cells(), case.kept()), (vec![LLAMA.to_string()], Value::Null));
    assert_eq!(Moving::last(&case.scout), Some(format!("let-go {LLAMA}")), "hotel keeps nothing for a group that left it");
    assert_eq!(india.words(), vec![format!("hold {LLAMA}"); 2]);
}

#[test]
fn a_machine_the_group_left_refuses_nobody() {
    let moving = Moving::new("refused");
    let (case, india) = (&moving.case, &moving.india);
    let no_room = || Shelf::Answers("409 Conflict", json!({"error": "no room"}));
    case.scout.shelf(no_room());
    moving.left_meanwhile(&case.scout, || case.pass());
    assert_eq!(case.joining()[0]["refused"], Value::Null, "the refusal is of a disk the group has left");
    // Asked once more by hand as the group goes back: whoever pressed hears that it went, and those who read the list wait on.
    india.shelf(no_room());
    let add = || desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA}));
    assert_eq!(said(&moving.left_meanwhile(india, add).unwrap_err()).0, "onDemandJoinGroupLeft");
    assert_eq!(case.joining()[0]["refused"], Value::Null);
    case.scout.shelf(Shelf::Takes);
    case.pass();
    assert_eq!(case.cells(), [LLAMA], "the group's machine has the last word");
}

/// The machine the group went to has no folder for the files of groups: it is not asked for them, and nothing is waited for. They come at a first start,
/// once somebody has chosen the folder.
#[test]
fn a_machine_with_no_folder_is_asked_for_nothing() {
    let moving = Moving::new("no-folder");
    let (case, india) = (&moving.case, &moving.india);
    case.scout.shelf(Shelf::Takes);
    case.pass();
    case.app
        .admin
        .saving(|doc| Topology::of(doc).hosts().get_mut("india").unwrap()["modelCache"] = json!({"work": {"chosen": false}}));
    moving.goes("hotel", "india");
    assert_eq!(case.kept(), json!({LLAMA: {"moved": true}}));
    case.pass();
    assert_eq!((case.cells(), case.kept()), (vec![LLAMA.to_string()], Value::Null), "it stays the group's");
    assert_eq!(india.words(), Vec::<String>::new());
}

/// The same of an assembly that is the group's: the machine the group came back to is told anew what it keeps.
#[test]
fn a_machine_the_group_came_back_to_is_told_again() {
    let moving = Moving::new("back");
    let (case, india) = (&moving.case, &moving.india);
    case.scout.shelf(Shelf::Takes);
    case.pass();
    moving.goes("hotel", "india");
    assert_eq!(Moving::last(&case.scout), Some(format!("let-go {LLAMA}")));
    for shelf in [Shelf::Takes, Shelf::Answers("409 Conflict", json!({"error": "no room"}))] {
        india.shelf(shelf);
        moving.left_meanwhile(india, || case.pass());
        assert_eq!(case.kept(), json!({LLAMA: {"moved": true}}), "hotel has yet to be told");
        case.pass();
        assert_eq!((Moving::last(&case.scout), case.kept()), (Some(format!("hold {LLAMA}")), Value::Null));
        assert_eq!(Moving::last(india), Some(format!("let-go {LLAMA}")));
        moving.goes("hotel", "india");
    }
    assert_eq!(case.cells(), [LLAMA], "and it was the group's all the time");
}

/// Whoever pressed is there to press again: an add is refused in words, and the machine that was asked keeps nothing.
#[test]
fn an_add_to_a_group_that_left_its_machine_is_refused_in_words() {
    for (name, shelf) in [("add-taken", Shelf::Takes), ("add-checking", Shelf::Checks(how_far(5)))] {
        let moving = Moving::new(name);
        let (case, india) = (&moving.case, &moving.india);
        case.remove(&json!({"waiting": true})).unwrap();
        case.scout.shelf(shelf);
        let add = || desk(&case.app).add(&json!({"groupId": case.id, "cellId": LLAMA}));
        let error = moving.left_meanwhile(&case.scout, add).unwrap_err();
        let gone = json!({"group": case.id, "host": "hotel", "groupHost": "india"});
        assert_eq!((error.status, said(&error)), (409, ("onDemandJoinGroupLeft".to_string(), gone)), "{name}");
        assert_eq!((case.cells(), case.kept()), (Vec::new(), Value::Null), "{name}");
        assert_eq!(Moving::last(&case.scout), Some(format!("let-go {LLAMA}")), "{name}");
        assert_eq!(india.words(), Vec::<String>::new(), "{name}");
        assert!(add().is_ok(), "{name}: pressed again, the machine the group is on is asked");
    }
}
