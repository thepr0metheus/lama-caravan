//! The clients' file does not read (issue #769). The proxy goes by the marks in it, so while it does not take them a group stops and starts nobody; and
//! once it reads they are written by nobody's help: no board is open here, and no report comes after the repair.

use super::reading::{Run, WAITS};
use super::*;
use crate::tests::{SilentFolder, StandIn};
use crate::topology::RouterOutputs;
use crate::topology::watch::BoardWatch;
use rules::OnDemandState;
use std::time::Duration;

/// The test's hands on the machine, and the switch's own on the clients' file.
struct Writing<'stand>(&'stand Stand);

impl CardHands for Writing<'_> {
    fn stop(&self, host: &str, cell: &str) -> StopAsked {
        self.0.hands.stop(host, cell)
    }
    fn can_start(&self, cell: &str, card: u32) -> FilesSay {
        self.0.hands.can_start(cell, card)
    }
    fn start(&self, cell: &str) -> Result<(), rules::AppError> {
        self.0.hands.start(cell)
    }
    fn start_passes(&self, cell: &str, other: &OtherPasses) -> Result<(), rules::AppError> {
        self.0.hands.start_passes(cell, other)
    }
    fn readiness(&self, host: &str, cell: &str) -> Readiness {
        self.0.hands.readiness(host, cell)
    }
    fn publish(&self) {
        RouterOutputs::follow(&self.0.app);
    }
    fn report(&self, host: &str) {
        self.0.hands.report(host);
    }
}

impl Stand {
    /// The machine reports `runs` and the models its entry serves; the write this starts is over.
    fn hears(&self, runs: &[Run], free_mib: i64) {
        self.hears_of(runs, free_mib, "http://127.0.0.1:8092", "");
    }

    /// The same of a machine whose scout is at `scout`, itself at `ip`: with neither it is not asked what its models are.
    fn hears_of(&self, runs: &[Run], free_mib: i64, scout: &str, ip: &str) {
        let model = |cell: &str, name: &str| {
            let state = if runs.iter().any(|run| run.0 == cell) { "running" } else { "stopped" };
            json!({"id": name, "caravan": {"state": state, "copies": []}})
        };
        let mut said = self.said(runs, free_mib, 0, 40.0);
        said["agentUrl"] = json!(scout);
        said["host"]["ip"] = json!(ip);
        said["entryModels"] = json!([model(ON, "sierra-a"), model(NEXT, "sierra-b")]);
        FleetReads::of(&self.app).record(&said, false).unwrap();
        assert!(self.app.cells_follow.idle(Duration::from_secs(10)), "the report's own write ends");
    }

    /// So many seconds of a controller with no board open, by the proxy's word of each: the groups' pass, then the look at what the file is owed.
    fn runs(&self, count: u64, said: &[(&str, Option<f64>, usize, Option<f64>)]) {
        for _ in 0..count {
            self.pass(1);
            self.proxy(said);
            self.passes();
        }
    }

    fn passes(&self) {
        OnDemandSwitch::with_hands(&self.app, Box::new(Writing(self))).tick();
        RouterOutputs::make_good(&self.app);
    }

    /// What the clients' file says now of ON and of NEXT, from the disk.
    fn rows(&self) -> [Value; 2] {
        let file: Value = serde_json::from_slice(&std::fs::read(self.app.proxies.path()).unwrap()).unwrap();
        let outputs: Vec<Value> =
            file["routers"].as_array().unwrap().iter().flat_map(|router| router["outputs"].as_array().unwrap().clone()).collect();
        ["sierra-a", "sierra-b"].map(|name| outputs.iter().find(|out| out["upstreamModel"] == name).unwrap().clone())
    }

    /// Their marks.
    fn filed(&self) -> [Value; 2] {
        self.rows().map(|row| row["onDemand"]["state"].clone())
    }

    /// A hand leaves the clients' file with a comma too many; the text of before.
    fn breaks(&self) -> Vec<u8> {
        let whole = std::fs::read(self.app.proxies.path()).unwrap();
        self.files(br#"{"routes": [],}"#);
        whole
    }

    fn files(&self, text: &[u8]) {
        let path = self.app.proxies.path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// ON serves on the card, NEXT waits off it, and the file says so.
    fn serving(name: &str) -> Self {
        let stand = Self::measured_pair(name, 1_000.0);
        stand.hears(&[Run(ON, 70, 100, Some(90))], 1_000);
        stand.runs(2, &[]);
        assert_eq!(stand.filed(), ["open", "held"]);
        stand
    }
}

/// The report pulled after a stop can have the same whole second as the switch's last start.
/// No board refresh or tick may be needed between the answer and the next request.
#[test]
fn a_confirmed_manual_stop_holds_the_next_request_before_it_answers() {
    for (ok, reported) in [(false, false), (true, true), (true, false)] {
        let stand = Stand::serving(&format!("hand-stop-{ok}-{reported}"));
        let mut state = stand.said(&[], 30_000, 0, 10.0);
        state["controllerUrl"] = json!("http://controller.test");
        state["entryModels"] =
            json!(["sierra-a", "sierra-b"].map(|name| json!({"id":name,"caravan":{"state":"stopped","copies":[]}})));
        let scout = StandIn::serving_at_once(move |request| {
            let answer = match request.split_whitespace().nth(1) {
                Some("/api/pairing") => json!({"hostId":"hotel"}),
                Some("/api/llama-node/stop") => json!({"ok":ok}),
                Some("/api/state") if reported => state.clone(),
                _ => json!({}),
            };
            StandIn::answer("200 OK", "", answer.to_string().as_bytes())
        });
        stand.hears_of(&[Run(ON, 70, 100, Some(90))], 1_000, scout.address(), "");
        let group = GroupView::all(&stand.app)[0].group.id.clone();
        if reported {
            stand.app.on_demand.swaps().get_mut(&group).unwrap().settled_at = stand.clock.epoch();
        }
        assert_eq!(stand.mark(ON), OnDemandState::Open);
        let reply = crate::fleet::cell_ops::CellOps::of(&stand.app).action(&json!({"cellId":ON,"action":"stop"})).unwrap();
        assert_eq!(reply["ok"], ok);
        let expected = if ok { "held" } else { "open" };
        assert_eq!(stand.filed(), [expected, "held"], "immediately after the stop");
        assert!(stand.app.cells_follow.idle(Duration::from_secs(10)));
        assert_eq!(stand.filed(), [expected, "held"], "the report must not undo the mark");
    }
}

/// The experiment on !1279: the group took the model off the card and started the next one, and the proxy, by the marks of before, sent the requests on
/// to the first and kept those of the second waiting.
#[test]
fn a_group_stops_and_starts_nobody_while_the_file_does_not_take_its_marks() {
    let stand = Stand::serving("unwritten");
    let whole = stand.breaks();
    stand.runs(70, &WAITS);
    assert_eq!(stand.hands.done(), [""; 0], "its slice is over, and the model on the card stays: its mark in the file is right");
    stand.hears(&[Run(ON, 70, 172, Some(162))], 1_000);
    stand.files(&whole);
    stand.runs(4, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "negative: once the file reads the group goes by its rule");
}

/// The same between the stop of the one and the start of the next: by the marks of before, the requests of the next would be held on.
#[test]
fn a_group_that_stopped_one_starts_the_next_once_the_file_takes_its_marks() {
    let stand = Stand::serving("unwritten-between");
    stand.runs(60, &[]);
    stand.hears(&[Run(ON, 70, 162, Some(152))], 1_000);
    stand.runs(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    // It has stopped, and its card is not free yet.
    stand.hears(&[], 1_000);
    stand.runs(2, &WAITS);
    assert!(matches!(stand.lane().phase, SwapPhase::Starting { asked: false, .. }), "{:?}", stand.lane().phase);
    let whole = stand.breaks();
    stand.hears(&[], 30_000);
    stand.runs(10, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "the card is free, and nobody is started");
    stand.files(&whole);
    stand.hears(&[], 30_000);
    stand.runs(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")]);
}

/// An assembly of no group on the group's card, and one of the group that nobody waits for any more as it starts: both are to stop, and stay until the
/// file takes the marks. By those of before the requests would go on to them.
#[test]
fn a_group_takes_nobody_off_its_cards_while_the_file_does_not_take_its_marks() {
    let stand = Stand::serving("unwritten-evict");
    let whole = stand.breaks();
    let found = || {
        stand.found(&[LONE]);
        assert!(stand.app.cells_follow.idle(Duration::from_secs(10)), "the report's own write ends");
    };
    found();
    stand.runs(40, &[]);
    assert_eq!(stand.hands.done(), [""; 0], "past the rule, and no answer of it runs");
    stand.files(&whole);
    found();
    stand.runs(4, &[]);
    assert_eq!(stand.hands.done(), [format!("stop {LONE}")]);

    let stand = train_queue("unwritten-start");
    // Its machine names no model, and a file with nothing to say is not written.
    stand.files(br#"{"routes": []}"#);
    stand.runs(4, &[(ON, Some(901.0), 0, None)]);
    assert_eq!(stand.hands.done(), [format!("start {ON}")]);
    let whole = stand.breaks();
    stand.runs(10, &[]);
    assert_eq!(stand.hands.done(), [format!("start {ON}")], "it starts on, though nobody waits for it");
    stand.files(&whole);
    stand.runs(10, &[]);
    assert_eq!(stand.hands.done(), [format!("start {ON}"), format!("stop {ON}")]);
}

/// Issue #793: the disk with the model files does not answer. The groups went to it for each change of their marks, and for a pair of cards at each pass, with the
/// lock every machine's group waits at in their hand: nobody was started anywhere, and the list did not open. Here one machine's group is of a pair, and a request
/// comes to the group of another.
#[test]
fn a_disk_of_models_that_does_not_answer_keeps_no_other_machine_waiting() {
    use crate::fleet::on_demand::tests::{peer_assembly, peer_machine, peer_model};
    const PAIR: &str = "c0a1b2c50";
    let stand = Stand::serving("silent-library");
    peer_machine(&stand.app, "india");
    peer_model(&stand.app, "x.basalt", "qwen4exp");
    peer_assembly(&stand.app, "india", PAIR, "x.basalt");
    let desk = OnDemandGroups::of(&stand.app);
    desk.create(&json!({"hostId": "india", "cards": [0, 1], "cellIds": [PAIR]})).unwrap();
    let _silent = SilentFolder::of(&stand.app.models_dir());
    let looks = &stand.app.on_demand.disk;
    let _disk = (looks.pairs.look.hangs("the pairs", 1_000.0), looks.missing.hangs("the files", 1_000.0));
    // The slice of the model on the card is over, and NEXT is asked for.
    stand.runs(60, &[]);
    stand.hears(&[Run(ON, 70, 162, Some(152))], 1_000);
    stand.runs(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    stand.hears(&[], 1_000);
    stand.runs(2, &WAITS);
    stand.hears(&[], 30_000);
    stand.runs(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")]);
    stand.ready();
    stand.hears(&[Run(NEXT, 71, 5, Some(4))], 1_000);
    stand.runs(3, &[]);
    assert_eq!(stand.filed(), ["held", "open"], "the proxy has the marks");
    let list = desk.list("").unwrap();
    assert_eq!(list["groups"].as_array().unwrap().len(), 2, "and the list opens: {list}");
}

/// Issue #793: an assembly of the group works on a card outside it. Stopped there, it could not start on the group's card before the file reads.
#[test]
fn an_assembly_on_a_card_outside_its_group_works_on_there_while_the_file_does_not_take_its_marks() {
    for answers in [0, 1] {
        let stand = cards::stand(&format!("unwritten-outside-{answers}"));
        // Its machine names no model, and a file with nothing to say is not written.
        stand.files(br#"{"routes": []}"#);
        cards::group(&stand, 0, &[cards::SMALL]);
        let heard = || {
            cards::report(&stand, &[cards::SMALL], 10.0);
            assert!(stand.app.cells_follow.idle(Duration::from_secs(10)), "the report's own write ends");
        };
        // An answer of it keeps the stop off until the file is broken: the hold is decided already then.
        let whole = if answers == 0 { stand.breaks() } else { Vec::new() };
        heard();
        stand.runs(3, &[(cards::SMALL, None, answers, None)]);
        let whole = if answers == 0 { whole } else { stand.breaks() };
        heard();
        stand.runs(20, &[]);
        assert_eq!(stand.hands.done(), [""; 0], "answers {answers}");
        assert_eq!(stand.mark(cards::SMALL), OnDemandState::Open, "answers {answers}: who writes to it on the page is answered");
        stand.files(&whole);
        heard();
        stand.runs(3, &[]);
        assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL)], "answers {answers}: the file reads");
        cards::report(&stand, &[], 10.0);
        stand.runs(8, &[]);
        assert_eq!(stand.hands.done(), [format!("stop {}", cards::SMALL), format!("start {}", cards::SMALL)]);
        assert_eq!(cards::placed(&stand, cards::SMALL), json!(0));
    }
}

/// A person's «Stop» and «Start» go to the machine whatever the file says, and their marks reach it as soon as it reads.
#[test]
fn what_a_person_switched_meanwhile_is_in_the_file_as_soon_as_it_reads() {
    let stand = Stand::serving("unwritten-by-hand");
    let whole = stand.breaks();
    stand.hears(&[Run(NEXT, 71, 20, Some(10))], 1_000);
    stand.runs(3, &[]);
    assert_eq!([stand.mark(ON), stand.mark(NEXT)], [OnDemandState::Held, OnDemandState::Open]);
    stand.files(&whole);
    assert_eq!(stand.filed(), ["open", "held"], "repaired by a hand with the text of before");
    stand.runs(1, &[]);
    assert_eq!(stand.filed(), ["held", "open"], "with no board open and no new report");
}

/// The proxy let requests in to the model until the repaired file took its hold: they are answers the stop waits for.
#[test]
fn a_stop_waits_a_second_after_the_repaired_file_took_the_hold() {
    let stand = Stand::serving("unwritten-drain");
    let hour_ago = std::fs::read(stand.app.proxies.path()).unwrap();
    stand.runs(50, &WAITS);
    stand.hears(&[Run(ON, 70, 162, Some(152))], 1_000);
    // The rule gives the card to NEXT, and the hold of ON is written; somebody breaks the file before the stop.
    while stand.lane().phase == SwapPhase::Steady {
        stand.runs(1, &WAITS);
    }
    assert_eq!((stand.filed(), stand.hands.done()), ([json!("held"), json!("held")], Vec::new()));
    stand.breaks();
    stand.runs(20, &WAITS);
    assert_eq!(stand.hands.done(), [""; 0]);
    // Repaired with the text of an hour ago, where ON is open.
    stand.files(&hour_ago);
    stand.runs(1, &WAITS);
    assert_eq!(
        (stand.filed(), stand.hands.done()),
        ([json!("held"), json!("held")], Vec::new()),
        "written, and nobody stopped yet"
    );
    let taken = stand.clock.epoch();
    stand.pass(1);
    stand.proxy(&WAITS);
    let mut state: Value = serde_json::from_slice(&std::fs::read(&stand.app.paths.agent_proxy_state_file).unwrap()).unwrap();
    state["time"] = json!(taken + 0.9);
    stand.proxy_state(&state);
    stand.passes();
    assert_eq!(stand.hands.done(), [""; 0], "the proxy's word is of the same second as the write");
    stand.proxy(&WAITS);
    stand.passes();
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
}

/// A file that reads is written when a mark or a word of the machine changes, and at no other time.
#[test]
fn a_file_that_reads_is_written_once_for_each_change_of_the_marks() {
    let stand = Stand::serving("written-once");
    let mut said = Vec::new();
    let mut seen = stand.app.proxies.look().number;
    let of = |row: &Value| {
        format!("{}{}", row["onDemand"]["state"].as_str().unwrap(), if row["stopped"] == true { "-stands" } else { "" })
    };
    let mut watch = |count: u64, waits: &[(&str, Option<f64>, usize, Option<f64>)]| {
        for _ in 0..count {
            stand.runs(1, waits);
            let now = stand.app.proxies.look().number;
            if now != seen {
                said.push(stand.rows().map(|row| of(&row)).join(" "));
                seen = now;
            }
        }
        said.clone()
    };
    assert_eq!(watch(60, &[]), [""; 0], "a minute of nothing new");
    stand.hears(&[Run(ON, 70, 162, Some(152))], 1_000);
    stand.hands.0.ready.lock().unwrap().replace(Readiness::Ready(Some(0)));
    watch(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")], "the group switches as before");
    stand.hears(&[], 30_000);
    let said = watch(10, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")]);
    assert_eq!(said, ["held held-stands", "held-stands held-stands", "held-stands open-stands"]);
}

/// A model at work that says nothing of itself leaves the outputs without what it takes, and each tick of the watch assembles them anew. The file is whole
/// all the same: the group goes by its rule.
#[test]
fn a_group_switches_as_ever_while_its_models_say_nothing_of_themselves() {
    let silent = StandIn::serving_at_once(|_| Vec::new());
    let stand = Stand::serving("unwritten-unsaid");
    let hears = |runs: &[Run], free_mib: i64| stand.hears_of(runs, free_mib, silent.address(), "127.0.0.1");
    let seconds = |count: u64, said: &[(&str, Option<f64>, usize, Option<f64>)]| {
        for _ in 0..count {
            stand.runs(1, said);
            BoardWatch::pass(&stand.app);
        }
    };
    hears(&[Run(ON, 70, 101, Some(91))], 1_000);
    seconds(60, &[]);
    hears(&[Run(ON, 70, 162, Some(152))], 1_000);
    stand.hands.0.ready.lock().unwrap().replace(Readiness::Ready(Some(0)));
    assert!(stand.app.outputs.unsaid(f64::MAX), "the condition of this test: the model on the card was asked, and said nothing");
    seconds(3, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}")]);
    hears(&[], 30_000);
    seconds(10, &WAITS);
    assert_eq!(stand.hands.done(), [format!("stop {ON}"), format!("start {NEXT}")]);
    assert_eq!(stand.filed(), ["held", "open"]);
}
