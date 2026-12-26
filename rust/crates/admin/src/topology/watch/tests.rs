//! When a board counts as watched, and what the tick does for a model that had not said what it is as the outputs were assembled (issue #769).

use super::*;
use crate::routes::asked::Asked;
use crate::store::topology::Topology;
use crate::tests::{HandClock, StandIn, TestApp, TestFolder, put_down};
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[test]
fn a_board_is_watched_for_a_while_after_a_read() {
    let watch = BoardWatch::default();
    assert!(!watch.watched(1000.0), "negative: no read yet, no board watched");
    watch.seen(1000.0);
    assert!(watch.watched(1000.0) && watch.watched(1030.0), "within the window of the last read");
    assert!(!watch.watched(1031.0), "negative: a page closed half a minute ago watches nothing");
}

/// What a model's server answers, by its page: the status and the body. A page that is not among them gets no answer at all.
type Pages = BTreeMap<&'static str, (&'static str, Value)>;

/// A page the server does not have: it says so, and that is an answer.
const NO_PAGE: &str = "404 Not Found";

fn silent() -> Pages {
    Pages::new()
}

/// llama.cpp's server with a model that sees.
fn sees() -> Pages {
    Pages::from([
        ("/health", ("200 OK", json!({"status": "ok"}))),
        ("/props", ("200 OK", json!({"modalities": {"vision": true, "audio": false}}))),
    ])
}

/// A server that says on its health page what it does.
fn hears() -> Pages {
    let said = json!({"status": "ok", "kinds": ["asr"], "langs": ["en", "de"], "maxAudioMs": 30_000});
    Pages::from([("/health", ("200 OK", said)), ("/props", (NO_PAGE, json!({})))])
}

/// A machine whose one model runs, no board open; the model's server answers through the scout as the test says. A model beside it (`beside`) sees, and
/// always answers.
struct Served {
    _folder: TestFolder,
    app: Arc<App>,
    clock: Arc<HandClock>,
    scout: StandIn,
    pages: Arc<Mutex<Pages>>,
    /// How long a question the model leaves unanswered takes, in seconds.
    waited: Arc<AtomicU64>,
}

impl Served {
    /// A build of llama.cpp's.
    fn llama(name: &str, pages: Pages) -> Self {
        Self::of(name, Some(json!({"MODEL_FILE": "a/b.gguf"})), pages)
    }

    /// `build`: the settings the caravan keeps of it, none when no build of the board runs it.
    fn of(name: &str, build: Option<Value>, pages: Pages) -> Self {
        let folder = TestFolder::new(name);
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        put_down(app.proxies.path(), &json!({"routers": [{"id": "r0"}]}));
        let (pages, waited) = (Arc::new(Mutex::new(pages)), Arc::new(AtomicU64::new(0)));
        let (answers, takes, hands) = (Arc::clone(&pages), Arc::clone(&waited), Arc::clone(&clock));
        let scout = StandIn::serving_at_once(move |request| {
            let target = request.split_whitespace().nth(1).unwrap();
            let said = match target.strip_prefix("/api/cell/c1") {
                Some(page) => answers.lock().unwrap().get(page).cloned(),
                None => sees().remove(target.strip_prefix("/api/cell/c2").unwrap()),
            };
            if said.is_none() {
                hands.pass(takes.load(Ordering::SeqCst));
            }
            said.map_or_else(Vec::new, |(status, body)| StandIn::answer(status, "", body.to_string().as_bytes()))
        });
        if let Some(config) = build {
            app.admin.saving(|doc| Topology::of(doc).put_slot("c1", json!({"hostId": "box", "config": config})));
        }
        let served = Self { _folder: folder, app, clock, scout, pages, waited };
        served.reported(7);
        served.ticks(3);
        served
    }

    /// The machine reports its model at work in the process `pid`; the write this starts is over.
    fn reported(&self, pid: i64) {
        let listening = !self.pages.lock().unwrap().is_empty();
        self.reported_all("Box", &[("c1", "m1", json!({"port": 8080, "pid": pid, "listening": listening}))]);
    }

    /// The machine, by the name `name`, reports these models at work: the cell of each, its model and what else it says of it.
    fn reported_all(&self, name: &str, models: &[(&str, &str, Value)]) {
        let (mut nodes, mut entry) = (Vec::new(), Vec::new());
        for (cell, model, facts) in models {
            let mut node = json!({"id": cell, "running": true, "phase": "running"});
            Coerce::extend(&mut node, facts);
            nodes.push(node);
            let copies = json!([{"id": cell, "port": facts["port"], "state": "running"}]);
            entry.push(json!({"id": model, "caravan": {"state": "running", "copies": copies}}));
        }
        let host = json!({"id": "box", "name": name, "ip": "127.0.0.1"});
        let report = json!({"host": host, "agentUrl": self.scout.address(), "llamaNodes": nodes, "entryModels": entry});
        FleetReads::of(&self.app).record(&report, false).unwrap();
        assert!(self.app.cells_follow.idle(Duration::from_secs(10)), "the report's own write ends");
    }

    /// It stopped answering for longer than anything it said is remembered, and then something else changed by a person's hand.
    fn fell_silent(&self) {
        self.says(silent());
        self.clock.pass(60);
        self.written_by_a_person();
    }

    fn says(&self, pages: Pages) {
        *self.pages.lock().unwrap() = pages;
    }

    /// So many passes of the tick, 5 s apart, and what they asked the model.
    fn ticks(&self, count: usize) -> Vec<String> {
        let before = self.scout.targets().len();
        for _ in 0..count {
            self.clock.pass(5);
            self.app.admin.save_if_touched();
            BoardWatch::pass(&self.app);
        }
        self.scout.targets().split_off(before)
    }

    /// Something else changed meanwhile, by a person's hand.
    fn written_by_a_person(&self) {
        self.clock.pass(5);
        Asked::board_after_write(&self.app).unwrap();
    }

    /// What the clients' file on the disk says the model takes and does.
    fn filed(&self) -> [Value; 4] {
        let file: Value = serde_json::from_slice(&std::fs::read(self.app.proxies.path()).unwrap()).unwrap();
        ["inputs", "jobs", "languages", "maxAudioMs"].map(|fact| file["routers"][0]["outputs"][0][fact].clone())
    }

    /// The file itself: a write replaces it.
    fn inode(&self) -> u64 {
        std::fs::metadata(self.app.proxies.path()).unwrap().ino()
    }
}

/// Block a model probe after the first snapshot. A second follower must not take a newer snapshot
/// and finish first, even though the writers of the clients' file already take turns.
#[test]
fn the_outputs_turn_begins_before_models_are_asked() {
    let served = Served::llama("follow-in-order", sees());
    served.clock.pass(60);
    let pages = served.pages.lock().unwrap();
    let before = served.scout.targets().len();
    let app = Arc::clone(&served.app);
    let first = std::thread::spawn(move || RouterOutputs::follow(&app));
    let start = std::time::Instant::now();
    while served.scout.targets().len() == before {
        assert!(start.elapsed() < Duration::from_secs(10), "the first follower reached the scout");
        std::thread::sleep(Duration::from_millis(5));
    }
    let busy = matches!(served.app.outputs.following.try_lock(), Err(std::sync::TryLockError::WouldBlock));
    let standing = served.app.outputs.stand();
    drop(pages);
    first.join().unwrap();
    assert!(busy, "a later follower could read and write while the earlier one waited for a model");
    assert!(standing && served.app.outputs.following.try_lock().is_ok());
}

/// The second reader's experiment on !1279. The outputs were assembled as a model said nothing for a few seconds: what it takes went out of the clients'
/// file, and came back with the next change alone. The entry refused pictures meanwhile, for nobody could tell that their reader reads them.
#[test]
fn a_model_silent_as_a_person_changed_something_is_whole_in_the_file_once_it_answers() {
    let command = json!({"RUNNER": "custom", "COMMAND": "serve $PORT", "HEALTH_PATH": "/health"});
    let heard = [Value::Null, json!(["asr"]), json!(["en", "de"]), json!(30_000)];
    let cases = [
        (
            "llama",
            Some(json!({"MODEL_FILE": "a/b.gguf"})),
            sees(),
            [json!(["text", "image"]), json!(["llm"]), Value::Null, Value::Null],
        ),
        ("command", Some(command), hears(), heard.clone()),
        ("no-build", None, hears(), heard),
    ];
    for (case, build, pages, whole) in cases {
        let served = Served::of(&format!("watch-silent-{case}"), build, pages.clone());
        assert_eq!(served.filed(), whole, "{case}");
        served.fell_silent();
        let lacking = served.filed();
        assert_ne!(lacking, whole, "{case}: the condition of the experiment: it said nothing, and the file says nothing of it");
        let file = served.inode();
        assert_ne!(served.ticks(3), [""; 0], "{case}: it is asked again");
        assert_eq!((served.filed(), served.inode()), (lacking, file), "{case}: silent still, and nothing is written meanwhile");
        served.says(pages);
        served.ticks(1);
        assert_eq!(served.filed(), whole, "{case}: the first tick after its answer");
        served.ticks(1);
        assert_eq!(served.ticks(3), [""; 0], "{case}: and then it is let be");
        assert!(!served.app.board_watch.watched(served.app.now()), "{case}: and nobody looked at the board");
    }
}

/// A model got ready, and nothing of what the outputs are made of changed with it.
#[test]
fn a_model_that_was_loading_is_whole_in_the_file_once_it_is_ready() {
    let loads = json!({"error": {"code": 503, "message": "Loading model", "type": "unavailable_error"}});
    let served = Served::llama("watch-loading", Pages::from([("/health", ("503 Service Unavailable", loads))]));
    assert_eq!(served.filed()[0], Value::Null);
    served.says(sees());
    served.ticks(1);
    assert_eq!(served.filed()[0], json!(["text", "image"]));
}

/// One question it left unanswered, or answered with a fault of the moment, well as it was: either was taken for "says none", and stood for a minute.
#[test]
fn a_model_well_but_silent_to_one_question_is_asked_that_again_by_the_next_tick() {
    let fault =
        ("500 Internal Server Error", json!({"error": {"code": 500, "message": "a slot is busy", "type": "server_error"}}));
    for (case, props) in [("no-answer", None), ("fault", Some(fault))] {
        let mut pages = Pages::from([("/health", sees()["/health"].clone())]);
        pages.extend(props.map(|said| ("/props", said)));
        let served = Served::llama(&format!("watch-half-silent-{case}"), pages);
        assert_eq!(served.filed()[0], Value::Null, "{case}");
        served.says(sees());
        served.ticks(1);
        assert_eq!(served.filed()[0], json!(["text", "image"]), "{case}");
    }
    let mut loads = hears();
    loads.insert("/health", ("200 OK", json!({"status": "loading", "model": "m1"})));
    let served = Served::of("watch-half-silent-no-build", None, loads);
    assert_eq!(served.filed()[2], Value::Null, "it said its name, and not what it does");
    served.says(hears());
    served.ticks(1);
    assert_eq!(served.filed()[2], json!(["en", "de"]));
}

/// A model that hangs holds each question open at a scout older than 2.83.0, five files of it, until it answers. Asked by every pass of the tick it took all
/// the files the scout may open in 20 minutes, and the whole machine went silent.
#[test]
fn a_model_that_hangs_for_an_hour_is_asked_a_dozen_times() {
    let served = Served::llama("watch-hour", sees());
    let before = served.scout.targets().len();
    served.fell_silent();
    let asked_at: Vec<usize> = (1..=720).filter(|_| !served.ticks(1).is_empty()).map(|pass| pass * 5).collect();
    assert_eq!(asked_at, [5, 10, 20, 40, 80, 160, 320, 640, 1280, 2180, 3080], "seconds after the change");
    assert_eq!(served.scout.targets().len() - before, 12, "one question each, the change's own among them");
    served.reported_all("Another name", &[("c1", "m1", json!({"port": 8080, "pid": 7, "listening": false}))]);
    assert_ne!(
        served.ticks(1),
        [""; 0],
        "its machine's report changed in the middle of a pause: asked by the first pass after it"
    );
    assert_eq!(served.ticks(1), [""; 0], "the condition: a pause again");
    served.reported(8);
    assert!((0..2).all(|_| !served.ticks(1).is_empty()), "started anew: its silence is another one, and so are its pauses");
}

/// Silent for 12 s from a person's change, whenever the tick comes: its words are back within 10 s of its answer. A question it leaves unanswered takes a
/// while, and the pause counted to its end alone went on to a pass 14 s after the answer.
#[test]
fn a_model_silent_for_a_moment_is_whole_in_the_file_within_ten_seconds_of_its_answer() {
    let whole = json!(["text", "image"]);
    for first in 1..=5 {
        let served = Served::llama(&format!("watch-moment-{first}"), sees());
        served.fell_silent();
        served.waited.store(2, Ordering::SeqCst);
        let changed = served.app.now();
        let since = |served: &Served| served.app.now() - changed;
        served.clock.pass(first);
        // A question that begins later than this is not over by the 12th second: it is answered.
        while since(&served) <= 10.0 {
            BoardWatch::pass(&served.app);
            served.clock.pass(5);
        }
        assert_eq!(served.filed()[0], Value::Null, "first pass after {first} s: the condition, silent for 12 s");
        served.says(sees());
        BoardWatch::pass(&served.app);
        while served.filed()[0] != whole && since(&served) < 60.0 {
            served.clock.pass(5);
            BoardWatch::pass(&served.app);
        }
        assert!(since(&served) <= 22.0, "first pass after {first} s: its words came {} s after the change", since(&served));
    }
}

/// Of two models one is silent, and the one after it answers: it is the silent one's word that is awaited. What the other said is remembered for a minute,
/// however often the outputs are assembled meanwhile.
#[test]
fn a_silent_model_is_asked_again_though_the_one_after_it_answered() {
    let served = Served::llama("watch-two", sees());
    let build = json!({"hostId": "box", "config": {"MODEL_FILE": "a/c.gguf"}});
    served.app.admin.saving(|doc| Topology::of(doc).put_slot("c2", build));
    let up = |port: i64| json!({"port": port, "pid": port, "listening": true});
    served.reported_all("Box", &[("c1", "m1", up(8080)), ("c2", "m2", up(8081))]);
    served.ticks(3);
    let inputs = |served: &Served| {
        let file: Value = serde_json::from_slice(&std::fs::read(served.app.proxies.path()).unwrap()).unwrap();
        [0, 1].map(|at| file["routers"][0]["outputs"][at]["inputs"].clone())
    };
    let whole = json!(["text", "image"]);
    assert_eq!(inputs(&served), [whole.clone(), whole.clone()]);
    served.fell_silent();
    assert_eq!(inputs(&served), [Value::Null, whole.clone()]);
    let asked = served.ticks(11);
    let of = |page: &str| asked.iter().filter(|target| *target == page).count();
    assert_eq!(of("/api/cell/c1/health"), 4, "asked at 5, 10, 20 and 40 s: {asked:?}");
    assert_eq!(of("/api/cell/c2/props"), 0, "what it said a minute ago stands: {asked:?}");
    served.says(sees());
    served.ticks(5);
    assert_eq!(inputs(&served), [whole.clone(), whole]);
    assert!(!served.app.outputs.unsaid(f64::MAX), "and then nobody's word is awaited");
}

/// A build started anew on another model within the minute the words of the one before are remembered: they are not this one's, and at rest nobody would
/// ask again.
#[test]
fn a_build_started_on_another_model_says_for_itself_what_it_takes() {
    let served = Served::llama("watch-another-model", sees());
    assert_eq!(served.filed()[0], json!(["text", "image"]));
    let mut reads = sees();
    reads.insert("/props", ("200 OK", json!({"modalities": {"vision": false, "audio": false}})));
    served.says(reads);
    served.reported(8);
    served.ticks(3);
    assert_eq!(served.filed()[0], json!(["text"]));
    assert_eq!(served.ticks(3), [""; 0], "and nobody is asked again");
}

/// At rest the tick writes nothing and asks nobody, whatever the models said: that they take pictures, that they say none of it, or nothing at all of one
/// that has no page to be asked at.
#[test]
fn a_tick_asks_nobody_once_each_model_has_said_what_it_is() {
    let says_none = |status| Pages::from([("/health", sees()["/health"].clone()), ("/props", (status, json!({})))]);
    let no_page = json!({"RUNNER": "custom", "COMMAND": "serve $PORT"});
    let cases = [
        ("sees", Some(json!({"MODEL_FILE": "a/b.gguf"})), sees()),
        ("says-none", Some(json!({"MODEL_FILE": "a/b.gguf"})), says_none(NO_PAGE)),
        ("has-no-props", Some(json!({"MODEL_FILE": "a/b.gguf"})), says_none("501 Not Implemented")),
        ("command", Some(json!({"RUNNER": "custom", "COMMAND": "serve $PORT", "HEALTH_PATH": "/health"})), hears()),
        ("no-page", Some(no_page), silent()),
        ("no-build", None, hears()),
    ];
    for (case, build, pages) in cases {
        let served = Served::of(&format!("watch-rest-{case}"), build, pages);
        let file = served.inode();
        // Longer than anything a model said is remembered.
        assert_eq!(served.ticks(20), [""; 0], "{case}");
        assert!(!served.app.outputs.unsaid(f64::MAX), "{case}: and no word of it is awaited");
        assert_eq!(served.inode(), file, "{case}: nothing is written");
        served.written_by_a_person();
        served.ticks(2);
        assert_eq!(served.ticks(3), [""; 0], "{case}: nor after a change made while it answers, once that is followed");
    }
}
