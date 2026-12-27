//! The doors that change whose copies a machine keeps, while that machine is slow to answer (issue #763): the other groups go on with their work,
//! and the last word the machine hears of an assembly is what the groups say of it.

use super::*;
use std::sync::{Condvar, Mutex, mpsc};
use std::time::Duration;

/// What the scout of a machine heard of its assemblies' copies: each word as it came and as it was answered, the one it is slow to answer, the asks
/// to hold as they were sent, and what its shelf answers to them.
#[derive(Default)]
struct Heard {
    came: Vec<String>,
    done: Vec<String>,
    slow: Option<&'static str>,
    asks: Vec<Value>,
    shelf: Shelf,
}

/// What a machine's shelf answers to an ask to hold an assembly's copies.
#[derive(Clone, Default)]
enum Shelf {
    #[default]
    Takes,
    /// It compares an old copy with the library first, this far.
    Checks(Value),
    /// The answer of a status of its own, and its body.
    Answers(&'static str, Value),
    /// An answer of its own about each of these; it still compares for the others.
    Each(Vec<(&'static str, Self)>),
}

impl Shelf {
    fn answer(&self, cell: &Value) -> Vec<u8> {
        let taken = json!({"ok": true, "cellId": cell, "needBytes": 0, "files": 1});
        let checking = |how_far: &Value| json!({"ok": true, "cellId": cell, "checking": how_far});
        let (status, body) = match self {
            Self::Takes => ("200 OK", taken),
            Self::Checks(how_far) => ("200 OK", checking(how_far)),
            Self::Each(said) => match said.iter().find(|(one, _)| cell == one) {
                Some((_, own)) => return own.answer(cell),
                None => ("200 OK", checking(&json!({}))),
            },
            Self::Answers(status, body) => (*status, body.clone()),
        };
        StandIn::answer(status, "Content-Type: application/json\r\n", body.to_string().as_bytes())
    }
}

/// The scout of a machine as these doors meet it: it takes the words `hold`, `let-go` and `stop`, and answers one of them only when the test lets it.
struct SlowScout {
    scout: StandIn,
    host: String,
    heard: Arc<(Mutex<Heard>, Condvar)>,
}

impl SlowScout {
    /// The scout of `host`, whose record names its address from now on.
    fn of(app: &App, host: &str) -> Self {
        let heard = Arc::new((Mutex::new(Heard::default()), Condvar::new()));
        let hears = Arc::clone(&heard);
        let scout = StandIn::scout(host, move |request| {
            let path = request.split_whitespace().nth(1).unwrap_or_default();
            let Some(word) = ["hold", "let-go", "stop"].into_iter().find(|word| path.ends_with(word)) else {
                return StandIn::answer("404 Not Found", "", b"nothing here");
            };
            let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
            let said = format!("{word} {}", body["cellId"].as_str().unwrap());
            let (heard, turned) = &*hears;
            let mut heard = heard.lock().unwrap();
            heard.came.push(said.clone());
            turned.notify_all();
            let mut heard = turned.wait_while(heard, |heard| heard.slow == Some(word)).unwrap();
            heard.done.push(said);
            turned.notify_all();
            let answer = match word {
                "hold" => {
                    let answer = heard.shelf.answer(&body["cellId"]);
                    heard.asks.push(body);
                    return answer;
                }
                "let-go" => json!({"ok": true, "held": 0}),
                _ => json!({"ok": true}),
            };
            StandIn::answer("200 OK", "Content-Type: application/json\r\n", answer.to_string().as_bytes())
        });
        let scout = Self { scout, host: host.to_string(), heard };
        scout.listens(app);
        scout
    }

    /// Its machine's record names its address: a report recorded without one takes it away.
    fn listens(&self, app: &App) {
        let address = json!(self.scout.address());
        app.admin.saving(|doc| Topology::of(doc).hosts().get_mut(&self.host).unwrap()["agentUrl"] = address.clone());
    }

    /// From now on its answer to `word` waits; none: every answer comes at once, those that waited too.
    fn slow(&self, word: Option<&'static str>) {
        self.heard.0.lock().unwrap().slow = word;
        self.heard.1.notify_all();
    }

    /// Whether `said` came to it `times` times, waited for no longer than `within`.
    fn came(&self, said: &str, times: usize, within: Duration) -> bool {
        let came = |heard: &Heard| heard.came.iter().filter(|word| *word == said).count() >= times;
        let (heard, turned) = &*self.heard;
        let (heard, _) = turned.wait_timeout_while(heard.lock().unwrap(), within, |heard| !came(heard)).unwrap();
        came(&heard)
    }

    /// What its shelf answers from now on.
    fn shelf(&self, shelf: Shelf) {
        self.heard.0.lock().unwrap().shelf = shelf;
    }

    /// The last ask to hold, as it was sent.
    fn asked(&self) -> Value {
        self.heard.0.lock().unwrap().asks.last().cloned().unwrap()
    }

    /// The words it answered, in their order.
    fn words(&self) -> Vec<String> {
        self.heard.0.lock().unwrap().done.clone()
    }
}

/// Long enough for a machine under load; only a failure waits it out.
const LONG: Duration = Duration::from_secs(20);

fn id_of(group: &Value) -> String {
    group["id"].as_str().unwrap().to_string()
}

/// A door, the word its machine is slow to answer, and the change it makes to the group.
type Door = (&'static str, &'static str, fn(&App, &str) -> Result<Value, AppError>);

const DOORS: [Door; 7] = [
    ("add", "hold", |app, id| desk(app).add(&json!({"groupId": id, "cellId": LLAMA}))),
    ("create", "hold", |app, _| desk(app).create(&json!({"hostId": "hotel", "cards": [0], "cellIds": [LLAMA]}))),
    ("remove", "let-go", |app, id| desk(app).remove(&json!({"groupId": id, "cellId": LLAMA}))),
    ("remove-stops", "stop", |app, id| desk(app).remove(&json!({"groupId": id, "cellId": LLAMA}))),
    ("delete", "let-go", |app, id| desk(app).delete(&json!({"groupId": id}))),
    ("delete-assembly", "let-go", |app, _| Ok(json!(ServerCells::of(app).delete_slot(LLAMA)))),
    ("move-machine", "let-go", |app, _| ServerCells::of(app).move_host_cells(&json!({"from": "hotel", "to": "india"}))),
];

/// Whether the list of the groups answers while the machine is slow to answer what `door` asks of it.
fn others_answer((name, slow, door): Door) -> bool {
    let (_folder, app) = controller(&format!("slow-{name}"));
    let scout = SlowScout::of(&app, "hotel");
    let id = id_of(&made(&app, json!([1]), if slow == "hold" { &[] } else { &[LLAMA] }));
    scout.slow(Some(slow));
    std::thread::scope(|scope| {
        let changed = scope.spawn(|| door(&app, &id));
        let asked = scout.came(&format!("{slow} {LLAMA}"), 1, LONG);
        let (told, hears) = mpsc::channel();
        let app = &app;
        scope.spawn(move || told.send(desk(app).list_with_transfers("").is_ok()).is_ok());
        let answered = hears.recv_timeout(LONG).unwrap_or(false);
        scout.slow(None);
        changed.join().unwrap().unwrap();
        assert!(asked, "{name}: the machine was asked to {slow}");
        answered
    })
}

/// Issue #763: an assembly was taken into a group while the machine compared an old copy, 60 s of it, and the list, the page and the switch of every
/// other group of the fleet waited for the same lock.
#[test]
fn while_a_machine_answers_one_door_the_other_groups_work() {
    let blocked: Vec<&str> = std::thread::scope(|scope| {
        let runs = DOORS.map(|door| scope.spawn(move || (door.0, others_answer(door))));
        runs.into_iter().map(|run| run.join().unwrap()).filter(|(_, answered)| !answered).map(|(name, _)| name).collect()
    });
    assert_eq!(blocked, Vec::<&str>::new(), "these held up the groups of every machine until theirs answered");
}

/// Two doors at once about one assembly. A word taken back that is slow on its way would come after the word that takes the assembly in again, and
/// the machine would keep nothing of an assembly its group holds.
#[test]
fn the_last_word_a_machine_hears_is_what_the_groups_say() {
    let out: [Door; 2] = [
        ("removed", "let-go", |app, id| desk(app).remove(&json!({"groupId": id, "cellId": LLAMA}))),
        ("group-deleted", "let-go", |app, id| desk(app).delete(&json!({"groupId": id}))),
    ];
    for (name, slow, leave) in out {
        let (_folder, app) = controller(&format!("order-{name}"));
        let scout = SlowScout::of(&app, "hotel");
        let from = id_of(&made(&app, json!([1]), &[LLAMA]));
        let to = id_of(&made(&app, json!([0]), &[]));
        scout.slow(Some(slow));
        std::thread::scope(|scope| {
            let left = scope.spawn(|| leave(&app, &from));
            let asked = scout.came(&format!("let-go {LLAMA}"), 1, LONG);
            let joined = scope.spawn(|| desk(&app).add(&json!({"groupId": to, "cellId": LLAMA})));
            // One that does not wait for the word on its way tells the machine by now.
            scout.came(&format!("hold {LLAMA}"), 2, Duration::from_millis(400));
            scout.slow(None);
            left.join().unwrap().unwrap();
            joined.join().unwrap().unwrap();
            assert!(asked, "{name}: the word was taken back");
        });
        assert_eq!(desk(&app).held_on(LLAMA), Some(("hotel".to_string(), to)), "{name}: the other group holds it");
        assert_eq!(scout.words().last(), Some(&format!("hold {LLAMA}")), "{name}: and the machine keeps its copies");
    }
}

/// Two groups ask for one assembly at once: the refusal of the second takes nothing back of what the first group's machine was told for it.
#[test]
fn a_group_refused_an_assembly_takes_no_word_back_from_the_group_that_got_it() {
    let (_folder, app) = controller("two-groups");
    let scout = SlowScout::of(&app, "hotel");
    let (one, two) = (id_of(&made(&app, json!([1]), &[])), id_of(&made(&app, json!([0]), &[])));
    scout.slow(Some("hold"));
    let add = |id: &str| desk(&app).add(&json!({"groupId": id, "cellId": LLAMA}));
    let (first, second) = std::thread::scope(|scope| {
        let first = scope.spawn(|| add(&one));
        let asked = scout.came(&format!("hold {LLAMA}"), 1, LONG);
        let second = scope.spawn(|| add(&two));
        // One that does not wait for the first asks the machine by now.
        scout.came(&format!("hold {LLAMA}"), 2, Duration::from_millis(400));
        scout.slow(None);
        assert!(asked);
        (first.join().unwrap(), second.join().unwrap())
    });
    assert_eq!(cell_ids(&first.unwrap()), [LLAMA]);
    let error = second.unwrap_err();
    assert_eq!(said(&error), ("onDemandJoinOtherGroup".to_string(), json!({"cell": LLAMA, "group": one})));
    assert_eq!(scout.words(), [format!("hold {LLAMA}")], "asked once, and not a word taken back");
}

/// Issue #771: the address of the group's machine is another machine's by now. That one refuses the ask, and its refusal is no silence of the group's
/// machine: nobody there answers for the files, so the assembly stays out, and the operator reads both names.
#[test]
fn an_assembly_joins_no_group_whose_machine_s_address_is_another_one_s() {
    let (_folder, app) = controller("address-taken");
    let scout = SlowScout::of(&app, "hotel");
    let id = id_of(&made(&app, json!([1]), &[]));
    let add = || desk(&app).add(&json!({"groupId": id, "cellId": LLAMA}));
    let other = json!({"error": "another machine answers at this address", "scoutHostId": "india"});
    scout.shelf(Shelf::Answers("421 Misdirected Request", other));
    let refused = add().unwrap_err();
    assert_eq!(said(&refused), ("driverOtherMachine".to_string(), json!({"host": "hotel", "other": "india"})));
    assert_eq!(desk(&app).held_on(LLAMA), None, "the group is as it was");
    assert_eq!(scout.words(), [format!("hold {LLAMA}")], "and nothing more is asked of the other machine");
    scout.shelf(Shelf::Takes);
    assert_eq!(cell_ids(&add().unwrap()), [LLAMA], "negative: once its own machine answers, it joins");
}

/// A word is taken back only where no group of that machine holds the assembly: whoever was late to take it back finds it taken in again.
#[test]
fn a_word_is_not_taken_back_from_under_a_group_that_holds_the_assembly() {
    let (_folder, app) = controller("held-there");
    let scout = SlowScout::of(&app, "hotel");
    let id = id_of(&made(&app, json!([1]), &[LLAMA]));
    let late = desk(&app).released("hotel", &[LLAMA.to_string()]);
    let why = format!("the on-demand group {id} of hotel holds it");
    assert_eq!(late, json!({"machine": "hotel", "copies": [{"cellId": LLAMA, "asked": false, "why": why}]}));
    assert_eq!(scout.words(), [format!("hold {LLAMA}")], "only the word it was made with");
    let elsewhere = SlowScout::of(&app, "india");
    desk(&app).released("india", &[LLAMA.to_string()]);
    assert_eq!(elsewhere.words(), [format!("let-go {LLAMA}")], "negative: another machine keeps nothing for that group");
}

/// The group's machine keeps the copies, wherever the assembly's own record points since: an assembly moved away and deleted there is let go by the
/// machine that was told to keep it.
#[test]
fn an_assembly_deleted_on_another_machine_is_let_go_by_its_group_s() {
    let (_folder, app) = controller("deleted-elsewhere");
    let (hotel, india) = (SlowScout::of(&app, "hotel"), SlowScout::of(&app, "india"));
    made(&app, json!([1]), &[LLAMA]);
    moved(&app, LLAMA, "india");
    assert!(ServerCells::of(&app).delete_slot(LLAMA));
    assert_eq!(hotel.words(), [format!("hold {LLAMA}"), format!("let-go {LLAMA}")]);
    assert_eq!(india.words(), Vec::<String>::new());
}

#[path = "waits/tests.rs"]
mod waits;

#[test]
fn a_removal_holds_only_the_assembly_while_its_files_are_released() {
    let (_folder, app) = controller("release-turn");
    let scout = SlowScout::of(&app, "hotel");
    let id = id_of(&made(&app, json!([1]), &[LLAMA]));
    scout.slow(Some("let-go"));
    std::thread::scope(|scope| {
        let left = scope.spawn(|| desk(&app).remove(&json!({"groupId": id, "cellId": LLAMA})));
        let asked = scout.came(&format!("let-go {LLAMA}"), 1, LONG);
        let turns = &app.on_demand.turns;
        let during = (turns.busy(&id), turns.busy(LLAMA));
        scout.slow(None);
        left.join().unwrap().unwrap();
        assert!(asked);
        assert_eq!(during, (false, true));
        assert!(!turns.busy(LLAMA));
    });
}
