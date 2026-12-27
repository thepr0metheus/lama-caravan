//! A person writes on a machine's page to an assembly of a group switched on (issue #746): the message waits for the card with the programs'
//! requests, the rule of turns brings the assembly, and the answer comes back by the message's number. The stand is the switch's own; behind
//! it stands the machine's scout, so a message goes the whole way: the desk, the scout's door, the cell.

#[path = "boot/tests.rs"]
mod boot;
#[path = "check/tests.rs"]
mod check;
#[path = "handover/tests.rs"]
mod handover;
#[path = "restart/tests.rs"]
mod restart;
#[path = "still/tests.rs"]
mod still;

use super::*;
use crate::domain::engine_ids::EngineIds;
use crate::fleet::cell_talk::CellTalk;
use crate::fleet::machine_runs::MachineRuns;
use crate::fleet::on_demand::PageTalk;
use crate::fleet::on_demand::message_end::{MessageEnd, RefusedWhy};
use crate::fleet::on_demand::page_messages::PageMessages;
use crate::models::model_list::ModelList;
use crate::proxies::config::ProxiesConfig;
use crate::routes::AllRoutes;
use crate::store::topology::Topology;
use crate::tests::{PinsHeld, StandIn, StuckDisk};
use crate::web::server::ServedOnce;
use std::collections::BTreeSet;
use std::sync::Condvar;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

/// What the proxy says of one output's requests: `(cell, waiting since, running, last answer's end)`.
type Said = (&'static str, Option<f64>, usize, Option<f64>);

/// The machine behind the scout's door, in the test's hand.
struct Machine {
    /// Its report but for its cells: its cards and its memory.
    report: Box<dyn Fn(Vec<Value>) -> Value + Send + Sync>,
    /// Its cells as its next report names them.
    nodes: Mutex<Vec<Value>>,
    /// The number of its next process.
    next_pid: AtomicI64,
    /// The cells whose health still says they load.
    loading: Mutex<BTreeSet<String>>,
    /// The path, or the task of a check, whose answers wait for the test to let them go.
    held: Mutex<Option<&'static str>>,
    let_go: Condvar,
    /// The chats asked of its cells: the cell and what was sent.
    chats: Mutex<Vec<(String, Value)>>,
    /// The clock of the test.
    clock: Arc<HandClock>,
    /// When it booted; none where it does not say for how long it is up.
    booted: Mutex<Option<f64>>,
    /// The cells it brought up by their saved lines as it booted: they answer a task otherwise than with the passes of a check, and take a second over it.
    by_saved_line: Mutex<BTreeSet<String>>,
    /// Whether it is off: nothing of it answers.
    off: AtomicBool,
    /// Whether the answers of its cells break off on their way.
    cut: AtomicBool,
    /// How many chats came while their answers wait for the test.
    at_the_gate: AtomicU64,
    /// So many of its next reports are asked for in vain.
    unread: AtomicU64,
}

impl Machine {
    const REQUEST: &'static str = "\n\nThink it through. The last line of your reply must be exactly: ANSWER: <value>";
    const CHAT: &'static str = "v1/chat/completions";

    /// The answer of the scout to `request`, read whole. Its models read no pictures, and say so themselves, as llama.cpp does.
    fn answer(&self, request: &str) -> Vec<u8> {
        let target = request.split_whitespace().nth(1).unwrap_or_default();
        let ok = |said: &Value| StandIn::answer("200 OK", "Content-Type: application/json\r\n", said.to_string().as_bytes());
        let gone = || self.off.load(Ordering::SeqCst);
        let in_vain = || self.unread.try_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1)).is_ok();
        if gone() || (target == "/api/state" && in_vain()) {
            return Vec::new();
        }
        if target == "/api/state" {
            let mut state = (self.report)(self.nodes.lock().unwrap().clone());
            state["controllerUrl"] = json!("http://controller.test");
            if let Some(booted) = *self.booted.lock().unwrap() {
                state["uptimeSec"] = json!((self.clock.epoch() - booted) as i64);
            }
            return ok(&state);
        }
        let Some((cell, path)) = target.strip_prefix("/api/cell/").and_then(|rest| rest.split_once('/')) else {
            return StandIn::answer("404 Not Found", "", b"{}");
        };
        if path != Self::CHAT {
            self.wait_on(path);
            let loading = self.loading.lock().unwrap().contains(cell);
            let words = json!({"error": {"message": "Loading model", "code": 503}}).to_string();
            return if loading {
                StandIn::answer("503 Service Unavailable", "", words.as_bytes())
            } else {
                ok(&json!({"status": "ok"}))
            };
        }
        let sent: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        self.chats.lock().unwrap().push((cell.to_string(), sent["messages"].clone()));
        if self.held.lock().unwrap().is_some() {
            self.at_the_gate.fetch_add(1, Ordering::SeqCst);
        }
        self.wait_on(path);
        if let Some(task) = sent["messages"][0]["content"].as_str().and_then(|said| said.strip_suffix(Self::REQUEST)) {
            self.wait_on(task);
        }
        if gone() || self.cut.load(Ordering::SeqCst) {
            return Vec::new();
        }
        if request.contains("image_url") {
            let words = "image input is not supported - hint: if this is unexpected, you may need to provide the mmproj";
            let refused = json!({"error": {"code": 500, "message": words, "type": "server_error"}}).to_string();
            return StandIn::answer("500 Internal Server Error", "", refused.as_bytes());
        }
        let mut reply = format!("Hello from {cell}");
        if sent["messages"][0]["content"].as_str().is_some_and(|s| s.ends_with(Self::REQUEST)) {
            let by_saved_line = self.by_saved_line.lock().unwrap().contains(cell);
            self.clock.pass(u64::from(by_saved_line));
            reply.push_str(if by_saved_line { "\nANSWER: birch" } else { "\nANSWER: cedar" });
        }
        ok(&json!({"choices": [{"message": {"content": reply}}],
            "usage": {"prompt_tokens": 3, "completion_tokens": 31}, "timings": {"predicted_n": 31, "predicted_per_second": 96.4}}))
    }

    /// Its next report names these cells running.
    fn runs(&self, cells: &[&str]) {
        self.nodes.lock().unwrap().retain(|node| cells.iter().any(|cell| node["id"] == *cell));
        cells.iter().for_each(|cell| self.brings_up(cell));
    }

    /// Its next report names this cell running too: in the process it has, or in a new one where it has none.
    fn brings_up(&self, cell: &str) {
        let mut nodes = self.nodes.lock().unwrap();
        let has = nodes.iter().find(|node| node["id"] == cell).map(|node| node["pid"].clone());
        let pid = has.unwrap_or_else(|| json!(self.next_pid.fetch_add(1, Ordering::SeqCst)));
        nodes.retain(|node| node["id"] != cell);
        nodes.push(json!({"id": cell, "running": true, "phase": "running", "pid": pid}));
    }

    /// The last words asked of each cell, in their order.
    fn asked(&self) -> Vec<(String, Value)> {
        let chats = self.chats.lock().unwrap();
        chats
            .iter()
            .map(|(cell, messages)| (cell.clone(), messages.as_array().unwrap().last().unwrap()["content"].clone()))
            .collect()
    }

    fn wait_on(&self, what: &str) {
        drop(self.let_go.wait_while(self.held.lock().unwrap(), |held| *held == Some(what)).unwrap());
    }

    /// The answers of its cells wait until they are let go.
    fn hold(&self) {
        *self.held.lock().unwrap() = Some(Self::CHAT);
    }

    /// The answers to this task of a check wait until they are let go, and those to the others come.
    fn hold_task(&self, task: &'static str) {
        *self.held.lock().unwrap() = Some(task);
    }

    /// The word on the health of its cells waits until it is let go.
    fn hold_health(&self) {
        *self.held.lock().unwrap() = Some("health");
    }

    fn go(&self) {
        *self.held.lock().unwrap() = None;
        self.let_go.notify_all();
    }

    /// Returns once `count` chats reached its cells.
    fn reached(&self, count: usize) {
        Page::soon("the chat reached the cell", || self.chats.lock().unwrap().len() >= count);
    }
}

/// The switch's hands on that machine: a cell it stopped is gone from the machine's reports, and the controller hears the machine at once, as
/// after every confirmed stop (`ScoutStart::stop`). How long a start takes, the test says (`Machine::runs`).
struct MachineHands<'page>(&'page Page);

impl CardHands for MachineHands<'_> {
    fn stop(&self, host: &str, cell: &str) -> StopAsked {
        let stop = self.0.stand.hands.stop(host, cell);
        if stop.end(0.0).is_some_and(|(said, _)| said.is_ok()) {
            self.0.machine.nodes.lock().unwrap().retain(|node| node["id"] != cell);
            self.0.heard();
        }
        stop
    }
    fn can_start(&self, cell: &str, card: u32) -> Result<(), rules::AppError> {
        self.0.stand.hands.can_start(cell, card)
    }
    fn start(&self, cell: &str) -> Result<(), rules::AppError> {
        self.0.stand.hands.start(cell)
    }
    fn start_passes(&self, cell: &str, other: &OtherPasses) -> Result<(), rules::AppError> {
        self.0.machine.by_saved_line.lock().unwrap().remove(cell);
        self.0.stand.hands.start_passes(cell, other)
    }
    fn readiness(&self, host: &str, cell: &str) -> Readiness {
        self.0.stand.pass(self.0.health_takes.load(Ordering::SeqCst));
        self.0.stand.hands.readiness(host, cell)
    }
    fn publish(&self) {}
    fn report(&self, _host: &str) {
        self.0.heard();
    }
}

/// The switch's stand with the machine's scout behind it, and the pages' desk.
struct Page {
    stand: Stand,
    machine: Arc<Machine>,
    scout: StandIn,
    says: Mutex<Vec<Said>>,
    answers: Mutex<Vec<JoinHandle<()>>>,
    /// The seconds the word on a started cell's health takes within a pass of the rule.
    health_takes: AtomicU64,
}

impl Page {
    /// The group of ON, on the card, and NEXT, stopped: the card has room for one of them.
    fn new(name: &str) -> Self {
        let stand = Stand::measured_pair(&format!("page-{name}"), 1_000.0);
        Self::over(stand, Self::one_card, &[ON])
    }

    /// The same group with LONE in it, stopped too.
    fn of_three(name: &str) -> Self {
        Self::over(Self::three(name), Self::one_card, &[ON])
    }

    fn three(name: &str) -> Stand {
        let stand = Stand::measured_pair(&format!("page-{name}"), 1_000.0);
        OnDemandGroups::of(&stand.app).add(&json!({"groupId": stand.group(), "cellId": LONE})).unwrap();
        stand.measure(LONE, 8_192, 4_096);
        stand
    }

    /// Three builds of one group on a machine that says in each report which engines it holds, as a real one does. Without that word no start with passes of
    /// a check is asked of it, and none of an engine ID's own line.
    fn holding(name: &str) -> Self {
        let stand = Self::three(name);
        let mut held = PinsHeld::list(&stand.app.runners);
        let own = json!({"engine": "example-server", "version": "v1", "state": "installed", "path": "/home/u/engines/example-server/v1"});
        held.as_array_mut().unwrap().push(own);
        let report = move |nodes| {
            let mut said = Self::one_card(nodes);
            said["installedEngines"] = held.clone();
            said
        };
        Self::over(stand, report, &[ON])
    }

    /// Two groups of one machine: Basalt on the RTX 5090 with a stopped vLLM beside it in its group, and a llama.cpp on the RTX 3090 with a
    /// stopped small one.
    fn of_two_cards(name: &str) -> (Self, String, String) {
        let stand = cards::stand(&format!("page-{name}"));
        let big = cards::group(&stand, 1, &[cards::BIG, cards::VLLM]);
        let wide = cards::group(&stand, 0, &[cards::WIDE, cards::SMALL]);
        let report = |nodes: Vec<Value>| {
            let up = |cells: [&str; 2]| nodes.iter().any(|node| cells.iter().any(|cell| node["id"] == *cell));
            let free = [Self::free_mib(up([cards::WIDE, cards::SMALL])), Self::free_mib(up([cards::BIG, cards::VLLM]))];
            let mut said = cards::payload(nodes, 20.0);
            for (card, free) in free.into_iter().enumerate() {
                said["gpus"][card]["memoryFreeMiB"] = json!(free);
            }
            said
        };
        (Self::over(stand, report, &[cards::BIG, cards::WIDE]), big, wide)
    }

    /// One group over both cards of a machine: ON and NEXT take the two of them each, and the small one, which takes one, runs.
    fn of_a_pair(name: &str) -> Self {
        Self::over(train_queue(&format!("page-{name}")), |nodes| cards::payload(nodes, 20.0), &[cards::SMALL])
    }

    fn over(stand: Stand, report: impl Fn(Vec<Value>) -> Value + Send + Sync + 'static, running: &[&str]) -> Self {
        let machine = Arc::new(Machine {
            report: Box::new(report),
            nodes: Mutex::default(),
            next_pid: AtomicI64::new(7),
            loading: Mutex::default(),
            held: Mutex::default(),
            let_go: Condvar::new(),
            chats: Mutex::default(),
            clock: Arc::clone(&stand.clock),
            booted: Mutex::default(),
            by_saved_line: Mutex::default(),
            off: AtomicBool::default(),
            cut: AtomicBool::default(),
            at_the_gate: AtomicU64::default(),
            unread: AtomicU64::default(),
        });
        let behind = Arc::clone(&machine);
        let scout = StandIn::serving_at_once(move |request| behind.answer(request));
        machine.runs(running);
        let page =
            Self { stand, machine, scout, says: Mutex::default(), answers: Mutex::default(), health_takes: AtomicU64::default() };
        page.has_its_door();
        page.heard();
        page.second();
        page
    }

    /// The controller knows where the machine's door is. A report the stand takes in by itself names none, and the address is gone with it.
    fn has_its_door(&self) {
        let address = self.scout.address().to_string();
        self.stand.app.admin.change(|doc| {
            Topology::of(doc).hosts()["hotel"]["agentUrl"] = json!(address);
        });
    }

    /// What a card has free: it holds one of its group's assemblies and has no room for another.
    fn free_mib(held: bool) -> f64 {
        if held { 1_000.0 } else { 24_000.0 }
    }

    fn one_card(nodes: Vec<Value>) -> Value {
        let free_mib = Self::free_mib(!nodes.is_empty());
        json!({"host": {"id": "hotel", "name": "hotel"}, "cpu": {"ram": {"usedGb": 40.0, "totalGb": 64}}, "llamaNodes": nodes,
            "gpus": [{"index": 0, "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": 32_607, "memoryFreeMiB": free_mib}],
            "modelCache": {"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}}})
    }

    fn desk(&self) -> PageTalk<'_> {
        PageTalk::of(&self.stand.app)
    }

    fn now(&self) -> f64 {
        self.stand.app.now()
    }

    /// The controller hears the machine now, as it does every 5 s while a board is watched.
    fn heard(&self) {
        FleetReads::of(&self.stand.app).pull("hotel").unwrap();
    }

    /// What the proxy says from now on.
    fn says(&self, said: &[Said]) {
        *self.says.lock().unwrap() = said.to_vec();
    }

    /// A second of the controller: the proxy says its word anew, the rule of turns has its pass, and the pages' desk its own after it.
    fn second(&self) {
        self.stand.pass(1);
        self.stand.proxy(&self.says.lock().unwrap());
        OnDemandSwitch::with_hands(&self.stand.app, Box::new(MachineHands(self))).tick();
        self.stand.recorded();
        self.answers.lock().unwrap().extend(self.desk().pass());
    }

    /// So many seconds, the machine heard every 5 of them.
    fn seconds(&self, count: usize) {
        for at in 1..=count {
            if at % 5 == 0 {
                self.heard();
            }
            self.second();
        }
    }

    /// So much later, nothing asked and nothing answered meanwhile: only the last second has its passes.
    fn later(&self, seconds: u64) {
        self.stand.pass(seconds - 1);
        self.heard();
        self.second();
    }

    /// Seconds until `there`, a hundred of them at most.
    fn until(&self, what: &str, there: impl Fn(&Self) -> bool) {
        for _ in 0..100 {
            if there(self) {
                return;
            }
            self.seconds(1);
            self.heard();
        }
        panic!("not in 100 s: {what}; {:?} {:?} {}", self.stand.lane(), self.hands(), self.stand.said_group(&self.stand.group()));
    }

    /// Waits by the wall clock: an answer comes on a thread of its own.
    fn soon(what: &str, there: impl Fn() -> bool) {
        for _ in 0..4_000 {
            if there() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("not in 20 s: {what}");
    }

    fn body(cell: &str, text: &str) -> Value {
        json!({"cellId": cell, "mode": "text-chat", "text": text, "history": []})
    }

    /// A number as the page draws it (`CellMessages.number`, static/js/cell-message.js).
    const NUMBER: &'static str = "mAb-dEfGhIjKlMn_p";

    /// A message under the number its page gave it.
    fn numbered(cell: &str, text: &str) -> Value {
        let mut body = Self::body(cell, text);
        body["id"] = json!(Self::NUMBER);
        body
    }

    /// A message to `cell`: its number.
    fn ask(&self, cell: &str, text: &str) -> String {
        let said = self.desk().ask(Self::body(cell, text)).unwrap();
        assert_eq!(said["cellId"], cell);
        said["id"].as_str().unwrap().to_string()
    }

    fn said(&self, id: &str) -> Value {
        self.desk().said(id)
    }

    fn state(&self, id: &str) -> String {
        self.said(id)["state"].as_str().unwrap().to_string()
    }

    /// What became of the message `id` once its answer is over.
    fn over_with(&self, id: &str) -> Value {
        Self::soon("the answer is over", || self.said(id)["state"] != "running");
        self.said(id)
    }

    /// How many times the health of `cell` was asked.
    fn healths(&self, cell: &str) -> usize {
        let health = format!("/{cell}/health");
        self.scout.asked().iter().filter(|asked| asked.contains(&health)).count()
    }

    /// The stops and the starts the rule asked of the machine.
    fn hands(&self) -> Vec<String> {
        self.stand.hands.done()
    }

    fn draining(&self) -> bool {
        self.stand.swap().lanes.values().any(|lane| matches!(lane.phase, SwapPhase::Draining { .. }))
    }

    /// The rule swaps ON for `next`, whose start its machine takes and brings up.
    fn swapped_to(&self, next: &str) {
        self.until("the next one is asked to start", |page| page.hands().last() == Some(&format!("start {next}")));
        self.machine.runs(&[next]);
        self.stand.ready();
    }

    /// The row of `cell` in the group's list.
    fn row(&self, cell: &str) -> Value {
        cards::said(&self.stand, &self.stand.group(), cell)
    }
}

/// Requirements 1–3 and 7: the message waits like a program's request, the one on the card finishes its answer and its agent has its pause,
/// the card changes hands by the rule, and the answer comes back with its figures and how long it waited.
#[test]
fn a_message_brings_a_stopped_model_onto_the_card_and_its_answer_comes_back() {
    let page = Page::new("swap");
    page.says(&[(ON, None, 1, None)]);
    let asked_at = page.now();
    let id = page.ask(NEXT, "Hello");
    assert_eq!(page.said(&id), json!({"id": id, "cellId": NEXT, "state": "waiting", "waitedSeconds": 0.0}));
    page.seconds(70);
    assert_eq!(page.hands(), Vec::<String>::new(), "the one on the card finishes its answer first, its minute over or not");
    assert_eq!(page.said(&id)["waitedSeconds"], 70.0);
    page.says(&[(ON, None, 0, Some(page.now()))]);
    page.seconds(9);
    assert_eq!(page.hands(), Vec::<String>::new(), "and its agent has its pause of 10 s");
    page.seconds(2);
    assert_eq!(page.hands(), [format!("stop {ON}")]);
    page.swapped_to(NEXT);
    assert_eq!(page.machine.asked(), [], "negative: nothing is asked of a model that is not up");
    page.second();
    let waited = page.now() - asked_at;
    let said = page.over_with(&id);
    assert_eq!(said["state"], "done", "{said}");
    assert_eq!(said["waitedSeconds"], waited, "until it went, the answer's own time apart");
    let answer = &said["answer"];
    assert_eq!((&answer["text"], &answer["status"]), (&json!(format!("Hello from {NEXT}")), &json!(200)));
    assert_eq!(answer["tokens"], json!({"read": 3, "written": 31}));
    assert_eq!(answer["speed"], json!({"written": 96.4}));
    assert_eq!(page.machine.asked(), [(NEXT.to_string(), json!("Hello"))], "once, to it alone");
}

/// Issue #737: the card changes hands as fast as the machine does it, whatever the disk of the journal of runs does.
#[test]
fn a_change_of_models_does_not_wait_for_the_disk_of_the_journal() {
    let page = Page::new("swap-stuck-disk");
    page.seconds(5);
    // The thread that has the file: it has read it, and stands as it writes what was heard till now.
    let disk = StuckDisk::after(1, &page.stand.app.journal.runs.disk);
    let app = Arc::clone(&page.stand.app);
    let writer = std::thread::spawn(move || MachineRuns::of(&app, app.now_whole()).work());
    disk.holds_somebody();
    let id = page.ask(NEXT, "Hello");
    page.until("the next one is asked to start", |page| page.hands() == [format!("stop {ON}"), format!("start {NEXT}")]);
    assert!(disk.answers(), "the disk stood all the while");
    writer.join().unwrap();
    assert_eq!(page.said(&id)["state"], "waiting", "negative: the message goes once the model is up");
}

/// The machine's last report was made before the start, and the next one is a minute away: the message does not wait for it, nor is it
/// refused «start it first» by it.
#[test]
fn a_message_does_not_wait_for_the_next_report_of_a_model_just_opened() {
    let page = Page::new("lagging-report");
    let id = page.ask(NEXT, "Hello");
    page.until("the next one is asked to start", |page| page.hands().len() == 2);
    page.stand.ready();
    page.machine.runs(&[NEXT]);
    for _ in 0..3 {
        page.second();
    }
    assert_eq!(page.over_with(&id)["state"], "done");
}

/// The report asked for right after a start names the model running, and may still say its card as it stood before the load: the scout keeps
/// one look at the cards and their processes for 5 s at most (#761). The message goes by that report at once, and the rule gives no card by it: the machine's next one decides.
#[test]
fn the_report_asked_after_a_start_gives_the_card_to_no_other_model() {
    let stand = Stand::measured_pair("page-cards-before-the-load", 1_000.0);
    OnDemandGroups::of(&stand.app).add(&json!({"groupId": stand.group(), "cellId": LONE})).unwrap();
    stand.measure(LONE, 8_192, 4_096);
    let free = Arc::new(AtomicI64::new(1_000));
    let left = Arc::clone(&free);
    let report = move |nodes: Vec<Value>| {
        let mut said = Page::one_card(nodes);
        said["gpus"][0]["memoryFreeMiB"] = json!(left.load(Ordering::SeqCst));
        said
    };
    let page = Page::over(stand, report, &[ON]);
    let id = page.ask(NEXT, "Hello");
    page.until("the card is given up", |page| page.hands().last() == Some(&format!("stop {ON}")));
    free.store(24_000, Ordering::SeqCst);
    page.swapped_to(NEXT);
    page.says(&[(LONE, Some(page.now()), 0, None)]);
    page.health_takes.store(1, Ordering::SeqCst);
    page.second();
    assert_eq!(holder_ids(&page.stand.lane()), [NEXT]);
    assert_ne!(page.state(&id), "waiting", "the message goes in the pass that opens the model");
    let swapped = [format!("stop {ON}"), format!("start {NEXT}")];
    for _ in 0..3 {
        page.second();
        assert_eq!(page.hands(), swapped, "LONE would not fit: the card is read as it was before NEXT loaded");
    }
    free.store(1_000, Ordering::SeqCst);
    page.heard();
    page.second();
    assert_eq!(page.row(LONE)["waits"]["reason"], "no-room", "the next report says the card as it is");
    assert_eq!(page.hands(), swapped);
}

/// Requirement 2, «наравне с запросами программ»: the card goes to the one that waits longest, a person or a program.
#[test]
fn the_longest_wait_goes_first_a_page_s_or_a_program_s() {
    for (case, program_since, first) in [("page-first", 1_002.0, NEXT), ("program-first", 1_000.5, LONE)] {
        let page = Page::of_three(case);
        assert_eq!(page.now(), 1_001.0);
        page.says(&[(LONE, Some(program_since), 0, None)]);
        page.ask(NEXT, "Hello");
        page.until("the swap is decided", Page::draining);
        let phase = page.stand.lane().phase;
        assert!(matches!(&phase, SwapPhase::Draining { to, .. } if to == first), "{case}: {phase:?}");
        let other = if first == NEXT { LONE } else { NEXT };
        assert_eq!(page.row(other)["waits"]["reason"], "behind", "{case}: the other one hears it is behind");
    }
}

/// A model someone writes to is not one started for nobody (`take_idle`): it waits behind the one ahead of it, though it would fit beside.
#[test]
fn a_message_does_not_pass_the_one_ahead_of_it() {
    let stand = Stand::new("page-behind");
    OnDemandGroups::of(&stand.app).add(&json!({"groupId": stand.group(), "cellId": LONE})).unwrap();
    for (cell, mib) in [(ON, 8_192), (LONE, 8_192), (NEXT, 2_048)] {
        stand.measure(cell, mib, 2_048);
    }
    let free = Arc::new(AtomicI64::new(1_000));
    let left = Arc::clone(&free);
    let report = move |nodes: Vec<Value>| {
        let mut said = Page::one_card(nodes);
        said["gpus"][0]["memoryFreeMiB"] = json!(left.load(Ordering::SeqCst));
        said
    };
    let page = Page::over(stand, report, &[ON]);
    page.says(&[(ON, None, 1, None), (LONE, Some(page.now()), 0, None)]);
    page.second();
    page.ask(NEXT, "Hello");
    free.store(4_000, Ordering::SeqCst);
    page.seconds(10);
    assert_eq!(page.hands(), Vec::<String>::new());
    assert_eq!(page.row(NEXT)["waits"]["reason"], "behind");
}

/// Requirement 7: an answer to a page keeps its model on the card, whichever door it came by, and its agent's pause counts from its end.
#[test]
fn a_model_that_answers_a_page_keeps_its_card_until_the_answer_ends() {
    for door in ["message", "at-once"] {
        let page = Page::new(&format!("answers-{door}"));
        page.machine.hold();
        page.says(&[(NEXT, Some(page.now()), 0, None)]);
        let app = Arc::clone(&page.stand.app);
        let talk = std::thread::spawn(move || match door {
            "message" => PageTalk::of(&app).ask(Page::body(ON, "Hello")).map(|said| said["id"].clone()),
            _ => PageTalk::of(&app).at_once(Page::body(ON, "Hello")).map(|said| said["text"].clone()),
        });
        page.machine.reached(1);
        assert_eq!(page.row(ON)["queue"]["running"], 1, "{door}: the group's list counts it");
        page.seconds(90);
        assert_eq!(page.hands(), Vec::<String>::new(), "{door}: its minute is over, and its answer is not cut");
        assert_eq!(page.stand.lane().phase, SwapPhase::Steady);
        page.machine.go();
        let said = talk.join().unwrap().unwrap();
        if door == "message" {
            let over = page.over_with(said.as_str().unwrap());
            assert_eq!((&over["answer"]["text"], &over["waitedSeconds"]), (&json!(format!("Hello from {ON}")), &json!(0.0)));
        } else {
            assert_eq!(said, format!("Hello from {ON}"));
        }
        let ended = page.now();
        assert_eq!(page.row(ON)["queue"]["lastDoneAt"], ended, "{door}");
        page.seconds(9);
        assert_eq!(page.stand.lane().phase, SwapPhase::Steady, "{door}: 9 s after the answer its agent still has its pause");
        page.seconds(2);
        assert_eq!(page.hands(), [format!("stop {ON}")], "{door}");
    }
}

/// A cell made under a port is asked by that number too (`CellId::read`): its answer keeps it on the card like any other.
#[test]
fn an_answer_is_counted_whichever_word_its_cell_is_asked_by() {
    let stand = Stand::measured_pair("page-by-port", 1_000.0);
    let config = json!({"MODEL_FILE": "proton/sierra-d.gguf", "MODEL_NAME": "sierra-d"});
    ServerCells::of(&stand.app).fixture_slot("hotel", "c23105", Some(&config), None, None).unwrap();
    OnDemandGroups::of(&stand.app).add(&json!({"groupId": stand.group(), "cellId": "c23105"})).unwrap();
    let page = Page::over(stand, Page::one_card, &["c23105"]);
    page.machine.hold();
    let app = Arc::clone(&page.stand.app);
    let talk = std::thread::spawn(move || PageTalk::of(&app).at_once(Page::body("23105", "Hello")));
    page.machine.reached(1);
    assert_eq!(page.row("c23105")["queue"]["running"], 1);
    page.machine.go();
    assert_eq!(talk.join().unwrap().unwrap()["text"], "Hello from c23105");
}

/// A model of two cards takes them both for a message, and only once the one on either of them has answered its own page and had its pause.
#[test]
fn a_model_of_two_cards_is_brought_for_a_message() {
    let page = Page::of_a_pair("pair");
    page.machine.hold();
    let first = page.ask(cards::SMALL, "Hello");
    page.machine.reached(1);
    let id = page.ask(ON, "Hello");
    page.seconds(70);
    assert_eq!(page.hands(), Vec::<String>::new(), "the answer to a page is not cut");
    page.machine.go();
    page.over_with(&first);
    page.seconds(9);
    assert_eq!(page.hands(), Vec::<String>::new(), "and its agent has its pause");
    page.swapped_to(ON);
    page.until("the message goes", |page| page.state(&id) != "waiting");
    assert_eq!(page.over_with(&id)["answer"]["text"], format!("Hello from {ON}"));
    assert_eq!(page.hands(), [format!("stop {}", cards::SMALL), format!("start {ON}")]);
}

/// Two cards are given back to the one on them where the message is taken back before the stop: that is the rule of a pair for programs too.
#[test]
fn a_pair_of_cards_goes_back_when_its_message_is_taken_back_in_time() {
    let page = Page::of_a_pair("pair-cancelled");
    let id = page.ask(ON, "Hello");
    page.until("the swap is decided", Page::draining);
    page.desk().cancel(&json!({"id": id})).unwrap();
    page.seconds(5);
    assert!(!page.draining());
    assert_eq!(page.hands(), Vec::<String>::new());
}

/// Trap 4: a decided swap of one card is taken back only while its start still waits for the card's memory.
#[test]
fn a_start_that_waits_for_the_card_s_memory_goes_with_its_message() {
    let starved = |nodes: Vec<Value>| {
        let mut said = Page::one_card(nodes);
        said["gpus"][0]["memoryFreeMiB"] = json!(1_000.0);
        said
    };
    let page = Page::over(Stand::measured_pair("page-memory", 1_000.0), starved, &[ON]);
    let id = page.ask(NEXT, "Hello");
    let waits = |page: &Page| matches!(page.stand.lane().phase, SwapPhase::Starting { waiting_vram: true, .. });
    page.until("the start waits for the memory", waits);
    for _ in 0..3 {
        page.second();
        assert!(waits(&page), "it waits while the message does: {:?}", page.stand.lane().phase);
    }
    page.desk().cancel(&json!({"id": id})).unwrap();
    page.seconds(5);
    assert_eq!(page.stand.lane().phase, SwapPhase::Steady);
    assert_eq!(page.hands(), [format!("stop {ON}")], "negative: nothing is started for nobody");
}

/// A group switched off lets the answer to a page end before it stops the model, as it lets a program's.
#[test]
fn a_group_switched_off_lets_an_answer_to_a_page_end() {
    let page = Page::new("off-while-it-answers");
    page.machine.hold();
    let id = page.ask(ON, "Hello");
    page.machine.reached(1);
    page.stand.switch(false).unwrap();
    page.seconds(30);
    assert_eq!(page.hands(), Vec::<String>::new());
    page.machine.go();
    assert_eq!(page.over_with(&id)["state"], "done");
    page.seconds(3);
    assert_eq!(page.hands(), [format!("stop {ON}")]);
}

/// Trap 3: the caravan has decided to take the model off the card. A message to it waits in the queue and never reaches it, and the door of
/// before says so in words.
#[test]
fn a_message_to_a_model_that_leaves_its_card_waits_in_the_queue() {
    let page = Page::new("leaving");
    page.says(&[(NEXT, Some(page.now()), 0, None)]);
    page.until("the swap is decided", Page::draining);
    let id = page.ask(ON, "Hello");
    assert_eq!(page.state(&id), "waiting");
    let refused = page.desk().at_once(Page::body(ON, "Hello")).unwrap_err();
    assert_eq!((refused.status, refused.said.as_ref().map(|said| said.key)), (409, Some("cellTalkNotOnCard")));
    page.seconds(2);
    assert_eq!(page.hands(), [format!("stop {ON}")], "the decision stands");
    assert_eq!((page.state(&id).as_str(), page.machine.asked()), ("waiting", Vec::new()));
    page.says(&[]);
    page.swapped_to(NEXT);
    page.until("it comes back to the card for its message", |page| page.hands().len() == 4);
    page.machine.runs(&[ON]);
    page.until("the message goes", |page| page.state(&id) != "waiting");
    assert_eq!(page.over_with(&id)["answer"]["text"], format!("Hello from {ON}"));
}

/// The check that a model is on its card and the mark of its answer are one action: a pass that reads the requests in between waits for both.
#[test]
fn no_pass_reads_the_requests_between_the_check_and_the_mark() {
    let messages = Arc::new(PageMessages::default());
    let clock: Arc<dyn Clock> = HandClock::at(1_000);
    let (say, hear) = std::sync::mpsc::channel();
    let pass = Arc::clone(&messages);
    let talking = messages.begin(&clock, ON, || {
        std::thread::spawn(move || say.send(pass.demand().get(ON).map(|asked| asked.running)));
        assert!(hear.recv_timeout(Duration::from_millis(200)).is_err(), "the pass waits while the card is checked");
        true
    });
    assert!(talking.is_some());
    assert_eq!(hear.recv_timeout(Duration::from_secs(20)), Ok(Some(1)), "and reads the answer under way");
    drop(talking);
    let after = messages.demand().remove(ON).unwrap();
    assert_eq!((after.running, after.last_done), (0, Some(1_000.0)));
    assert!(messages.begin(&clock, ON, || false).is_none(), "negative: a card that is not its own takes no answer");
    assert_eq!(messages.demand()[ON].running, 0);

    let id = messages.keep(ON, json!({"text": "Hello"}), 1_000.0).unwrap();
    assert!(messages.take(&clock, &id, || false).is_none(), "negative: nor a message, which waits on");
    let (say, hear) = std::sync::mpsc::channel();
    let pass = Arc::clone(&messages);
    let taken = messages.take(&clock, &id, || {
        std::thread::spawn(move || say.send(pass.demand().get(ON).map(|asked| (asked.waiting, asked.running))));
        assert!(hear.recv_timeout(Duration::from_millis(200)).is_err(), "the pass waits here too");
        true
    });
    assert_eq!(hear.recv_timeout(Duration::from_secs(20)), Ok(Some((0, 1))), "and reads it answered, not waiting");
    drop(taken);
}

/// An answer that began while a pass was deciding — after it read the requests and before it wrote what it decided — is waited for.
#[test]
fn an_answer_that_began_as_the_swap_was_decided_is_waited_for() {
    let page = Page::new("began-meanwhile");
    page.says(&[(NEXT, Some(page.now()), 0, None)]);
    page.until("the swap is decided", Page::draining);
    let app = &page.stand.app;
    let talking = app.on_demand.pages.begin(&app.clock, ON, || true);
    page.seconds(30);
    assert_eq!(page.hands(), Vec::<String>::new());
    drop(talking);
    page.seconds(2);
    assert_eq!(page.hands(), [format!("stop {ON}")]);
}

/// The desk looks at the card again as it hands the message over: here the group is switched off while the model's health is asked.
#[test]
fn a_model_that_leaves_while_its_health_is_asked_gets_no_message() {
    let page = Page::new("leaves-meanwhile");
    page.machine.hold_health();
    let app = Arc::clone(&page.stand.app);
    let asked = std::thread::spawn(move || PageTalk::of(&app).ask(Page::body(ON, "Hello")).unwrap());
    Page::soon("its health is asked", || page.healths(ON) > 0);
    page.stand.switch(false).unwrap();
    // The rule's pass alone: the desk's would ask the same health, and wait beside the question above.
    page.stand.tick();
    page.machine.go();
    let said = asked.join().unwrap();
    assert_eq!(said["state"], "waiting");
    page.second();
    assert_eq!(page.said(said["id"].as_str().unwrap())["reason"], "off");
    assert_eq!(page.machine.asked(), []);
}

/// Requirements 4 and 5: taken back, or its page gone, a message leaves the queue, and no card changes for it.
#[test]
fn a_message_taken_back_or_left_changes_no_card() {
    for case in ["cancelled", "left"] {
        let page = Page::new(case);
        page.says(&[(ON, None, 1, None)]);
        let id = page.ask(NEXT, "Hello");
        page.later(299);
        assert_eq!(page.row(NEXT)["queue"]["waiting"], 1, "{case}: 299 s with no word of its page");
        if case == "cancelled" {
            assert_eq!(page.desk().cancel(&json!({"id": id})).unwrap()["state"], "cancelled");
        } else {
            page.seconds(2);
        }
        assert_eq!(page.row(NEXT)["queue"]["waiting"], 0, "{case}");
        page.says(&[(ON, None, 0, Some(page.now()))]);
        page.later(140);
        page.seconds(10);
        assert_eq!(page.hands(), Vec::<String>::new(), "{case}: nobody waits, and the card stays as it is");
        let said = page.said(&id);
        let (state, reason) = if case == "left" { ("refused", json!("left")) } else { ("cancelled", Value::Null) };
        assert_eq!((said["state"].as_str(), &said["reason"]), (Some(state), &reason), "{case}: a page that comes back hears it");
        assert_eq!(page.machine.asked(), []);
    }
}

/// Trap 6: a browser asks from a hidden tab once a minute or less often. Such a page is there.
#[test]
fn a_page_in_a_hidden_tab_keeps_its_message() {
    let page = Page::new("hidden-tab");
    page.says(&[(ON, None, 1, None)]);
    let id = page.ask(NEXT, "Hello");
    for _ in 0..5 {
        page.later(200);
        assert_eq!(page.state(&id), "waiting");
    }
}

/// «Отменить» comes too late for an answer under way: it changes nothing and says so.
#[test]
fn an_answer_under_way_is_not_taken_back() {
    let page = Page::new("late-cancel");
    page.machine.hold();
    let id = page.ask(ON, "Hello");
    page.machine.reached(1);
    assert_eq!(page.desk().cancel(&json!({"id": id})).unwrap()["state"], "running");
    page.machine.go();
    assert_eq!(page.over_with(&id)["state"], "done");
    assert_eq!(page.desk().cancel(&json!({"id": id})).unwrap()["state"], "done");
}

#[test]
fn a_group_message_and_the_queue_name_both_machines_in_the_page_language() {
    let page = Page::new("other-machine");
    let why =
        rules::AppError::with_status("other machine", 502).said("driverOtherMachine", [("host", "Studio"), ("other", "Lab")]);
    *page.stand.hands.0.refusal.lock().unwrap() = Some(why);
    let id = page.ask(NEXT, "Hello");
    page.until("it is over", |page| page.state(&id) != "waiting");
    for said in [page.said(&id), page.row(NEXT)["waits"].clone()] {
        assert_eq!(said["key"], "driverOtherMachine", "{said}");
        assert_eq!(said["params"], json!({"host":"Studio","other":"Lab"}));
    }
}

/// Requirement 6: each way a message gets no answer is said by its reason and in words.
#[test]
fn a_message_that_gets_no_answer_says_why() {
    let refused = |page: &Page, id: &str, reason: &str| {
        let said = page.said(id);
        assert_eq!((&said["state"], &said["reason"]), (&json!("refused"), &json!(reason)), "{said}");
        assert_eq!(page.row_waiting(NEXT), 0, "it waits no more");
        said["error"].as_str().unwrap().to_string()
    };

    let page = Page::new("start-fails");
    page.stand.hands.0.starts.lock().unwrap().push_back(Err("the model file is not there".to_string()));
    let id = page.ask(NEXT, "Hello");
    page.until("it is over", |page| page.state(&id) != "waiting");
    assert_eq!(refused(&page, &id, "failed"), "the model file is not there");
    let again = page.ask(NEXT, "Hello");
    assert_eq!(refused(&page, &again, "failed"), "the model file is not there", "as a program hears it while it is said");

    let page = Page::new("stopped-as-it-loads");
    let id = page.ask(NEXT, "Hello");
    page.until("it is asked to start", |page| page.hands().contains(&format!("start {NEXT}")));
    *page.stand.hands.0.ready.lock().unwrap() = Some(Readiness::Stopped);
    page.until("it is over", |page| page.state(&id) != "waiting");
    assert_eq!(refused(&page, &id, "failed"), format!("{NEXT} was stopped while it was loading"));
    assert_eq!(page.said(&id)["key"], "onDemandWhyStopped", "its page says it in the reader's language (#755)");

    let stand = Stand::new("page-fits-no-card");
    stand.measure(NEXT, 99_999, 4_096);
    let page = Page::over(stand, Page::one_card, &[ON]);
    let id = page.ask(NEXT, "Hello");
    page.seconds(2);
    assert!(refused(&page, &id, "failed").contains("GPU 0"), "{}", page.said(&id));

    let page = Page::new("group-off");
    let id = page.ask(NEXT, "Hello");
    page.stand.switch(false).unwrap();
    page.second();
    assert!(refused(&page, &id, "off").contains("is off"));

    let page = Page::new("taken-out");
    let id = page.ask(NEXT, "Hello");
    OnDemandGroups::of(&page.stand.app).remove(&json!({"groupId": page.stand.group(), "cellId": NEXT})).unwrap();
    page.second();
    assert!(refused(&page, &id, "removed").contains(NEXT));

    let page = Page::new("deleted");
    let id = page.ask(NEXT, "Hello");
    assert!(ServerCells::of(&page.stand.app).delete_slot(NEXT));
    page.second();
    assert!(refused(&page, &id, "deleted").contains(NEXT));
}

/// Issue #761: a message waits for no machine that is silent, one that waits already too, and says which one it is. The door of before says the same,
/// and not that the model is off its card.
#[test]
fn a_message_to_a_model_of_a_silent_machine_is_refused_at_once() {
    let page = Page::new("silent-machine");
    page.says(&[(ON, None, 1, None)]);
    let waiting = page.ask(NEXT, "Hello");
    page.stand.pass(178);
    page.second();
    assert_eq!(page.state(&waiting), "waiting", "the machine's last report still speaks");
    page.second();
    let now = [page.ask(NEXT, "Hello"), page.ask(ON, "Hello")];
    for id in now.iter().chain([&waiting]) {
        let said = page.said(id);
        assert_eq!((&said["state"], &said["reason"]), (&json!("refused"), &json!("silent")), "{said}");
        assert!(said["error"].as_str().unwrap().contains("the machine hotel does not report"), "{said}");
    }
    let refused = page.desk().hold(ON).map(|_| ()).unwrap_err();
    assert!(refused.message.contains("the machine hotel does not report"), "{}", refused.message);
    page.heard();
    assert!(page.desk().hold(ON).unwrap().is_some(), "negative: heard again");
    let again = page.ask(ON, "Hello");
    page.second();
    assert_eq!(page.over_with(&again)["state"], "done");
}

/// Trap 19 of #751: a message to a model of unknown size takes the card as a program's request does, the one on it first. It did not start
/// even so: the next message hears why at once, and what a person can do, and nobody is taken off the card for it.
#[test]
fn a_message_to_a_model_of_unknown_size_empties_the_card_once() {
    let page = Page::new("unknown-size");
    page.stand.app.admin.saving(|doc| doc["topology"]["serverSlots"][NEXT].as_object_mut().unwrap().remove("lastRun"));
    let id = page.ask(NEXT, "Hello");
    page.until("the next one is asked to start", |page| page.hands().len() == 2);
    assert_eq!(page.hands(), [format!("stop {ON}"), format!("start {NEXT}")]);
    *page.stand.hands.0.ready.lock().unwrap() = Some(Readiness::Failed("CUDA error: out of memory".to_string()));
    page.second();
    assert_eq!((&page.said(&id)["state"], &page.said(&id)["error"]), (&json!("refused"), &json!("CUDA error: out of memory")));
    page.machine.runs(&[ON]);
    page.later(100);
    page.seconds(2);
    let again = page.ask(NEXT, "Hello");
    let said = page.said(&again);
    assert_eq!((&said["state"], &said["reason"]), (&json!("refused"), &json!("failed")), "{said}");
    let words = said["error"].as_str().unwrap();
    assert!(words.starts_with("CUDA error: out of memory") && words.contains("switch the group off and on"), "{words}");
    page.seconds(5);
    assert_eq!(page.hands().iter().filter(|done| **done == format!("stop {ON}")).count(), 1, "{:?}", page.hands());
}

/// The wait's limit is the programs' own, `queueLimitSec`; nought is no limit.
#[test]
fn a_message_waits_as_long_as_a_program_s_request_may() {
    for (limit, state) in [(100, "refused"), (0, "waiting")] {
        let page = Page::new(&format!("limit-{limit}"));
        page.limit(limit);
        page.says(&[(ON, None, 1, None)]);
        let id = page.ask(NEXT, "Hello");
        page.later(99);
        assert_eq!(page.state(&id), "waiting");
        page.seconds(1);
        let said = page.said(&id);
        assert_eq!(said["state"], state, "{limit}: {said}");
        if state == "refused" {
            assert_eq!((&said["reason"], &said["limitSeconds"]), (&json!("limit"), &json!(100)));
            assert_eq!(page.hands(), Vec::<String>::new());
        }
    }
}

/// A message whose model got its card in the very pass its limit ran out in goes, as a program's request does (`proxy/src/admission.rs`).
#[test]
fn a_card_that_comes_with_the_limit_answers() {
    let page = Page::new("limit-and-card");
    page.limit(100);
    page.says(&[(ON, None, 1, None)]);
    let id = page.ask(NEXT, "Hello");
    page.machine.runs(&[NEXT]);
    page.later(150);
    assert_eq!(page.over_with(&id)["state"], "done", "{}", page.said(&id));
}

/// Two tabs write to one model, and both are answered: each by its own number.
#[test]
fn two_messages_of_one_model_are_both_answered() {
    let page = Page::new("two-messages");
    let since = page.now();
    let one = page.ask(NEXT, "One");
    page.second();
    let other = page.ask(NEXT, "Other");
    assert_ne!(one, other);
    let queue = page.row(NEXT)["queue"].take();
    assert_eq!((&queue["waiting"], &queue["waitingSince"]), (&json!(2), &json!(since)), "since the first of them");
    page.swapped_to(NEXT);
    page.until("both went", |page| page.state(&one) != "waiting" && page.state(&other) != "waiting");
    assert_eq!((page.over_with(&one)["state"].as_str(), page.over_with(&other)["state"].as_str()), (Some("done"), Some("done")));
    let mut asked: Vec<Value> = page.machine.asked().into_iter().map(|(_, text)| text).collect();
    asked.sort_by_key(ToString::to_string);
    assert_eq!(asked, [json!("One"), json!("Other")]);
    assert_eq!(page.row(NEXT)["queue"]["running"], 0);
}

/// Two groups of one machine, a card each: each message brings its own model onto its own card.
#[test]
fn messages_to_two_models_of_two_cards_bring_each_onto_its_own() {
    let (page, big, wide) = Page::of_two_cards("two-cards");
    let (vllm, small) = (page.ask(cards::VLLM, "Hello"), page.ask(cards::SMALL, "Hello"));
    page.stand.ready();
    page.until("both are asked to start", |page| {
        let asked = [cards::VLLM, cards::SMALL].map(|cell| (cell, page.hands().contains(&format!("start {cell}"))));
        asked.iter().filter(|(_, started)| *started).for_each(|(cell, _)| page.machine.brings_up(cell));
        asked.iter().all(|(_, started)| *started)
    });
    page.until("both went", |page| page.state(&vllm) != "waiting" && page.state(&small) != "waiting");
    for (id, cell) in [(&vllm, cards::VLLM), (&small, cards::SMALL)] {
        assert_eq!(page.over_with(id)["answer"]["text"], format!("Hello from {cell}"));
    }
    assert_eq!(holder_ids(&cards::lane(&page.stand, &big, 1)), [cards::VLLM]);
    assert_eq!(holder_ids(&cards::lane(&page.stand, &wide, 0)), [cards::SMALL]);
}

/// Trap 1: the proxy writes its file every 5 s while nothing changes, and a message that came since is in the rule's reading already, its
/// share said apart: Routing takes the programs' own from the proxy. The moment stays the proxy's.
#[test]
fn a_message_is_in_the_reading_before_the_proxy_writes_again() {
    let page = Page::new("proxy-cache");
    page.says(&[(NEXT, Some(990.0), 0, None)]);
    page.second();
    assert_eq!(page.row(NEXT)["queue"], json!({"waiting": 1, "waitingSince": 990.0, "running": 0, "lastDoneAt": null}));
    let written = page.now();
    page.stand.pass(3);
    page.ask(NEXT, "Hello");
    let mine = json!({"waiting": 1, "waitingSince": page.now(), "running": 0});
    assert_eq!(
        page.row(NEXT)["queue"],
        json!({"waiting": 2, "waitingSince": 990.0, "running": 0, "lastDoneAt": null, "page": mine})
    );
    let demand = crate::fleet::on_demand::demand::ProxyDemand::of(&page.stand.app).read().unwrap();
    assert_eq!(demand.at, written, "when the proxy wrote it, not when the message came");
    let since = page.now();
    page.says(&[(NEXT, Some(since + 1.0), 0, None)]);
    page.second();
    assert_eq!(page.row(NEXT)["queue"]["waitingSince"], since, "since the message, where it is the older one");
}

/// Trap 2: a proxy that says nothing decides nothing. The message waits, no card changes, and the model on its card still answers.
#[test]
fn while_the_proxy_is_silent_no_card_changes_and_the_model_on_it_answers() {
    let page = Page::new("silent-proxy");
    page.stand.pass(16);
    let waits = page.ask(NEXT, "Hello");
    for _ in 0..80 {
        page.stand.pass(1);
        page.heard();
        page.stand.tick();
        page.desk().pass();
    }
    assert_eq!((page.state(&waits).as_str(), page.hands()), ("waiting", Vec::new()));
    assert_eq!(page.row(NEXT)["queue"], Value::Null);
    let id = page.ask(ON, "Hello");
    assert_eq!(page.over_with(&id)["state"], "done");
}

/// Trap 8: only a running cell says whether it reads pictures, so a message with one is refused when it goes, not when it comes.
#[test]
fn a_picture_is_refused_when_the_message_goes_if_the_model_reads_none() {
    let page = Page::new("picture");
    let mut body = Page::body(NEXT, "What is this?");
    body["attachments"] = json!([{"name": "shot.png", "type": "image/png", "data": "UklGRg=="}]);
    let id = page.desk().ask(body).unwrap()["id"].as_str().unwrap().to_string();
    page.swapped_to(NEXT);
    *page.machine.nodes.lock().unwrap() =
        vec![json!({"id": NEXT, "running": true, "phase": "running", "pid": 7, "modalities": {"vision": false}})];
    page.until("it is over", |page| !["waiting", "running"].contains(&page.state(&id).as_str()));
    let said = page.said(&id);
    assert_eq!((&said["state"], &said["reason"]), (&json!("refused"), &json!("cell")), "{said}");
    assert!(said["error"].as_str().unwrap().contains("does not read pictures"), "{said}");
    assert_eq!(page.machine.asked(), []);
}

/// What a cell answers of itself is an answer, as at the door of before: a refusal of its own is in `answer.error`. So comes that of a picture
/// where the machine's report does not say what the model reads: the message goes, and the model says it.
#[test]
fn a_refusal_of_the_model_itself_is_its_answer() {
    let page = Page::new("own-refusal");
    let mut body = Page::body(ON, "What is this?");
    body["attachments"] = json!([{"name": "shot.png", "type": "image/png", "data": "UklGRg=="}]);
    let id = page.desk().ask(body).unwrap()["id"].as_str().unwrap().to_string();
    let said = page.over_with(&id);
    assert_eq!((&said["state"], &said["answer"]["status"]), (&json!("done"), &json!(500)), "{said}");
    assert!(said["answer"]["error"].as_str().unwrap().contains("image input is not supported"), "{said}");
    assert_eq!(page.machine.asked().len(), 1);
}

/// A cell that does not answer at all is a refusal of the message, in words.
#[test]
fn a_cell_that_does_not_answer_is_said_in_words() {
    let page = Page::new("no-answer");
    page.stand.app.admin.change(|doc| {
        // The scout's door is shut: nothing listens there.
        Topology::of(doc).hosts()["hotel"]["agentUrl"] = json!("http://127.0.0.1:9");
        Topology::of(doc).hosts()["hotel"]["llamaNodes"][0]["ready"] = json!({"at": 900});
    });
    let id = page.ask(ON, "Hello");
    let said = page.over_with(&id);
    assert_eq!((&said["state"], &said["reason"]), (&json!("refused"), &json!("cell")), "{said}");
    assert!(said["error"].as_str().unwrap().contains("did not answer"), "{said}");
}

/// A model started by hand is on its card from its first second, and loads there for a while: the message waits until it answers its health.
#[test]
fn a_message_waits_for_a_model_that_still_loads() {
    let page = Page::new("by-hand");
    page.says(&[(ON, None, 1, None)]);
    let (id, other) = (page.ask(NEXT, "Hello"), page.ask(NEXT, "Hello from another tab"));
    page.machine.loading.lock().unwrap().insert(NEXT.to_string());
    page.machine.runs(&[NEXT]);
    page.says(&[]);
    page.seconds(10);
    assert_eq!(page.row(NEXT)["mark"], "open", "the rule takes it for a resident of the card");
    assert_eq!((page.state(&id).as_str(), page.machine.asked()), ("waiting", Vec::new()));
    let before = page.healths(NEXT);
    page.second();
    let asked = page.healths(NEXT) - before;
    assert_eq!((page.state(&other).as_str(), asked), ("waiting", 1), "one question a pass for both messages");
    page.machine.loading.lock().unwrap().clear();
    page.second();
    assert_eq!(page.over_with(&id)["state"], "done");
}

/// The message is kept by its assembly, not by the name programs know it by: a new name changes the output's id, and the message goes on.
#[test]
fn a_model_renamed_while_a_message_waits_is_still_brought() {
    let page = Page::new("renamed");
    let before = page.stand.output(NEXT);
    let id = page.ask(NEXT, "Hello");
    page.stand.app.admin.change(|doc| {
        Topology::of(doc).find_slot(NEXT).unwrap()["config"]["MODEL_NAME"] = json!("sierra-renamed");
    });
    assert_ne!(page.stand.output(NEXT), before);
    page.swapped_to(NEXT);
    page.until("it went", |page| page.state(&id) != "waiting");
    assert_eq!(page.over_with(&id)["state"], "done");
}

/// The assembly moved to another group switched on: the message waits there.
#[test]
fn a_message_follows_its_model_into_another_group() {
    let (page, big, wide) = Page::of_two_cards("moved");
    let id = page.ask(cards::SMALL, "Hello");
    page.stand.app.admin.change(|doc| {
        let groups = &mut doc["topology"][OnDemandGroups::SECTION];
        groups[&wide]["cellIds"] = json!([cards::WIDE]);
        groups[&big]["cellIds"] = json!([cards::BIG, cards::VLLM, cards::SMALL]);
    });
    page.second();
    assert_eq!(page.state(&id), "waiting");
    assert_eq!(cards::said(&page.stand, &big, cards::SMALL)["queue"]["page"]["waiting"], 1);
}

/// Trap 11 and requirement 10: a model of no group, and one of a group switched off, talk as they did, and nothing is counted of them; the
/// messages' door is not theirs.
#[test]
fn models_outside_a_group_switched_on_talk_as_before() {
    let page = Page::new("outside");
    page.machine.runs(&[LONE]);
    page.heard();
    let said = page.desk().at_once(Page::body(LONE, "Hello")).unwrap();
    assert_eq!(said["text"], format!("Hello from {LONE}"));
    assert!(page.stand.app.on_demand.pages.demand().is_empty(), "negative: nothing is counted of a model of no group");
    page.machine.runs(&[]);
    page.heard();
    assert_eq!(page.desk().ask(Page::body(LONE, "Hello")).unwrap_err().status, 409);
    let stopped = page.desk().at_once(Page::body("c0a1b2c99", "Hello")).unwrap_err();
    assert!(stopped.message.contains("the board has no config of cell"), "the words of before: {}", stopped.message);

    let page = Page::new("switched-off");
    page.stand.switch(false).unwrap();
    assert_eq!(page.desk().at_once(Page::body(ON, "Hello")).unwrap()["text"], format!("Hello from {ON}"));
    assert!(page.stand.app.on_demand.pages.demand().is_empty());
    let refused = page.desk().ask(Page::body(ON, "Hello")).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("is off"), "{}", refused.message);
    let stopped = page.desk().at_once(Page::body(NEXT, "Hello")).unwrap_err();
    assert!(stopped.message.contains("start it first"), "the words of before: {}", stopped.message);
}

/// What cannot be sent is refused as it comes, before anything waits for it.
#[test]
fn a_message_that_cannot_be_sent_is_refused_at_once() {
    let page = Page::new("faults");
    let refused = |body: Value| page.desk().ask(body).unwrap_err();
    assert_eq!(refused(Page::body(NEXT, "")).status, 400);
    assert_eq!(refused(Page::body("", "Hello")).status, 400);
    assert_eq!(refused(Page::body(NEXT, &"a".repeat(20_001))).status, 413);
    let mut spoken = Page::body(NEXT, "Hello");
    spoken["mode"] = json!("speech");
    assert!(refused(spoken).message.contains("does not answer speech"), "a llama.cpp cell writes, it does not speak");
    let mut packed = Page::body(NEXT, "Read this");
    packed["attachments"] = json!([{"name": "report.zip", "type": "application/zip", "data": "UEsD/w=="}]);
    assert!(refused(packed).message.contains("neither text nor a picture"), "no card changes for a file no model reads");
    for odd in
        [json!("m1"), json!("mAAAA/BBBB+CCCC=="), json!("xAbCdEfGhIjKlMnOp"), json!(format!("m{}", "a".repeat(65))), json!(17)]
    {
        let mut numbered = Page::body(NEXT, "Hello");
        numbered["id"] = odd.clone();
        assert!(refused(numbered).message.contains("the number of a message"), "{odd}: no number of a page's own");
    }
    assert_eq!(page.row(NEXT)["queue"]["page"], Value::Null);
    assert_eq!(page.desk().cancel(&json!({})).unwrap_err().status, 400);
}

/// An engine of no catalog is only tried with words (`ownLine.tryTextChat`): its model is brought for them as any other of the group, and a
/// picture is refused as it comes: no start of the model would have it read one.
#[test]
fn a_model_only_tried_with_words_is_brought_for_them() {
    let page = Page::new("trial");
    let file = "Example/vendor/IQ4_XS/model.gguf";
    let path = page.stand.app.models_dir().join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"GGUF").unwrap();
    ModelList::of(&page.stand.app).rows();
    page.stand.app.admin.change(|doc| {
        let line = json!({"command": "{home}/run --port {port} --model {model}", "health": "/health"});
        let put = json!({"engine": "example-server", "version": {"kind": "exact", "value": "v1"}, "launch": line});
        let number = EngineIds::put(doc, &page.stand.app.runners, &put).unwrap()["engineId"]["number"].clone();
        let mut topology = Topology::of(doc);
        let slot = topology.find_slot(NEXT).unwrap();
        slot["engineId"] = number;
        slot["config"] =
            json!({"RUNNER": "example-server", "MODEL_FILE": file, "MODEL_NAME": "sierra-b", "ENV": "CUDA_VISIBLE_DEVICES=0"});
    });
    let mut seen = Page::body(NEXT, "What is this?");
    seen["attachments"] = json!([{"name": "shot.png", "type": "image/png", "data": "UklGRg=="}]);
    let refused = page.desk().ask(seen).unwrap_err();
    assert_eq!(refused.status, 400);
    assert!(refused.message.contains("does not read pictures"), "{}", refused.message);
    let id = page.ask(NEXT, "Hello");
    assert_eq!(page.state(&id), "waiting");
    page.swapped_to(NEXT);
    page.until("it went", |page| page.state(&id) != "waiting");
    assert_eq!(page.over_with(&id)["answer"]["text"], format!("Hello from {NEXT}"));
}

/// Trap 9: the controller started again and knows no number of before.
#[test]
fn a_number_the_controller_does_not_know_is_said_so() {
    let page = Page::new("unknown");
    assert_eq!(page.said("m-of-before"), json!({"id": "m-of-before", "state": "unknown"}));
    assert_eq!(page.desk().cancel(&json!({"id": "m-of-before"})).unwrap()["state"], "unknown");
}

/// The page gives its message the number (#772), so it can ask after a message whose answer was lost. A browser tries a connection that broke
/// once more by itself: the message come twice waits once, is answered once, and its copy is told what became of it, even late.
#[test]
fn a_message_come_twice_under_one_number_is_one() {
    let page = Page::new("twice");
    page.says(&[(ON, None, 1, None)]);
    let number = Page::NUMBER;
    assert_eq!(page.said(number)["state"], "unknown", "before it came");
    let first = page.desk().ask(Page::numbered(NEXT, "Hello")).unwrap();
    assert_eq!(first, json!({"id": number, "cellId": NEXT, "state": "waiting", "waitedSeconds": 0.0}));
    page.seconds(3);
    assert_eq!(page.desk().ask(Page::numbered(NEXT, "Hello")).unwrap()["waitedSeconds"], 3.0, "it is the one that waits");
    assert_eq!(page.row_waiting(NEXT), 1);
    page.says(&[(ON, None, 0, Some(page.now()))]);
    page.swapped_to(NEXT);
    page.until("it went", |page| page.state(number) != "waiting");
    assert_eq!(page.over_with(number)["state"], "done");
    page.stand.switch(false).unwrap();
    let late = page.desk().ask(Page::numbered(NEXT, "Hello")).unwrap();
    assert_eq!(late["answer"]["text"], format!("Hello from {NEXT}"), "its answer is there, whatever became of the group");
    assert_eq!(page.machine.asked(), [(NEXT.to_string(), json!("Hello"))], "the model was asked once");
}

/// «Отменить» and a closed page may overtake the message itself: its pictures take their time. Taken back by its number before it came, it waits
/// for nobody when it does.
#[test]
fn a_message_taken_back_before_it_came_waits_for_nobody() {
    let page = Page::new("back-first");
    let taken = json!({"id": Page::NUMBER, "state": "cancelled"});
    assert_eq!(page.desk().cancel(&json!({"id": Page::NUMBER})).unwrap(), taken);
    assert_eq!(page.desk().ask(Page::numbered(NEXT, "Hello")).unwrap(), taken);
    assert_eq!(page.said(Page::NUMBER), taken, "a page that comes back hears it");
    page.seconds(30);
    assert_eq!((page.row_waiting(NEXT), page.hands()), (0, Vec::new()), "no card changes for it");
    assert_eq!(page.machine.asked(), []);
    page.later(3_601);
    assert_eq!(page.state(Page::NUMBER), "unknown", "an hour later the desk keeps no word of it");
}

/// The numbers taken back so are bounded as the ends are: the oldest go first.
#[test]
fn the_oldest_numbers_taken_back_go_first() {
    let messages = PageMessages::default();
    let number = |at: usize| format!("m{at:016}");
    for at in 0..=PageMessages::KEPT_ENDS {
        messages.cancel(&number(at), at as f64);
    }
    let state = |at: usize| messages.said(&number(at), 100.0)["state"].as_str().unwrap().to_string();
    assert_eq!((state(0).as_str(), state(1).as_str()), ("unknown", "cancelled"));
    assert_eq!(state(PageMessages::KEPT_ENDS), "cancelled");
}

/// Two copies of one message, or a message and its «Отменить», may come at the same moment: the first look at the number says nothing of the other
/// one yet. The queue looks at it once more, under its own lock.
#[test]
fn a_number_known_by_the_time_it_is_queued_is_not_queued_again() {
    let messages = PageMessages::default();
    let queue = |id: &str, text: &str, now: f64| messages.queue(id, "c1", json!({"text": text}), now, false).unwrap();
    queue(Page::NUMBER, "Hello", 1.0);
    queue(Page::NUMBER, "Hello", 2.0);
    let waiting = || messages.waiting().iter().map(|message| (message.id.clone(), message.since)).collect::<Vec<_>>();
    assert_eq!(waiting(), [(Page::NUMBER.to_string(), 1.0)], "the copy does not take the first one's place in the queue");
    messages.cancel("mTakenBackFirst01", 3.0);
    queue("mTakenBackFirst01", "Hello", 3.0);
    assert_eq!(waiting().len(), 1, "nobody waits for the one taken back");
}

/// Trap 7: the messages that wait hold no thread, and are bounded by their number and by their size.
#[test]
fn waiting_messages_hold_no_thread_and_are_bounded() {
    let page = Page::new("bounded");
    page.says(&[(ON, None, 1, None)]);
    let ids: Vec<String> = (0..PageMessages::UNDER_WAY).map(|_| page.ask(NEXT, "Hello")).collect();
    page.stand.pass(1);
    page.stand.proxy(&page.says.lock().unwrap());
    page.stand.tick();
    assert!(page.desk().pass().is_empty(), "no thread is started for a message that waits");
    let refused = page.desk().ask(Page::body(NEXT, "One more")).unwrap_err();
    assert_eq!((refused.status, refused.said.as_ref().map(|said| said.key)), (503, Some("pageTalkFull")));
    page.desk().cancel(&json!({"id": ids[0]})).unwrap();
    page.ask(NEXT, "In its place");

    let messages = PageMessages::default();
    let half = json!({"text": "a".repeat(PageMessages::MOST_BYTES / 2)});
    let (first, _) =
        (messages.keep("c1", half.clone(), 1.0).unwrap(), messages.keep("c1", json!({"text": "short"}), 1.0).unwrap());
    assert_eq!(messages.keep("c1", half.clone(), 1.0).unwrap_err().status, 503, "past its share of memory");
    messages.cancel(&first, 2.0);
    messages.keep("c1", half, 2.0).unwrap();
}

/// The bound counts the messages that wait and the answers under way, never the answers already given: a live talk with a working model is
/// not cut short at its 33rd message.
#[test]
fn a_long_talk_with_a_working_model_meets_no_bound() {
    let page = Page::new("long-talk");
    let mut ids = Vec::new();
    for at in 0..40 {
        let id = page.ask(ON, &format!("Message {at}"));
        assert_eq!(page.over_with(&id)["state"], "done", "message {at}");
        ids.push(id);
    }
    assert_eq!(page.machine.asked().len(), 40);
    assert_eq!(page.state(&ids[39]), "done");
    page.later(3_601);
    assert_eq!(page.state(&ids[39]), "unknown", "an hour later the desk keeps none of them");
}

/// The answers given have a bound of their own: the oldest go first, by their number, by their size, and an hour after they were given.
#[test]
fn the_oldest_answers_go_first() {
    let messages = Arc::new(PageMessages::default());
    let clock = HandClock::at(1_000);
    let shared: Arc<dyn Clock> = clock.clone();
    let answer = |words: usize| {
        clock.pass(1);
        let id = messages.keep("c1", json!({"text": "Hello"}), clock.epoch()).unwrap();
        let (_, talking) = messages.take(&shared, &id, || true).unwrap();
        talking.end(MessageEnd::Answered(json!({"text": "a".repeat(words)})));
        id
    };
    let state = |id: &str| messages.said(id, clock.epoch())["state"].as_str().unwrap().to_string();
    let first = answer(10);
    let rest: Vec<String> = (0..PageMessages::KEPT_ENDS).map(|_| answer(10)).collect();
    assert_eq!((state(&first).as_str(), state(&rest[0]).as_str()), ("unknown", "done"), "one more than is kept");
    let long = answer(PageMessages::MOST_BYTES);
    assert_eq!(
        (state(rest.last().unwrap()).as_str(), state(&long).as_str()),
        ("unknown", "done"),
        "the newest is never the one let go"
    );
    clock.pass(3_599);
    messages.let_go(clock.epoch());
    assert_eq!(state(&long), "done");
    clock.pass(2);
    messages.let_go(clock.epoch());
    assert_eq!(state(&long), "unknown", "an hour after it was given");
}

/// A thread that stops before it says how the answer ended — a panic — leaves no message running for ever, and no card kept for it.
#[test]
fn an_answer_broken_off_is_said_and_frees_its_card() {
    let messages = Arc::new(PageMessages::default());
    let clock: Arc<dyn Clock> = HandClock::at(1_000);
    let id = messages.keep(ON, json!({"text": "Hello"}), 1_000.0).unwrap();
    let (body, talking) = messages.take(&clock, &id, || true).unwrap();
    assert_eq!(body, json!({"text": "Hello"}));
    assert_eq!(messages.said(&id, 1_000.0)["state"], "running");
    assert!(messages.take(&clock, &id, || true).is_none(), "negative: a message goes once");
    let broke = std::thread::spawn(move || {
        let _talking = talking;
        panic!("the test breaks the answer off");
    });
    assert!(broke.join().is_err());
    let said = messages.said(&id, 1_000.0);
    assert_eq!((&said["state"], &said["reason"]), (&json!("refused"), &json!(RefusedWhy::Cell.code())), "{said}");
    assert_eq!(messages.demand()[ON].running, 0);
}

/// The door of before keeps its words and its shape: what `CellTalk` answers is what comes back.
#[test]
fn the_door_of_before_answers_as_it_did() {
    let page = Page::new("door-of-before");
    let body = Page::body(ON, "Hello");
    let (mut counted, mut plain) =
        (page.desk().at_once(body.clone()).unwrap(), CellTalk::of(&page.stand.app).talk(body).unwrap());
    for said in [&mut counted, &mut plain] {
        said["ms"] = Value::Null;
    }
    assert_eq!(counted, plain);
}

/// The doors over HTTP, as a page asks them. They are an admin's: a talk with a model is no one else's to read.
#[test]
fn a_page_asks_the_doors_as_an_admin() {
    const MESSAGE: &str = "/api/cell-talk/message";
    const CANCEL: &str = "/api/cell-talk/message/cancel";
    let page = Page::new("doors");
    page.says(&[(ON, None, 1, None)]);
    let (admin, viewer) = (page.signed("admin"), page.signed("viewer"));
    let hello = Page::body(NEXT, "Hello");
    let (status, said) = page.over_http(&admin, MESSAGE, Some(&hello));
    let id = said["id"].clone();
    let waits = json!({"ok": true, "id": id, "cellId": NEXT, "state": "waiting", "waitedSeconds": 0.0});
    assert_eq!((status, &said), (200, &waits));
    let asked = format!("{MESSAGE}?id={}", id.as_str().unwrap());
    assert_eq!(page.over_http(&admin, &asked, None), (200, waits));
    let taken = json!({"id": id});
    let refused = json!({"error": "read-only account", "key": "accountOnlyReads", "params": {}});
    let unread = json!({"error": "read-only account", "key": "onlyAdminSees", "params": {"path": MESSAGE}});
    for (target, body, said) in
        [(asked.as_str(), None, &unread), (MESSAGE, Some(&hello), &refused), (CANCEL, Some(&taken), &refused)]
    {
        assert_eq!(page.over_http(&viewer, target, body), (403, said.clone()), "{target}");
    }
    let (status, said) = page.over_http(&admin, CANCEL, Some(&taken));
    assert_eq!((status, &said["state"]), (200, &json!("cancelled")));
    assert_eq!(page.over_http(&admin, MESSAGE, None), (400, json!({"error": "id is required"})));
    let (status, said) = page.over_http(&admin, "/api/cell-talk", Some(&Page::body(ON, "Hello")));
    assert_eq!((status, &said["text"]), (200, &json!(format!("Hello from {ON}"))), "the door of before");
    let (status, said) = page.over_http(&admin, "/api/cell-talk", Some(&hello));
    assert_eq!((status, &said["key"]), (409, &json!("cellTalkNotOnCard")), "which asks the desk too: {said}");
}

impl Page {
    /// The session of an account of `role`, as its browser sends it.
    fn signed(&self, role: &str) -> String {
        let (app, pass) = (&self.stand.app, "a-long-password");
        app.auth.create_user(role, pass, role, 1).unwrap();
        let account = app.auth.verify_login(role, pass, "127.0.0.1", app.now()).unwrap();
        format!("Cookie: caravan_session={}\r\n", app.auth.open_session(&account, "127.0.0.1", "test", app.now_whole()).unwrap())
    }

    /// The status and the answer of a request through the session guard, the route table and the handler: a POST of `body`, else a GET.
    fn over_http(&self, cookie: &str, target: &str, body: Option<&Value>) -> (u16, Value) {
        let method = if body.is_some() { "POST" } else { "GET" };
        let body = body.map_or_else(String::new, Value::to_string);
        let raw = format!(
            "{method} {target} HTTP/1.1\r\nHost: board\r\n{cookie}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let reply = ServedOnce::answer(&self.stand.app, &AllRoutes::table().unwrap(), &raw).unwrap();
        let (head, text) = reply.split_once("\r\n\r\n").unwrap();
        (head.split_whitespace().nth(1).unwrap().parse().unwrap(), serde_json::from_str(text).unwrap())
    }

    /// How many messages of pages wait for `cell`; none where its group has it no more.
    fn row_waiting(&self, cell: &str) -> usize {
        self.stand.app.on_demand.pages.demand().get(cell).map_or(0, |asked| asked.waiting)
    }

    /// The programs' limit of a wait, as the operator sets it (`policy.queueLimitSec`).
    fn limit(&self, seconds: i64) {
        ProxiesConfig::of(&self.stand.app)
            .change(|payload| {
                payload["policy"]["queueLimitSec"] = json!(seconds);
                Ok(())
            })
            .unwrap();
    }
}

impl Page {
    fn check(&self, cell: &str) -> String {
        self.check_each(&[cell]).remove(0)
    }

    /// A check of these builds, one task each.
    fn check_each(&self, cells: &[&str]) -> Vec<String> {
        use crate::nominations::{Book, Builds, checks::Checks};
        let app = &self.stand.app;
        let builds = Builds::snapshot(app);
        let ids: Vec<String> = cells.iter().map(|cell| builds[*cell]["id"].as_str().unwrap().to_owned()).collect();
        Book::edit(&app.nominations, |b| {
            b["tasks"]["t"] = json!({"id":"t","nomination":"code","text":"Print a tree","answer":"cedar"});
            Ok(Value::Null)
        })
        .unwrap();
        Checks::command(app, &json!({"revision":0,"action":"start","participants":ids,"task":"t","when":"now"}), "guest")
            .unwrap();
        Checks::tick(app);
        let asked = || cells.iter().any(|cell| app.on_demand.wishes.as_saved().contains(*cell));
        Self::soon("check scheduled", || self.progress()["waiting"] == true || asked());
        ids
    }

    fn stop_check(&self) {
        use crate::nominations::checks::Checks;
        Checks::command(&self.stand.app, &json!({"action":"stop","number":1}), "guest").unwrap();
        Self::soon("stopped", || self.progress()["state"] == "stopped");
    }

    fn wait_for_check(&self) {
        self.until("the switch considered the wish", |p| {
            p.progress()["state"] == "done" || p.stand.app.on_demand.wishes.ready(ON, p.now()) == Ok(true)
        });
    }

    fn progress(&self) -> Value {
        crate::nominations::Book::read(&self.stand.app.nominations).unwrap()["check"].clone()
    }

    /// How many seconds the page says are left of the check, whose one participant has its one task ahead.
    fn seconds_left(&self) -> u64 {
        use crate::nominations::{Book, Builds, checks::Checks};
        let app = &self.stand.app;
        let book = Book::read(&app.nominations).unwrap();
        let left = Checks::page(app, &book, &book, &Builds::snapshot(app))["left"].clone();
        assert_eq!(left["people"], 1, "{left}");
        left["seconds"].as_u64().unwrap()
    }
}

/// The seconds of a task nobody has timed.
const TASK: u64 = 45;
/// Those a check gives the client of the model on the card after an answer: the slice of these groups.
const PAUSE: u64 = 60;

/// Nobody is waited for on the page of a check, and yet its model does not load: a client had an answer a moment ago (#787). The time left has the rest of that
/// pause and the start after it. What nobody can say is not added.
#[test]
fn the_time_left_has_the_pause_of_the_client_on_the_card() {
    const START: u64 = 30;
    let page = Page::new("check-rest");
    page.says(&[(ON, None, 0, Some(page.now()))]);
    page.second();
    page.check(NEXT);
    assert_eq!(page.seconds_left(), PAUSE - 1 + START + TASK);
    page.seconds(20);
    assert_eq!(page.seconds_left(), PAUSE - 21 + START + TASK);
    page.says(&[(ON, None, 0, Some(page.now()))]);
    page.second();
    assert_eq!(page.seconds_left(), PAUSE - 1 + START + TASK, "another answer meanwhile");
    page.stand.pass(20);
    assert_eq!(page.seconds_left(), START + TASK, "the proxy is silent, and nobody knows whom it answers");
    page.until("the check has the card", |page| page.hands().last() == Some(&format!("start {NEXT}")));
    assert_eq!(page.seconds_left(), START + TASK, "it loads");
    page.machine.hold();
    page.swapped_to(NEXT);
    page.heard();
    page.second();
    page.machine.reached(1);
    assert_eq!(page.seconds_left(), TASK, "it stands");
    // A client takes the card in the middle of the answer: the model is to load again, and its own client has the pause first.
    page.says(&[(ON, Some(page.now()), 0, None)]);
    page.swapped_to(ON);
    page.heard();
    page.second();
    page.says(&[(ON, None, 0, Some(page.now()))]);
    page.second();
    // Who leaves the card, and when, is said by a report of after the last change there alone.
    page.heard();
    Page::soon("the check waits for its card again", || page.seconds_left() == PAUSE - 1 + START + TASK);
    page.stop_check();
    page.machine.go();
}

/// The same of those that leave by the pause alone, whatever memory is free: the model itself, which its client has with other passes than the check asks, the model on
/// one card of a pair that is to be cleared, and a pair that has the card.
#[test]
fn the_time_left_has_the_pause_where_no_memory_is_weighed() {
    use crate::nominations::checks::Checks;
    let own = Page::holding("check-rest-own");
    let who = own.set_up_variant(NEXT, "Two spruces in a forest");
    own.machine.runs(&[NEXT]);
    own.heard();
    own.second();
    let start = json!({"revision": 1, "action": "start", "participants": [who], "task": "t", "when": "now"});
    let pairs = [("check-rest-pair", cards::SMALL, NEXT), ("check-rest-by-pair", ON, cards::SMALL)];
    let of_pairs = pairs.map(|(name, on, next)| {
        let page = Page::of_a_pair(name);
        OnDemandGroups::of(&page.stand.app).change(&json!({"groupId": page.stand.group(), "sliceMinutes": 1})).unwrap();
        page.machine.runs(&[on]);
        page.heard();
        page.second();
        (page, on, next, None)
    });
    for (page, on, next, order) in [(own, NEXT, NEXT, Some(start))].into_iter().chain(of_pairs) {
        page.says(&[(on, None, 0, Some(page.now()))]);
        page.second();
        if let Some(order) = order {
            Checks::command(&page.stand.app, &order, "guest").unwrap();
            Checks::tick(&page.stand.app);
            Page::soon("the check asks for its model", || page.stand.app.on_demand.wishes.ready(next, page.now()) == Ok(false));
        } else {
            page.check(next);
        }
        let view = GroupView::all(&page.stand.app).remove(0);
        // absent-ok: a start nobody has measured is not counted.
        let ahead = view.cell(next).unwrap().start_seconds().unwrap_or_default() as u64 + TASK;
        assert_eq!(page.seconds_left(), PAUSE - 1 + ahead, "{on} has the card, {next} is asked for");
        page.seconds(PAUSE as usize - 5);
        assert_eq!(page.seconds_left(), 4 + ahead, "{on} has the card, {next} is asked for");
        assert!(page.hands().is_empty(), "{:?}", page.hands());
        page.until("its pause is over", |page| !page.hands().is_empty());
        assert_eq!((page.hands(), page.seconds_left()), (vec![format!("stop {on}")], ahead));
        // The check is stopped, and brings the model it found on the card back.
        page.machine.runs(&[]);
        page.heard();
        Checks::command(&page.stand.app, &json!({"action": "stop", "number": 1}), "guest").unwrap();
        Page::soon("that one is asked back", || page.stand.app.on_demand.wishes.as_saved().contains(on));
        page.swapped_to(on);
        page.heard();
        page.second();
        Page::soon("the check is over", || page.progress()["state"] == "stopped");
    }
}

#[test]
fn nomination_checks_read_the_model_and_record_only_the_grade() {
    let page = Page::new("checks");
    let id = page.check(ON);
    page.wait_for_check();
    Page::soon("mark", || page.progress()["state"] != "running" || page.machine.asked().len() == 1);
    Page::soon("done", || page.progress()["state"] != "running");
    assert_eq!(page.progress()["state"], "done", "{}", page.progress());
    let book = crate::nominations::Book::read(&page.stand.app.nominations).unwrap();
    assert_eq!(book["results"][&id]["t"]["mark"], "yes");
    assert_eq!(book["tasks"]["t"]["text"], "Print a tree");
    let question = format!("Print a tree{}", Machine::REQUEST);
    assert_eq!(page.machine.chats.lock().unwrap().as_slice(), &[(ON.into(), json!([{"role":"user","content":question}]))]);
    assert!(!book.to_string().contains("Hello from"));
}

#[test]
fn nomination_checks_stop_in_a_silent_answer() {
    let page = Page::new("checks-stop");
    page.machine.hold();
    page.check(ON);
    page.wait_for_check();
    page.machine.reached(1);
    crate::nominations::checks::Checks::command(&page.stand.app, &json!({"action":"stop","number":1}), "guest").unwrap();
    Page::soon("interruption", || page.progress()["state"] == "stopped");
    page.machine.go();
    assert_eq!(page.progress()["done"], 0);
}

#[test]
fn nomination_checks_retry_after_a_live_request_and_restore_the_first_model() {
    let page = Page::of_three("check-priority");
    page.machine.hold();
    page.check(NEXT);
    page.swapped_to(NEXT);
    page.heard();
    page.second();
    page.machine.reached(1);
    page.says(&[(LONE, Some(page.now()), 0, None)]);
    page.swapped_to(LONE);
    page.heard();
    page.says(&[(LONE, None, 1, None)]);
    page.second();
    Page::soon("the check waits for a live message", || page.progress()["waiting"] == true);
    page.later(700);
    std::thread::sleep(Duration::from_millis(450));
    assert_eq!(page.progress()["state"], "running");
    page.machine.go();
    assert_eq!(page.progress()["done"], 0);
    let id = page.ask(LONE, "A live question");
    page.until("live reply", |p| p.state(&id) == "done");
    page.says(&[]);
    page.swapped_to(NEXT);
    page.heard();
    page.second();
    // The check trusts an answer whose word of readiness is three seconds old at most: no second of the test passes before the mark stands.
    Page::soon("mark", || page.progress()["done"] == 1);
    page.swapped_to(ON);
    page.heard();
    page.second();
    Page::soon("restored", || page.progress()["state"] != "running");
    assert_eq!(page.progress()["state"], "done");
    assert_eq!(page.progress()["done"], 1);
    let question = json!(format!("Print a tree{}", Machine::REQUEST));
    assert_eq!(
        page.machine.asked(),
        [(NEXT.into(), question.clone()), (LONE.into(), json!("A live question")), (NEXT.into(), question)]
    );
}

impl Page {
    fn next_hour(&self, hour: u32) {
        let t = os::LocalTime::of(self.now() as i64).unwrap();
        let ahead = (24 + hour - t.hour) % 24;
        self.later(u64::from(if ahead == 0 { 24 } else { ahead }) * 3600 - u64::from(t.minute * 60 + t.second));
    }

    fn daily(&self) {
        use crate::nominations::{Book, Builds, checks::Checks};
        let app = &self.stand.app;
        let builds = Builds::snapshot(app);
        Book::edit(&app.nominations, |b| {
            b["tasks"]["t"] = json!({"id":"t","nomination":"code","text":"Print a tree","answer":"cedar"});
            let id = builds[NEXT]["id"].as_str().unwrap();
            b["results"][id]["t"] = json!({"mark":"yes","seconds":1.0});
            Ok(Value::Null)
        })
        .unwrap();
        Checks::command(app, &json!({"action":"night","enabled":true}), "guest").unwrap();
    }
}

#[test]
fn nomination_checks_resume_after_seven_only_the_following_night() {
    use crate::nominations::checks::Checks;
    let page = Page::new("night-window");
    let app = &page.stand.app;
    page.next_hour(0);
    page.daily();
    Checks::tick(app);
    assert!(page.progress()["queue"].is_null());
    page.next_hour(2);
    page.machine.hold();
    Checks::tick(app);
    page.until("the night is ready", |_| app.on_demand.wishes.ready(ON, app.now()) == Ok(true));
    page.machine.reached(1);
    page.next_hour(7);
    Page::soon("pause at seven", || page.progress()["state"] == "scheduled");
    assert!(page.progress()["queue"].is_null());
    page.machine.go();
    assert_eq!(page.progress()["done"], 0);
    page.next_hour(0);
    Checks::tick(app);
    assert_eq!(page.progress()["state"], "scheduled");
    page.next_hour(2);
    Checks::tick(app);
    page.wait_for_check();
    Page::soon("completed after resuming", || page.progress()["state"] == "done");
    assert_eq!(page.progress()["done"], 1);
    assert_eq!(page.machine.asked().len(), 2);
}

#[test]
fn nomination_checks_turning_nights_off_interrupts_a_daily_run() {
    use crate::nominations::checks::Checks;
    let page = Page::new("night-off");
    page.next_hour(2);
    page.daily();
    page.machine.hold();
    let app = &page.stand.app;
    Checks::tick(app);
    page.until("the night is ready", |_| app.on_demand.wishes.ready(ON, app.now()) == Ok(true));
    page.machine.reached(1);
    Checks::command(app, &json!({"action":"night","enabled":false}), "guest").unwrap();
    Page::soon("stop on switch off", || page.progress()["state"] == "stopped");
    page.machine.go();
    assert_eq!(page.progress()["done"], 0);
    page.next_hour(2);
    Checks::tick(app);
    assert_eq!(page.progress()["state"], "stopped");
}

#[test]
fn nomination_checks_leave_a_silent_machine_and_an_outside_resident_alone() {
    for reason in ["machine", "busy"] {
        let page = Page::new(&format!("check-{reason}"));
        if reason == "machine" {
            page.stand.pass(185);
            page.stand.proxy(&[]);
        } else {
            page.machine.runs(&[ON, LONE]);
            page.heard();
        }
        page.check(ON);
        Page::soon("waiting", || page.progress()["waiting"] == true);
        assert_eq!(page.progress()["state"], "running");
        page.stop_check();
        assert!(page.machine.asked().is_empty());
        assert!(page.hands().is_empty());
    }
}

#[test]
fn nomination_checks_do_not_count_card_wait_as_answer_time() {
    let page = Page::new("check-waits");
    page.machine.hold();
    page.says(&[(ON, None, 1, None)]);
    page.second();
    let id = page.check(ON);
    std::thread::sleep(Duration::from_millis(350));
    assert!(page.machine.asked().is_empty());
    page.later(360);
    page.says(&[]);
    page.second();
    page.machine.reached(1);
    assert_eq!(page.progress()["done"], 0);
    page.later(301);
    Page::soon("answer deadline", || page.progress()["state"] == "done");
    page.machine.go();
    let book = crate::nominations::Book::read(&page.stand.app.nominations).unwrap();
    assert_eq!(book["results"][&id]["t"]["mark"], "timeout");
    assert_eq!(book["results"][&id]["t"]["seconds"], 300.0);
}

#[test]
fn nomination_checks_a_failed_model_leaves_no_grade_or_body() {
    let page = Page::new("check-broken");
    page.says(&[(ON, None, 1, None)]);
    page.second();
    let who = page.check(ON);
    crate::nominations::Book::edit(&page.stand.app.nominations, |book| {
        book["tasks"]["t"]["text"] = json!("image_url");
        Ok(Value::Null)
    })
    .unwrap();
    page.machine.hold();
    page.says(&[]);
    page.wait_for_check();
    page.machine.reached(1);
    let before = page.scout.targets().len();
    page.machine.go();
    Page::soon("model did not answer", || page.progress()["state"] == "done");
    assert!(page.scout.targets()[before..].iter().any(|url| url == "/api/state"), "refresh even without a watched board");
    assert_eq!(page.progress()["missed"][who]["model"], 1);
    let book = crate::nominations::Book::read(&page.stand.app.nominations).unwrap();
    assert_eq!(book["results"], json!({}));
    assert!(!book.to_string().contains("image input is not supported"));
}

impl Page {
    fn set_up_variant(&self, cell: &str, password: &str) -> Value {
        use crate::domain::author::Author;
        use crate::nominations::{Answers, Book, Builds, Change};
        let app = &self.stand.app;
        Answers::of(app).make(password).unwrap();
        crate::tests::PinsHeld::on(app, "hotel");
        app.admin.saving(|doc| {
            doc["topology"]["serverSlots"][cell]["config"]["EXTRA_ARGS"] = json!("--loop-passes 2");
        });
        let builds = Builds::snapshot(app);
        Book::edit(&app.nominations, |book| {
            book["tasks"]["stop"] = json!({"id":"stop","nomination":"code","text":"Another tree","answer":"elm"});
            book["tasks"]["t"] = json!({"id":"t","nomination":"code","text":"Print a tree","answer":"cedar"});
            Change::apply(
                book,
                &builds,
                "participants",
                &json!({"cell":cell,"passes":3,"revision":0}),
                Author::Operator("guest"),
                1000,
            )
        })
        .unwrap()["participant"]
            .clone()
    }

    fn after_restart(&self, password: &str, who: &str) {
        use crate::nominations::{Answers, Book};
        let root = &self.stand._folder.path;
        let app = crate::tests::TestApp::over(root, &[]);
        let answers = Answers::of(&app);
        let book = Book::read(&app.nominations).unwrap();
        assert_eq!(book["check"]["state"], "stopped");
        assert_eq!(answers.page(&book)["texts"], 1);
        assert!(book["results"][who]["stop"].is_null());
        let reply = format!("Hello from {NEXT}\nANSWER: cedar");
        assert_eq!(answers.shown(password, "t", Some(who)).unwrap()[who]["text"], reply);
        fn contains(dir: &std::path::Path, needle: &[u8]) -> bool {
            std::fs::read_dir(dir).unwrap().any(|entry| {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    contains(&path, needle)
                } else {
                    std::fs::read(path).unwrap().windows(needle.len()).any(|w| w == needle)
                }
            })
        }
        assert!(contains(&root.join("data"), b"Another tree"));
        assert!(!contains(&root.join("data"), reply.as_bytes()));
    }
}

#[test]
fn nomination_checks_keep_only_the_finished_answer_of_a_temporary_launch() {
    use crate::nominations::{Answers, Book, Builds, checks::Checks};
    let page = Page::of_three("variant-answer");
    let app = &page.stand.app;
    let password = "Two spruces in a forest";
    let who = page.set_up_variant(NEXT, password);
    page.machine.hold();
    let start = json!({"revision":1,"action":"start","participants":[who],"task":"t","when":"now"});
    Checks::command(app, &start, "guest").unwrap();
    Checks::tick(app);
    Page::soon("the request was accepted", || {
        page.progress()["state"] != "running" || app.on_demand.wishes.ready(NEXT, app.now()) == Ok(false)
    });
    assert_eq!(page.progress()["state"], "running", "{}", page.progress());
    let bring = || {
        page.until("three passes", |p| p.hands().last() == Some(&format!("start {NEXT} x3")));
        page.machine.runs(&[NEXT]);
        page.stand.ready();
        page.heard();
        // Where nothing holds its answer, the check may have its one mark before this thread looks.
        let may = |p: &Page| p.stand.app.on_demand.wishes.ready(NEXT, app.now()) == Ok(true) || p.progress()["done"] == 1;
        page.until("a temporary run may answer", may);
    };
    bring();
    page.machine.reached(1);
    let live = page.ask(LONE, "Read a leaf");
    page.swapped_to(LONE);
    page.heard();
    page.second();
    page.machine.go();
    page.until("the message went", |p| p.state(&live) == "done");
    assert_eq!(page.progress()["done"], 0);
    assert_eq!(Answers::of(app).page(&Book::read(&app.nominations).unwrap())["texts"], 0);
    bring();
    Page::soon("mark", || page.progress()["done"] == 1);
    page.swapped_to(ON);
    page.heard();
    page.second();
    Page::soon("restored", || page.progress()["state"] == "done");
    assert_eq!(page.machine.asked().len(), 3);
    crate::tests::PinsHeld::on(app, "hotel");
    page.machine.hold();
    let again = json!({"revision":1,"action":"start","participants":[who],"task":"stop","when":"now"});
    let number = Checks::command(app, &again, "guest").unwrap()["number"].clone();
    Checks::tick(app);
    Page::soon("the queue resumed", || app.on_demand.wishes.ready(NEXT, app.now()) == Ok(false));
    bring();
    page.machine.reached(4);
    Checks::command(app, &json!({"action":"stop","number":number}), "guest").unwrap();
    page.swapped_to(ON);
    page.heard();
    page.second();
    page.machine.go();
    Page::soon("the original model returned", || page.progress()["state"] == "stopped");
    assert_eq!(Builds::snapshot(app)[NEXT]["passes"], 2);
    let ordinary = page.ask(NEXT, "A normal request");
    page.swapped_to(NEXT);
    page.heard();
    page.until("normal reply", |p| p.state(&ordinary) == "done");
    page.after_restart(password, who.as_str().unwrap());
}

#[test]
fn nomination_checks_return_the_same_build_and_leave_the_rule_out_of_its_prompt() {
    use crate::nominations::{Answers, Book, checks::Checks};
    let page = Page::new("same-slot");
    let app = &page.stand.app;
    let who = page.set_up_variant(ON, "A flock of house sparrows");
    Book::edit(&app.nominations, |book| {
        book["tasks"]["j"] = json!({"id":"j","nomination":"code","text":"A poem","rule":"Use a rhyme"});
        Ok(Value::Null)
    })
    .unwrap();
    let start = json!({"revision":1,"action":"start","participants":[who],"task":"j","when":"now"});
    Checks::command(app, &start, "guest").unwrap();
    Checks::tick(app);
    // Advancing the hand clock cannot schedule the worker that places the wish.
    Page::soon("the worker asked for three passes", || app.on_demand.wishes.ready(ON, app.now()) == Ok(false));
    page.until("temporary launch on the same card", |p| p.hands().last() == Some(&format!("start {ON} x3")));
    page.machine.runs(&[ON]);
    page.stand.ready();
    page.heard();
    // Answered at once, the check would ask for the saved line before anybody here reads that the model can answer.
    page.machine.hold();
    page.until("the model can answer", |p| p.stand.app.on_demand.wishes.ready(ON, p.now()) == Ok(true));
    page.machine.reached(1);
    page.machine.go();
    Page::soon("the worker asked to restore the saved line", || app.on_demand.wishes.as_saved().contains(ON));
    page.swapped_to(ON);
    page.heard();
    page.second();
    Page::soon("restored to the saved number", || page.progress()["state"] == "done");
    assert_eq!(page.machine.chats.lock().unwrap().as_slice(), &[(ON.into(), json!([{"role":"user","content":"A poem"}]))]);
    let book = Book::read(&app.nominations).unwrap();
    let person = who.as_str().unwrap();
    assert_eq!(book["results"][person]["j"]["mark"], "pending");
    assert_eq!(Answers::of(app).page(&book)["kept"][person], json!(["j"]));
    assert_eq!(app.on_demand.wishes.ready(ON, app.now()), Err("over"));
}

#[test]
fn nomination_checks_leave_a_live_answer_and_its_replacement_alone_on_stop() {
    for other in [false, true] {
        let page = Page::of_three(&format!("live-stop-{other}"));
        page.machine.hold();
        page.check(NEXT);
        page.swapped_to(NEXT);
        page.heard();
        page.second();
        page.machine.reached(1);
        if other {
            page.says(&[(LONE, Some(page.now()), 0, None)]);
            page.swapped_to(LONE);
            page.heard();
            page.says(&[(LONE, None, 0, Some(page.now()))]);
        } else {
            page.says(&[(NEXT, None, 1, None)]);
        }
        page.second();
        let before = page.hands();
        page.stop_check();
        page.machine.go();
        assert_eq!(page.hands(), before);
        assert!(!page.stand.app.on_demand.wishes.as_saved().contains(ON));
    }
}

#[test]
fn nomination_checks_restart_waits_for_the_report_and_restores_only_its_resident() {
    use crate::nominations::{Book, checks::Checks};
    for resident in [LONE, NEXT, ON] {
        let page = Page::of_three(&format!("restart-{resident}"));
        let app = &page.stand.app;
        let group = page.stand.group();
        Book::edit(&app.nominations, |b| {
            b["check"] = json!({"state":"running","cards":{group:{"before":[LONE],"checked":NEXT}}});
            Ok(Value::Null)
        })
        .unwrap();
        app.admin.change(|doc| Topology::of(doc).hosts()["hotel"]["lastSeen"] = Value::Null);
        Checks::recover(app);
        Checks::tick(app);
        assert_eq!(page.progress()["state"], "restarted");
        assert!(page.hands().is_empty());
        page.machine.runs(&[resident]);
        page.heard();
        page.second();
        Checks::tick(app);
        if resident == NEXT {
            Page::soon("asked for the original resident", || app.on_demand.wishes.as_saved().contains(LONE));
            page.swapped_to(LONE);
            page.heard();
            page.second();
        }
        Page::soon("return resolved", || page.progress()["cards"].is_null());
        assert_eq!(page.hands().is_empty(), resident != NEXT);
    }
}

impl Page {
    /// Between taking LONE off the card and restoring it, even a full pass of the switch can see an empty card.
    fn empty_during_check(case: &str) -> Self {
        use crate::nominations::{Book, checks::Checks};
        let page = Self::of_three(&format!("return-{case}"));
        let app = &page.stand.app;
        let group = page.stand.group();
        page.machine.runs(&[LONE]);
        page.heard();
        page.second();
        let state = if case.starts_with("stop") { "stopping" } else { "running" };
        Book::edit(&app.nominations, |b| {
            b["check"] = json!({"state":state,"queue":[], "cards":{group.as_str():{"before":[LONE],"checked":NEXT}}});
            Ok(Value::Null)
        })
        .unwrap();
        if case == "removed" {
            OnDemandGroups::of(app).remove(&json!({"groupId":group,"cellId":NEXT})).unwrap();
        }
        page.machine.runs(&[]);
        if case == "restart" {
            app.admin.change(|doc| Topology::of(doc).hosts()["hotel"]["lastSeen"] = Value::Null);
            Checks::recover(app);
            Checks::tick(app);
            page.seconds(5);
            assert_eq!(page.progress()["state"], "restarted");
        } else {
            page.heard();
        }
        page
    }

    fn expect_return(&self) {
        let app = &self.stand.app;
        crate::nominations::checks::Checks::tick(app);
        Self::soon("return or release", || app.on_demand.wishes.as_saved().contains(LONE) || self.progress()["cards"].is_null());
        assert!(app.on_demand.wishes.as_saved().contains(LONE), "missing return");
    }

    fn restores_after(case: &str) {
        let page = Self::empty_during_check(case);
        page.seconds(5);
        assert!(page.hands().is_empty(), "{case}: the group must wait, got {:?}", page.hands());
        page.expect_return();
        page.swapped_to(LONE);
        page.heard();
        page.second();
        Self::soon("return resolved", || page.progress()["cards"].is_null());
        page.seconds(5);
        assert_eq!(page.hands(), [format!("start {LONE}")], "{case}");
        // Seats::return_to asks for the saved build again. Only subsequent edits should require a restart.
        let app = &page.stand.app;
        let fields = crate::domain::assembly::AssemblyFields::read(&app.runners).unwrap();
        let mut resident = app.admin.read(|doc| Topology::slots_in(doc).unwrap()[LONE].clone());
        let pending =
            |slot: &Value| app.admin.read(|doc| crate::fleet::server_cells::RunEngine::restart_pending(doc, &fields, slot));
        assert_eq!(pending(&resident), Some(false), "{case}");
        resident["config"]["MEMORY_CEILING_GB"] = json!("17");
        assert_eq!(pending(&resident), Some(true), "{case}");
    }
}

#[test]
fn nomination_checks_restore_the_nonfirst_resident_after_a_failed_load() {
    Page::restores_after("load");
}

#[test]
fn nomination_checks_restore_the_nonfirst_resident_after_a_stop_between_models() {
    Page::restores_after("stop");
}

#[test]
fn nomination_checks_restore_the_nonfirst_resident_after_a_late_restart_report() {
    Page::restores_after("restart");
}

#[test]
fn nomination_checks_restore_the_nonfirst_resident_after_the_checked_cell_left() {
    Page::restores_after("removed");
}

#[test]
fn nomination_checks_ask_back_a_resident_still_named_while_leaving() {
    let page = Page::empty_during_check("stop-while-leaving");
    let app = &page.stand.app;
    page.machine.runs(&[LONE]);
    page.heard();
    app.on_demand.fixture_leaving(&page.stand.group(), 0, LONE, page.now());
    page.expect_return();
    assert!(page.progress()["cards"].is_object());
    page.machine.runs(&[]);
    page.heard();
    page.swapped_to(LONE);
    page.heard();
    page.second();
    Page::soon("return after stop", || page.progress()["state"] == "stopped");
    assert_eq!(page.hands(), [format!("start {LONE}")]);
}

#[test]
fn nomination_checks_release_the_card_after_a_failed_return() {
    let page = Page::empty_during_check("failed-return");
    page.stand.hands.0.starts.lock().unwrap().push_back(Err("cannot load".into()));
    page.expect_return();
    page.until("failed return", |p| !p.hands().is_empty());
    page.seconds(5);
    Page::soon("card released", || page.progress()["cards"].is_null());
    page.swapped_to(ON);
    assert_eq!(page.hands(), [format!("start {LONE}"), format!("start {ON}")]);
}

#[test]
fn nomination_checks_let_a_real_request_take_the_empty_card() {
    let page = Page::empty_during_check("request");
    page.says(&[(NEXT, Some(page.now()), 0, None)]);
    page.swapped_to(NEXT);
    assert_eq!(page.hands(), [format!("start {NEXT}")]);
}

#[test]
fn nomination_checks_leave_the_replacement_after_its_request_has_finished() {
    use crate::nominations::checks::Checks;
    let page = Page::empty_during_check("finished-request");
    page.says(&[(ON, Some(page.now()), 0, None)]);
    page.swapped_to(ON);
    page.heard();
    page.says(&[]);
    page.second();
    Checks::tick(&page.stand.app);
    Page::soon("return or release", || {
        page.progress()["cards"].is_null() || page.stand.app.on_demand.wishes.as_saved().contains(LONE)
    });
    assert!(page.progress()["cards"].is_null());
    page.seconds(5);
    assert_eq!(page.hands(), [format!("start {ON}")]);
}

#[test]
fn nomination_checks_restore_the_resident_from_before_both_participants() {
    use crate::nominations::{Book, Builds, checks::Checks};
    let page = Page::of_three("two-checked");
    let app = &page.stand.app;
    let builds = Builds::snapshot(app);
    Book::edit(&app.nominations, |b| {
        b["tasks"]["t"] = json!({"id":"t","nomination":"code","text":"Print a tree","answer":"cedar"});
        Ok(Value::Null)
    })
    .unwrap();
    let command =
        json!({"revision":0, "action":"start","participants":[builds[NEXT]["id"],builds[LONE]["id"]],"task":"t","when":"now"});
    Checks::command(app, &command, "guest").unwrap();
    Checks::tick(app);
    for cell in [NEXT, LONE, ON] {
        Page::soon("next participant or original resident", || {
            app.on_demand.wishes.as_saved().contains(cell) || page.progress()["state"] == "done"
        });
        assert!(app.on_demand.wishes.as_saved().contains(cell), "{cell}: {}", page.progress());
        page.swapped_to(cell);
        page.heard();
        page.second();
    }
    Page::soon("two participants finished", || page.progress()["state"] == "done");
    assert_eq!(page.progress()["done"], 2);
    assert_eq!(
        page.hands(),
        [ON, NEXT, LONE]
            .into_iter()
            .zip([NEXT, LONE, ON])
            .flat_map(|(a, b)| [format!("stop {a}"), format!("start {b}")])
            .collect::<Vec<_>>()
    );
}

#[test]
fn nomination_checks_release_a_silent_machine_after_restart_and_restore_the_other() {
    use crate::nominations::{Book, Builds, checks::Checks};
    let page = Page::empty_during_check("two-machines");
    let app = &page.stand.app;
    let far = "c0200001d";
    let group = "g02000002";
    app.admin.change(|doc| {
        let mut topology = Topology::of(doc);
        topology.hosts().insert("motel".into(), json!({"id":"motel","name":"Motel","llamaNodes":[]}));
        let mut slot = topology.slot(ON);
        slot["hostId"] = json!("motel");
        slot["id"] = json!(far);
        topology.slots().insert(far.into(), slot);
        doc["topology"][OnDemandGroups::SECTION][group] =
            json!({"id":group,"hostId":"motel","cellIds":[far],"cards":[0],"on":true,"sliceMinutes":1,"waitSeconds":1});
    });
    Book::edit(&app.nominations, |b| {
        b["check"]["cards"][group] = json!({"before":[far],"checked":far});
        b["tasks"]["t"] = json!({"id":"t","nomination":"code","text":"Print a tree","answer":"cedar"});
        Ok(Value::Null)
    })
    .unwrap();
    Checks::recover(app);
    page.later(170);
    Checks::tick(app);
    assert!(!app.on_demand.wishes.as_saved().contains(LONE));
    let start = json!({"revision":0,"action":"start","participants":[Builds::snapshot(app)[ON]["id"]],"task":"t","when":"night"});
    assert!(Checks::command(app, &start, "guest").is_err());
    page.later(15);
    page.expect_return();
    page.swapped_to(LONE);
    page.heard();
    page.second();
    Page::soon("both groups released", || page.progress()["cards"].is_null());
    assert_eq!(page.hands(), [format!("start {LONE}")]);
    Checks::command(app, &start, "guest").unwrap();
}

#[test]
fn nomination_checks_restore_the_nonfirst_residents_of_both_groups_after_a_temporary_run() {
    use crate::nominations::{Builds, checks::Checks};
    use cards::{BIG, SMALL, VLLM, WIDE};
    let (page, big, wide) = Page::of_two_cards("check-two-groups");
    let app = &page.stand.app;
    app.admin.change(|doc| {
        let groups = &mut doc["topology"][OnDemandGroups::SECTION];
        groups[&wide]["cellIds"] = json!([SMALL, WIDE]);
        groups[&big]["cellIds"] = json!([VLLM, BIG]);
        let mut topology = Topology::of(doc);
        topology.find_slot(SMALL).unwrap()["config"]["DEVICE"] = json!("CUDA0");
        // The second card can reclaim 9 GiB from its temporary occupant.
        let run = &mut topology.find_slot(BIG).unwrap()["lastRun"];
        run["vramMiB"][0]["mib"] = json!(8192);
        run["ramMiB"] = json!(4096);
    });
    let first = page.set_up_variant(SMALL, "A storm at the lake");
    let second = Builds::snapshot(app)[VLLM]["id"].clone();
    let start = json!({"action":"start","revision":1,"participants":[first,second],"task":"t","when":"now"});
    Checks::command(app, &start, "guest").unwrap();
    Checks::tick(app);
    let bring = |cell: &str, suffix: &str| {
        Page::soon("requested", || app.on_demand.wishes.ready(cell, app.now()).is_ok() || page.progress()["state"] == "done");
        page.until("asked to start", |p| p.hands().contains(&format!("start {cell}{suffix}")));
        page.machine.brings_up(cell);
        page.stand.ready();
        page.heard();
        // The check ends its wish once it reads that word itself, and may be first: gone is as good as ready.
        page.until("check may use the card", |_| app.on_demand.wishes.ready(cell, app.now()) != Ok(false));
    };
    bring(SMALL, " x3");
    Page::soon("second group", || app.on_demand.wishes.as_saved().contains(VLLM));
    page.machine.hold();
    bring(VLLM, "");
    page.machine.reached(2);
    page.seconds(6);
    page.machine.go();
    assert!(page.hands().contains(&format!("stop {SMALL}")));
    assert!(!page.hands().contains(&format!("start {SMALL}")));
    for _ in 0..2 {
        Page::soon("original resident requested", || app.on_demand.wishes.as_saved().iter().any(|id| id == BIG || id == WIDE));
        let cell = if app.on_demand.wishes.as_saved().contains(BIG) { BIG } else { WIDE };
        bring(cell, "");
        Page::soon("returned", || !app.on_demand.wishes.as_saved().contains(cell));
    }
    Page::soon("check done", || page.progress()["state"] == "done");
    assert_eq!(page.progress()["done"], 2);
    assert_eq!(holder_ids(&cards::lane(&page.stand, &big, 1)), [BIG]);
    assert_eq!(holder_ids(&cards::lane(&page.stand, &wide, 0)), [WIDE]);
}

#[test]
fn nomination_checks_respect_the_environment_of_the_build() {
    use crate::nominations::Builds;
    let page = Page::new("checks-env");
    let app = &page.stand.app;
    for (name, reason) in [("LLAMA_ARG_LOG_FILE", "logFile"), ("LLAMA_ARG_LOG_VERBOSITY", "quietScout")] {
        app.admin.change(|doc| {
            Topology::of(doc).find_slot(ON).unwrap()["config"]["ENV"] = json!(format!("DEVICE=0\n{name}=5"));
        });
        let build = &Builds::snapshot(app)[ON];
        assert!(build["checkRefusal"] == reason || (reason == "quietScout" && build["quietCheck"] == true), "{build}");
    }
}

#[test]
fn nomination_checks_drop_a_judged_reply_when_its_password_was_forgotten() {
    use crate::nominations::{Answers, Book, Builds, checks::Checks};
    let page = Page::new("check-forgotten");
    let app = &page.stand.app;
    let answers = Answers::of(app);
    answers.make("The winter road is long").unwrap();
    let who = Builds::snapshot(app)[ON]["id"].clone();
    Book::edit(&app.nominations, |book| {
        book["tasks"]["j"] = json!({"id":"j","nomination":"code","text":"A poem","rule":"Rhyme"});
        Ok(Value::Null)
    })
    .unwrap();
    page.machine.hold();
    Checks::command(app, &json!({"revision":0,"action":"start","participants":[who],"task":"j","when":"now"}), "tester").unwrap();
    Checks::tick(app);
    Page::soon("the worker wants the card", || app.on_demand.wishes.as_saved().contains(ON));
    page.wait_for_check();
    page.machine.reached(1);
    answers.forget(&answers.name().unwrap()).unwrap();
    page.machine.go();
    Page::soon("no current password", || page.progress()["state"] == "done");
    assert_eq!(page.progress()["missed"][who.as_str().unwrap()]["password"], 1);
    assert_eq!(Book::read(&app.nominations).unwrap()["results"], json!({}));
}

#[test]
fn nomination_checks_reset_failures_after_a_mark_and_at_the_next_participant() {
    use crate::nominations::{Book, Builds, checks::Checks};
    let page = Page::new("checks-streak");
    let app = &page.stand.app;
    let builds = Builds::snapshot(app);
    let who = builds[ON]["id"].as_str().unwrap();
    Book::edit(&app.nominations, |book| {
        let mut queue = Vec::new();
        let mut other = builds[ON].clone();
        other["id"] = json!("other");
        book["participants"]["other"] = other;
        for (id, q) in ["image_url", "two", "image_url", "image_url", "five", "image_url", "image_url"].iter().enumerate() {
            let t = id.to_string();
            book["tasks"][&t] = json!({"id":t,"nomination":"code","text":q,"answer":"2"});
            queue.push(json!([who, t, ON]));
        }
        for id in ["0", "1"] {
            queue.push(json!(["other", id, ON]));
        }
        book["check"] = json!({"state":"running","queue":queue,"done":0,"total":9,"user":"tester"});
        Ok(Value::Null)
    })
    .unwrap();
    Checks::tick(app);
    Page::soon("the worker wants the card", || app.on_demand.wishes.as_saved().contains(ON));
    page.wait_for_check();
    Page::soon("all tasks attempted", || {
        if app.on_demand.wishes.ready(ON, app.now()) == Ok(false) {
            page.heard();
            page.second();
        }
        page.progress()["state"] == "done"
    });
    let run = page.progress();
    assert_eq!(run["done"], 3, "{run}");
    assert_eq!(run["missed"][who]["model"], 5);
    assert_eq!(run["missed"]["other"]["model"], 1);
}

#[test]
fn nomination_checks_a_daily_run_finishes_when_all_tasks_already_have_marks() {
    use crate::nominations::{Book, Builds, checks::Checks};
    let page = Page::new("no-new");
    let app = &page.stand.app;
    page.daily();
    page.next_hour(2);
    let builds = Builds::snapshot(app);
    Book::edit(&app.nominations, |b| {
        b["results"][builds[ON]["id"].as_str().unwrap()]["t"] = json!({"mark":"no"});
        b["check"]["state"] = json!("scheduled");
        b["check"]["daily"] = json!(true);
        Ok(Value::Null)
    })
    .unwrap();
    Checks::tick(app);
    Page::soon("nothing left", || page.progress()["state"] == "done");
    assert!(page.machine.asked().is_empty());
}

impl Page {
    /// A person found a loop of three passes inside the file of `cell`: neither its name nor the line of the build tells of one. The other build was
    /// asked the only task; so was this one, on a former version of its engine, where `asked`.
    fn names_a_loop_inside(&self, cell: &str, asked: bool) -> String {
        use crate::domain::author::Author;
        use crate::nominations::{Book, Builds, Change};
        let app = &self.stand.app;
        crate::tests::PinsHeld::on(app, "hotel");
        let builds = Builds::snapshot(app);
        let body = json!({"revision":0,"cell":cell,"passes":3,"builtIn":true});
        let named = Book::edit(&app.nominations, |book| {
            book["tasks"]["t"] = json!({"id":"t","nomination":"code","text":"Print a tree","answer":"cedar"});
            for other in [ON, NEXT].into_iter().filter(|other| *other != cell) {
                book["results"][builds[other]["id"].as_str().unwrap()]["t"] = json!({"mark":"yes"});
            }
            let said = Change::apply(book, &builds, "participants", &body, Author::Operator("guest"), 1000)?;
            if asked {
                book["results"][said["participant"].as_str().unwrap()]["t"] = json!({"mark":"no","version":"former"});
            }
            Ok(said)
        });
        named.unwrap()["participant"].as_str().unwrap().to_owned()
    }

    /// The participants of the page, each with whether its marks are of a former version of the engine.
    fn participants(&self) -> Vec<(String, bool)> {
        use crate::nominations::{Book, Builds};
        let app = &self.stand.app;
        let page = Book::page(&Book::read(&app.nominations).unwrap(), &Builds::snapshot(app), false);
        let scores = page["scores"]["code"]["scores"].as_array().unwrap();
        let old = |id: &String| scores.iter().find(|s| s["participant"] == **id).unwrap()["stale"] == true;
        page["participants"].as_object().unwrap().keys().map(|id| (id.clone(), old(id))).collect()
    }

    /// The card is given to `cells` one after another, each by its saved line, and the check is done. Nobody joins the participants or leaves them.
    fn checks_by_the_saved_lines(&self, cells: &[&str]) {
        let app = &self.stand.app;
        let listed = || self.participants().into_iter().map(|(id, _)| id).collect::<Vec<_>>();
        let before = listed();
        for cell in cells {
            Self::soon("the next one is wanted", || {
                app.on_demand.wishes.as_saved().contains(*cell) || self.progress()["state"] != "running"
            });
            assert!(app.on_demand.wishes.as_saved().contains(*cell), "{cell}: {}", self.progress());
            assert_eq!(listed(), before, "{cell} is wanted");
            let stands = self.machine.nodes.lock().unwrap().iter().any(|node| node["id"] == *cell);
            if !stands {
                self.swapped_to(cell);
            }
            self.heard();
            self.until("it may be asked", |page| app.on_demand.wishes.ready(cell, page.now()) != Ok(false));
        }
        Self::soon("the check is over", || self.progress()["state"] != "running");
        let run = self.progress();
        assert_eq!((&run["state"], &run["done"], &run["missed"]), (&json!("done"), &json!(1), &json!({})), "{run}");
        assert_eq!(listed(), before, "the check is over");
    }

    /// What the check wrote of `who`: a mark, its time and the version that answered.
    fn marked(&self, who: &str, cell: &str) {
        let app = &self.stand.app;
        let mark = crate::nominations::Book::read(&app.nominations).unwrap()["results"][who]["t"].clone();
        assert!(matches!(mark["mark"].as_str(), Some("yes" | "format")), "{mark}");
        assert!(mark["seconds"].is_number(), "{mark}");
        let version = crate::nominations::Builds::snapshot(app)[cell]["version"].clone();
        assert!(version.is_string());
        assert_eq!(mark["version"], version, "{mark}");
        assert_eq!(self.machine.asked().iter().map(|(cell, _)| cell.as_str()).collect::<Vec<_>>(), [cell]);
    }
}

#[test]
fn nomination_checks_run_a_loop_inside_the_file_by_the_saved_line_of_its_build() {
    use crate::nominations::checks::Checks;
    for (cell, taken, moves) in [
        (ON, &[ON][..], vec![]),
        (NEXT, &[NEXT, ON], vec![format!("stop {ON}"), format!("start {NEXT}"), format!("stop {NEXT}"), format!("start {ON}")]),
    ] {
        let page = Page::new(&format!("loop-inside-{cell}"));
        let who = page.names_a_loop_inside(cell, true);
        let rows = page.participants();
        let [(first, true), (other, false)] = &rows[..] else { panic!("{rows:?}") };
        assert_eq!(*first, who, "its build has no row of its own");
        let start = json!({"revision":1,"action":"start","participants":[who],"task":"t","when":"now"});
        Checks::command(&page.stand.app, &start, "guest").unwrap();
        Checks::tick(&page.stand.app);
        page.checks_by_the_saved_lines(taken);
        page.marked(&who, cell);
        assert_eq!(page.participants(), [(who, false), (other.clone(), false)], "the new mark is not old");
        assert_eq!(page.hands(), moves, "the one that was on the card is back");
    }
}

#[test]
fn nomination_checks_ask_a_loop_inside_the_file_its_new_tasks_at_night() {
    use crate::nominations::checks::Checks;
    let page = Page::new("loop-inside-night");
    let who = page.names_a_loop_inside(ON, false);
    Checks::command(&page.stand.app, &json!({"action":"night","enabled":true}), "guest").unwrap();
    page.next_hour(2);
    Checks::tick(&page.stand.app);
    Page::soon("the night begins", || page.progress()["state"] == "running");
    page.checks_by_the_saved_lines(&[ON]);
    page.marked(&who, ON);
}

#[test]
fn merge_check_b_removal_waits_for_the_answer_in_progress() {
    let page = Page::new("check-departure");
    page.machine.hold();
    let who = page.check(ON);
    page.wait_for_check();
    page.machine.reached(1);
    let app = &page.stand.app;
    OnDemandGroups::of(app).remove(&json!({"groupId":page.stand.group(),"cellId":ON})).unwrap();
    page.second();
    app.outputs.wrote(OnDemandSwitch::of(app).marks(), &[], app.now());
    page.seconds(3);
    let during = page.hands();
    page.machine.go();
    assert!(during.is_empty(), "stopped during the answer: {during:?}");
    Page::soon("answer finished", || page.progress()["state"] == "done");
    page.seconds(3);
    let after = page.hands();
    assert_eq!(after.first(), Some(&format!("stop {ON}")));
    assert_eq!(after.iter().filter(|action| *action == &format!("stop {ON}")).count(), 1);
    assert_eq!(page.progress()["missed"][who]["left"], 1);
    assert_eq!(page.machine.asked().len(), 1);
}

/// The answer of a removed build gives way as any check does: who asks for another model of the group waits for no end of it.
#[test]
fn merge_check_b_the_answer_of_a_removed_build_gives_way_to_a_request() {
    let page = Page::new("check-departure-request");
    page.machine.hold();
    page.check(ON);
    page.wait_for_check();
    page.machine.reached(1);
    let app = &page.stand.app;
    OnDemandGroups::of(app).remove(&json!({"groupId":page.stand.group(),"cellId":ON})).unwrap();
    page.second();
    app.outputs.wrote(OnDemandSwitch::of(app).marks(), &[], app.now());
    page.seconds(3);
    assert!(page.hands().is_empty(), "nobody waits yet");
    page.says(&[(NEXT, Some(app.now()), 0, None)]);
    page.seconds(2);
    let hands = page.hands();
    page.machine.go();
    assert_eq!(hands.first(), Some(&format!("stop {ON}")));
    Page::soon("the check is over", || page.progress()["state"] == "done");
}

/// Another group's cards are not the check's to fill: a neighbour moved there meanwhile stays as that group has it.
#[test]
fn merge_check_c_a_former_neighbour_moved_to_another_group_is_not_started_there() {
    let page = Page::empty_during_check("neighbour-moved");
    let (app, group) = (&page.stand.app, page.stand.group());
    OnDemandGroups::of(app).remove(&json!({"groupId":group,"cellId":LONE})).unwrap();
    app.admin.change(|doc| {
        let groups = &mut doc["topology"][OnDemandGroups::SECTION];
        let mut other = groups[&group].clone();
        other["id"] = json!("g-other");
        other["cards"] = json!([1]);
        other["cellIds"] = json!([LONE]);
        groups["g-other"] = other;
    });
    page.seconds(3);
    crate::nominations::checks::Checks::tick(app);
    Page::soon("release without the moved neighbour", || page.progress()["cards"].is_null());
    assert_eq!(page.progress()["error"], Value::Null);
    assert!(!app.on_demand.wishes.as_saved().contains(LONE));
    assert!(page.hands().is_empty());
}

#[test]
fn merge_check_c_a_former_neighbour_removed_during_the_check_is_not_returned() {
    let page = Page::empty_during_check("neighbour-left");
    let app = &page.stand.app;
    OnDemandGroups::of(app).remove(&json!({"groupId":page.stand.group(),"cellId":LONE})).unwrap();
    page.seconds(3);
    assert!(page.hands().is_empty());
    crate::nominations::checks::Checks::tick(app);
    Page::soon("release without the former neighbour", || page.progress()["cards"].is_null());
    assert_eq!(page.progress()["error"], Value::Null);
    assert!(page.hands().is_empty());
    assert!(!app.on_demand.wishes.as_saved().contains(LONE));
}
