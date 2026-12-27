//! A program ends in the middle of a check of the nominations, and the next one takes its place (#790). After an update the check goes on with the task it stopped at,
//! after a fall it does not. The old program is gone with all its threads: the next one knows what the files held at that moment, and what the machine says.

use super::*;
use crate::domain::engine_ids::EngineIds;
use crate::models::model_list::ModelList;
use crate::nominations::{Book, Builds, checks::Checks};
use crate::tests::InTheWay;
use std::path::{Path, PathBuf};

/// How a program ends.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// For the release that comes in its place.
    Update,
    /// It falls.
    Fall,
}

impl Page {
    const TASKS: [&'static str; 3] = ["Print a tree", "Name a bird", "Count the stones"];

    /// A check of three tasks on NEXT, whose build has two passes, with three: by the button at noon, or by the night's own turn at three.
    pub(super) fn three_tasks(name: &str, nightly: bool) -> Self {
        let page = Self::holding(name);
        let who = page.set_up_variant(NEXT, "Two spruces in a forest");
        page.orders(&who, &[ON, NEXT, LONE], nightly);
        page
    }

    /// A check of the three tasks begins on participant `who`. The builds of `others` have their marks already: the night asks whoever has none.
    pub(super) fn orders(&self, who: &Value, others: &[&str], nightly: bool) {
        let app = &self.stand.app;
        self.next_hour(if nightly { 3 } else { 12 });
        let builds = Builds::snapshot(app);
        Book::edit(&app.nominations, |book| {
            book["tasks"] = json!({});
            for (at, text) in Self::TASKS.iter().enumerate() {
                let id = format!("t{at}");
                book["tasks"][&id] = json!({"id": id, "nomination": "code", "text": text, "answer": "cedar"});
                for cell in others {
                    let other = builds[cell]["id"].as_str().unwrap();
                    book["results"][other][&id] = json!({"mark": "yes", "seconds": 1.0});
                }
            }
            Ok(Value::Null)
        })
        .unwrap();
        let revision = Book::read(&app.nominations).unwrap()["revision"].clone();
        let order = if nightly {
            json!({"action": "night", "enabled": true})
        } else {
            json!({"action": "start", "revision": revision, "participants": [who], "nominations": ["code"], "when": "now"})
        };
        Checks::command(app, &order, "guest").unwrap();
    }

    /// The same as its first answer has its mark, and the second task is being asked.
    pub(super) fn in_the_second_task(name: &str, nightly: bool) -> Self {
        let page = Self::three_tasks(name, nightly);
        page.brought(NEXT, " x3");
        page.until_done(1);
        assert_eq!(page.hands(), [format!("stop {ON}"), format!("start {NEXT} x3")]);
        page
    }

    /// Build `cell` goes by the own line of an engine ID, whose engine is in no catalog.
    fn on_an_engine_of_no_catalog(&self, cell: &str) {
        let app = &self.stand.app;
        let line = json!({"engine": "example-server", "version": {"kind": "exact", "value": "v1"},
            "launch": {"command": "{home}/run --port {port} --model {model}", "health": "/health"}});
        app.admin.saving(|doc| {
            let id = EngineIds::put(doc, &app.runners, &line).unwrap()["engineId"]["number"].clone();
            let slot = &mut doc["topology"]["serverSlots"][cell];
            slot["engineId"] = id;
            slot["config"]["RUNNER"] = json!("example-server");
            slot["config"]["ENV"] = json!("CUDA_VISIBLE_DEVICES=0");
            // Another line is another run, and nobody makes room beside one whose memory is not known: it is measured anew.
            slot.as_object_mut().unwrap().remove("lastRun").unwrap();
            let file = app.models_dir().join(slot["config"]["MODEL_FILE"].as_str().unwrap());
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"GGUF").unwrap();
        });
        self.stand.measure(cell, 8_192, 4_096);
        self.has_its_door();
        self.heard();
        ModelList::of(app).rows();
    }

    /// A second of the controller, the checks before the switch as in its own watch.
    fn turn(&self) {
        Checks::tick(&self.stand.app);
        self.second();
    }

    /// The check asks for `cell` with `passes`, the switch starts it, and its machine says that it runs. The worker of a check goes by the wall clock.
    pub(super) fn brought(&self, cell: &str, passes: &str) {
        self.turn();
        let start = format!("start {cell}{passes}");
        let there = || self.hands().last() == Some(&start);
        Self::soon("the check asks for it", || there() || self.stand.app.on_demand.wishes.ready(cell, self.now()) == Ok(false));
        self.until("the switch starts it", |_| there());
        self.machine.runs(&[cell]);
        self.stand.ready();
        self.heard();
    }

    /// The check goes on to its `count`th task. A pass is good for one mark: its word on who waits lives for three seconds, and so long is the pause after an answer.
    pub(super) fn until_done(&self, count: u64) {
        for _ in 0..20 {
            for _ in 0..60 {
                if self.progress()["done"] == count {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            self.heard();
            self.turn();
        }
        panic!("not {count} tasks: {} {:?}", self.progress(), self.hands());
    }

    /// The check is over as `state` says, and the model that was there before it is back on its card.
    pub(super) fn until_returned(&self, state: &str) {
        self.brought(ON, "");
        self.second();
        Self::soon("the check is over", || self.progress()["state"] == state && self.progress()["cards"].is_null());
    }

    /// The check that was handed over stays as it is until its machine has reported, and the page says that it goes on soon. A worker that did not wait for that would
    /// be past it within this half a second.
    fn waits_for_its_machine(&self) {
        for _ in 0..10 {
            assert_eq!((&self.progress()["state"], self.stand.app.checks.is_resuming()), (&json!("running"), true));
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The time of day comes to `hour`:`minute`, and nobody is heard meanwhile.
    fn clock_to(&self, hour: u32, minute: u32) {
        let now = os::LocalTime::of(self.now() as i64).unwrap();
        let (at, to) = (now.hour * 3600 + now.minute * 60 + now.second, hour * 3600 + minute * 60);
        self.stand.pass(u64::from((86_400 + to - at) % 86_400));
    }

    /// The seconds go by till seven in the morning, and the machine is heard in each: a silent one is given no model back. Not a second more: the one from before is
    /// started then, and this machine names it only once the test says that it runs.
    fn until_seven(&self) {
        while os::LocalTime::of(self.now() as i64).unwrap().hour < 7 {
            self.heard();
            self.second();
        }
    }

    /// The questions the machine has heard since the first `count` of them, without what each is asked to end with.
    fn questions(&self, count: usize) -> Vec<String> {
        let asked = self.machine.asked().split_off(count);
        asked.iter().map(|(_, said)| said.as_str().unwrap().strip_suffix(Machine::REQUEST).unwrap().to_owned()).collect()
    }

    fn book_file(&self) -> PathBuf {
        self.stand.app.paths.admin_state_file.with_file_name("nominations.json")
    }

    pub(super) fn written(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.book_file()).unwrap()).unwrap()
    }

    /// The files as they are now. One on its way to its name may have it before its turn comes, and is gone under the other.
    fn copied(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let from = entry.unwrap().path();
            let to = to.join(from.file_name().unwrap());
            if from.is_dir() {
                Self::copied(&from, &to);
            } else if let Err(error) = std::fs::copy(&from, &to) {
                assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{from:?}");
            }
        }
    }

    /// The program that comes after this one ended by `end`, over the files as they were at that moment. Its machine goes on with what it runs, and has not
    /// reported to the new one yet.
    fn left(self, end: End) -> Self {
        let Self { stand: Stand { _folder: old, app, clock, hands }, machine, scout, says, health_takes, .. } = self;
        let name = old.path.file_name().unwrap().to_str().unwrap();
        let folder = TestFolder::new(&format!("{name}-next"));
        app.admin.save().unwrap();
        let ends = || Self::copied(&old.path, &folder.path);
        match end {
            End::Update => Checks::handing_over(&app, ends),
            End::Fall => ends(),
        }
        Book::edit(&app.nominations, |book| {
            book["check"] = Value::Null;
            Ok(Value::Null)
        })
        .unwrap();
        Self::soon("the threads of the old program ended", || {
            [ON, NEXT, LONE].iter().for_each(|cell| app.on_demand.wishes.end(cell));
            Arc::strong_count(&app) == 1
        });
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        assert!(GroupView::all(&app).iter().all(|view| view.reported_at.is_none()));
        Self {
            stand: Stand { _folder: folder, app, clock, hands },
            machine,
            scout,
            says,
            answers: Mutex::default(),
            health_takes,
        }
    }

    /// The same as it starts to watch its groups.
    fn next(self, end: End) -> Self {
        let page = self.left(end);
        Checks::recover(&page.stand.app);
        page
    }
}

/// Points 1–3 and 6: nobody presses anything, the marks that are ready stay, the task that was under way is asked first, and the model from before the check comes back
/// once. Until the machine reports, the new program asks nothing of anybody.
#[test]
fn a_check_goes_on_after_an_update_with_the_task_it_stopped_at() {
    for nightly in [false, true] {
        let page = Page::in_the_second_task(&format!("handed-{nightly}"), nightly);
        let number = page.progress()["number"].clone();
        let page = page.next(End::Update);
        let asked = page.machine.asked().len();
        for _ in 0..5 {
            page.turn();
        }
        page.waits_for_its_machine();
        let told = page.progress();
        assert_eq!((&told["state"], &told["done"], &told["total"]), (&json!("running"), &json!(1), &json!(3)), "{nightly}");
        assert_eq!((page.machine.asked().len(), page.hands().len()), (asked, 2), "{nightly}: nothing before the first report");
        page.heard();
        page.until_done(3);
        page.until_returned("done");
        assert_eq!(page.progress()["number"], number, "{nightly}: the same check");
        let questions = page.questions(asked);
        assert_eq!(questions.first().map(String::as_str), Some(Page::TASKS[1]), "{nightly}");
        assert!(!questions.iter().any(|said| said == Page::TASKS[0]), "{nightly}: a task that has its mark is not asked again");
        let there_and_back = [format!("stop {ON}"), format!("start {NEXT} x3"), format!("stop {NEXT}"), format!("start {ON}")];
        assert_eq!(page.hands(), there_and_back, "{nightly}: the check kept its model, and the one from before came back once");
        let marks = page.written()["book"]["results"].clone();
        let whole = |of: &Value| of.as_object().is_some_and(|of| of.len() == 3 && of.values().all(|mark| mark["mark"] == "yes"));
        assert!(marks.as_object().unwrap().values().all(whole), "{nightly}: {marks}");
    }
}

/// Point 4: the night is over at seven for the program that took the check over as well, and the rest waits for the next one.
#[test]
fn a_check_handed_over_at_night_stops_at_seven_and_goes_on_the_next_night() {
    let page = Page::in_the_second_task("handed-till-seven", true);
    page.clock_to(6, 59);
    let page = page.next(End::Update);
    page.heard();
    // The third question has no answer till seven.
    page.machine.hold_task(Page::TASKS[2]);
    page.until_done(2);
    page.until_seven();
    page.until_returned("scheduled");
    page.machine.go();
    let asked = page.machine.asked().len();
    let hands = page.hands();
    assert_eq!(hands.iter().filter(|said| **said == format!("start {ON}")).count(), 1, "{hands:?}");
    page.next_hour(12);
    (0..5).for_each(|_| page.turn());
    assert_eq!((page.machine.asked().len(), page.hands().len()), (asked, hands.len()), "nothing by day");
    page.next_hour(2);
    page.brought(NEXT, " x3");
    page.until_done(1);
    assert!(page.questions(asked).iter().all(|said| said == Page::TASKS[2]), "{:?}", page.questions(asked));
    page.until_returned("done");
}

/// The update came a minute before seven, and the machine reported after it: nothing is asked any more, and the model from before comes back.
#[test]
fn a_check_handed_over_as_its_night_ends_only_gives_the_card_back() {
    let page = Page::in_the_second_task("handed-at-seven", true);
    page.clock_to(6, 59);
    let page = page.next(End::Update);
    let asked = page.machine.asked().len();
    page.turn();
    page.clock_to(7, 1);
    page.waits_for_its_machine();
    page.heard();
    page.until_returned("scheduled");
    assert_eq!(page.machine.asked().len(), asked);
    assert_eq!(page.hands()[2..], [format!("stop {NEXT}"), format!("start {ON}")]);
}

/// Somebody presses «Stop» while the new program waits for its machine.
#[test]
fn a_check_handed_over_is_stopped_before_its_machine_reports() {
    let page = Page::in_the_second_task("handed-and-stopped", false).next(End::Update);
    let asked = page.machine.asked().len();
    page.turn();
    Checks::command(&page.stand.app, &json!({"action": "stop", "number": page.progress()["number"]}), "guest").unwrap();
    page.turn();
    assert_eq!(page.progress()["state"], "stopping");
    page.heard();
    page.until_returned("stopped");
    assert_eq!(page.machine.asked().len(), asked);
}

/// Point 5: the caravan itself starts at night. The night begins with the first report of the machine, and is not used up before it.
#[test]
fn a_night_waits_for_the_first_report_of_its_machine() {
    let page = Page::three_tasks("night-begins", true).next(End::Fall);
    (0..5).for_each(|_| page.turn());
    assert_eq!((page.hands(), &page.progress()["lastNight"]), (vec![], &Value::Null));
    page.heard();
    page.brought(NEXT, " x3");
    page.until_done(3);
    page.until_returned("done");
}

/// The same with a machine that is silent for longer than the caravan waits for a first word: its tasks are asked in the same night, once it is heard.
#[test]
fn a_night_goes_on_with_a_machine_that_was_silent() {
    let page = Page::three_tasks("night-silent", true).next(End::Fall);
    page.stand.pass(1_200);
    (0..5).for_each(|_| page.turn());
    assert!(GroupView::all(&page.stand.app)[0].silent());
    assert_eq!((page.hands(), page.machine.asked().len()), (vec![], 0));
    page.heard();
    page.brought(NEXT, " x3");
    page.until_done(3);
    page.until_returned("done");
}

/// Points 2 and 5 where the list of the models matters: of an engine in no catalog it alone says whether a model takes text, and a program that has just started has not
/// read it yet. The night does not find nothing to ask, and the check that was handed over passes no task over.
#[test]
fn a_check_waits_for_the_list_of_the_models() {
    for (name, end) in [("list-night", End::Fall), ("list-handed", End::Update)] {
        let page = Page::holding(name);
        let app = &page.stand.app;
        page.on_an_engine_of_no_catalog(NEXT);
        let who = Builds::snapshot(app)[NEXT].clone();
        assert_eq!(who["auto"], true);
        page.orders(&who["id"], &[ON, LONE], true);
        if end == End::Update {
            page.brought(NEXT, "");
            page.until_done(1);
        }
        let page = page.next(end);
        assert_eq!(Builds::snapshot(&page.stand.app)[NEXT]["auto"], false, "nobody has read the list yet");
        page.heard();
        if end == End::Fall {
            page.brought(NEXT, "");
        }
        page.until_done(3);
        page.until_returned("done");
        assert_eq!(page.progress()["skipped"], 0);
    }
}

/// Point 7: after a fall the check behaves as before. The model comes back to its card, and nothing goes on: not by day, and not this night.
#[test]
fn a_check_whose_program_fell_does_not_go_on() {
    for nightly in [false, true] {
        let page = Page::in_the_second_task(&format!("fallen-{nightly}"), nightly).next(End::Fall);
        let asked = page.machine.asked().len();
        page.heard();
        page.until_returned("restarted");
        page.next_hour(if nightly { 6 } else { 2 });
        (0..5).for_each(|_| page.turn());
        assert_eq!((&page.progress()["state"], page.machine.asked().len()), (&json!("restarted"), asked), "{nightly}");
        assert!(page.progress()["queue"].is_null());
    }
}

/// Point 7 again: the program that took a check over fell over it. The sign was for that one alone, and the next does not begin the same check a third time.
#[test]
fn a_sign_is_for_one_program() {
    let page = Page::in_the_second_task("handed-once", true).left(End::Update);
    assert_eq!(page.written()["book"]["check"]["handed"], page.progress()["number"], "the sign is in the file");
    Checks::recover(&page.stand.app);
    assert!(page.written()["book"]["check"].get("handed").is_none(), "and is gone before anything is asked");
    let page = page.next(End::Fall);
    assert_eq!(page.progress()["state"], "restarted");
    page.heard();
    page.until_returned("restarted");
}

/// Two updates one after another: the second came before the machine had reported to the first.
#[test]
fn a_check_goes_on_after_two_updates_in_a_row() {
    let page = Page::in_the_second_task("handed-twice", false).next(End::Update);
    page.turn();
    let page = page.next(End::Update);
    page.heard();
    page.until_done(3);
    page.until_returned("done");
    assert_eq!(page.hands().len(), 4, "{:?}", page.hands());
}

/// What the sign says of a check that it is not of, and of one that was over by then: nothing. So does a file of the release before, which has none.
#[test]
fn a_sign_of_another_check_says_nothing() {
    let page = Page::new("handed-other");
    let app = &page.stand.app;
    let after = |check: Value| {
        Book::edit(&app.nominations, |book| {
            book["check"] = check;
            Ok(Value::Null)
        })
        .unwrap();
        Checks::recover(app);
        let left = page.progress();
        assert!(left.get("handed").is_none());
        (left["state"].as_str().unwrap().to_owned(), left["queue"].is_null())
    };
    let queue = json!([["p", "t", ON]]);
    let at_work = |handed: Value| {
        let mut run = json!({"state": "running", "number": 5, "queue": queue, "done": 0});
        if !handed.is_null() {
            run["handed"] = handed;
        }
        run
    };
    assert_eq!(after(at_work(json!(5))), ("running".into(), false));
    for other in [Value::Null, json!(4), json!(true), json!("5")] {
        assert_eq!(after(at_work(other.clone())), ("restarted".into(), true), "{other}");
    }
    assert_eq!(after(json!({"state": "done", "number": 5, "handed": 5})), ("done".into(), true));
    // Nothing is left for the next program where nothing is at work.
    Checks::handing_over(app, || ());
    assert!(page.progress().get("handed").is_none());
}

/// The disk is full as the new program starts, and the sign cannot be taken off the file. Nothing is asked until it can.
#[test]
fn a_sign_that_the_disk_keeps_starts_nothing() {
    let page = Page::in_the_second_task("handed-full-disk", false).left(End::Update);
    let asked = page.machine.asked().len();
    let full = InTheWay::of(&page.book_file());
    Checks::recover(&page.stand.app);
    page.heard();
    (0..5).for_each(|_| page.turn());
    assert!(page.written()["book"]["check"]["handed"].is_u64());
    assert_eq!(page.machine.asked().len(), asked);
    drop(full);
    page.brought(NEXT, " x3");
    page.until_done(3);
    assert!(page.written()["book"]["check"].get("handed").is_none());
    page.until_returned("done");
}

/// Point 6: the update came in the middle of a change of models. Whatever the machine was doing, no start is asked while another model has the card, and the
/// one from before the check comes back once.
#[test]
fn an_update_in_the_middle_of_a_swap_leaves_one_model_on_the_card() {
    // The model from before is stopped, and the one to check not started yet.
    let page = Page::three_tasks("handed-between", false);
    page.asks();
    page.until("the card is let go", |page| page.hands() == [format!("stop {ON}")]);
    let page = page.next(End::Update);
    page.goes_through();
    // The one to check loads.
    let page = Page::three_tasks("handed-loading", false);
    page.asks();
    page.until("three passes are asked for", |page| page.hands().last() == Some(&format!("start {NEXT} x3")));
    page.machine.loads(NEXT);
    let page = page.next(End::Update);
    page.goes_through();
    // The one checked is stopped, and the one from before loads.
    let page = Page::in_the_second_task("handed-returning", false);
    page.until_done(3);
    Page::soon("the check asks for the model from before", || page.stand.app.on_demand.wishes.as_saved().contains(ON));
    page.until("it is started", |page| page.hands().last() == Some(&format!("start {ON}")));
    page.machine.loads(ON);
    let asked = page.machine.asked().len();
    let page = page.next(End::Update);
    page.heard();
    (0..5).for_each(|_| page.turn());
    page.until_returned("done");
    assert_eq!((page.machine.asked().len(), page.hands().len()), (asked, 4), "{:?}", page.hands());
}

/// Point 6: the switch may hear the machine before the new program knows which model its check was at. The one on the card stays there, for nobody but a person who
/// waits: an answer to a client goes before a check as ever.
#[test]
fn the_model_of_a_check_stays_until_the_new_program_names_it() {
    let page = Page::in_the_second_task("handed-kept", false).next(End::Update);
    let hands = page.hands();
    page.heard();
    page.seconds(5);
    assert_eq!(page.hands(), hands);
    let live = page.ask(LONE, "Read a leaf");
    page.swapped_to(LONE);
    assert_eq!(page.hands()[hands.len()..], [format!("stop {NEXT}"), format!("start {LONE}")]);
    page.heard();
    page.until("the client has its answer", |page| page.state(&live) == "done");
}

impl Machine {
    /// Its next report names this cell alone, still loading.
    fn loads(&self, cell: &str) {
        let pid = self.next_pid.fetch_add(1, Ordering::SeqCst);
        *self.nodes.lock().unwrap() = vec![json!({"id": cell, "running": true, "phase": "running", "loading": true, "pid": pid})];
    }
}

impl Page {
    /// The worker of the check asks for its first model.
    pub(super) fn asks(&self) {
        self.turn();
        Self::soon("the check asks for its model", || self.stand.app.on_demand.wishes.ready(NEXT, self.now()) == Ok(false));
    }

    /// The check goes on to its end from wherever the change of models was, and the card had one model at a time.
    fn goes_through(self) {
        self.heard();
        (0..3).for_each(|_| self.turn());
        self.brought(NEXT, " x3");
        self.until_done(3);
        self.until_returned("done");
        let there_and_back = [format!("stop {ON}"), format!("start {NEXT} x3"), format!("stop {NEXT}"), format!("start {ON}")];
        assert_eq!(self.hands(), there_and_back);
    }
}
